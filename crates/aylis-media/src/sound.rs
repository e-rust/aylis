//! Componentes de áudio não visuais: [`AudioOutput`] (as saídas do sistema), [`Sound`]
//! (efeitos e alertas) e [`AudioMixer`] (mistura microfones, loopback e players).

use std::cell::RefCell;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aylis_core::{Component, ComponentId, EventArgs, EventCtx, MethodInfo, PropKind, PropValue, Ui, properties};

use crate::audio::{AudioPlayer, AudioSource, Converter, SymphoniaSource};
use crate::capture::{AudioInput, write_wav};
use crate::output::{MIX_CHANNELS, MIX_RATE, OutputDevice, OutputSpec, Sink, SinkQueue, Tap, drift_correction, output_devices, parse_outputs};

// ---------------------------------------------------------------------------

/// As saídas de áudio do sistema (como uma lista viva). Não visual.
///
/// - `devices`: os nomes, separados por `;` (para o `items` de um ComboBox);
///   `default_device`: a saída padrão.
/// - `on_devices_changed`: um fone ou uma caixa Bluetooth entrou ou saiu (com `watch` ligado):
///   pelo aviso do sistema onde ele avisa os aparelhos (o Windows, o mesmo do
///   `on_devices_change` do `ApplicationEvents`), conferido 0,5 s, 2 s e 5 s depois do último
///   aviso; nos outros, conferido a cada 2 s.
///
/// Para tocar numa delas, ponha o nome no `output` do [`MediaPlayer`](crate::MediaPlayer),
/// do [`VideoPlayer`](crate::VideoPlayer) ou do [`Sound`] (`[{"name": "Fone BT"}]`).
pub struct AudioOutput {
    /// Avisa no `on_devices_changed` quando uma saída entra ou sai (pelo aviso do sistema; onde
    /// ele não avisa, confere a cada 2 s).
    pub watch: bool,
    list: RefCell<Option<Vec<OutputDevice>>>,
    busy: Arc<AtomicBool>,
    /// O sistema avisa os aparelhos ([`Ui::devices_notified`]): sem conferir de tempos em tempos.
    notified: bool,
    /// A próxima conferência da série depois do aviso (o índice em [`RECHECKS`]); `None`: fora
    /// da série.
    recheck: Option<usize>,
    /// O aviso recomeçou a série: o timer conta de novo a partir de agora.
    restart: bool,
    /// A lista falsa dos testes, lida na hora (sem a thread).
    #[cfg(test)]
    source: Option<fn() -> Vec<OutputDevice>>,
}

/// Quando conferir as saídas depois do último aviso de aparelho, em segundos. A saída de som
/// aparece depois do aviso: o Windows publica o endpoint depois do `WM_DEVICECHANGE`, o
/// PipeWire depois do uevent, e o Bluetooth passa de 1 s; a conferência única de 0,5 s
/// perdia. A primeira coincide com o aviso juntado do núcleo
/// ([`DEVICES_SETTLE_MS`](aylis_core::system_state::DEVICES_SETTLE_MS)).
const RECHECKS: [f64; 3] = [0.5, 2.0, 5.0];

impl Default for AudioOutput {
    fn default() -> Self {
        Self {
            watch: true,
            list: RefCell::default(),
            busy: Arc::default(),
            notified: false,
            recheck: None,
            restart: false,
            #[cfg(test)]
            source: None,
        }
    }
}

impl AudioOutput {
    /// As saídas (com canais, taxa e qual é a padrão).
    pub fn devices(ui: &Ui, id: ComponentId) -> Vec<OutputDevice> {
        ui.get::<AudioOutput>(id).map(AudioOutput::current).unwrap_or_default()
    }

    fn current(&self) -> Vec<OutputDevice> {
        self.list.borrow_mut().get_or_insert_with(output_devices).clone()
    }

    fn device_names(&self) -> String {
        self.current().iter().map(|d| d.name.clone()).collect::<Vec<_>>().join(";")
    }

    fn set_device_names(&mut self, _: String) {}

    fn default_device(&self) -> String {
        self.current().into_iter().find(|d| d.is_default).map(|d| d.name).unwrap_or_default()
    }

    fn set_default_device(&mut self, _: String) {}
}

