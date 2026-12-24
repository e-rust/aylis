//! O nível do som e o mudo de cada aparelho do sistema (as saídas e as entradas), como nos
//! medidores das configurações de som: [`AudioLevelsWatch`] no código, [`AudioLevels`] no form. Só
//! lê, e só enquanto alguém observa: o volume e o mudo dos aparelhos não mudam por aqui.
//!
//! No Windows, os medidores do WASAPI, lidos de tempos em tempos (o sistema não avisa o nível). No
//! Linux, pelo protocolo do PulseAudio (o PipeWire atende pelo `pipewire-pulse`): o servidor manda
//! só o pico do monitor de cada saída. Nos outros sistemas, um erro claro: no macOS o medidor pede a
//! gravação de cada saída, e o celular e o navegador não o oferecem.
//!
//! **As entradas medem zero sem alguém gravando delas.** Para medir uma entrada que ninguém usa é
//! preciso abri-la, e isso acende o indicador de microfone em uso e muda o perfil do fone Bluetooth:
//! por isso só as pedidas em `open_inputs` são abertas (o som delas é descartado).

use std::time::Duration;

use aylis_core::{Component, EventArgs, EventCtx, PropKind, PropValue, Ui, properties};

/// Um aparelho de som, o nível e o mudo dele agora.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct AudioLevel {
    /// O id da lista de aparelhos ([`output_devices`](crate::output_devices),
    /// [`input_devices`](crate::input_devices)).
    pub id: String,
    pub name: String,
    pub is_input: bool,
    /// É o padrão do sistema (no sentido dele: entrada ou saída).
    pub is_default: bool,
    /// O pico, de 0 a 1: o do canal mais alto.
    pub peak: f32,
    pub left: f32,
    pub right: f32,
    pub channels: u32,
    pub muted: bool,
}

/// O formato de [`AudioLevel`] nas listas e no evento.
pub const AUDIO_LEVEL_RECORD: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "AudioLevel",
    fields: &[
        ("id", PropKind::String),
        ("name", PropKind::String),
        ("is_input", PropKind::Bool),
        ("is_default", PropKind::Bool),
        ("peak", PropKind::Float),
        ("left", PropKind::Float),
        ("right", PropKind::Float),
        ("channels", PropKind::Int),
        ("muted", PropKind::Bool),
    ],
};

impl aylis_core::EventValue for AudioLevel {
    const ARG: aylis_core::EventArg = aylis_core::EventArg::Value(PropKind::Record(&AUDIO_LEVEL_RECORD));
    fn from_args(args: &EventArgs) -> Option<Self> {
        let text = match args {
            EventArgs::Text(t) | EventArgs::Value(PropValue::String(t)) => t.as_str(),
            _ => return None,
        };
        serde_json::from_str(text).ok()
    }
}

/// O que observar.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioLevelsOptions {
    /// De quanto em quanto tempo o nível é entregue (20 ms a 5 s).
    pub interval: Duration,
    /// As entradas abertas para medir (o nome ou o id; `default`: a padrão; `*`: todas). As outras
    /// só medem enquanto algum programa grava delas. Veja o aviso no começo do módulo.
    pub open_inputs: Vec<String>,
}

impl Default for AudioLevelsOptions {
    fn default() -> Self {
        Self { interval: Duration::from_millis(100), open_inputs: Vec::new() }
    }
}

/// Um nível em milésimos: o ruído abaixo disso não é mudança.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
fn rounded(level: f32) -> f32 {
    (level.clamp(0.0, 1.0) * 1000.0).round() / 1000.0
}

#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
fn asked(open_inputs: &[String], d: &AudioLevel) -> bool {
    open_inputs.iter().map(|n| n.trim()).any(|n| n == "*" || n == d.id || n == d.name || (n == "default" && d.is_default))
}

