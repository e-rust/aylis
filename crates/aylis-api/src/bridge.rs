//! Os handlers da API em outra linguagem: o servidor roda aqui (o `aylis-host`, ou o programa
//! publicado) e o código, no processo do backend. Cada chamada vai com um número, sem passar pela
//! thread dos componentes, e a thread do pedido espera a resposta. Enquanto espera, ela atende o que o
//! handler pede: o banco (com a transação aberta nela), os tokens, o conteúdo de um arquivo enviado,
//! as conexões abertas.
//!
//! Daqui para o backend:
//!
//! ```text
//! {"event": "api", "api": 7, "call": "route", "handler": "dmClientes.obter", "request": {...}, "context": {...}}
//! {"event": "api_answer", "api": 7, "result": ...}      ou "error": {"status", "message", ...}
//! ```
//!
//! E do backend para cá, de qualquer thread dele:
//!
//! ```text
//! {"cmd": "api_ask", "api": 7, "op": "query", "sql": "...", "params": {...}}     (espera a resposta)
//! {"cmd": "api_tell", "api": 7, "op": "send", "message": {...}}                  (não espera)
//! {"cmd": "api_reply", "api": 7, "status": 200, "json": ...}                     ou "error"
//! ```

use std::collections::HashMap;
use std::io::Read;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use aylis_core::Ui;
use aylis_core::image::{decode_base64, encode_base64};
use aylis_db::{Db, DbRow, ToDb};
use serde_json::{Map, Value, json};

use crate::components::{AuthFn, ChangeFn, Registry, RouteFn, TaskFn};
use crate::live::{Hub, Live};
use crate::{ApiChange, ApiContext, ApiCredentials, ApiError, ApiMessage, ApiRequest, ApiResponse, ApiSocket, ApiUser};

/// Quanto o código pode ficar calado numa chamada antes de o pedido desistir dele.
const SILENCE: Duration = Duration::from_secs(600);
/// O pedaço de um arquivo ou do corpo em cada mensagem (antes do base64).
const PIECE: usize = 512 * 1024;

type Output = Box<dyn Fn(&Value) + Send + Sync>;

/// A ligação das rotas com o código em outro processo. Copiar dá a mesma ligação.
#[derive(Clone)]
pub struct ApiBridge(Arc<Inner>);

struct Inner {
    send: Output,
    hub: Arc<Hub>,
    calls: Mutex<HashMap<u64, Sender<Value>>>,
    next: AtomicU64,
    closed: AtomicBool,
}

/// O que fez uma espera terminar.
enum Ended {
    Reply(Value),
    Commit,
    Rollback,
    /// O `renew_session` releu o usuário.
    Checked(Result<ApiUser, ApiError>),
}

/// Uma chamada em andamento.
struct Call<'a> {
    id: u64,
    bridge: &'a Inner,
    asks: Receiver<Value>,
    ctx: &'a ApiContext,
    request: Option<&'a ApiRequest>,
    socket: Option<&'a ApiSocket>,
    locks: Mutex<Vec<crate::ApiLock>>,
    body: Mutex<Option<Box<dyn Read + Send>>>,
}

/// A transação aberta: o nome do banco e a conexão dela.
type Open<'a> = Option<(&'a str, &'a Db)>;

impl ApiBridge {
    /// Liga as rotas, as tarefas e a autenticação deste `Ui` ao backend: o que o código não
    /// registrou aqui é pedido a ele por `send`, que pode ser chamado de qualquer thread.
    pub fn attach(ui: &mut Ui, send: impl Fn(&Value) + Send + Sync + 'static) -> Self {
        let registry = ui.extension::<Registry>();
        let bridge = Self(Arc::new(Inner { send: Box::new(send), hub: registry.hub.clone(), calls: Mutex::default(), next: AtomicU64::new(1), closed: AtomicBool::new(false) }));
        registry.bridge = Some(bridge.clone());
        bridge
    }

