//! Saídas de áudio: a lista do sistema ([`output_devices`]), a escolha de uma ou várias
//! (`output` nos players: [`parse_outputs`]) e a fila que alimenta cada uma ([`Sink`]).
//!
//! Várias saídas tocam o mesmo som sincronizado: cada uma tem a sua fila e o seu conversor,
//! e o conversor corrige devagar a taxa pela fila (o relógio de cada placa anda um pouco
//! diferente). `volume` e `delay` (ms) por saída calibram, por exemplo, um fone Bluetooth.
//!
//! Android: escolhe a saída, mas só usa a primeira da lista.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Uma saída de áudio do sistema.
#[derive(Clone, Debug, PartialEq)]
pub struct OutputDevice {
    pub name: String,
    /// O id do sistema, que não muda quando o nome muda (também serve no `output`).
    pub id: String,
    /// A saída padrão do sistema.
    pub is_default: bool,
    /// A saída padrão das chamadas (o Windows separa as duas; nas outras plataformas, `false`).
    pub is_communications: bool,
    pub channels: u16,
    pub sample_rate: u32,
}

/// As saídas de áudio do sistema (a padrão e a de comunicação marcadas).
pub fn output_devices() -> Vec<OutputDevice> {
    use cpal::traits::{DeviceTrait, HostTrait};
    let host = cpal::default_host();
    #[cfg(windows)]
    let (default_id, communications_id) = crate::win_audio::default_endpoint_ids(false);
    #[cfg(not(windows))]
    let (default_id, communications_id): (Option<String>, Option<String>) =
        (host.default_output_device().and_then(|d| d.id().ok()).map(|i| i.id().to_string()), None);
    let Ok(devices) = host.output_devices() else { return Vec::new() };
    devices
        .filter_map(|d| {
            let name = d.description().ok()?.name().to_string();
            let config = d.default_output_config().ok()?;
            let raw = d.id().ok();
            let native = raw.as_ref().map(|i| i.id().to_string());
            Some(OutputDevice {
                is_default: native.is_some() && native == default_id,
                is_communications: native.is_some() && native == communications_id,
                id: raw.map(|i| i.to_string()).unwrap_or_else(|| name.clone()),
                name,
                channels: config.channels(),
                sample_rate: config.sample_rate(),
            })
        })
        .collect()
}

/// O registro de uma saída no acesso tipado (a lista do `output` dos players, do `Sound`, do
/// `AudioMixer` e o `monitor` do `Microphone`): `[{"name": "Fone BT", "volume": 0.8,
/// "delay_ms": 180}]`.
pub const OUTPUT_SPEC_RECORD: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "OutputSpec",
    fields: &[("name", aylis_core::PropKind::String), ("volume", aylis_core::PropKind::Float), ("delay_ms", aylis_core::PropKind::Float)],
};

/// Uma saída escolhida, com o volume (0 a 2) e o atraso (ms) dela. Nome vazio: a padrão.
#[derive(Clone, Debug, PartialEq)]
pub struct OutputSpec {
    pub name: String,
    pub volume: f32,
    pub delay_ms: f32,
}

impl OutputSpec {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), volume: 1.0, delay_ms: 0.0 }
    }
}

/// Lê a propriedade `output`: a lista de [`OUTPUT_SPEC_RECORD`] em JSON, cada saída com o
/// `volume` (sem ele, 1) e o `delay_ms` opcionais. Vazio, `[]` ou JSON inválido: só a saída
/// padrão.
///
/// `[{"name": "Alto-falantes"}, {"name": "Fone BT", "volume": 0.8, "delay_ms": 180}]`
pub fn parse_outputs(text: &str) -> Vec<OutputSpec> {
    let items = match serde_json::from_str::<serde_json::Value>(text) {
        Ok(serde_json::Value::Array(items)) => items,
        _ => Vec::new(),
    };
    let number = |j: &serde_json::Value| j.as_f64().map(|v| v as f32).filter(|v| v.is_finite());
    let mut specs: Vec<OutputSpec> = items
        .iter()
        .filter(|j| j.is_object())
        .map(|j| {
            let mut spec = OutputSpec::new(j["name"].as_str().unwrap_or_default().trim());
            if let Some(v) = number(&j["volume"]) {
                spec.volume = v.clamp(0.0, 2.0);
            }
            if let Some(v) = number(&j["delay_ms"]) {
                spec.delay_ms = v.clamp(0.0, 5_000.0);
            }
            spec
        })
        .collect();
    if specs.is_empty() {
        specs.push(OutputSpec::new(""));
    }
    // Android: o sistema toca numa saída por vez.
    if cfg!(target_os = "android") {
        specs.truncate(1);
    }
    specs
}