impl Component for AudioOutput {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "AudioOutput"
    }

    properties! {
        watch: bool => "Behavior";
        events: on_devices_changed: ();
        computed: devices: String => device_names / set_device_names, default_device: String => default_device / set_default_device
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if name == "watch" {
            ctx.ui.sync_timer(ctx.id);
        }
    }

    /// Os aparelhos mudaram (o aviso do sistema, com a rajada já juntada): confere a lista agora
    /// (os 0,5 s de `RECHECKS`) e (re)começa a série das outras conferências.
    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn std::any::Any) {
        if !message.is::<aylis_core::system_state::DevicesChanged>() || !self.watch || ctx.ui.design_mode() {
            return;
        }
        self.check(ctx);
        // Quem recebe o aviso é porque o sistema avisa: sem a checagem de 2 s.
        self.notified = true;
        self.recheck = Some(1);
        self.restart = true;
        // Aqui o componente está fora do `Ui` (o `sync_timer` não o acharia): agenda depois.
        let id = ctx.id;
        ctx.ui.poster().post_to(id, move |ui| ui.sync_timer(id));
    }
}

impl AudioOutput {
    /// Confere a lista numa thread (o sistema pode demorar a responder) e avisa se mudou.
    fn check(&mut self, ctx: &mut EventCtx<'_>) {
        if ctx.ui.design_mode() || self.busy.swap(true, Ordering::AcqRel) {
            return;
        }
        let (poster, id, busy) = (ctx.ui.poster(), ctx.id, self.busy.clone());
        #[cfg(test)]
        if let Some(read) = self.source {
            let fresh = read();
            busy.store(false, Ordering::Release);
            poster.post(move |ui| AudioOutput::apply(ui, id, fresh));
            return;
        }
        std::thread::spawn(move || {
            let fresh = output_devices();
            busy.store(false, Ordering::Release);
            poster.post(move |ui| AudioOutput::apply(ui, id, fresh));
        });
    }

    /// Guarda a lista lida e avisa no `on_devices_changed` se ela mudou (uma vez por mudança:
    /// a conferência seguinte compara com esta).
    fn apply(ui: &mut Ui, id: ComponentId, fresh: Vec<OutputDevice>) {
        let changed = ui.get::<AudioOutput>(id).is_some_and(|o| {
            let mut list = o.list.borrow_mut();
            let changed = list.as_ref().is_some_and(|old| *old != fresh);
            *list = Some(fresh);
            changed
        });
        if changed {
            ui.fire(id, "on_devices_changed", &EventArgs::None);
        }
    }
}

impl aylis_core::Timed for AudioOutput {
    /// Depois de um aviso, a série de `RECHECKS`; fora dela, a cada 2 s só onde o sistema não
    /// avisa os aparelhos (parado não gasta).
    fn timer_interval(&self) -> Option<f64> {
        if !self.watch {
            return None;
        }
        match self.recheck {
            Some(step) => Some(RECHECKS[step] - RECHECKS[step - 1]),
            None => (!self.notified).then_some(2.0),
        }
    }

    fn timer_take_restart(&mut self) -> bool {
        std::mem::take(&mut self.restart)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        // A série depois do aviso: confere e passa para a próxima (depois da última, o timer
        // para).
        if let Some(step) = self.recheck {
            self.recheck = Some(step + 1).filter(|next| *next < RECHECKS.len());
            self.check(ctx);
            return;
        }
        // O sistema passou a avisar (a plataforma liga ao abrir): o timer para, e a lista é
        // conferida pelo aviso.
        if ctx.ui.devices_notified() {
            self.notified = true;
            ctx.ui.sync_timer(ctx.id);
            // A lista de partida, para o aviso ter com o que comparar.
            if self.list.borrow().is_none() {
                self.check(ctx);
            }
            return;
        }
        self.check(ctx);
    }
}

// ---------------------------------------------------------------------------

/// Um som curto (efeito, alerta, clique): `Sound::play` toca do começo, e chamar de novo
/// antes de acabar toca por cima (até `polyphony` ao mesmo tempo). O arquivo fica na
/// memória depois da primeira vez. Não visual.
pub struct Sound {
    /// Arquivo do aplicativo (`assets/audio/clique.wav`) ou caminho no disco.
    pub file: String,
    /// O volume, de 0 (mudo) a 2 (o dobro): 1 é o volume do arquivo.
    pub volume: f32,
    /// As saídas (como no [`MediaPlayer`](crate::MediaPlayer)).
    pub output: String,
    /// Quantos toques ao mesmo tempo (o mais antigo para quando passa).
    pub polyphony: i64,
    /// A velocidade, de 0,25 a 3 (1: a normal), com o tom preservado.
    pub rate: f32,
    bytes: Option<(String, Arc<Vec<u8>>)>,
    voices: Vec<AudioPlayer>,
}

impl Default for Sound {
    fn default() -> Self {
        Self { file: String::new(), volume: 1.0, output: String::new(), polyphony: 4, rate: 1.0, bytes: None, voices: Vec::new() }
    }
}

impl Sound {
    /// Toca (por cima do que já está tocando). O erro também vai para o `on_error`.
    pub fn play(ui: &mut Ui, id: ComponentId) -> Result<(), String> {
        let result = Self::start(ui, id);
        if let Err(e) = &result {
            ui.fire(id, "on_error", &EventArgs::Text(e.clone()));
        }
        result
    }

