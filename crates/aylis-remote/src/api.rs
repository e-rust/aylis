//! Os pedidos do cliente gerado de uma API nas outras linguagens (`api_call`, `api_credential`): o
//! backend manda a rota e os valores, e a tela monta o pedido e o envia pelo `HttpClient` do form, com
//! o endereço, a credencial e os limites dele. O código é o mesmo do cliente em Rust
//! (`aylis_providers::net::api_client`).

use aylis_core::Ui;
use aylis_core::image::{decode_base64, encode_base64};
use aylis_core::providers::HttpResponse;
use aylis_providers::net::api_client::{self, ApiCallBuilder, ApiFault, ApiUpload};
use serde_json::{Map, Value, json};

use crate::{Remote, defer_reply, optional_target, outside, send_reply, string, target};

/// O maior pedaço de uma resposta, já como sai no JSON: cabe num quadro da ponte (256 KB).
const PART: usize = 240 * 1024;
/// Uma resposta que ninguém continua lendo por este tempo (segundos) sai da memória.
const ABANDONED: f64 = 120.0;

/// Uma resposta maior que [`PART`]: a ponte recusa uma mensagem grande (uma tela qualquer não
/// enche a memória do servidor), então o backend busca o resto, um pedaço por vez (`api_part`).
struct Reply {
    token: u64,
    text: String,
    sent: usize,
    read_at: f64,
}

#[derive(Default)]
pub(crate) struct Replies {
    next: u64,
    open: Vec<Reply>,
}

impl Replies {
    /// O primeiro pedaço de `text` e, se sobrou, o número para buscar o resto.
    fn start(&mut self, text: String, now: f64) -> (String, Option<u64>) {
        self.open.retain(|r| now - r.read_at < ABANDONED);
        let size = part_size(&text);
        if size == text.len() {
            return (text, None);
        }
        self.next += 1;
        let first = text[..size].to_string();
        self.open.push(Reply { token: self.next, text, sent: size, read_at: now });
        (first, Some(self.next))
    }

    /// O pedaço seguinte; com o último, a resposta sai da memória.
    fn next(&mut self, token: u64, now: f64) -> Option<(String, Option<u64>)> {
        let at = self.open.iter().position(|r| r.token == token)?;
        let reply = &mut self.open[at];
        let rest = &reply.text[reply.sent..];
        let size = part_size(rest);
        let part = rest[..size].to_string();
        reply.sent += size;
        reply.read_at = now;
        if reply.sent < reply.text.len() {
            return Some((part, Some(token)));
        }
        self.open.swap_remove(at);
        Some((part, None))
    }
}

/// Quantos bytes de `text` cabem num pedaço, contando o que o JSON escapa.
fn part_size(text: &str) -> usize {
    let mut room = PART;
    for (at, c) in text.char_indices() {
        let cost = match c {
            '"' | '\\' | '\n' | '\r' | '\t' | '\u{8}' | '\u{c}' => 2,
            c if c < ' ' => 6,
            c => c.len_utf8(),
        };
        if cost > room {
            return at;
        }
        room -= cost;
    }
    text.len()
}

/// Um valor do endereço ou de um cabeçalho: o texto como é, o resto como o JSON o escreve.
fn plain(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_string)
}

/// Um arquivo de um formulário: `{"path"}`, que a tela lê do disco dela, ou `{"name", "type", "body"}`,
/// com o `body` em base64.
fn upload(value: &Value) -> Result<ApiUpload, String> {
    let text = |name: &str| value[name].as_str();
    let mut out = match text("path") {
        Some(path) => ApiUpload::read(path).map_err(|e| format!("{path}: {e}"))?,
        None => ApiUpload::new(text("name").unwrap_or_default(), decode_base64(text("body").unwrap_or_default()).ok_or("api_call: o \"body\" de um arquivo precisa ser base64")?),
    };
    if let Some(kind) = text("type").filter(|k| !k.is_empty()) {
        out.content_type = kind.to_string();
    }
    Ok(out)
}

fn build(obj: &Map<String, Value>) -> Result<ApiCallBuilder, String> {
    let mut out = ApiCallBuilder::new(string(obj, "method")?, string(obj, "path")?);
    let part = |name: &str| obj.get(name).and_then(Value::as_object).into_iter().flatten().filter(|(_, v)| !v.is_null());
    for (name, value) in part("path_values") {
        out = out.path(name, plain(value));
    }
    for (name, value) in part("query") {
        out = match value {
            Value::Array(list) => out.query_list(name, Some(&list.iter().map(plain).collect::<Vec<_>>())),
            one => out.query(name, Some(plain(one))),
        };
    }
    for (name, value) in part("headers") {
        out = out.header(name, Some(plain(value)));
    }
    // Os campos do corpo: o que veio `null` não vai.
    for (name, value) in part("fields") {
        out = out.field(name, value);
    }
    if let Some(files) = obj.get("files").and_then(Value::as_object) {
        out = out.form();
        for (name, value) in files.iter().filter(|(_, v)| !v.is_null()) {
            out = match value {
                Value::Array(list) => out.files(name, &list.iter().map(upload).collect::<Result<Vec<_>, _>>()?),
                one => out.file(name, Some(&upload(one)?)),
            };
        }
    } else if let Some(body) = obj.get("json") {
        out = out.json(body);
    } else if let Some(body) = obj.get("body").and_then(Value::as_str) {
        let kind = obj.get("content_type").and_then(Value::as_str).unwrap_or("application/octet-stream");
        out = out.bytes(kind, decode_base64(body).ok_or("api_call: \"body\" precisa ser base64")?);
    }
    Ok(out)
}