/// Escreve a lista no formato de [`parse_outputs`] (só o que difere do padrão).
pub fn format_outputs(specs: &[OutputSpec]) -> String {
    let items: Vec<serde_json::Value> = specs
        .iter()
        .map(|s| {
            let mut o = serde_json::Map::new();
            o.insert("name".into(), s.name.clone().into());
            if s.volume != 1.0 {
                o.insert("volume".into(), serde_json::json!(s.volume as f64));
            }
            if s.delay_ms != 0.0 {
                o.insert("delay_ms".into(), serde_json::json!(s.delay_ms as f64));
            }
            serde_json::Value::Object(o)
        })
        .collect();
    serde_json::Value::Array(items).to_string()
}

/// A fila de uma saída aberta: quem toca põe amostras (no formato dela); o sistema tira.
pub struct SinkQueue {
    pub queue: Mutex<VecDeque<f32>>,
    /// Tira da fila (pausado: silêncio, e a fila fica como está).
    pub playing: AtomicBool,
    /// Quadros tocados desde [`reset`](Self::reset) (entregues ao sistema; o que já saiu no
    /// alto-falante é o [`heard_frames`](Self::heard_frames)).
    pub played: AtomicU64,
    pub rate: u32,
    pub channels: u16,
    /// Quanto o sistema diz que leva da entrega ao alto-falante (ns).
    latency_ns: AtomicU64,
    /// O instante ([`monotonic_ns`](crate::monotonic_ns)) da última entrega e o `played` antes
    /// dela (o bloco entregue começa a tocar depois da latência): entre duas entregas, o relógio
    /// anda pelo tempo.
    delivered_ns: AtomicU64,
    delivered_frames: AtomicU64,
}

impl SinkQueue {
    /// Quantos quadros esperam na fila.
    pub fn queued_frames(&self) -> usize {
        self.queue.lock().map_or(0, |q| q.len()) / self.channels.max(1) as usize
    }

    fn new(rate: u32, channels: u16) -> Self {
        Self {
            queue: Mutex::new(VecDeque::new()),
            playing: AtomicBool::new(false),
            played: AtomicU64::new(0),
            rate,
            channels,
            latency_ns: AtomicU64::new(0),
            delivered_ns: AtomicU64::new(0),
            delivered_frames: AtomicU64::new(0),
        }
    }

    /// A latência da saída (s): da entrega ao alto-falante, como o sistema diz (0: não disse).
    pub fn latency_seconds(&self) -> f64 {
        self.latency_ns.load(Ordering::Relaxed) as f64 / 1e9
    }

    /// Os quadros que já saíram no alto-falante desde o [`reset`](Self::reset): os entregues,
    /// andando pelo tempo desde a última entrega, menos a latência (o relógio de um player).
    pub fn heard_frames(&self) -> u64 {
        heard(
            self.delivered_frames.load(Ordering::Relaxed),
            self.delivered_ns.load(Ordering::Relaxed),
            crate::monotonic_ns(),
            self.latency_ns.load(Ordering::Relaxed),
            self.rate,
            self.playing.load(Ordering::Relaxed),
        )
        .min(self.played.load(Ordering::Relaxed))
    }

    /// Anota uma entrega ao sistema: a latência dele, o instante e o que tinha tocado antes do
    /// bloco entregue.
    fn delivered(&self, latency_ns: Option<u64>, before: u64) {
        if let Some(l) = latency_ns {
            self.latency_ns.store(l, Ordering::Relaxed);
        }
        // Uma entrega sem som novo (a fila vazia) não recomeça o relógio: o que foi entregue
        // antes continua saindo até o fim.
        if before == self.played.load(Ordering::Relaxed) && before != 0 {
            return;
        }
        self.delivered_frames.store(before, Ordering::Relaxed);
        self.delivered_ns.store(crate::monotonic_ns(), Ordering::Relaxed);
    }

