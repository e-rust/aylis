//! O `BackgroundService` com um serviço de plataforma falso: os vários tipos juntos (`kind`
//! com `|`), a troca dos tipos com o serviço rodando, o que o sistema avisa (a recusa ao subir
//! e o fim do tempo) e o serviço como ação de um `PushTrigger`.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use aylis_controls::{Form, ServiceTypes};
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

fn run_for(ui: &mut Ui, t: &mut f64, secs: f64) {
    let end = *t + secs;
    while *t < end {
        *t += 0.05;
        ui.set_time(*t);
        ui.run_timers();
        ui.process_posted();
    }
}

/// O serviço do sistema falso: anota cada `start`/`stop` e devolve os eventos postos em `events`.
#[derive(Clone, Default)]
struct FakeHost {
    calls: Arc<Mutex<Vec<String>>>,
    events: Arc<Mutex<Vec<BackgroundEvent>>>,
}

impl BackgroundHost for FakeHost {
    fn start(&mut self, title: &str, _: &str, kind: &str, _: bool) -> Result<(), String> {
        self.calls.lock().unwrap().push(format!("start {kind} {title}"));
        Ok(())
    }
    fn stop(&mut self) {
        self.calls.lock().unwrap().push("stop".into());
    }
    fn poll(&mut self) -> Vec<BackgroundEvent> {
        std::mem::take(&mut *self.events.lock().unwrap())
    }
}

#[test]
fn kind_takes_several_types_and_refuses_unknown_ones() {
    let (mut ui, form) = ui();
    let svc = ui.create("BackgroundService", Some(form)).unwrap();
    let info = ui.prop_infos(svc).into_iter().find(|p| p.name == "kind").unwrap();
    assert!(matches!(info.kind, aylis_core::prop::PropKind::Set(_)), "{:?}", info.kind);
    assert_eq!(ui.get_prop(svc, "kind").unwrap(), PropValue::Set(vec!["dataSync".into()]), "o padrão");
    ui.set_prop(svc, "kind", "phoneCall|microphone|camera").unwrap();
    let kind = ui.get::<aylis_controls::BackgroundService>(svc).unwrap().kind;
    assert_eq!(kind, ServiceTypes::PHONE_CALL | ServiceTypes::MICROPHONE | ServiceTypes::CAMERA);
    assert_eq!(kind.android(), "phoneCall|microphone|camera");
    ui.set_prop(svc, "kind", PropValue::Set(vec!["specialUse".into()])).unwrap();
    assert_eq!(ui.get::<aylis_controls::BackgroundService>(svc).unwrap().kind, ServiceTypes::SPECIAL_USE);
    assert!(ui.set_prop(svc, "kind", "phoneCall|telepatia").is_err());
    assert_eq!(ServiceTypes::NONE.android(), "dataSync", "sem tipo, o padrão do Android");
}

#[test]
fn changing_the_types_while_running_restarts_the_platform_service() {
    let (mut ui, form) = ui();
    let host = FakeHost::default();
    ui.services_mut().background = Some(Box::new(host.clone()));
    let svc = ui.create("BackgroundService", Some(form)).unwrap();
    ui.set_prop(svc, "kind", "phoneCall|microphone").unwrap();
    ui.set_prop(svc, "title", "Chamada").unwrap();
    assert!(host.calls.lock().unwrap().is_empty(), "desligado, mudar não liga");
    ui.set_prop(svc, "active", true).unwrap();
    let mut t = 0.0;
    run_for(&mut ui, &mut t, 0.5);
    // A chamada passa de voz para vídeo: os tipos novos, sem parar.
    ui.set_prop(svc, "kind", "phoneCall|microphone|camera").unwrap();
    ui.set_prop(svc, "active", false).unwrap();
    assert_eq!(host.calls.lock().unwrap().as_slice(), ["start phoneCall|microphone Chamada", "start phoneCall|microphone|camera Chamada", "stop"]);
}

