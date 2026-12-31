//! O que os componentes do aparelho contam ao app: a situação da permissão da localização, o
//! controle de jogo que entrou ou saiu, os dados de uma ação que não são um objeto JSON e o
//! push sem consultar a plataforma de tempos em tempos.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use aylis_controls::{Form, GamepadDevice};
use aylis_core::platform::*;
use aylis_core::*;

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("t", 100.0, 100.0));
    (ui, form)
}

fn record(ui: &mut Ui, id: ComponentId, events: &[&'static str]) -> Rc<RefCell<Vec<String>>> {
    let log = Rc::new(RefCell::new(Vec::new()));
    for &event in events {
        let log = log.clone();
        ui.on(id, event, move |_, _, args| log.borrow_mut().push(format!("{event}:{}", args.text().unwrap_or_default())));
    }
    log
}

fn step(ui: &mut Ui, t: &mut f64) {
    *t += 1.5;
    ui.set_time(*t);
    ui.run_timers();
    ui.process_posted();
}

struct Asked(Arc<Mutex<PermissionState>>);

impl PermissionService for Asked {
    fn state(&self, permission: Permission) -> PermissionState {
        assert_eq!(permission, Permission::Location);
        *self.0.lock().unwrap()
    }
    fn request(&mut self, _: Vec<Permission>, _: Box<dyn FnOnce(Vec<(Permission, PermissionState)>) + Send>) {}
}

#[test]
fn location_tells_denied_from_missing() {
    let (mut ui, form) = setup();
    let state = Arc::new(Mutex::new(PermissionState::Prompt));
    ui.services_mut().permissions = Some(Box::new(Asked(state.clone())));
    let location = ui.create("Location", Some(form)).unwrap();
    ui.set_prop(location, "active", true).unwrap();
    let log = record(&mut ui, location, &["on_permission_change", "on_change"]);
    let mut t = 0.0;
    step(&mut ui, &mut t);
    assert_eq!(ui.get_prop(location, "permission").unwrap(), PropValue::enum_value(PermissionState::Prompt));
    assert!(log.borrow().is_empty(), "ainda perguntando: nada mudou");
    *state.lock().unwrap() = PermissionState::Denied;
    step(&mut ui, &mut t);
    step(&mut ui, &mut t);
    assert_eq!(ui.get_prop(location, "permission").unwrap(), PropValue::enum_value(PermissionState::Denied));
    assert_eq!(*log.borrow(), ["on_permission_change:"], "uma vez por mudança, sem on_change");
    // Num sistema sem essa permissão, "não tem" em vez de "negada".
    ui.services_mut().permissions = None;
    step(&mut ui, &mut t);
    assert_eq!(ui.get_prop(location, "permission").unwrap(), PropValue::enum_value(PermissionState::Unavailable));
}

struct Pads(Arc<Mutex<Vec<GamepadState>>>);

impl GamepadService for Pads {
    fn pads(&mut self) -> Vec<GamepadState> {
        self.0.lock().unwrap().clone()
    }
}

#[test]
fn gamepad_names_every_device_that_comes_and_goes() {
    let (mut ui, form) = setup();
    let pads = Arc::new(Mutex::new(Vec::new()));
    ui.services_mut().gamepads = Some(Box::new(Pads(pads.clone())));
    let pad = ui.create("Gamepad", Some(form)).unwrap();
    let seen: Rc<RefCell<Vec<GamepadDevice>>> = Rc::default();
    let sink = seen.clone();
    ui.on(pad, "on_device_change", move |_, _, args| sink.borrow_mut().push(<GamepadDevice as EventValue>::from_args(args).unwrap()));
    let named = |n: &str| GamepadState { name: n.into(), ..Default::default() };
    let device = |index: u32, name: &str, connected: bool| GamepadDevice { index, name: name.into(), connected };
    let mut t = 0.0;
    *pads.lock().unwrap() = vec![named("Xbox")];
    step(&mut ui, &mut t);
    // O segundo não é o do `index` (0): só este evento avisa.
    *pads.lock().unwrap() = vec![named("Xbox"), named("DualSense")];
    step(&mut ui, &mut t);
    assert_eq!(*seen.borrow(), [device(0, "Xbox", true), device(1, "DualSense", true)]);
    // O primeiro sai: o outro muda de posição, mas não entrou nem saiu.
    seen.borrow_mut().clear();
    *pads.lock().unwrap() = vec![named("DualSense")];
    step(&mut ui, &mut t);
    assert_eq!(*seen.borrow(), [device(0, "Xbox", false)]);
    // Dois iguais: o segundo conta.
    seen.borrow_mut().clear();
    *pads.lock().unwrap() = vec![named("DualSense"), named("DualSense")];
    step(&mut ui, &mut t);
    assert_eq!(*seen.borrow(), [device(1, "DualSense", true)]);
}

struct Shown(Arc<Mutex<Vec<String>>>);

impl NotificationService for Shown {
    fn notify(&mut self, n: &SystemNotification) -> Result<(), String> {
        self.0.lock().unwrap().push(n.title.clone());
        Ok(())
    }
}

#[test]
fn actions_warn_when_the_data_is_not_an_object() {
    let (mut ui, form) = setup();
    let shown = Arc::new(Mutex::new(Vec::new()));
    ui.services_mut().notifications = Some(Box::new(Shown(shown.clone())));
    for class in ["NotifyAction", "WakeAppAction"] {
        let action = ui.create(class, Some(form)).unwrap();
        ui.set_prop(action, "title", "Pedido {order}").unwrap();
        let log = record(&mut ui, action, &["on_error"]);
        shown.lock().unwrap().clear();
        for good in ["{\"order\":\"7\"}", "", "{}"] {
            ui.invoke(action, "execute", &[good.into()]).unwrap();
        }
        assert!(log.borrow().is_empty(), "{class}: {:?}", log.borrow());
        for bad in ["pedido 7", "[1,2]", "{\"order\":"] {
            ui.invoke(action, "execute", &[bad.into()]).unwrap();
        }
        assert_eq!(log.borrow().len(), 3, "{class}");
        assert!(log.borrow()[0].contains("JSON"), "{class}: {:?}", log.borrow());
        // A notificação continua saindo.
        assert_eq!(shown.lock().unwrap().len(), 6, "{class}");
    }
}

/// O push que avisa por fora (`needs_polling` falso) e conta quantas vezes foi consultado.
struct Pushed(Arc<Mutex<(usize, usize)>>);

impl PushService for Pushed {
    fn available(&self) -> bool {
        true
    }
    fn provider(&self) -> &'static str {
        "apns"
    }
    fn register(&mut self, _: &PushConfig) {
        self.0.lock().unwrap().0 += 1;
    }
    fn poll(&mut self) -> Vec<PushEvent> {
        self.0.lock().unwrap().1 += 1;
        Vec::new()
    }
    fn needs_polling(&self) -> bool {
        false
    }
}

