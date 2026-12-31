//! O `HttpClient` e o `WebSocketClient` contra servidores de teste em 127.0.0.1: o pedido com
//! método, cabeçalhos e corpo; os redirecionamentos (sem levar o `Authorization` para outro
//! host); os limites (tamanho, prazo, esquema); a conexão WebSocket, as mensagens e a reconexão.
//! O teste faz o papel do laço da janela (`process_posted` e `advance`).

use std::cell::RefCell;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use aylis_core::providers::HttpRequest;
use aylis_core::{EventValue, PropValue, Ui};
use aylis_providers::net::{HttpClient, HttpResult, WebSocketClient, WebSocketClose};
use serde_json::{Value, json};

// ---------------------------------------------------------------------------
// O servidor HTTP de teste

struct Req {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

fn read_req(stream: &mut TcpStream) -> Option<Req> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let (method, path) = (parts.next()?.to_string(), parts.next()?.to_string());
    let mut headers = Vec::new();
    loop {
        let mut h = String::new();
        reader.read_line(&mut h).ok()?;
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
    }
    let len: usize = headers.iter().find(|(k, _)| k == "content-length").and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
    let mut body = vec![0; len];
    reader.read_exact(&mut body).ok()?;
    Some(Req { method, path, headers, body })
}

fn reply(stream: &mut TcpStream, status: &str, extra: &str, body: &[u8]) {
    let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n", body.len());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

/// Um servidor HTTP em 127.0.0.1: `/echo` devolve o pedido em JSON, `/status/N` o status N,
/// `/redirect` manda (302) para `/echo`, `/away` manda para `/echo` em `localhost` (outro host),
/// `/big` 5000 bytes, `/slow` demora 3 s.
fn http_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            std::thread::spawn(move || {
                let Some(req) = read_req(&mut stream) else { return };
                let path = req.path.clone();
                match path.as_str() {
                    "/echo" => {
                        let headers: serde_json::Map<String, Value> = req.headers.iter().map(|(k, v)| (k.clone(), Value::String(v.clone()))).collect();
                        let body = json!({ "method": req.method, "headers": headers, "body": String::from_utf8_lossy(&req.body) }).to_string();
                        reply(&mut stream, "200 OK", "Content-Type: application/json\r\n", body.as_bytes());
                    }
                    "/redirect" => reply(&mut stream, "302 Found", "Location: /echo\r\n", b""),
                    "/away" => reply(&mut stream, "307 Temporary Redirect", &format!("Location: http://localhost:{port}/echo\r\n"), b""),
                    "/loop" => reply(&mut stream, "302 Found", "Location: /loop\r\n", b""),
                    "/big" => reply(&mut stream, "200 OK", "", &[b'x'; 5000]),
                    "/slow" => {
                        std::thread::sleep(Duration::from_secs(3));
                        reply(&mut stream, "200 OK", "", b"tarde");
                    }
                    p if p.starts_with("/status/") => reply(&mut stream, &format!("{} X", &p[8..]), "", b"status"),
                    _ => reply(&mut stream, "404 Not Found", "", b""),
                }
            });
        }
    });
    port
}

// ---------------------------------------------------------------------------
// O app de teste

fn app(component: Value) -> (Ui, aylis_core::ComponentId) {
    let mut ui = Ui::new();
    aylis_providers::register(&mut ui);
    aylis_controls::register(&mut ui);
    let name = component["name"].as_str().unwrap().to_string();
    let layout = json!({ "aylis": 1, "root": { "class": "Form", "name": "frmRede", "children": [component] } });
    aylis_json::load_value(&mut ui, &layout, None).unwrap();
    let id = ui.find(&name).unwrap();
    (ui, id)
}

