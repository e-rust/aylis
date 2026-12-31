//! Os clientes de rede do app: dois componentes não visuais, com propriedades, métodos e eventos
//! (valem no JSON, no Inspetor, nos roteiros e no MCP), e a biblioteca por provedor
//! (`aylis_core::providers`):
//!
//! - [`HttpClient`]: pedidos HTTP com método, cabeçalhos, corpo e JSON. O `request` (e o `get`,
//!   o `post_json`) devolve o número do pedido, e a resposta chega no `on_response` (ou o erro
//!   no `on_error`), na thread da tela. No Rust, [`HttpClient::fetch`] e [`http`] são `async`.
//! - [`events::EventStreamClient`]: os eventos que o servidor manda (SSE), com a mesma reconexão.
//! - [`WebSocketClient`]: uma conexão WebSocket com reconexão (espera crescente entre
//!   `reconnect_delay` e `reconnect_max_delay`), as mensagens no `on_message`/`on_binary`.
//!
//! Sem provedor ligado (`provider`), vale o do Aylis ([`AylisHttpProvider`],
//! [`AylisWebSocketProvider`]): o `ureq` e o `tungstenite` (com rustls, sem OpenSSL) no desktop
//! e no celular; o `fetch` e o `WebSocket` do próprio navegador na web.
//!
//! A segurança é a mesma nos dois: TLS verificado sempre (as raízes do Mozilla, embutidas; no
//! HTTP, as do sistema com o `system_roots` do projeto);
//! `http://`/`ws://` só para este computador, a menos que o app ligue `allow_http` /
//! `allow_insecure`; prazos; limite do tamanho da resposta e da mensagem; redirecionamentos
//! contados, sem descer de `https` para `http` e sem levar o `Authorization` para outro host.

// Com uma feature só, parte do módulo fica sem uso.
#![cfg_attr(not(all(feature = "http", feature = "websocket")), allow(dead_code, unused_imports))]

#[cfg(feature = "http")]
pub mod api_client;
mod error;
#[cfg(feature = "http")]
pub mod events;
#[cfg(all(feature = "http", not(target_arch = "wasm32")))]
mod native_http;
#[cfg(all(feature = "http", not(target_arch = "wasm32")))]
mod proxy;
#[cfg(all(feature = "http", not(target_arch = "wasm32")))]
mod resume;
#[cfg(all(feature = "websocket", not(target_arch = "wasm32")))]
mod native_ws;
#[cfg(all(any(feature = "http", feature = "websocket"), target_arch = "wasm32"))]
mod web;

use aylis_core::prop::PropKind;
pub use aylis_core::providers::HttpProxy;
pub use error::{HttpError, HttpErrorKind, HttpRequestQuery, percent_encode};
use aylis_core::providers::{HttpOnProgress, HttpProvider, HttpRequest, HttpResponse, Provided, WebSocketConnection, WebSocketEvent, WebSocketProvider, WebSocketRequest};
use aylis_core::tasks::CallbackFuture;
use aylis_core::{Component, ComponentId, EventArgs, EventCtx, EventValue, MethodInfo, PropEnum, PropValue, RecordInfo, Ui, properties};
use serde::{Deserialize, Serialize};
use serde_json::Value;

// ---------------------------------------------------------------------------
// Os registros do acesso tipado

/// Um cabeçalho HTTP (nome e valor).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HttpHeader {
    pub name: String,
    pub value: String,
}

/// O registro do [`HttpHeader`] no acesso tipado.
pub const HTTP_HEADER: RecordInfo = RecordInfo { name: "HttpHeader", fields: &[("name", PropKind::String), ("value", PropKind::String)] };

/// O fim de um pedido do [`HttpClient`] (o `on_response` e o `on_error`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HttpResult {
    /// O número que o `request` devolveu.
    pub request: i64,
    pub method: String,
    /// O endereço final (depois dos redirecionamentos).
    pub url: String,
    /// O status HTTP (0: não houve resposta; veja `error`).
    pub status: i64,
    /// Status 2xx.
    pub ok: bool,
    /// O corpo como texto (UTF-8); vazio no `download`.
    pub body: String,
    /// O arquivo gravado (o `download`); vazio nos outros pedidos e na resposta de erro.
    pub file: String,
    pub content_type: String,
    /// Os cabeçalhos da resposta (nomes em minúsculas).
    pub headers: Vec<HttpHeader>,
    /// A falha de transporte (endereço, TLS, prazo, limite); vazio quando houve resposta.
    pub error: String,
    /// O tipo da falha: a do `error`, ou `status` numa resposta 4xx ou 5xx.
    pub error_kind: HttpErrorKind,
    /// Quanto o pedido levou, em milissegundos.
    pub elapsed_ms: i64,
}

/// O registro do [`HttpResult`] no acesso tipado.
pub const HTTP_RESULT: RecordInfo = RecordInfo {
    name: "HttpResult",
    fields: &[
        ("request", PropKind::Int),
        ("method", PropKind::String),
        ("url", PropKind::String),
        ("status", PropKind::Int),
        ("ok", PropKind::Bool),
        ("body", PropKind::String),
        ("file", PropKind::String),
        ("content_type", PropKind::String),
        ("headers", PropKind::RecordList(&HTTP_HEADER)),
        ("error", PropKind::String),
        ("error_kind", PropKind::Enum(HttpErrorKind::NAMES)),
        ("elapsed_ms", PropKind::Int),
    ],
};

impl EventValue for HttpResult {
    const ARG: aylis_core::EventArg = aylis_core::EventArg::Value(PropKind::Record(&HTTP_RESULT));
    fn from_args(args: &EventArgs) -> Option<Self> {
        from_event(args)
    }
}

impl HttpResult {
    /// O corpo lido como JSON (`Value::Null` se não for).
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or(Value::Null)
    }
}

/// O progresso da resposta de um pedido do [`HttpClient`] (o `on_progress`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HttpProgress {
    /// O número que o `request` devolveu.
    pub request: i64,
    /// Os bytes do corpo que já chegaram.
    pub received: i64,
    /// O tamanho do corpo (0: o servidor não mandou, ou mandou comprimido). No último aviso,
    /// igual ao `received`.
    pub total: i64,
}

/// O registro do [`HttpProgress`] no acesso tipado.
pub const HTTP_PROGRESS: RecordInfo = RecordInfo { name: "HttpProgress", fields: &[("request", PropKind::Int), ("received", PropKind::Int), ("total", PropKind::Int)] };

impl EventValue for HttpProgress {
    const ARG: aylis_core::EventArg = aylis_core::EventArg::Value(PropKind::Record(&HTTP_PROGRESS));
    fn from_args(args: &EventArgs) -> Option<Self> {
        from_event(args)
    }
}