/// Observa os aparelhos numa thread própria: `changed` recebe a lista na partida e quando o nível, o
/// mudo ou os aparelhos mudam (em silêncio, nada). Soltar o valor para tudo e fecha as entradas.
pub struct AudioLevelsWatch {
    #[cfg(windows)]
    stop: std::sync::mpsc::Sender<windows_levels::Wake>,
    #[cfg(target_os = "linux")]
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl AudioLevelsWatch {
    pub fn start(options: AudioLevelsOptions, changed: Box<dyn FnMut(Result<Vec<AudioLevel>, String>) + Send>) -> Result<Self, String> {
        #[cfg(any(windows, target_os = "linux"))]
        {
            let interval = options.interval.clamp(Duration::from_millis(20), Duration::from_secs(5));
            let options = AudioLevelsOptions { interval, ..options };
            #[cfg(windows)]
            return windows_levels::start(options, changed).map(|stop| Self { stop });
            #[cfg(target_os = "linux")]
            return linux_levels::start(options, changed).map(|stop| Self { stop });
        }
        #[allow(unreachable_code)]
        {
            let _ = (options, changed);
            Err(aylis_core::messages::t("o nível dos aparelhos de som não existe neste sistema"))
        }
    }
}

#[cfg(any(windows, target_os = "linux"))]
impl Drop for AudioLevelsWatch {
    fn drop(&mut self) {
        #[cfg(windows)]
        let _ = self.stop.send(windows_levels::Wake::Stop);
        #[cfg(target_os = "linux")]
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

#[cfg(windows)]
mod windows_levels {
    use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
    use std::time::Duration;

    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, STGM_READ};
    use windows::core::{PCWSTR, implement};

    use super::{AudioLevel, AudioLevelsOptions, asked, rounded};

    /// O que acorda a thread antes da hora.
    pub enum Wake {
        /// Um aparelho entrou, saiu ou virou o padrão.
        Devices,
        Stop,
    }

    /// Avisa a thread quando os aparelhos mudam.
    #[implement(IMMNotificationClient)]
    struct Notices(Sender<Wake>);

    impl IMMNotificationClient_Impl for Notices_Impl {
        fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows::core::Result<()> {
            let _ = self.0.send(Wake::Devices);
            Ok(())
        }
        fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
            let _ = self.0.send(Wake::Devices);
            Ok(())
        }
        fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
            let _ = self.0.send(Wake::Devices);
            Ok(())
        }
        fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> windows::core::Result<()> {
            let _ = self.0.send(Wake::Devices);
            Ok(())
        }
        fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
            Ok(())
        }
    }

    struct Meter {
        device: AudioLevel,
        meter: IAudioMeterInformation,
        volume: Option<IAudioEndpointVolume>,
        /// A entrada aberta para medir (fecha ao soltar).
        _open: Option<OpenInput>,
    }

    /// Uma entrada aberta sem ler o som: o sistema descarta o que sobra, e o medidor anda.
    struct OpenInput(IAudioClient);

    impl OpenInput {
        fn new(device: &IMMDevice) -> windows::core::Result<Self> {
            // SAFETY: chamadas COM em objetos vivos; o formato devolvido pelo sistema vale até o
            // `CoTaskMemFree`, depois do último uso.
            unsafe {
                let client = device.Activate::<IAudioClient>(CLSCTX_ALL, None)?;
                let format = client.GetMixFormat()?;
                let ready = client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 2_000_000, 0, format, None);
                CoTaskMemFree(Some(format as *const _));
                ready?;
                client.Start()?;
                Ok(Self(client))
            }
        }
    }

    impl Drop for OpenInput {
        fn drop(&mut self) {
            // SAFETY: o cliente está vivo; parar um que o sistema já derrubou só devolve erro.
            let _ = unsafe { self.0.Stop() };
        }
    }

    /// Os medidores de todos os aparelhos ligados.
    fn meters(enumerator: &IMMDeviceEnumerator, open_inputs: &[String]) -> windows::core::Result<Vec<Meter>> {
        let mut out: Vec<Meter> = Vec::new();
        for (flow, is_input) in [(eRender, false), (eCapture, true)] {
            let default = crate::win_audio::default_endpoint_ids(is_input).0;
            // SAFETY: chamadas COM com parâmetros válidos, em objetos vivos; a cadeia do id é
            // liberada depois de copiada, como pede o `GetId`.
            unsafe {
                let list = enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
                for i in 0..list.GetCount()? {
                    let Ok(device) = list.Item(i) else { continue };
                    let Ok(raw) = device.GetId() else { continue };
                    let native = raw.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(raw.0 as *const _));
                    // O mesmo id da lista de aparelhos.
                    let id = cpal::DeviceId::new(cpal::HostId::Wasapi, native.clone()).to_string();
                    if out.iter().any(|m| m.device.id == id) {
                        continue; // numa troca rápida, o sistema repete o aparelho
                    }
                    let Ok(meter) = device.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None) else { continue };
                    let name = device.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(&PKEY_Device_FriendlyName)).map(|v| v.to_string()).unwrap_or_default();
                    let info = AudioLevel { is_default: default.as_deref() == Some(&native), id, name, is_input, ..Default::default() };
                    let open = (is_input && asked(open_inputs, &info)).then(|| OpenInput::new(&device).ok()).flatten();
                    out.push(Meter { device: info, meter, volume: device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok(), _open: open });
                }
            }
        }
        Ok(out)
    }

    impl Meter {
        /// O nível e o mudo de agora. `None`: o aparelho saiu.
        fn read(&self) -> Option<AudioLevel> {
            let mut out = self.device.clone();
            let mut peaks = [0f32; 32];
            // SAFETY: chamadas COM em objetos vivos; o vetor tem lugar para os canais pedidos.
            unsafe {
                let channels = self.meter.GetMeteringChannelCount().ok()?;
                out.channels = channels;
                let list = &mut peaks[..(channels as usize).min(32)];
                if channels >= 2 && channels <= 32 && self.meter.GetChannelsPeakValues(list).is_ok() {
                    (out.left, out.right) = (rounded(list[0]), rounded(list[1]));
                    out.peak = rounded(list.iter().copied().fold(0.0, f32::max));
                } else {
                    let peak = rounded(self.meter.GetPeakValue().ok()?);
                    (out.peak, out.left, out.right) = (peak, peak, peak);
                }
                out.muted = self.volume.as_ref().and_then(|v| v.GetMute().ok()).is_some_and(|m| m.as_bool());
            }
            Some(out)
        }
    }

    /// Espera o próximo passo. `false`: é para parar.
    fn wait(wake: &Receiver<Wake>, time: Duration, stale: &mut bool) -> bool {
        match wake.recv_timeout(time) {
            Ok(Wake::Stop) | Err(RecvTimeoutError::Disconnected) => return false,
            Ok(Wake::Devices) => *stale = true,
            Err(RecvTimeoutError::Timeout) => return true,
        }
        // Os avisos vêm em rajada, e o aparelho novo ainda está se apresentando.
        std::thread::sleep(Duration::from_millis(300));
        !wake.try_iter().any(|w| matches!(w, Wake::Stop))
    }

    pub fn start(options: AudioLevelsOptions, mut changed: Box<dyn FnMut(Result<Vec<AudioLevel>, String>) + Send>) -> Result<Sender<Wake>, String> {
        let (sender, wake) = channel();
        let notices = sender.clone();
        std::thread::Builder::new()
            .name("aylis-audio-levels".into())
            .spawn(move || {
                // SAFETY: o COM desta thread, solto no fim, depois de todos os objetos (o `run`
                // acaba antes).
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }
                if let Err(e) = run(&options, &wake, notices, &mut *changed) {
                    changed(Err(e.message()));
                }
                // SAFETY: par do `CoInitializeEx` acima.
                unsafe { CoUninitialize() };
            })
            .map_err(|e| e.to_string())?;
        Ok(sender)
    }

    fn run(options: &AudioLevelsOptions, wake: &Receiver<Wake>, notices: Sender<Wake>, changed: &mut dyn FnMut(Result<Vec<AudioLevel>, String>)) -> windows::core::Result<()> {
        // SAFETY: cria o objeto do sistema com os parâmetros documentados.
        let enumerator: IMMDeviceEnumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
        let client: IMMNotificationClient = Notices(notices).into();
        // SAFETY: o `client` vive até o `Unregister` do fim desta função.
        unsafe { enumerator.RegisterEndpointNotificationCallback(&client)? };
        let mut list = Vec::new();
        let mut last = None;
        let mut stale = true;
        loop {
            if std::mem::take(&mut stale) {
                // Os antigos saem antes: a entrada aberta não fica aberta duas vezes.
                list.clear();
                list = meters(&enumerator, &options.open_inputs).unwrap_or_default();
            }
            let now: Vec<_> = list.iter().filter_map(Meter::read).collect();
            // Um aparelho parou de responder: a lista venceu (o aviso pode vir depois).
            if now.len() != list.len() {
                stale = true;
            }
            if last.as_ref() != Some(&now) {
                changed(Ok(now.clone()));
                last = Some(now);
            }
            let time = if stale { Duration::from_millis(500) } else { options.interval };
            if !wait(wake, time, &mut stale) {
                break;
            }
        }
        // SAFETY: o mesmo `client` registrado acima.
        unsafe { enumerator.UnregisterEndpointNotificationCallback(&client) }
    }
}

