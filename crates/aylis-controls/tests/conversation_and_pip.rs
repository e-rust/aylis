//! A notificação de conversa do `NotifyAction` (o botão de resposta, as mensagens, o atalho),
//! o `PictureInPicture` com um serviço de plataforma falso e a escolha do seletor de fotos.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use aylis_controls::{Form, NotificationReply};
use aylis_core::platform::{
    ActionEvent, ActionService, NotificationService, PictureInPictureChanged, PictureInPictureParams, PictureInPictureService, SystemNotification, parse_action_line,
    photo_picker_type,
};
use aylis_core::*;

#[derive(Default)]
struct ActionLog {
    executed: Vec<(String, String)>,
    events: Vec<ActionEvent>,
    removed: Vec<String>,
}

struct FakeActions(Arc<Mutex<ActionLog>>);

impl ActionService for FakeActions {
    fn execute(&mut self, spec: &str, data: &str) -> Result<(), String> {
        self.0.lock().unwrap().executed.push((spec.to_string(), data.to_string()));
        Ok(())
    }
    fn stop(&mut self, _component: &str) {}
    fn set_push_rules(&mut self, _rules: &str) {}
    fn poll(&mut self) -> Vec<ActionEvent> {
        std::mem::take(&mut self.0.lock().unwrap().events)
    }
    fn remove_shortcut(&mut self, shortcut_id: &str) {
        self.0.lock().unwrap().removed.push(shortcut_id.to_string());
    }
}

struct FakeNotifications(Arc<Mutex<Vec<SystemNotification>>>);

impl NotificationService for FakeNotifications {
    fn notify(&mut self, n: &SystemNotification) -> Result<(), String> {
        self.0.lock().unwrap().push(n.clone());
        Ok(())
    }
}