    /// Uma mensagem do backend: `true` se era das rotas (já tratada). Quem lê o backend chama aqui
    /// antes de levar a mensagem à thread dos componentes.
    pub fn receive(&self, message: &Value) -> bool {
        let inner = &self.0;
        match message["cmd"].as_str() {
            Some("api_ask" | "api_tell" | "api_reply") => {}
            // Fora de um pedido (um evento, o `on_create`).
            Some("api_send") => {
                let to = if let Some(user) = message["user"].as_str() { inner.hub.user(user) } else { inner.hub.group(message["group"].as_str().unwrap_or_default()) };
                match message.get("message") {
                    Some(m) => drop(to.send(read_message(m))),
                    None => to.close(),
                }
                return true;
            }
            Some("api_clear_cache") => {
                inner.hub.clear_cache(message["name"].as_str().unwrap_or_default());
                return true;
            }
            _ => return false,
        }
        let id = message["api"].as_u64().unwrap_or_default();
        let waiting = inner.calls().get(&id).is_some_and(|c| c.send(message.clone()).is_ok());
        if !waiting && message["cmd"] == "api_ask" {
            inner.answer(id, Err(ApiError::internal("o pedido já acabou: use o contexto só dentro da função")));
        }
        true
    }

    /// O backend terminou: quem espera por ele recebe um 503.
    pub fn close(&self) {
        self.0.closed.store(true, Relaxed);
        self.0.calls().clear();
    }

    pub(crate) fn route(&self, handler: &str) -> RouteFn {
        let (inner, handler) = (self.0.clone(), handler.to_string());
        Arc::new(move |request, ctx| response(inner.call("route", &handler, Some(request), ctx, None, None, Value::Null)?))
    }

    pub(crate) fn live(&self, handler: &str, socket: bool) -> Live {
        let on = |call: &'static str, suffix: &str| {
            let (inner, handler) = (self.0.clone(), format!("{handler}{suffix}"));
            move |request: &ApiRequest, socket: &ApiSocket, ctx: &ApiContext| inner.call(call, &handler, Some(request), ctx, Some(socket), None, Value::Null).map(drop)
        };
        if !socket {
            return Live::events(on("open", ""));
        }
        let (inner, name) = (self.0.clone(), format!("{handler}{}", crate::model::MESSAGE_SUFFIX));
        let message = move |request: &ApiRequest, message: ApiMessage, socket: &ApiSocket, ctx: &ApiContext| {
            let content = if message.is_binary() { json!({ "base64": encode_base64(message.as_bytes()) }) } else { json!({ "text": message.as_text()? }) };
            inner.call("message", &name, Some(request), ctx, Some(socket), None, json!({ "message": content })).map(drop)
        };
        Live::socket(on("open", ""), message, on("close", crate::model::CLOSE_SUFFIX))
    }

    pub(crate) fn auth(&self, handler: &str) -> AuthFn {
        let (inner, handler) = (self.0.clone(), handler.to_string());
        Arc::new(move |credentials, ctx| {
            let credentials = match credentials {
                ApiCredentials::Token(user) => json!({ "kind": "token", "user": user }),
                ApiCredentials::OpenId { provider, user } => json!({ "kind": "openid", "provider": provider, "user": user }),
                ApiCredentials::ApiKey(key) => json!({ "kind": "api_key", "key": key }),
                ApiCredentials::Basic { user, password } => json!({ "kind": "basic", "name": user, "password": password }),
                ApiCredentials::Custom => json!({ "kind": "custom" }),
            };
            let reply = inner.call("auth", &handler, None, ctx, None, None, json!({ "credentials": credentials }))?;
            user(&reply["user"])
        })
    }

    pub(crate) fn task(&self, handler: &str) -> TaskFn {
        let (inner, handler) = (self.0.clone(), handler.to_string());
        Arc::new(move |ctx| inner.call("task", &handler, None, ctx, None, None, Value::Null).map(drop))
    }

    pub(crate) fn change(&self, handler: &str) -> ChangeFn {
        let (inner, handler) = (self.0.clone(), handler.to_string());
        Arc::new(move |change: &mut ApiChange, db, ctx| {
            let sent = json!({ "change": { "table": change.table, "kind": change.kind.name(), "key": change.key, "old": change.old, "new": change.new } });
            let mut reply = inner.call("table", &handler, None, ctx, None, Some(db), sent)?;
            if let Some(Value::Object(new)) = reply.get_mut("new").map(Value::take) {
                change.new = new;
            }
            Ok(())
        })
    }
}