/// O fechamento de um [`WebSocketClient`] (o `on_close`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WebSocketClose {
    /// O código do fechamento (1000 normal, 1006 caiu sem aviso, 1009 mensagem grande demais).
    pub code: i64,
    pub reason: String,
    /// Vai tentar de novo sozinho (`auto_reconnect`).
    pub reconnecting: bool,
    /// Daqui a quanto tenta, em milissegundos (0 sem reconexão).
    pub retry_ms: i64,
}

/// O registro do [`WebSocketClose`] no acesso tipado.
pub const WEBSOCKET_CLOSE: RecordInfo = RecordInfo {
    name: "WebSocketClose",
    fields: &[("code", PropKind::Int), ("reason", PropKind::String), ("reconnecting", PropKind::Bool), ("retry_ms", PropKind::Int)],
};

impl EventValue for WebSocketClose {
    const ARG: aylis_core::EventArg = aylis_core::EventArg::Value(PropKind::Record(&WEBSOCKET_CLOSE));
    fn from_args(args: &EventArgs) -> Option<Self> {
        from_event(args)
    }
}

fn from_event<T: serde::de::DeserializeOwned>(args: &EventArgs) -> Option<T> {
    match args {
        EventArgs::Text(t) | EventArgs::Value(PropValue::String(t)) => serde_json::from_str(t).ok(),
        _ => None,
    }
}

fn to_json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// Os cabeçalhos de uma propriedade `headers` (a lista de `{name, value}` em JSON).
fn parse_headers(text: &str) -> Vec<(String, String)> {
    serde_json::from_str::<Vec<HttpHeader>>(text).unwrap_or_default().into_iter().filter(|h| !h.name.trim().is_empty()).map(|h| (h.name.trim().to_string(), h.value)).collect()
}

/// Os cabeçalhos de um argumento de método: um objeto JSON (`{"Authorization": "Bearer x"}`),
/// a lista de `{name, value}` ou linhas `Nome: valor`.
fn parse_header_arg(text: &str) -> Result<Vec<(String, String)>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(Vec::new());
    }
    if text.starts_with('{') {
        let map: serde_json::Map<String, Value> = serde_json::from_str(text).map_err(|e| format!("cabeçalhos: JSON inválido: {e}"))?;
        return Ok(map.into_iter().map(|(k, v)| (k, v.as_str().map_or_else(|| v.to_string(), str::to_string))).collect());
    }
    if text.starts_with('[') {
        return Ok(parse_headers(text));
    }
    text.lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| l.split_once(':').map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).ok_or_else(|| format!("cabeçalho sem ':': '{l}'"))).collect()
}

/// Nome de cabeçalho válido (sem quebra de linha nem espaço: um valor vindo do usuário não
/// injeta outro cabeçalho).
fn check_headers(headers: &[(String, String)]) -> Result<(), String> {
    for (k, v) in headers {
        if k.is_empty() || !k.bytes().all(|b| b.is_ascii_graphic() && b != b':') {
            return Err(format!("nome de cabeçalho inválido: '{k}'"));
        }
        if v.contains(['\r', '\n']) {
            return Err(format!("o cabeçalho '{k}' tem quebra de linha"));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Os provedores do Aylis

/// O provedor HTTP do Aylis: o `ureq` (rustls) fora do navegador, o `fetch` dentro. É o padrão
/// do [`HttpClient`] sem provedor ligado; ligue um para mudar o `user_agent`.
#[derive(Default)]
pub struct AylisHttpProvider {
    /// O `User-Agent` dos pedidos (vazio: o do app, `MeuApp/1.2.0`, do `publish` do projeto ou
    /// do `Ui::set_http_user_agent`); no navegador quem manda é ele.
    pub user_agent: String,
}

impl AylisHttpProvider {
    fn sign(&self, request: &mut HttpRequest) {
        if !self.user_agent.trim().is_empty() && request.header_value("user-agent").is_none() {
            request.set_header("User-Agent", self.user_agent.trim());
        }
    }
}

impl Component for AylisHttpProvider {
    fn class_name(&self) -> &'static str {
        "AylisHttpProvider"
    }

    properties! {
        user_agent: String => "Behavior",
    }

    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::Http(self))
    }
}

impl HttpProvider for AylisHttpProvider {
    fn send(&self, mut request: HttpRequest, done: aylis_core::providers::HttpDone) {
        self.sign(&mut request);
        default_send(request, false, Box::new(|r| done(r.map_err(String::from))));
    }

    #[cfg(feature = "http")]
    fn stream(&self, mut request: HttpRequest, idle_ms: u32, events: aylis_core::providers::HttpStreamEvents) -> Option<Box<dyn aylis_core::providers::HttpStream>> {
        self.sign(&mut request);
        default_stream(request, idle_ms, events)
    }
}

/// Quem recebe a resposta, com o tipo da falha.
type Done = Box<dyn FnOnce(Result<HttpResponse, HttpError>) + Send>;

/// Confere o pedido antes de sair.
fn check_request(request: &HttpRequest) -> Result<(), HttpError> {
    request.check_url(&request.url).and_then(|()| check_headers(&request.headers)).map_err(HttpError::invalid)
}

/// Lê uma resposta aos poucos, sem componente provedor.
#[cfg(feature = "http")]
fn default_stream(mut request: HttpRequest, idle_ms: u32, events: aylis_core::providers::HttpStreamEvents) -> Option<Box<dyn aylis_core::providers::HttpStream>> {
    error::complete(&mut request);
    #[cfg(not(target_arch = "wasm32"))]
    return native_http::stream(request, idle_ms, events);
    #[cfg(target_arch = "wasm32")]
    return Some(web::stream(request, idle_ms, events));
}

/// Manda pelo provedor padrão (sem componente). `resume`: continua um download interrompido.
fn default_send(mut request: HttpRequest, resume: bool, done: Done) {
    error::complete(&mut request);
    if let Err(e) = check_request(&request) {
        return done(Err(e));
    }
    #[cfg(any(not(feature = "http"), target_arch = "wasm32"))]
    let _ = resume;
    #[cfg(all(feature = "http", not(target_arch = "wasm32")))]
    native_http::send(request, resume, done);
    #[cfg(all(feature = "http", target_arch = "wasm32"))]
    web::fetch(request, done);
    #[cfg(not(feature = "http"))]
    {
        let _ = request;
        done(Err(HttpError::new(HttpErrorKind::Other, "HTTP: o app foi compilado sem a feature `http`")));
    }
}

/// Manda pelo provedor padrão, sem componente, com a resposta em `done` (que roda na thread do
/// HTTP, fora da tela: quem precisa da tela posta de lá).
pub fn send(request: HttpRequest, done: aylis_core::providers::HttpDone) {
    default_send(request, false, Box::new(|r| done(r.map_err(String::from))));
}

