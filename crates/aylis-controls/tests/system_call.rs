//! O `SystemCall` com um serviço de plataforma falso: a conta registrada, os métodos chegando
//! ao serviço, os eventos do sistema chegando ao app (também os guardados com o app fechado,
//! antes de o form existir), o `BackgroundService` ligado enquanto há chamada em curso e a
//! chamada recebida pelo push (a regra do `PushTrigger`).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use aylis_controls::{Form, SystemCallAudio, SystemCallDtmf, SystemCallEnd, SystemCallHold};
use aylis_core::platform::{
    ActionEvent, ActionService, CallAudioRoute, CallEndReason, PushConfig, PushEvent, PushMessage, PushService, SystemCallAccount, SystemCallEvent, SystemCallEventKind,
    SystemCallInfo, SystemCallService,
};
use aylis_core::*;

#[derive(Default)]
struct CallLog {
    supported: bool,
    accounts: Vec<SystemCallAccount>,
    calls: Vec<String>,
    events: Vec<SystemCallEvent>,
}

type Link = Arc<Mutex<CallLog>>;

struct FakeCalls(Link);

impl SystemCallService for FakeCalls {
    fn supported(&self) -> bool {
        self.0.lock().unwrap().supported
    }
    fn configure(&mut self, account: &SystemCallAccount) -> Result<(), String> {
        self.0.lock().unwrap().accounts.push(account.clone());
        Ok(())
    }
    fn report_incoming(&mut self, owner: &str, c: &SystemCallInfo) -> Result<(), String> {
        self.0.lock().unwrap().calls.push(format!("incoming {owner} {} {} {} {}", c.call_id, c.caller_name, c.address, c.video));
        Ok(())
    }
    fn start_outgoing(&mut self, owner: &str, c: &SystemCallInfo) -> Result<(), String> {
        self.0.lock().unwrap().calls.push(format!("outgoing {owner} {} {} {}", c.call_id, c.address, c.video));
        Ok(())
    }
    fn set_active(&mut self, call_id: &str) -> Result<(), String> {
        self.0.lock().unwrap().calls.push(format!("active {call_id}"));
        Ok(())
    }
    fn set_held(&mut self, call_id: &str, held: bool) -> Result<(), String> {
        self.0.lock().unwrap().calls.push(format!("held {call_id} {held}"));
        Ok(())
    }
    fn end(&mut self, call_id: &str, reason: CallEndReason) -> Result<(), String> {
        self.0.lock().unwrap().calls.push(format!("end {call_id} {}", reason.name()));
        Ok(())
    }
    fn set_audio_route(&mut self, route: CallAudioRoute) -> Result<(), String> {
        self.0.lock().unwrap().calls.push(format!("route {}", route.name()));
        Ok(())
    }
    fn poll(&mut self) -> Vec<SystemCallEvent> {
        std::mem::take(&mut self.0.lock().unwrap().events)
    }
}