/// Os dois casos do push num teste só: a fila de eventos é do processo.
#[test]
fn push_waits_without_polling_and_the_trigger_warns_about_the_data() {
    let (mut ui, form) = setup();
    let calls = Arc::new(Mutex::new((0, 0)));
    ui.services_mut().push = Some(Box::new(Pushed(calls.clone())));
    let push = ui.create("PushNotifications", Some(form)).unwrap();
    let log = record(&mut ui, push, &["on_token", "on_message"]);
    let mut t = 0.0;
    for _ in 0..6 {
        step(&mut ui, &mut t);
    }
    assert_eq!(*calls.lock().unwrap(), (1, 1), "registrou, e o timer parou");
    // O que chega acorda o componente, sem o timer.
    push_event(PushEvent::Token("abc".into()));
    ui.process_posted();
    assert_eq!(*log.borrow(), ["on_token:abc"]);
    assert_eq!(ui.get_prop(push, "token").unwrap(), PropValue::from("abc"));

    let trigger = ui.create("PushTrigger", Some(form)).unwrap();
    ui.set_prop(trigger, "source", PropValue::Component(Some(push))).unwrap();
    ui.set_prop(trigger, "filter", "kind=call").unwrap();
    let errors = record(&mut ui, trigger, &["on_error", "on_trigger"]);
    push_event(PushEvent::Message(PushMessage { data: "{\"kind\":\"chat\"}".into(), ..Default::default() }));
    push_event(PushEvent::Message(PushMessage { data: "kind=call".into(), ..Default::default() }));
    for _ in 0..3 {
        ui.process_posted();
    }
    assert_eq!(errors.borrow().len(), 1, "{:?}", errors.borrow());
    assert!(errors.borrow()[0].starts_with("on_error:"));
    assert_eq!(log.borrow().len(), 3, "as mensagens chegam ao app do mesmo jeito");

    // O componente liberado deixa de ser chamado.
    ui.free(push);
    push_event(PushEvent::Token("depois".into()));
    ui.process_posted();
    take_push_events();
}