/// Os eventos (nome e texto) que o componente disparou.
fn record(ui: &mut Ui, id: aylis_core::ComponentId, events: &[&'static str]) -> Rc<RefCell<Vec<(String, String)>>> {
    let log = Rc::new(RefCell::new(Vec::new()));
    for &event in events {
        let log = log.clone();
        ui.on(id, event, move |_, _, args| log.borrow_mut().push((event.to_string(), args.text().unwrap_or_default().to_string())));
    }
    log
}

/// Roda o laço até `done` (ou o prazo).
fn pump_until(ui: &mut Ui, secs: f64, mut done: impl FnMut(&mut Ui) -> bool) {
    let start = Instant::now();
    while !done(ui) {
        assert!(start.elapsed().as_secs_f64() < secs, "o evento não chegou em {secs} s");
        ui.process_posted();
        std::thread::sleep(Duration::from_millis(5));
        ui.advance(0.005);
    }
}

fn http_result(text: &str) -> HttpResult {
    HttpResult::from_args(&aylis_core::EventArgs::Text(text.into())).unwrap()
}

fn request(ui: &mut Ui, id: aylis_core::ComponentId, args: Vec<PropValue>, log: &Rc<RefCell<Vec<(String, String)>>>) -> (String, HttpResult) {
    let before = log.borrow().len();
    let number = ui.invoke(id, "request", &args).unwrap();
    pump_until(ui, 10.0, |_| log.borrow().len() > before);
    let (event, text) = log.borrow()[before].clone();
    let r = http_result(&text);
    assert_eq!(PropValue::Int(r.request), number);
    (event, r)
}

fn s(v: &str) -> PropValue {
    PropValue::String(v.into())
}

#[test]
fn the_http_client_sends_method_headers_and_body() {
    let port = http_server();
    let (mut ui, id) = app(json!({
        "class": "HttpClient", "name": "httpApi", "base_url": format!("http://127.0.0.1:{port}"),
        "headers": [{ "name": "Accept", "value": "application/json" }]
    }));
    let log = record(&mut ui, id, &["on_response", "on_error"]);

    let (event, r) = request(&mut ui, id, vec![s("POST"), s("/echo"), s(r#"{"usuario":"ana"}"#), s(r#"{"Authorization": "Bearer abc", "Content-Type": "application/json"}"#)], &log);
    assert_eq!(event, "on_response");
    assert_eq!((r.status, r.ok, r.content_type.as_str()), (200, true, "application/json"));
    let echo = r.json();
    assert_eq!(echo["method"], "POST");
    assert_eq!(echo["headers"]["authorization"], "Bearer abc");
    assert_eq!(echo["headers"]["accept"], "application/json", "os cabeçalhos do componente vão junto");
    assert_eq!(echo["body"], r#"{"usuario":"ana"}"#);
    assert!(!ui.get::<HttpClient>(id).unwrap().busy());

    // Um 404 é resposta, não falha.
    let (event, r) = request(&mut ui, id, vec![s("GET"), s("status/404"), s(""), s("")], &log);
    assert_eq!((event.as_str(), r.status, r.ok), ("on_response", 404, false));

    // O `post_json` confere o JSON antes de mandar.
    assert!(ui.invoke(id, "post_json", &[s("/echo"), s("{não é json")]).is_err());
    // Um valor de cabeçalho não injeta outro cabeçalho.
    let (event, r) = request(&mut ui, id, vec![s("GET"), s("/echo"), s(""), s("{\"X-A\": \"1\\r\\nX-B: 2\"}")], &log);
    assert_eq!(event, "on_error");
    assert!(r.error.contains("quebra de linha"), "{}", r.error);
}

#[test]
fn redirects_are_followed_without_carrying_credentials_to_another_host() {
    let port = http_server();
    let (mut ui, id) = app(json!({ "class": "HttpClient", "name": "httpApi", "base_url": format!("http://127.0.0.1:{port}") }));
    let log = record(&mut ui, id, &["on_response", "on_error"]);

    // 302 de um POST: segue com GET, sem corpo (como o navegador).
    let (_, r) = request(&mut ui, id, vec![s("POST"), s("/redirect"), s("corpo"), s("Authorization: Bearer abc")], &log);
    assert_eq!(r.status, 200);
    assert!(r.url.ends_with("/echo"), "{}", r.url);
    assert_eq!(r.json()["method"], "GET");
    assert_eq!(r.json()["headers"]["authorization"], "Bearer abc", "mesmo host: o Authorization vai");

    // 307 para outro host (localhost): o método fica, o Authorization não vai.
    let (_, r) = request(&mut ui, id, vec![s("PUT"), s("/away"), s("x"), s("Authorization: Bearer abc")], &log);
    assert_eq!((r.status, r.json()["method"].as_str()), (200, Some("PUT")));
    assert!(r.json()["headers"].get("authorization").is_none(), "o Authorization não vai para outro host: {}", r.body);

    // Sem fim: para no limite e devolve o 302.
    let (_, r) = request(&mut ui, id, vec![s("GET"), s("/loop"), s(""), s("")], &log);
    assert_eq!(r.status, 302);

    // `max_redirects: 0`: a resposta 3xx volta como está.
    ui.set_prop(id, "max_redirects", 0u32).unwrap();
    let (_, r) = request(&mut ui, id, vec![s("GET"), s("/redirect"), s(""), s("")], &log);
    assert_eq!(r.status, 302);
}

#[test]
fn the_limits_hold() {
    let port = http_server();
    let (mut ui, id) = app(json!({ "class": "HttpClient", "name": "httpApi", "base_url": format!("http://127.0.0.1:{port}"), "max_response_size": 1000, "request_timeout": 400 }));
    let log = record(&mut ui, id, &["on_response", "on_error"]);

    let (event, r) = request(&mut ui, id, vec![s("GET"), s("/big"), s(""), s("")], &log);
    assert_eq!(event, "on_error");
    assert!(r.error.contains("limite"), "{}", r.error);

    let started = Instant::now();
    let (event, r) = request(&mut ui, id, vec![s("GET"), s("/slow"), s(""), s("")], &log);
    assert_eq!(event, "on_error");
    assert!(r.error.contains("prazo"), "{}", r.error);
    assert!(started.elapsed() < Duration::from_secs(2), "o prazo cortou antes da resposta");

    // http:// sem TLS só para este computador.
    let (event, r) = request(&mut ui, id, vec![s("GET"), s("http://example.com/"), s(""), s("")], &log);
    assert_eq!(event, "on_error");
    assert!(r.error.contains("sem TLS"), "{}", r.error);
    let (event, r) = request(&mut ui, id, vec![s("GET"), s("ftp://example.com/"), s(""), s("")], &log);
    assert!(event == "on_error" && r.error.contains("esquema"), "{}", r.error);
}

#[test]
fn a_cancelled_request_fires_nothing_and_fetch_is_async() {
    let port = http_server();
    let (mut ui, id) = app(json!({ "class": "HttpClient", "name": "httpApi", "base_url": format!("http://127.0.0.1:{port}") }));
    let log = record(&mut ui, id, &["on_response", "on_error"]);
    let n = ui.invoke(id, "get", &[s("/echo")]).unwrap();
    assert!(ui.get::<HttpClient>(id).unwrap().busy());
    ui.invoke(id, "cancel", &[n]).unwrap();
    assert!(!ui.get::<HttpClient>(id).unwrap().busy());

    // O `fetch` (Rust, async): a resposta no Future, sem os eventos.
    let got: Rc<RefCell<Option<Result<aylis_core::providers::HttpResponse, aylis_providers::net::HttpError>>>> = Rc::default();
    let future = HttpClient::fetch(&ui, id, HttpRequest::post("/echo").bearer("xyz").json_text(r#"{"a":1}"#));
    let form = ui.find("frmRede").unwrap();
    let out = got.clone();
    ui.spawn_local(form, future, move |_, r| *out.borrow_mut() = Some(r));
    pump_until(&mut ui, 10.0, |_| got.borrow().is_some());
    let r = got.borrow_mut().take().unwrap().unwrap();
    let echo: Value = serde_json::from_slice(&r.body).unwrap();
    assert_eq!((echo["method"].as_str(), echo["headers"]["authorization"].as_str(), echo["body"].as_str()), (Some("POST"), Some("Bearer xyz"), Some(r#"{"a":1}"#)));
    // O cancelado não disparou nada.
    std::thread::sleep(Duration::from_millis(100));
    ui.process_posted();
    assert!(log.borrow().is_empty(), "{:?}", log.borrow());
}

// ---------------------------------------------------------------------------
// WebSocket

/// Um servidor WebSocket em 127.0.0.1 que devolve cada mensagem (texto e binário); `"cai"` faz
/// ele derrubar a conexão (sem fechamento), `"tchau"` fecha com 4000. Conta as conexões.
fn ws_server() -> (u16, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let count = Arc::new(AtomicUsize::new(0));
    let c = count.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            c.fetch_add(1, Ordering::SeqCst);
            std::thread::spawn(move || {
                let callback = |req: &tungstenite::handshake::server::Request, mut resp: tungstenite::handshake::server::Response| {
                    if req.headers().get("sec-websocket-protocol").is_some_and(|p| p.to_str().unwrap_or_default().contains("chat")) {
                        resp.headers_mut().insert("Sec-WebSocket-Protocol", "chat".parse().unwrap());
                    }
                    Ok(resp)
                };
                let Ok(mut ws) = tungstenite::accept_hdr(stream, callback) else { return };
                loop {
                    match ws.read() {
                        Ok(tungstenite::Message::Text(t)) if t.as_str() == "cai" => return,
                        Ok(tungstenite::Message::Text(t)) if t.as_str() == "tchau" => {
                            let _ = ws.close(Some(tungstenite::protocol::CloseFrame { code: 4000.into(), reason: "fim".into() }));
                        }
                        Ok(m @ (tungstenite::Message::Text(_) | tungstenite::Message::Binary(_))) => {
                            let _ = ws.send(m);
                        }
                        Ok(_) => {}
                        Err(_) => return,
                    }
                }
            });
        }
    });
    (port, count)
}

fn has(log: &Rc<RefCell<Vec<(String, String)>>>, event: &str) -> usize {
    log.borrow().iter().filter(|(e, _)| e == event).count()
}

#[test]
fn the_websocket_client_talks_and_reconnects() {
    let (port, connections) = ws_server();
    let (mut ui, id) = app(json!({
        "class": "WebSocketClient", "name": "wsAlertas", "url": format!("ws://127.0.0.1:{port}/alertas"),
        "protocols": ["chat"], "active": true, "reconnect_delay": 100, "reconnect_max_delay": 400
    }));
    let log = record(&mut ui, id, &["on_open", "on_message", "on_binary", "on_close", "on_error"]);
    // Carregado com `active`: conecta na primeira volta do timer.
    pump_until(&mut ui, 10.0, |_| has(&log, "on_open") == 1);
    assert!(ui.get::<WebSocketClient>(id).unwrap().connected());

    assert_eq!(ui.invoke(id, "send", &[s("olá")]).unwrap(), PropValue::Bool(true));
    pump_until(&mut ui, 10.0, |_| has(&log, "on_message") == 1);
    assert!(log.borrow().contains(&("on_message".into(), "olá".into())));
    ui.invoke(id, "send_binary", &[s(&aylis_core::image::encode_base64(&[1, 2, 3]))]).unwrap();
    pump_until(&mut ui, 10.0, |_| has(&log, "on_binary") == 1);
    let bin = log.borrow().iter().find(|(e, _)| e == "on_binary").unwrap().1.clone();
    assert_eq!(aylis_core::image::decode_base64(&bin).unwrap(), vec![1, 2, 3]);

    // O servidor derruba: reconecta sozinho.
    ui.invoke(id, "send", &[s("cai")]).unwrap();
    pump_until(&mut ui, 10.0, |_| has(&log, "on_close") == 1);
    let close = log.borrow().iter().find(|(e, _)| e == "on_close").unwrap().1.clone();
    let close = WebSocketClose::from_args(&aylis_core::EventArgs::Text(close)).unwrap();
    assert!(close.reconnecting && close.retry_ms >= 100, "{close:?}");
    assert!(!ui.get::<WebSocketClient>(id).unwrap().connected());
    pump_until(&mut ui, 10.0, |_| has(&log, "on_open") == 2);
    assert_eq!(connections.load(Ordering::SeqCst), 2);

    // O servidor fecha com código: o código e o motivo chegam.
    ui.invoke(id, "send", &[s("tchau")]).unwrap();
    pump_until(&mut ui, 10.0, |_| has(&log, "on_close") == 2);
    let close = log.borrow().iter().filter(|(e, _)| e == "on_close").nth(1).unwrap().1.clone();
    let close = WebSocketClose::from_args(&aylis_core::EventArgs::Text(close)).unwrap();
    assert_eq!((close.code, close.reason.as_str(), close.reconnecting), (4000, "fim", true));
    pump_until(&mut ui, 10.0, |_| has(&log, "on_open") == 3);

    // O app desliga: fecha sem reconectar.
    ui.set_prop(id, "active", false).unwrap();
    pump_until(&mut ui, 10.0, |_| has(&log, "on_close") == 3);
    let close = log.borrow().iter().filter(|(e, _)| e == "on_close").nth(2).unwrap().1.clone();
    assert!(!WebSocketClose::from_args(&aylis_core::EventArgs::Text(close)).unwrap().reconnecting);
    for _ in 0..40 {
        ui.process_posted();
        ui.advance(0.05);
    }
    assert_eq!(has(&log, "on_open"), 3, "desligado não reconecta");
    assert!(ui.invoke(id, "send", &[s("x")]).is_err(), "fechado não manda");
}

/// A mensagem do app sai na hora (a conexão dormia até 50 ms antes de olhar a fila), uma grande chega
/// inteira, e o componente liberado fecha a conexão.
#[test]
fn the_websocket_client_sends_at_once_and_closes_when_freed() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let mut ws = tungstenite::accept(listener.accept().unwrap().0).unwrap();
        loop {
            match ws.read() {
                Ok(m @ (tungstenite::Message::Text(_) | tungstenite::Message::Binary(_))) => ws.send(m).unwrap(),
                Ok(tungstenite::Message::Close(frame)) => return frame.map(|f| u16::from(f.code)),
                Ok(_) => {}
                Err(e) => panic!("sem fechamento: {e}"),
            }
        }
    });
    let (mut ui, id) = app(json!({ "class": "WebSocketClient", "name": "ws", "url": format!("ws://127.0.0.1:{port}"), "active": true, "auto_reconnect": false }));
    let log = record(&mut ui, id, &["on_open", "on_message", "on_binary"]);
    pump_until(&mut ui, 10.0, |_| has(&log, "on_open") == 1);
    let start = Instant::now();
    for i in 1..=40 {
        // A pausa põe a conexão para dormir entre uma e outra.
        std::thread::sleep(Duration::from_millis(3));
        ui.invoke(id, "send", &[s("oi")]).unwrap();
        while has(&log, "on_message") < i && start.elapsed() < Duration::from_secs(10) {
            ui.process_posted();
            std::thread::yield_now();
        }
    }
    assert!(start.elapsed() < Duration::from_millis(900), "40 idas e voltas em {:?}", start.elapsed());
    let big = vec![7u8; 3_000_000];
    ui.invoke(id, "send_binary", &[s(&aylis_core::image::encode_base64(&big))]).unwrap();
    pump_until(&mut ui, 10.0, |_| has(&log, "on_binary") == 1);
    assert_eq!(aylis_core::image::decode_base64(&log.borrow().last().unwrap().1).unwrap().len(), big.len());
    ui.free(id);
    ui.process_posted();
    assert_eq!(server.join().unwrap(), Some(1001));
}

#[test]
fn the_websocket_client_backs_off_and_refuses_insecure_urls() {
    // Nada ouvindo na porta: falha, espera crescente.
    let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let (mut ui, id) = app(json!({
        "class": "WebSocketClient", "name": "wsNada", "url": format!("ws://127.0.0.1:{free}/"),
        "reconnect_delay": 100, "reconnect_max_delay": 250, "connect_timeout": 1000
    }));
    let log = record(&mut ui, id, &["on_open", "on_close", "on_error"]);
    ui.invoke(id, "connect", &[]).unwrap();
    pump_until(&mut ui, 15.0, |_| has(&log, "on_close") >= 3);
    let delays: Vec<i64> = log.borrow().iter().filter(|(e, _)| e == "on_close").map(|(_, t)| WebSocketClose::from_args(&aylis_core::EventArgs::Text(t.clone())).unwrap().retry_ms).collect();
    assert_eq!(&delays[..3], &[100, 200, 250], "dobra até o máximo");
    assert!(has(&log, "on_error") >= 3);
    ui.invoke(id, "disconnect", &[]).unwrap();

    // ws:// para fora deste computador: recusado sem tentar.
    let (mut ui, id) = app(json!({ "class": "WebSocketClient", "name": "wsFora", "url": "ws://example.com/x", "auto_reconnect": false }));
    let log = record(&mut ui, id, &["on_close", "on_error"]);
    ui.invoke(id, "connect", &[]).unwrap();
    pump_until(&mut ui, 5.0, |_| has(&log, "on_close") == 1);
    assert!(log.borrow().iter().any(|(e, t)| e == "on_error" && t.contains("sem TLS")), "{:?}", log.borrow());
}

/// Issue 6 do GitHub: o `download` grava num arquivo, sem o corpo na memória; a resposta de erro e
/// a que passa do limite não deixam arquivo.
#[test]
fn the_download_goes_to_the_file() {
    let port = http_server();
    let (mut ui, id) = app(json!({ "class": "HttpClient", "name": "httpApi", "base_url": format!("http://127.0.0.1:{port}") }));
    let log = record(&mut ui, id, &["on_response", "on_error"]);
    let dir = std::env::temp_dir().join(format!("aylis-download-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("dados/grande.json");
    let download = |ui: &mut Ui, url: &str| {
        let before = log.borrow().len();
        ui.invoke(id, "download", &[s(url), s(&path.to_string_lossy())]).unwrap();
        pump_until(ui, 10.0, |_| log.borrow().len() > before);
        let (event, text) = log.borrow()[before].clone();
        (event, http_result(&text))
    };
    let files = || std::fs::read_dir(dir.join("dados")).map(|d| d.count()).unwrap_or(0);

    let (event, r) = download(&mut ui, "/status/404");
    assert_eq!((event.as_str(), r.status, r.body.as_str(), r.file.as_str()), ("on_response", 404, "status", ""));
    assert_eq!(files(), 0);

    let (event, r) = download(&mut ui, "/big");
    assert_eq!((event.as_str(), r.ok, r.body.as_str(), r.file.as_str()), ("on_response", true, "", &*path.to_string_lossy()));
    assert_eq!(std::fs::read(&path).unwrap(), [b'x'; 5000]);
    assert_eq!(files(), 1, "nenhum .part sobrou");

    // Acima do limite: erro, e o arquivo de antes continua inteiro.
    ui.set_prop(id, "max_response_size", 1000i64).unwrap();
    let (event, r) = download(&mut ui, "/big");
    assert_eq!(event, "on_error");
    assert!(r.error.contains("limite"), "{}", r.error);
    assert_eq!((std::fs::read(&path).unwrap().len(), files()), (5000, 1));
    assert!(ui.invoke(id, "download", &[s("/big"), s("")]).is_err(), "sem o arquivo");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Issue 17 do GitHub: com o `cancel_on_close`, a resposta que chega depois de o form fechar é
/// esquecida; sem ele, chega como antes.
#[test]
fn the_requests_are_dropped_when_the_form_closes() {
    for cancel in [true, false] {
        let port = http_server();
        let (mut ui, id) = app(json!({ "class": "HttpClient", "name": "httpApi", "base_url": format!("http://127.0.0.1:{port}"), "cancel_on_close": cancel }));
        let log = record(&mut ui, id, &["on_response", "on_error"]);
        let form = ui.root_of(id);
        // Outro form é o principal: o do pedido fecha sem encerrar o app.
        let main = ui.create("Form", None).unwrap();
        ui.show(main).unwrap();
        ui.show(form).unwrap();
        ui.invoke(id, "get", &[s("/echo")]).unwrap();
        assert!(ui.close(form));
        assert_eq!(ui.get::<HttpClient>(id).unwrap().busy(), !cancel);
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) && log.borrow().is_empty() && !(cancel && start.elapsed() > Duration::from_secs(1)) {
            ui.process_posted();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(log.borrow().len(), usize::from(!cancel), "cancel_on_close = {cancel}");
    }
}

// ---------------------------------------------------------------------------
// O proxy, o progresso e o pedido bloqueante

/// Um proxy HTTP mínimo em 127.0.0.1: aceita o `CONNECT`, guarda a linha dele e responde ele
/// mesmo ao pedido que vem pelo túnel (com `pelo proxy`), sem ir a lugar nenhum.
fn fake_proxy() -> (u16, Arc<std::sync::Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let log = log.clone();
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).unwrap_or(0) == 0 || h.trim().is_empty() {
                        break;
                    }
                }
                log.lock().unwrap().push(first.trim().to_string());
                let _ = stream.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n");
                // O pedido de dentro do túnel.
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).unwrap_or(0) == 0 || h.trim().is_empty() {
                        break;
                    }
                }
                log.lock().unwrap().push(line.trim().to_string());
                reply(&mut stream, "200 OK", "", b"pelo proxy");
            });
        }
    });
    (port, seen)
}