    fn start(ui: &mut Ui, id: ComponentId) -> Result<(), String> {
        let (file, cached) = match ui.get::<Sound>(id) {
            Some(s) => (s.file.clone(), s.bytes.as_ref().filter(|(f, _)| *f == s.file).map(|(_, b)| b.clone())),
            None => return Err("não é um Sound".into()),
        };
        if file.is_empty() {
            return Err(aylis_core::messages::t("informe o arquivo (file)"));
        }
        let bytes = match cached {
            Some(b) => b,
            None => {
                let read = ui.services().resources.as_ref().and_then(|r| r.read(&file));
                let bytes = match read {
                    Some(b) => b,
                    None => std::fs::read(&file).map_err(|e| format!("{file}: {e}"))?,
                };
                Arc::new(bytes)
            }
        };
        let extension = Path::new(&file).extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
        let (volume, rate, outputs) = ui.get::<Sound>(id).map(|s| (s.volume, s.rate, parse_outputs(&s.output))).unwrap_or((1.0, 1.0, Vec::new()));
        let data = bytes.clone();
        let opener = Box::new(move || SymphoniaSource::open(data.to_vec(), Some(&extension)).map(|s| Box::new(s) as Box<dyn AudioSource>));
        let voice = AudioPlayer::open_on(opener, None, outputs)?;
        voice.set_volume(volume);
        voice.set_rate(f64::from(rate));
        voice.play();
        if let Some(s) = ui.get_mut::<Sound>(id) {
            s.bytes = Some((file, bytes));
            s.voices.retain(AudioPlayer::is_playing);
            let max = s.polyphony.max(1) as usize;
            while s.voices.len() >= max {
                s.voices.remove(0);
            }
            s.voices.push(voice);
        }
        Ok(())
    }

    /// Para todos os toques.
    pub fn stop(ui: &mut Ui, id: ComponentId) {
        if let Some(s) = ui.get_mut::<Sound>(id) {
            s.voices.clear();
        }
    }

    pub fn is_playing(ui: &Ui, id: ComponentId) -> bool {
        ui.get::<Sound>(id).is_some_and(|s| s.voices.iter().any(AudioPlayer::is_playing))
    }

    fn sync(&mut self, name: &str) {
        match name {
            "volume" => self.voices.iter().for_each(|v| v.set_volume(self.volume)),
            "rate" => self.voices.iter().for_each(|v| v.set_rate(f64::from(self.rate))),
            "file" => self.voices.clear(),
            _ => {}
        }
    }
}

impl Component for Sound {
    fn class_name(&self) -> &'static str {
        "Sound"
    }

    properties! {
        file: String => "Behavior",
        volume: f32 [min(0.0), max(2.0)] => "Behavior",
        output: String as RecordList(&crate::OUTPUT_SPEC_RECORD) => "Behavior",
        polyphony: i64 [min(1.0), max(64.0), reject] => "Behavior",
        rate: f32 [min(0.25), max(3.0)] => "Behavior";
        events: on_error: String;
        on_set: sync
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] =
            &[MethodInfo::new("play", &[], None), MethodInfo::new("stop", &[], None), MethodInfo::new("is_playing", &[], Some(PropKind::Bool))];
        METHODS
    }

    /// As outras linguagens (pelo protocolo): `play` sai pela fila, depois deste evento.
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, _: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "play" => {
                let id = ctx.id;
                ctx.ui.poster().post(move |ui| {
                    let _ = Sound::play(ui, id);
                });
                // O `play` vai pela fila: o erro chega pelo `on_error`, não há o que devolver.
                Ok(PropValue::Null)
            }
            "stop" => {
                self.voices.clear();
                Ok(PropValue::Null)
            }
            "is_playing" => Ok(PropValue::Bool(self.voices.iter().any(AudioPlayer::is_playing))),
            _ => Err(format!("Sound não tem o método '{method}'")),
        }
    }
}

// ---------------------------------------------------------------------------

/// O registro de uma fonte do mixer no acesso tipado (a lista do `sources`):
/// `[{"name": "micVoz", "volume": 1.2}, {"name": "loopback:Alto-falantes", "device": true}]`.
pub const MIX_SOURCE_RECORD: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "MixSource",
    fields: &[
        ("name", aylis_core::PropKind::String),
        ("device", aylis_core::PropKind::Bool),
        ("volume", aylis_core::PropKind::Float),
        ("pan", aylis_core::PropKind::Float),
        ("mute", aylis_core::PropKind::Bool),
        ("pre_volume", aylis_core::PropKind::Bool),
    ],
};

