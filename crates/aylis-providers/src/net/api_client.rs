//! O que o cliente gerado de uma API usa (o `generated/clients` do projeto): monta o pedido de cada
//! rota, manda pelo [`HttpClient`] do form e lê a resposta no tipo dela.
//!
//! ```ignore
//! let api = clients::Loja::new(self.httpApi.id);
//! api.pedidos().obter(ui, ObterRequest { id: 7 }).then(ui, self.form.id, |ui, pedido| match pedido {
//!     Ok(pedido) => ...,
//!     Err(erro) => { show_message(ui, &erro.message); },
//! });
//! ```

use std::fmt::Display;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::task::{Context, Poll};

use aylis_core::providers::{HttpRequest, HttpResponse};
use aylis_core::{ComponentId, PropValue, Ui};
use serde_json::{Map, Value};

use super::{HttpClient, HttpError, HttpErrorKind, HttpHeader, percent_encode};

/// Para o código gerado: o app não precisa do `serde` no `Cargo.toml`.
pub use serde;
pub use serde_json;

/// Por que um pedido não deu certo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ApiFault {
    /// O tipo da falha: a rede, o prazo, o certificado, o status...
    pub kind: HttpErrorKind,
    /// O status da resposta; 0: a API não respondeu (a rede, o endereço, o prazo).
    pub status: u16,
    /// O texto para o usuário: o que a API disse ou a falha da rede.
    pub message: String,
    /// Os campos recusados, com o motivo de cada um.
    pub fields: Vec<(String, String)>,
    /// O corpo da resposta, como veio.
    pub body: String,
}

impl ApiFault {
    fn transport(message: String) -> Self {
        Self { kind: HttpErrorKind::Invalid, message, ..Default::default() }
    }

    fn unanswered(error: HttpError) -> Self {
        Self { kind: error.kind, message: error.message, ..Default::default() }
    }

    fn of(reply: &HttpResponse) -> Self {
        let body = reply.text();
        let problem: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        let title = ["title", "message", "detail"].iter().find_map(|k| problem[*k].as_str()).filter(|t| !t.trim().is_empty());
        let fields: Vec<(String, String)> = problem["errors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| Some((e["field"].as_str().unwrap_or_default().to_string(), e["message"].as_str()?.to_string())))
            .collect();
        let mut message = title.map_or_else(|| format!("HTTP {}", reply.status), str::to_string);
        for (field, why) in &fields {
            message.push_str(&if field.is_empty() { format!("\n{why}") } else { format!("\n{field}: {why}") });
        }
        Self { kind: HttpErrorKind::Status, status: reply.status, message, fields, body }
    }

    /// Falta entrar, ou o token venceu.
    pub fn is_unauthorized(&self) -> bool {
        self.status == 401
    }

    /// A API não respondeu.
    pub fn is_offline(&self) -> bool {
        self.status == 0
    }
}

impl Display for ApiFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ApiFault {}

impl From<ApiFault> for String {
    fn from(fault: ApiFault) -> String {
        fault.message
    }
}

/// Um arquivo para o campo de um formulário.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct ApiUpload {
    /// O nome que a API recebe, sem a pasta.
    pub name: String,
    /// Vazio: o da extensão do nome.
    pub content_type: String,
    pub bytes: Vec<u8>,
}

impl ApiUpload {
    pub fn new(name: impl Into<String>, bytes: impl Into<Vec<u8>>) -> Self {
        Self { name: name.into(), content_type: String::new(), bytes: bytes.into() }
    }

    /// Lê um arquivo deste computador. No navegador não há disco: use os bytes de quem escolheu o
    /// arquivo.
    pub fn read(path: impl AsRef<std::path::Path>) -> std::io::Result<Self> {
        let path = path.as_ref();
        Ok(Self::new(path.file_name().unwrap_or_default().to_string_lossy(), std::fs::read(path)?))
    }

    fn kind(&self) -> &str {
        if !self.content_type.is_empty() && !self.content_type.contains(['\r', '\n']) {
            return &self.content_type;
        }
        match self.name.rsplit_once('.').map_or("", |(_, e)| e).to_ascii_lowercase().as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "webp" => "image/webp",
            "svg" => "image/svg+xml",
            "pdf" => "application/pdf",
            "txt" | "log" => "text/plain; charset=utf-8",
            "csv" => "text/csv; charset=utf-8",
            "json" => "application/json",
            "xml" => "application/xml",
            "zip" => "application/zip",
            "mp4" => "video/mp4",
            "mp3" => "audio/mpeg",
            _ => "application/octet-stream",
        }
    }
}

