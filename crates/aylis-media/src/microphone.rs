//! O componente [`Microphone`]: liga o microfone, mostra o nível do som e grava (WAV, M4A ou
//! Opus).

use std::cell::{Cell, RefCell};

use aylis_core::{Brush, Canvas, Color, Component, ComponentId, ControlBase, EventArgs, EventCtx, MethodInfo, PaintCtx, PointF, PropKind, PropValue, RectF, Ui, properties};

use crate::capture::{AudioInput, InputDevice, RecordFormat, RecordOptions, format_input_devices, input_devices};
use crate::device_watch::DeviceWatch;

/// Microfone com medidor de nível (a barra acende com o som). `active` liga;
/// `Microphone::record`/`stop_recording` gravam no `format` (WAV, M4A ou Opus) e nos `channels`
/// pedidos, com `pause_recording`/`resume_recording` no meio.
pub struct Microphone {
    pub base: ControlBase,
    /// A entrada: o nome ou o `id` de uma da lista `devices` (vazio: a padrão do sistema).
    pub device: String,
    /// Liga o microfone (a barra mostra o nível do som); desligado, ele fecha.
    pub active: bool,
    /// Manda a entrada para uma ou mais saídas (o formato do `output` dos players, com volume
    /// e atraso por saída); vazio: não manda.
    pub monitor: String,
    /// Os canais da gravação: 0 os da entrada, 1 mono, 2 estéreo.
    pub channels: u32,
    /// O formato da gravação: `wav` (sem perda), `m4a` (AAC do sistema; no Windows) ou `opus`
    /// (o menor; a feature `opus` do aylis-media).
    pub format: RecordFormat,
    /// A taxa do som entregue ao app pelo `audio_tap`, em Hz (0: 48000): 16000 para o
    /// reconhecimento de fala, 8000 para a telefonia.
    pub tap_rate: u32,
    /// Os canais do som entregue ao app pelo `audio_tap` (0: 2).
    pub tap_channels: u32,
    input: RefCell<Option<AudioInput>>,
    error: RefCell<Option<String>>,
    /// A lista das entradas, lida na primeira vez que alguém pede (`devices`).
    devices: RefCell<Option<String>>,
    /// A barra da última pintura (0 a 1): igual, o medidor não pede quadro a 30 por segundo.
    shown: Cell<f32>,
    /// Avisa no `on_devices_changed` quando uma entrada entra ou sai, ou a padrão muda (como o
    /// `watch` do `AudioOutput`), e a lista `devices` passa a ser a nova.
    pub watch_devices: bool,
    changes: DeviceWatch,
    /// A última lista vista pelo `watch_devices`, com que a próxima se compara.
    known: Option<Vec<InputDevice>>,
    /// Quem lê a lista (nos testes, uma falsa).
    source: fn() -> Vec<InputDevice>,
    /// Avisa quando outro programa começa ou para de usar um microfone (`on_others_change`),
    /// com a lista em `others`: a gravação automática quando uma reunião abre o microfone.
    /// Não liga o microfone deste app.
    pub watch_others: bool,
    /// Os outros programas usando o microfone agora (JSON, no formato `MicrophoneUser`).
    others: String,
    watch: Option<crate::mic_users::MicrophoneWatch>,
}

impl Default for Microphone {
    fn default() -> Self {
        Self {
            base: ControlBase::new(200.0, 24.0),
            device: String::new(),
            active: false,
            monitor: String::new(),
            channels: 0,
            format: RecordFormat::Wav,
            tap_rate: 0,
            tap_channels: 0,
            input: RefCell::default(),
            error: RefCell::default(),
            devices: RefCell::default(),
            shown: Cell::new(0.0),
            watch_devices: false,
            changes: DeviceWatch::default(),
            known: None,
            source: input_devices,
            watch_others: false,
            others: "[]".into(),
            watch: None,
        }
    }
}

impl Microphone {
    /// O nível do som agora (0 a 1); 0 com o microfone desligado.
    pub fn level(ui: &Ui, id: ComponentId) -> f32 {
        ui.get::<Microphone>(id).and_then(|m| m.input.borrow().as_ref().map(AudioInput::level)).unwrap_or(0.0)
    }