/// Um pedido pelo provedor padrão do Aylis (o `ureq`), na thread de quem chama, que fica parada
/// até a resposta: para uma thread de trabalho, sem o `Ui`. Valem as opções do pedido (o prazo, o
/// tamanho máximo, os redirecionamentos, o proxy, o `save_to` e o `on_progress`); para as de um
/// [`HttpClient`], monte o pedido com o [`HttpClient::prepare`] na tela e leve o pronto para a
/// thread. **Nunca na thread da tela**: ela congela até a resposta (até o `timeout_ms`); lá, use o
/// `request` do componente, o [`HttpClient::fetch`] ou o [`http`]. Só o Rust, e fora do navegador
/// (lá não existe: a página não pode parar).
#[cfg(all(feature = "http", not(target_arch = "wasm32")))]
pub fn http_blocking(request: HttpRequest) -> Result<HttpResponse, HttpError> {
    check_request(&request)?;
    native_http::blocking(request, false)
}

/// O [`http_blocking`] de um download (o pedido com o `save_to`) que continua de onde parou, como o
/// `resume_downloads` do [`HttpClient`]: se ele cair ou for cancelado, chame de novo com o mesmo
/// endereço e o mesmo arquivo.
#[cfg(all(feature = "http", not(target_arch = "wasm32")))]
pub fn download_blocking(request: HttpRequest) -> Result<HttpResponse, HttpError> {
    if request.save_to.is_none() {
        return Err(HttpError::invalid("download_blocking: falta o arquivo onde gravar (o save_to)"));
    }
    check_request(&request)?;
    native_http::blocking(request, true)
}

/// Um pedido pelo provedor padrão, sem componente: `let r = aylis_providers::net::http(req).await?`
/// (dentro de um `ui.spawn_local`). A resposta volta para a tela pelo `Future`.
pub fn http(request: HttpRequest) -> CallbackFuture<Result<HttpResponse, HttpError>> {
    aylis_core::tasks::from_callback(|done| default_send(request, false, done))
}

/// O provedor WebSocket do Aylis: o `tungstenite` (rustls) fora do navegador, o `WebSocket`
/// do navegador dentro. É o padrão do [`WebSocketClient`] sem provedor ligado.
#[derive(Default)]
pub struct AylisWebSocketProvider {}

impl Component for AylisWebSocketProvider {
    fn class_name(&self) -> &'static str {
        "AylisWebSocketProvider"
    }

    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::WebSocket(self))
    }
}

impl WebSocketProvider for AylisWebSocketProvider {
    fn connect(&self, request: WebSocketRequest, events: aylis_core::providers::WebSocketEvents) -> Box<dyn WebSocketConnection> {
        default_connect(request, events)
    }
}

/// Uma conexão que já nasceu fechada (o erro foi para os eventos).
struct Failed;

impl WebSocketConnection for Failed {
    fn send_text(&mut self, _: &str) -> Result<(), String> {
        Err("WebSocket: a conexão não abriu".into())
    }
    fn send_binary(&mut self, _: &[u8]) -> Result<(), String> {
        Err("WebSocket: a conexão não abriu".into())
    }
    fn close(&mut self, _: u16, _: &str) {}
}

/// Conecta pelo provedor `provider` (um componente provedor) ou pelo do Aylis.
fn connect_via(ui: &Ui, provider: Option<ComponentId>, request: WebSocketRequest, mut events: aylis_core::providers::WebSocketEvents) -> Box<dyn WebSocketConnection> {
    match provider.and_then(|p| ui.provided(p)) {
        Some(Provided::WebSocket(p)) => {
            if let Err(e) = request.check_url().and_then(|()| check_headers(&request.headers)) {
                events(WebSocketEvent::Error(e.clone()));
                events(WebSocketEvent::Closed { code: 1006, reason: e });
                return Box::new(Failed);
            }
            p.connect(request, events)
        }
        _ => default_connect(request, events),
    }
}

fn default_connect(request: WebSocketRequest, mut events: aylis_core::providers::WebSocketEvents) -> Box<dyn WebSocketConnection> {
    if let Err(e) = request.check_url().and_then(|()| check_headers(&request.headers)) {
        events(WebSocketEvent::Error(e.clone()));
        events(WebSocketEvent::Closed { code: 1006, reason: e });
        return Box::new(Failed);
    }
    #[cfg(all(feature = "websocket", not(target_arch = "wasm32")))]
    return native_ws::connect(request, events);
    #[cfg(all(feature = "websocket", target_arch = "wasm32"))]
    return web::websocket(request, events);
    #[cfg(not(feature = "websocket"))]
    {
        let _ = request;
        let e = "WebSocket: o app foi compilado sem a feature `websocket`".to_string();
        events(WebSocketEvent::Error(e.clone()));
        events(WebSocketEvent::Closed { code: 1006, reason: e });
        Box::new(Failed)
    }
}

// ---------------------------------------------------------------------------
// HttpClient