    /// Esvazia a fila, zera o contador e põe `delay_ms` de silêncio na frente.
    pub fn reset(&self, delay_ms: f32) {
        if let Ok(mut q) = self.queue.lock() {
            q.clear();
            let frames = (self.rate as f32 * delay_ms / 1000.0) as usize;
            q.extend(std::iter::repeat_n(0.0, frames * self.channels as usize));
        }
        self.played.store(0, Ordering::Relaxed);
        self.delivered_frames.store(0, Ordering::Relaxed);
        self.delivered_ns.store(crate::monotonic_ns(), Ordering::Relaxed);
    }
}

/// O que já saiu no alto-falante: o entregue até `at_ns`, mais o tempo desde então (tocando),
/// menos a latência.
fn heard(delivered: u64, at_ns: u64, now_ns: u64, latency_ns: u64, rate: u32, playing: bool) -> u64 {
    let since = if playing && at_ns > 0 { now_ns.saturating_sub(at_ns) } else { 0 };
    let ahead = (since as f64 * f64::from(rate) / 1e9) as u64;
    let behind = (latency_ns as f64 * f64::from(rate) / 1e9) as u64;
    (delivered + ahead).saturating_sub(behind)
}

/// Uma saída aberta. O fluxo do sistema vive na thread que abriu (não é `Send` em todo
/// sistema); a fila é compartilhada.
pub struct Sink {
    _stream: cpal::Stream,
    pub queue: Arc<SinkQueue>,
}

/// Procura a saída pelo nome ou pelo id do sistema (vazio: a padrão).
pub(crate) fn find_output(name: &str) -> Option<cpal::Device> {
    use cpal::traits::{DeviceTrait, HostTrait};
    let host = cpal::default_host();
    if name.is_empty() {
        return host.default_output_device();
    }
    host.output_devices().ok()?.find(|d| d.description().is_ok_and(|n| n.name() == name) || d.id().is_ok_and(|i| i.to_string() == name))
}