#[cfg(target_os = "linux")]
mod linux_levels {
    use std::collections::HashMap;
    use std::ffi::CString;
    use std::io::Cursor;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    use pulseaudio::protocol::{self, ChannelMap, ChannelPosition, Command, Prop, SampleFormat, SampleSpec, SubscriptionMask, TagStructRead, TagStructReader};

    use super::{AudioLevel, AudioLevelsOptions, asked, rounded};
    use crate::app_audio::{Conn, read_packet, readable};

    /// Um aparelho e a fonte de onde sai o nível dele (o monitor, numa saída).
    struct Device {
        info: AudioLevel,
        source: Option<u32>,
    }

    fn devices(query: &mut Conn) -> Result<Vec<Device>, String> {
        let server: protocol::ServerInfo = query.ask(Command::GetServerInfo)?;
        let sinks: protocol::SinkInfoList = query.ask(Command::GetSinkInfoList)?;
        let sources: protocol::SourceInfoList = query.ask(Command::GetSourceInfoList)?;
        let info = |name: &CString, description: &Option<CString>, is_input, default: &Option<CString>, channels: u8, muted| AudioLevel {
            id: cpal::DeviceId::new(cpal::HostId::PulseAudio, name.to_string_lossy()).to_string(),
            name: description.as_ref().unwrap_or(name).to_string_lossy().into_owned(),
            is_input,
            is_default: default.as_ref() == Some(name),
            channels: u32::from(channels),
            muted,
            ..Default::default()
        };
        let outputs = sinks.iter().map(|s| Device { info: info(&s.name, &s.description, false, &server.default_sink_name, s.sample_spec.channels, s.muted), source: s.monitor_source_index });
        let inputs = sources
            .iter()
            .filter(|s| s.monitor_of_sink_index.is_none())
            .map(|s| Device { info: info(&s.name, &s.description, true, &server.default_source_name, s.sample_spec.channels, s.muted), source: Some(s.index) });
        Ok(outputs.chain(inputs).collect())
    }