impl Inner {
    fn calls(&self) -> MutexGuard<'_, HashMap<u64, Sender<Value>>> {
        self.calls.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn answer(&self, id: u64, result: Result<Value, ApiError>) {
        (self.send)(&match result {
            Ok(value) => json!({ "event": "api_answer", "api": id, "result": value }),
            Err(e) => json!({ "event": "api_answer", "api": id, "error": error_to_json(&e) }),
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn call(&self, call: &str, handler: &str, request: Option<&ApiRequest>, ctx: &ApiContext, socket: Option<&ApiSocket>, db: Option<&Db>, extra: Value) -> Result<Value, ApiError> {
        let id = self.next.fetch_add(1, Relaxed);
        let (sender, asks) = mpsc::channel();
        self.calls().insert(id, sender);
        let gone = Gone(self, id);
        if self.closed.load(Relaxed) {
            return Err(ApiError::unavailable("o programa com o código das rotas terminou"));
        }
        let mut message = json!({ "event": "api", "api": id, "call": call, "handler": handler, "context": context(ctx) });
        if let Some(request) = request {
            message["request"] = request_to_json(request);
        }
        if let Some(socket) = socket {
            message["socket"] = json!({ "id": socket.id(), "groups": socket.groups() });
        }
        if let Value::Object(extra) = extra {
            extra.into_iter().for_each(|(k, v)| message[k] = v);
        }
        (self.send)(&message);
        let call = Call { id, bridge: self, asks, ctx, request, socket, locks: Mutex::default(), body: Mutex::default() };
        let ended = call.serve(db.map(|db| ("", db)))?;
        drop(gone);
        match ended {
            Ended::Reply(reply) => match reply.get("error").filter(|e| !e.is_null()) {
                Some(e) => Err(read_error(e)),
                None => Ok(reply),
            },
            _ => Err(ApiError::internal("o código confirmou uma transação que não estava aberta")),
        }
    }
}

/// Tira a chamada da lista, mesmo num erro.
struct Gone<'a>(&'a Inner, u64);

impl Drop for Gone<'_> {
    fn drop(&mut self) {
        self.0.calls().remove(&self.1);
    }
}

impl Call<'_> {
    fn answer(&self, ask: &Value, result: Result<Value, ApiError>) {
        if ask["cmd"] == "api_ask" {
            self.bridge.answer(self.id, result);
        } else if let Err(e) = result {
            aylis_core::stderr_line!("API: {}", if e.detail.is_empty() { e.message } else { e.detail });
        }
    }

    /// Atende o código até ele responder, ou até o fim da transação em que esta espera está.
    fn serve(&self, open: Open<'_>) -> Result<Ended, ApiError> {
        loop {
            let ask = match self.asks.recv_timeout(SILENCE) {
                Ok(ask) => ask,
                Err(mpsc::RecvTimeoutError::Timeout) => return Err(ApiError::unavailable("o código não respondeu a tempo")),
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(ApiError::unavailable("o programa com o código das rotas terminou")),
            };
            if ask["cmd"] == "api_reply" {
                return Ok(Ended::Reply(ask));
            }
            match ask["op"].as_str().unwrap_or_default() {
                "begin" => {
                    if let Some(reply) = self.transaction(&ask, open) {
                        return Ok(reply);
                    }
                }
                "commit" if open.is_some() => return Ok(Ended::Commit),
                "rollback" if open.is_some() => return Ok(Ended::Rollback),
                "renew_session" => {
                    if let Some(reply) = self.renew(&ask, open) {
                        return Ok(reply);
                    }
                }
                "checked" => return Ok(Ended::Checked(match ask.get("error").filter(|e| !e.is_null()) {
                    Some(e) => Err(read_error(e)),
                    None => user(&ask["user"]),
                })),
                _ => self.answer(&ask, self.run(&ask, open)),
            }
        }
    }