impl Sink {
    /// Abre a saída `name` (vazio: a padrão do sistema), começando pausada.
    pub fn open(name: &str) -> Result<Sink, String> {
        use cpal::traits::{DeviceTrait, StreamTrait};
        let Some(device) = find_output(name) else {
            return Err(if name.is_empty() { aylis_core::messages::t("nenhuma saída de áudio") } else { format!("{}: {name}", aylis_core::messages::t("saída de áudio não encontrada")) });
        };
        let config = device.default_output_config().map_err(|e| format!("saída de áudio: {e}"))?;
        let queue = Arc::new(SinkQueue::new(config.sample_rate(), config.channels()));
        #[cfg_attr(not(target_os = "linux"), allow(unused_mut))]
        let mut stream_config: cpal::StreamConfig = config.clone().into();
        // O PulseAudio sem tamanho pedido guarda ~2 s na frente (o player saía 2 s atrás do
        // relógio e da imagem): 40 ms, em blocos de 20.
        #[cfg(target_os = "linux")]
        if cpal::default_host().id() == cpal::HostId::PulseAudio {
            stream_config.buffer_size = cpal::BufferSize::Fixed(config.sample_rate() / 50);
        }
        let channels = config.channels().max(1) as usize;
        // O callback do sistema tira amostras da fila (silêncio se faltar ou estiver pausado).
        let fill = {
            let shared = queue.clone();
            move |out: &mut dyn FnMut(usize, f32), len: usize, info: &cpal::OutputCallbackInfo| {
                let playing = shared.playing.load(Ordering::Relaxed);
                let mut taken = 0;
                if let Ok(mut q) = shared.queue.lock() {
                    for i in 0..len {
                        let s = if playing { q.pop_front().inspect(|_| taken += 1).unwrap_or(0.0) } else { 0.0 };
                        out(i, s);
                    }
                } else {
                    (0..len).for_each(|i| out(i, 0.0));
                }
                let before = shared.played.fetch_add((taken / channels) as u64, Ordering::Relaxed);
                // A distância entre esta entrega e o alto-falante, que o sistema diz.
                let t = info.timestamp();
                shared.delivered(Some(t.playback.duration_since(t.callback).as_nanos() as u64), before);
            }
        };
        let error = |e| aylis_core::stderr_line!("aylis-media: erro de áudio: {e}");
        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => device.build_output_stream(
                stream_config,
                move |d: &mut [f32], info: &cpal::OutputCallbackInfo| {
                    let n = d.len();
                    fill(&mut |i, s| d[i] = s, n, info)
                },
                error,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_output_stream(
                stream_config,
                move |d: &mut [i16], info: &cpal::OutputCallbackInfo| {
                    let n = d.len();
                    fill(&mut |i, s| d[i] = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16, n, info)
                },
                error,
                None,
            ),
            cpal::SampleFormat::U16 => device.build_output_stream(
                stream_config,
                move |d: &mut [u16], info: &cpal::OutputCallbackInfo| {
                    let n = d.len();
                    fill(&mut |i, s| d[i] = ((s.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32) as u16, n, info)
                },
                error,
                None,
            ),
            other => return Err(format!("formato de saída {other:?} não suportado")),
        };
        let stream = stream.map_err(|e| format!("saída de áudio: {e}"))?;
        stream.play().map_err(|e| format!("saída de áudio: {e}"))?;
        Ok(Sink { _stream: stream, queue })
    }
}

/// O fator de correção da taxa de uma saída pela fila dela: fila acima do alvo (a placa
/// anda mais devagar) produz um pouco menos; abaixo, um pouco mais. No máximo 0,5%.
pub(crate) fn drift_correction(queued_frames: f64, target_frames: f64, rate: f64) -> f64 {
    let error = (queued_frames - target_frames) / rate.max(1.0); // segundos
    1.0 + (error * 0.02).clamp(-0.005, 0.005)
}

/// Um ponto de escuta: recebe uma cópia do som (48 kHz, estéreo, ou o formato pedido em
/// [`Tap::with_format`]) de um player ou de uma entrada, para o [`AudioMixer`](crate::AudioMixer). Guarda no máximo 1 s, ou o limite de
/// [`Tap::with_limit`] (sem limite: quem grava ou manda pela rede tira no próprio ritmo).
#[derive(Clone)]
pub struct Tap {
    inner: Arc<TapBuffer>,
}

pub(crate) struct TapBuffer {
    queue: Mutex<VecDeque<f32>>,
    /// O instante ([`monotonic_ns`](crate::monotonic_ns)) do fim do que está na fila, quando
    /// quem produz o som sabe (0: não sabe).
    end_ns: AtomicU64,
    /// Quantas amostras guarda no máximo (`None`: todas).
    limit: Option<usize>,
    /// O formato em que o som é entregue.
    rate: u32,
    channels: u16,
}

impl Default for Tap {
    fn default() -> Self {
        Self::with_limit(Some(1.0))
    }
}

/// O formato dos pontos de escuta e do mixer.
pub const MIX_RATE: u32 = 48_000;
pub const MIX_CHANNELS: u16 = 2;

impl Tap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Um ponto que guarda no máximo `seconds` (`None`: tudo, até alguém tirar).
    pub fn with_limit(seconds: Option<f64>) -> Self {
        Self::with_format(seconds, MIX_RATE, MIX_CHANNELS)
    }

    /// Um ponto que entrega o som em outra taxa e outros canais (16 kHz em mono para o
    /// reconhecimento de fala, 8 kHz para a telefonia): quem produz o som reamostra. O
    /// [`AudioMixer`](crate::AudioMixer) só mistura os de 48 kHz em estéreo.
    pub fn with_format(seconds: Option<f64>, rate: u32, channels: u16) -> Self {
        let (rate, channels) = (rate.clamp(1_000, 384_000), channels.clamp(1, 8));
        let limit = seconds.map(|s| (s.max(0.0) * f64::from(rate)) as usize * usize::from(channels));
        Self { inner: Arc::new(TapBuffer { queue: Mutex::new(VecDeque::new()), end_ns: AtomicU64::new(0), limit, rate, channels }) }
    }

    /// A taxa e os canais em que o som é entregue.
    pub fn format(&self) -> (u32, u16) {
        (self.inner.rate, self.inner.channels)
    }

