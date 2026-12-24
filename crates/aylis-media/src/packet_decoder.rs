//! O vídeo que chega por pacotes (a câmera IP, a tela remota) decodificado em quadros: o app entrega
//! o H.264 ou o H.265 e o [`VideoPacketDecoder`] mostra num [`VideoPlayer`] ou devolve os quadros.
//!
//! Quem decodifica é um [`PacketDecoder`]: o do sistema (Media Foundation, GStreamer, VideoToolbox,
//! MediaCodec) ou o do `provider` do componente, como o `FfmpegPacketDecoder` (a feature `ffmpeg`).
//! Um provedor próprio é um componente que responde à mensagem [`PacketDecoderRequest`].
//!
//! Um atraso não se acumula: com a fila cheia, os pacotes que chegam caem fora até o próximo
//! quadro-chave, e o app é avisado (`on_keyframe_needed`) para pedir um à origem.

use std::cell::RefCell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use aylis_core::messages::t;
use aylis_core::{Component, ComponentId, EventArgs, EventCtx, GpuDevice, MethodInfo, Poster, PropKind, PropValue, Ui, properties};

use crate::h26x::{self, PacketVideoCodec, Parameters};
use crate::packet_recorder::{bytes_arg, time_arg};
use crate::video::{Frame, FrameSink, VideoDecode};
use crate::VideoPlayer;

/// O que o decodificador vai receber.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PacketDecoderOptions {
    pub codec: PacketVideoCodec,
    /// A placa ou o processador.
    pub decode: VideoDecode,
    /// Entrega cada quadro o quanto antes (a fonte é ao vivo).
    pub low_latency: bool,
    /// O tamanho da imagem, pelos parâmetros do vídeo.
    pub width: u32,
    pub height: u32,
    /// Quantos quadros podem sair fora da ordem de entrada (os B); `None`: o vídeo não diz.
    pub reorder: Option<u32>,
    /// Os parâmetros (VPS, SPS, PPS) em Annex-B. Vão também no começo de cada quadro-chave.
    pub parameters: Vec<u8>,
}

/// Onde os quadros vão aparecer.
#[derive(Clone, Copy, Debug, Default)]
pub struct PacketDecoderTarget {
    /// O tamanho em pixels da tela (0: o do vídeo). O quadro pode sair maior.
    pub size: (u32, u32),
    /// A placa do canvas, quando ele compõe texturas (`None`: os quadros vão em pixels).
    pub gpu: Option<GpuDevice>,
}

/// Um decodificador de pacotes. Nasce e vive numa thread só (a do [`VideoPacketDecoder`]).
pub trait PacketDecoder {
    /// Entrega um quadro comprimido inteiro, em Annex-B, com o instante dele em segundos.
    fn push(&mut self, packet: &[u8], time: f64) -> Result<(), String>;
    /// O próximo quadro pronto, na ordem de mostrar, esperando até `wait`. `None`: ainda não há.
    fn next_frame(&mut self, wait: Duration) -> Result<Option<Frame>, String>;
    /// Não vem mais nada: os quadros guardados saem nos próximos [`next_frame`](Self::next_frame).
    fn finish(&mut self) -> Result<(), String>;
    /// Onde os quadros vão aparecer (chamado quando muda). Padrão: nada, os quadros saem em pixels.
    fn set_target(&mut self, _: &PacketDecoderTarget) {}
    /// Decodifica na placa de vídeo.
    fn is_hardware(&self) -> bool {
        false
    }
}

/// Quem abre os decodificadores: o provedor.
pub trait PacketDecoderFactory: Send + Sync {
    fn name(&self) -> &str;
    fn open(&self, options: &PacketDecoderOptions) -> Result<Box<dyn PacketDecoder>, String>;
}

/// A mensagem com que o [`VideoPacketDecoder`] pede ao componente do `provider` quem decodifica: o
/// provedor responde em [`answer`](Self::answer), no `message` dele.
#[derive(Default)]
pub struct PacketDecoderRequest(RefCell<Option<Arc<dyn PacketDecoderFactory>>>);