    /// O microfone aberto, para o [`AudioMixer`](crate::AudioMixer) escutar.
    pub(crate) fn tap(ui: &Ui, id: ComponentId) -> Option<crate::output::Tap> {
        ui.get::<Microphone>(id).and_then(|m| m.input.borrow().as_ref().map(AudioInput::tap))
    }

    /// O som que entra, aos pedaços (no `tap_rate` e nos `tap_channels` do componente; sem eles,
    /// 48 kHz em estéreo), para quem grava ou manda pela rede no
    /// próprio ritmo: `limit` é quanto guarda no máximo em segundos (`None`: tudo, até tirar).
    /// `None` com o microfone desligado.
    pub fn audio_tap(ui: &Ui, id: ComponentId, limit: Option<f64>) -> Option<crate::output::Tap> {
        let m = ui.get::<Microphone>(id)?;
        let rate = if m.tap_rate == 0 { crate::output::MIX_RATE } else { m.tap_rate };
        let channels = if m.tap_channels == 0 { crate::output::MIX_CHANNELS } else { m.tap_channels.min(8) as u16 };
        Self::audio_tap_as(ui, id, limit, rate, channels)
    }

    /// Como [`audio_tap`](Self::audio_tap), na taxa e nos canais pedidos aqui.
    pub fn audio_tap_as(ui: &Ui, id: ComponentId, limit: Option<f64>, rate: u32, channels: u16) -> Option<crate::output::Tap> {
        ui.get::<Microphone>(id).and_then(|m| m.input.borrow().as_ref().map(|i| i.tap_as(limit, rate, channels)))
    }

    /// As entradas do sistema (os microfones e os loopbacks), com a padrão e a de comunicação
    /// marcadas (lidas de novo a cada chamada).
    pub fn devices(ui: &Ui, id: ComponentId) -> Vec<InputDevice> {
        if let Some(m) = ui.get::<Microphone>(id) {
            *m.devices.borrow_mut() = None;
        }
        input_devices()
    }

    fn devices_json(&self) -> String {
        self.devices.borrow_mut().get_or_insert_with(|| format_input_devices(&input_devices())).clone()
    }

    fn set_devices_json(&mut self, _: String) {}

    /// Confere as entradas numa thread e avisa se mudaram (o `watch_devices`).
    fn check_devices(&mut self, ctx: &mut EventCtx<'_>) {
        self.changes.read(ctx, self.source, |ui, id, fresh| {
            let changed = ui.get_mut::<Microphone>(id).filter(|m| m.watch_devices).is_some_and(|m| {
                *m.devices.borrow_mut() = Some(format_input_devices(&fresh));
                let changed = m.known.as_ref().is_some_and(|old| *old != fresh);
                m.known = Some(fresh);
                changed
            });
            if changed {
                ui.fire(id, "on_devices_changed", &EventArgs::None);
            }
        });
    }

    fn others_json(&self) -> String {
        self.others.clone()
    }

    fn set_others_json(&mut self, _: String) {}

    /// Liga ou desliga a observação dos outros programas (`watch_others`).
    fn sync_watch(&mut self, ctx: &mut EventCtx<'_>) {
        self.watch = None;
        if !self.watch_others || ctx.ui.design_mode() {
            self.others = "[]".into();
            return;
        }
        let (poster, id) = (ctx.ui.poster(), ctx.id);
        let changed = Box::new(move |list: Vec<crate::mic_users::MicrophoneUser>| {
            let json = crate::mic_users::format_microphone_users(&list);
            poster.post(move |ui| {
                let changed = ui.get_mut::<Microphone>(id).filter(|m| m.watch.is_some()).is_some_and(|m| {
                    let changed = m.others != json;
                    m.others = json.clone();
                    changed
                });
                if changed {
                    ui.fire(id, "on_others_change", &EventArgs::Text(json));
                }
            });
        });
        match crate::mic_users::MicrophoneWatch::start(changed) {
            Ok(watch) => self.watch = Some(watch),
            Err(e) => ctx.fire("on_error", EventArgs::Text(e)),
        }
    }