/// Um cliente HTTP (componente não visual). `base_url` é o começo dos endereços relativos;
/// `headers` vão em todo pedido (o `Authorization`, o `Accept`); `request_timeout` (o pedido
/// inteiro), `connect_timeout` (só conectar), `max_response_size` e `max_redirects` são os
/// limites; `allow_http` aceita `http://` para
/// fora deste computador (desligado: só `https://`).
///
/// O `request(method, url, body, headers)` devolve o número do pedido; a resposta chega no
/// `on_response` (qualquer status: um 404 também é resposta) e a falha de transporte no
/// `on_error`, os dois com um [`HttpResult`], na thread da tela; o `error_kind` dele diz o tipo da
/// falha (sem rede, prazo, certificado, status...). No Rust, [`HttpClient::fetch`]
/// devolve um `Future` (sem os eventos).
///
/// O `download(url, path)` grava a resposta num arquivo, aos poucos, sem guardá-la na memória:
/// o [`HttpResult`] vem com o `file` e o `body` vazio (uma resposta de erro vem no `body`, e nada
/// é gravado). O `max_response_size` também vale para ele. No navegador, o arquivo
/// vai para os downloads, e do `path` vale só o nome.
///
/// Com o `resume_downloads`, o `download` que caiu ou foi cancelado continua de onde parou: chame de
/// novo com o mesmo endereço e o mesmo arquivo. O pedaço fica ao lado dele (`.part`), e só é
/// aproveitado se o servidor disser que o arquivo ainda é o mesmo; senão, tudo vem de novo.
///
/// Os parâmetros do endereço vão codificados: o método `build_url(url, params)`, com um JSON de nomes
/// e valores, ou, no Rust, o [`HttpRequestQuery::query`]. No navegador, um endereço relativo sem
/// `base_url` (ou com um `base_url` relativo, `/api`) vai para o servidor que entregou a página.
///
/// Quem sai da tela com um pedido no meio: ligue o `cancel_on_close` para a resposta não chegar
/// a um form fechado.
///
/// O `proxy` diz por onde os pedidos saem ([`HttpProxy`]): `system` (o padrão: no Windows, o
/// proxy das opções de internet, com as exceções; no Linux e no macOS, o `HTTPS_PROXY`/
/// `HTTP_PROXY`/`NO_PROXY`; o arquivo PAC fica de fora), `none` (direto) ou `custom` (o do
/// `proxy_url`). No navegador não muda nada: quem decide é ele.
///
/// O `on_progress` mostra a resposta chegando (uma barra de progresso no `download`): um
/// [`HttpProgress`] com os bytes recebidos e o total (0 quando o servidor não manda o tamanho),
/// juntado (no máximo ~10 por segundo por pedido) e sempre um no fim, com recebidos = total,
/// antes do `on_response`. No navegador, o pedido comum avisa enquanto chega; o `download` (que o
/// navegador grava) avisa só no fim. Um provedor ligado (`provider`) que não sabe avisar não avisa.
///
/// Fora da tela (numa thread de trabalho, sem o `Ui`), no Rust: [`http_blocking`].
pub struct HttpClient {
    /// O começo dos endereços relativos (`https://api.exemplo.com/v1`).
    pub base_url: String,
    /// Os cabeçalhos de todo pedido (a lista de `{name, value}`).
    pub headers: String,
    /// O prazo de cada pedido, em milissegundos (0: sem prazo).
    pub request_timeout: u32,
    /// O prazo só para conectar ao servidor, em milissegundos (0: só o `request_timeout`): o
    /// servidor fora do ar falha logo, sem encurtar o download grande.
    pub connect_timeout: u32,
    /// A maior resposta aceita, em bytes.
    pub max_response_size: u32,
    /// Quantos redirecionamentos seguir (0: nenhum).
    pub max_redirects: u32,
    /// Aceita `http://` sem TLS para fora deste computador.
    pub allow_http: bool,
    /// Ao fechar o form, cancela os pedidos que esperam resposta (nem o `on_response` nem o
    /// `on_error` chegam). Desligado, eles chegam com o form fechado. Não vale para o `fetch`.
    pub cancel_on_close: bool,
    /// Continua um `download` interrompido, em vez de começar de novo: o que já chegou fica em
    /// `<arquivo>.part`. Não vale no navegador nem com um provedor do app.
    pub resume_downloads: bool,
    /// Por onde os pedidos saem (o proxy do sistema, direto ou o do `proxy_url`).
    pub proxy: HttpProxy,
    /// O endereço do proxy do `proxy: custom` (`http://10.0.0.1:3128`; com `usuário:senha@` se ele
    /// pedir).
    pub proxy_url: String,
    /// O provedor (vazio: o do Aylis).
    pub provider: Option<ComponentId>,
    next: i64,
    pending: Vec<i64>,
    /// O cancelamento de cada pedido que espera: o `cancel` fecha a conexão de verdade.
    cancels: Vec<(i64, aylis_core::providers::HttpCancel)>,
}

impl Default for HttpClient {
    fn default() -> Self {
        Self { base_url: String::new(), headers: String::new(), request_timeout: 30_000, connect_timeout: 0, max_response_size: 16 * 1024 * 1024, max_redirects: 5, allow_http: false, cancel_on_close: false, resume_downloads: false, proxy: HttpProxy::System, proxy_url: String::new(), provider: None, next: 0, pending: Vec::new(), cancels: Vec::new() }
    }
}

impl HttpClient {
    /// O endereço completo: `url` absoluto fica como está; relativo vai depois do `base_url` e, no
    /// navegador, o que ainda for relativo, para a origem da página.
    pub fn resolve(&self, url: &str) -> String {
        let url = self.on_base(url);
        error::page_origin().and_then(|origin| error::on_origin(&url, &origin)).unwrap_or(url)
    }

    fn on_base(&self, url: &str) -> String {
        let url = url.trim();
        if url.contains("://") || self.base_url.trim().is_empty() {
            return url.to_string();
        }
        let base = self.base_url.trim().trim_end_matches('/');
        if url.is_empty() { base.to_string() } else { format!("{base}/{}", url.trim_start_matches('/')) }
    }

    /// O pedido com as propriedades do componente (endereço, cabeçalhos, limites). Os
    /// cabeçalhos de `request` vencem os do componente.
    pub fn prepare(&self, mut request: HttpRequest) -> HttpRequest {
        request.url = self.resolve(&request.url);
        let own = std::mem::take(&mut request.headers);
        request.headers = parse_headers(&self.headers);
        for (k, v) in own {
            request.set_header(&k, v);
        }
        request.timeout_ms = self.request_timeout;
        request.connect_timeout_ms = self.connect_timeout;
        request.max_response_bytes = u64::from(self.max_response_size);
        request.max_redirects = self.max_redirects;
        request.allow_http = self.allow_http;
        request.proxy = self.proxy;
        request.proxy_url = self.proxy_url.trim().to_string();
        error::complete(&mut request);
        request
    }

    /// Há pedidos esperando resposta.
    pub fn busy(&self) -> bool {
        !self.pending.is_empty()
    }

    fn set_busy(&mut self, _: bool) {}

    /// Manda pelo provedor do componente (ou o do Aylis) e devolve o `Future` da resposta, sem
    /// disparar os eventos: `let r = HttpClient::fetch(ui, id, HttpRequest::post("login").json_text(..)).await?`.
    pub fn fetch(ui: &Ui, id: ComponentId, request: HttpRequest) -> CallbackFuture<Result<HttpResponse, HttpError>> {
        let Some(client) = ui.get::<HttpClient>(id) else {
            return CallbackFuture::ready(Err(HttpError::invalid("HttpClient: componente não encontrado")));
        };
        let request = client.prepare(request);
        let (provider, resume) = (client.provider, client.resume_downloads);
        aylis_core::tasks::from_callback(|done| send_with(ui, provider, request, resume, done))
    }

    /// Manda e devolve o número do pedido; a resposta vem no `on_response`/`on_error`.
    pub fn request(ui: &mut Ui, id: ComponentId, request: HttpRequest) -> Result<i64, String> {
        let client = ui.get_mut::<HttpClient>(id).ok_or("HttpClient: componente não encontrado")?;
        client.next += 1;
        let number = client.next;
        client.pending.push(number);
        let mut request = client.prepare(request);
        let cancel = request.cancel.get_or_insert_with(aylis_core::providers::HttpCancel::new).clone();
        client.cancels.push((number, cancel));
        let (provider, resume) = (client.provider, client.resume_downloads);
        let (method, url) = (request.method.clone(), request.url.clone());
        let poster = ui.poster();
        let started = ui.time();
        attach_progress(ui, id, number, &mut request);
        send_with(
            ui,
            provider,
            request,
            resume,
            Box::new(move |result| {
                poster.post_to(id, move |ui| finish(ui, id, number, method, url, started, result));
            }),
        );
        Ok(number)
    }