    /// Uma transação: quem pede o banco dentro dela usa a mesma conexão. `Some`: o código respondeu
    /// sem terminar a transação, que foi desfeita.
    fn transaction(&self, ask: &Value, open: Open<'_>) -> Option<Ended> {
        let name = text(ask, "db");
        let (mut reply, mut undone) = (None, false);
        let result = self.with_db(name, open, |db| {
            db.transaction(|db| {
                self.answer(ask, Ok(Value::Null));
                match self.serve(Some((name, db)))? {
                    Ended::Commit => Ok(()),
                    Ended::Rollback => {
                        undone = true;
                        Err(ApiError::new(500, ""))
                    }
                    other => {
                        reply = Some(other);
                        Err(ApiError::new(500, ""))
                    }
                }
            })
        });
        if reply.is_none() {
            // A resposta do `commit` (que pode falhar) ou do `rollback`.
            self.bridge.answer(self.id, if undone { Ok(Value::Null) } else { result.map(|()| Value::Null) });
        }
        reply
    }

    /// Troca o token de renovação; no meio, o código relê o usuário.
    fn renew(&self, ask: &Value, open: Open<'_>) -> Option<Ended> {
        let mut reply = None;
        let result = self.ctx.renew_session(text(ask, "token"), |user| {
            self.bridge.answer(self.id, Ok(json!({ "check": user })));
            match self.serve(open)? {
                Ended::Checked(result) => result,
                other => {
                    reply = Some(other);
                    Err(ApiError::internal("a função respondeu sem conferir o usuário da sessão"))
                }
            }
        });
        if reply.is_none() {
            self.answer(ask, result.map(|t| json!(t)));
        }
        reply
    }

    fn with_db<T>(&self, name: &str, open: Open<'_>, job: impl FnOnce(&Db) -> Result<T, ApiError>) -> Result<T, ApiError> {
        match open {
            Some((of, db)) if of == name => job(db),
            _ if name.is_empty() => job(&self.ctx.db()?),
            _ => job(&self.ctx.db_named(name)?),
        }
    }

