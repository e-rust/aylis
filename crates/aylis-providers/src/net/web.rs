//! A rede do Aylis no navegador: o `fetch` e o `WebSocket` do próprio navegador. O que ele não
//! deixa o app controlar fica documentado: os cabeçalhos da abertura do WebSocket, quantos
//! redirecionamentos seguir (o navegador segue até 20, ou nenhum com `max_redirects: 0`), o
//! proxy (o `proxy` do pedido não muda nada: vale o do navegador) e o CORS e o conteúdo misto,
//! que são do navegador.

// Com uma feature só, a outra metade fica sem uso.
#![cfg_attr(not(all(feature = "http", feature = "websocket")), allow(dead_code, unused_imports))]

use std::cell::RefCell;
use std::rc::Rc;

use aylis_core::providers::{WebSocketConnection, WebSocketEvent, WebSocketEvents, WebSocketRequest};
#[cfg(feature = "http")]
use super::{Done, HttpError, HttpErrorKind};
#[cfg(feature = "http")]
use aylis_core::providers::{HttpRequest, HttpResponse, HttpStream, HttpStreamEvent, HttpStreamEvents};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

fn describe(e: &JsValue) -> String {
    e.as_string().or_else(|| js_sys::Reflect::get(e, &"message".into()).ok().and_then(|m| m.as_string())).unwrap_or_else(|| format!("{e:?}"))
}

/// Roda `f` daqui a `ms` milissegundos (o `setTimeout` da janela).
fn later(ms: u32, f: impl FnOnce() + 'static) {
    if let Some(window) = web_sys::window() {
        let cb = Closure::once_into_js(f);
        let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), i32::try_from(ms).unwrap_or(i32::MAX));
    }
}

// Os `AbortController` dos pedidos com cancelamento, pelo número: o gancho do cancelamento pede
// `Send` e leva só o número (o navegador tem uma thread só, e o gancho roda nela).
#[cfg(feature = "http")]
thread_local! {
    static ABORTS: std::cell::RefCell<std::collections::HashMap<u64, web_sys::AbortController>> = Default::default();
}

/// Tira o controlador do mapa quando o pedido acaba.
#[cfg(feature = "http")]
struct AbortEntry(u64);

#[cfg(feature = "http")]
impl Drop for AbortEntry {
    fn drop(&mut self) {
        ABORTS.with(|m| m.borrow_mut().remove(&self.0));
    }
}

#[cfg(feature = "http")]
pub(super) fn fetch(request: HttpRequest, done: Done) {
    wasm_bindgen_futures::spawn_local(async move { done(run(request).await) });
}

#[cfg(feature = "http")]
/// O navegador não diz se foi a rede, o certificado ou o CORS.
#[cfg(feature = "http")]
fn failed(e: &JsValue) -> HttpError {
    HttpError::new(HttpErrorKind::Network, format!("HTTP: {}", describe(e)))
}

#[cfg(feature = "http")]
fn unsaved(message: String) -> HttpError {
    HttpError::new(HttpErrorKind::File, message)
}