fn record(ui: &mut Ui, id: ComponentId, events: &[&'static str]) -> Rc<RefCell<Vec<(String, String)>>> {
    let log = Rc::new(RefCell::new(Vec::new()));
    for &event in events {
        let log = log.clone();
        ui.on(id, event, move |_, _, args| log.borrow_mut().push((event.to_string(), args.text().unwrap_or_default().to_string())));
    }
    log
}

/// Os eventos guardados à espera do componente são do processo: um teste de cada vez.
static SERIAL: Mutex<()> = Mutex::new(());

fn step(ui: &mut Ui, t: &mut f64) {
    *t += 1.0;
    ui.set_time(*t);
    ui.run_timers();
    ui.process_posted();
    ui.process_events();
}

fn event(owner: &str, call_id: &str, kind: SystemCallEventKind) -> SystemCallEvent {
    SystemCallEvent { owner: owner.into(), call_id: call_id.into(), kind }
}

/// Um form `frmChamada` com o `SystemCall` (`call`) e o `BackgroundService` (`servico`) ligado a ele.
fn call_form(ui: &mut Ui) -> (ComponentId, ComponentId, ComponentId) {
    aylis_controls::register(ui);
    let form = ui.add_root(Form::new("frmChamada", 100.0, 100.0));
    ui.set_name(form, "frmChamada").unwrap();
    ui.set_prop(form, "caption", "Conversa").unwrap();
    ui.set_main_form(form);
    let call = ui.create("SystemCall", Some(form)).unwrap();
    ui.set_name(call, "call").unwrap();
    let service = ui.create("BackgroundService", Some(form)).unwrap();
    ui.set_name(service, "servico").unwrap();
    ui.set_prop(service, "kind", "phoneCall|microphone").unwrap();
    ui.set_prop(call, "service", PropValue::Component(Some(service))).unwrap();
    (form, call, service)
}

fn service_active(ui: &Ui, service: ComponentId) -> bool {
    ui.get_prop(service, "active").unwrap() == PropValue::Bool(true)
}

#[test]
fn methods_reach_the_service_and_system_events_reach_the_app() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut ui = Ui::new();
    let (_form, call, service) = call_form(&mut ui);
    let link: Link = Arc::new(Mutex::new(CallLog { supported: true, ..Default::default() }));
    ui.services_mut().system_call = Some(Box::new(FakeCalls(link.clone())));
    let log = record(&mut ui, call, &["on_answer", "on_reject", "on_end", "on_hold", "on_dtmf", "on_audio_route", "on_error"]);
    let mut t = 0.0;

    // A conta vai no primeiro timer (sem `account_label`: o título do form principal), e de novo
    // só quando muda.
    step(&mut ui, &mut t);
    step(&mut ui, &mut t);
    assert_eq!(link.lock().unwrap().accounts, [SystemCallAccount { label: "Conversa".into(), supports_video: true, ring_timeout: 45 }]);
    assert_eq!(ui.get_prop(call, "supported").unwrap(), PropValue::Bool(true));
    ui.set_prop(call, "account_label", "Conversa Vídeo").unwrap();
    ui.set_prop(call, "ring_timeout", 30u32).unwrap();
    step(&mut ui, &mut t);
    assert_eq!(link.lock().unwrap().accounts.last().unwrap(), &SystemCallAccount { label: "Conversa Vídeo".into(), supports_video: true, ring_timeout: 30 });

    // A chamada recebida: o serviço do app só liga quando ela é atendida.
    ui.invoke(call, "report_incoming", &["c1".into(), "Ana".into(), "ana@exemplo".into(), true.into()]).unwrap();
    assert_eq!(link.lock().unwrap().calls.last().unwrap(), "incoming frmChamada.call c1 Ana ana@exemplo true");
    assert!(!service_active(&ui, service));
    link.lock().unwrap().events.push(event("frmChamada.call", "c1", SystemCallEventKind::Answer));
    step(&mut ui, &mut t);
    assert_eq!(log.borrow().last().unwrap(), &("on_answer".to_string(), "c1".to_string()));
    assert!(service_active(&ui, service), "atendida: o serviço em primeiro plano liga");

    // A ligação de celular põe a chamada em espera e tira dela; o dígito; a rota do som.
    link.lock().unwrap().events.extend([
        event("frmChamada.call", "c1", SystemCallEventKind::Hold(true)),
        event("frmChamada.call", "c1", SystemCallEventKind::Hold(false)),
        event("frmChamada.call", "c1", SystemCallEventKind::Dtmf('5')),
        event("frmChamada.call", "c1", SystemCallEventKind::AudioRoute { current: CallAudioRoute::Bluetooth, available: vec![CallAudioRoute::Earpiece, CallAudioRoute::Speaker, CallAudioRoute::Bluetooth] }),
    ]);
    step(&mut ui, &mut t);
    let events = log.borrow().clone();
    let holds: Vec<SystemCallHold> = events.iter().filter(|(n, _)| n == "on_hold").map(|(_, v)| serde_json::from_str(v).unwrap()).collect();
    assert_eq!(holds, [SystemCallHold { call_id: "c1".into(), held: true }, SystemCallHold { call_id: "c1".into(), held: false }]);
    let dtmf: SystemCallDtmf = serde_json::from_str(&events.iter().find(|(n, _)| n == "on_dtmf").unwrap().1).unwrap();
    assert_eq!(dtmf, SystemCallDtmf { call_id: "c1".into(), digit: "5".into() });
    let (_, audio) = events.iter().find(|(n, _)| n == "on_audio_route").unwrap();
    assert_eq!(audio, r#"{"route":"bluetooth","available":["earpiece","speaker","bluetooth"]}"#);
    let audio: SystemCallAudio = serde_json::from_str(audio).unwrap();
    assert_eq!(audio.route, CallAudioRoute::Bluetooth);
    assert_eq!(ui.get_prop(call, "current_audio_route").unwrap(), PropValue::Enum("bluetooth".into()));

    // Os métodos com enum chegam tipados ao serviço.
    ui.invoke(call, "set_audio_route", &[PropValue::Enum("speaker".into())]).unwrap();
    ui.invoke(call, "set_held", &["c1".into(), true.into()]).unwrap();
    ui.invoke(call, "set_active", &["c1".into()]).unwrap();
    assert!(ui.invoke(call, "set_audio_route", &[PropValue::Enum("telepatia".into())]).is_err(), "rota desconhecida");

    // O outro lado desligou pelo sistema (o fone, o carro): o `on_end` com o motivo e o serviço desliga.
    link.lock().unwrap().events.push(event("frmChamada.call", "c1", SystemCallEventKind::End(CallEndReason::Local)));
    step(&mut ui, &mut t);
    let end: SystemCallEnd = serde_json::from_str(&log.borrow().last().unwrap().1).unwrap();
    assert_eq!(end, SystemCallEnd { call_id: "c1".into(), reason: CallEndReason::Local });
    assert!(!service_active(&ui, service), "sem chamada em curso: o serviço desliga");

    // A chamada feita liga o serviço na hora; encerrar pelo app manda o motivo e desliga.
    ui.invoke(call, "start_outgoing", &["c2".into(), "+5511999990000".into(), false.into()]).unwrap();
    assert!(service_active(&ui, service));
    ui.invoke(call, "end", &["c2".into(), PropValue::Enum("busy".into())]).unwrap();
    assert!(!service_active(&ui, service));
    // A recusada no sistema e o erro.
    ui.invoke(call, "report_incoming", &["c3".into(), "Bia".into(), "bia".into(), false.into()]).unwrap();
    link.lock().unwrap().events.extend([
        event("frmChamada.call", "c3", SystemCallEventKind::Reject),
        event("frmChamada.call", "c4", SystemCallEventKind::Error("o sistema recusou a chamada".into())),
    ]);
    step(&mut ui, &mut t);
    assert!(log.borrow().contains(&("on_reject".to_string(), "c3".to_string())));
    assert!(log.borrow().contains(&("on_error".to_string(), "o sistema recusou a chamada".to_string())));
    assert!(ui.invoke(call, "report_incoming", &["".into(), "Sem id".into(), "x".into(), false.into()]).is_err(), "sem id não vai ao sistema");

    let calls = link.lock().unwrap().calls.clone();
    assert_eq!(
        calls,
        [
            "incoming frmChamada.call c1 Ana ana@exemplo true",
            "route speaker",
            "held c1 true",
            "active c1",
            "outgoing frmChamada.call c2 +5511999990000 false",
            "end c2 busy",
            "incoming frmChamada.call c3 Bia bia false",
        ]
    );
}

/// O que aconteceu com o app fechado (atender pela notificação, que abre o app) fica guardado e
/// chega quando o form do componente existir.
#[test]
fn events_from_the_closed_app_wait_for_the_form() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let link: Link = Arc::new(Mutex::new(CallLog { supported: true, ..Default::default() }));
    ui.services_mut().system_call = Some(Box::new(FakeCalls(link.clone())));
    // Um componente de outro form consulta primeiro: o evento é do `frmChamada.call`, que ainda
    // não existe.
    let other = ui.add_root(Form::new("frmInicio", 100.0, 100.0));
    ui.set_name(other, "frmInicio").unwrap();
    let early = ui.create("SystemCall", Some(other)).unwrap();
    let early_log = record(&mut ui, early, &["on_answer"]);
    link.lock().unwrap().events.push(event("frmChamada.call", "c9", SystemCallEventKind::Answer));
    let mut t = 0.0;
    step(&mut ui, &mut t);
    step(&mut ui, &mut t);
    assert!(early_log.borrow().is_empty(), "não é dele");

    let form = ui.add_root(Form::new("frmChamada", 100.0, 100.0));
    ui.set_name(form, "frmChamada").unwrap();
    let call = ui.create("SystemCall", Some(form)).unwrap();
    ui.set_name(call, "call").unwrap();
    let log = record(&mut ui, call, &["on_answer"]);
    step(&mut ui, &mut t);
    step(&mut ui, &mut t);
    assert_eq!(*log.borrow(), [("on_answer".to_string(), "c9".to_string())]);
}

