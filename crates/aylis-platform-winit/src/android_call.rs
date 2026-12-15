//! Android: a chamada do app integrada ao sistema (o `SystemCall`), pelo `ConnectionService`
//! autogerenciado da `AylisActivity` (`CallService`, `CallConnection`). O Java guarda os eventos
//! nas preferências (também os de quando o app estava fechado) e o Aylis consulta (`callPoll`)
//! a cada timer do componente.

use aylis_core::PropEnum;
use aylis_core::platform::{CallAudioRoute, CallEndReason, SystemCallAccount, SystemCallEvent, SystemCallInfo, SystemCallService};
use jni::objects::{JObject, JString, JValue, JValueOwned};

use super::android_jni::with_env;
use super::android_radio::{flag, text};

/// Um argumento de um método da `AylisActivity`.
enum Arg<'a> {
    Text(&'a str),
    Flag(bool),
}

/// Chama um método `(String|boolean...)String` da `AylisActivity`: o texto devolvido é o erro
/// (vazio: deu certo).
fn call(method: &str, args: &[Arg]) -> Result<(), String> {
    let error = with_env(|env, a| {
        let mut values: Vec<JValueOwned> = Vec::new();
        let mut sig = String::from("(");
        for arg in args {
            match arg {
                Arg::Text(t) => {
                    values.push(JValueOwned::Object(JObject::from(env.new_string(t)?)));
                    sig.push_str("Ljava/lang/String;");
                }
                Arg::Flag(b) => {
                    values.push(JValueOwned::Bool((*b).into()));
                    sig.push('Z');
                }
            }
        }
        sig.push_str(")Ljava/lang/String;");
        let borrowed: Vec<JValue> = values.iter().map(|v| v.borrow()).collect();
        let r: JString = env.call_method(a, method, &sig, &borrowed)?.l()?.into();
        Ok(env.get_string(&r).map(String::from).unwrap_or_default())
    })
    .unwrap_or_else(|| "a AylisActivity não respondeu".into());
    match error.as_str() {
        "" => Ok(()),
        _ => Err(translate(&error)),
    }
}

/// Os códigos que o Java devolve, no idioma do app; o resto (a mensagem de uma exceção) fica.
fn translate(code: &str) -> String {
    match code {
        "no_call" => aylis_core::messages::t("não há essa chamada no sistema"),
        "no_route" => aylis_core::messages::t("essa saída de som não está disponível agora"),
        "refused" => aylis_core::messages::t("o sistema recusou a chamada (há outra em curso?)"),
        "route" => aylis_core::messages::t("o sistema não trocou a saída do som"),
        other => other.to_string(),
    }
}

pub(crate) struct AndroidSystemCall;

impl SystemCallService for AndroidSystemCall {
    fn supported(&self) -> bool {
        flag("callSupported")
    }

    /// A conta e os textos da notificação no idioma do app (o Java guarda, para valer com o app
    /// fechado).
    fn configure(&mut self, account: &SystemCallAccount) -> Result<(), String> {
        let timeout = account.ring_timeout.to_string();
        let channel = aylis_core::messages::t("Chamadas");
        let answer = aylis_core::messages::t("Atender");
        let decline = aylis_core::messages::t("Recusar");
        let ongoing = aylis_core::messages::t("Chamada em curso");
        let hang_up = aylis_core::messages::t("Desligar");
        call(
            "callConfigure",
            &[
                Arg::Text(&account.label),
                Arg::Flag(account.supports_video),
                Arg::Text(&timeout),
                Arg::Text(&channel),
                Arg::Text(&answer),
                Arg::Text(&decline),
                Arg::Text(&ongoing),
                Arg::Text(&hang_up),
            ],
        )
    }

    fn report_incoming(&mut self, owner: &str, c: &SystemCallInfo) -> Result<(), String> {
        call("callIncoming", &[Arg::Text(owner), Arg::Text(&c.call_id), Arg::Text(&c.caller_name), Arg::Text(&c.address), Arg::Flag(c.video)])
    }

    fn start_outgoing(&mut self, owner: &str, c: &SystemCallInfo) -> Result<(), String> {
        call("callOutgoing", &[Arg::Text(owner), Arg::Text(&c.call_id), Arg::Text(&c.address), Arg::Flag(c.video)])
    }

    fn set_active(&mut self, call_id: &str) -> Result<(), String> {
        call("callSetActive", &[Arg::Text(call_id)])
    }

    fn set_held(&mut self, call_id: &str, held: bool) -> Result<(), String> {
        call("callSetHeld", &[Arg::Text(call_id), Arg::Flag(held)])
    }

    fn end(&mut self, call_id: &str, reason: CallEndReason) -> Result<(), String> {
        call("callEnd", &[Arg::Text(call_id), Arg::Text(reason.name())])
    }

    fn set_audio_route(&mut self, route: CallAudioRoute) -> Result<(), String> {
        call("callSetRoute", &[Arg::Text(route.name())])
    }

    fn poll(&mut self) -> Vec<SystemCallEvent> {
        text("callPoll")
            .lines()
            .filter_map(SystemCallEvent::parse_line)
            .map(|mut e| {
                if let aylis_core::platform::SystemCallEventKind::Error(code) = &mut e.kind {
                    *code = translate(code);
                }
                e
            })
            .collect()
    }
}