#[cfg(feature = "http")]
async fn run(request: HttpRequest) -> Result<HttpResponse, HttpError> {
    let (window, init) = prepare(&request).map_err(HttpError::invalid)?;
    let abort = web_sys::AbortController::new().map_err(|e| failed(&e))?;
    init.set_signal(Some(&abort.signal()));
    let timed_out = Rc::new(std::cell::Cell::new(false));
    if request.timeout_ms > 0 {
        let (abort, flag) = (abort.clone(), timed_out.clone());
        later(request.timeout_ms, move || {
            flag.set(true);
            abort.abort();
        });
    }
    // O cancelamento aborta o `fetch` (o pedido e a leitura do corpo).
    let _entry = request.cancel.as_ref().map(|cancel| {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let number = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        ABORTS.with(|m| m.borrow_mut().insert(number, abort.clone()));
        cancel.on_cancel(move || {
            if let Some(a) = ABORTS.with(|m| m.borrow_mut().remove(&number)) {
                a.abort();
            }
        });
        AbortEntry(number)
    });
    let cancelled = || request.cancel.as_ref().is_some_and(|c| c.is_cancelled());
    let timeout_error = || if cancelled() { HttpError::cancelled() } else { HttpError::new(HttpErrorKind::Timeout, format!("HTTP: prazo esgotado ({} ms)", request.timeout_ms)) };
    let promise = window.fetch_with_str_and_init(&request.url, &init);
    let response = match wasm_bindgen_futures::JsFuture::from(promise).await {
        Ok(r) => r,
        Err(_) if timed_out.get() || cancelled() => return Err(timeout_error()),
        Err(e) => return Err(failed(&e)),
    };
    let response: web_sys::Response = response.dyn_into().map_err(|_| HttpError::new(HttpErrorKind::Other, "HTTP: resposta inválida"))?;
    let limit = request.response_limit();
    let out_headers = headers_of(&response);
    if let Some(len) = out_headers.iter().find(|(k, _)| k == "content-length").and_then(|(_, v)| v.parse::<u64>().ok()) {
        if len > limit {
            abort.abort();
            return Err(HttpError::too_large(limit));
        }
    }
    // Para gravar: os bytes ficam com o navegador (um `Blob`), sem passar pela memória do app.
    if let Some(path) = request.save_to.as_deref().filter(|_| response.ok()) {
        let blob = match wasm_bindgen_futures::JsFuture::from(response.blob().map_err(|e| failed(&e))?).await {
            Ok(b) => web_sys::Blob::from(b),
            Err(_) if timed_out.get() || cancelled() => return Err(timeout_error()),
            Err(e) => return Err(failed(&e)),
        };
        if blob.size() > limit as f64 {
            return Err(HttpError::too_large(limit));
        }
        let name = download(&blob, path).map_err(unsaved)?;
        // O navegador grava sozinho: o progresso só no fim.
        if let Some(sink) = &request.on_progress {
            let size = blob.size() as u64;
            sink.call(size, size);
        }
        return Ok(HttpResponse { status: response.status(), headers: out_headers, body: Vec::new(), url: response.url(), file: Some(name) });
    }
    if let Some(sink) = &request.on_progress {
        let body = read_with_progress(&response, &out_headers, limit, sink, &abort).await.map_err(|e| match e {
            _ if timed_out.get() || cancelled() => timeout_error(),
            Some(e) => failed(&e),
            None => HttpError::too_large(limit),
        })?;
        return Ok(HttpResponse { status: response.status(), headers: out_headers, body, url: response.url(), file: None });
    }
    let buffer = match wasm_bindgen_futures::JsFuture::from(response.array_buffer().map_err(|e| failed(&e))?).await {
        Ok(b) => b,
        Err(_) if timed_out.get() || cancelled() => return Err(timeout_error()),
        Err(e) => return Err(failed(&e)),
    };
    let bytes = js_sys::Uint8Array::new(&buffer);
    if u64::from(bytes.length()) > limit {
        return Err(HttpError::too_large(limit));
    }
    Ok(HttpResponse { status: response.status(), headers: out_headers, body: bytes.to_vec(), url: response.url(), file: None })
}

/// Lê o corpo aos poucos (o leitor do `ReadableStream`), avisando o progresso no máximo a cada
/// 100 ms e uma vez no fim. O erro `None` é o limite do tamanho.
#[cfg(feature = "http")]
async fn read_with_progress(response: &web_sys::Response, headers: &[(String, String)], limit: u64, sink: &aylis_core::providers::HttpOnProgress, abort: &web_sys::AbortController) -> Result<Vec<u8>, Option<JsValue>> {
    let header = |name: &str| headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.trim());
    // Comprimido, o `content-length` é o tamanho na rede, menor que o que o leitor entrega.
    let compressed = header("content-encoding").is_some_and(|e| !e.is_empty() && !e.eq_ignore_ascii_case("identity"));
    let total = if compressed { 0 } else { header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0) };
    let mut bytes = Vec::new();
    if let Some(body) = response.body() {
        let reader: web_sys::ReadableStreamDefaultReader = body.get_reader().dyn_into().map_err(|e| Some(JsValue::from(e)))?;
        let mut last: Option<f64> = None;
        loop {
            let chunk = wasm_bindgen_futures::JsFuture::from(reader.read()).await.map_err(Some)?;
            if js_sys::Reflect::get(&chunk, &"done".into()).map_err(Some)?.is_truthy() {
                break;
            }
            let part = js_sys::Uint8Array::new(&js_sys::Reflect::get(&chunk, &"value".into()).map_err(Some)?);
            bytes.extend_from_slice(&part.to_vec());
            if bytes.len() as u64 > limit {
                abort.abort();
                return Err(None);
            }
            let now = js_sys::Date::now();
            if last.is_none_or(|t| now - t >= 100.0) {
                last = Some(now);
                sink.call(bytes.len() as u64, total);
            }
        }
    }
    sink.call(bytes.len() as u64, bytes.len() as u64);
    Ok(bytes)
}