/// Fora do Android (sem o serviço) o componente existe e não liga: `supported` falso, os métodos
/// devolvem o erro e o timer para.
#[test]
fn without_the_platform_it_does_not_turn_on() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut ui = Ui::new();
    let (_form, call, _service) = call_form(&mut ui);
    let mut t = 0.0;
    step(&mut ui, &mut t);
    assert_eq!(ui.get_prop(call, "supported").unwrap(), PropValue::Bool(false));
    assert!(ui.invoke(call, "report_incoming", &["c1".into(), "Ana".into(), "ana".into(), false.into()]).is_err());
    assert!(ui.invoke(call, "end", &["c1".into(), PropValue::Enum("local".into())]).is_err());
    // Um aparelho sem o Telecom: também não liga.
    let link: Link = Default::default();
    ui.services_mut().system_call = Some(Box::new(FakeCalls(link.clone())));
    assert!(ui.invoke(call, "start_outgoing", &["c1".into(), "ana".into(), false.into()]).is_err());
    assert!(link.lock().unwrap().calls.is_empty());
}

#[test]
fn event_lines_from_the_platform() {
    let parse = SystemCallEvent::parse_line;
    assert_eq!(parse("answer\tfrm.call\tc1\t\t"), Some(event("frm.call", "c1", SystemCallEventKind::Answer)));
    assert_eq!(parse("reject\tfrm.call\tc1\trejected\t"), Some(event("frm.call", "c1", SystemCallEventKind::Reject)));
    assert_eq!(parse("end\tfrm.call\tc1\tmissed\t"), Some(event("frm.call", "c1", SystemCallEventKind::End(CallEndReason::Missed))));
    assert_eq!(parse("end\tfrm.call\tc1\tanswered_elsewhere"), Some(event("frm.call", "c1", SystemCallEventKind::End(CallEndReason::AnsweredElsewhere))));
    assert_eq!(parse("hold\tfrm.call\tc1\t1\t"), Some(event("frm.call", "c1", SystemCallEventKind::Hold(true))));
    assert_eq!(parse("hold\tfrm.call\tc1\t0\t"), Some(event("frm.call", "c1", SystemCallEventKind::Hold(false))));
    assert_eq!(parse("dtmf\tfrm.call\tc1\t#\t"), Some(event("frm.call", "c1", SystemCallEventKind::Dtmf('#'))));
    assert_eq!(
        parse("route\tfrm.call\tc1\twired_headset\tearpiece;wired_headset;streaming"),
        Some(event("frm.call", "c1", SystemCallEventKind::AudioRoute { current: CallAudioRoute::WiredHeadset, available: vec![CallAudioRoute::Earpiece, CallAudioRoute::WiredHeadset] }))
    );
    assert_eq!(parse("error\tfrm.call\tc1\tsem rede\t"), Some(event("frm.call", "c1", SystemCallEventKind::Error("sem rede".into()))));
    assert_eq!(parse("dtmf\tfrm.call\tc1\t\t"), None, "sem o dígito");
    assert_eq!(parse("outra\tfrm.call\tc1"), None);
    assert_eq!(parse(""), None);
}