/// Uma fonte do mixer: uma entrada do sistema (`device`: um microfone ou `loopback:<saída>`)
/// ou o nome de um componente do form (um `Microphone`, `MediaPlayer` ou `VideoPlayer`).
#[derive(Clone, Debug, PartialEq)]
pub struct MixSource {
    pub name: String,
    /// `name` é uma entrada do sistema (não um componente).
    pub device: bool,
    pub volume: f32,
    /// -1 (esquerda) a 1 (direita).
    pub pan: f32,
    pub mute: bool,
    /// Um player ouvido antes do volume dele: o visualizador e o medidor ficam iguais em
    /// qualquer volume e no mudo (desligado: como o player soa).
    pub pre_volume: bool,
}

/// Lê a propriedade `sources` do mixer: a lista de [`MIX_SOURCE_RECORD`] em JSON, cada fonte
/// com `device`, `volume` (sem ele, 1), `pan` e `mute` opcionais. Vazio, `[]` ou JSON
/// inválido: nenhuma.
///
/// `[{"name": "micVoz", "volume": 1.2}, {"name": "loopback:Alto-falantes", "device": true,
/// "volume": 0.4}, {"name": "mpFundo", "pan": 0.5, "mute": true}]`
pub fn parse_sources(text: &str) -> Vec<MixSource> {
    let Ok(serde_json::Value::Array(items)) = serde_json::from_str::<serde_json::Value>(text) else { return Vec::new() };
    let number = |j: &serde_json::Value| j.as_f64().map(|v| v as f32).filter(|v| v.is_finite());
    items
        .iter()
        .filter_map(|j| {
            let name = j["name"].as_str()?.trim();
            if name.is_empty() {
                return None;
            }
            Some(MixSource {
                name: name.to_string(),
                device: j["device"].as_bool().unwrap_or(false),
                volume: number(&j["volume"]).map_or(1.0, |v| v.clamp(0.0, 4.0)),
                pan: number(&j["pan"]).map_or(0.0, |v| v.clamp(-1.0, 1.0)),
                mute: j["mute"].as_bool().unwrap_or(false),
                pre_volume: j["pre_volume"].as_bool().unwrap_or(false),
            })
        })
        .collect()
}

impl MixSource {
    /// O ganho dos canais esquerdo e direito (panorâmica linear: o centro fica inteiro nos
    /// dois lados).
    pub fn gains(&self) -> (f32, f32) {
        if self.mute {
            return (0.0, 0.0);
        }
        (self.volume * (1.0 - self.pan).min(1.0), self.volume * (1.0 + self.pan).min(1.0))
    }
}

/// O que o mixer guarda para quem chama: nível, gravação e amostras.
struct MixShared {
    quit: AtomicBool,
    level: AtomicU32,
    recording: Mutex<Option<Vec<i16>>>,
    /// As amostras para o código ([`AudioMixer::take_samples`]), até 5 s.
    samples: Mutex<Option<std::collections::VecDeque<f32>>>,
    gains: Mutex<Vec<(f32, f32)>>,
}

/// Mistura entradas (microfones e o som das saídas) e players, cada um com volume, mudo e
/// panorâmica, e entrega a mistura (48 kHz, estéreo) a saídas (`output`), a um arquivo WAV
/// (`AudioMixer::record` / `stop_recording`) ou ao código (`keep_samples` e
/// `AudioMixer::take_samples`). Não visual.
///
/// `sources`: veja [`parse_sources`]. `output` vazio: não toca em lugar nenhum (o mixer
/// costuma ir para arquivo ou para o código); a padrão é o nome dela ou `default`.
pub struct AudioMixer {
    /// As fontes, cada uma com `volume`, `pan` e `mute` opcionais (a lista de
    /// [`MIX_SOURCE_RECORD`]; veja [`parse_sources`]).
    pub sources: String,
    /// As saídas que tocam a mistura (como no `MediaPlayer`); vazio: não toca em lugar nenhum.
    pub output: String,
    /// Liga a mistura (abre as fontes e as saídas); desligado, tudo fecha.
    pub active: bool,
    /// Guarda as amostras da mistura (até 5 s) para o código ler com `take_samples`.
    pub keep_samples: bool,
    shared: Option<Arc<MixShared>>,
    /// As entradas que o mixer abriu ele mesmo (`device:`): vivem enquanto ele estiver ligado.
    inputs: Vec<AudioInput>,
    /// As fontes ligadas agora (nome e se é entrada do sistema).
    connected: Vec<(String, bool)>,
}

impl Default for AudioMixer {
    fn default() -> Self {
        Self { sources: String::new(), output: String::new(), active: false, keep_samples: false, shared: None, inputs: Vec::new(), connected: Vec::new() }
    }
}