impl PacketDecoderRequest {
    pub fn answer(&self, factory: Arc<dyn PacketDecoderFactory>) {
        *self.0.borrow_mut() = Some(factory);
    }
}

/// O decodificador do próprio sistema.
pub struct SystemPacketDecoder;

impl PacketDecoderFactory for SystemPacketDecoder {
    fn name(&self) -> &str {
        if cfg!(windows) {
            "Media Foundation"
        } else if cfg!(target_os = "linux") {
            "GStreamer"
        } else if cfg!(target_os = "android") {
            "MediaCodec"
        } else if cfg!(target_vendor = "apple") {
            "VideoToolbox"
        } else {
            ""
        }
    }

    fn open(&self, options: &PacketDecoderOptions) -> Result<Box<dyn PacketDecoder>, String> {
        #[cfg(windows)]
        return crate::mf::open_packets(options);
        #[cfg(target_os = "linux")]
        return crate::gst::open_packets(options);
        #[cfg(target_os = "android")]
        return crate::mediacodec::open_packets(options);
        #[cfg(target_vendor = "apple")]
        return crate::avf::open_packets(options);
        #[allow(unreachable_code)]
        {
            let _ = options;
            Err(t("decodificar vídeo por pacotes não existe neste sistema"))
        }
    }
}

/// Quantos pacotes esperam no máximo: 2 s de um vídeo de 30 quadros.
const QUEUE: usize = 60;

/// Até quando, depois do último pacote, vale perguntar pelos quadros que faltam sair.
const TAIL: Duration = Duration::from_millis(500);

enum Job {
    Packet { data: Vec<u8>, time: f64, key: bool, options: PacketDecoderOptions },
    Finish,
}

type FrameHandler = Arc<dyn Fn(&Frame) + Send + Sync>;

/// Para onde a thread entrega.
#[derive(Clone)]
struct Outlet {
    poster: Option<(Poster, ComponentId)>,
    player: Option<FrameSink>,
    handler: Option<FrameHandler>,
}

impl Outlet {
    fn target(&self) -> PacketDecoderTarget {
        let frames = self.player.as_ref().and_then(|p| p.frames.lock().ok());
        frames.map_or_else(PacketDecoderTarget::default, |f| PacketDecoderTarget { size: f.want, gpu: if f.cpu_only || self.handler.is_some() { None } else { f.gpu } })
    }

    fn deliver(&self, frame: Frame) {
        if let Some(h) = &self.handler {
            h(&frame);
        }
        if let Some(p) = &self.player {
            p.push_frame(frame);
        }
    }

    fn fire(&self, event: &'static str, args: EventArgs) {
        if let Some((poster, id)) = &self.poster {
            let id = *id;
            poster.post(move |ui| {
                ui.fire(id, event, &args);
            });
        }
    }
}

struct State {
    codec: PacketVideoCodec,
    decode: VideoDecode,
    low_latency: bool,
    factory: Arc<dyn PacketDecoderFactory>,
    outlet: Outlet,
    parameters: Parameters,
    /// Só um quadro-chave serve agora.
    waiting: bool,
    /// A thread; solto, ela acaba.
    jobs: Option<Sender<Job>>,
    /// O componente saiu.
    closed: bool,
}

struct Shared {
    state: Mutex<State>,
    queued: AtomicUsize,
    /// Quantos quadros já saíram, e se o decodificador de agora usa a placa.
    frames: AtomicUsize,
    hardware: std::sync::atomic::AtomicBool,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Recomeça do próximo quadro-chave, com um decodificador novo.
    fn restart(&self, change: impl FnOnce(&mut State)) {
        let mut s = self.lock();
        s.jobs = None;
        s.waiting = true;
        s.parameters = Parameters::default();
        change(&mut s);
    }
}