// ---------------------------------------------------------------------------
// A chamada recebida pelo push

#[derive(Default)]
struct PushLink {
    events: Vec<PushEvent>,
}

struct FakePush(Arc<Mutex<PushLink>>);

impl PushService for FakePush {
    fn available(&self) -> bool {
        true
    }
    fn provider(&self) -> &'static str {
        "fcm"
    }
    fn register(&mut self, _c: &PushConfig) {}
    fn poll(&mut self) -> Vec<PushEvent> {
        std::mem::take(&mut self.0.lock().unwrap().events)
    }
}

#[derive(Default)]
struct ActionLog {
    rules: Vec<String>,
}

struct FakeActions(Arc<Mutex<ActionLog>>);

impl ActionService for FakeActions {
    fn execute(&mut self, _spec: &str, _data: &str) -> Result<(), String> {
        Ok(())
    }
    fn stop(&mut self, _component: &str) {}
    fn set_push_rules(&mut self, rules: &str) {
        self.0.lock().unwrap().rules.push(rules.to_string());
    }
    fn poll(&mut self) -> Vec<ActionEvent> {
        Vec::new()
    }
}

/// O form com o push, a regra `kind=call` e o `SystemCall` como ação.
fn push_form(ui: &mut Ui) -> (ComponentId, ComponentId) {
    let (form, call, _service) = call_form(ui);
    let push = ui.create("PushNotifications", Some(form)).unwrap();
    let trigger = ui.create("PushTrigger", Some(form)).unwrap();
    ui.set_name(push, "push").unwrap();
    ui.set_name(trigger, "chamada").unwrap();
    ui.set_prop(trigger, "source", PropValue::Component(Some(push))).unwrap();
    ui.set_prop(trigger, "action", PropValue::Component(Some(call))).unwrap();
    ui.set_prop(trigger, "filter", "kind=call").unwrap();
    ui.set_prop(call, "incoming_caller_name", "{from}").unwrap();
    (call, push)
}

