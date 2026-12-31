//! O que cerca um pedido: quem chamou atrás de um proxy, o número dele, a resposta compactada, o
//! formulário com arquivos e a verificação de saúde.
#![cfg(feature = "server")]

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aylis_api::{ApiError, ApiFile, ApiRepeated, ApiResponse, ApiSaved, ApiServer, ApiSharedStore, model, register_route, set_shared_store};
use aylis_core::Ui;
use serde_json::{Value, json};

#[allow(dead_code)]
mod support;
use support::{new_ui, start};

struct Reply {
    status: u16,
    headers: HashMap<String, String>,
    bytes: Vec<u8>,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap_or_else(|e| panic!("{e}: {} {}", self.status, String::from_utf8_lossy(&self.bytes)))
    }

    fn header(&self, name: &str) -> &str {
        self.headers.get(name).map_or("", String::as_str)
    }

    fn unpacked(&self) -> Vec<u8> {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(self.bytes.as_slice()).read_to_end(&mut out).unwrap();
        out
    }
}

fn send(port: u16, method: &str, path: &str, headers: &[(&str, &str)], body: &[u8]) -> Reply {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let mut text = format!("{method} {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Length: {}\r\n", body.len());
    headers.iter().for_each(|(n, v)| text.push_str(&format!("{n}: {v}\r\n")));
    let _ = s.write_all(&[format!("{text}\r\n").as_bytes(), body].concat());
    let mut raw = Vec::new();
    let _ = s.read_to_end(&mut raw);
    let end = raw.windows(4).position(|w| w == b"\r\n\r\n").expect("sem resposta");
    let head = String::from_utf8(raw[..end].to_vec()).unwrap();
    let mut headers: HashMap<String, String> = HashMap::new();
    for (n, v) in head.lines().skip(1).filter_map(|l| l.split_once(": ")) {
        headers.entry(n.to_ascii_lowercase()).and_modify(|o| o.push_str(&format!(", {v}"))).or_insert_with(|| v.to_string());
    }
    Reply { status: head.split_whitespace().nth(1).unwrap().parse().unwrap(), headers, bytes: raw[end + 4..].to_vec() }
}

fn get(port: u16, path: &str, headers: &[(&str, &str)]) -> Reply {
    send(port, "GET", path, headers, b"")
}

fn app(server: Value) -> Ui {
    let mut ui = new_ui();
    register_route(&mut ui, "dmApi.quem", |_, ctx| Ok(ApiResponse::json(&json!({ "ip": ctx.remote(), "id": ctx.request_id() }))));
    register_route(&mut ui, "dmApi.grande", |r, _| {
        let text = "Olá, mundo. ".repeat(r.required::<i64>("vezes")? as usize);
        Ok(ApiResponse::json(&json!({ "texto": text })).with_header("etag", "\"v1\""))
    });
    register_route(&mut ui, "dmApi.foto", |_, _| Ok(ApiResponse::bytes("image/png", vec![0; 5000])));
    register_route(&mut ui, "dmApi.enviar", |r, ctx| {
        let file = |f: ApiFile| json!([f.name, f.content_type, f.bytes.len(), f.bytes.iter().map(|b| u64::from(*b)).sum::<u64>()]);
        let others = r.optional::<Vec<ApiFile>>("outros")?.unwrap_or_default();
        Ok(ApiResponse::json(&json!({
            "nome": r.required::<String>("nome")?, "copias": r.required::<i64>("copias")?, "tags": r.optional::<Vec<Value>>("tags")?,
            "doc": file(r.required::<ApiFile>("doc")?), "outros": others.into_iter().map(file).collect::<Vec<_>>(), "corpo": ctx.body().len(),
        })))
    });
    register_route(&mut ui, "dmApi.receber", |_, ctx| {
        let mut form = ctx.form()?;
        let mut seen = Vec::new();
        while let Some(part) = form.next_part()? {
            // Sem gravar nada: só conta os bytes.
            let size = std::io::copy(&mut form, &mut std::io::sink())?;
            seen.push(json!([part.name, part.file_name, size]));
        }
        Ok(ApiResponse::json(&seen))
    });
    let mut api = json!({ "class": "ApiServer", "name": "apiServer", "port": 0, "base_path": "/api", "log": false });
    for (k, v) in server.as_object().unwrap() {
        api[k] = v.clone();
    }
    let route = |name: &str, more: Value| {
        let mut r = json!({ "class": "ApiRoute", "name": format!("rot_{name}"), "path": format!("/{name}"), "handler": name, "access": "public" });
        more.as_object().unwrap().iter().for_each(|(k, v)| r[k] = v.clone());
        r
    };
    let form = json!({ "class": "DataModule", "name": "dmApi", "children": [api, { "class": "ApiModule", "name": "mod", "children": [
        route("quem", json!({})),
        route("grande", json!({ "params": [{ "name": "vezes", "kind": "integer", "default": "1000" }] })),
        route("guardada", json!({ "handler": "grande", "cache_time": 60_000, "params": [{ "name": "vezes", "kind": "integer", "default": "1000" }] })),
        route("foto", json!({})),
        route("receber", json!({ "methods": "post", "stream_body": true, "max_body": 50_000_000 })),
        route("enviar", json!({ "methods": "post", "repeat": "key", "params": [
            { "name": "nome", "place": "body", "required": true, "min": "2" },
            { "name": "copias", "place": "body", "kind": "integer", "default": "1" },
            { "name": "tags", "place": "body", "kind": "list" },
            { "name": "doc", "kind": "file", "required": true, "max": "1000", "values": ".PDF;txt" },
            { "name": "outros", "kind": "files", "max": "2" } ] })) ] }] });
    aylis_json::load(&mut ui, &json!({ "aylis": 1, "root": form }).to_string(), None).unwrap();
    ui
}