    /// Pede ao servidor os picos da fonte, 25 por segundo, sem segurar o aparelho acordado.
    fn listen(conn: &mut Conn, source: u32) -> Result<u32, String> {
        let mut params = protocol::RecordStreamParams {
            sample_spec: SampleSpec { format: SampleFormat::Float32Le, channels: 2, sample_rate: 25 },
            channel_map: ChannelMap::new([ChannelPosition::FrontLeft, ChannelPosition::FrontRight]),
            source_index: Some(source),
            buffer_attr: protocol::stream::BufferAttr { max_length: u32::MAX, target_length: u32::MAX, pre_buffering: u32::MAX, minimum_request_length: u32::MAX, fragment_size: 8 },
            ..Default::default()
        };
        params.flags.peak_detect = true;
        params.flags.adjust_latency = true;
        params.flags.no_move = true;
        params.flags.no_inhibit_auto_suspend = true;
        params.props.set(Prop::MediaName, CString::new("aylis").unwrap_or_default());
        conn.send(&Command::CreateRecordStream(params))
    }

    /// Os picos que chegam: um por fonte, com o maior desde a última leitura.
    struct Peaks {
        conn: Conn,
        pending: HashMap<u32, u32>,
        channels: HashMap<u32, u32>,
        peaks: HashMap<u32, [f32; 2]>,
        /// Os aparelhos mudaram.
        stale: bool,
    }