    /// Acrescenta amostras (no formato do ponto); passando do limite, joga fora as mais velhas.
    pub fn push(&self, samples: impl IntoIterator<Item = f32>) {
        if let Ok(mut q) = self.inner.queue.lock() {
            q.extend(samples);
            if let Some(max) = self.inner.limit {
                if q.len() > max {
                    let extra = q.len() - max;
                    q.drain(..extra);
                }
            }
        }
    }

    /// Tira até `frames` quadros (completa com silêncio).
    pub fn take(&self, frames: usize, out: &mut Vec<f32>) {
        out.clear();
        let n = frames * self.inner.channels as usize;
        if let Ok(mut q) = self.inner.queue.lock() {
            let available = q.len().min(n);
            out.extend(q.drain(..available));
        }
        out.resize(n, 0.0);
    }

    /// Tira tudo o que chegou, em quadros inteiros (sem completar com silêncio).
    pub fn drain(&self, out: &mut Vec<f32>) {
        out.clear();
        if let Ok(mut q) = self.inner.queue.lock() {
            let channels = self.inner.channels as usize;
            let n = q.len() / channels * channels;
            out.extend(q.drain(..n));
        }
    }

    /// Como [`Tap::drain`], com o instante do primeiro quadro tirado
    /// ([`monotonic_ns`](crate::monotonic_ns); no Linux, o `CLOCK_MONOTONIC`, o mesmo dos quadros
    /// da [`capture_screen`](crate::capture_screen)). `None` quando quem produz o som não diz
    /// (os players) ou nada chegou.
    pub fn drain_timed(&self, out: &mut Vec<f32>) -> Option<u64> {
        out.clear();
        let Ok(mut q) = self.inner.queue.lock() else { return None };
        let channels = self.inner.channels as usize;
        let n = q.len() / channels * channels;
        out.extend(q.drain(..n));
        // O fim da fila menos a duração do que ficou e do que saiu.
        let end = self.inner.end_ns.load(Ordering::Relaxed);
        let frames = (out.len() + q.len()) / channels;
        (end > 0 && n > 0).then(|| end.saturating_sub(frames as u64 * 1_000_000_000 / u64::from(self.inner.rate)))
    }

    /// O instante do fim do que está na fila ([`monotonic_ns`](crate::monotonic_ns)), quando
    /// quem produz o som diz.
    pub fn end_time_ns(&self) -> Option<u64> {
        Some(self.inner.end_ns.load(Ordering::Relaxed)).filter(|&t| t > 0)
    }

    /// Quadros esperando.
    pub fn available(&self) -> usize {
        self.inner.queue.lock().map_or(0, |q| q.len()) / self.inner.channels as usize
    }

    /// Ninguém mais escuta (só o dono ficou com ele).
    pub(crate) fn orphan(&self) -> bool {
        Arc::strong_count(&self.inner) == 1
    }

    /// Uma referência que não segura o ponto de escuta: quem produz o som guarda esta, para
    /// religar o mesmo ponto quando troca o player de dentro (o `MediaPlayer` com outro arquivo).
    pub(crate) fn downgrade(&self) -> WeakTap {
        WeakTap(Arc::downgrade(&self.inner))
    }
}

/// Um [`Tap`] guardado sem segurá-lo ([`Tap::downgrade`]): some quando quem escuta solta.
#[derive(Clone)]
pub(crate) struct WeakTap(std::sync::Weak<TapBuffer>);

impl WeakTap {
    pub(crate) fn upgrade(&self) -> Option<Tap> {
        self.0.upgrade().map(|inner| Tap { inner })
    }
}

/// Um filtro que tira os agudos que a taxa menor não comporta: sem ele, a reamostragem os traz de
/// volta como apitos (a voz a 8 kHz fica metálica). Um Butterworth de quarta ordem por canal.
struct LowPass {
    stages: [[f64; 5]; 2],
    /// A memória de cada canal, nas duas etapas.
    memory: Vec<[[f64; 2]; 2]>,
}