    /// Cancela um pedido: fecha a conexão e esquece a resposta (ele pode ter chegado ao
    /// servidor).
    pub fn cancel(&mut self, request: i64) {
        self.pending.retain(|&p| p != request);
        self.cancels.retain(|(p, c)| {
            if *p == request {
                c.cancel();
            }
            *p != request
        });
    }

    pub fn cancel_all(&mut self) {
        self.pending.clear();
        for (_, c) in self.cancels.drain(..) {
            c.cancel();
        }
    }

}

#[cfg(all(feature = "http", not(target_arch = "wasm32")))]
fn save_body(body: &[u8], path: &std::path::Path) -> Result<std::path::PathBuf, String> {
    native_http::save(&mut &body[..], path).map_err(|e| format!("HTTP: {}: {e}", path.display()))?;
    Ok(path.to_path_buf())
}

#[cfg(all(feature = "http", target_arch = "wasm32"))]
use web::save as save_body;

#[cfg(not(feature = "http"))]
fn save_body(body: &[u8], path: &std::path::Path) -> Result<std::path::PathBuf, String> {
    std::fs::write(path, body).map_err(|e| format!("HTTP: {}: {e}", path.display()))?;
    Ok(path.to_path_buf())
}

/// Manda pelo provedor `provider` (um componente provedor) ou pelo do Aylis.
fn send_with(ui: &Ui, provider: Option<ComponentId>, mut request: HttpRequest, resume: bool, done: Done) {
    // O do Aylis diz o tipo da falha e continua um download; os outros respondem em texto.
    if let Some(own) = provider.and_then(|p| ui.get::<AylisHttpProvider>(p)) {
        own.sign(&mut request);
        return default_send(request, resume, done);
    }
    match provider.and_then(|p| ui.provided(p)) {
        Some(Provided::Http(p)) => {
            if let Err(e) = check_request(&request) {
                return done(Err(e));
            }
            let done = move |r: Result<HttpResponse, String>| done(r.map_err(HttpError::of_provider));
            // Um provedor que não conhece o `save_to` devolve o corpo: é gravado aqui.
            let done: aylis_core::providers::HttpDone = match request.save_to.clone() {
                Some(path) => Box::new(move |result| {
                    done(result.and_then(|mut r| {
                        if r.ok() && r.file.is_none() {
                            r.file = Some(save_body(&std::mem::take(&mut r.body), &path)?);
                        }
                        Ok(r)
                    }))
                }),
                None => Box::new(done),
            };
            p.send(request, done)
        }
        _ => default_send(request, resume, done),
    }
}

/// Liga o `on_progress` do pedido `number`, se alguém ouve o evento.
fn attach_progress(ui: &Ui, id: ComponentId, number: i64, request: &mut HttpRequest) {
    if !ui.listens(id, "on_progress") {
        return;
    }
    let poster = ui.poster();
    request.on_progress = Some(HttpOnProgress::new(move |received, total| {
        poster.post_to(id, move |ui| progress(ui, id, number, received, total));
    }));
}

/// Um aviso de progresso chegou (na thread da tela): o evento, se o pedido ainda espera.
fn progress(ui: &mut Ui, id: ComponentId, number: i64, received: u64, total: u64) {
    if !ui.get::<HttpClient>(id).is_some_and(|c| c.pending.contains(&number)) {
        return;
    }
    let to_i64 = |v: u64| i64::try_from(v).unwrap_or(i64::MAX);
    let event = HttpProgress { request: number, received: to_i64(received), total: to_i64(total) };
    ui.fire(id, "on_progress", &EventArgs::Text(to_json(&event)));
}

/// A resposta chegou (na thread da tela): o evento, se o pedido não foi cancelado.
fn finish(ui: &mut Ui, id: ComponentId, number: i64, method: String, url: String, started: f64, result: Result<HttpResponse, HttpError>) {
    let Some(client) = ui.get_mut::<HttpClient>(id) else { return };
    client.cancels.retain(|(p, _)| *p != number);
    let Some(i) = client.pending.iter().position(|&p| p == number) else { return };
    client.pending.remove(i);
    let elapsed_ms = ((ui.time() - started) * 1000.0).max(0.0).round() as i64;
    let (event, result) = match result {
        Ok(r) => (
            "on_response",
            HttpResult {
                request: number,
                method,
                ok: r.ok(),
                content_type: r.header("content-type").unwrap_or_default().to_string(),
                body: r.text(),
                file: r.file.as_deref().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
                headers: r.headers.iter().map(|(k, v)| HttpHeader { name: k.clone(), value: v.clone() }).collect(),
                status: i64::from(r.status),
                url: if r.url.is_empty() { url } else { r.url },
                error: String::new(),
                error_kind: if r.status >= 400 { HttpErrorKind::Status } else { HttpErrorKind::None },
                elapsed_ms,
            },
        ),
        Err(error) => ("on_error", HttpResult { request: number, method, url, error: error.message, error_kind: error.kind, elapsed_ms, ..Default::default() }),
    };
    ui.fire(id, event, &EventArgs::Text(to_json(&result)));
}