/// Entrega `blob` como um download do navegador. Uma página não escolhe a pasta: vale só o nome do
/// arquivo, e é ele que volta.
#[cfg(feature = "http")]
fn download(blob: &web_sys::Blob, path: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let path = path.to_string_lossy();
    let name = path.rsplit(['/', '\\']).next().filter(|n| !n.is_empty()).ok_or("HTTP: falta o nome do arquivo")?;
    let document = web_sys::window().and_then(|w| w.document()).ok_or("HTTP: sem documento")?;
    let link: web_sys::HtmlAnchorElement = document.create_element("a").map_err(|e| describe(&e))?.unchecked_into();
    let url = web_sys::Url::create_object_url_with_blob(blob).map_err(|e| describe(&e))?;
    link.set_href(&url);
    link.set_download(name);
    // Fora da página, alguns navegadores não baixam.
    let body = document.body().ok_or("HTTP: sem documento")?;
    let _ = body.append_child(&link);
    link.click();
    link.remove();
    // O navegador ainda lê o endereço depois do clique.
    later(60_000, move || {
        let _ = web_sys::Url::revoke_object_url(&url);
    });
    Ok(name.into())
}

/// O corpo que um provedor do app devolveu, gravado como um download.
#[cfg(feature = "http")]
pub(super) fn save(body: &[u8], path: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(body));
    let blob = web_sys::Blob::new_with_u8_array_sequence(&parts).map_err(|e| describe(&e))?;
    download(&blob, path)
}

/// O pedido do `fetch`: o método, os cabeçalhos, o corpo e as regras do app.
#[cfg(feature = "http")]
fn prepare(request: &HttpRequest) -> Result<(web_sys::Window, web_sys::RequestInit), String> {
    let window = web_sys::window().ok_or("HTTP: sem window")?;
    let init = web_sys::RequestInit::new();
    init.set_method(&request.method);
    let headers = web_sys::Headers::new().map_err(|e| describe(&e))?;
    for (k, v) in &request.headers {
        headers.set(k, v).map_err(|e| format!("HTTP: cabeçalho '{k}': {}", describe(&e)))?;
    }
    init.set_headers(&headers);
    if !request.body.is_empty() {
        let body = js_sys::Uint8Array::from(request.body.as_slice());
        init.set_body(&body);
    }
    // Credenciais só para o mesmo site (o padrão do navegador), nunca para outro.
    init.set_credentials(web_sys::RequestCredentials::SameOrigin);
    init.set_redirect(if request.max_redirects == 0 { web_sys::RequestRedirect::Manual } else { web_sys::RequestRedirect::Follow });
    Ok((window, init))
}

#[cfg(feature = "http")]
fn headers_of(response: &web_sys::Response) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Ok(Some(iter)) = js_sys::try_iter(&response.headers()) {
        for pair in iter.flatten() {
            let pair = js_sys::Array::from(&pair);
            if let (Some(k), Some(v)) = (pair.get(0).as_string(), pair.get(1).as_string()) {
                out.push((k.to_ascii_lowercase(), v));
            }
        }
    }
    out
}

/// Uma resposta lida aos poucos: soltar aborta o `fetch`.
#[cfg(feature = "http")]
struct WebStream(Rc<Reading>);