/// A falha vai como resultado, e não como erro do protocolo: a linguagem lê o status e os campos.
fn fault(fault: ApiFault) -> Value {
    let fields: Vec<Value> = fault.fields.iter().map(|(field, message)| json!({ "field": field, "message": message })).collect();
    // O erro vai numa mensagem só: de um corpo enorme (uma página de um proxy), basta o começo.
    let body = &fault.body[..part_size(&fault.body)];
    json!({ "fault": { "status": fault.status, "message": fault.message, "fields": fields, "body": body } })
}

fn answer(ui: &mut Ui, reply: HttpResponse, bytes: bool) -> Value {
    let headers: Map<String, Value> = reply.headers.iter().map(|(k, v)| (k.to_ascii_lowercase(), Value::from(v.as_str()))).collect();
    let body = if bytes { encode_base64(&reply.body) } else { reply.text() };
    let now = ui.time();
    let (body, more) = ui.extension::<Remote>().replies.start(body, now);
    with_more(json!({ "status": reply.status, "headers": headers, "body": body }), more)
}

fn with_more(mut out: Value, more: Option<u64>) -> Value {
    if let Some(token) = more {
        out["more"] = token.into();
    }
    out
}

/// O pedaço seguinte de uma resposta: `{"body"}`, com o `more` enquanto houver outro.
pub(crate) fn part(ui: &mut Ui, obj: &Map<String, Value>) -> Result<Value, String> {
    if outside() {
        return Err("api_part: só o backend do app lê as respostas da API".into());
    }
    let token = obj.get("more").and_then(Value::as_u64).ok_or("api_part: falta o \"more\"")?;
    let now = ui.time();
    let (body, more) = ui.extension::<Remote>().replies.next(token, now).ok_or("api_part: esta resposta já foi lida ou ficou parada tempo demais")?;
    Ok(with_more(json!({ "body": body }), more))
}

/// Chama uma rota pelo `HttpClient` `target`. Com `wait`, a resposta sai quando a API responde:
/// `{"status", "headers", "body"}` (o `body` em base64 se `bytes`), `{"file"}` (com `save_to`) ou
/// `{"fault"}`. Uma resposta grande traz só o começo do `body` e o número `more`: o resto vem com
/// `api_part`. Com `socket` ou `events`, liga aquele componente na rota.
pub(crate) fn call(ui: &mut Ui, obj: &Map<String, Value>) -> Result<Value, String> {
    if outside() {
        return Err("api_call: só o backend do app chama a API com a credencial dele".into());
    }
    let http = target(ui, obj)?;
    let call = build(obj)?;
    let linked = |done: Result<(), ApiFault>| Ok(done.map_or_else(fault, |()| json!({})));
    if let Some(socket) = optional_target(ui, obj.get("socket"))? {
        return linked(call.connect(ui, http, socket, obj.get("key_header").and_then(Value::as_str)));
    }
    if let Some(events) = optional_target(ui, obj.get("events"))? {
        return linked(call.listen(ui, http, events));
    }
    // O dono é o form principal: com o `HttpClient` liberado no meio, a resposta ainda sai (o
    // backend está esperando por ela).
    let owner = ui.main_form().unwrap_or(http);
    let Some(id) = defer_reply(ui) else { return Err("api_call: falta o id do comando (a resposta vem depois)".into()) };
    if let Some(file) = obj.get("save_to").and_then(Value::as_str) {
        call.save(ui, http, file.into()).then(ui, owner, move |ui, done| {
            send_reply(ui, id, Ok(done.map_or_else(fault, |file| json!({ "file": file.display().to_string() }))));
        });
    } else {
        let bytes = obj.get("bytes").and_then(Value::as_bool) == Some(true);
        call.raw(ui, http).then(ui, owner, move |ui, done| {
            let reply = match done {
                Ok(reply) => answer(ui, reply, bytes),
                Err(refused) => fault(refused),
            };
            send_reply(ui, id, Ok(reply));
        });
    }
    Ok(Value::Null)
}

/// Põe (ou tira, sem `value` nem `user`) a credencial em todos os pedidos do `HttpClient`.
pub(crate) fn credential(ui: &mut Ui, obj: &Map<String, Value>) -> Result<Value, String> {
    if outside() {
        return Err("api_credential: só o backend do app muda a credencial dele".into());
    }
    let http = target(ui, obj)?;
    let text = |name: &str| obj.get(name).and_then(Value::as_str);
    let value = match text("user") {
        Some(user) => Some(api_client::basic(user, text("password").unwrap_or_default())),
        None => text("value").map(str::to_string),
    };
    api_client::set_header(ui, http, text("header").unwrap_or("Authorization"), value);
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_big_reply_comes_back_whole_in_parts_that_fit() {
        // O que o JSON mais aumenta, e letras de vários bytes no corte.
        for text in ["x".repeat(PART), "x".repeat(PART + 1), "\u{1}\"\\\n\u{8}ç漢😀".repeat(90_000), String::new()] {
            let mut replies = Replies::default();
            let (mut whole, mut more) = replies.start(text.clone(), 0.0);
            let fits = |part: &str| assert!(Value::from(part).to_string().len() <= PART + 2);
            fits(&whole);
            while let Some(token) = more {
                let (part, next) = replies.next(token, 1.0).unwrap();
                assert!(!part.is_empty());
                fits(&part);
                whole += &part;
                more = next;
            }
            assert!(whole == text);
            assert!(replies.open.is_empty(), "a última parte libera a resposta");
        }
    }

    #[test]
    fn a_reply_nobody_reads_leaves_the_memory() {
        let mut replies = Replies::default();
        let token = replies.start("x".repeat(2 * PART), 0.0).1.unwrap();
        replies.start("y".repeat(2 * PART), ABANDONED + 1.0);
        assert_eq!(replies.open.len(), 1);
        assert!(replies.next(token, ABANDONED + 1.0).is_none());
    }
}