#[test]
fn the_address_behind_a_proxy_only_from_a_trusted_one() {
    let mut ui = app(json!({}));
    let port = start(&mut ui).unwrap();
    let forged = [("X-Forwarded-For", "9.9.9.9"), ("X-Request-Id", "abc")];
    let r = get(port, "/api/quem", &forged);
    assert_eq!(r.json()["ip"], "127.0.0.1", "qualquer um escreve o cabeçalho");
    assert_ne!(r.json()["id"], "abc");

    let mut ui = app(json!({ "trusted_proxies": ["127.0.0.1", "10.0.0.0/8", "2001:db8::/32"], "rate_limit": 3 }));
    let port = start(&mut ui).unwrap();
    let ip = |list: &str| get(port, "/api/quem", &[("X-Forwarded-For", list)]).json()["ip"].as_str().unwrap_or_default().to_string();
    assert_eq!(ip("1.2.3.4, 5.6.7.8, 10.1.2.3"), "5.6.7.8", "o da esquerda foi escrito por quem chamou");
    assert_eq!(ip("[2001:db9::1]:4431, 2001:db8::7"), "2001:db9::1");
    assert_eq!(ip("lixo, 10.0.0.9"), "10.0.0.9");
    assert_eq!(ip("::ffff:7.7.7.7"), "7.7.7.7");
    assert_eq!(ip(""), "127.0.0.1");
    // Cada um tem a sua conta no limite.
    let status = |list: &str| get(port, "/api/quem", &[("X-Forwarded-For", list)]).status;
    assert_eq!([status("3.3.3.3"), status("3.3.3.3"), status("3.3.3.3"), status("3.3.3.3"), status("4.4.4.4")], [200, 200, 200, 429, 200]);

    for wrong in ["proxy", "10.0.0.0/33", "10.0.0.0/x", "::/129"] {
        assert!(start(&mut app(json!({ "trusted_proxies": [wrong] }))).unwrap_err().contains(wrong), "{wrong}");
    }
}

#[test]
fn the_number_of_a_request_is_the_same_everywhere() {
    let mut ui = app(json!({ "trusted_proxies": ["127.0.0.1"] }));
    let port = start(&mut ui).unwrap();
    let (a, b) = (get(port, "/api/quem", &[]), get(port, "/api/nada", &[]));
    assert_eq!(a.json()["id"], a.header("x-request-id"));
    assert_eq!((a.header("x-request-id").len(), b.status, b.header("x-request-id").len()), (16, 404, 16));
    assert_ne!(a.header("x-request-id"), b.header("x-request-id"));
    assert_eq!(get(port, "/api/quem", &[("X-Request-Id", "do-proxy.1")]).header("x-request-id"), "do-proxy.1");
    for bad in ["a b", "\"x\"", &"x".repeat(65)] {
        assert_ne!(get(port, "/api/quem", &[("X-Request-Id", bad)]).header("x-request-id"), bad);
    }
}