#[cfg(feature = "http")]
#[derive(Default)]
struct Reading {
    abort: Option<web_sys::AbortController>,
    closed: std::cell::Cell<bool>,
    /// Muda a cada pedaço: o prazo armado antes dele não vale mais.
    turn: std::cell::Cell<u64>,
    timed_out: std::cell::Cell<bool>,
}

#[cfg(feature = "http")]
impl Reading {
    /// Aborta se nada novo chegar em `ms` (0: sem prazo).
    fn arm(self: &Rc<Self>, ms: u32) {
        let turn = self.turn.get() + 1;
        self.turn.set(turn);
        if ms == 0 {
            return;
        }
        let this = self.clone();
        later(ms, move || {
            if this.turn.get() == turn && !this.closed.get() {
                this.timed_out.set(true);
                this.stop();
            }
        });
    }

    fn stop(&self) {
        if let Some(abort) = &self.abort {
            abort.abort();
        }
    }
}

#[cfg(feature = "http")]
impl HttpStream for WebStream {}

#[cfg(feature = "http")]
impl Drop for WebStream {
    fn drop(&mut self) {
        self.0.closed.set(true);
        self.0.stop();
    }
}

#[cfg(feature = "http")]
pub(super) fn stream(request: HttpRequest, idle_ms: u32, mut events: HttpStreamEvents) -> Box<dyn HttpStream> {
    let reading = Rc::new(Reading { abort: web_sys::AbortController::new().ok(), ..Default::default() });
    let state = reading.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let reason = match read_stream(&request, idle_ms, &state, &mut events).await {
            _ if state.timed_out.get() => "HTTP: prazo esgotado sem resposta do servidor".to_string(),
            Ok(()) => String::new(),
            Err(e) => format!("HTTP: {}", describe(&e)),
        };
        if !state.closed.replace(true) {
            // Quem lê pode ter pedido para parar com o servidor ainda mandando.
            state.stop();
            events(HttpStreamEvent::Closed { reason });
        }
    });
    Box::new(WebStream(reading))
}

#[cfg(feature = "http")]
async fn read_stream(request: &HttpRequest, idle_ms: u32, state: &Rc<Reading>, events: &mut HttpStreamEvents) -> Result<(), JsValue> {
    let (window, init) = prepare(request)?;
    if let Some(abort) = &state.abort {
        init.set_signal(Some(&abort.signal()));
    }
    state.arm(request.timeout_ms);
    let response: web_sys::Response = wasm_bindgen_futures::JsFuture::from(window.fetch_with_str_and_init(&request.url, &init)).await?.dyn_into()?;
    state.arm(idle_ms);
    if state.closed.get() || !events(HttpStreamEvent::Open { status: response.status(), headers: headers_of(&response) }) {
        return Ok(());
    }
    let Some(body) = response.body() else { return Ok(()) };
    let reader: web_sys::ReadableStreamDefaultReader = body.get_reader().dyn_into()?;
    loop {
        let chunk = wasm_bindgen_futures::JsFuture::from(reader.read()).await?;
        state.arm(idle_ms);
        if js_sys::Reflect::get(&chunk, &"done".into())?.is_truthy() {
            return Ok(());
        }
        let bytes = js_sys::Uint8Array::new(&js_sys::Reflect::get(&chunk, &"value".into())?).to_vec();
        if state.closed.get() || !events(HttpStreamEvent::Data(bytes)) {
            return Ok(());
        }
    }
}

/// Uma conexão do `WebSocket` do navegador (os handlers vivem com ela).
struct WebWs {
    socket: web_sys::WebSocket,
    _handlers: Vec<Closure<dyn FnMut(JsValue)>>,
}

impl Drop for WebWs {
    fn drop(&mut self) {
        self.socket.set_onopen(None);
        self.socket.set_onmessage(None);
        self.socket.set_onerror(None);
        self.socket.set_onclose(None);
        let _ = self.socket.close();
    }
}

impl WebSocketConnection for WebWs {
    fn send_text(&mut self, text: &str) -> Result<(), String> {
        self.socket.send_with_str(text).map_err(|e| format!("WebSocket: {}", describe(&e)))
    }