impl std::fmt::Debug for ApiUpload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ApiUpload({:?}, {} bytes)", self.name, self.bytes.len())
    }
}

/// O corpo de um formulário (`multipart/form-data`): o `Content-Type` e os bytes.
fn form_body(fields: Map<String, Value>, files: Vec<(String, ApiUpload)>) -> (String, Vec<u8>) {
    let escape = |s: &str| s.replace('"', "%22").replace('\r', "%0D").replace('\n', "%0A");
    let head = |name: &str| format!("Content-Disposition: form-data; name=\"{}\"", escape(name));
    let mut parts: Vec<(String, Vec<u8>)> = Vec::new();
    for (name, value) in fields {
        let texts = match &value {
            // O costume é repetir o nome; uma lista que não é de textos vai no JSON dela, com os tipos.
            Value::Array(list) if !list.is_empty() && list.iter().all(|v| v.as_str().is_some_and(|s| !s.starts_with('['))) => list.iter().filter_map(Value::as_str).map(str::to_string).collect(),
            Value::String(text) => vec![text.clone()],
            other => vec![other.to_string()],
        };
        parts.extend(texts.into_iter().map(|t| (format!("{}\r\n\r\n", head(&name)), t.into_bytes())));
    }
    for (name, file) in files {
        parts.push((format!("{}; filename=\"{}\"\r\nContent-Type: {}\r\n\r\n", head(&name), escape(&file.name), file.kind()), file.bytes));
    }
    // Uma marca que nenhum conteúdo tem.
    let mark = (0u64..).map(|n| format!("aylis-form-{n:08}")).find(|m| !parts.iter().any(|(_, bytes)| bytes.windows(m.len()).any(|w| w == m.as_bytes()))).unwrap_or_default();
    let mut out = Vec::with_capacity(parts.iter().map(|(h, b)| h.len() + b.len() + mark.len() + 8).sum::<usize>() + mark.len() + 8);
    for (head, bytes) in parts {
        out.extend_from_slice(format!("--{mark}\r\n{head}").as_bytes());
        out.extend_from_slice(&bytes);
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(format!("--{mark}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={mark}"), out)
}

type Pending<T> = Pin<Box<dyn Future<Output = Result<T, ApiFault>>>>;

/// Um pedido já mandado. Receba a resposta na tela com o [`then`](Self::then), ou espere-o (`await`)
/// dentro de um `ui.spawn_local`.
#[must_use = "a resposta se perde: use o then(...) ou o await"]
pub struct ApiCall<T>(Pending<T>);

impl<T: 'static> ApiCall<T> {
    /// Roda `done` na thread da tela com a resposta. Se o dono (o form) fechar antes, não roda.
    pub fn then(self, ui: &mut Ui, owner: ComponentId, done: impl FnOnce(&mut Ui, Result<T, ApiFault>) + 'static) {
        ui.spawn_local(owner, self, done);
    }
}

impl<T> Future for ApiCall<T> {
    type Output = Result<T, ApiFault>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        self.0.as_mut().poll(cx)
    }
}

/// O pedido de uma rota, montado pelo código gerado.
pub struct ApiCallBuilder {
    method: String,
    path: String,
    query: String,
    headers: Vec<(String, String)>,
    fields: Map<String, Value>,
    body: Option<(String, Vec<u8>)>,
    /// O corpo é um formulário, com estes arquivos e os `fields`.
    files: Option<Vec<(String, ApiUpload)>>,
    fault: Option<ApiFault>,
}

impl ApiCallBuilder {
    /// `path` com os parâmetros entre chaves (`/api/pedidos/{id}`).
    pub fn new(method: &str, path: &str) -> Self {
        Self { method: method.to_string(), path: path.to_string(), query: String::new(), headers: Vec::new(), fields: Map::new(), body: None, files: None, fault: None }
    }

    /// Um pedaço do caminho.
    pub fn path(mut self, name: &str, value: impl Display) -> Self {
        let value = value.to_string();
        // Vazio, `.` e `..` mudariam a rota chamada.
        if matches!(value.as_str(), "" | "." | "..") {
            self.fault = Some(ApiFault::transport(format!("{name}: o valor não pode ser \"{value}\"")));
        }
        self.path = self.path.replace(&format!("{{{name}}}"), &percent_encode(&value));
        self
    }

    /// Um parâmetro do endereço; `None` não vai.
    pub fn query(mut self, name: &str, value: Option<impl Display>) -> Self {
        if let Some(v) = value {
            self.query.push(if self.query.is_empty() { '?' } else { '&' });
            self.query.push_str(&format!("{}={}", percent_encode(name), percent_encode(&v.to_string())));
        }
        self
    }