/// Entrega os pacotes a um [`VideoPacketDecoder`], de qualquer thread (a da rede).
#[derive(Clone)]
pub struct PacketDecoderSink(Arc<Shared>);

impl PacketDecoderSink {
    /// Um quadro comprimido inteiro (todos os NALs dele), em Annex-B ou em tamanho e NAL, com o
    /// instante em que aparece, em segundos. Devolve `false` com o que não serve: antes do primeiro
    /// quadro-chave, ou com a fila cheia, até o próximo.
    pub fn push(&self, packet: &[u8], time: f64) -> bool {
        let mut s = self.0.lock();
        if s.closed {
            return false;
        }
        let codec = s.codec;
        let nals = h26x::nals(packet);
        s.parameters.update(codec, &nals);
        if !nals.iter().any(|n| codec.is_picture(n)) {
            return false;
        }
        let key = h26x::is_keyframe(codec, &nals);
        if s.waiting && !(key && s.parameters.complete(codec)) {
            return false;
        }
        if self.0.queued.load(Ordering::Acquire) >= QUEUE {
            if !std::mem::replace(&mut s.waiting, true) {
                s.outlet.fire("on_keyframe_needed", EventArgs::None);
            }
            return false;
        }
        s.waiting = false;
        let size = s.parameters.sps(codec);
        let list = s.parameters.nals.iter().map(Vec::as_slice);
        let parameters = if key { h26x::annex_b(list) } else { Vec::new() };
        // Os parâmetros vão no começo de todo quadro-chave, uma vez só.
        let mut data = parameters.clone();
        data.extend(h26x::annex_b(nals.into_iter().filter(|n| !key || !codec.is_parameter(n))));
        let options = PacketDecoderOptions {
            codec,
            decode: s.decode,
            low_latency: s.low_latency,
            width: size.map_or(0, |s| s.width),
            height: size.map_or(0, |s| s.height),
            reorder: size.and_then(|s| s.reorder),
            parameters,
        };
        self.send(&mut s, Job::Packet { data, time, key, options })
    }

    /// Não vem mais nada: os quadros que o decodificador guardou saem.
    pub fn finish(&self) {
        let mut s = self.0.lock();
        if s.jobs.is_some() {
            self.send(&mut s, Job::Finish);
            s.waiting = true;
        }
    }

    fn send(&self, s: &mut State, job: Job) -> bool {
        if s.jobs.is_none() {
            let (sender, jobs) = channel();
            let (factory, outlet, shared) = (s.factory.clone(), s.outlet.clone(), self.0.clone());
            self.0.queued.store(0, Ordering::Release);
            let thread = std::thread::Builder::new().name("aylis-packets".into()).spawn(move || Worker::new(factory, outlet, shared).run(&jobs));
            if let Err(e) = thread {
                s.outlet.fire("on_error", EventArgs::Text(e.to_string()));
                return false;
            }
            s.jobs = Some(sender);
        }
        self.0.queued.fetch_add(1, Ordering::AcqRel);
        s.jobs.as_ref().is_some_and(|j| j.send(job).is_ok())
    }

    /// Quantos quadros já saíram.
    pub fn frames(&self) -> u64 {
        self.0.frames.load(Ordering::Relaxed) as u64
    }

    /// O decodificador de agora usa a placa de vídeo.
    pub fn is_hardware(&self) -> bool {
        self.0.hardware.load(Ordering::Relaxed)
    }
}

/// A thread que decodifica.
struct Worker {
    factory: Arc<dyn PacketDecoderFactory>,
    outlet: Outlet,
    shared: Arc<Shared>,
    decoder: Option<Box<dyn PacketDecoder>>,
    /// Com que ele foi aberto.
    options: PacketDecoderOptions,
    /// Os quadros que entraram e não saíram.
    pending: usize,
    /// Quantos saíram do decodificador de agora.
    delivered: usize,
    /// A placa falhou: daqui em diante, o processador.
    cpu_only: bool,
    started: bool,
    last_error: String,
}