#[test]
fn the_platform_refusal_and_the_timeout_reach_the_app_and_turn_it_off() {
    let (mut ui, form) = ui();
    let host = FakeHost::default();
    ui.services_mut().background = Some(Box::new(host.clone()));
    let svc = ui.create("BackgroundService", Some(form)).unwrap();
    let log = record(&mut ui, svc, &["on_error", "on_timeout"]);
    ui.set_prop(svc, "kind", "camera").unwrap();
    ui.set_prop(svc, "active", true).unwrap();
    let mut t = 0.0;
    run_for(&mut ui, &mut t, 0.5);
    log.borrow_mut().retain(|l| !l.contains("src/background.rs"));
    host.events.lock().unwrap().push(BackgroundEvent::Error("sem a permissão da câmera".into()));
    run_for(&mut ui, &mut t, 0.5);
    assert_eq!(log.borrow().as_slice(), ["on_error:sem a permissão da câmera"]);
    assert_eq!(ui.get_prop(svc, "active").unwrap(), PropValue::Bool(false), "o serviço parou: active desliga");
    // Ligado de novo com outro tipo, o tempo do dataSync acaba.
    ui.set_prop(svc, "kind", "dataSync").unwrap();
    ui.set_prop(svc, "active", true).unwrap();
    run_for(&mut ui, &mut t, 0.5);
    log.borrow_mut().clear();
    host.events.lock().unwrap().push(BackgroundEvent::Timeout("dataSync".into()));
    run_for(&mut ui, &mut t, 0.5);
    assert_eq!(log.borrow().as_slice(), ["on_timeout:dataSync"]);
    assert_eq!(ui.get_prop(svc, "active").unwrap(), PropValue::Bool(false));
    assert_eq!(host.calls.lock().unwrap().iter().filter(|c| c.starts_with("start")).count(), 2);
    // O que aconteceu com a tela fechada (o tempo que acabou antes) chega ao ligar de novo, sem
    // desligar o que o app acabou de ligar.
    log.borrow_mut().clear();
    host.events.lock().unwrap().push(BackgroundEvent::Timeout("dataSync".into()));
    ui.set_prop(svc, "active", true).unwrap();
    run_for(&mut ui, &mut t, 0.5);
    assert_eq!(log.borrow().iter().filter(|l| l.starts_with("on_timeout")).count(), 1, "{:?}", log.borrow());
    assert_eq!(ui.get_prop(svc, "active").unwrap(), PropValue::Bool(true));
    assert_eq!(host.calls.lock().unwrap().iter().filter(|c| c.starts_with("start")).count(), 3);
    assert_eq!(BackgroundEvent::parse_line("timeout\tdataSync"), Some(BackgroundEvent::Timeout("dataSync".into())));
    assert_eq!(BackgroundEvent::parse_line("error\tsem permissão"), Some(BackgroundEvent::Error("sem permissão".into())));
    assert_eq!(BackgroundEvent::parse_line("outro\tx"), None);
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

/// Onde a plataforma executa as regras (o Android), a regra leva o serviço com os tipos, para
/// ligar com o app fechado.
#[test]
fn a_push_rule_can_start_the_background_service_on_the_platform() {
    let (mut ui, form) = ui();
    let actions = Arc::new(Mutex::new(Vec::new()));
    ui.services_mut().push = Some(Box::new(FakePush(Arc::default())));
    ui.services_mut().actions = Some(Box::new(FakeActions(actions.clone())));
    let push = ui.create("PushNotifications", Some(form)).unwrap();
    let svc = ui.create("BackgroundService", Some(form)).unwrap();
    ui.set_name(svc, "conexao").unwrap();
    ui.set_prop(svc, "kind", "specialUse").unwrap();
    ui.set_prop(svc, "title", "Conectado").unwrap();
    let trigger = ui.create("PushTrigger", Some(form)).unwrap();
    ui.set_prop(trigger, "source", PropValue::Component(Some(push))).unwrap();
    ui.set_prop(trigger, "action", PropValue::Component(Some(svc))).unwrap();
    ui.set_prop(trigger, "filter", "kind=wake").unwrap();
    let mut t = 0.0;
    run_for(&mut ui, &mut t, 3.0);
    let rules = actions.lock().unwrap().iter().rev().find(|a| a.starts_with("rules")).cloned().unwrap();
    assert!(rules.contains(r#""type":"service""#) && rules.contains(r#""kind":"specialUse""#) && rules.contains(r#""title":"Conectado""#), "{rules}");
    assert!(rules.contains(r#""filter":"kind=wake""#), "{rules}");
}

/// Sem o serviço de ações (o app aberto, fora do Android), a mensagem que casa liga o serviço
/// pelo `execute`.
#[test]
fn a_push_rule_starts_the_background_service_with_the_app_open() {
    let (mut ui, form) = ui();
    let events = Arc::new(Mutex::new(Vec::new()));
    let host = FakeHost::default();
    ui.services_mut().push = Some(Box::new(FakePush(events.clone())));
    ui.services_mut().background = Some(Box::new(host.clone()));
    let push = ui.create("PushNotifications", Some(form)).unwrap();
    let svc = ui.create("BackgroundService", Some(form)).unwrap();
    ui.set_prop(svc, "kind", "specialUse").unwrap();
    let trigger = ui.create("PushTrigger", Some(form)).unwrap();
    ui.set_prop(trigger, "source", PropValue::Component(Some(push))).unwrap();
    ui.set_prop(trigger, "action", PropValue::Component(Some(svc))).unwrap();
    let mut t = 0.0;
    run_for(&mut ui, &mut t, 1.0);
    assert_eq!(ui.get_prop(svc, "active").unwrap(), PropValue::Bool(false));
    events.lock().unwrap().push(PushEvent::Message(PushMessage { id: "m1".into(), data: r#"{"kind":"wake"}"#.into(), ..Default::default() }));
    run_for(&mut ui, &mut t, 1.0);
    assert_eq!(ui.get_prop(svc, "active").unwrap(), PropValue::Bool(true));
    assert_eq!(host.calls.lock().unwrap().first().map(String::as_str), Some("start specialUse Rodando em segundo plano"));
}
