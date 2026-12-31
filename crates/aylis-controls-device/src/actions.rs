//! As peças para montar fluxos com o push (um app de chamadas, um alarme, um pedido que
//! chega): o `PushTrigger` olha as mensagens de um `PushNotifications` e, quando os dados
//! casam com o filtro, executa uma ação; as ações são o `WakeAppAction` (abre o app por cima
//! da tela bloqueada, tocando) e o `NotifyAction` (uma notificação montada com os dados).
//! Quem liga as peças é o app.
//!
//! Com o app fechado o Rust ainda não roda: onde a plataforma tem o
//! [`ActionService`](aylis_core::platform::ActionService) (o Android), as regras ficam gravadas
//! no aparelho e ela executa a ação sozinha; o que aconteceu (o app abriu, um botão, o tempo
//! acabou) chega aos componentes quando o app roda. Sem ele, os componentes fazem o que dá
//! com o app aberto.

use std::sync::Mutex;

use aylis_core::platform::{ActionEvent, NotificationPriority, RingtoneKind, SystemNotification, data_matches, json_quote, render_template};
use aylis_core::prop::PropKind;
use aylis_core::{Component, ComponentId, EventArgs, EventCtx, MethodInfo, PropEnum, PropValue, Ui, properties};

/// O toque do `WakeAppAction`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ringtone {
    /// O toque de chamada do aparelho.
    #[default]
    Default,
    /// O som de notificação.
    Notification,
    /// O som de alarme (toca mesmo no modo silencioso, onde o sistema deixa).
    Alarm,
    /// Sem som.
    None,
}

impl Ringtone {
    /// O som para o [`RingtoneService`](aylis_core::platform::RingtoneService); `None`: sem som.
    pub fn kind(self) -> Option<RingtoneKind> {
        match self {
            Self::Default => Some(RingtoneKind::Call),
            Self::Notification => Some(RingtoneKind::Notification),
            Self::Alarm => Some(RingtoneKind::Alarm),
            Self::None => None,
        }
    }
}

impl PropEnum for Ringtone {
    const NAMES: &'static [&'static str] = &["default", "notification", "alarm", "none"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Notification, Self::Alarm, Self::None].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// O registro de um botão de notificação (o `buttons` do `WakeAppAction` e do `NotifyAction`).
pub const NOTIFICATION_BUTTON: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "NotificationButton",
    fields: &[("id", PropKind::String), ("text", PropKind::String), ("reply", PropKind::Bool), ("hint", PropKind::String)],
};

/// Um botão da notificação: o id (o que chega no `on_button`) e o texto (um modelo:
/// `{chave}` vira o valor nos dados). Com `reply` (no `NotifyAction`), o botão abre um campo de
/// resposta na própria notificação, com a dica `hint` (vazia: o texto do botão); o que o usuário
/// escreve chega no `on_reply`, sem abrir o app.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct NotificationButton {
    pub id: String,
    pub text: String,
    pub reply: bool,
    pub hint: String,
}

/// Um botão já lido: o id, o texto (modelo), se abre o campo de resposta e a dica dele.
#[derive(Clone, Debug, Default, PartialEq)]
struct Button {
    id: String,
    label: String,
    reply: bool,
    hint: String,
}

/// Os botões em JSON (`[{"id": "answer", "text": "Atender"}]`). Sem id, o id é o texto; sem os
/// dois, o botão fica de fora.
fn parse_button_list(text: &str) -> Vec<Button> {
    crate::records::parse_list::<NotificationButton>(text)
        .into_iter()
        .filter_map(|b| {
            let (id, label) = (b.id.trim().to_string(), b.text.trim().to_string());
            let (id, label) = match (id.is_empty(), label.is_empty()) {
                (true, true) => return None,
                (true, false) => (label.clone(), label),
                (false, true) => (id.clone(), id),
                (false, false) => (id, label),
            };
            Some(Button { id, label, reply: b.reply, hint: b.hint.trim().to_string() })
        })
        .collect()
}

/// Os botões como (id, texto).
fn parse_buttons(text: &str) -> Vec<(String, String)> {
    parse_button_list(text).into_iter().map(|b| (b.id, b.label)).collect()
}

/// Os botões em JSON, com os textos ainda como modelos (a plataforma preenche): `[id, texto]`,
/// e `[id, texto, true, dica]` no botão de resposta.
fn buttons_json(buttons: &[Button]) -> String {
    let items: Vec<String> = buttons
        .iter()
        .map(|b| {
            if b.reply {
                format!("[{},{},true,{}]", json_quote(&b.id), json_quote(&b.label), json_quote(&b.hint))
            } else {
                format!("[{},{}]", json_quote(&b.id), json_quote(&b.label))
            }
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// O registro de uma mensagem da conversa (o `messages` do `NotifyAction`).
pub const NOTIFICATION_MESSAGE: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "NotificationMessage",
    fields: &[("sender", PropKind::String), ("text", PropKind::String), ("time", PropKind::Int)],
};

/// Uma mensagem da conversa na notificação: quem mandou (`sender`; vazio: o próprio usuário, o
/// `user_name`), o texto e a hora (milissegundos desde 1970, UTC; 0: agora). `sender` e `text`
/// são modelos: `{chave}` vira o valor nos dados.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct NotificationMessage {
    pub sender: String,
    pub text: String,
    pub time: i64,
}

/// A resposta escrita na notificação (o `on_reply` do `NotifyAction`): o botão, o texto e os
/// dados da notificação respondida.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct NotificationReply {
    pub button: String,
    pub text: String,
    pub data: String,
}

/// O registro do [`NotificationReply`].
pub const NOTIFICATION_REPLY: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "NotificationReply",
    fields: &[("button", PropKind::String), ("text", PropKind::String), ("data", PropKind::String)],
};