impl Worker {
    fn new(factory: Arc<dyn PacketDecoderFactory>, outlet: Outlet, shared: Arc<Shared>) -> Self {
        Self { factory, outlet, shared, decoder: None, options: PacketDecoderOptions::default(), pending: 0, delivered: 0, cpu_only: false, started: false, last_error: String::new() }
    }

    fn run(mut self, jobs: &Receiver<Job>) {
        let mut until = Instant::now();
        loop {
            let job = if self.pending > 0 && Instant::now() < until {
                match jobs.recv_timeout(Duration::from_millis(2)) {
                    Ok(j) => Some(j),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            } else {
                match jobs.recv() {
                    Ok(j) => Some(j),
                    Err(_) => break,
                }
            };
            let result = match job {
                Some(Job::Packet { data, time, key, options }) => {
                    self.shared.queued.fetch_sub(1, Ordering::AcqRel);
                    until = Instant::now() + TAIL;
                    self.packet(&data, time, key, options)
                }
                Some(Job::Finish) => {
                    self.shared.queued.fetch_sub(1, Ordering::AcqRel);
                    self.finish()
                }
                None => Ok(()),
            };
            let result = result.and_then(|()| self.drain(Duration::ZERO));
            if let Err(e) = result {
                self.failed(e);
            }
        }
        self.shared.hardware.store(false, Ordering::Relaxed);
    }

    fn packet(&mut self, data: &[u8], time: f64, key: bool, mut options: PacketDecoderOptions) -> Result<(), String> {
        if key {
            if self.cpu_only {
                options.decode = VideoDecode::Cpu;
            }
            // Outro tamanho ou outros parâmetros: os quadros do antigo saem, e abre um novo.
            if self.decoder.is_some() && self.options != options {
                self.finish()?;
            }
            if self.decoder.is_none() {
                let decoder = self.factory.open(&options)?;
                self.shared.hardware.store(decoder.is_hardware(), Ordering::Relaxed);
                (self.decoder, self.options, self.pending, self.delivered) = (Some(decoder), options, 0, 0);
            }
        }
        // Depois de um erro, só o próximo quadro-chave abre.
        let Some(d) = &mut self.decoder else { return Ok(()) };
        d.set_target(&self.outlet.target());
        d.push(data, time)?;
        self.pending += 1;
        Ok(())
    }

    fn drain(&mut self, wait: Duration) -> Result<(), String> {
        while let Some(d) = &mut self.decoder {
            let Some(frame) = d.next_frame(wait)? else { break };
            self.pending = self.pending.saturating_sub(1);
            self.delivered += 1;
            self.last_error.clear();
            self.outlet.deliver(frame);
            self.shared.frames.fetch_add(1, Ordering::Relaxed);
            if !std::mem::replace(&mut self.started, true) {
                self.outlet.fire("on_start", EventArgs::None);
            }
        }
        Ok(())
    }

    fn finish(&mut self) -> Result<(), String> {
        if let Some(d) = &mut self.decoder {
            d.finish()?;
            self.drain(Duration::from_secs(1))?;
            if self.pending > 0 && self.delivered == 0 {
                return Err(t("o decodificador não entregou nenhum quadro"));
            }
        }
        (self.decoder, self.pending) = (None, 0);
        Ok(())
    }

    /// Recomeça no próximo quadro-chave; o mesmo erro seguido é avisado uma vez.
    fn failed(&mut self, error: String) {
        // A placa abriu, mas não decodifica este vídeo: tenta no processador antes de reclamar.
        let hardware = self.decoder.as_ref().is_some_and(|d| d.is_hardware());
        let retry = hardware && self.delivered == 0 && !self.cpu_only;
        self.cpu_only |= retry;
        (self.decoder, self.pending) = (None, 0);
        self.shared.lock().waiting = true;
        if !retry && self.last_error != error {
            self.outlet.fire("on_error", EventArgs::Text(error.clone()));
            self.last_error = error;
        }
        self.outlet.fire("on_keyframe_needed", EventArgs::None);
    }
}

/// Decodifica o H.264 e o H.265 que o app recebe por pacotes, numa thread própria, e mostra no
/// [`VideoPlayer`] do `target` (ou entrega os quadros ao `on_frame` do código). Não visual; sem
/// pacotes, nada roda.
pub struct VideoPacketDecoder {
    /// O formato dos pacotes (`h264` ou `h265`).
    pub codec: PacketVideoCodec,
    /// Onde decodificar: `auto` e `gpu` tentam a placa e caem no processador; `cpu`, só ele.
    pub decoder: VideoDecode,
    /// Entrega cada quadro o quanto antes (a fonte é ao vivo). Desligado, o decodificador pode
    /// guardar alguns.
    pub low_latency: bool,
    /// O `VideoPlayer` que mostra os quadros.
    pub target: Option<ComponentId>,
    /// O provedor (um `FfmpegPacketDecoder`); vazio: o decodificador do sistema.
    pub provider: Option<ComponentId>,
    shared: Arc<Shared>,
}

impl Default for VideoPacketDecoder {
    fn default() -> Self {
        let state = State {
            codec: PacketVideoCodec::H264,
            decode: VideoDecode::Auto,
            low_latency: true,
            factory: Arc::new(SystemPacketDecoder),
            outlet: Outlet { poster: None, player: None, handler: None },
            parameters: Parameters::default(),
            waiting: true,
            jobs: None,
            closed: false,
        };
        Self {
            codec: PacketVideoCodec::H264,
            decoder: VideoDecode::Auto,
            low_latency: true,
            target: None,
            provider: None,
            shared: Arc::new(Shared { state: Mutex::new(state), queued: AtomicUsize::new(0), frames: AtomicUsize::new(0), hardware: Default::default() }),
        }
    }
}

impl VideoPacketDecoder {
    /// Por onde os pacotes entram, de qualquer thread. `None`: o componente não existe ou o
    /// `provider` não decodifica pacotes (a mensagem vai para o `on_error`).
    pub fn sink(ui: &mut Ui, id: ComponentId) -> Option<PacketDecoderSink> {
        let sink = PacketDecoderSink(ui.get::<VideoPacketDecoder>(id)?.shared.clone());
        match Self::connect(ui, id) {
            Ok(()) => Some(sink),
            Err(e) => {
                ui.fire(id, "on_error", &EventArgs::Text(e));
                None
            }
        }
    }