/// Com o app aberto, sem a plataforma executar as regras: o push que casa mostra a chamada pelo
/// sistema com os dados.
#[test]
fn a_push_reports_the_incoming_call() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut ui = Ui::new();
    let (_call, _push) = push_form(&mut ui);
    let link: Link = Arc::new(Mutex::new(CallLog { supported: true, ..Default::default() }));
    let push_link: Arc<Mutex<PushLink>> = Default::default();
    ui.services_mut().system_call = Some(Box::new(FakeCalls(link.clone())));
    ui.services_mut().push = Some(Box::new(FakePush(push_link.clone())));
    let mut t = 0.0;
    step(&mut ui, &mut t);
    let data = r#"{"kind":"call","call_id":"x7","from":"Caio","caller_address":"caio","video":"true"}"#;
    push_link.lock().unwrap().events.push(PushEvent::Message(PushMessage { id: "m1".into(), title: String::new(), body: String::new(), data: data.into() }));
    step(&mut ui, &mut t);
    step(&mut ui, &mut t);
    assert_eq!(link.lock().unwrap().calls, ["incoming frmChamada.call x7 Caio caio true"]);
}

/// No Android a regra vai para a plataforma (vale com o app fechado): a ação `call` leva a conta
/// e os modelos dos dados.
#[test]
fn the_push_rule_carries_the_call() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut ui = Ui::new();
    let (_call, _push) = push_form(&mut ui);
    let actions: Arc<Mutex<ActionLog>> = Default::default();
    ui.services_mut().push = Some(Box::new(FakePush(Default::default())));
    ui.services_mut().actions = Some(Box::new(FakeActions(actions.clone())));
    let mut t = 0.0;
    step(&mut ui, &mut t);
    step(&mut ui, &mut t);
    let rules = actions.lock().unwrap().rules.last().cloned().expect("mandou as regras");
    let rules: serde_json::Value = serde_json::from_str(&rules).unwrap();
    let action = &rules[0]["action"];
    assert_eq!(rules[0]["trigger"], "frmChamada.chamada");
    assert_eq!(action["type"], "call");
    assert_eq!(action["component"], "frmChamada.call");
    assert_eq!(action["label"], "Conversa");
    assert_eq!(action["supports_video"], true);
    assert_eq!(action["call_id"], "{call_id}");
    assert_eq!(action["caller_name"], "{from}");
    assert_eq!(action["caller_address"], "{caller_address}");
    assert_eq!(action["video"], "{video}");
}