    /// Uma lista no endereço: o nome se repete em cada valor.
    pub fn query_list(mut self, name: &str, values: Option<&[impl Display]>) -> Self {
        for v in values.into_iter().flatten() {
            self = self.query(name, Some(v));
        }
        self
    }

    pub fn header(mut self, name: &str, value: Option<impl Display>) -> Self {
        if let Some(v) = value {
            self.headers.push((name.to_string(), v.to_string()));
        }
        self
    }

    /// Um campo do corpo em JSON; `None` não vai.
    pub fn field(mut self, name: &str, value: &impl serde::Serialize) -> Self {
        match serde_json::to_value(value) {
            Ok(Value::Null) => {}
            Ok(v) => {
                self.fields.insert(name.to_string(), v);
            }
            Err(e) => self.fault = Some(ApiFault::transport(format!("{name}: {e}"))),
        }
        self
    }

    /// O corpo inteiro em JSON.
    pub fn json(mut self, value: &impl serde::Serialize) -> Self {
        match serde_json::to_vec(value) {
            Ok(v) => self.body = Some(("application/json".into(), v)),
            Err(e) => self.fault = Some(ApiFault::transport(e.to_string())),
        }
        self
    }

    /// O corpo como está (um arquivo).
    pub fn bytes(mut self, content_type: &str, body: Vec<u8>) -> Self {
        self.body = Some((content_type.to_string(), body));
        self
    }

    /// O corpo é um formulário (`multipart/form-data`), e não JSON.
    pub fn form(mut self) -> Self {
        self.files.get_or_insert_default();
        self
    }

    /// Um arquivo do formulário; `None` não vai.
    pub fn file(mut self, name: &str, file: Option<&ApiUpload>) -> Self {
        let files = self.files.get_or_insert_default();
        files.extend(file.map(|f| (name.to_string(), f.clone())));
        self
    }

    /// Vários arquivos no mesmo campo.
    pub fn files(mut self, name: &str, files: &[ApiUpload]) -> Self {
        self.files.get_or_insert_default().extend(files.iter().map(|f| (name.to_string(), f.clone())));
        self
    }

    /// O endereço da rota, com os parâmetros.
    pub fn address(&self) -> String {
        format!("{}{}", self.path, self.query)
    }

    fn request(&mut self) -> HttpRequest {
        let mut request = HttpRequest::new(&self.method, self.address());
        for (name, value) in std::mem::take(&mut self.headers) {
            request.set_header(&name, value);
        }
        if let Some(files) = self.files.take() {
            self.body = Some(form_body(std::mem::take(&mut self.fields), files));
        }
        if self.body.is_none() && !self.fields.is_empty() {
            self.body = Some(("application/json".into(), Value::Object(std::mem::take(&mut self.fields)).to_string().into_bytes()));
        }
        if let Some((kind, body)) = self.body.take() {
            request.set_header("Content-Type", kind);
            request.body = body;
        }
        request
    }