impl LowPass {
    /// O corte em 42% da taxa de saída (3,4 kHz a 8 kHz, a banda da telefonia); `None`: a taxa
    /// não diminui.
    fn new(rate: u32, out_rate: u32, channels: u16) -> Option<Self> {
        if out_rate >= rate {
            return None;
        }
        let w = std::f64::consts::TAU * 0.42 * f64::from(out_rate) / f64::from(rate);
        // As duas etapas do Butterworth de quarta ordem.
        let stages = [0.541_196_1, 1.306_563].map(|q| {
            let alpha = w.sin() / (2.0 * q);
            let (a0, b1) = (1.0 + alpha, 1.0 - w.cos());
            [b1 / 2.0 / a0, b1 / a0, b1 / 2.0 / a0, -2.0 * w.cos() / a0, (1.0 - alpha) / a0]
        });
        Some(Self { stages, memory: vec![[[0.0; 2]; 2]; usize::from(channels.max(1))] })
    }

    fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        out.clear();
        let channels = self.memory.len();
        for (i, &s) in input.iter().enumerate() {
            let mut v = f64::from(s);
            for ([b0, b1, b2, a1, a2], [z1, z2]) in self.stages.iter().zip(&mut self.memory[i % channels]) {
                let y = b0 * v + *z1;
                *z1 = b1 * v - a1 * y + *z2;
                *z2 = b2 * v - a2 * y;
                v = y;
            }
            out.push(v as f32);
        }
    }
}

/// Um ponto ligado a quem produz o som.
struct Feed {
    tap: Tap,
    converter: crate::audio::Converter,
    low_pass: Option<LowPass>,
    /// Ouve antes do volume.
    pre_volume: bool,
}

impl Feed {
    fn new(tap: Tap, rate: u32, channels: u16, pre_volume: bool) -> Self {
        let (out_rate, out_channels) = tap.format();
        // O ponto do mixer (48 kHz) fica com a conversão de sempre, sem o filtro.
        let low_pass = if out_rate < MIX_RATE { LowPass::new(rate, out_rate, channels) } else { None };
        Self { converter: crate::audio::Converter::new(rate, channels, out_rate, out_channels), low_pass, tap, pre_volume }
    }
}

/// Os pontos de escuta de quem produz som: converte para o formato de cada um e entrega.
#[derive(Default)]
pub(crate) struct Taps {
    list: Mutex<Vec<Feed>>,
}

impl Taps {
    pub(crate) fn add(&self, rate: u32, channels: u16) -> Tap {
        let tap = Tap::new();
        self.attach(tap.clone(), rate, channels, false);
        tap
    }

    /// Liga um ponto que já existe; `pre_volume`: recebe o som sem o volume de quem produz.
    pub(crate) fn attach(&self, tap: Tap, rate: u32, channels: u16, pre_volume: bool) {
        if let Ok(mut l) = self.list.lock() {
            l.push(Feed::new(tap, rate, channels, pre_volume));
        }
    }

    /// Entrega `input` (na taxa e nos canais de quem produz) a cada ponto de escuta.
    #[cfg(test)]
    pub(crate) fn feed(&self, input: &[f32], rate: u32, channels: u16) {
        self.feed_with_volume(input, rate, channels, 1.0);
    }

    /// Como [`Taps::feed`], com o volume de quem produz: os pontos `pre_volume` recebem o som
    /// sem ele (o visualizador e o medidor iguais em qualquer volume e no mudo; o relatório do
    /// player de música, 21/11), os outros, com ele.
    /// Como [`Taps::feed`], dizendo o instante ([`monotonic_ns`](crate::monotonic_ns)) do
    /// primeiro quadro do bloco: os pontos guardam o do fim ([`Tap::drain_timed`]).
    pub(crate) fn feed_timed(&self, input: &[f32], rate: u32, channels: u16, start_ns: u64) {
        let frames = input.len() / channels.max(1) as usize;
        let end = start_ns + frames as u64 * 1_000_000_000 / u64::from(rate.max(1));
        self.feed_with_volume(input, rate, channels, 1.0);
        if let Ok(l) = self.list.lock() {
            for f in l.iter() {
                f.tap.inner.end_ns.store(end, Ordering::Relaxed);
            }
        }
    }