impl Component for HttpClient {
    fn class_name(&self) -> &'static str {
        "HttpClient"
    }

    properties! {
        base_url: String => "Behavior",
        headers: String as RecordList(&HTTP_HEADER) => "Behavior",
        request_timeout: u32 as Duration => "Behavior",
        connect_timeout: u32 as Duration => "Behavior",
        max_response_size: u32 => "Behavior",
        max_redirects: u32 => "Behavior",
        allow_http: bool => "Behavior",
        cancel_on_close: bool => "Behavior",
        resume_downloads: bool => "Behavior",
        proxy: HttpProxy => "Behavior",
        proxy_url: String => "Behavior",
        provider: Option<ComponentId> => "Behavior";
        events: on_response: HttpResult, on_error: HttpResult, on_progress: HttpProgress;
        computed: busy: bool => busy / set_busy
    }

    fn default_event(&self) -> Option<&'static str> {
        Some("on_response")
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const S: PropKind = PropKind::String;
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("request", &[S, S, S, S], Some(PropKind::Int)).params(&["method", "url", "body", "headers"]),
            MethodInfo::new("get", &[S], Some(PropKind::Int)).params(&["url"]),
            MethodInfo::new("post_json", &[S, S], Some(PropKind::Int)).params(&["url", "json"]),
            MethodInfo::new("download", &[S, S], Some(PropKind::Int)).params(&["url", "path"]),
            MethodInfo::new("build_url", &[S, S], Some(S)).params(&["url", "params"]),
            MethodInfo::new("percent_encode", &[S], Some(S)).params(&["text"]),
            MethodInfo::new("cancel", &[PropKind::Int], None).params(&["request"]),
            MethodInfo::new("cancel_all", &[], None),
            MethodInfo::new("set_http_user_agent", &[S], None).params(&["agent"]),
            MethodInfo::new("http_user_agent", &[], Some(PropKind::String)),
        ];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        let text = |i: usize| args.get(i).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        let request = match method {
            "request" => {
                let m = text(0);
                if m.trim().is_empty() || !m.trim().bytes().all(|b| b.is_ascii_alphabetic()) {
                    return Err(format!("método HTTP inválido: '{m}'"));
                }
                let mut r = HttpRequest::new(&m, text(1)).body(text(2).into_bytes());
                for (k, v) in parse_header_arg(&text(3))? {
                    r.set_header(&k, v);
                }
                r
            }
            "get" => HttpRequest::get(text(0)),
            "post_json" => {
                let json = text(1);
                serde_json::from_str::<Value>(&json).map_err(|e| format!("post_json: JSON inválido: {e}"))?;
                HttpRequest::post(text(0)).json_text(json)
            }
            "download" => {
                let path = text(1);
                if path.trim().is_empty() {
                    return Err("download: falta o arquivo onde gravar".into());
                }
                HttpRequest::get(text(0)).save_to(path)
            }
            // O endereço com os parâmetros codificados, para o `get`, o `request` ou o `download`.
            "build_url" => return error::build_url(&text(0), &text(1)).map(PropValue::String),
            "percent_encode" => return Ok(PropValue::String(percent_encode(&text(0)))),
            "cancel" => {
                self.cancel(args.first().and_then(|v| v.to_i64().ok()).unwrap_or_default());
                return Ok(PropValue::Null);
            }
            "cancel_all" => {
                self.cancel_all();
                return Ok(PropValue::Null);
            }
            // O `User-Agent` do app inteiro (`Ui::set_http_user_agent`), pelo nome.
            "set_http_user_agent" => {
                ctx.ui.set_http_user_agent(&text(0));
                return Ok(PropValue::Null);
            }
            "http_user_agent" => return Ok(PropValue::String(ctx.ui.http_user_agent())),
            _ => return Err(format!("HttpClient não tem o método '{method}'")),
        };
        Ok(PropValue::Int(self.start(ctx, request)))
    }

    fn message(&mut self, _ctx: &mut EventCtx<'_>, message: &dyn std::any::Any) {
        if self.cancel_on_close && message.is::<aylis_core::forms::FormClosed>() {
            self.cancel_all();
        }
    }
}

impl HttpClient {
    /// Manda de dentro do próprio componente (o `invoke`, que roda com ele fora do `Ui`).
    fn start(&mut self, ctx: &mut EventCtx<'_>, request: HttpRequest) -> i64 {
        self.next += 1;
        let number = self.next;
        self.pending.push(number);
        let mut request = self.prepare(request);
        let cancel = request.cancel.get_or_insert_with(aylis_core::providers::HttpCancel::new).clone();
        self.cancels.push((number, cancel));
        let (method, url) = (request.method.clone(), request.url.clone());
        let (id, poster, started) = (ctx.id, ctx.ui.poster(), ctx.ui.time());
        attach_progress(ctx.ui, id, number, &mut request);
        send_with(
            ctx.ui,
            self.provider,
            request,
            self.resume_downloads,
            Box::new(move |result| {
                poster.post_to(id, move |ui| finish(ui, id, number, method, url, started, result));
            }),
        );
        number
    }
}

// ---------------------------------------------------------------------------
// WebSocketClient

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum WsState {
    /// Parado (ou desligado pelo app).
    #[default]
    Idle,
    Connecting,
    Open,
    /// Fechando a pedido do app (não reconecta).
    Closing,
    /// Esperando para reconectar.
    Waiting,
    /// A configuração foi recusada (o endereço, o esquema, um cabeçalho): tentar de novo não
    /// adianta, e só uma propriedade nova (ou o `connect`) tenta outra vez.
    Refused,
}

/// Uma mensagem à espera da conexão.
enum Queued {
    Text(String),
    Binary(Vec<u8>),
}

impl Queued {
    fn len(&self) -> usize {
        match self {
            Queued::Text(t) => t.len(),
            Queued::Binary(b) => b.len(),
        }
    }
}

/// Uma conexão WebSocket (componente não visual) com reconexão. `active` liga (fora do
/// designer) e desligado fecha; `url` é o `wss://` (o `ws://` sem TLS só para este computador,
/// ou com `allow_insecure`); `protocols` os subprotocolos; `headers` os cabeçalhos da abertura
/// (no navegador não valem).
///
/// Caiu sem o app pedir: com `auto_reconnect`, tenta de novo depois de `reconnect_delay`,
/// dobrando a espera a cada falha até `reconnect_max_delay` (volta ao começo quando abre).
///
/// Eventos, na thread da tela: `on_open`, `on_message` (o texto), `on_binary` (os bytes em
/// base64), `on_close` (um [`WebSocketClose`]) e `on_error`. Mandar: `send(texto)` e
/// `send_binary(base64)` (no Rust, [`WebSocketClient::send_text`] e [`WebSocketClient::send_bytes`]).
/// Sem conexão, a mensagem é recusada; com `queue_while_connecting`, espera a conexão abrir.
pub struct WebSocketClient {
    /// O endereço (`wss://`; `ws://` só para este computador, salvo `allow_insecure`).
    pub url: String,
    /// Os subprotocolos oferecidos.
    pub protocols: Vec<String>,
    /// Os cabeçalhos da abertura (a lista de `{name, value}`).
    pub headers: String,
    /// Conecta (fora do designer); desligado, fecha.
    pub active: bool,
    /// Reconecta sozinho quando a conexão cai, esperando de `reconnect_delay` até
    /// `reconnect_max_delay` (a espera dobra a cada tentativa).
    pub auto_reconnect: bool,
    /// A primeira espera para reconectar, em milissegundos.
    pub reconnect_delay: u32,
    /// A maior espera para reconectar, em milissegundos.
    pub reconnect_max_delay: u32,
    /// O prazo para abrir, em milissegundos.
    pub connect_timeout: u32,
    /// A maior mensagem aceita, em bytes (acima disso a conexão fecha com 1009).
    pub max_message_size: u32,
    /// Aceita `ws://` sem TLS para fora deste computador.
    pub allow_insecure: bool,
    /// Guarda o que for mandado enquanto conecta ou espera para reconectar, e manda depois do
    /// `on_open`, na ordem. Guarda até `max_message_size` bytes; daí em diante recusa.
    pub queue_while_connecting: bool,
    /// O provedor (vazio: o do Aylis).
    pub provider: Option<ComponentId>,
    conn: Option<Box<dyn WebSocketConnection>>,
    /// As mensagens à espera da conexão (o `queue_while_connecting`).
    queue: Vec<Queued>,
    state: WsState,
    /// A conexão atual (eventos de uma conexão antiga são descartados).
    generation: u64,
    /// Falhas seguidas (a espera dobra a cada uma).
    failures: u32,
    retry: Option<u64>,
}