    fn run(&self, ask: &Value, open: Open<'_>) -> Result<Value, ApiError> {
        let ctx = self.ctx;
        Ok(match text(ask, "op") {
            "query" => self.with_db(text(ask, "db"), open, |db| Ok(rows(db.query(text(ask, "sql"), &params(&ask["params"]))?)))?,
            "execute" => self.with_db(text(ask, "db"), open, |db| Ok(json!(db.execute(text(ask, "sql"), &params(&ask["params"]))?)))?,
            "file" => self.file(ask)?,
            "save_file" => {
                std::fs::write(text(ask, "path"), &self.sent_file(ask)?.bytes)?;
                Value::Null
            }
            "body" => {
                let bytes = ctx.body();
                piece(bytes, ask)
            }
            "read" => {
                let mut body = self.body.lock().unwrap_or_else(|e| e.into_inner());
                if body.is_none() {
                    *body = Some(ctx.reader()?);
                }
                let mut bytes = Vec::new();
                if let Some(reader) = body.as_mut() {
                    reader.take(PIECE as u64).read_to_end(&mut bytes)?;
                }
                json!({ "base64": encode_base64(&bytes), "more": !bytes.is_empty() })
            }
            "save_body" => json!(std::io::copy(&mut ctx.reader()?, &mut std::fs::File::create(text(ask, "path"))?)?),
            "issue_token" => json!(ctx.issue_token(&user(&ask["user"])?)?),
            "open_session" => json!(ctx.open_session(&user(&ask["user"])?)?),
            "close_session" => {
                ctx.close_session()?;
                Value::Null
            }
            "lock" => {
                let lock = ctx.lock(text(ask, "name"))?;
                self.locks.lock().unwrap_or_else(|e| e.into_inner()).push(lock);
                Value::Null
            }
            "clear_cache" => {
                ctx.clear_cache(text(ask, "name"));
                Value::Null
            }
            "metrics" => json!(ctx.metrics()),
            "hash_password" => json!(crate::hash_password(text(ask, "password"))?),
            "verify_password" => json!(crate::verify_password(text(ask, "password"), ask["hash"].as_str())),
            "new_key" => json!(crate::new_key()?),
            "key_mark" => json!(crate::key_mark(text(ask, "key"))),
            "sockets" => {
                let to = if let Some(user) = ask["user"].as_str() { ctx.user_sockets(user) } else { ctx.sockets(text(ask, "group")) };
                match ask.get("message").filter(|m| !m.is_null()) {
                    Some(m) => json!(to.send(read_message(m))),
                    None if ask["close"] == true => {
                        to.close();
                        Value::Null
                    }
                    None => json!(to.count()),
                }
            }
            op @ ("send" | "join" | "leave" | "close") => {
                let socket = self.socket.ok_or_else(|| ApiError::internal(format!("{op}: a rota não fica aberta")))?;
                match op {
                    "send" => return Ok(json!(socket.send(read_message(&ask["message"])))),
                    "join" => socket.join(text(ask, "group")),
                    "leave" => socket.leave(text(ask, "group")),
                    _ => socket.close(),
                }
                Value::Null
            }
            other => return Err(ApiError::internal(format!("pedido desconhecido da rota: {other:?}"))),
        })
    }

    fn sent_file(&self, ask: &Value) -> Result<&crate::ApiFile, ApiError> {
        let index = ask["index"].as_u64().unwrap_or_default() as usize;
        self.request.and_then(|r| r.files.get(text(ask, "name"))?.get(index)).ok_or_else(|| ApiError::internal(format!("o pedido não trouxe o arquivo {:?}", text(ask, "name"))))
    }

    fn file(&self, ask: &Value) -> Result<Value, ApiError> {
        Ok(piece(&self.sent_file(ask)?.bytes, ask))
    }
}

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or_default()
}

/// O pedaço que começa no `offset`, e se há mais.
fn piece(bytes: &[u8], ask: &Value) -> Value {
    let from = (ask["offset"].as_u64().unwrap_or_default() as usize).min(bytes.len());
    let to = (from + PIECE).min(bytes.len());
    json!({ "base64": encode_base64(&bytes[from..to]), "more": to < bytes.len() })
}

fn params(value: &Value) -> Vec<(&str, &dyn ToDb)> {
    value.as_object().into_iter().flatten().map(|(name, v)| (name.as_str(), v as &dyn ToDb)).collect()
}

/// As linhas como listas, com os nomes das colunas uma vez só e na ordem delas.
fn rows(rows: Vec<DbRow>) -> Value {
    let columns = rows.first().map(|r| r.columns().to_vec()).unwrap_or_default();
    let rows: Vec<Value> = rows.iter().map(|r| r.values().iter().map(aylis_db::value_to_json).collect()).collect();
    json!({ "columns": columns, "rows": rows })
}

fn context(ctx: &ApiContext) -> Value {
    let headers: Map<String, Value> = ctx.headers.iter().map(|(n, v)| (n.clone(), v.as_str().into())).collect();
    json!({
        "method": ctx.method(), "path": ctx.path(), "route": ctx.route(), "query": ctx.query(), "headers": headers,
        "remote": ctx.remote(), "request_id": ctx.request_id(), "user": ctx.user,
    })
}