    pub(crate) fn feed_with_volume(&self, input: &[f32], rate: u32, channels: u16, volume: f32) {
        let Ok(mut l) = self.list.lock() else { return };
        l.retain(|f| !f.tap.orphan());
        let mut buffer = VecDeque::new();
        let mut filtered = Vec::new();
        for f in l.iter_mut() {
            if f.converter.in_rate != rate || f.converter.in_channels != channels.max(1) as usize {
                *f = Feed::new(f.tap.clone(), rate, channels, f.pre_volume);
            }
            buffer.clear();
            let input = match &mut f.low_pass {
                Some(filter) => {
                    filter.process(input, &mut filtered);
                    &filtered[..]
                }
                None => input,
            };
            f.converter.process(input, &mut buffer, if f.pre_volume { 1.0 } else { volume });
            f.tap.push(buffer.drain(..));
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.list.lock().map_or(true, |l| l.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_outputs_with_volume_and_delay() {
        let specs = parse_outputs(r#"[{"name": "Alto-falantes"}, {"name": "Fone BT", "volume": 0.8, "delay_ms": 180}]"#);
        assert_eq!(specs.len(), 2);
        assert_eq!(specs[0], OutputSpec::new("Alto-falantes"));
        assert_eq!(specs[1].name, "Fone BT");
        assert_eq!(specs[1].volume, 0.8);
        assert_eq!(specs[1].delay_ms, 180.0);
        assert_eq!(parse_outputs(&format_outputs(&specs)), specs, "ida e volta");
        assert_eq!(parse_outputs(""), vec![OutputSpec::new("")]);
        assert_eq!(parse_outputs("[]"), vec![OutputSpec::new("")]);
        assert_eq!(parse_outputs("Fone BT"), vec![OutputSpec::new("")], "JSON inválido: a padrão");
        assert_eq!(parse_outputs(r#"[{"name": "X", "volume": 9, "delay_ms": "abc"}]"#)[0].volume, 2.0);
    }

    #[test]
    fn drift_correction_is_small_and_signed() {
        assert_eq!(drift_correction(4800.0, 4800.0, 48_000.0), 1.0);
        assert!(drift_correction(9600.0, 4800.0, 48_000.0) > 1.0);
        assert!(drift_correction(0.0, 4800.0, 48_000.0) < 1.0);
        assert!(drift_correction(1e9, 0.0, 48_000.0) <= 1.005);
    }

    #[test]
    fn tap_keeps_at_most_one_second() {
        let tap = Tap::new();
        tap.push(std::iter::repeat_n(0.5, 3 * MIX_RATE as usize * 2));
        assert_eq!(tap.available(), MIX_RATE as usize);
        let mut out = Vec::new();
        tap.take(10, &mut out);
        assert_eq!(out, vec![0.5; 20]);
        let empty = Tap::new();
        empty.take(3, &mut out);
        assert_eq!(out, vec![0.0; 6]);
    }

    /// O ponto noutro formato: a duração certa, a voz inteira e o agudo que não cabe fora.
    #[test]
    fn a_tap_in_another_format_resamples_and_filters() {
        let level = |rate: u32, channels: u16, hertz: f64| {
            let taps = Taps::default();
            let tap = Tap::with_format(None, rate, channels);
            assert_eq!(tap.format(), (rate, channels));
            taps.attach(tap.clone(), 48_000, 2, false);
            // Um segundo de tom em estéreo, em blocos de 10 ms como os do sistema.
            let tone: Vec<f32> = (0..48_000).flat_map(|n| [(std::f64::consts::TAU * hertz * f64::from(n) / 48_000.0).sin() as f32; 2]).collect();
            for (i, block) in tone.chunks(960).enumerate() {
                taps.feed_timed(block, 48_000, 2, 1_000_000_000 + i as u64 * 10_000_000);
            }
            assert!((tap.available() as i64 - i64::from(rate)).abs() <= 2, "{}", tap.available());
            let mut out = Vec::new();
            let start = tap.drain_timed(&mut out).unwrap();
            assert!(start.abs_diff(1_000_000_000) < 1_000_000, "o instante do começo: {start}");
            assert_eq!(out.len() % usize::from(channels), 0);
            out[out.len() / 2..].iter().fold(0f32, |m, s| m.max(s.abs()))
        };
        assert!(level(8_000, 1, 440.0) > 0.9, "a voz passa");
        assert!(level(16_000, 1, 3_000.0) > 0.9);
        assert!(level(8_000, 1, 7_000.0) < 0.1, "o agudo de 7 kHz não vira um apito de 1 kHz");
        assert!(level(96_000, 2, 7_000.0) > 0.9, "para cima, nada é cortado");
    }

    /// O limite em segundos vale na taxa do ponto.
    #[test]
    fn the_limit_counts_in_the_format_of_the_tap() {
        let tap = Tap::with_format(Some(0.5), 8_000, 1);
        tap.push(std::iter::repeat_n(0.5, 10_000));
        assert_eq!(tap.available(), 4_000);
        let mut out = Vec::new();
        tap.take(5_000, &mut out);
        assert_eq!((out.len(), out[3_999], out[4_000]), (5_000, 0.5, 0.0));
    }

    #[test]
    fn a_tap_without_limit_keeps_everything_until_drained() {
        let tap = Tap::with_limit(None);
        tap.push(std::iter::repeat_n(0.25, 5 * MIX_RATE as usize * 2));
        assert_eq!(tap.available(), 5 * MIX_RATE as usize, "passa de 1 s");
        let mut out = Vec::new();
        tap.drain(&mut out);
        assert_eq!(out.len(), 5 * MIX_RATE as usize * 2);
        assert_eq!(tap.available(), 0);
        let short = Tap::with_limit(Some(0.5));
        short.push(std::iter::repeat_n(0.0, MIX_RATE as usize * 2));
        assert_eq!(short.available(), MIX_RATE as usize / 2);
    }

    #[test]
    fn taps_convert_to_the_mixer_format() {
        let taps = Taps::default();
        let tap = taps.add(24_000, 1);
        taps.feed(&vec![0.25; 2400], 24_000, 1);
        // 2400 quadros a 24 kHz ≈ 4800 a 48 kHz, em estéreo.
        assert!((tap.available() as i64 - 4800).abs() <= 2, "{}", tap.available());
        drop(tap);
        taps.feed(&[0.0; 10], 24_000, 1);
        assert!(taps.is_empty());
    }

    /// Pedido de um app que grava a tela: cada pedaço de som tirado diz o instante do primeiro
    /// quadro, no relógio dos quadros da tela, para juntar os dois.
    /// Pedido de um app de gravação: o relógio do player é o que saiu no alto-falante, andando
    /// entre as entregas e sem a latência.
    #[test]
    fn the_heard_clock_runs_between_deliveries_and_subtracts_the_latency() {
        // 48 kHz; entregou 4800 quadros no instante 1 s; agora, 1,05 s; latência de 20 ms.
        let s = 1_000_000_000;
        assert_eq!(heard(4800, s, s + 50_000_000, 20_000_000, 48_000, true), 4800 + 2400 - 960);
        // Pausado, o relógio não anda.
        assert_eq!(heard(4800, s, s + 50_000_000, 20_000_000, 48_000, false), 4800 - 960);
        // No começo, a latência não deixa negativo.
        assert_eq!(heard(100, s, s, 20_000_000, 48_000, true), 0);
    }

    #[test]
    fn the_drained_audio_says_when_it_was_captured() {
        let taps = Taps::default();
        let tap = taps.add(48_000, 2);
        let mut out = Vec::new();
        assert_eq!(tap.drain_timed(&mut out), None, "nada chegou");
        // 480 quadros (10 ms) capturados no instante 1 s, e mais 480 logo depois.
        taps.feed_timed(&vec![0.1; 960], 48_000, 2, 1_000_000_000);
        taps.feed_timed(&vec![0.1; 960], 48_000, 2, 1_010_000_000);
        assert_eq!(tap.end_time_ns(), Some(1_020_000_000));
        assert_eq!(tap.drain_timed(&mut out), Some(1_000_000_000));
        assert_eq!(out.len(), 1920);
        // O que chega depois começa onde o anterior acabou.
        taps.feed_timed(&vec![0.1; 960], 48_000, 2, 1_020_000_000);
        assert_eq!(tap.drain_timed(&mut out), Some(1_020_000_000));
        // Um player não diz o instante.
        let player = Taps::default().add(48_000, 2);
        player.push([0.0; 4]);
        assert_eq!(player.drain_timed(&mut out), None);
    }
}