    impl Peaks {
        /// Uma conexão nova, com os avisos e um medidor por fonte (fechá-la fecha todos).
        fn open(sources: &[u32]) -> Result<Self, String> {
            let mut conn = Conn::open("aylis")?;
            conn.send(&Command::Subscribe(SubscriptionMask::SINK | SubscriptionMask::SOURCE | SubscriptionMask::SERVER))?;
            protocol::read_ack_message(&mut conn.sock).map_err(|e| e.to_string())?;
            let mut pending = HashMap::new();
            for &s in sources {
                pending.insert(listen(&mut conn, s)?, s);
            }
            Ok(Self { conn, pending, channels: HashMap::new(), peaks: HashMap::new(), stale: false })
        }

        fn read(&mut self) -> Result<(), String> {
            let (descriptor, payload) = read_packet(&mut self.conn.sock)?;
            if descriptor.channel != u32::MAX {
                if let Some(source) = self.channels.get(&descriptor.channel) {
                    let slot = self.peaks.entry(*source).or_default();
                    for (i, b) in payload.chunks_exact(4).enumerate() {
                        slot[i % 2] = slot[i % 2].max(f32::from_le_bytes([b[0], b[1], b[2], b[3]]).abs());
                    }
                }
                return Ok(());
            }
            let mut cursor = Cursor::new(payload);
            let Ok((seq, command)) = Command::read_tag_prefixed(&mut cursor, self.conn.version) else { return Ok(()) };
            match command {
                Command::Reply => {
                    if let Some(source) = self.pending.remove(&seq) {
                        let mut ts = TagStructReader::new(&mut cursor, self.conn.version);
                        if let Ok(reply) = protocol::CreateRecordStreamReply::read(&mut ts, self.conn.version) {
                            self.channels.insert(reply.channel, source);
                        }
                    }
                }
                Command::Error(_) => {
                    self.pending.remove(&seq);
                }
                Command::RecordStreamKilled(channel) => {
                    self.channels.remove(&channel);
                }
                Command::SubscribeEvent(_) => self.stale = true,
                _ => {}
            }
            Ok(())
        }
    }

    fn sources_of(list: &[Device], open_inputs: &[String]) -> Vec<u32> {
        list.iter().filter(|d| !d.info.is_input || asked(open_inputs, &d.info)).filter_map(|d| d.source).collect()
    }