fn request_to_json(request: &ApiRequest) -> Value {
    let mut values = request.values.clone();
    for (name, files) in &request.files {
        let list: Vec<Value> = files.iter().map(|f| json!({ "name": f.name, "content_type": f.content_type, "size": f.bytes.len() })).collect();
        values.insert(name.clone(), Value::Array(list));
    }
    Value::Object(values)
}

fn user(value: &Value) -> Result<ApiUser, ApiError> {
    let id = match &value["id"] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => return Err(ApiError::internal("a função não disse o id do usuário")),
    };
    let permissions = value["permissions"].as_array().into_iter().flatten().filter_map(|p| p.as_str().map(str::to_string)).collect();
    Ok(ApiUser { id, permissions, claims: value["claims"].as_object().cloned().unwrap_or_default() })
}

fn read_message(value: &Value) -> ApiMessage {
    let mut message = match (value["text"].as_str(), value["base64"].as_str()) {
        (Some(text), _) => ApiMessage::text(text),
        (_, Some(data)) => ApiMessage::bytes(decode_base64(data).unwrap_or_default()),
        _ => ApiMessage::json(&value["json"]),
    };
    for (key, put) in [("event", ApiMessage::with_event as fn(ApiMessage, &str) -> ApiMessage), ("id", |m, id| m.with_id(id))] {
        if let Some(text) = value[key].as_str().filter(|t| !t.is_empty()) {
            message = put(message, text);
        }
    }
    message
}

fn error_to_json(e: &ApiError) -> Value {
    json!({ "status": e.status, "message": e.message, "fields": e.fields, "detail": e.detail, "retry_after": e.retry_after })
}

fn read_error(value: &Value) -> ApiError {
    let status = value["status"].as_u64().and_then(|s| u16::try_from(s).ok()).filter(|s| (400..600).contains(s)).unwrap_or(500);
    let detail = text(value, "detail");
    if status == 500 && text(value, "message").is_empty() {
        return ApiError::internal(detail);
    }
    let fields = value["fields"].as_array().into_iter().flatten().filter_map(|f| Some((f[0].as_str()?.to_string(), f[1].as_str()?.to_string()))).collect();
    ApiError { status, message: text(value, "message").into(), fields, detail: detail.into(), retry_after: value["retry_after"].as_u64().and_then(|s| u32::try_from(s).ok()) }
}

/// A resposta de uma rota.
fn response(reply: Value) -> Result<ApiResponse, ApiError> {
    let kind = text(&reply, "content_type");
    let typed = |other: &str| if kind.is_empty() { other.to_string() } else { kind.to_string() };
    let mut out = if let Some(json) = reply.get("json") {
        ApiResponse::json(json)
    } else if let Some(body) = reply["text"].as_str() {
        ApiResponse::bytes(&typed("text/plain; charset=utf-8"), body.as_bytes().to_vec())
    } else if let Some(data) = reply["base64"].as_str() {
        let bytes = decode_base64(data).ok_or_else(|| ApiError::internal("a resposta da função não está em base64"))?;
        ApiResponse::bytes(&typed("application/octet-stream"), bytes)
    } else if let Some(path) = reply["file"].as_str() {
        if kind.is_empty() { ApiResponse::file(path)? } else { ApiResponse::seekable(kind, std::fs::File::open(path)?)? }
    } else {
        ApiResponse::no_content()
    };
    if let Some(name) = reply["download"].as_str() {
        out = out.with_download(name);
    }
    if let Some(status) = reply["status"].as_u64().and_then(|s| u16::try_from(s).ok()).filter(|s| (100..600).contains(s)) {
        out = out.with_status(status);
    }
    for (name, value) in reply["headers"].as_object().into_iter().flatten() {
        if let Some(value) = value.as_str() {
            out = out.with_header(name, value);
        }
    }
    Ok(out)
}