impl AudioMixer {
    /// O nível da mistura agora (0 a 1).
    pub fn level(ui: &Ui, id: ComponentId) -> f32 {
        ui.get::<AudioMixer>(id).and_then(|m| m.shared.as_ref()).map_or(0.0, |s| f32::from_bits(s.level.load(Ordering::Relaxed)))
    }

    /// Começa a gravar a mistura (liga o mixer, se preciso).
    pub fn record(ui: &mut Ui, id: ComponentId) -> Result<(), String> {
        // Desligado: liga já (o `set_prop` só religaria depois, pela fila, e a gravação não
        // teria onde começar).
        if ui.get::<AudioMixer>(id).is_some_and(|m| m.shared.is_none()) {
            if let Some(m) = ui.get_mut::<AudioMixer>(id) {
                m.active = true;
            }
            Self::restart(ui, id);
        }
        let shared = ui.get::<AudioMixer>(id).and_then(|m| m.shared.clone()).ok_or_else(|| aylis_core::messages::t("mixer desligado"))?;
        *shared.recording.lock().map_err(|e| e.to_string())? = Some(Vec::new());
        Ok(())
    }

    /// Para de gravar e salva o WAV (48 kHz, estéreo, 16 bits); devolve a duração (s).
    pub fn stop_recording(ui: &Ui, id: ComponentId, path: &Path) -> Result<f64, String> {
        let shared = ui.get::<AudioMixer>(id).and_then(|m| m.shared.clone()).ok_or_else(|| aylis_core::messages::t("mixer desligado"))?;
        let samples = shared.recording.lock().map_err(|e| e.to_string())?.take().ok_or_else(|| aylis_core::messages::t("não estava gravando"))?;
        write_wav(path, &samples, MIX_RATE, MIX_CHANNELS)?;
        Ok(samples.len() as f64 / (MIX_RATE as f64 * MIX_CHANNELS as f64))
    }

    /// As amostras misturadas desde a última chamada (48 kHz, estéreo intercalado), com
    /// `keep_samples` ligado; guarda até 5 s.
    pub fn take_samples(ui: &Ui, id: ComponentId) -> Vec<f32> {
        let Some(shared) = ui.get::<AudioMixer>(id).and_then(|m| m.shared.clone()) else { return Vec::new() };
        shared.samples.lock().ok().and_then(|mut s| s.as_mut().map(|q| q.drain(..).collect())).unwrap_or_default()
    }

    fn stop(&mut self) {
        if let Some(s) = self.shared.take() {
            s.quit.store(true, Ordering::Relaxed);
        }
        self.inputs.clear();
    }

    /// Liga com as fontes e saídas atuais (ou desliga).
    fn restart(ui: &mut Ui, id: ComponentId) {
        let Some(mixer) = ui.get_mut::<AudioMixer>(id) else { return };
        mixer.stop();
        if !mixer.active || ui.design_mode() {
            return;
        }
        let (sources_text, output, keep) = match ui.get::<AudioMixer>(id) {
            Some(m) => (m.sources.clone(), m.output.clone(), m.keep_samples),
            None => return,
        };
        let sources = parse_sources(&sources_text);
        let mut taps = Vec::new();
        let mut inputs = Vec::new();
        let mut errors = Vec::new();
        for source in &sources {
            let tap = if source.device {
                match AudioInput::open(&source.name) {
                    Ok(input) => {
                        let tap = input.tap();
                        inputs.push(input);
                        Some(tap)
                    }
                    Err(e) => {
                        errors.push(format!("{}: {e}", source.name));
                        None
                    }
                }
            } else {
                let found = ui.find(&source.name);
                let tap = found.and_then(|c| match ui.class_name(c) {
                    Some("Microphone") => crate::Microphone::tap(ui, c),
                    Some("MediaPlayer") => crate::MediaPlayer::tap(ui, c, source.pre_volume),
                    Some("VideoPlayer") => crate::VideoPlayer::tap(ui, c, source.pre_volume),
                    _ => None,
                });
                if tap.is_none() {
                    errors.push(format!("{}: {}", source.name, aylis_core::messages::t("fonte não encontrada ou desligada")));
                }
                tap
            };
            // Uma fonte que falhou fica muda, mas no lugar (os ganhos seguem a ordem).
            taps.push(tap.unwrap_or_default());
        }
        let outputs = if output.trim().is_empty() {
            Vec::new()
        } else {
            parse_outputs(&output).into_iter().map(|mut s| {
                if s.name == "default" {
                    s.name.clear();
                }
                s
            }).collect()
        };
        let shared = Arc::new(MixShared {
            quit: AtomicBool::new(false),
            level: AtomicU32::new(0),
            recording: Mutex::new(None),
            samples: Mutex::new(keep.then(Default::default)),
            gains: Mutex::new(sources.iter().map(MixSource::gains).collect()),
        });
        let thread_shared = shared.clone();
        let spawned = std::thread::Builder::new().name("aylis-mixer".into()).spawn(move || mix_thread(thread_shared, taps, outputs));
        if let Err(e) = spawned {
            errors.push(e.to_string());
        }
        if let Some(m) = ui.get_mut::<AudioMixer>(id) {
            m.shared = Some(shared);
            m.inputs = inputs;
            m.connected = sources.iter().map(|s| (s.name.clone(), s.device)).collect();
        }
        for e in errors {
            ui.fire(id, "on_error", &EventArgs::Text(e));
        }
    }
}