/// Um servidor que manda 300 000 bytes em 6 partes, uma a cada 150 ms: `/sized` com o
/// `Content-Length`, `/unsized` sem ele (o fim é o fechamento da conexão).
fn slow_body_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            std::thread::spawn(move || {
                let Some(req) = read_req(&mut stream) else { return };
                let head = if req.path == "/sized" { "HTTP/1.1 200 OK\r\nContent-Length: 300000\r\nConnection: close\r\n\r\n" } else { "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n" };
                let _ = stream.write_all(head.as_bytes());
                for _ in 0..6 {
                    let _ = stream.write_all(&[b'p'; 50_000]);
                    let _ = stream.flush();
                    std::thread::sleep(Duration::from_millis(150));
                }
            });
        }
    });
    port
}

#[test]
fn the_proxy_is_the_system_one_by_default_and_custom_goes_through_the_address() {
    use aylis_providers::net::HttpProxy;
    let port = http_server();
    let (proxy_port, seen) = fake_proxy();
    let (mut ui, id) = app(json!({ "class": "HttpClient", "name": "httpApi", "base_url": format!("http://127.0.0.1:{port}") }));
    assert_eq!(ui.get::<HttpClient>(id).unwrap().proxy, HttpProxy::System);
    assert_eq!(ui.get_prop(id, "proxy").unwrap(), PropValue::Enum("system".into()));
    let log = record(&mut ui, id, &["on_response", "on_error"]);

    // `none`: direto ao servidor, mesmo com um `proxy_url` posto.
    ui.set_prop(id, "proxy", PropValue::Enum("none".into())).unwrap();
    ui.set_prop(id, "proxy_url", s(&format!("http://127.0.0.1:{proxy_port}"))).unwrap();
    let (event, r) = request(&mut ui, id, vec![s("GET"), s("/echo"), s(""), s("")], &log);
    assert_eq!((event.as_str(), r.status), ("on_response", 200));
    assert_eq!(r.json()["method"], "GET");
    assert!(seen.lock().unwrap().is_empty(), "o `none` não passou pelo proxy");

    // `custom`: pelo proxy, para um endereço onde não há ninguém (só o proxy responde).
    ui.set_prop(id, "proxy", PropValue::Enum("custom".into())).unwrap();
    let (event, r) = request(&mut ui, id, vec![s("GET"), s("http://127.0.0.1:1/x"), s(""), s("")], &log);
    assert_eq!((event.as_str(), r.status, r.body.as_str()), ("on_response", 200, "pelo proxy"), "{}", r.error);
    let lines = seen.lock().unwrap().clone();
    assert_eq!(lines.first().map(String::as_str), Some("CONNECT 127.0.0.1:1 HTTP/1.1"), "{lines:?}");
    assert!(lines.get(1).is_some_and(|l| l.starts_with("GET /x ")), "{lines:?}");

    // `custom` sem o endereço: erro, sem sair.
    ui.set_prop(id, "proxy_url", s("")).unwrap();
    let (event, r) = request(&mut ui, id, vec![s("GET"), s("/echo"), s(""), s("")], &log);
    assert_eq!(event, "on_error");
    assert!(r.error.contains("proxy_url"), "{}", r.error);
}

