//! A chamada de voz ou de vídeo do app integrada ao sistema (o `ConnectionService`
//! autogerenciado do Android; no iOS, o CallKit): a ligação de celular põe a do app em espera, o
//! fone Bluetooth, o carro e o relógio atendem e desligam, e o sistema mostra a chamada recebida
//! com o app fechado ou a tela bloqueada.

use std::sync::Mutex;

use aylis_core::platform::{CallAudioRoute, CallEndReason, SystemCallAccount, SystemCallEvent, SystemCallEventKind, SystemCallInfo, json_quote, render_template};
use aylis_core::prop::PropKind;
use aylis_core::{Component, ComponentId, EventArgs, EventCtx, MethodInfo, PropEnum, PropValue, Ui, properties};

/// Um enum do Aylis no JSON pelo nome (`"rejected"`, `"speaker"`).
mod enum_name {
    use aylis_core::PropEnum;

    pub fn serialize<E: PropEnum, S: serde::Serializer>(value: &E, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(value.name())
    }

    pub fn deserialize<'de, E: PropEnum, D: serde::Deserializer<'de>>(d: D) -> Result<E, D::Error> {
        let name = <String as serde::Deserialize>::deserialize(d)?;
        E::from_name(name.trim()).ok_or_else(|| serde::de::Error::custom(format!("valor desconhecido: {name}")))
    }
}

/// Uma lista de enums no JSON pelos nomes.
mod enum_names {
    use aylis_core::PropEnum;

    pub fn serialize<E: PropEnum, S: serde::Serializer>(values: &[E], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(values.iter().map(|v| v.name()))
    }

    pub fn deserialize<'de, E: PropEnum, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<E>, D::Error> {
        let names = <Vec<String> as serde::Deserialize>::deserialize(d)?;
        Ok(names.iter().filter_map(|n| E::from_name(n.trim())).collect())
    }
}

/// O registro do `on_end` do [`SystemCall`].
pub const SYSTEM_CALL_END: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "SystemCallEnd",
    fields: &[("call_id", PropKind::String), ("reason", PropKind::Enum(<CallEndReason as PropEnum>::NAMES))],
};

/// A chamada que acabou fora do app (o outro lado, o fone, o carro, o relógio, o sistema) e
/// por quê.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct SystemCallEnd {
    pub call_id: String,
    #[serde(with = "enum_name")]
    pub reason: CallEndReason,
}

crate::records::record_event!(SystemCallEnd, SYSTEM_CALL_END);

/// O registro do `on_hold` do [`SystemCall`].
pub const SYSTEM_CALL_HOLD: aylis_core::RecordInfo = aylis_core::RecordInfo { name: "SystemCallHold", fields: &[("call_id", PropKind::String), ("held", PropKind::Bool)] };

/// O sistema pôs a chamada em espera (`held`; uma ligação de celular atendida) ou a tirou dela.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct SystemCallHold {
    pub call_id: String,
    pub held: bool,
}

crate::records::record_event!(SystemCallHold, SYSTEM_CALL_HOLD);

/// O registro do `on_dtmf` do [`SystemCall`].
pub const SYSTEM_CALL_DTMF: aylis_core::RecordInfo = aylis_core::RecordInfo { name: "SystemCallDtmf", fields: &[("call_id", PropKind::String), ("digit", PropKind::String)] };

/// Um dígito do teclado da chamada (`0`-`9`, `*`, `#`) apertado no sistema (o carro, o fone).
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct SystemCallDtmf {
    pub call_id: String,
    pub digit: String,
}

crate::records::record_event!(SystemCallDtmf, SYSTEM_CALL_DTMF);

/// O registro do `on_audio_route` do [`SystemCall`].
pub const SYSTEM_CALL_AUDIO: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "SystemCallAudio",
    fields: &[("route", PropKind::Enum(<CallAudioRoute as PropEnum>::NAMES)), ("available", PropKind::List)],
};

/// Por onde o som da chamada sai agora e as saídas que há (um fone Bluetooth que conectou).
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct SystemCallAudio {
    #[serde(with = "enum_name")]
    pub route: CallAudioRoute,
    #[serde(with = "enum_names")]
    pub available: Vec<CallAudioRoute>,
}

crate::records::record_event!(SystemCallAudio, SYSTEM_CALL_AUDIO);