impl Default for WebSocketClient {
    fn default() -> Self {
        Self {
            url: String::new(),
            protocols: Vec::new(),
            headers: String::new(),
            active: false,
            auto_reconnect: true,
            reconnect_delay: 1_000,
            reconnect_max_delay: 30_000,
            connect_timeout: 10_000,
            max_message_size: 16 * 1024 * 1024,
            allow_insecure: false,
            queue_while_connecting: false,
            provider: None,
            conn: None,
            queue: Vec::new(),
            state: WsState::Idle,
            generation: 0,
            failures: 0,
            retry: None,
        }
    }
}

impl Drop for WebSocketClient {
    fn drop(&mut self) {
        if let Some(mut c) = self.conn.take() {
            c.close(1001, "");
        }
    }
}

impl WebSocketClient {
    /// A conexão está aberta.
    pub fn connected(&self) -> bool {
        self.state == WsState::Open
    }

    fn set_connected(&mut self, _: bool) {}

    /// O pedido de conexão com as propriedades.
    pub fn connect_request(&self) -> WebSocketRequest {
        WebSocketRequest {
            url: self.url.trim().to_string(),
            protocols: self.protocols.iter().map(String::as_str).map(str::trim).filter(|p| !p.is_empty()).map(str::to_string).collect(),
            headers: parse_headers(&self.headers),
            connect_timeout_ms: self.connect_timeout,
            max_message_bytes: u64::from(self.max_message_size),
            allow_insecure: self.allow_insecure,
        }
    }

    /// Manda um texto (a conexão precisa estar aberta).
    pub fn send_text(&mut self, text: &str) -> Result<(), String> {
        match (&mut self.conn, self.state) {
            (Some(c), WsState::Open) => c.send_text(text),
            _ => self.enqueue(Queued::Text(text.to_string())),
        }
    }

    /// Manda bytes (a conexão precisa estar aberta).
    pub fn send_bytes(&mut self, data: &[u8]) -> Result<(), String> {
        match (&mut self.conn, self.state) {
            (Some(c), WsState::Open) => c.send_binary(data),
            _ => self.enqueue(Queued::Binary(data.to_vec())),
        }
    }

    /// Guarda a mensagem até a conexão abrir, ou recusa.
    fn enqueue(&mut self, message: Queued) -> Result<(), String> {
        if !self.queue_while_connecting || !matches!(self.state, WsState::Connecting | WsState::Waiting) {
            return Err("WebSocket: a conexão não está aberta".into());
        }
        let waiting: usize = self.queue.iter().map(Queued::len).sum();
        if waiting + message.len() > self.max_message_size as usize {
            return Err("WebSocket: a fila de espera da conexão encheu".into());
        }
        self.queue.push(message);
        Ok(())
    }

    /// Manda o que esperava a conexão. Uma falha para aqui: o resto continua na fila.
    fn flush(&mut self) -> Result<(), String> {
        while self.state == WsState::Open && !self.queue.is_empty() {
            let Some(c) = self.conn.as_mut() else { break };
            match &self.queue[0] {
                Queued::Text(t) => c.send_text(t)?,
                Queued::Binary(b) => c.send_binary(b)?,
            }
            self.queue.remove(0);
        }
        Ok(())
    }

    /// Abre (fecha a anterior, se houver), com o componente fora do `Ui` (dentro dos métodos
    /// dele).
    fn open(&mut self, ui: &mut Ui, id: ComponentId) {
        let (request, provider, events) = self.prepare(ui, id);
        self.conn = Some(connect_via(ui, provider, request, events));
    }

    /// Abre o componente `id`, que está no `Ui` (a reconexão, de um `set_timeout`).
    fn reopen(ui: &mut Ui, id: ComponentId) {
        let Some(client) = ui.get_mut::<WebSocketClient>(id) else { return };
        client.retry = None;
        if client.state != WsState::Waiting || !client.active {
            return;
        }
        let mut c = std::mem::take(client);
        let (request, provider, events) = c.prepare(ui, id);
        let _ = std::mem::replace(ui.get_mut::<WebSocketClient>(id).expect("o componente continua no Ui"), c);
        let conn = connect_via(ui, provider, request, events);
        if let Some(client) = ui.get_mut::<WebSocketClient>(id) {
            client.conn = Some(conn);
        }
    }

    /// Fecha a conexão anterior e monta a nova (o pedido, o provedor e os eventos).
    fn prepare(&mut self, ui: &mut Ui, id: ComponentId) -> (WebSocketRequest, Option<ComponentId>, aylis_core::providers::WebSocketEvents) {
        if let Some(t) = self.retry.take() {
            ui.clear_timeout(t);
        }
        if let Some(mut c) = self.conn.take() {
            c.close(1000, "");
        }
        self.generation += 1;
        self.state = WsState::Connecting;
        let (generation, poster) = (self.generation, ui.poster());
        let events: aylis_core::providers::WebSocketEvents = Box::new(move |event| {
            poster.post_to(id, move |ui| ws_event(ui, id, generation, event));
        });
        (self.connect_request(), self.provider, events)
    }

    /// Fecha a pedido do app (sem reconectar).
    fn shut(&mut self, ui: &mut Ui) {
        if let Some(t) = self.retry.take() {
            ui.clear_timeout(t);
        }
        self.failures = 0;
        self.queue.clear();
        match self.conn.as_mut() {
            Some(c) if matches!(self.state, WsState::Open | WsState::Connecting) => {
                self.state = WsState::Closing;
                c.close(1000, "");
            }
            _ => {
                self.conn = None;
                self.state = WsState::Idle;
            }
        }
    }

    /// Liga ou desliga conforme `active` (nunca no designer).
    fn sync(&mut self, ctx: &mut EventCtx<'_>) {
        if ctx.ui.design_mode() {
            return;
        }
        if !self.active {
            self.shut(ctx.ui);
        } else if self.state == WsState::Idle {
            self.open(ctx.ui, ctx.id);
        }
    }