#[test]
fn the_progress_is_joined_and_the_last_one_has_the_total() {
    use aylis_providers::net::HttpProgress;
    let port = slow_body_server();
    let (mut ui, id) = app(json!({ "class": "HttpClient", "name": "httpApi", "base_url": format!("http://127.0.0.1:{port}") }));
    let log = record(&mut ui, id, &["on_progress", "on_response", "on_error"]);
    let dir = std::env::temp_dir().join(format!("aylis-http-progress-{}", std::process::id()));
    for (path, sized, download) in [("/sized", true, false), ("/unsized", false, false), ("/sized", true, true)] {
        log.borrow_mut().clear();
        let number = if download {
            ui.invoke(id, "download", &[s(path), s(&dir.join("corpo.bin").to_string_lossy())]).unwrap()
        } else {
            ui.invoke(id, "get", &[s(path)]).unwrap()
        };
        pump_until(&mut ui, 15.0, |_| log.borrow().iter().any(|(e, _)| e != "on_progress"));
        let log = log.borrow();
        let (last_event, last_text) = log.last().unwrap();
        assert_eq!(last_event, "on_response", "{last_text}");
        assert!(http_result(last_text).ok);
        let progress: Vec<HttpProgress> = log.iter().filter(|(e, _)| e == "on_progress").map(|(_, t)| HttpProgress::from_args(&aylis_core::EventArgs::Text(t.clone())).unwrap()).collect();
        assert!(progress.len() >= 2, "{path}: {progress:?}");
        // ~900 ms de resposta: no máximo ~10 por segundo, mais o do fim.
        assert!(progress.len() <= 12, "{path}: {} avisos", progress.len());
        assert!(progress.iter().all(|p| PropValue::Int(p.request) == number));
        assert!(progress.windows(2).all(|w| w[0].received <= w[1].received));
        let end = progress.last().unwrap();
        assert_eq!((end.received, end.total), (300_000, 300_000), "{path}");
        let middle = &progress[..progress.len() - 1];
        assert!(middle.iter().all(|p| p.total == if sized { 300_000 } else { 0 }), "{path}: {middle:?}");
        assert!(middle.iter().any(|p| p.received < 300_000), "{path}: chegou aos poucos: {middle:?}");
    }
    assert_eq!(std::fs::read(dir.join("corpo.bin")).unwrap().len(), 300_000);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn http_blocking_works_in_a_worker_thread() {
    use aylis_providers::net::http_blocking;
    let port = http_server();
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    let worker = std::thread::spawn(move || {
        let request = HttpRequest::post(format!("http://127.0.0.1:{port}/echo")).json_text(r#"{"a":1}"#).progress(move |received, total| {
            assert!(received <= total || total == 0);
            counted.fetch_add(1, Ordering::Relaxed);
        });
        http_blocking(request)
    });
    let r = worker.join().unwrap().unwrap();
    assert_eq!(r.status, 200);
    let echo: Value = serde_json::from_slice(&r.body).unwrap();
    assert_eq!((echo["method"].as_str(), echo["body"].as_str()), (Some("POST"), Some(r#"{"a":1}"#)));
    assert!(calls.load(Ordering::Relaxed) >= 1, "o aviso do fim");
    // As mesmas regras do componente: o limite, o esquema.
    let big = std::thread::spawn(move || http_blocking(HttpRequest::get(format!("http://127.0.0.1:{port}/big")).max_response_bytes(1000))).join().unwrap();
    assert!(big.unwrap_err().message.contains("limite"));
    assert!(http_blocking(HttpRequest::get("http://example.com/")).unwrap_err().message.contains("sem TLS"));
}

/// Pedido de um app de gravação: cancelar de outra thread fecha a conexão onde ela estiver
/// (esperando a resposta ou lendo o corpo), sem esperar o prazo.
#[test]
fn a_request_is_cancelled_from_another_thread() {
    use aylis_core::providers::{HTTP_CANCELLED, HttpCancel};
    use aylis_providers::net::http_blocking;
    let port = http_server();
    let slow_body = slow_body_server();
    for url in [format!("http://127.0.0.1:{port}/slow"), format!("http://127.0.0.1:{slow_body}/stream")] {
        let cancel = HttpCancel::new();
        let mut request = HttpRequest::get(url.clone());
        request.cancel = Some(cancel.clone());
        let started = std::time::Instant::now();
        let worker = std::thread::spawn(move || http_blocking(request));
        std::thread::sleep(Duration::from_millis(300));
        cancel.cancel();
        let result = worker.join().unwrap();
        assert_eq!(result.unwrap_err().message, HTTP_CANCELLED, "{url}");
        assert!(started.elapsed() < Duration::from_millis(800), "{url}: {:?}", started.elapsed());
    }
    // Já cancelado: nem sai.
    let cancel = HttpCancel::new();
    cancel.cancel();
    let mut request = HttpRequest::get(format!("http://127.0.0.1:{port}/echo"));
    request.cancel = Some(cancel);
    assert_eq!(std::thread::spawn(move || http_blocking(request)).join().unwrap().unwrap_err().message, HTTP_CANCELLED);
    // O pedido sem cancelamento segue no agente comum.
    let ok = std::thread::spawn(move || http_blocking(HttpRequest::get(format!("http://127.0.0.1:{port}/echo")))).join().unwrap();
    assert_eq!(ok.unwrap().status, 200);
}

/// O prazo de conectar vale sozinho: um endereço que não responde falha nele, sem esperar o
/// prazo do pedido inteiro.
#[test]
fn the_connect_timeout_is_separate_from_the_request_timeout() {
    use aylis_providers::net::http_blocking;
    let mut request = HttpRequest::get("https://10.255.255.1/");
    request.proxy = aylis_core::providers::HttpProxy::None;
    request.timeout_ms = 20_000;
    request.connect_timeout_ms = 400;
    let started = std::time::Instant::now();
    let error = std::thread::spawn(move || http_blocking(request)).join().unwrap().unwrap_err();
    assert!(started.elapsed() < Duration::from_secs(3), "{:?}: {error}", started.elapsed());
}