    fn options(&self) -> RecordOptions {
        RecordOptions { format: self.format, channels: self.channels.min(2) as u16 }
    }

    fn apply_monitor(&self) {
        if let Some(input) = self.input.borrow().as_ref() {
            let specs = if self.monitor.trim().is_empty() { Vec::new() } else { crate::output::parse_outputs(&self.monitor) };
            input.set_monitor(specs);
        }
    }

    /// Liga (ou religa, se o dispositivo mudou) ou desliga, conforme `active`.
    fn sync(&mut self, ctx: &mut EventCtx<'_>) {
        *self.input.borrow_mut() = None;
        *self.devices.borrow_mut() = None;
        *self.error.borrow_mut() = None;
        if self.active && !ctx.ui.design_mode() {
            // Android: sem a permissão, pede (sem travar a tela) e religa quando o usuário
            // responder.
            #[cfg(target_os = "android")]
            if !crate::android_camera::has_permission("android.permission.RECORD_AUDIO") {
                let (poster, id) = (ctx.ui.poster(), ctx.id);
                *self.error.borrow_mut() = Some(aylis_core::messages::t("aguardando a permissão do microfone"));
                std::thread::spawn(move || {
                    if crate::android_camera::ensure_permission("android.permission.RECORD_AUDIO") {
                        poster.post(move |ui| {
                            let _ = ui.set_prop(id, "active", false);
                            let _ = ui.set_prop(id, "active", true);
                        });
                    }
                });
                ctx.repaint();
                return;
            }
            match AudioInput::open(&self.device) {
                Ok(input) => {
                    *self.input.borrow_mut() = Some(input);
                    self.apply_monitor();
                }
                Err(e) => {
                    ctx.fire("on_error", EventArgs::Text(e.clone()));
                    *self.error.borrow_mut() = Some(e);
                }
            }
        }
        ctx.repaint();
    }

    /// Começa a gravar (liga o microfone, se preciso).
    pub fn record(ui: &mut Ui, id: ComponentId) -> Result<(), String> {
        if !ui.get::<Microphone>(id).is_some_and(|m| m.active) {
            let _ = ui.set_prop(id, "active", true);
        }
        let m = ui.get::<Microphone>(id).ok_or("não é um Microphone")?;
        if let Some(e) = m.error.borrow().clone() {
            return Err(e);
        }
        m.input.borrow().as_ref().ok_or_else(|| aylis_core::messages::t("microfone desligado"))?.start_recording();
        Ok(())
    }

    /// Para de gravar e salva em `path`, no `format` e nos `channels` do componente; devolve a
    /// duração (s).
    pub fn stop_recording(ui: &Ui, id: ComponentId, path: &std::path::Path) -> Result<f64, String> {
        ui.get::<Microphone>(id).ok_or("não é um Microphone")?.stop_into(path)
    }

    /// Pausa a gravação: o que entrar até o `resume_recording` não fica.
    pub fn pause_recording(ui: &Ui, id: ComponentId) -> Result<(), String> {
        ui.get::<Microphone>(id).ok_or("não é um Microphone")?.with_input(AudioInput::pause_recording)
    }

    /// Continua a gravação pausada.
    pub fn resume_recording(ui: &Ui, id: ComponentId) -> Result<(), String> {
        ui.get::<Microphone>(id).ok_or("não é um Microphone")?.with_input(AudioInput::resume_recording)
    }

    pub fn is_recording(ui: &Ui, id: ComponentId) -> bool {
        ui.get::<Microphone>(id).is_some_and(|m| m.input.borrow().as_ref().is_some_and(AudioInput::is_recording))
    }

    /// A gravação está pausada.
    pub fn is_recording_paused(ui: &Ui, id: ComponentId) -> bool {
        ui.get::<Microphone>(id).is_some_and(|m| m.input.borrow().as_ref().is_some_and(AudioInput::is_recording_paused))
    }

    fn with_input(&self, f: impl FnOnce(&AudioInput) -> Result<(), String>) -> Result<(), String> {
        let input = self.input.borrow();
        f(input.as_ref().ok_or_else(|| aylis_core::messages::t("microfone desligado"))?)
    }