    /// Manda, e lê a resposta que deu certo com `read`.
    fn send<T: 'static>(mut self, ui: &Ui, http: ComponentId, save_to: Option<PathBuf>, read: impl FnOnce(HttpResponse) -> Result<T, ApiFault> + 'static) -> ApiCall<T> {
        if let Some(fault) = self.fault.take() {
            return ApiCall(Box::pin(std::future::ready(Err(fault))));
        }
        let mut request = self.request();
        request.save_to = save_to;
        let sent = HttpClient::fetch(ui, http, request);
        ApiCall(Box::pin(async move {
            let reply = sent.await.map_err(ApiFault::unanswered)?;
            if reply.ok() { read(reply) } else { Err(ApiFault::of(&reply)) }
        }))
    }

    /// A resposta em JSON, no tipo da rota.
    pub fn reply<T: serde::de::DeserializeOwned + 'static>(self, ui: &Ui, http: ComponentId) -> ApiCall<T> {
        self.send(ui, http, None, |reply| {
            serde_json::from_slice(&reply.body).map_err(|e| ApiFault { kind: HttpErrorKind::Other, status: reply.status, message: format!("a resposta não tem o formato que a documentação da API diz: {e}"), body: reply.text(), ..Default::default() })
        })
    }

    /// Uma rota que só diz se deu certo.
    pub fn done(self, ui: &Ui, http: ComponentId) -> ApiCall<()> {
        self.send(ui, http, None, |_| Ok(()))
    }

    /// A resposta como veio: o status, os cabeçalhos e os bytes.
    pub fn raw(self, ui: &Ui, http: ComponentId) -> ApiCall<HttpResponse> {
        self.send(ui, http, None, Ok)
    }

    /// Grava a resposta em `file`, aos poucos, sem guardá-la na memória. O `max_response_size` do
    /// `HttpClient` também vale. No navegador, vai para os downloads, e de `file` vale só o nome.
    pub fn save(self, ui: &Ui, http: ComponentId, file: PathBuf) -> ApiCall<PathBuf> {
        self.send(ui, http, Some(file.clone()), move |reply| Ok(reply.file.unwrap_or(file)))
    }

    /// Liga o `WebSocketClient` `socket` nesta rota, com o endereço e a credencial do `HttpClient`
    /// `http`. `key_header`: o cabeçalho da chave de API, se a API aceita uma.
    pub fn connect(self, ui: &mut Ui, http: ComponentId, socket: ComponentId, key_header: Option<&str>) -> Result<(), ApiFault> {
        if let Some(fault) = self.fault {
            return Err(fault);
        }
        let client = ui.get::<HttpClient>(http).ok_or_else(|| ApiFault::transport("HttpClient: componente não encontrado".into()))?;
        let url = client.resolve(&self.address());
        let Some(url) = url.strip_prefix("http").filter(|rest| rest.starts_with("://") || rest.starts_with("s://")).map(|rest| format!("ws{rest}")) else {
            return Err(ApiFault::transport("o base_url do HttpClient precisa do endereço da API (https://...)".into()));
        };
        let (headers, insecure) = (super::parse_headers(&client.headers), client.allow_http);
        let mut own = Vec::new();
        // O navegador não manda cabeçalhos num WebSocket: a credencial vai no subprotocolo.
        let mut protocols = String::new();
        for (name, value) in headers {
            if cfg!(target_arch = "wasm32") {
                if let Some(token) = value.strip_prefix("Bearer ").filter(|_| name.eq_ignore_ascii_case("authorization")) {
                    protocols = format!("bearer;{token}");
                } else if key_header.is_some_and(|k| k.eq_ignore_ascii_case(&name)) {
                    protocols = format!("api-key;{}", percent_encode(&value));
                }
            } else {
                own.push(HttpHeader { name, value });
            }
        }
        let _ = ui.set_prop(socket, "active", false);
        let set = [("url", PropValue::from(url)), ("headers", PropValue::from(super::to_json(&own))), ("protocols", PropValue::from(protocols)), ("allow_insecure", PropValue::from(insecure))];
        for (name, value) in set {
            ui.set_prop(socket, name, value).map_err(|e| ApiFault::transport(e.to_string()))?;
        }
        ui.invoke(socket, "connect", &[]).map(|_| ()).map_err(|e| ApiFault::transport(e.to_string()))
    }

    /// Liga o `EventStreamClient` `events` nesta rota, com o endereço e a credencial do `HttpClient`
    /// `http` (relidos a cada reconexão).
    pub fn listen(self, ui: &mut Ui, http: ComponentId, events: ComponentId) -> Result<(), ApiFault> {
        if let Some(fault) = self.fault {
            return Err(fault);
        }
        let headers: Vec<HttpHeader> = self.headers.iter().map(|(name, value)| HttpHeader { name: name.clone(), value: value.clone() }).collect();
        let address = self.address();
        let _ = ui.set_prop(events, "active", false);
        // Outra rota, ou outros parâmetros: o último evento da anterior não vale nesta.
        if ui.get_prop(events, "url").is_ok_and(|old| old != PropValue::from(address.as_str())) {
            let _ = ui.set_prop(events, "last_event_id", "");
        }
        let set = [("http_client", PropValue::Component(Some(http))), ("url", PropValue::from(address)), ("headers", PropValue::from(super::to_json(&headers)))];
        for (name, value) in set {
            ui.set_prop(events, name, value).map_err(|e| ApiFault::transport(e.to_string()))?;
        }
        ui.invoke(events, "connect", &[]).map(|_| ()).map_err(|e| ApiFault::transport(e.to_string()))
    }
}

/// Põe (ou tira, com `None`) um cabeçalho de todos os pedidos do `HttpClient`: a credencial.
pub fn set_header(ui: &mut Ui, http: ComponentId, name: &str, value: Option<String>) {
    let Some(client) = ui.get_mut::<HttpClient>(http) else { return };
    let mut headers: Vec<HttpHeader> = super::parse_headers(&client.headers).into_iter().filter(|(k, _)| !k.eq_ignore_ascii_case(name)).map(|(name, value)| HttpHeader { name, value }).collect();
    headers.extend(value.map(|value| HttpHeader { name: name.to_string(), value }));
    client.headers = super::to_json(&headers);
}