    /// Recebe cada quadro na thread que decodifica, em pixels (e o `target`, se houver, também).
    pub fn set_frame_handler(ui: &Ui, id: ComponentId, handler: impl Fn(&Frame) + Send + Sync + 'static) {
        if let Some(d) = ui.get::<VideoPacketDecoder>(id) {
            d.shared.restart(|s| s.outlet.handler = Some(Arc::new(handler)));
        }
    }

    /// Liga o destino e o provedor de agora.
    fn connect(ui: &mut Ui, id: ComponentId) -> Result<(), String> {
        let (target, provider) = ui.get::<VideoPacketDecoder>(id).map(|d| (d.target, d.provider)).unwrap_or_default();
        Self::connect_parts(ui, id, target, provider).map(|(factory, player)| {
            if let Some(d) = ui.get::<VideoPacketDecoder>(id) {
                d.plug(ui.poster(), id, factory, player);
            }
        })
    }

    fn connect_parts(ui: &mut Ui, _: ComponentId, target: Option<ComponentId>, provider: Option<ComponentId>) -> Result<(Arc<dyn PacketDecoderFactory>, Option<FrameSink>), String> {
        let player = target.and_then(|t| VideoPlayer::sink(ui, t));
        let Some(provider) = provider else { return Ok((Arc::new(SystemPacketDecoder), player)) };
        let request = PacketDecoderRequest::default();
        ui.send_message(provider, &request);
        let factory = request.0.into_inner().ok_or_else(|| t("o provedor ligado não decodifica vídeo por pacotes"))?;
        Ok((factory, player))
    }