    pub fn start(options: AudioLevelsOptions, mut changed: Box<dyn FnMut(Result<Vec<AudioLevel>, String>) + Send>) -> Result<Arc<AtomicBool>, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let quit = stop.clone();
        std::thread::Builder::new()
            .name("aylis-audio-levels".into())
            .spawn(move || {
                while !quit.load(Ordering::Relaxed) {
                    let Err(e) = run(&options, &quit, &mut *changed) else { return };
                    // O servidor reiniciou (ou não há): avisa e tenta de novo daqui a pouco.
                    changed(Err(e));
                    for _ in 0..30 {
                        if quit.load(Ordering::Relaxed) {
                            return;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(stop)
    }

    fn run(options: &AudioLevelsOptions, quit: &AtomicBool, changed: &mut dyn FnMut(Result<Vec<AudioLevel>, String>)) -> Result<(), String> {
        let mut query = Conn::open("aylis")?;
        let mut list = devices(&mut query)?;
        let mut sources = sources_of(&list, &options.open_inputs);
        let mut peaks = Peaks::open(&sources)?;
        let mut last = None;
        let mut due = Instant::now();
        while !quit.load(Ordering::Relaxed) {
            let left = due.saturating_duration_since(Instant::now());
            if !left.is_zero() {
                if readable(&peaks.conn.sock, left.min(Duration::from_millis(100))) {
                    peaks.read()?;
                }
                continue;
            }
            due = Instant::now() + options.interval;
            if std::mem::take(&mut peaks.stale) {
                list = devices(&mut query)?;
                let fresh = sources_of(&list, &options.open_inputs);
                if fresh != sources {
                    peaks = Peaks::open(&fresh)?;
                    sources = fresh;
                }
            }
            let taken = std::mem::take(&mut peaks.peaks);
            // Sem amostra nesta volta (o intervalo é menor que o do servidor), vale a de antes.
            let before: Vec<AudioLevel> = last.clone().unwrap_or_default();
            let now: Vec<AudioLevel> = list
                .iter()
                .map(|d| {
                    let mut info = d.info.clone();
                    let peak = d.source.and_then(|s| taken.get(&s)).copied();
                    let fast = options.interval < Duration::from_millis(80);
                    let [left, right] = peak.or_else(|| before.iter().find(|b| fast && b.id == info.id).map(|b| [b.left, b.right])).unwrap_or_default();
                    (info.left, info.right) = (rounded(left), rounded(right));
                    info.peak = info.left.max(info.right);
                    info
                })
                .collect();
            if last.as_ref() != Some(&now) {
                changed(Ok(now.clone()));
                last = Some(now);
            }
        }
        Ok(())
    }
}

/// O nível e o mudo de cada aparelho de som do sistema, para medidores e para avisar "o microfone
/// está mudo no sistema". Não visual; só trabalha com `active`.
#[derive(Default)]
pub struct AudioLevels {
    /// Observa os aparelhos. Desligado, nada roda.
    pub active: bool,
    /// De quanto em quanto tempo o nível é entregue, em ms (0: 100).
    pub interval_ms: u32,
    /// As entradas abertas para medir, uma por linha: o nome ou o id, `default` ou `*` (todas). As
    /// outras só medem enquanto algum programa grava delas. Abrir uma entrada acende o indicador de
    /// microfone em uso.
    pub open_inputs: Vec<String>,
    levels: Vec<AudioLevel>,
    watch: Option<AudioLevelsWatch>,
    /// A observação de agora: o que uma anterior ainda tinha para entregar não vale.
    round: u64,
}

impl AudioLevels {
    /// Os aparelhos e os níveis de agora.
    pub fn list(ui: &Ui, id: aylis_core::ComponentId) -> Vec<AudioLevel> {
        ui.get::<AudioLevels>(id).map(|a| a.levels.clone()).unwrap_or_default()
    }

    fn levels_json(&self) -> String {
        serde_json::to_string(&self.levels).unwrap_or_else(|_| "[]".into())
    }

    fn set_levels_json(&mut self, _: String) {}

    fn sync(&mut self, ctx: &mut EventCtx<'_>) {
        self.watch = None;
        self.round += 1;
        if !self.active || ctx.ui.design_mode() {
            self.levels.clear();
            return;
        }
        let (poster, id, round) = (ctx.ui.poster(), ctx.id, self.round);
        let interval = if self.interval_ms == 0 { 100 } else { self.interval_ms };
        let options = AudioLevelsOptions { interval: Duration::from_millis(u64::from(interval)), open_inputs: self.open_inputs.clone() };
        let changed = Box::new(move |list| {
            poster.post(move |ui| Self::take(ui, id, round, list));
        });
        match AudioLevelsWatch::start(options, changed) {
            Ok(w) => self.watch = Some(w),
            Err(e) => ctx.fire("on_error", EventArgs::Text(e)),
        }
    }

    /// A lista nova: guarda e avisa, primeiro o mudo que mudou.
    fn take(ui: &mut Ui, id: aylis_core::ComponentId, round: u64, list: Result<Vec<AudioLevel>, String>) {
        let Some(me) = ui.get_mut::<AudioLevels>(id).filter(|a| a.round == round && a.active) else { return };
        match list {
            Ok(list) => {
                let old = std::mem::replace(&mut me.levels, list);
                let muted: Vec<String> =
                    me.levels.iter().filter(|n| old.iter().any(|o| o.id == n.id && o.muted != n.muted)).filter_map(|n| serde_json::to_string(n).ok()).collect();
                for m in muted {
                    ui.fire(id, "on_mute_change", &EventArgs::Text(m));
                }
                ui.fire(id, "on_levels_change", &EventArgs::None);
            }
            Err(e) => {
                ui.fire(id, "on_error", &EventArgs::Text(e));
            }
        }
    }
}

impl Component for AudioLevels {
    fn class_name(&self) -> &'static str {
        "AudioLevels"
    }

    properties! {
        active: bool => "Behavior",
        interval_ms: u32 [min(0.0), max(5000.0)] => "Behavior",
        open_inputs: Vec<String> => "Behavior";
        events: on_levels_change: (), on_mute_change: AudioLevel, on_error: String;
        computed: levels: String as RecordList(&AUDIO_LEVEL_RECORD) => levels_json / set_levels_json
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if matches!(name, "active" | "interval_ms" | "open_inputs") && (self.active || self.watch.is_some()) {
            self.sync(ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    fn device(id: &str, muted: bool) -> AudioLevel {
        AudioLevel { id: id.into(), name: format!("Aparelho {id}"), muted, ..Default::default() }
    }

    #[test]
    fn chooses_the_inputs_to_open() {
        let d = AudioLevel { is_default: true, ..device("wasapi:a", false) };
        for name in ["*", "default", "wasapi:a", " Aparelho wasapi:a "] {
            assert!(asked(&[name.into()], &d), "{name}");
        }
        assert!(!asked(&["default".into()], &device("b", false)));
        assert!(!asked(&[], &d), "por conta própria, nenhuma");
    }

    /// O mudo que muda avisa com o aparelho; o nível, só a lista; o que sobra de uma observação
    /// desligada não chega.
    #[test]
    fn tells_which_device_was_muted() {
        let mut ui = Ui::new();
        ui.register_class::<AudioLevels>("Media");
        let id = ui.create("AudioLevels", None).unwrap();
        let log = Arc::new(Mutex::new(Vec::<String>::new()));
        for event in ["on_mute_change", "on_levels_change"] {
            let log = log.clone();
            ui.on(id, event, move |_, _, args| {
                let text = <AudioLevel as aylis_core::EventValue>::from_args(args).map(|d| format!("{} {}", d.id, d.muted));
                log.lock().unwrap().push(text.unwrap_or_else(|| event.into()));
            });
        }
        {
            let me = ui.get_mut::<AudioLevels>(id).unwrap();
            (me.active, me.round) = (true, 7);
        }
        AudioLevels::take(&mut ui, id, 7, Ok(vec![device("a", false), device("b", true)]));
        AudioLevels::take(&mut ui, id, 7, Ok(vec![device("a", true), device("b", true)]));
        AudioLevels::take(&mut ui, id, 6, Ok(vec![device("a", false)]));
        assert_eq!(*log.lock().unwrap(), ["on_levels_change", "a true", "on_levels_change"]);
        assert_eq!(AudioLevels::list(&ui, id).len(), 2);
        assert!(ui.get_prop(id, "levels").unwrap().to_str().unwrap().contains("\"muted\":true"));
    }
}