/// Eventos que chegaram antes de o componente existir (o app abrindo pela chamada atendida):
/// ficam um pouco à espera do form, como os das ações.
static PENDING: Mutex<Vec<(SystemCallEvent, u32)>> = Mutex::new(Vec::new());

/// Tentativas (uma por timer) antes de desistir de um evento sem componente.
const PENDING_TRIES: u32 = 120;

/// O texto de um modelo é "sim" (`true`, `1`, `yes`, `video`).
fn truthy(text: &str) -> bool {
    matches!(text.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes" | "video")
}

fn no_service() -> String {
    aylis_core::messages::t("este aparelho não tem as chamadas integradas ao sistema")
}

fn arg_str(args: &[PropValue], i: usize) -> String {
    args.get(i).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string()
}

fn arg_bool(args: &[PropValue], i: usize) -> bool {
    args.get(i).and_then(|v| v.to_bool().ok()).unwrap_or(false)
}

/// A chamada de voz ou de vídeo do app integrada ao sistema. O app avisa a chamada que chegou
/// (`report_incoming`) ou a que começou (`start_outgoing`), diz quando ela está em curso
/// (`set_active`), põe e tira da espera (`set_held`) e encerra (`end`); o sistema avisa o que o
/// usuário fez fora do app: `on_answer`, `on_reject`, `on_end` (o fone, o carro, o relógio, o
/// outro lado pela rede do sistema), `on_hold` (uma ligação de celular atendida põe a do app em
/// espera), `on_dtmf` (um dígito), `on_audio_route` (a saída do som mudou, ou as que há) e
/// `on_error` (o sistema recusou). Atender pelo sistema já deixa a chamada em curso.
///
/// Com o app fechado: ligado como ação de um `PushTrigger`, o push que chega mostra a chamada
/// pelo sistema (tocando, por cima da tela bloqueada), com o id, o nome, o endereço e o vídeo
/// tirados dos dados pelos modelos `incoming_*` (`{chave}` vira o valor). Atender abre o app;
/// o `on_answer` (e o resto) chega quando ele roda. Com `service` (um `BackgroundService`,
/// com o tipo `phoneCall`), o serviço em primeiro plano fica ligado enquanto houver chamada em
/// curso, e o microfone e a câmera seguem com a tela fechada.
///
/// Hoje, o Android 8+ (o `ConnectionService` autogerenciado; a publicação declara o serviço e a
/// permissão `MANAGE_OWN_CALLS` quando um form usa o componente) e o iOS (o CallKit; a publicação
/// declara os modos `voip` e `audio`, e o push de chamada vai ao `call_token` do
/// `PushNotifications`). Nas outras plataformas não liga: `supported` fica falso e os métodos
/// devolvem o erro.
pub struct SystemCall {
    /// O nome da conta de chamadas do app no sistema (o que aparece nas chamadas e nos
    /// ajustes); vazio: o título do form principal.
    pub account_label: String,
    /// A conta faz chamadas de vídeo.
    pub supports_video: bool,
    /// Segundos que a chamada recebida toca antes de virar perdida (`on_end` com `missed`; 0:
    /// até a resposta). Vale com o app fechado também.
    pub ring_timeout: u32,
    /// O `BackgroundService` ligado enquanto houver chamada em curso (o `phoneCall` mantém o
    /// microfone com a tela fechada); vazio: o app cuida.
    pub service: Option<ComponentId>,
    /// O id da chamada recebida pelo push (`execute`): `{chave}` vira o valor nos dados.
    pub incoming_call_id: String,
    /// O nome de quem liga, pelo push.
    pub incoming_caller_name: String,
    /// O endereço de quem liga (um usuário, um número), pelo push.
    pub incoming_caller_address: String,
    /// Se a chamada do push é de vídeo (`true`, `1`, `yes` ou `video`).
    pub incoming_video: String,
    supported: bool,
    audio_route: CallAudioRoute,
    /// As chamadas que o componente conhece (avisadas por ele ou atendidas pelo sistema) e se
    /// estão em curso.
    calls: Vec<(String, bool)>,
    applied: Option<SystemCallAccount>,
}

impl Default for SystemCall {
    fn default() -> Self {
        Self {
            account_label: String::new(),
            supports_video: true,
            ring_timeout: 45,
            service: None,
            incoming_call_id: "{call_id}".into(),
            incoming_caller_name: "{caller_name}".into(),
            incoming_caller_address: "{caller_address}".into(),
            incoming_video: "{video}".into(),
            supported: false,
            audio_route: CallAudioRoute::Earpiece,
            calls: Vec::new(),
            applied: None,
        }
    }
}

impl SystemCall {
    /// O aparelho tem as chamadas integradas (sabido depois do primeiro timer).
    pub fn supported(&self) -> bool {
        self.supported
    }

    /// Por onde o som da chamada sai agora (o último que o sistema avisou; o método
    /// `set_audio_route` troca).
    pub fn current_audio_route(&self) -> CallAudioRoute {
        self.audio_route
    }

    /// As chamadas conhecidas, pelo id.
    pub fn call_ids(&self) -> Vec<String> {
        self.calls.iter().map(|(id, _)| id.clone()).collect()
    }

    fn set_b(&mut self, _: bool) {}
    fn set_route(&mut self, _: CallAudioRoute) {}

    fn label(&self, ui: &Ui) -> String {
        if self.account_label.trim().is_empty() { crate::actions::app_name(ui) } else { self.account_label.trim().to_string() }
    }

    fn account(&self, ui: &Ui) -> SystemCallAccount {
        SystemCallAccount { label: self.label(ui), supports_video: self.supports_video, ring_timeout: self.ring_timeout }
    }

    /// Registra a conta quando ela mudou (antes de qualquer chamada e no timer).
    fn apply(&mut self, ctx: &mut EventCtx<'_>) -> Result<(), String> {
        let account = self.account(ctx.ui);
        let Some(service) = ctx.ui.services_mut().system_call.as_mut() else {
            self.supported = false;
            return Err(no_service());
        };
        self.supported = service.supported();
        if !self.supported {
            return Err(no_service());
        }
        if self.applied.as_ref() != Some(&account) {
            service.configure(&account)?;
            self.applied = Some(account);
        }
        Ok(())
    }

    /// A ação em JSON para a plataforma (a regra de um `PushTrigger` que mostra a chamada com o
    /// app fechado): a conta e os modelos dos dados.
    pub(crate) fn spec(&self, ui: &Ui, path: &str) -> String {
        format!(
            "{{\"type\":\"call\",\"component\":{},\"label\":{},\"supports_video\":{},\"call_id\":{},\"caller_name\":{},\"caller_address\":{},\"video\":{}}}",
            json_quote(path),
            json_quote(&self.label(ui)),
            self.supports_video,
            json_quote(&self.incoming_call_id),
            json_quote(&self.incoming_caller_name),
            json_quote(&self.incoming_caller_address),
            json_quote(&self.incoming_video)
        )
    }

    /// A chamada do push com os dados (`execute`).
    fn incoming_from(&self, data: &str) -> SystemCallInfo {
        SystemCallInfo {
            call_id: render_template(&self.incoming_call_id, data).trim().to_string(),
            caller_name: render_template(&self.incoming_caller_name, data),
            address: render_template(&self.incoming_caller_address, data),
            video: truthy(&render_template(&self.incoming_video, data)),
        }
    }

    fn report(&mut self, ctx: &mut EventCtx<'_>, call: SystemCallInfo, outgoing: bool) -> Result<(), String> {
        if call.call_id.trim().is_empty() {
            return Err(aylis_core::messages::t("a chamada precisa de um id (call_id)"));
        }
        self.apply(ctx)?;
        let owner = ctx.ui.path_of(ctx.id);
        let service = ctx.ui.services_mut().system_call.as_mut().ok_or_else(no_service)?;
        if outgoing {
            service.start_outgoing(&owner, &call)?;
        } else {
            service.report_incoming(&owner, &call)?;
        }
        self.calls.retain(|(id, _)| *id != call.call_id);
        self.calls.push((call.call_id, outgoing));
        // A chamada feita já usa o microfone (chamando): o serviço liga junto.
        self.sync_service(ctx);
        Ok(())
    }

    /// Liga o `service` enquanto houver chamada em curso e desliga depois da última.
    fn sync_service(&self, ctx: &mut EventCtx<'_>) {
        let Some(service) = self.service else { return };
        let want = self.calls.iter().any(|(_, active)| *active);
        if ctx.ui.get_prop(service, "active").ok().and_then(|v| v.to_bool().ok()) != Some(want) {
            let _ = ctx.ui.set_prop(service, "active", want);
        }
    }

    fn mark(&mut self, call_id: &str, active: bool) {
        match self.calls.iter_mut().find(|(id, _)| id == call_id) {
            Some(call) => call.1 = active,
            None => self.calls.push((call_id.to_string(), active)),
        }
    }

    fn forget(&mut self, call_id: &str) {
        self.calls.retain(|(id, _)| id != call_id);
    }

    /// O que o sistema avisou sobre uma chamada deste componente.
    fn handle(&mut self, ctx: &mut EventCtx<'_>, event: &SystemCallEvent) {
        let call_id = event.call_id.clone();
        match &event.kind {
            SystemCallEventKind::Answer => {
                self.mark(&call_id, true);
                self.sync_service(ctx);
                ctx.fire("on_answer", EventArgs::Text(call_id));
            }
            SystemCallEventKind::Reject => {
                self.forget(&call_id);
                self.sync_service(ctx);
                ctx.fire("on_reject", EventArgs::Text(call_id));
            }
            SystemCallEventKind::End(reason) => {
                self.forget(&call_id);
                self.sync_service(ctx);
                let end = SystemCallEnd { call_id, reason: *reason };
                ctx.fire("on_end", EventArgs::Text(serde_json::to_string(&end).unwrap_or_default()));
            }
            SystemCallEventKind::Hold(held) => {
                let hold = SystemCallHold { call_id, held: *held };
                ctx.fire("on_hold", EventArgs::Text(serde_json::to_string(&hold).unwrap_or_default()));
            }
            SystemCallEventKind::Dtmf(digit) => {
                let dtmf = SystemCallDtmf { call_id, digit: digit.to_string() };
                ctx.fire("on_dtmf", EventArgs::Text(serde_json::to_string(&dtmf).unwrap_or_default()));
            }
            SystemCallEventKind::AudioRoute { current, available } => {
                self.audio_route = *current;
                let audio = SystemCallAudio { route: *current, available: available.clone() };
                ctx.fire("on_audio_route", EventArgs::Text(serde_json::to_string(&audio).unwrap_or_default()));
            }
            SystemCallEventKind::Error(message) => {
                if !call_id.is_empty() {
                    self.forget(&call_id);
                    self.sync_service(ctx);
                }
                ctx.fire("on_error", EventArgs::Text(message.clone()));
            }
        }
    }
}

/// Consulta a plataforma e entrega cada evento ao `SystemCall` que avisou a chamada (fora do
/// timer de quem consulta: pode ser ele mesmo).
fn drain_events(ui: &mut Ui) {
    let fresh = ui.services_mut().system_call.as_mut().map(|s| s.poll()).unwrap_or_default();
    let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    pending.extend(fresh.into_iter().map(|e| (e, 0)));
    if pending.is_empty() {
        return;
    }
    let mut keep = Vec::new();
    for (event, tries) in pending.drain(..) {
        // Sem conferir a classe: quem consulta está fora da árvore durante o próprio timer.
        match ui.find_path(&event.owner) {
            Some(id) => ui.poster().post(move |ui| {
                ui.send_message(id, &event);
            }),
            None if tries < PENDING_TRIES => keep.push((event, tries + 1)),
            None => {}
        }
    }
    *pending = keep;
}

impl Component for SystemCall {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "SystemCall"
    }

    properties! {
        account_label: String => "Behavior",
        supports_video: bool => "Behavior",
        ring_timeout: u32 => "Behavior",
        service: Option<ComponentId> => "Behavior",
        incoming_call_id: String => "Behavior",
        incoming_caller_name: String => "Behavior",
        incoming_caller_address: String => "Behavior",
        incoming_video: String => "Behavior";
        events: on_answer: String, on_reject: String, on_end: SystemCallEnd, on_hold: SystemCallHold, on_dtmf: SystemCallDtmf,
            on_audio_route: SystemCallAudio, on_error: String;
        computed: supported: bool => supported / set_b, current_audio_route: CallAudioRoute => current_audio_route / set_route
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const END: PropKind = PropKind::Enum(<CallEndReason as PropEnum>::NAMES);
        const ROUTE: PropKind = PropKind::Enum(<CallAudioRoute as PropEnum>::NAMES);
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("report_incoming", &[PropKind::String, PropKind::String, PropKind::String, PropKind::Bool], None).params(&["call_id", "caller_name", "caller_address", "video"]),
            MethodInfo::new("start_outgoing", &[PropKind::String, PropKind::String, PropKind::Bool], None).params(&["call_id", "address", "video"]),
            MethodInfo::new("set_active", &[PropKind::String], None).params(&["call_id"]),
            MethodInfo::new("set_held", &[PropKind::String, PropKind::Bool], None).params(&["call_id", "held"]),
            MethodInfo::new("end", &[PropKind::String, END], None).params(&["call_id", "reason"]).types(&["", "CallEndReason"], ""),
            MethodInfo::new("set_audio_route", &[ROUTE], None).params(&["route"]).types(&["CallAudioRoute"], ""),
            MethodInfo::new("execute", &[PropKind::String], Some(PropKind::Bool)).params(&["payload"]),
        ];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "report_incoming" => {
                let call = SystemCallInfo { call_id: arg_str(args, 0), caller_name: arg_str(args, 1), address: arg_str(args, 2), video: arg_bool(args, 3) };
                self.report(ctx, call, false).map(|()| PropValue::Null)
            }
            "start_outgoing" => {
                let call = SystemCallInfo { call_id: arg_str(args, 0), caller_name: String::new(), address: arg_str(args, 1), video: arg_bool(args, 2) };
                self.report(ctx, call, true).map(|()| PropValue::Null)
            }
            // A chamada que o app pediu com o push (a ação de um `PushTrigger`, com o app aberto
            // onde a plataforma não executa as regras).
            "execute" => {
                let data = args.first().and_then(|v| v.to_str().ok()).filter(|d| !d.trim().is_empty()).unwrap_or("{}");
                let call = self.incoming_from(data);
                self.report(ctx, call, false).map(|()| PropValue::Bool(true))
            }
            "set_active" | "set_held" | "end" | "set_audio_route" => {
                let call_id = arg_str(args, 0);
                let service = ctx.ui.services_mut().system_call.as_mut().ok_or_else(no_service)?;
                match method {
                    "set_active" => {
                        service.set_active(&call_id)?;
                        self.mark(&call_id, true);
                    }
                    "set_held" => service.set_held(&call_id, arg_bool(args, 1))?,
                    "end" => {
                        let reason = args.get(1).and_then(|v| v.to_enum::<CallEndReason>().ok()).unwrap_or(CallEndReason::Local);
                        let result = service.end(&call_id, reason);
                        // Encerrada no app: sai da lista mesmo que o sistema já não a tivesse.
                        self.forget(&call_id);
                        self.sync_service(ctx);
                        result?;
                        return Ok(PropValue::Null);
                    }
                    _ => {
                        let route = args.first().map(|v| v.to_enum::<CallAudioRoute>()).transpose().map_err(|e| e.to_string())?.unwrap_or_default();
                        service.set_audio_route(route)?;
                    }
                }
                self.sync_service(ctx);
                Ok(PropValue::Null)
            }
            _ => Err(format!("SystemCall não tem o método '{method}'")),
        }
    }

    /// Um evento do sistema para uma chamada deste componente.
    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn std::any::Any) {
        if let Some(event) = message.downcast_ref::<SystemCallEvent>() {
            self.handle(ctx, event);
        }
    }
}

impl aylis_core::Timed for SystemCall {
    /// Consulta o sistema: mais depressa com chamada, devagar sem (o atender com o app
    /// fechado chega no primeiro). Sem o serviço da plataforma, parado.
    fn timer_interval(&self) -> Option<f64> {
        if self.applied.is_some() && !self.supported {
            return None;
        }
        Some(if self.calls.is_empty() { 0.5 } else { 0.2 })
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        if ctx.ui.design_mode() {
            return;
        }
        if ctx.ui.services().system_call.is_none() {
            self.supported = false;
            self.applied = Some(SystemCallAccount::default());
            return;
        }
        if let Err(e) = self.apply(ctx) {
            if self.supported {
                ctx.fire("on_error", EventArgs::Text(e));
            }
            // Sem repetir o erro a cada timer: tenta de novo só quando a conta mudar.
            self.applied = Some(self.account(ctx.ui));
            return;
        }
        drain_events(ctx.ui);
    }
}