    fn stop_into(&self, path: &std::path::Path) -> Result<f64, String> {
        let input = self.input.borrow();
        input.as_ref().ok_or_else(|| aylis_core::messages::t("microfone desligado"))?.stop_recording_as(path, self.options())
    }
}

impl aylis_core::Timed for Microphone {
    fn timer_interval(&self) -> Option<f64> {
        self.watch_devices.then(|| self.changes.interval()).flatten()
    }

    fn timer_take_restart(&mut self) -> bool {
        self.changes.take_restart()
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        self.changes.tick(ctx);
        self.check_devices(ctx);
    }
}

impl Component for Microphone {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "Microphone"
    }

    fn control(&self) -> Option<&ControlBase> {
        Some(&self.base)
    }

    fn control_mut(&mut self) -> Option<&mut ControlBase> {
        Some(&mut self.base)
    }

    properties! {
        device: String => "Behavior",
        active: bool => "Behavior",
        monitor: String as RecordList(&crate::OUTPUT_SPEC_RECORD) => "Behavior",
        channels: u32 => "Behavior",
        format: RecordFormat => "Behavior",
        tap_rate: u32 [min(0.0), max(384000.0)] => "Behavior",
        tap_channels: u32 [min(0.0), max(8.0)] => "Behavior",
        watch_devices: bool => "Behavior",
        watch_others: bool => "Behavior";
        events: on_error: String, on_devices_changed: (), on_others_change: String;
        computed: devices: String as RecordList(&crate::capture::INPUT_DEVICE_RECORD) => devices_json / set_devices_json,
            others: String as RecordList(&crate::mic_users::MICROPHONE_USER_RECORD) => others_json / set_others_json
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("record", &[], None),
            MethodInfo::new("stop_recording", &[PropKind::String], Some(PropKind::Float)).params(&["path"]),
            MethodInfo::new("pause_recording", &[], None),
            MethodInfo::new("resume_recording", &[], None),
            MethodInfo::new("is_recording", &[], Some(PropKind::Bool)),
        ];
        METHODS
    }

    /// Pelo nome (o código usa as funções do tipo).
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "record" => {
                if !self.active {
                    self.active = true;
                    self.sync(ctx);
                }
                if let Some(e) = self.error.borrow().clone() {
                    return Err(e);
                }
                self.with_input(|i| {
                    i.start_recording();
                    Ok(())
                })?;
                ctx.repaint();
                Ok(PropValue::Null)
            }
            "stop_recording" => {
                let path = args.first().and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
                let seconds = self.stop_into(std::path::Path::new(&path))?;
                ctx.repaint();
                Ok(PropValue::Float(seconds))
            }
            "pause_recording" => self.with_input(AudioInput::pause_recording).map(|_| PropValue::Null),
            "resume_recording" => self.with_input(AudioInput::resume_recording).map(|_| PropValue::Null),
            "is_recording" => Ok(PropValue::Bool(self.input.borrow().as_ref().is_some_and(AudioInput::is_recording))),
            _ => Err(format!("Microphone não tem o método '{method}'")),
        }
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        match name {
            "active" | "device" => self.sync(ctx),
            "monitor" => self.apply_monitor(),
            "watch_others" => self.sync_watch(ctx),
            "watch_devices" => {
                self.known = None;
                // A lista de partida, para o primeiro aviso ter com o que comparar.
                if self.watch_devices {
                    self.check_devices(ctx);
                }
                ctx.ui.sync_timer(ctx.id);
            }
            _ => {}
        }
    }

    /// Os aparelhos mudaram: a lista guardada venceu, e o `watch_devices` confere a nova.
    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn std::any::Any) {
        if !message.is::<aylis_core::system_state::DevicesChanged>() || ctx.ui.design_mode() {
            return;
        }
        *self.devices.borrow_mut() = None;
        if self.watch_devices {
            self.changes.notice(ctx);
            self.check_devices(ctx);
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let theme = ctx.theme;
        canvas.fill_rect(r, r.height / 2.0, &Brush::Solid(theme.color("background")));
        let level = self.input.borrow().as_ref().map_or(0.0, AudioInput::level);
        // Escala logarítmica: a fala comum fica no meio da barra.
        let shown = if level <= 0.0 { 0.0 } else { (1.0 + (level.max(0.001).log10() / 3.0)).clamp(0.0, 1.0) };
        let color = if shown > 0.9 { theme.color("danger") } else if shown > 0.7 { theme.color_if_any("level_warning").unwrap_or(Color::rgb(0xF5, 0x9E, 0x0B)) } else { theme.color("success") };
        if shown > 0.0 {
            canvas.fill_rect(RectF::new(r.x, r.y, r.width * shown, r.height), r.height / 2.0, &Brush::Solid(color));
        }
        let recording = self.input.borrow().as_ref().is_some_and(AudioInput::is_recording);
        if recording {
            canvas.fill_ellipse(RectF::new(r.right() - r.height + 6.0, r.y + 6.0, r.height - 12.0, r.height - 12.0), &Brush::Solid(theme.color("danger")));
        }
        if let Some(e) = self.error.borrow().as_ref() {
            let mut t = ctx.text_style();
            t.color = theme.color("danger");
            t.font.size = (t.font.size - 2.0).max(9.0);
            canvas.draw_text(&format!("⚠ {e}"), r.inflate(-6.0), &t);
        }
        // Ligado: o medidor anda a 30 quadros por segundo enquanto o nível muda; parado (o
        // silêncio), só confere 4 vezes por segundo se voltou o som.
        let changed = (self.shown.replace(shown) - shown).abs() > 0.002;
        if self.input.borrow().is_some() {
            ctx.request_frame_at(ctx.time + if changed || recording { 1.0 / 30.0 } else { 0.25 });
        }
        let _ = PointF::ZERO;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        /// A lista que a fonte falsa devolve (o teste muda no meio).
        static FAKE: RefCell<Vec<InputDevice>> = const { RefCell::new(Vec::new()) };
    }

    fn device(name: &str, is_default: bool) -> InputDevice {
        InputDevice { name: name.into(), id: name.into(), is_default, ..Default::default() }
    }

    fn fake_inputs() -> Vec<InputDevice> {
        FAKE.with(|f| f.borrow().clone())
    }

    /// Pedido de um app: o microfone que entra e a troca do padrão avisam, e a lista é a nova.
    #[test]
    fn the_inputs_that_change_fire_the_event_once_each() {
        FAKE.with(|f| *f.borrow_mut() = vec![device("Interno", true)]);
        let mut ui = Ui::new();
        ui.set_devices_notified(true);
        ui.set_time(10.0);
        let root = ui.add_root(aylis_controls::Form::new("f", 200.0, 100.0));
        let id = ui.add(Microphone { changes: DeviceWatch::notified(), source: fake_inputs, ..Microphone::default() }, root);
        let fired = std::rc::Rc::new(Cell::new(0));
        let f = fired.clone();
        ui.on(id, "on_devices_changed", move |_, _, _| f.set(f.get() + 1));
        let settle = |ui: &mut Ui| {
            ui.system_event(aylis_core::SystemEvent::Devices);
            for _ in 0..12 {
                ui.advance(0.51);
                ui.process_posted();
            }
        };
        FAKE.with(|f| f.borrow_mut().push(device("Fone BT", false)));
        settle(&mut ui);
        assert_eq!(fired.get(), 0, "desligado por padrão");
        assert!(!ui.sound_devices_watched());

        ui.set_prop(id, "watch_devices", true).unwrap();
        ui.process_posted();
        assert_eq!(fired.get(), 0, "a lista de partida não é mudança");
        assert!(ui.sound_devices_watched());
        FAKE.with(|f| *f.borrow_mut() = vec![device("Interno", false), device("Fone BT", true)]);
        settle(&mut ui);
        assert_eq!(fired.get(), 1, "a troca da entrada padrão, uma vez");
        let list = ui.get_prop(id, "devices").unwrap();
        assert!(list.to_str().unwrap().contains("Fone BT"), "{list:?}");
        settle(&mut ui);
        assert_eq!(fired.get(), 1, "o aviso sem mudança na lista não dispara");
        assert_eq!(ui.next_wake(), None, "parado, nada agendado");
    }
}