impl Drop for AudioMixer {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Component for AudioMixer {
    fn class_name(&self) -> &'static str {
        "AudioMixer"
    }

    properties! {
        sources: String as RecordList(&MIX_SOURCE_RECORD) => "Behavior",
        output: String as RecordList(&crate::OUTPUT_SPEC_RECORD) => "Behavior",
        active: bool => "Behavior",
        keep_samples: bool => "Behavior";
        events: on_error: String
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("record", &[], Some(PropKind::Bool)),
            MethodInfo::new("stop_recording", &[PropKind::String], Some(PropKind::Float)).params(&["path"]),
            MethodInfo::new("level", &[], Some(PropKind::Float)),
            MethodInfo::new("take_samples", &[], Some(PropKind::NumberList)),
        ];
        METHODS
    }

    /// As outras linguagens (pelo protocolo). `record` liga o mixer, se preciso.
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        if method == "record" && self.shared.is_none() {
            let id = ctx.id;
            ctx.ui.poster().post_to(id, move |ui| {
                if let Err(e) = AudioMixer::record(ui, id) {
                    ui.fire(id, "on_error", &EventArgs::Text(e));
                }
            });
            return Ok(PropValue::Bool(true));
        }
        let shared = self.shared.clone().ok_or_else(|| aylis_core::messages::t("mixer desligado"))?;
        match method {
            "record" => {
                *shared.recording.lock().map_err(|e| e.to_string())? = Some(Vec::new());
                Ok(PropValue::Bool(true))
            }
            "stop_recording" => {
                let path = args.first().and_then(|v| v.to_str().ok()).ok_or("informe o arquivo")?;
                let samples = shared.recording.lock().map_err(|e| e.to_string())?.take().ok_or_else(|| aylis_core::messages::t("não estava gravando"))?;
                write_wav(Path::new(path), &samples, MIX_RATE, MIX_CHANNELS)?;
                Ok(PropValue::Float(samples.len() as f64 / (MIX_RATE as f64 * MIX_CHANNELS as f64)))
            }
            "level" => Ok(PropValue::Float(f32::from_bits(shared.level.load(Ordering::Relaxed)) as f64)),
            // As amostras desde a última vez (o `keep_samples`), para o acesso tipado e as
            // outras linguagens (antes só pela função do Rust).
            "take_samples" => {
                let samples: Vec<f32> = shared.samples.lock().ok().and_then(|mut s| s.as_mut().map(|q| q.drain(..).collect())).unwrap_or_default();
                Ok(PropValue::String(samples.iter().map(|s| format!("{s:.4}")).collect::<Vec<_>>().join(";")))
            }
            _ => Err(format!("AudioMixer não tem o método '{method}'")),
        }
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        match name {
            // Volume, panorâmica e mudo mudam na hora, sem religar (as mesmas fontes).
            "sources" => {
                let parsed = parse_sources(&self.sources);
                let same = self.shared.is_some() && parsed.iter().map(|s| (s.name.clone(), s.device)).eq(self.connected.iter().cloned());
                if same {
                    if let Some(s) = &self.shared {
                        if let Ok(mut g) = s.gains.lock() {
                            *g = parsed.iter().map(MixSource::gains).collect();
                        }
                    }
                    return;
                }
                self.restart_later(ctx);
            }
            "output" | "active" | "keep_samples" => self.restart_later(ctx),
            _ => {}
        }
    }
}

impl AudioMixer {
    /// Religa fora do `property_changed` (que tem o componente emprestado).
    fn restart_later(&mut self, ctx: &mut EventCtx<'_>) {
        self.stop();
        let (poster, id) = (ctx.ui.poster(), ctx.id);
        poster.post(move |ui| AudioMixer::restart(ui, id));
    }
}

/// Uma saída do mixer, com o conversor (48 kHz estéreo → a placa) e o volume e atraso dela.
struct MixOut {
    _sink: Sink,
    queue: Arc<SinkQueue>,
    converter: Converter,
    spec: OutputSpec,
}

