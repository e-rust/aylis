//! A chamada que uma mensagem de push pede, pelas regras dos `PushTrigger` gravadas no aparelho
//! (a lista em JSON do `set_push_rules`): o iOS abre o app pelo push de chamada e exige que ela
//! seja mostrada na hora, antes de existir form.

use aylis_core::platform::{SystemCallInfo, data_matches, json_field, render_template};
use serde_json::Value;

/// A chamada de uma regra que casou.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RuledCall {
    /// O `PushTrigger` que casou.
    pub trigger: String,
    /// O componente da ação (o `SystemCall` ou o `WakeAppAction`).
    pub component: String,
    /// É um `WakeAppAction`: a chamada só acorda o app, e a resposta volta como a dele.
    pub wake: Option<WakeButtons>,
    pub call: SystemCallInfo,
    /// Segundos até desistir (`None`: o prazo da conta de chamadas).
    pub timeout: Option<f64>,
}

/// Os ids dos botões do `WakeAppAction` que atender e recusar significam.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct WakeButtons {
    pub answer: Option<String>,
    pub reject: Option<String>,
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// Alguma regra mostra uma chamada (sem nenhuma, o push de chamada não se registra).
pub(crate) fn wants_calls(rules: &str) -> bool {
    serde_json::from_str::<Vec<Value>>(rules).unwrap_or_default().iter().any(|r| matches!(text(&r["action"], "type"), "call" | "wake"))
}

/// A primeira regra que casa com os dados e mostra uma chamada.
pub(crate) fn call_for(rules: &str, data: &str) -> Option<RuledCall> {
    let rules: Vec<Value> = serde_json::from_str(rules).ok()?;
    rules.iter().filter(|r| data_matches(text(r, "filter"), data)).find_map(|rule| {
        let action = &rule["action"];
        let render = |key: &str| render_template(text(action, key), data).trim().to_string();
        let mut ruled = RuledCall {
            trigger: text(rule, "trigger").into(),
            component: text(action, "component").into(),
            wake: None,
            call: SystemCallInfo::default(),
            timeout: None,
        };
        match text(action, "type") {
            "call" => {
                ruled.call = SystemCallInfo {
                    call_id: render("call_id"),
                    caller_name: render("caller_name"),
                    address: render("caller_address"),
                    video: matches!(render("video").to_ascii_lowercase().as_str(), "true" | "1" | "yes" | "video"),
                };
            }
            "wake" => {
                let buttons: Vec<&str> = action["buttons"].as_array().into_iter().flatten().map(|b| text(b, "id")).collect();
                let find = |names: &[&str]| buttons.iter().find(|b| names.contains(b)).map(|b| b.to_string());
                ruled.wake = Some(WakeButtons { answer: find(&["answer", "accept"]), reject: find(&["reject", "decline"]) });
                let (title, body) = (render("title"), render("text"));
                ruled.call.caller_name = if title.is_empty() { body } else { title };
                ruled.call.call_id = json_field(data, "call_id").unwrap_or_default();
                ruled.timeout = action["timeout"].as_f64();
            }
            _ => return None,
        }
        Some(ruled)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: &str = r#"[
        {"trigger":"frm.t0","filter":"kind=chat","replace":true,"action":{"type":"notify","component":"frm.n"}},
        {"trigger":"frm.t1","filter":"kind=call","replace":true,"action":{"type":"call","component":"frm.call","call_id":"{call_id}","caller_name":"{caller_name}","caller_address":"{from}","video":"{video}"}},
        {"trigger":"frm.t2","filter":"kind=wake","replace":true,"action":{"type":"wake","component":"frm.w","title":"{title}","text":"chamando","timeout":20,"buttons":[{"id":"answer","text":"Atender"},{"id":"decline","text":"Recusar"}]}}
    ]"#;

    #[test]
    fn the_rule_fills_the_call_from_the_message() {
        let r = call_for(RULES, r#"{"kind":"call","call_id":"c1","caller_name":"Ana","from":"ana","video":"yes"}"#).unwrap();
        assert_eq!((r.trigger.as_str(), r.component.as_str(), r.wake.is_none()), ("frm.t1", "frm.call", true));
        assert_eq!(r.call, SystemCallInfo { call_id: "c1".into(), caller_name: "Ana".into(), address: "ana".into(), video: true });
    }

    #[test]
    fn the_wake_action_maps_its_buttons() {
        let r = call_for(RULES, r#"{"kind":"wake"}"#).unwrap();
        assert_eq!(r.wake, Some(WakeButtons { answer: Some("answer".into()), reject: Some("decline".into()) }));
        assert_eq!((r.call.caller_name.as_str(), r.timeout), ("chamando", Some(20.0)), "sem título, o texto");
    }

    #[test]
    fn only_call_rules_answer() {
        assert!(call_for(RULES, r#"{"kind":"chat"}"#).is_none());
        assert!(call_for("quebrado", "{}").is_none());
        assert!(wants_calls(RULES) && !wants_calls("[]") && !wants_calls(r#"[{"action":{"type":"notify"}}]"#));
    }
}