fn record(ui: &mut Ui, id: ComponentId, events: &[&'static str]) -> Rc<RefCell<Vec<String>>> {
    let log = Rc::new(RefCell::new(Vec::new()));
    for &event in events {
        let log = log.clone();
        ui.on(id, event, move |_, _, args| {
            let text = match args {
                EventArgs::Value(v) => format!("{v:?}"),
                other => other.text().unwrap_or_default().to_string(),
            };
            log.borrow_mut().push(format!("{event}:{text}"));
        });
    }
    log
}

/// A fila de eventos das ações é do processo: os testes que rodam componentes vão um de cada vez.
static SERIAL: Mutex<()> = Mutex::new(());

fn step(ui: &mut Ui, t: &mut f64) {
    *t += 1.5;
    ui.set_time(*t);
    ui.run_timers();
    ui.process_posted();
}

fn chat_form(ui: &mut Ui) -> ComponentId {
    aylis_controls::register(ui);
    let form = ui.add_root(Form::new("frmChat", 100.0, 100.0));
    ui.set_name(form, "frmChat").unwrap();
    let notify = ui.create("NotifyAction", Some(form)).unwrap();
    ui.set_name(notify, "mensagem").unwrap();
    ui.set_prop(notify, "buttons", r#"[{"id":"resp","text":"Responder","reply":true,"hint":"Mensagem para {caller}"},{"id":"lida","text":"Marcar como lida"}]"#).unwrap();
    ui.set_prop(notify, "messages", r#"[{"sender":"{caller}","text":"{body}","time":1700000000000},{"sender":"","text":"Já vou"}]"#).unwrap();
    ui.set_prop(notify, "user_name", "Eu").unwrap();
    ui.set_prop(notify, "conversation_title", "{group}").unwrap();
    ui.set_prop(notify, "shortcut_id", "chat-{chat}").unwrap();
    notify
}

#[test]
fn reply_and_conversation_go_to_the_platform_and_back() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut ui = Ui::new();
    let notify = chat_form(&mut ui);
    let actions: Arc<Mutex<ActionLog>> = Default::default();
    ui.services_mut().actions = Some(Box::new(FakeActions(actions.clone())));
    let log = record(&mut ui, notify, &["on_reply", "on_button", "on_click"]);

    let data = r#"{"caller":"Ana","body":"Oi","chat":"7","group":""}"#;
    ui.invoke(notify, "execute", &[PropValue::from(data)]).unwrap();
    let (spec, sent) = actions.lock().unwrap().executed.last().cloned().unwrap();
    assert_eq!(sent, data);
    // O botão de resposta com a dica (modelo), o comum como sempre, e a conversa.
    assert!(spec.contains(r#"["resp","Responder",true,"Mensagem para {caller}"]"#) && spec.contains(r#"["lida","Marcar como lida"]"#), "{spec}");
    assert!(spec.contains(r#""messages":[{"sender":"{caller}","text":"{body}","time":1700000000000},{"sender":"","text":"Já vou","time":0}]"#), "{spec}");
    assert!(spec.contains(r#""user_name":"Eu""#) && spec.contains(r#""conversation_title":"{group}""#) && spec.contains(r#""shortcut_id":"chat-{chat}""#), "{spec}");

    // A resposta escrita volta (também com o app fechado: a linha guardada pelo Java), com as
    // quebras e o tab escapados.
    let line = format!("reply\tfrmChat.mensagem\tresp\t{data}\tTudo bem\\ncom \\\\ e\\ttab");
    let event = parse_action_line(&line).unwrap();
    assert_eq!(event.text, "Tudo bem\ncom \\ e\ttab");
    actions.lock().unwrap().events.extend([event, parse_action_line(&format!("button\tfrmChat.mensagem\tlida\t{data}")).unwrap()]);
    let mut t = 0.0;
    step(&mut ui, &mut t);
    step(&mut ui, &mut t);
    let log = log.borrow();
    assert_eq!(log.len(), 2, "{log:?}");
    let reply: NotificationReply = serde_json::from_str(log[0].strip_prefix("on_reply:").unwrap()).unwrap();
    assert_eq!(reply, NotificationReply { button: "resp".into(), text: "Tudo bem\ncom \\ e\ttab".into(), data: data.into() });
    assert_eq!(log[1], "on_button:lida");
    // O typed do evento lê o mesmo registro.
    let args = EventArgs::Text(serde_json::to_string(&reply).unwrap());
    assert_eq!(<NotificationReply as EventValue>::from_args(&args), Some(reply));

    // A conversa acabou: o atalho sai.
    ui.invoke(notify, "remove_shortcut", &[PropValue::from(" chat-7 ")]).unwrap();
    assert_eq!(actions.lock().unwrap().removed, ["chat-7"]);
}

#[test]
fn without_the_platform_the_messages_become_the_text() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut ui = Ui::new();
    let notify = chat_form(&mut ui);
    let shown: Arc<Mutex<Vec<SystemNotification>>> = Default::default();
    ui.services_mut().notifications = Some(Box::new(FakeNotifications(shown.clone())));
    ui.invoke(notify, "execute", &[PropValue::from(r#"{"caller":"Ana","body":"Oi","group":"Família"}"#)]).unwrap();
    let n = shown.lock().unwrap().last().cloned().unwrap();
    assert_eq!(n.title, "Família", "o título da conversa em grupo");
    assert_eq!(n.body, "Ana: Oi\nEu: Já vou");
    // O botão de resposta vira um botão comum.
    assert_eq!(n.actions, [("resp".to_string(), "Responder".to_string()), ("lida".to_string(), "Marcar como lida".to_string())]);

    // Sem mensagens, a notificação de sempre (e o spec sem a conversa).
    ui.set_prop(notify, "messages", "").unwrap();
    ui.invoke(notify, "execute", &[PropValue::from(r#"{"title":"T","body":"B"}"#)]).unwrap();
    let n = shown.lock().unwrap().last().cloned().unwrap();
    assert_eq!((n.title.as_str(), n.body.as_str()), ("T", "B"));
}

#[test]
fn the_photo_picker_only_for_images_and_videos() {
    assert_eq!(photo_picker_type(&["image/png"]).as_deref(), Some("image/png"));
    assert_eq!(photo_picker_type(&["image/png", "image/jpeg", "image/png"]).as_deref(), Some("image/*"));
    assert_eq!(photo_picker_type(&["video/mp4", "video/webm"]).as_deref(), Some("video/*"));
    assert_eq!(photo_picker_type(&["image/jpeg", "video/mp4"]).as_deref(), Some("*/*"));
    assert_eq!(photo_picker_type(&["image/png", "application/pdf"]), None, "outro tipo: o seletor de documentos");
    assert_eq!(photo_picker_type(&["image/svg+xml"]), None, "a galeria não mostra SVG");
    assert_eq!(photo_picker_type(&[]), None, "qualquer arquivo");
}

#[derive(Default)]
struct PipLog {
    configured: Vec<(ComponentId, PictureInPictureParams)>,
    entered: u32,
}

struct FakePip(Arc<Mutex<PipLog>>);

impl PictureInPictureService for FakePip {
    fn supported(&self) -> bool {
        true
    }
    fn configure(&mut self, owner: ComponentId, params: PictureInPictureParams) {
        self.0.lock().unwrap().configured.push((owner, params));
    }
    fn enter(&mut self) -> Result<(), String> {
        self.0.lock().unwrap().entered += 1;
        Ok(())
    }
    fn active(&self) -> bool {
        false
    }
}

#[test]
fn picture_in_picture_configures_enters_and_reports() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("frmVideo", 100.0, 100.0));
    let pip = ui.create("PictureInPicture", Some(form)).unwrap();
    let log: Arc<Mutex<PipLog>> = Default::default();
    ui.services_mut().picture_in_picture = Some(Box::new(FakePip(log.clone())));
    let events = record(&mut ui, pip, &["on_change"]);
    let mut t = 0.0;
    // Aplica no primeiro timer e só de novo quando muda.
    step(&mut ui, &mut t);
    step(&mut ui, &mut t);
    let want = PictureInPictureParams { enabled: true, aspect_width: 16, aspect_height: 9, auto_enter: false };
    assert_eq!(log.lock().unwrap().configured, [(pip, want)]);
    assert_eq!(ui.get_prop(pip, "supported").unwrap(), PropValue::Bool(true));
    ui.set_prop(pip, "auto_enter", true).unwrap();
    ui.set_prop(pip, "aspect_width", 9u32).unwrap();
    ui.set_prop(pip, "aspect_height", 16u32).unwrap();
    step(&mut ui, &mut t);
    assert_eq!(log.lock().unwrap().configured.last().unwrap().1, PictureInPictureParams { enabled: true, aspect_width: 9, aspect_height: 16, auto_enter: true });

    // Entrar na hora; a plataforma avisa a entrada e a saída.
    assert_eq!(ui.invoke(pip, "enter", &[]).unwrap(), PropValue::Bool(true));
    assert_eq!(log.lock().unwrap().entered, 1);
    ui.send_message(pip, &PictureInPictureChanged { active: true });
    ui.process_events();
    assert_eq!(ui.get_prop(pip, "entered").unwrap(), PropValue::Bool(true));
    ui.send_message(pip, &PictureInPictureChanged { active: true });
    ui.send_message(pip, &PictureInPictureChanged { active: false });
    ui.process_events();
    assert_eq!(events.borrow().len(), 2, "sem repetir a mesma: {:?}", events.borrow());
    assert_eq!(ui.get_prop(pip, "entered").unwrap(), PropValue::Bool(false));

    // Sem a plataforma (o desktop): não liga, e o enter() avisa.
    ui.services_mut().picture_in_picture = None;
    assert!(ui.invoke(pip, "enter", &[]).is_err());
}

#[test]
fn the_aspect_stays_within_what_android_accepts() {
    let p = |w, h| PictureInPictureParams { enabled: true, aspect_width: w, aspect_height: h, auto_enter: false }.clamped_aspect();
    assert_eq!(p(16, 9), Some((16, 9)));
    assert_eq!(p(9, 16), Some((9, 16)));
    assert_eq!(p(32, 9), Some((239, 100)));
    assert_eq!(p(1, 5), Some((100, 239)));
    assert_eq!(p(0, 9), None, "a proporção da janela");
}