/// Soma as fontes a cada 10 ms (o tempo que passou, em quadros) e entrega a mistura.
fn mix_thread(shared: Arc<MixShared>, taps: Vec<Tap>, specs: Vec<OutputSpec>) {
    let mut outs: Vec<MixOut> = Vec::new();
    for spec in specs {
        match Sink::open(&spec.name) {
            Ok(sink) => {
                sink.queue.reset(spec.delay_ms);
                sink.queue.playing.store(true, Ordering::Relaxed);
                let converter = Converter::new(MIX_RATE, MIX_CHANNELS, sink.queue.rate, sink.queue.channels);
                outs.push(MixOut { queue: sink.queue.clone(), _sink: sink, converter, spec });
            }
            Err(e) => aylis_core::stderr_line!("aylis-media: mixer: {e}"),
        }
    }
    let mut last = Instant::now();
    let mut owed = 0.0f64;
    let mut mix = Vec::new();
    let mut block = Vec::new();
    while !shared.quit.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(10));
        let now = Instant::now();
        owed += now.duration_since(last).as_secs_f64() * MIX_RATE as f64;
        last = now;
        let frames = (owed as usize).min(MIX_RATE as usize / 5);
        owed = (owed - frames as f64).min(MIX_RATE as f64 / 5.0);
        if frames == 0 {
            continue;
        }
        let gains = shared.gains.lock().map(|g| g.clone()).unwrap_or_default();
        mix_block(&taps, &gains, frames, &mut mix, &mut block);
        let peak = mix.iter().fold(0f32, |p, s| p.max(s.abs()));
        let old = f32::from_bits(shared.level.load(Ordering::Relaxed));
        let level = if peak > old { peak } else { old * 0.85 + peak * 0.15 };
        shared.level.store(level.min(1.0).to_bits(), Ordering::Relaxed);
        if let Ok(mut rec) = shared.recording.lock() {
            if let Some(r) = rec.as_mut() {
                r.extend(mix.iter().map(|s| (s * i16::MAX as f32) as i16));
            }
        }
        if let Ok(mut samples) = shared.samples.lock() {
            if let Some(q) = samples.as_mut() {
                q.extend(mix.iter().copied());
                let max = (MIX_RATE * MIX_CHANNELS as u32 * 5) as usize;
                if q.len() > max {
                    let extra = q.len() - max;
                    q.drain(..extra);
                }
            }
        }
        for o in &mut outs {
            let rate = o.queue.rate as f64;
            let target = (0.06 + o.spec.delay_ms as f64 / 1000.0) * rate;
            let queued = o.queue.queued_frames() as f64;
            o.converter.ratio = drift_correction(queued, target, rate);
            if let Ok(mut q) = o.queue.queue.lock() {
                if queued > target + rate * 0.2 {
                    let keep = target as usize * o.queue.channels as usize;
                    let extra = q.len().saturating_sub(keep);
                    q.drain(..extra);
                }
                o.converter.process(&mix, &mut q, o.spec.volume);
            }
        }
    }
}