/// O `Authorization` de um usuário com senha.
pub fn basic(user: &str, password: &str) -> String {
    format!("Basic {}", aylis_core::image::encode_base64(format!("{user}:{password}").as_bytes()))
}

/// Um campo que veio `null` sem a documentação dizer que podia: fica com o valor vazio, e não
/// derruba a resposta inteira.
pub fn or_default<'de, D: serde::Deserializer<'de>, T: serde::Deserialize<'de> + Default>(from: D) -> Result<T, D::Error> {
    Ok(<Option<T> as serde::Deserialize>::deserialize(from)?.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_request_of_a_route() {
        let mut call = ApiCallBuilder::new("POST", "/api/pedidos/{id}/itens")
            .path("id", "a/b c")
            .query("q", Some("x&y"))
            .query("no", None::<i64>)
            .query_list("tag", Some(&["1", "2"]))
            .header("X-Loja", Some(7))
            .field("nome", &"Ana")
            .field("vazio", &None::<String>);
        assert_eq!(call.address(), "/api/pedidos/a%2Fb%20c/itens?q=x%26y&tag=1&tag=2");
        let r = call.request();
        assert_eq!((r.method.as_str(), r.header_value("x-loja"), r.header_value("content-type")), ("POST", Some("7"), Some("application/json")));
        assert_eq!(String::from_utf8(r.body).unwrap(), r#"{"nome":"Ana"}"#);
        assert!(ApiCallBuilder::new("GET", "/a/{id}").path("id", "..").fault.is_some(), "outra rota");
    }

    #[test]
    fn a_form_with_files() {
        let pdf = ApiUpload::new("a\"b\r\n.pdf", b"aylis-form-00000000".to_vec());
        let mut call = ApiCallBuilder::new("POST", "/a").field("nome", &"Ana").field("tags", &["x", "y"]).field("ids", &[1, 2]).file("doc", Some(&pdf)).file("foto", None).files("mais", &[ApiUpload::new("b.txt", "oi")]).form();
        let r = call.request();
        assert_eq!(r.header_value("content-type"), Some("multipart/form-data; boundary=aylis-form-00000001"), "a marca não está no conteúdo");
        let text = String::from_utf8(r.body).unwrap();
        for part in ["name=\"nome\"\r\n\r\nAna\r\n", "name=\"tags\"\r\n\r\ny\r\n", "name=\"ids\"\r\n\r\n[1,2]\r\n", "name=\"doc\"; filename=\"a%22b%0D%0A.pdf\"\r\nContent-Type: application/pdf\r\n\r\naylis-form-00000000\r\n", "filename=\"b.txt\"\r\nContent-Type: text/plain"] {
            assert!(text.contains(part), "{part:?} em {text}");
        }
        assert!(!text.contains("foto") && text.ends_with("--aylis-form-00000001--\r\n"));
        assert!(ApiCallBuilder::new("POST", "/a").form().request().header_value("content-type").unwrap().starts_with("multipart/"), "sem nada escolhido, ainda é um formulário");
    }

    #[test]
    fn what_the_api_said_becomes_the_message() {
        let reply = |status, body: &str| ApiFault::of(&HttpResponse { status, body: body.as_bytes().to_vec(), ..Default::default() });
        let f = reply(400, r#"{"title": "Parâmetros inválidos", "errors": [{"field": "nome", "message": "é obrigatório"}]}"#);
        assert_eq!((f.message.as_str(), f.fields.len()), ("Parâmetros inválidos\nnome: é obrigatório", 1));
        assert_eq!(reply(502, "<html>").message, "HTTP 502");
    }

    #[test]
    fn the_credential_stays_in_the_http_client() {
        let mut ui = Ui::new();
        let http = ui.add_root(HttpClient { headers: r#"[{"name":"Accept","value":"*/*"}]"#.into(), ..Default::default() });
        set_header(&mut ui, http, "Authorization", Some("Bearer a".into()));
        set_header(&mut ui, http, "authorization", Some("Bearer b".into()));
        assert_eq!(super::super::parse_headers(&ui.get::<HttpClient>(http).unwrap().headers), [("Accept".to_string(), "*/*".to_string()), ("authorization".into(), "Bearer b".into())]);
        set_header(&mut ui, http, "Authorization", None);
        assert_eq!(super::super::parse_headers(&ui.get::<HttpClient>(http).unwrap().headers).len(), 1);
    }
}