    /// A espera antes da próxima tentativa (dobra a cada falha seguida).
    fn backoff_ms(&self) -> u64 {
        // Aqui a primeira espera vale mesmo acima da maior.
        backoff_ms(u64::from(self.reconnect_delay), u64::from(self.reconnect_max_delay.max(self.reconnect_delay)), self.failures)
    }
}

/// `first`, dobrando a cada falha seguida, até `max` (nunca menos de 100 ms).
fn backoff_ms(first: u64, max: u64, failures: u32) -> u64 {
    first.max(100).saturating_mul(1u64 << failures.saturating_sub(1).min(16)).min(max.max(100))
}

/// Um evento da conexão `generation`, na thread da tela.
fn ws_event(ui: &mut Ui, id: ComponentId, generation: u64, event: WebSocketEvent) {
    let design = ui.design_mode();
    let Some(client) = ui.get_mut::<WebSocketClient>(id) else { return };
    if client.generation != generation {
        return;
    }
    match event {
        WebSocketEvent::Open { .. } => {
            client.state = WsState::Open;
            client.failures = 0;
            ui.fire(id, "on_open", &EventArgs::None);
            if let Some(Err(e)) = ui.get_mut::<WebSocketClient>(id).map(WebSocketClient::flush) {
                ui.fire(id, "on_error", &EventArgs::Text(e));
            }
        }
        WebSocketEvent::Text(text) => {
            ui.fire(id, "on_message", &EventArgs::Text(text));
        }
        WebSocketEvent::Binary(data) => {
            ui.fire(id, "on_binary", &EventArgs::Text(aylis_core::image::encode_base64(&data)));
        }
        WebSocketEvent::Error(e) => {
            ui.fire(id, "on_error", &EventArgs::Text(e));
        }
        WebSocketEvent::Closed { code, reason } => {
            client.conn = None;
            let by_app = client.state == WsState::Closing || !client.active;
            let was_open = client.state == WsState::Open;
            // Recusado pela configuração (não pela rede): esperar não muda nada.
            let request = client.connect_request();
            let refused = request.check_url().and_then(|()| check_headers(&request.headers)).is_err() || cfg!(not(feature = "websocket"));
            let reconnect = !by_app && client.auto_reconnect && !design && !refused;
            let mut retry_ms = 0;
            if reconnect {
                if !was_open {
                    client.failures = client.failures.saturating_add(1);
                }
                retry_ms = client.backoff_ms();
                client.state = WsState::Waiting;
                let timer = ui.set_timeout(retry_ms, move |ui| WebSocketClient::reopen(ui, id));
                if let Some(c) = ui.get_mut::<WebSocketClient>(id) {
                    c.retry = Some(timer);
                }
            } else if let Some(c) = ui.get_mut::<WebSocketClient>(id) {
                c.state = if refused && !by_app { WsState::Refused } else { WsState::Idle };
                c.failures = 0;
                c.queue.clear();
            }
            let close = WebSocketClose { code: i64::from(code), reason, reconnecting: reconnect, retry_ms: retry_ms as i64 };
            ui.fire(id, "on_close", &EventArgs::Text(to_json(&close)));
            // Ligado de novo enquanto fechava: o timer do `active` volta a contar.
            ui.sync_timer(id);
        }
    }
}

impl Component for WebSocketClient {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "WebSocketClient"
    }

    properties! {
        url: String => "Behavior",
        protocols: Vec<String> => "Behavior",
        headers: String as RecordList(&HTTP_HEADER) => "Behavior",
        active: bool => "Behavior",
        auto_reconnect: bool => "Behavior",
        reconnect_delay: u32 as Duration => "Behavior",
        reconnect_max_delay: u32 as Duration => "Behavior",
        connect_timeout: u32 as Duration => "Behavior",
        max_message_size: u32 => "Behavior",
        allow_insecure: bool => "Behavior",
        queue_while_connecting: bool => "Behavior",
        provider: Option<ComponentId> => "Behavior";
        events: on_open: (), on_message: String, on_binary: String, on_close: WebSocketClose, on_error: String;
        computed: connected: bool => connected / set_connected
    }

    fn default_event(&self) -> Option<&'static str> {
        Some("on_message")
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("connect", &[], None),
            MethodInfo::new("disconnect", &[], None),
            MethodInfo::new("send", &[PropKind::String], Some(PropKind::Bool)).params(&["text"]),
            MethodInfo::new("send_binary", &[PropKind::String], Some(PropKind::Bool)).params(&["base64"]),
        ];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        let text = args.first().and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        match method {
            "connect" => {
                self.active = true;
                if !ctx.ui.design_mode() {
                    self.failures = 0;
                    self.open(ctx.ui, ctx.id);
                }
                Ok(PropValue::Null)
            }
            "disconnect" => {
                self.active = false;
                self.shut(ctx.ui);
                Ok(PropValue::Null)
            }
            "send" => self.send_text(&text).map(|()| PropValue::Bool(true)),
            "send_binary" => {
                let bytes = aylis_core::image::decode_base64(&text).ok_or("send_binary: base64 inválido")?;
                self.send_bytes(&bytes).map(|()| PropValue::Bool(true))
            }
            _ => Err(format!("WebSocketClient não tem o método '{method}'")),
        }
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if matches!(name, "url" | "protocols" | "headers" | "provider" | "allow_insecure" | "max_message_size") && self.active && self.state != WsState::Idle && !ctx.ui.design_mode() {
            // Religa com a configuração nova.
            self.failures = 0;
            self.open(ctx.ui, ctx.id);
            return;
        }
        if name == "active" {
            self.failures = 0;
        }
        self.sync(ctx);
    }
}

impl aylis_core::Timed for WebSocketClient {
    // Carregado de um form com `active` ligado, conecta na primeira volta do timer (o `load`
    // não passa pelo `property_changed`); depois o timer para.
    fn timer_interval(&self) -> Option<f64> {
        (self.active && self.state == WsState::Idle && self.conn.is_none()).then_some(0.05)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        if ctx.ui.design_mode() {
            // No designer não conecta; o timer não volta a pedir.
            self.state = WsState::Waiting;
            return;
        }
        self.sync(ctx);
    }
}

/// Registra as classes de rede (cada uma com a sua feature).
pub fn register(ui: &mut Ui) {
    #[cfg(feature = "http")]
    {
        ui.register_class::<HttpClient>("System");
        ui.register_class::<events::EventStreamClient>("System");
        ui.register_class::<AylisHttpProvider>("Providers");
    }
    #[cfg(feature = "websocket")]
    {
        ui.register_class::<WebSocketClient>("System");
        ui.register_class::<AylisWebSocketProvider>("Providers");
    }
    let _ = ui;
}