crate::records::record_event!(NotificationReply, NOTIFICATION_REPLY);

/// As mensagens em JSON para a plataforma (os textos ainda como modelos).
fn messages_json(messages: &[NotificationMessage]) -> String {
    let items: Vec<String> =
        messages.iter().map(|m| format!("{{\"sender\":{},\"text\":{},\"time\":{}}}", json_quote(&m.sender), json_quote(&m.text), m.time.max(0))).collect();
    format!("[{}]", items.join(","))
}

/// As mensagens como texto comum, onde não há o estilo de conversa: as últimas (até 5), uma por
/// linha, `quem: texto`.
fn messages_text(messages: &[NotificationMessage], user_name: &str, data: &str) -> String {
    let start = messages.len().saturating_sub(5);
    messages[start..]
        .iter()
        .map(|m| {
            let sender = render_template(&m.sender, data);
            let sender = if sender.trim().is_empty() { user_name.to_string() } else { sender };
            format!("{sender}: {}", render_template(&m.text, data))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Os ids que abrem o app (`*`: todos), em JSON.
fn open_json(open: &[String]) -> String {
    let items: Vec<String> = open.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).map(json_quote).collect();
    format!("[{}]", items.join(","))
}

/// Um número estável para a notificação de um componente (o mesmo caminho, a mesma).
fn notification_id(path: &str) -> u32 {
    path.bytes().fold(0x4952_4f4eu32, |h, b| h.rotate_left(5) ^ u32::from(b)) & 0x7fff_ffff
}

pub(crate) fn app_name(ui: &Ui) -> String {
    ui.main_form()
        .and_then(|f| match ui.get_prop(f, "caption") {
            Ok(PropValue::String(c)) if !c.is_empty() => Some(c),
            _ => None,
        })
        .unwrap_or_else(|| "aylis".into())
}

fn app_id(name: &str) -> String {
    format!("aylis.{}", name.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>())
}

/// Mostra o form `name` (vazio: o do próprio componente) e o traz para a frente.
fn show_form(ui: &mut Ui, owner: ComponentId, name: &str) {
    let form = if name.trim().is_empty() { Ok(ui.form_of(owner)) } else { ui.create_form(name.trim()) };
    if let Ok(form) = form {
        let _ = ui.show(form);
    }
}

/// A notificação comum (desktop, navegador, iOS): o caminho sem o `ActionService`.
fn system_notification(ui: &mut Ui, id: ComponentId, path: &str, title: String, body: String, buttons: Vec<(String, String)>, priority: NotificationPriority) {
    let name = app_name(ui);
    let n = SystemNotification {
        app_id: app_id(&name),
        app_name: name,
        title,
        body,
        id: notification_id(path),
        channel: "aylis.actions".into(),
        channel_name: aylis_core::messages::t("Avisos"),
        priority,
        actions: buttons,
        component: Some(id),
        ..Default::default()
    };
    if let Some(service) = ui.services_mut().notifications.as_mut() {
        let _ = service.notify(&n);
    }
}

// ---------------------------------------------------------------------------
// Os eventos que voltam da plataforma

/// Eventos que chegaram antes de o componente existir (o app abrindo pela ação): ficam um
/// pouco à espera do form.
static PENDING: Mutex<Vec<(ActionEvent, u32)>> = Mutex::new(Vec::new());

/// Tentativas (de 0,25 s) antes de desistir de um evento sem componente.
const PENDING_TRIES: u32 = 120;

/// Consulta a plataforma e entrega o que voltou das ações a cada componente (todos os
/// componentes daqui chamam no timer; quem chegar primeiro entrega).
pub(crate) fn drain_action_events(ui: &mut Ui) {
    let fresh = ui.services_mut().actions.as_mut().map(|s| s.poll()).unwrap_or_default();
    let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    pending.extend(fresh.into_iter().map(|e| (e, 0)));
    if pending.is_empty() {
        return;
    }
    let mut keep = Vec::new();
    for (event, tries) in pending.drain(..) {
        match ui.find_path(&event.component) {
            // Fora do timer de quem recebe: o componente pode ser o próprio que consulta.
            Some(id) => ui.poster().post(move |ui| deliver(ui, id, event)),
            None if tries < PENDING_TRIES => keep.push((event, tries + 1)),
            None => {}
        }
    }
    *pending = keep;
}

/// Entrega um evento que veio pelo push (a chamada do iOS). O componente pode ainda não existir
/// (o app abrindo pela chamada): tenta de novo por um tempo.
pub(crate) fn deliver_event(ui: &mut Ui, event: ActionEvent, tries: u32) {
    match ui.find_path(&event.component) {
        Some(id) => ui.poster().post(move |ui| deliver(ui, id, event)),
        None if tries < PENDING_TRIES => {
            ui.set_timeout(250, move |ui| deliver_event(ui, event, tries + 1));
        }
        None => {}
    }
}

fn deliver(ui: &mut Ui, id: ComponentId, event: ActionEvent) {
    let data = event.data.clone();
    if let Some(t) = ui.get_mut::<PushTrigger>(id) {
        t.data = data.clone();
    } else if let Some(w) = ui.get_mut::<WakeAppAction>(id) {
        w.data = data.clone();
        if matches!(event.kind.as_str(), "button" | "timeout") {
            w.running = false;
        }
    } else if let Some(n) = ui.get_mut::<NotifyAction>(id) {
        n.data = data.clone();
    }
    match event.kind.as_str() {
        "trigger" => {
            // A regra ligou o `BackgroundService` pela plataforma: o componente fica ligado (e
            // passa a receber o que o serviço avisa).
            if let Some(action) = ui.get::<PushTrigger>(id).and_then(|t| t.action)
                && let Some(service) = ui.get_mut::<crate::sensors::BackgroundService>(action)
            {
                service.started_by_platform();
            }
            ui.fire(id, "on_trigger", &EventArgs::Text(data));
        }
        "open" if ui.get::<WakeAppAction>(id).is_some() => {
            let form = ui.get::<WakeAppAction>(id).map(|w| w.form.clone()).unwrap_or_default();
            show_form(ui, id, &form);
            ui.fire(id, "on_open", &EventArgs::Text(data));
        }
        "open" | "click" => {
            ui.fire(id, "on_click", &EventArgs::Text(data));
        }
        "button" => {
            ui.fire(id, "on_button", &EventArgs::Text(event.detail));
        }
        "reply" => {
            let reply = NotificationReply { button: event.detail, text: event.text, data };
            ui.fire(id, "on_reply", &EventArgs::Text(serde_json::to_string(&reply).unwrap_or_default()));
        }
        "timeout" => {
            ui.fire(id, "on_timeout", &EventArgs::Text(data));
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// PushTrigger

/// Dispara uma ação quando chega uma mensagem do push que casa com o filtro.
///
/// - `source`: o `PushNotifications` de onde vêm as mensagens.
/// - `filter`: as condições sobre os dados, separadas por `;` (`kind=call`, `kind!=chat`,
///   `caller`: a chave existe); vazio aceita todas.
/// - `action`: o componente executado (qualquer um com o método `execute(dados)`: o
///   `WakeAppAction`, o `NotifyAction`, o `BackgroundService` (liga o serviço e a lógica sem
///   tela), o `SystemCall` (mostra a chamada recebida pelo sistema) ou um do app).
/// - `replace_default`: a notificação comum da mensagem não aparece (a ação cuida).
///
/// No Android a regra vale com o app fechado (fica gravada no aparelho e o próprio sistema
/// executa a ação: com o `BackgroundService`, o serviço sobe e roda a lógica sem tela). No iOS,
/// vale com o app fechado para o `SystemCall` e o `WakeAppAction`, pelo push de chamada (o
/// `call_token` do `PushNotifications`): todo push desses tem de casar com uma regra de chamada,
/// ou o sistema mostra uma que acaba na hora. No resto, com o app aberto. Uma ação do app (que não seja o `WakeAppAction`, o
/// `NotifyAction` nem o `BackgroundService`) roda só com o app aberto, em todas. O `on_trigger`
/// traz os dados quando o app roda.
pub struct PushTrigger {
    /// A regra vale; desligada, as mensagens passam sem disparar a ação.
    pub active: bool,
    /// O `PushNotifications` de onde vêm as mensagens.
    pub source: Option<ComponentId>,
    /// As condições sobre os dados, separadas por `;` (`kind=call`, `kind!=chat`, `caller`: a
    /// chave existe); vazio aceita todas.
    pub filter: String,
    /// O componente executado quando a mensagem casa (qualquer um com o método
    /// `execute(dados)`: o `WakeAppAction`, o `NotifyAction`, o `BackgroundService`, o
    /// `SystemCall` ou um do app).
    pub action: Option<ComponentId>,
    /// A notificação comum da mensagem não aparece: a ação cuida dela.
    pub replace_default: bool,
    data: String,
    /// Sem o serviço de ações da plataforma: não há o que esvaziar, e o timer para.
    idle: bool,
}

impl Default for PushTrigger {
    fn default() -> Self {
        Self { active: true, source: None, filter: String::new(), action: None, replace_default: true, data: "{}".into(), idle: false }
    }
}

impl PushTrigger {
    /// Os dados com que a ação rodou por último, em JSON.
    pub fn data(&self) -> String {
        self.data.clone()
    }
    fn set_s(&mut self, _: String) {}

    /// Os dados casam com o filtro?
    pub fn matches(&self, data: &str) -> bool {
        self.active && data_matches(&self.filter, data)
    }

    /// A regra em JSON para a plataforma (sem uma ação que ela saiba executar, `None`).
    pub(crate) fn rule(ui: &Ui, id: ComponentId) -> Option<String> {
        let t = ui.get::<PushTrigger>(id)?;
        if !t.active {
            return None;
        }
        let action = t.action?;
        let spec = if let Some(w) = ui.get::<WakeAppAction>(action) {
            w.spec(&ui.path_of(action), &app_name(ui))
        } else if let Some(n) = ui.get::<NotifyAction>(action) {
            n.spec(&ui.path_of(action), "")
        } else if let Some(s) = ui.get::<crate::sensors::BackgroundService>(action) {
            s.spec(&ui.path_of(action))
        } else if let Some(c) = ui.get::<crate::system_call::SystemCall>(action) {
            c.spec(ui, &ui.path_of(action))
        } else {
            return None;
        };
        Some(format!(
            "{{\"trigger\":{},\"filter\":{},\"replace\":{},\"action\":{}}}",
            json_quote(&ui.path_of(id)),
            json_quote(&t.filter),
            t.replace_default,
            spec
        ))
    }
}

impl Component for PushTrigger {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "PushTrigger"
    }

    properties! {
        active: bool => "Behavior",
        source: Option<ComponentId> => "Behavior",
        filter: String => "Behavior",
        action: Option<ComponentId> => "Behavior",
        replace_default: bool => "Behavior";
        events: on_trigger: String, on_error: String;
        computed: data: String => data / set_s
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[MethodInfo::new("matches", &[PropKind::String], Some(PropKind::Bool)).params(&["payload"])];
        METHODS
    }

    fn invoke(&mut self, _ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "matches" => Ok(PropValue::Bool(self.matches(args.first().and_then(|v| v.to_str().ok()).unwrap_or("{}")))),
            _ => Err(format!("PushTrigger não tem o método '{method}'")),
        }
    }

}

impl aylis_core::Timed for PushTrigger {
    /// Só com o serviço de ações (sem ele, as mensagens chegam pelo `PushNotifications`).
    fn timer_interval(&self) -> Option<f64> {
        (!self.idle).then_some(0.25)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        if !ctx.ui.design_mode() {
            self.idle = ctx.ui.services().actions.is_none();
            drain_action_events(ctx.ui);
        }
    }
}

/// Os dados são um objeto JSON (`{"kind": "call"}`)? Vazio vale: não há dados.
pub(crate) fn is_data_object(data: &str) -> bool {
    data.trim().is_empty() || serde_json::from_str::<serde_json::Value>(data).is_ok_and(|v| v.is_object())
}

/// O aviso dos dados que não são um objeto JSON: os `{chave}` ficariam vazios em silêncio.
fn bad_data() -> String {
    aylis_core::messages::t("os dados não são um objeto JSON: os textos com {chave} ficam vazios e os filtros não casam")
}

/// A mensagem do push chegou com dados que não são um objeto JSON: os `PushTrigger` dela avisam
/// no `on_error` (o filtro não acha chave nenhuma).
pub(crate) fn report_bad_data(ui: &mut Ui, source: ComponentId) {
    let triggers: Vec<ComponentId> = ui.components().filter(|&id| ui.get::<PushTrigger>(id).is_some_and(|t| t.active && t.source == Some(source))).collect();
    for id in triggers {
        ui.poster().post(move |ui| {
            ui.fire(id, "on_error", &EventArgs::Text(bad_data()));
        });
    }
}

/// Com o app aberto, onde a plataforma não executa as regras: a mensagem que chegou passa
/// pelos `PushTrigger` ligados ao `source`. Devolve se algum pediu para não mostrar a
/// notificação comum.
///
/// Com `platform_runs_rules` (o serviço de ações, no Android), só os que a plataforma não sabe
/// executar: os de ação do app (os de `WakeAppAction` e `NotifyAction` ela já executou).
pub(crate) fn run_triggers(ui: &mut Ui, source: ComponentId, data: &str, platform_runs_rules: bool) -> bool {
    let triggers: Vec<(ComponentId, Option<ComponentId>, bool)> = ui
        .components()
        .filter(|&id| !platform_runs_rules || PushTrigger::rule(ui, id).is_none())
        .filter_map(|id| ui.get::<PushTrigger>(id).filter(|t| t.source == Some(source) && t.matches(data)).map(|t| (id, t.action, t.replace_default)))
        .collect();
    let mut replace = false;
    for (id, action, replace_default) in triggers {
        replace |= replace_default;
        let data = data.to_string();
        // Depois do evento que está rodando (o `source` está ocupado com ele).
        ui.poster().post(move |ui| {
            if let Some(t) = ui.get_mut::<PushTrigger>(id) {
                t.data = data.clone();
            }
            ui.fire(id, "on_trigger", &EventArgs::Text(data.clone()));
            if let Some(action) = action {
                if let Err(e) = ui.invoke(action, "execute", &[PropValue::String(data)]) {
                    ui.fire(id, "on_error", &EventArgs::Text(e.to_string()));
                }
            }
        });
    }
    replace
}

/// As regras de todos os `PushTrigger` vivos, em JSON (para o [`ActionService`]).
pub(crate) fn all_rules(ui: &Ui) -> String {
    let rules: Vec<String> = ui.components().filter_map(|id| PushTrigger::rule(ui, id)).collect();
    format!("[{}]", rules.join(","))
}

// ---------------------------------------------------------------------------
// WakeAppAction

/// Abre o app por cima da tela bloqueada e acende a tela, tocando, como uma chamada
/// chegando: `execute(dados)` mostra a notificação de tela cheia com `title` e `text` (modelos:
/// `{caller}` vira o valor da chave nos dados) e os botões (`buttons`, a lista de `{"id", "text"}` em JSON); os de
/// `open_buttons` abrem o app (`*`: todos), os outros respondem sem abrir. Com a tela
/// bloqueada ou apagada, o app abre direto no `form`.
///
/// Eventos: `on_open` (o app abriu pela ação, com os dados), `on_button` (o id do botão),
/// `on_timeout` (passou o `timeout` sem resposta) e `on_error` (sem saída de som, ou os dados
/// não são um objeto JSON: a ação continua). `stop()` para o toque, tira a notificação e deixa de mostrar o app
/// por cima do bloqueio: chame ao atender ou ao encerrar.
///
/// Android: a notificação de tela cheia (`USE_FULL_SCREEN_INTENT`; no Android 14, a Play
/// Store só libera para apps de chamada e alarme), com o estilo de chamada do Android 12+
/// (`call_style`, com os botões `answer` e `reject`/`decline`) e o toque repetindo até a
/// resposta. iOS: por um `PushTrigger`, o push de chamada (mandado ao `call_token` do
/// `PushNotifications`) mostra a ação como uma chamada do sistema, com o app fechado e por cima
/// da tela bloqueada; atender dá o `on_open` e o botão `answer`, recusar dá o `reject`/`decline`,
/// e o `stop()` a encerra. Nas outras plataformas, com o app aberto: mostra o form, traz a janela para a
/// frente, avisa por uma notificação comum e toca o `ringtone` em repetição pelo
/// [`RingtoneService`](aylis_core::platform::RingtoneService) (no Windows, no Linux e no macOS,
/// o do `aylis-media`: o toque do sistema ou um sintetizado) até o `stop()`, o `timeout` ou a
/// resposta na notificação (o corpo ou um botão: o `Ui::fire_notification` para o toque, e o
/// `running` desliga).
pub struct WakeAppAction {
    /// O form que abre por cima da tela bloqueada (o nome dele); vazio: o form onde a ação está.
    pub form: String,
    /// O título da notificação; `{chave}` vira o valor da chave nos dados.
    pub title: String,
    /// O texto da notificação; `{chave}` vira o valor da chave nos dados.
    pub text: String,
    /// Os botões da notificação, em JSON ([`NOTIFICATION_BUTTON`]): `[{"id": "answer", "text":
    /// "Atender"}, {"id": "reject", "text": "Recusar"}]`.
    pub buttons: String,
    /// Os botões (pelo id) que abrem o app; `*`: todos. Os outros
    /// respondem sem abrir.
    pub open_buttons: Vec<String>,
    /// O som enquanto espera a resposta: `default` (o toque de chamada), `notification`,
    /// `alarm` ou `none`.
    pub ringtone: Ringtone,
    /// Vibra junto com o toque.
    pub vibrate: bool,
    /// Segundos até desistir (0: sem limite).
    pub timeout: f32,
    /// Android 12+: a notificação no estilo de chamada, com os botões `answer` e
    /// `reject`/`decline` em destaque.
    pub call_style: bool,
    /// Acende a tela ao disparar.
    pub turn_screen_on: bool,
    data: String,
    running: bool,
    /// Sem o `ActionService`: quando o tempo acaba (o relógio do `Ui`).
    deadline: Option<f64>,
    /// Sem o `ActionService`: o toque começou pelo `RingtoneService`, que passa a dizer se a
    /// ação ainda espera (parado por fora, como a resposta na notificação, ela acabou).
    ringing: bool,
}

impl Default for WakeAppAction {
    fn default() -> Self {
        Self {
            form: String::new(),
            title: "{title}".into(),
            text: "{body}".into(),
            buttons: String::new(),
            open_buttons: aylis_core::texts(["answer"]),
            ringtone: Ringtone::Default,
            vibrate: true,
            timeout: 30.0,
            call_style: false,
            turn_screen_on: true,
            data: "{}".into(),
            running: false,
            deadline: None,
            ringing: false,
        }
    }
}

impl WakeAppAction {
    /// Os dados com que a ação rodou por último, em JSON.
    pub fn data(&self) -> String {
        self.data.clone()
    }
    /// A ação espera a resposta (tocando).
    pub fn running(&self) -> bool {
        self.running
    }
    fn set_s(&mut self, _: String) {}
    fn set_b(&mut self, _: bool) {}

    /// A ação em JSON para a plataforma. Com `data` vazio, os textos vão como modelos (a
    /// plataforma preenche com a mensagem que chegar).
    pub(crate) fn spec(&self, path: &str, app_name: &str) -> String {
        format!(
            "{{\"type\":\"wake\",\"component\":{},\"app_name\":{},\"title\":{},\"text\":{},\"buttons\":{},\"open\":{},\"ringtone\":{},\"vibrate\":{},\"timeout\":{},\"call_style\":{},\"screen_on\":{}}}",
            json_quote(path),
            json_quote(app_name),
            json_quote(&self.title),
            json_quote(&self.text),
            // O campo de resposta é só do `NotifyAction`.
            buttons_json(&parse_button_list(&self.buttons).into_iter().map(|b| Button { reply: false, ..b }).collect::<Vec<_>>()),
            open_json(&self.open_buttons),
            json_quote(self.ringtone.name()),
            self.vibrate,
            self.timeout.max(0.0),
            self.call_style,
            self.turn_screen_on
        )
    }

    fn execute(&mut self, ctx: &mut EventCtx<'_>, data: &str) -> Result<(), String> {
        let path = ctx.ui.path_of(ctx.id);
        self.data = data.to_string();
        self.running = true;
        if !is_data_object(data) {
            ctx.fire("on_error", EventArgs::Text(bad_data()));
        }
        if let Some(service) = ctx.ui.services_mut().actions.as_mut() {
            return service.execute(&self.spec(&path, ""), data);
        }
        // Sem a plataforma: o app está aberto; mostra o form e avisa.
        show_form(ctx.ui, ctx.id, &self.form);
        let buttons = parse_buttons(&self.buttons).into_iter().map(|(id, label)| (id, render_template(&label, data))).collect();
        system_notification(ctx.ui, ctx.id, &path, render_template(&self.title, data), render_template(&self.text, data), buttons, NotificationPriority::High);
        // O toque repete até a resposta (o `stop()`, o botão na notificação) ou o `timeout`; sem
        // o serviço (sem o `aylis-media`, ou o navegador), fica só a notificação.
        self.ringing = false;
        let mut no_sound = None;
        if let Some(kind) = self.ringtone.kind()
            && let Some(service) = ctx.ui.services_mut().ringtone.as_mut()
        {
            match service.start(&path, kind) {
                Ok(()) => self.ringing = true,
                Err(e) => no_sound = Some(e),
            }
        }
        self.deadline = (self.timeout > 0.0).then(|| ctx.ui.time() + f64::from(self.timeout));
        if let Some(e) = no_sound {
            // O aviso é para o app (o `on_error`); o console fica com o motivo, como rastro.
            eprintln!("aylis: WakeAppAction sem toque: {e}");
            ctx.fire("on_error", EventArgs::Text(aylis_core::messages::t("Não há saída de som: a ação segue sem tocar")));
        }
        ctx.fire("on_open", EventArgs::Text(data.to_string()));
        Ok(())
    }

    /// A ação acabou por fora (a resposta na notificação, ou o toque parado pelo serviço):
    /// deixa de esperar, sem `on_timeout`.
    fn answered(&mut self) {
        self.running = false;
        self.deadline = None;
        self.ringing = false;
    }

    fn stop(&mut self, ctx: &mut EventCtx<'_>) {
        self.running = false;
        self.deadline = None;
        self.ringing = false;
        let path = ctx.ui.path_of(ctx.id);
        if let Some(service) = ctx.ui.services_mut().actions.as_mut() {
            service.stop(&path);
        } else if let Some(service) = ctx.ui.services_mut().notifications.as_mut() {
            let _ = service.cancel(notification_id(&path));
        }
        // iOS: a chamada que o push mostrou.
        if let Some(service) = ctx.ui.services_mut().push.as_mut() {
            service.stop_action(&path);
        }
        if let Some(service) = ctx.ui.services_mut().ringtone.as_mut() {
            service.stop(&path);
        }
    }
}

impl Component for WakeAppAction {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "WakeAppAction"
    }

    properties! {
        form: String as FormName => "Behavior",
        title: String => "Behavior",
        text: String => "Behavior",
        buttons: String as RecordList(&NOTIFICATION_BUTTON) => "Behavior",
        open_buttons: Vec<String> => "Behavior",
        ringtone: Ringtone => "Behavior",
        vibrate: bool => "Behavior",
        timeout: f32 => "Behavior",
        call_style: bool => "Behavior",
        turn_screen_on: bool => "Behavior";
        events: on_open: String, on_button: String, on_timeout: String, on_error: String;
        computed: data: String => data / set_s, running: bool => running / set_b
    }

    /// A notificação foi respondida (o `Ui::fire_notification`, que já parou o toque).
    fn message(&mut self, _ctx: &mut EventCtx<'_>, message: &dyn std::any::Any) {
        if message.downcast_ref::<aylis_core::platform::NotificationAnswered>().is_some() {
            self.answered();
        }
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[MethodInfo::new("execute", &[PropKind::String], Some(PropKind::Bool)), MethodInfo::new("stop", &[], None)];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "execute" => {
                let data = args.first().and_then(|v| v.to_str().ok()).filter(|d| !d.trim().is_empty()).unwrap_or("{}").to_string();
                self.execute(ctx, &data)?;
                Ok(PropValue::Bool(true))
            }
            "stop" => {
                self.stop(ctx);
                Ok(PropValue::Null)
            }
            _ => Err(format!("WakeAppAction não tem o método '{method}'")),
        }
    }

}

impl aylis_core::Timed for WakeAppAction {
    fn timer_interval(&self) -> Option<f64> {
        Some(0.25)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        if ctx.ui.design_mode() {
            return;
        }
        drain_action_events(ctx.ui);
        // Tocando pelo serviço: o "tocando" é o dele (parado por fora, a ação acabou).
        if self.ringing {
            let path = ctx.ui.path_of(ctx.id);
            if ctx.ui.services().ringtone.as_ref().is_none_or(|s| !s.is_playing(&path)) {
                self.answered();
            }
        }
        if self.deadline.is_some_and(|d| ctx.ui.time() >= d) {
            self.stop(ctx);
            ctx.fire("on_timeout", EventArgs::Text(self.data.clone()));
        }
    }
}

// ---------------------------------------------------------------------------
// NotifyAction

/// Uma notificação montada com os dados: `execute(dados)` mostra `title`, `text` e `image`
/// (modelos: `{chave}` vira o valor nos dados; a imagem é um asset, um arquivo ou, no
/// Android, um endereço `https`), no canal e com a prioridade escolhidos, e os botões
/// (`buttons`, a lista de `{"id", "text"}` em JSON; os de `open_buttons` abrem o app, `*`: todos). Eventos:
/// `on_click` (o toque no corpo, com os dados), `on_button` (o id do botão) e `on_error` (os
/// dados não são um objeto JSON: a notificação sai com os `{chave}` vazios). `stop()` tira a
/// notificação.
///
/// Conversa (um app de mensagens): um botão com `reply` abre um campo de resposta na
/// notificação, e o texto chega no `on_reply` ([`NotificationReply`]) sem abrir o app, também
/// com o app fechado (fica guardado até o app rodar, como os outros eventos). Com `messages`, a
/// notificação vem no estilo de conversa: quem é o usuário (`user_name`), as últimas mensagens
/// com quem mandou e a hora, e o título da conversa em grupo (`conversation_title`). Com
/// `shortcut_id`, a conversa ganha um atalho de longa duração com a pessoa, ligado à
/// notificação, e aparece na seção de conversas do Android 11+ (prioridade, balões, o atalho na
/// tela inicial); o toque no atalho abre o app com o `on_click` e os dados.
///
/// Android: o `RemoteInput`, o `MessagingStyle` (com a pessoa no Android 9+) e o atalho de
/// conversa (Android 10+; a seção de conversas, 11+). Respondida, a notificação mostra a
/// resposta como mensagem do usuário (no estilo de conversa) ou sai da lista. Nas outras
/// plataformas, as mensagens viram o texto da notificação (`quem: texto`, uma por linha), o
/// botão de resposta é um botão comum (`on_button`) e não há atalho.
pub struct NotifyAction {
    /// O título da notificação; `{chave}` vira o valor da chave nos dados.
    pub title: String,
    /// O texto da notificação; `{chave}` vira o valor da chave nos dados.
    pub text: String,
    /// A imagem grande: um asset, um arquivo ou, no Android, um endereço `https`; vazio: sem
    /// imagem.
    pub image: String,
    /// O canal do Android (o usuário configura som e destaque por canal).
    pub channel: String,
    /// O nome do canal que o usuário vê nas configurações do Android; vazio: "Geral", no
    /// idioma do app.
    pub channel_name: String,
    /// `low` (silenciosa, só na lista), `default` ou `high` (aparece por cima do app, com som).
    pub priority: NotificationPriority,
    /// Os botões da notificação, em JSON ([`NOTIFICATION_BUTTON`]): `[{"id": "ver", "text":
    /// "Ver pedido {order}"}]`; o toque chega em `on_button` com o id.
    pub buttons: String,
    /// Os botões (pelo id) que abrem o app; `*`: todos. O botão de resposta
    /// (`reply`) nunca abre o app.
    pub open_buttons: Vec<String>,
    /// As mensagens da conversa, em JSON ([`NOTIFICATION_MESSAGE`]): `[{"sender": "{caller}",
    /// "text": "{body}"}]`; com elas, a notificação vem no estilo de conversa. Vazio: a
    /// notificação comum.
    pub messages: String,
    /// O nome do usuário do aparelho na conversa (quem manda as mensagens sem `sender` e as
    /// respostas); vazio: "Você", no idioma do app.
    pub user_name: String,
    /// O título da conversa em grupo (um modelo); vazio: a conversa com uma pessoa.
    pub conversation_title: String,
    /// O id do atalho da conversa (um modelo: `chat-{chat_id}`); vazio: sem atalho. Com ele e
    /// as `messages`, a notificação entra na seção de conversas do Android 11+.
    pub shortcut_id: String,
    data: String,
    /// Sem o serviço de ações da plataforma: não há o que volte dela, e o timer para.
    idle: bool,
}

impl Default for NotifyAction {
    fn default() -> Self {
        Self {
            title: "{title}".into(),
            text: "{body}".into(),
            image: String::new(),
            channel: "geral".into(),
            channel_name: String::new(),
            priority: NotificationPriority::Default,
            buttons: String::new(),
            open_buttons: aylis_core::texts(["*"]),
            messages: String::new(),
            user_name: String::new(),
            conversation_title: String::new(),
            shortcut_id: String::new(),
            data: "{}".into(),
            idle: false,
        }
    }
}

impl NotifyAction {
    /// Os dados com que a ação rodou por último, em JSON.
    pub fn data(&self) -> String {
        self.data.clone()
    }

    /// O nome do canal: o do app ou, vazio, "Geral" traduzido.
    fn channel_label(&self) -> String {
        if self.channel_name.is_empty() { aylis_core::messages::t("Geral") } else { self.channel_name.clone() }
    }
    fn set_s(&mut self, _: String) {}

    /// O nome do usuário na conversa: o do app ou, vazio, "Você" traduzido.
    fn user_label(&self) -> String {
        if self.user_name.trim().is_empty() { aylis_core::messages::t("Você") } else { self.user_name.clone() }
    }

    /// As mensagens da conversa (as sem texto ficam de fora).
    fn message_list(&self) -> Vec<NotificationMessage> {
        crate::records::parse_list::<NotificationMessage>(&self.messages).into_iter().filter(|m| !m.text.trim().is_empty()).collect()
    }

    /// A ação em JSON para a plataforma; `image_png`, a imagem já lida (base64), quando o
    /// app executa.
    pub(crate) fn spec(&self, path: &str, image_png: &str) -> String {
        let priority = match self.priority {
            NotificationPriority::Low => 2,
            NotificationPriority::Default => 3,
            NotificationPriority::High => 4,
        };
        let mut spec = format!(
            "{{\"type\":\"notify\",\"component\":{},\"title\":{},\"text\":{},\"image\":{},\"image_png\":{},\"channel\":{},\"channel_name\":{},\"priority\":{priority},\"buttons\":{},\"open\":{}",
            json_quote(path),
            json_quote(&self.title),
            json_quote(&self.text),
            json_quote(&self.image),
            json_quote(image_png),
            json_quote(if self.channel.is_empty() { "geral" } else { &self.channel }),
            json_quote(&self.channel_label()),
            buttons_json(&parse_button_list(&self.buttons)),
            open_json(&self.open_buttons)
        );
        // A conversa: só com mensagens (sem elas, a ação de sempre e sem atalho).
        let messages = self.message_list();
        if !messages.is_empty() {
            spec.push_str(&format!(
                ",\"messages\":{},\"user_name\":{},\"conversation_title\":{},\"shortcut_id\":{}",
                messages_json(&messages),
                json_quote(&self.user_label()),
                json_quote(&self.conversation_title),
                json_quote(self.shortcut_id.trim())
            ));
        }
        spec.push('}');
        spec
    }

    /// A imagem do asset ou do arquivo (o endereço `https` fica para a plataforma baixar).
    ///
    /// Os dados vêm de fora (o servidor de push) e não escolhem arquivo: um caminho do disco
    /// só vale escrito pelo app na propriedade; com `{chave}` no caminho, só um asset do
    /// projeto, sem caminho absoluto nem `..`. E só uma imagem (PNG, JPEG, GIF, WebP ou BMP):
    /// outro arquivo não vai para a notificação.
    fn image_bytes(&self, ui: &Ui, data: &str) -> Vec<u8> {
        let image = render_template(&self.image, data);
        if image.is_empty() || image.starts_with("http://") || image.starts_with("https://") {
            return Vec::new();
        }
        let from_data = image != self.image;
        if from_data && !plain_asset_path(&image) {
            return Vec::new();
        }
        let bytes = if !from_data && std::path::Path::new(&image).is_file() {
            std::fs::read(&image).unwrap_or_default()
        } else {
            ui.services().resources.as_ref().and_then(|r| r.read(&image)).unwrap_or_default()
        };
        if is_image(&bytes) { bytes } else { Vec::new() }
    }

    fn execute(&mut self, ctx: &mut EventCtx<'_>, data: &str) -> Result<(), String> {
        self.data = data.to_string();
        if !is_data_object(data) {
            ctx.fire("on_error", EventArgs::Text(bad_data()));
        }
        let path = ctx.ui.path_of(ctx.id);
        let png = self.image_bytes(ctx.ui, data);
        if ctx.ui.services().actions.is_some() {
            let spec = self.spec(&path, &base64(&png));
            return ctx.ui.services_mut().actions.as_mut().map_or(Ok(()), |s| s.execute(&spec, data));
        }
        let name = app_name(ctx.ui);
        // Sem o estilo de conversa: as mensagens viram o texto, e o título da conversa, o título.
        let messages = self.message_list();
        let (title, body) = if messages.is_empty() {
            (render_template(&self.title, data), render_template(&self.text, data))
        } else {
            let group = render_template(&self.conversation_title, data);
            (if group.trim().is_empty() { render_template(&self.title, data) } else { group }, messages_text(&messages, &self.user_label(), data))
        };
        let n = SystemNotification {
            app_id: app_id(&name),
            app_name: name,
            title,
            body,
            image_png: png,
            id: notification_id(&path),
            channel: self.channel.clone(),
            channel_name: self.channel_label(),
            priority: self.priority,
            actions: parse_buttons(&self.buttons).into_iter().map(|(id, label)| (id, render_template(&label, data))).collect(),
            component: Some(ctx.id),
            ..Default::default()
        };
        match ctx.ui.services_mut().notifications.as_mut() {
            Some(service) => service.notify(&n),
            None => Err(aylis_core::messages::t("as notificações não existem aqui")),
        }
    }
}

impl Component for NotifyAction {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "NotifyAction"
    }

    properties! {
        title: String => "Behavior",
        text: String => "Behavior",
        image: String => "Behavior",
        channel: String => "Behavior",
        channel_name: String => "Behavior",
        priority: NotificationPriority => "Behavior",
        buttons: String as RecordList(&NOTIFICATION_BUTTON) => "Behavior",
        open_buttons: Vec<String> => "Behavior",
        messages: String as RecordList(&NOTIFICATION_MESSAGE) => "Behavior",
        user_name: String => "Behavior",
        conversation_title: String => "Behavior",
        shortcut_id: String => "Behavior";
        events: on_click: String, on_button: String, on_reply: NotificationReply, on_error: String;
        computed: data: String => data / set_s
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("execute", &[PropKind::String], Some(PropKind::Bool)),
            MethodInfo::new("stop", &[], None),
            MethodInfo::new("remove_shortcut", &[PropKind::String], None).params(&["shortcut_id"]),
        ];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "execute" => {
                let data = args.first().and_then(|v| v.to_str().ok()).filter(|d| !d.trim().is_empty()).unwrap_or("{}").to_string();
                self.execute(ctx, &data)?;
                Ok(PropValue::Bool(true))
            }
            "stop" => {
                let path = ctx.ui.path_of(ctx.id);
                if let Some(service) = ctx.ui.services_mut().actions.as_mut() {
                    service.stop(&path);
                } else if let Some(service) = ctx.ui.services_mut().notifications.as_mut() {
                    let _ = service.cancel(notification_id(&path));
                }
                Ok(PropValue::Null)
            }
            // A conversa acabou (apagada, saiu do grupo): o atalho sai da lista do sistema.
            "remove_shortcut" => {
                let shortcut = args.first().and_then(|v| v.to_str().ok()).unwrap_or_default().trim().to_string();
                if !shortcut.is_empty()
                    && let Some(service) = ctx.ui.services_mut().actions.as_mut()
                {
                    service.remove_shortcut(&shortcut);
                }
                Ok(PropValue::Null)
            }
            _ => Err(format!("NotifyAction não tem o método '{method}'")),
        }
    }

}