#[test]
fn a_big_answer_goes_packed_to_who_accepts_it() {
    let mut ui = app(json!({}));
    let port = start(&mut ui).unwrap();
    let gzip = [("Accept-Encoding", "br, gzip;q=0.8")];
    for path in ["/api/grande", "/api/guardada", "/api/guardada"] {
        let (whole, packed) = (get(port, path, &[]), get(port, path, &gzip));
        assert_eq!((whole.header("content-encoding"), packed.header("content-encoding")), ("", "gzip"), "{path}");
        assert!(packed.bytes.len() < whole.bytes.len() / 10 && packed.unpacked() == whole.bytes, "{path}");
        assert!(whole.header("vary").contains("Accept-Encoding") && packed.header("vary").contains("Accept-Encoding"), "{path}");
        assert_eq!((whole.header("etag"), packed.header("etag")), ("\"v1\"", "\"v1-gz\""), "é outro conteúdo");
        assert_eq!(get(port, path, &[gzip[0], ("If-None-Match", "\"v1-gz\"")]).status, 304, "{path}");
        let head = send(port, "HEAD", path, &gzip, b"");
        assert_eq!((head.header("content-length"), head.bytes.len()), (packed.bytes.len().to_string().as_str(), 0), "{path}");
    }
    assert_eq!(get(port, "/api/guardada", &gzip).header("cache-status"), "Aylis; hit");
    for (path, headers) in [("/api/grande?vezes=3", &gzip[..]), ("/api/foto", &gzip[..]), ("/api/grande", &[("Accept-Encoding", "gzip;q=0")][..])] {
        assert_eq!(get(port, path, headers).header("content-encoding"), "", "{path}");
    }
    let mut ui = app(json!({ "compression": "none" }));
    let r = get(start(&mut ui).unwrap(), "/api/grande", &gzip);
    assert_eq!((r.header("content-encoding"), r.header("vary")), ("", ""));
}