/// Soma `frames` quadros de cada fonte com os ganhos dela (esquerda, direita) e limita.
fn mix_block(taps: &[Tap], gains: &[(f32, f32)], frames: usize, mix: &mut Vec<f32>, block: &mut Vec<f32>) {
    mix.clear();
    mix.resize(frames * 2, 0.0);
    for (tap, (left, right)) in taps.iter().zip(gains.iter().copied()) {
        tap.take(frames, block);
        if left == 0.0 && right == 0.0 {
            continue;
        }
        for (out, input) in mix.chunks_exact_mut(2).zip(block.chunks_exact(2)) {
            out[0] += input[0] * left;
            out[1] += input[1] * right;
        }
    }
    for s in mix.iter_mut() {
        *s = s.clamp(-1.0, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mixer_sources() {
        let s = parse_sources(
            r#"[{"name": "micVoz", "volume": 1.2}, {"name": "loopback:Alto-falantes", "device": true, "volume": 0.4, "pan": -2}, {"name": "mpFundo", "mute": true}]"#,
        );
        assert_eq!(s.len(), 3);
        assert_eq!(s[0], MixSource { name: "micVoz".into(), device: false, volume: 1.2, pan: 0.0, mute: false, pre_volume: false });
        assert!(s[1].device);
        assert_eq!(s[1].name, "loopback:Alto-falantes");
        assert_eq!(s[1].pan, -1.0);
        assert!(s[2].mute);
        assert_eq!(s[2].gains(), (0.0, 0.0));
        assert_eq!(s[1].gains(), (0.4 * 1.0, 0.0));
    }

    #[test]
    fn mixes_with_gains_and_limits() {
        let (a, b) = (Tap::new(), Tap::new());
        a.push([0.5, 0.5, 0.5, 0.5]);
        b.push([0.8, -0.2]);
        let (mut mix, mut block) = (Vec::new(), Vec::new());
        mix_block(&[a, b], &[(1.0, 0.0), (1.0, 1.0)], 2, &mut mix, &mut block);
        // quadro 1: a(0.5, 0) + b(0.8, -0.2) = (1.3→1, -0.2); quadro 2: só a, e b em silêncio.
        assert_eq!(mix, vec![1.0, -0.2, 0.5, 0.0]);
    }

    thread_local! {
        /// A lista que a fonte falsa devolve (o teste muda no meio).
        static FAKE: RefCell<Vec<OutputDevice>> = RefCell::new(vec![device("Alto-falantes")]);
    }

    fn device(name: &str) -> OutputDevice {
        OutputDevice { name: name.into(), id: name.into(), is_default: false, is_communications: false, channels: 2, sample_rate: 48_000 }
    }

    fn fake_outputs() -> Vec<OutputDevice> {
        FAKE.with(|f| f.borrow().clone())
    }

    /// Um `AudioOutput` com a lista falsa, num sistema que avisa os aparelhos, e quantas vezes
    /// o `on_devices_changed` disparou. O relógio falso começa em 10 s.
    fn watched() -> (Ui, ComponentId, std::rc::Rc<std::cell::Cell<usize>>) {
        FAKE.with(|f| *f.borrow_mut() = vec![device("Alto-falantes")]);
        let mut ui = Ui::new();
        ui.set_devices_notified(true);
        ui.set_time(10.0);
        let root = ui.add_root(aylis_controls::Form::new("f", 200.0, 100.0));
        let output = AudioOutput { notified: true, list: RefCell::new(Some(fake_outputs())), source: Some(fake_outputs), ..AudioOutput::default() };
        let id = ui.add(output, root);
        let fired = std::rc::Rc::new(std::cell::Cell::new(0));
        let f = fired.clone();
        ui.on(id, "on_devices_changed", move |_, _, _| f.set(f.get() + 1));
        (ui, id, fired)
    }

    /// Anda o relógio falso e roda o que as conferências postaram.
    fn advance(ui: &mut Ui, seconds: f64) {
        ui.advance(seconds);
        ui.process_posted();
    }

    fn interval(ui: &Ui, id: ComponentId) -> Option<f64> {
        use aylis_core::Timed;
        ui.get::<AudioOutput>(id).and_then(|o| o.timer_interval())
    }

    #[test]
    fn an_output_that_shows_up_late_is_seen_by_the_two_second_check() {
        let (mut ui, id, fired) = watched();
        assert_eq!(interval(&ui, id), None, "sem aviso, parado");
        ui.system_event(aylis_core::SystemEvent::Devices);
        // 0,5 s: o aviso juntado chega e a primeira conferência não vê nada novo.
        advance(&mut ui, 0.5);
        assert_eq!(fired.get(), 0);
        assert_eq!(interval(&ui, id), Some(1.5), "a próxima, aos 2 s do aviso");
        // A saída Bluetooth aparece 1,5 s depois do aviso.
        advance(&mut ui, 1.0);
        FAKE.with(|f| f.borrow_mut().push(device("Fone BT")));
        assert_eq!(fired.get(), 0);
        // 2 s: a conferência vê a saída nova, e o evento dispara uma vez.
        advance(&mut ui, 0.51);
        assert_eq!(fired.get(), 1, "a conferência de 2 s viu a saída");
        // 5 s: a última, sem mudança, não dispara de novo.
        advance(&mut ui, 3.01);
        assert_eq!(fired.get(), 1, "uma vez por mudança");
        assert_eq!(interval(&ui, id), None, "depois da série, nada agendado");
        assert_eq!(ui.next_wake(), None, "nenhum despertar sobrando");
    }

    #[test]
    fn without_a_change_the_three_checks_run_and_nothing_is_left_scheduled() {
        let (mut ui, id, fired) = watched();
        ui.system_event(aylis_core::SystemEvent::Devices);
        advance(&mut ui, 0.5);
        assert_eq!(interval(&ui, id), Some(1.5));
        advance(&mut ui, 1.51);
        assert_eq!(interval(&ui, id), Some(3.0), "a terceira, aos 5 s do aviso");
        // Um aviso novo no meio recomeça a série (de novo 0,5 s, 2 s e 5 s depois dele).
        ui.system_event(aylis_core::SystemEvent::Devices);
        advance(&mut ui, 0.5);
        assert_eq!(interval(&ui, id), Some(1.5), "a série recomeçou");
        advance(&mut ui, 1.51);
        advance(&mut ui, 3.01);
        assert_eq!(fired.get(), 0, "sem mudança, sem evento");
        assert_eq!(interval(&ui, id), None);
        assert_eq!(ui.next_wake(), None, "nenhum despertar sobrando");
    }
}