    /// Guarda as ligações; se mudaram, recomeça do próximo quadro-chave.
    fn plug(&self, poster: Poster, id: ComponentId, factory: Arc<dyn PacketDecoderFactory>, player: Option<FrameSink>) {
        let same = {
            let s = self.shared.lock();
            s.outlet.poster.is_some() && s.factory.name() == factory.name() && s.outlet.player.as_ref().map(|p| p.id) == player.as_ref().map(|p| p.id)
        };
        if !same {
            self.shared.restart(|s| {
                s.factory = factory;
                s.outlet.poster = Some((poster, id));
                s.outlet.player = player;
            });
        }
    }
}

impl Drop for VideoPacketDecoder {
    fn drop(&mut self) {
        self.shared.restart(|s| s.closed = true);
    }
}

impl Component for VideoPacketDecoder {
    fn class_name(&self) -> &'static str {
        "VideoPacketDecoder"
    }

    properties! {
        codec: PacketVideoCodec => "Behavior",
        decoder: VideoDecode => "Behavior",
        low_latency: bool => "Behavior",
        target: Option<ComponentId> => "Behavior",
        provider: Option<ComponentId> => "Behavior";
        events: on_start: (), on_keyframe_needed: (), on_error: String
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("write", &[PropKind::String, PropKind::Float], Some(PropKind::Bool)).params(&["packet_base64", "time"]),
            MethodInfo::new("finish", &[], None),
            MethodInfo::new("reset", &[], None),
            MethodInfo::new("frames", &[], Some(PropKind::Int)),
            MethodInfo::new("is_hardware", &[], Some(PropKind::Bool)),
        ];
        METHODS
    }

    /// Pelo nome: os pacotes em base64 (o código usa o [`PacketDecoderSink`]).
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        let sink = PacketDecoderSink(self.shared.clone());
        match method {
            "write" => {
                let packet = bytes_arg(args, 0)?;
                let (factory, player) = Self::connect_parts(ctx.ui, ctx.id, self.target, self.provider)?;
                self.plug(ctx.ui.poster(), ctx.id, factory, player);
                Ok(PropValue::Bool(sink.push(&packet, time_arg(args, 1))))
            }
            "finish" => {
                sink.finish();
                Ok(PropValue::Null)
            }
            "reset" => {
                self.shared.restart(|_| {});
                Ok(PropValue::Null)
            }
            "frames" => Ok(PropValue::Int(sink.frames() as i64)),
            "is_hardware" => Ok(PropValue::Bool(sink.is_hardware())),
            _ => Err(format!("VideoPacketDecoder não tem o método '{method}'")),
        }
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        let (codec, decode, low_latency) = (self.codec, self.decoder, self.low_latency);
        match name {
            "codec" | "decoder" | "low_latency" => self.shared.restart(|s| (s.codec, s.decode, s.low_latency) = (codec, decode, low_latency)),
            // Quem já tem o sink continua: as ligações novas valem na hora.
            "target" | "provider" if self.shared.lock().outlet.poster.is_some() => {
                let id = ctx.id;
                ctx.ui.poster().post_to(id, move |ui| {
                    if let Err(e) = Self::connect(ui, id) {
                        ui.fire(id, "on_error", &EventArgs::Text(e));
                    }
                });
            }
            _ => {}
        }
    }

    fn notification(&mut self, freed: ComponentId) {
        if self.target == Some(freed) {
            self.target = None;
            self.shared.restart(|s| s.outlet.player = None);
        }
        if self.provider == Some(freed) {
            self.provider = None;
            self.shared.restart(|s| s.factory = Arc::new(SystemPacketDecoder));
        }
    }
}