/// Um formulário: o nome, o nome do arquivo e o conteúdo.
fn form(mark: &str, parts: &[(&str, Option<&str>, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, file, bytes) in parts {
        let file = file.map(|f| format!("; filename=\"{f}\"\r\nContent-Type: application/pdf")).unwrap_or_default();
        out.extend_from_slice(format!("--{mark}\r\nContent-Disposition: form-data; name=\"{name}\"{file}\r\n\r\n").as_bytes());
        out.extend_from_slice(bytes);
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(format!("--{mark}--\r\n").as_bytes());
    out
}

#[test]
fn a_form_with_files_arrives_checked() {
    let mut ui = app(json!({}));
    let port = start(&mut ui).unwrap();
    let post = |parts: &[(&str, Option<&str>, &[u8])], mark: &str, key: &str| send(port, "POST", "/api/enviar", &[("Content-Type", &format!("multipart/form-data; boundary={mark}")), ("Idempotency-Key", key)], &form(mark, parts));
    let good: &[(&str, Option<&str>, &[u8])] = &[("nome", None, "Zé".as_bytes()), ("tags", None, b"a"), ("tags", None, b"b"), ("doc", Some("C:\\x\\contrato.PDF"), &[1, 2, 3]), ("outros", Some("1.txt"), b""), ("outros", Some("2.txt"), b"x"), ("sobra", None, b"?")];
    let r = post(good, "AAA", "k1");
    let expected = json!({ "nome": "Zé", "copias": 1, "tags": ["a", "b"], "doc": ["contrato.PDF", "application/pdf", 3, 6], "outros": [["1.txt", "application/pdf", 0, 0], ["2.txt", "application/pdf", 1, 120]], "corpo": 0 });
    assert_eq!((r.status, r.json()), (200, expected));
    // O mesmo pedido de novo, com outra marca entre as partes: é um repetido, e não outro conteúdo.
    assert_eq!(post(good, "BBB", "k1").header("idempotency-replayed"), "true");
    assert_eq!(post(&[("nome", None, b"Ana"), ("doc", Some("a.pdf"), b"1")], "BBB", "k1").status, 422);

    let wrong = |parts: &[(&str, Option<&str>, &[u8])]| {
        let r = post(parts, "AAA", "");
        assert_eq!(r.status, 400);
        r.json()["errors"].as_array().map(|all| all.iter().map(|e| format!("{}: {}", e["field"].as_str().unwrap(), e["message"].as_str().unwrap())).collect::<Vec<_>>()).unwrap_or_default()
    };
    let name = ("nome", None, &b"Ana"[..]);
    assert_eq!(wrong(&[name, ("copias", None, b"x"), ("doc", Some(""), b"")]), ["copias: precisa ser um número inteiro", "doc: obrigatório"], "o campo em que ninguém escolheu um arquivo");
    assert_eq!(wrong(&[name, ("doc", None, b"texto")]), ["doc: obrigatório"]);
    assert_eq!(wrong(&[name, ("doc", Some("a.exe"), b"1")]), ["doc: valores aceitos: pdf, txt"]);
    assert_eq!(wrong(&[name, ("doc", Some("a.pdf"), &[0; 1001])]), ["doc: tamanho máximo: 1000"]);
    assert_eq!(wrong(&[name, ("doc", Some("a.pdf"), b"1"), ("doc", Some("b.pdf"), b"1")]), ["doc: precisa ser um arquivo"]);
    let one = ("outros", Some("a.txt"), &b"1"[..]);
    assert_eq!(wrong(&[name, ("doc", Some("a.pdf"), b"1"), one, one, one]), ["outros: tamanho máximo: 2"]);

    let raw = |kind: &str, body: &[u8]| send(port, "POST", "/api/enviar", &[("Content-Type", kind)], body).status;
    assert_eq!(raw("application/json", b"{}"), 415);
    assert_eq!(raw("multipart/form-data; boundary=AAA", b"--AAA\r\nContent-Disp"), 400);
    assert_eq!(raw("multipart/form-data; boundary=AAA", &form("AAA", &[("doc", Some("a.pdf"), &vec![0; 1_100_000])])), 413, "o max_body vale para o formulário todo");
}

#[test]
fn a_huge_form_is_read_a_part_at_a_time() {
    let mut ui = app(json!({}));
    let port = start(&mut ui).unwrap();
    let file = vec![b'\r'; 20_000_000];
    let body = form("MARCA", &[("nome", None, b"x"), ("video", Some("v.mp4"), &file), ("fim", None, b"")]);
    let r = send(port, "POST", "/api/receber", &[("Content-Type", "multipart/form-data; boundary=MARCA")], &body);
    assert_eq!((r.status, r.json()), (200, json!([["nome", null, 1], ["video", "v.mp4", 20_000_000], ["fim", null, 0]])));
    // Recusado pelo tamanho anunciado, sem esperar o corpo.
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    s.write_all(b"POST /api/receber HTTP/1.1\r\nHost: x\r\nContent-Type: multipart/form-data; boundary=MARCA\r\nContent-Length: 60000000\r\n\r\n").unwrap();
    let mut start = [0; 12];
    s.read_exact(&mut start).unwrap();
    assert_eq!(&start, b"HTTP/1.1 413");
}

#[test]
fn the_call_of_the_ide_mounts_the_same_form() {
    let mut ui = app(json!({}));
    let port = start(&mut ui).unwrap();
    let param = |name: &str, kind: &str| aylis_api::ApiParam { name: name.into(), kind: kind.into(), place: "body".into(), ..Default::default() };
    let route = model::Route { path: "/enviar".into(), method: aylis_api::ApiMethod::Post, access: aylis_api::ApiAccess::Public, params: vec![param("nome", ""), param("doc", "file"), param("outros", "files")], ..Default::default() };
    let server = model::ServerInfo { base_path: "/api".into(), ..Default::default() };
    let values = [("nome", "Zé \"x\""), ("doc", "/tmp/a.txt"), ("outros", "b.txt; c.txt")].map(|(a, b)| (a.to_string(), b.to_string()));
    let call = model::call(&server, &model::Module::default(), &route, &values, server.default_mode(), "").unwrap();
    assert!(call.body.is_none());
    let (kind, body) = model::form_body(&call.form, |path| Ok(path.as_bytes().to_vec())).unwrap();
    let r = send(port, "POST", "/api/enviar", &[("Content-Type", &kind)], &body).json();
    assert_eq!((&r["nome"], &r["doc"][0], &r["doc"][2], &r["outros"][1][0]), (&json!("Zé \"x\""), &json!("a.txt"), &json!(10), &json!("c.txt")));
}

#[test]
fn the_health_page_answers_outside_the_limits() {
    let mut ui = app(json!({ "health_path": "health", "rate_limit": 1 }));
    let port = start(&mut ui).unwrap();
    for path in ["/health", "/health/live", "/health"] {
        let r = get(port, path, &[]);
        assert_eq!((r.status, r.json(), r.header("cache-control")), (200, json!({ "status": "ok" }), "no-store"));
    }
    assert_eq!(send(port, "HEAD", "/health", &[], b"").status, 200);
    assert_eq!([get(port, "/health/x", &[]).status, send(port, "POST", "/health", &[], b"").status], [404, 429]);
    let mut ui = app(json!({}));
    assert_eq!(get(start(&mut ui).unwrap(), "/health", &[]).status, 404, "só existe com o caminho dito");
}

/// Um lugar comum que só conta.
#[derive(Clone, Default)]
struct Counts(Arc<Mutex<(HashMap<String, u32>, u32, bool)>>);

impl ApiSharedStore for Counts {
    fn acquire(&self, _: &str, _: &str, _: u32, _: Duration) -> Result<bool, ApiError> {
        Ok(true)
    }
    fn renew(&self, _: &str, _: Duration) -> Result<(), ApiError> {
        Ok(())
    }
    fn release(&self, _: &str) -> Result<(), ApiError> {
        Ok(())
    }
    fn count(&self, key: &str, window: Duration) -> Result<(u32, Duration), ApiError> {
        self.count_many(key, 1, window)
    }
    fn count_many(&self, key: &str, times: u32, window: Duration) -> Result<(u32, Duration), ApiError> {
        let mut all = self.0.lock().unwrap();
        if all.2 {
            return Err(ApiError::unavailable("fora do ar"));
        }
        all.1 += 1;
        let total = all.0.entry(key.into()).or_default();
        *total += times;
        Ok((*total, window))
    }
    fn begin(&self, _: &str, _: &str, _: &str, _: Duration) -> Result<ApiRepeated, ApiError> {
        Ok(ApiRepeated::New)
    }
    fn finish(&self, _: &str, _: &str, _: Option<&ApiSaved>, _: Duration) -> Result<(), ApiError> {
        Ok(())
    }
}

#[test]
fn the_limit_of_the_server_counts_all_the_copies() {
    let counts = Counts::default();
    let copy = || {
        let mut ui = app(json!({ "rate_limit": 200 }));
        set_shared_store(&mut ui, counts.clone());
        // Sem o multi_instance, o lugar do app já divide as contas.
        let port = start(&mut ui).unwrap();
        (ui, port)
    };
    let (a, b) = (copy(), copy());
    let mut passed = 0;
    for _ in 0..150 {
        passed += [a.1, b.1].into_iter().filter(|p| get(*p, "/api/quem", &[]).status == 200).count();
    }
    assert!((180..=220).contains(&passed), "{passed}");
    assert!(counts.0.lock().unwrap().1 <= 45, "uma ida ao lugar comum a cada dez pedidos: {}", counts.0.lock().unwrap().1);

    // Fora do ar, vale a conta de cada cópia: a API não para por isso.
    counts.0.lock().unwrap().2 = true;
    let c = copy();
    let passed = (0..230).filter(|_| get(c.1, "/api/quem", &[]).status == 200).count();
    assert_eq!(passed, 200);
}

#[test]
fn the_request_number_reaches_the_event() {
    let mut ui = app(json!({}));
    let id = ui.find("apiServer").unwrap();
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let s = seen.clone();
    ui.on(id, "on_request", move |_, _, args| s.borrow_mut().push(serde_json::from_str::<Value>(&args.text().unwrap_or_default()).unwrap()));
    let port = start(&mut ui).unwrap();
    let r = get(port, "/api/quem", &[]);
    let until = Instant::now() + Duration::from_secs(10);
    while seen.borrow().is_empty() && Instant::now() < until {
        ui.process_posted();
        ui.process_events();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(seen.borrow()[0]["id"], r.header("x-request-id"));
    assert!(ui.get::<ApiServer>(id).unwrap().running());
}