    fn send_binary(&mut self, data: &[u8]) -> Result<(), String> {
        self.socket.send_with_u8_array(data).map_err(|e| format!("WebSocket: {}", describe(&e)))
    }

    fn close(&mut self, code: u16, reason: &str) {
        // O navegador só aceita 1000 ou 3000-4999 do app.
        let code = if code == 1000 || (3000..5000).contains(&code) { code } else { 1000 };
        let _ = self.socket.close_with_code_and_reason(code, reason);
    }
}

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

pub(super) fn websocket(request: WebSocketRequest, events: WebSocketEvents) -> Box<dyn WebSocketConnection> {
    let events = Rc::new(RefCell::new(events));
    let emit = {
        let events = events.clone();
        move |e: WebSocketEvent| {
            if let Ok(mut f) = events.try_borrow_mut() {
                f(e);
            }
        }
    };
    let protocols = js_sys::Array::new();
    for p in &request.protocols {
        protocols.push(&JsValue::from_str(p));
    }
    let socket = match web_sys::WebSocket::new_with_str_sequence(&request.url, &protocols) {
        Ok(s) => s,
        Err(e) => {
            let reason = format!("WebSocket: {}", describe(&e));
            emit(WebSocketEvent::Error(reason.clone()));
            emit(WebSocketEvent::Closed { code: 1006, reason });
            return Box::new(Failed);
        }
    };
    socket.set_binary_type(web_sys::BinaryType::Arraybuffer);
    let limit = request.message_limit();
    let mut handlers: Vec<Closure<dyn FnMut(JsValue)>> = Vec::new();
    {
        let (emit, s) = (emit.clone(), socket.clone());
        let on = Closure::<dyn FnMut(JsValue)>::new(move |_: JsValue| emit(WebSocketEvent::Open { protocol: s.protocol() }));
        socket.set_onopen(Some(on.as_ref().unchecked_ref()));
        handlers.push(on);
    }
    {
        let (emit, s) = (emit.clone(), socket.clone());
        let on = Closure::<dyn FnMut(JsValue)>::new(move |e: JsValue| {
            let Ok(e) = e.dyn_into::<web_sys::MessageEvent>() else { return };
            let data = e.data();
            let size = data.as_string().map(|t| t.len() as u64).unwrap_or_else(|| data.dyn_ref::<js_sys::ArrayBuffer>().map_or(0, |b| u64::from(b.byte_length())));
            if size > limit {
                emit(WebSocketEvent::Error(format!("WebSocket: mensagem maior que o limite ({limit} bytes)")));
                let _ = s.close_with_code_and_reason(1009, "");
                return;
            }
            match data.as_string() {
                Some(text) => emit(WebSocketEvent::Text(text)),
                None => emit(WebSocketEvent::Binary(js_sys::Uint8Array::new(&data).to_vec())),
            }
        });
        socket.set_onmessage(Some(on.as_ref().unchecked_ref()));
        handlers.push(on);
    }
    {
        let emit = emit.clone();
        let on = Closure::<dyn FnMut(JsValue)>::new(move |_: JsValue| emit(WebSocketEvent::Error("WebSocket: falha na conexão".into())));
        socket.set_onerror(Some(on.as_ref().unchecked_ref()));
        handlers.push(on);
    }
    {
        let emit = emit.clone();
        let on = Closure::<dyn FnMut(JsValue)>::new(move |e: JsValue| {
            let (code, reason) = e.dyn_into::<web_sys::CloseEvent>().map(|c| (c.code(), c.reason())).unwrap_or((1006, String::new()));
            emit(WebSocketEvent::Closed { code, reason });
        });
        socket.set_onclose(Some(on.as_ref().unchecked_ref()));
        handlers.push(on);
    }
    if request.connect_timeout_ms > 0 {
        let s = socket.clone();
        later(request.connect_timeout_ms, move || {
            if s.ready_state() == web_sys::WebSocket::CONNECTING {
                emit(WebSocketEvent::Error("WebSocket: prazo esgotado ao abrir".into()));
                let _ = s.close();
            }
        });
    }
    Box::new(WebWs { socket, _handlers: handlers })
}
