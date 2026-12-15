//! Os componentes de aparelho com serviços de plataforma falsos: o que o app fica sabendo
//! quando falta o recurso (permissão negada, sem vibração, sem telefone), os timers que param
//! quando não há o que fazer e as ações do app num `PushTrigger` onde a plataforma executa as
//! regras.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use aylis_controls::Form;
use aylis_core::platform::*;
use aylis_core::*;

type Log = Rc<RefCell<Vec<String>>>;

fn ui() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("frm", 400.0, 300.0));
    (ui, form)
}

fn record(ui: &mut Ui, id: ComponentId, events: &[&'static str]) -> Log {
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    for &event in events {
        let log = log.clone();
        ui.on(id, event, move |_, _, args| log.borrow_mut().push(format!("{event}:{}", args.text().unwrap_or_default())));
    }
    log
}

/// O relógio andando `secs` em passos de `step`.
fn run_for(ui: &mut Ui, t: &mut f64, secs: f64, step: f64) {
    let end = *t + secs;
    while *t < end {
        *t += step;
        ui.set_time(*t);
        ui.run_timers();
        ui.process_posted();
    }
}

fn interval(ui: &Ui, id: ComponentId) -> Option<f64> {
    ui.component(id).and_then(|c| c.timed()).and_then(|t| t.timer_interval())
}

/// Sensores falsos: a localização some (a permissão negada) quando `located` desliga.
struct FakeSensors {
    located: Arc<Mutex<bool>>,
    vibrates: bool,
}

impl SensorService for FakeSensors {
    fn available(&self, sensor: Sensor) -> bool {
        sensor != Sensor::Location || *self.located.lock().unwrap()
    }
    fn set_active(&mut self, _: Sensor, _: bool) {}
    fn read(&mut self, sensor: Sensor) -> Option<Vec<f64>> {
        match sensor {
            Sensor::Location if *self.located.lock().unwrap() => Some(vec![-23.5, -46.6, 5.0, 760.0, 0.0]),
            Sensor::Compass => Some(vec![370.0]),
            Sensor::Network => Some(vec![1.0, 2.0]),
            _ => None,
        }
    }
    fn vibrate(&mut self, _: u32) -> bool {
        self.vibrates
    }
}

#[test]
fn location_denied_turns_available_off_with_on_change() {
    let (mut ui, form) = ui();
    let located = Arc::new(Mutex::new(true));
    ui.services_mut().sensors = Some(Box::new(FakeSensors { located: located.clone(), vibrates: true }));
    let loc = ui.create("Location", Some(form)).unwrap();
    let log = record(&mut ui, loc, &["on_change"]);
    ui.set_prop(loc, "active", true).unwrap();
    let mut t = 0.0;
    run_for(&mut ui, &mut t, 2.0, 0.1);
    assert_eq!(log.borrow().len(), 1);
    // O usuário nega nas configurações: a plataforma deixa de medir e diz `available` falso.
    *located.lock().unwrap() = false;
    run_for(&mut ui, &mut t, 2.0, 0.1);
    assert_eq!(log.borrow().len(), 2, "a perda da localização não avisou o app");
    assert_eq!(ui.get_prop(loc, "available").unwrap(), PropValue::Bool(false));
}

#[test]
fn compass_heading_stays_between_0_and_360() {
    let (mut ui, form) = ui();
    ui.services_mut().sensors = Some(Box::new(FakeSensors { located: Arc::new(Mutex::new(true)), vibrates: true }));
    let compass = ui.create("Compass", Some(form)).unwrap();
    ui.set_prop(compass, "active", true).unwrap();
    let mut t = 0.0;
    run_for(&mut ui, &mut t, 1.0, 0.1);
    assert_eq!(ui.get_prop(compass, "heading").unwrap().to_f64().unwrap(), 10.0);
}

#[test]
fn network_kind_is_an_enum() {
    let (mut ui, form) = ui();
    ui.services_mut().sensors = Some(Box::new(FakeSensors { located: Arc::new(Mutex::new(true)), vibrates: true }));
    let net = ui.create("Network", Some(form)).unwrap();
    let mut t = 0.0;
    run_for(&mut ui, &mut t, 3.0, 0.1);
    assert_eq!(ui.get_prop(net, "kind").unwrap(), PropValue::enum_value(NetworkKind::Cellular));
    let info = ui.prop_infos(net).into_iter().find(|p| p.name == "kind").unwrap();
    assert!(matches!(info.kind, aylis_core::prop::PropKind::Enum(_)), "{:?}", info.kind);
}

#[test]
fn vibration_reports_no_vibrator_and_wrong_arguments() {
    let (mut ui, form) = ui();
    let vib = ui.create("Vibration", Some(form)).unwrap();
    let log = record(&mut ui, vib, &["on_error"]);
    // Sem a plataforma: `false` e o motivo no `on_error`.
    assert_eq!(ui.invoke(vib, "vibrate", &[PropValue::from(100i64)]).unwrap(), PropValue::Bool(false));
    assert_eq!(log.borrow().len(), 1);
    // A duração que não é número é recusada, em vez de vibrar o padrão.
    ui.services_mut().sensors = Some(Box::new(FakeSensors { located: Arc::new(Mutex::new(true)), vibrates: true }));
    assert!(ui.invoke(vib, "vibrate", &[PropValue::from("abc")]).is_err());
    assert_eq!(ui.invoke(vib, "vibrate", &[]).unwrap(), PropValue::Bool(true));
    assert_eq!(log.borrow().len(), 1);
}

struct FakePhone(Arc<Mutex<Vec<String>>>);

impl PhoneService for FakePhone {
    fn dial(&mut self, number: &str) -> Result<(), String> {
        self.0.lock().unwrap().push(format!("dial {number}"));
        Ok(())
    }
    fn call(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn watch(&mut self, on: bool) {
        self.0.lock().unwrap().push(format!("watch {on}"));
    }
    fn state(&mut self) -> (String, String) {
        ("idle".into(), String::new())
    }
    fn lock_screen(&mut self, a: bool, b: bool) {
        self.0.lock().unwrap().push(format!("lock {a} {b}"));
    }
    fn dismiss_keyguard(&mut self) {}
}

#[test]
fn phone_stops_watching_and_checks_the_method_first() {
    let (mut ui, form) = ui();
    let calls = Arc::new(Mutex::new(Vec::new()));
    ui.services_mut().phone = Some(Box::new(FakePhone(calls.clone())));
    let phone = ui.create("Phone", Some(form)).unwrap();
    ui.set_prop(phone, "watch_state", true).unwrap();
    let mut t = 0.0;
    run_for(&mut ui, &mut t, 1.0, 0.05);
    ui.set_prop(phone, "watch_state", false).unwrap();
    run_for(&mut ui, &mut t, 1.0, 0.05);
    assert_eq!(calls.lock().unwrap().as_slice(), ["watch true", "watch false"]);
    // O número vazio não vai à plataforma.
    assert!(ui.invoke(phone, "dial", &[PropValue::from("  ")]).is_err());
    assert_eq!(calls.lock().unwrap().len(), 2);
    // Sem telefone, o método com nome errado diz o nome, e não "não faz ligações".
    ui.services_mut().phone = None;
    let e = ui.invoke(phone, "dail", &[PropValue::from("1")]).unwrap_err().to_string();
    assert!(e.contains("dail"), "{e}");
}

#[test]
fn phone_and_lock_screen_report_the_missing_platform_once() {
    let (mut ui, form) = ui();
    let phone = ui.create("Phone", Some(form)).unwrap();
    let lock = ui.create("LockScreen", Some(form)).unwrap();
    let plog = record(&mut ui, phone, &["on_error"]);
    let llog = record(&mut ui, lock, &["on_error"]);
    ui.set_prop(phone, "watch_state", true).unwrap();
    ui.set_prop(lock, "show_when_locked", true).unwrap();
    let mut t = 0.0;
    run_for(&mut ui, &mut t, 3.0, 0.05);
    assert_eq!(plog.borrow().len(), 1, "{:?}", plog.borrow());
    assert_eq!(llog.borrow().len(), 1, "{:?}", llog.borrow());
    // Avisou e parou: nenhum timer acordando à toa.
    assert_eq!(interval(&ui, phone), None);
    assert_eq!(interval(&ui, lock), None);
}

struct FakePads(Arc<Mutex<Vec<GamepadState>>>);

impl GamepadService for FakePads {
    fn pads(&mut self) -> Vec<GamepadState> {
        self.0.lock().unwrap().clone()
    }
}

#[test]
fn gamepad_tells_which_pad_left() {
    let (mut ui, form) = ui();
    let pads = Arc::new(Mutex::new(vec![GamepadState { name: "Pad Um".into(), ..Default::default() }]));
    ui.services_mut().gamepads = Some(Box::new(FakePads(pads.clone())));
    let pad = ui.create("Gamepad", Some(form)).unwrap();
    let names: Log = Rc::default();
    for event in ["on_connect", "on_disconnect"] {
        let names = names.clone();
        ui.on(pad, event, move |ui, id, _| names.borrow_mut().push(format!("{event}:{}", ui.get_prop(id, "device_name").unwrap().to_str().unwrap())));
    }
    let mut t = 0.0;
    run_for(&mut ui, &mut t, 1.0, 1.0 / 60.0);
    pads.lock().unwrap().clear();
    run_for(&mut ui, &mut t, 1.0, 1.0 / 60.0);
    assert_eq!(names.borrow().as_slice(), ["on_connect:Pad Um", "on_disconnect:Pad Um"]);
    assert_eq!(ui.get_prop(pad, "device_name").unwrap(), PropValue::from(""));
}

#[test]
fn idle_device_components_stop_their_timers() {
    let (mut ui, form) = ui();
    let pads = Arc::new(Mutex::new(Vec::new()));
    let classes = ["Gamepad", "BackgroundService", "LockScreen", "PushTrigger", "NotifyAction", "PictureInPicture", "SystemCall"];
    let ids: Vec<(&str, ComponentId)> = classes.iter().map(|c| (*c, ui.create(c, Some(form)).unwrap())).collect();
    let mut t = 0.0;
    run_for(&mut ui, &mut t, 2.0, 0.05);
    for (class, id) in &ids {
        assert_eq!(interval(&ui, *id), None, "{class} continua acordando o app sem nada a fazer");
    }
    // O Bluetooth sem a plataforma confere só de segundo em segundo (o serviço pode chegar
    // depois do form).
    let bt = ui.create("Bluetooth", Some(form)).unwrap();
    run_for(&mut ui, &mut t, 1.0, 0.05);
    assert_eq!(interval(&ui, bt), Some(1.0));
    // Com a plataforma de controles e nenhum ligado, o Gamepad confere devagar; com um, a cada
    // quadro.
    ui.services_mut().gamepads = Some(Box::new(FakePads(pads.clone())));
    let pad = ui.create("Gamepad", Some(form)).unwrap();
    run_for(&mut ui, &mut t, 1.0, 0.05);
    assert_eq!(interval(&ui, pad), Some(0.5));
    pads.lock().unwrap().push(GamepadState { name: "P".into(), ..Default::default() });
    run_for(&mut ui, &mut t, 1.0, 0.05);
    assert_eq!(interval(&ui, pad), Some(1.0 / 60.0));
    // O serviço em segundo plano ligado volta a contar.
    let bg = ids[1].1;
    ui.set_prop(bg, "active", true).unwrap();
    assert_eq!(interval(&ui, bg), Some(0.25));
}

struct FakeNfc(Arc<Mutex<Vec<String>>>);

impl NfcService for FakeNfc {
    fn available(&self) -> bool {
        true
    }
    fn set_reading(&mut self, _: bool) {}
    fn write(&mut self, message: Vec<u8>) {
        self.0.lock().unwrap().push(format!("write {}", message.len()));
    }
    fn poll(&mut self) -> Vec<NfcEvent> {
        Vec::new()
    }
}

#[test]
fn nfc_write_refuses_a_record_that_does_not_write() {
    let (mut ui, form) = ui();
    let calls = Arc::new(Mutex::new(Vec::new()));
    ui.services_mut().nfc = Some(Box::new(FakeNfc(calls.clone())));
    let nfc = ui.create("Nfc", Some(form)).unwrap();
    let e = ui.invoke(nfc, "write", &[PropValue::from(r#"[{"kind":"text","value":"a"},{"kind":"mime","value":"x"}]"#)]).unwrap_err().to_string();
    assert!(e.contains('2') && e.contains("mime"), "{e}");
    assert!(calls.lock().unwrap().is_empty(), "gravou só uma parte: {:?}", calls.lock().unwrap());
    let e = ui.invoke(nfc, "write", &[PropValue::from(r#"[{"kind":"other","value":"00"}]"#)]).unwrap_err().to_string();
    assert!(e.contains("other"), "{e}");
    assert_eq!(ui.invoke(nfc, "write", &[PropValue::from(r#"[{"kind":"uri","value":"https://aylis.dev"}]"#)]).unwrap(), PropValue::Bool(true));
    assert_eq!(calls.lock().unwrap().len(), 1);
}

struct FakePush(Arc<Mutex<Vec<PushEvent>>>);

impl PushService for FakePush {
    fn available(&self) -> bool {
        true
    }
    fn provider(&self) -> &'static str {
        "fake"
    }
    fn register(&mut self, _: &PushConfig) {}
    fn poll(&mut self) -> Vec<PushEvent> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

struct FakeActions(Arc<Mutex<Vec<String>>>);

impl ActionService for FakeActions {
    fn execute(&mut self, spec: &str, _: &str) -> Result<(), String> {
        self.0.lock().unwrap().push(format!("execute {spec}"));
        Ok(())
    }
    fn stop(&mut self, _: &str) {}
    fn set_push_rules(&mut self, rules: &str) {
        self.0.lock().unwrap().push(format!("rules {rules}"));
    }
    fn poll(&mut self) -> Vec<ActionEvent> {
        Vec::new()
    }
}

/// Uma ação do app: qualquer componente com `execute(dados)`.
#[derive(Default)]
struct AppAction {
    got: String,
}

impl Component for AppAction {
    fn class_name(&self) -> &'static str {
        "TestAppAction"
    }
    fn methods(&self) -> &'static [MethodInfo] {
        const M: &[MethodInfo] = &[MethodInfo::new("execute", &[aylis_core::prop::PropKind::String], Some(aylis_core::prop::PropKind::Bool))];
        M
    }
    fn invoke(&mut self, _: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        if method != "execute" {
            return Err(method.into());
        }
        self.got = args.first().and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        Ok(PropValue::Bool(true))
    }
}

#[test]
fn push_trigger_runs_an_app_action_where_the_platform_runs_the_rules() {
    let (mut ui, form) = ui();
    let events = Arc::new(Mutex::new(Vec::new()));
    let actions = Arc::new(Mutex::new(Vec::new()));
    ui.services_mut().push = Some(Box::new(FakePush(events.clone())));
    ui.services_mut().actions = Some(Box::new(FakeActions(actions.clone())));
    let push = ui.create("PushNotifications", Some(form)).unwrap();
    let action = ui.add(AppAction::default(), form);
    let trigger = ui.create("PushTrigger", Some(form)).unwrap();
    ui.set_prop(trigger, "source", PropValue::Component(Some(push))).unwrap();
    ui.set_prop(trigger, "action", PropValue::Component(Some(action))).unwrap();
    let log = record(&mut ui, trigger, &["on_trigger", "on_error"]);
    let mut t = 0.0;
    run_for(&mut ui, &mut t, 3.0, 0.05);
    events.lock().unwrap().push(PushEvent::Message(PushMessage { id: "m1".into(), title: "x".into(), body: "y".into(), data: r#"{"kind":"call"}"#.into() }));
    run_for(&mut ui, &mut t, 1.0, 0.05);
    assert_eq!(log.borrow().len(), 1, "{:?}", log.borrow());
    assert!(ui.get::<AppAction>(action).unwrap().got.contains("call"));
    // A plataforma não ganhou uma regra que não sabe executar.
    assert!(actions.lock().unwrap().iter().all(|a| a == "rules []"), "{:?}", actions.lock().unwrap());
}

#[test]
fn notify_action_channel_name_follows_the_language() {
    let (mut ui, form) = ui();
    let note = ui.create("NotifyAction", Some(form)).unwrap();
    assert_eq!(ui.get_prop(note, "channel_name").unwrap(), PropValue::from(""));
}