impl aylis_core::Timed for NotifyAction {
    /// Só com o serviço de ações (sem ele, não há o que volte da plataforma).
    fn timer_interval(&self) -> Option<f64> {
        (!self.idle).then_some(0.25)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        if !ctx.ui.design_mode() {
            self.idle = ctx.ui.services().actions.is_none();
            drain_action_events(ctx.ui);
        }
    }
}

/// Um caminho de asset do projeto: relativo, sem `..`, sem unidade (`C:`) nem `\\servidor`.
fn plain_asset_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with(['/', '\\'])
        && !path.contains(':')
        && path.split(['/', '\\']).all(|part| part != "..")
}

/// Os bytes começam como uma imagem (PNG, JPEG, GIF, WebP ou BMP)?
fn is_image(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG")
        || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || bytes.starts_with(b"GIF8")
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"))
        || bytes.starts_with(b"BM")
}

/// Base64 padrão (a imagem na ação para o Java).
fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_and_buttons() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(
            parse_buttons(r#"[{"id": "answer", "text": "Atender"}, {"id": " reject", "text": "Recusar"}, {"text": "ok"}, {}]"#),
            [("answer".into(), "Atender".into()), ("reject".into(), "Recusar".into()), ("ok".into(), "ok".into())]
        );
        assert!(parse_buttons("answer:Atender").is_empty(), "o formato antigo não vale mais");
        assert_eq!(open_json(&aylis_core::texts(["answer", "*"])), r#"["answer","*"]"#);
    }

    #[test]
    fn reply_buttons_and_messages() {
        let buttons = parse_button_list(r#"[{"id": "resp", "text": "Responder", "reply": true, "hint": " Mensagem "}, {"id": "lida", "text": "Marcar como lida"}]"#);
        assert_eq!(buttons_json(&buttons), r#"[["resp","Responder",true,"Mensagem"],["lida","Marcar como lida"]]"#);
        let messages = vec![
            NotificationMessage { sender: "{caller}".into(), text: "Oi".into(), time: 1_700_000_000_000 },
            NotificationMessage { sender: String::new(), text: "Tudo bem?".into(), time: -5 },
        ];
        assert_eq!(messages_json(&messages), r#"[{"sender":"{caller}","text":"Oi","time":1700000000000},{"sender":"","text":"Tudo bem?","time":0}]"#);
        assert_eq!(messages_text(&messages, "Eu", r#"{"caller":"Ana"}"#), "Ana: Oi\nEu: Tudo bem?");
        let many: Vec<NotificationMessage> = (0..8).map(|i| NotificationMessage { sender: "A".into(), text: i.to_string(), time: 0 }).collect();
        assert_eq!(messages_text(&many, "Eu", "{}").lines().count(), 5, "só as últimas");
    }
}
