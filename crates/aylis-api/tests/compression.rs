//! A compactação das respostas e do site (gzip e Brotli), o `Content-Security-Policy` do site e o
//! bloqueio de quem insiste depois de recusado.
#![cfg(feature = "server")]

use std::cell::RefCell;
#[cfg(feature = "brotli")]
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::rc::Rc;
use std::time::{Duration, Instant};

use aylis_api::{ApiError, ApiResponse, files, register_route};
use aylis_core::{PropValue, Ui};
use serde_json::{Value, json};

#[allow(dead_code)]
mod support;
use support::{new_ui, start};

struct Reply {
    status: u16,
    head: String,
    bytes: Vec<u8>,
}

impl Reply {
    fn header(&self, name: &str) -> &str {
        self.head.lines().filter_map(|l| l.split_once(": ")).find(|(n, _)| n.eq_ignore_ascii_case(name)).map_or("", |(_, v)| v)
    }

    fn open(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self.header("content-encoding") {
            "gzip" => flate2::read::GzDecoder::new(&self.bytes[..]).read_to_end(&mut out).map(|_| ()).unwrap(),
            "br" => brotli::BrotliDecompress(&mut &self.bytes[..], &mut out).unwrap(),
            _ => out = self.bytes.clone(),
        }
        out
    }
}

fn send(port: u16, method: &str, path: &str, headers: &[(&str, &str)]) -> Reply {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let headers: String = headers.iter().map(|(n, v)| format!("{n}: {v}\r\n")).collect();
    s.write_all(format!("{method} {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n{headers}\r\n").as_bytes()).unwrap();
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).unwrap();
    let end = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8(raw[..end].to_vec()).unwrap();
    Reply { status: head.split_whitespace().nth(1).unwrap().parse().unwrap(), head, bytes: raw[end + 4..].to_vec() }
}

const BROWSER: (&str, &str) = ("Accept-Encoding", "gzip, deflate, br, zstd");

fn text() -> String {
    (0..400).map(|i| format!("{{\"id\":{i},\"nome\":\"Cliente {i}\",\"cidade\":\"São Paulo\"}},")).collect()
}

/// Uma API com as rotas de um módulo (`rota`: as propriedades de cada uma) e um site na memória.
fn load(server: Value, module: Value, routes: &[(&str, Value)], site: Value) -> Ui {
    let with = |mut node: Value, more: &Value| {
        more.as_object().unwrap().iter().for_each(|(k, v)| node[k] = v.clone());
        node
    };
    let routes: Vec<Value> = routes.iter().map(|(name, more)| with(json!({ "class": "ApiRoute", "name": format!("rot_{name}"), "methods": "get", "path": format!("/{name}"), "handler": name, "access": "public" }), more)).collect();
    let layout = json!({ "aylis": 1, "root": { "class": "DataModule", "name": "dm", "children": [
        with(json!({ "class": "ApiServer", "name": "apiServer", "port": 0, "base_path": "/api", "log": false }), &server),
        with(json!({ "class": "ApiModule", "name": "mod", "children": routes }), &module),
        with(json!({ "class": "ApiFiles", "name": "site", "source": "memory" }), &site),
    ] } });
    let mut ui = new_ui();
    for name in ["texto", "outra", "guardada"] {
        register_route(&mut ui, &format!("dm.{name}"), |_, _| Ok(ApiResponse::bytes("application/json", text().into_bytes()).with_header("etag", "\"v1\"")));
    }
    register_route(&mut ui, "dm.pequena", |_, _| Ok(ApiResponse::json(&json!("oi"))));
    register_route(&mut ui, "dm.foto", |_, _| Ok(ApiResponse::bytes("image/png", vec![0; 5000])));
    register_route(&mut ui, "dm.pronta", |_, _| Ok(ApiResponse::bytes("text/plain", vec![b'x'; 5000]).with_header("content-encoding", "gzip")));
    register_route(&mut ui, "dm.negada", |_, _| Err::<ApiResponse, _>(ApiError::new(403, "não")));
    aylis_json::load(&mut ui, &layout.to_string(), None).unwrap();
    ui
}

fn none() -> Value {
    json!({})
}

#[test]
fn each_route_chooses_how_its_answers_go() {
    let routes = [("texto", none()), ("outra", json!({ "compression": "none" })), ("guardada", json!({ "compress_responses": "yes" }))];
    // O modo do servidor desce até a rota; o módulo e a rota podem mudar.
    for (server, module, expected) in [
        (none(), none(), ["gzip", "", "gzip"]),
        (json!({ "compress_responses": false }), none(), ["", "", "gzip"]),
        (json!({ "compression": "none" }), none(), ["", "", ""]),
        (json!({ "compression": "none" }), json!({ "compression": "gzip" }), ["gzip", "", "gzip"]),
        (none(), json!({ "compress_responses": "no" }), ["", "", "gzip"]),
    ] {
        let mut ui = load(server.clone(), module, &routes, none());
        put(&ui, "a.txt", &text());
        let port = start(&mut ui).unwrap();
        for (path, want) in ["texto", "outra", "guardada"].into_iter().zip(expected) {
            let r = send(port, "GET", &format!("/api/{path}"), &[BROWSER]);
            assert_eq!((r.status, r.header("content-encoding")), (200, want), "{path} {server}");
            assert_eq!((r.header("vary") == "Accept-Encoding", r.open()), (!want.is_empty(), text().into_bytes()), "{path} {server}");
        }
        // O site segue só o `compression` do servidor.
        let site = send(port, "GET", "/a.txt", &[BROWSER]);
        assert_eq!(site.header("content-encoding"), if server["compression"] == "none" { "" } else { "gzip" }, "{server}");
        assert_eq!(site.open(), text().as_bytes());
    }
}

#[cfg(not(feature = "brotli"))]
#[test]
fn the_brotli_needs_its_feature() {
    let mut ui = load(none(), none(), &[("texto", json!({ "compression": "brotli" }))], none());
    assert!(start(&mut ui).unwrap_err().contains("api-brotli"));
}

#[cfg(feature = "brotli")]
#[test]
fn the_brotli_goes_to_who_accepts_it() {
    let routes = [("texto", none()), ("outra", json!({ "compression": "gzip" })), ("guardada", json!({ "cache_time": 60_000 })), ("pequena", none()), ("foto", none()), ("pronta", none())];
    let mut ui = load(json!({ "compression": "brotli" }), none(), &routes, none());
    let port = start(&mut ui).unwrap();
    let get = |path: &str, headers: &[(&str, &str)]| send(port, "GET", path, headers);
    for path in ["/api/texto", "/api/guardada", "/api/guardada"] {
        for (accepts, encoding, etag) in [("gzip, br", "br", "\"v1-br\""), ("gzip", "gzip", "\"v1-gz\""), ("br;q=0.1, gzip", "gzip", "\"v1-gz\""), ("identity", "", "\"v1\""), ("br;q=0, *;q=0", "", "\"v1\"")] {
            let r = get(path, &[("Accept-Encoding", accepts)]);
            assert_eq!((r.header("content-encoding"), r.header("etag"), r.header("vary")), (encoding, etag, "Accept-Encoding"), "{path} {accepts}");
            assert_eq!((r.open(), r.header("content-length")), (text().into_bytes(), r.bytes.len().to_string().as_str()), "{path} {accepts}");
        }
        assert_eq!(get(path, &[BROWSER, ("If-None-Match", "\"v1-br\"")]).status, 304);
        let (br, gz) = (get(path, &[BROWSER]), get(path, &[("Accept-Encoding", "gzip")]));
        assert!(br.bytes.len() < gz.bytes.len(), "{} e {}", br.bytes.len(), gz.bytes.len());
        assert_eq!(send(port, "HEAD", path, &[BROWSER]).header("content-length"), br.bytes.len().to_string());
    }
    assert_eq!(get("/api/outra", &[BROWSER]).header("content-encoding"), "gzip");
    // O pequeno, a imagem e o que o app já compactou vão como estão.
    for (path, encoding) in [("/api/pequena", ""), ("/api/foto", ""), ("/api/pronta", "gzip")] {
        assert_eq!(get(path, &[BROWSER]).header("content-encoding"), encoding, "{path}");
    }
    assert_eq!(get("/api/pronta", &[BROWSER]).bytes, [b'x'; 5000]);
}

#[cfg(feature = "brotli")]
fn packed(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    brotli::BrotliCompress(&mut text.as_bytes(), &mut out, &brotli::enc::BrotliEncoderParams { quality: 11, ..Default::default() }).unwrap();
    out
}

/// O `.br` da publicação sai como está, no nome do original; o que é de outra versão não sai.
#[cfg(feature = "brotli")]
#[test]
fn the_site_uses_the_files_the_publication_packed() {
    struct Assets(BTreeMap<String, Vec<u8>>);
    impl aylis_core::platform::ResourceService for Assets {
        fn read(&self, path: &str) -> Option<Vec<u8>> {
            self.0.get(path).cloned()
        }
        fn list(&self, folder: &str) -> Vec<String> {
            self.0.keys().filter(|k| k.starts_with(folder)).cloned().collect()
        }
    }
    let ready = packed(&text());
    let set = BTreeMap::from([
        ("app.js", text().into_bytes()),
        ("app.js.br", ready.clone()),
        ("velho.js", text().into_bytes()),
        ("velho.js.br", packed(&text().replace("São Paulo", "Santos"))),
        ("sozinho.js", text().into_bytes()),
        ("dados.br", b"um arquivo de nome .br".to_vec()),
    ]);
    let dir = std::env::temp_dir().join(format!("aylis_api_brotli_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    set.iter().for_each(|(name, bytes)| std::fs::write(dir.join(name), bytes).unwrap());
    for site in [json!({ "source": "folder", "folder": dir }), json!({ "source": "project", "folder": "assets/site" })] {
        let mut ui = load(json!({ "compression": "brotli" }), none(), &[], site.clone());
        ui.services_mut().resources = Some(Box::new(Assets(set.iter().map(|(k, v)| (format!("assets/site/{k}"), v.clone())).collect())));
        let port = start(&mut ui).unwrap();
        let get = |path: &str, headers: &[(&str, &str)]| send(port, "GET", path, headers);
        for _ in 0..2 {
            let r = get("/app.js", &[BROWSER]);
            assert_eq!((r.header("content-encoding"), r.header("vary"), r.header("content-type")), ("br", "Accept-Encoding", "text/javascript; charset=utf-8"), "{site}");
            assert!(r.bytes == ready, "o arquivo pronto, {site}");
            for path in ["/velho.js", "/sozinho.js"] {
                let r = get(path, &[BROWSER]);
                assert_eq!((r.header("content-encoding"), r.open()), ("br", text().into_bytes()), "{path} {site}");
            }
        }
        let gz = get("/app.js", &[("Accept-Encoding", "gzip")]);
        assert_eq!((gz.header("content-encoding"), gz.open()), ("gzip", text().into_bytes()));
        let whole = get("/app.js", &[]);
        assert_eq!((whole.header("content-encoding"), whole.bytes.clone()), ("", text().into_bytes()));
        // Uma parte conta os bytes do original.
        let part = get("/app.js", &[BROWSER, ("Range", "bytes=10-19"), ("If-Range", whole.header("etag"))]);
        assert_eq!((part.status, part.header("content-encoding"), part.bytes.clone()), (206, "", text().as_bytes()[10..20].to_vec()), "{site}");
        assert_eq!(get("/dados.br", &[BROWSER]).status, 200, "sem um original, é um arquivo como os outros");
        let tag = get("/app.js", &[BROWSER]).header("etag").to_string();
        assert!(tag.ends_with("-br\"") && get("/app.js", &[BROWSER, ("If-None-Match", &tag)]).status == 304, "{tag}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_site_says_what_the_browser_may_run() {
    let page = |script: &str| format!("<html><script type=\"module\">{script}</script><script src=\"a.js\"></script></html>");
    let mut ui = load(none(), none(), &[("pequena", none())], json!({ "content_security_policy": "default-src 'self'; script-src 'self' {scripts}" }));
    put(&ui, "index.html", &page("alert(1)"));
    put(&ui, "a.js", "a()");
    let port = start(&mut ui).unwrap();
    let policy = |path: &str| send(port, "GET", path, &[("Accept", "text/html")]).header("content-security-policy").to_string();
    assert_eq!(policy("/"), "default-src 'self'; script-src 'self' 'sha256-bhHHL3z2vDgxUt0W3dWQOrprscmda2Y5pLsLg4GF+pI='");
    assert_eq!(policy("/a.js"), "default-src 'self'; script-src 'self' ");
    assert_eq!(policy("/api/pequena"), "", "é do site, e não das rotas");
    // Outra página no mesmo endereço, outro código.
    let before = policy("/");
    put(&ui, "index.html", &page("alert(2)"));
    let after = policy("/");
    assert!(after != before && after.contains("'sha256-"), "{after}");

    let mut ui = load(none(), none(), &[], json!({ "content_security_policy": "img-src *" }));
    put(&ui, "index.html", "x");
    let port = start(&mut ui).unwrap();
    assert_eq!(send(port, "GET", "/index.html", &[]).header("content-security-policy"), "img-src *");
    let mut ui = load(none(), none(), &[], json!({ "content_security_policy": "img-src *\r\nX-Outro: 1" }));
    assert!(start(&mut ui).unwrap_err().contains("content_security_policy"));
}

#[test]
fn who_insists_after_being_refused_is_blocked() {
    let routes = [("negada", none()), ("pequena", none()), ("texto", json!({ "access": "authenticated" }))];
    let from = |port: u16, ip: &str, path: &str| send(port, "GET", path, &[("X-Forwarded-For", ip)]);
    // Desligado, que é o padrão: ninguém.
    let mut ui = load(json!({ "trusted_proxies": ["127.0.0.1"] }), none(), &routes[..2], none());
    let port = start(&mut ui).unwrap();
    assert!((0..30).all(|_| from(port, "9.9.9.9", "/api/negada").status == 403));

    let mut ui = load(json!({ "trusted_proxies": ["127.0.0.1"], "block_after": 3, "block_time": 1500, "health_path": "/vivo" }), none(), &routes[..2], none());
    let blocked = Rc::new(RefCell::new(Vec::new()));
    let (log, id) = (blocked.clone(), ui.find("apiServer").unwrap());
    ui.on(id, "on_block", move |_, _, args| log.borrow_mut().push(args.text().unwrap_or_default().to_string()));
    let port = start(&mut ui).unwrap();
    for n in 1..=3 {
        assert_eq!(from(port, "9.9.9.9", "/api/negada").status, 403);
        assert_eq!(from(port, "9.9.9.9", "/api/pequena").status, if n < 3 { 200 } else { 429 }, "a {n}a recusa");
    }
    let r = from(port, "9.9.9.9", "/api/pequena");
    let wait: u32 = r.header("retry-after").parse().unwrap();
    assert!(r.status == 429 && (1..=2).contains(&wait), "{}", r.head);
    assert_eq!(from(port, "8.8.8.8", "/api/pequena").status, 200, "só ele");
    assert_eq!(send(port, "GET", "/api/pequena", &[]).status, 200, "o proxy, nunca");
    assert_eq!(from(port, "9.9.9.9", "/vivo").status, 200, "a verificação de saúde responde sempre");
    assert_eq!(ui.invoke(id, "blocked_addresses", &[]).unwrap(), PropValue::List(vec!["9.9.9.9".into()]));
    // Insistir bloqueado não estende o tempo.
    let since = Instant::now();
    while from(port, "9.9.9.9", "/api/pequena").status == 429 {
        assert!(since.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(50));
    }
    ui.process_posted();
    assert_eq!(*blocked.borrow(), ["9.9.9.9"]);

    // O método solta.
    (0..3).for_each(|_| drop(from(port, "2001:db8::1", "/api/negada")));
    assert_eq!(from(port, "2001:db8::2", "/api/pequena").status, 429, "a rede do IPv6");
    let free = |ui: &mut Ui, address: &str| ui.invoke(id, "unblock_address", &[PropValue::String(address.into())]);
    assert_eq!((free(&mut ui, "2001:db8::/64"), free(&mut ui, "7.7.7.7")), (Ok(PropValue::Bool(true)), Ok(PropValue::Bool(false))));
    assert!(free(&mut ui, "ali").is_err());
    assert_eq!(from(port, "2001:db8::2", "/api/pequena").status, 200);
    // O proxy que é recusado muitas vezes continua atendido.
    assert!((0..10).all(|_| send(port, "GET", "/api/negada", &[]).status == 403));

    // Sem dizer o proxy, o X-Forwarded-For não engana: quem conta é a conexão.
    let mut ui = load(json!({ "block_after": 3 }), none(), &routes[..2], none());
    let port = start(&mut ui).unwrap();
    for ip in ["1.1.1.1", "2.2.2.2", "3.3.3.3"] {
        assert_eq!(from(port, ip, "/api/negada").status, 403);
    }
    assert_eq!(from(port, "4.4.4.4", "/api/pequena").status, 429);
    let mut ui = load(json!({ "block_after": 3, "block_time": 0 }), none(), &routes[..2], none());
    assert!(start(&mut ui).unwrap_err().contains("block_time"));
}

fn put(ui: &Ui, path: &str, text: &str) {
    files(ui, ui.find("site").unwrap()).unwrap().put(path, text).unwrap();
}

/// O tamanho e o tempo de cada modo (`--release -- --ignored --nocapture measure`): uma rota com uma
/// lista em JSON e o wasm de uma página pronta.
#[cfg(feature = "brotli")]
#[test]
#[ignore = "uma medição"]
fn measure_the_modes() {
    let list = |n: u32| -> Vec<u8> { (0..n).map(|i| format!("{{\"id\":{i},\"nome\":\"Cliente {}\",\"valor\":{}.{:02},\"ativo\":{}}},", i.wrapping_mul(2_654_435_761) >> 8, i * 37 % 9000, i % 100, i % 3 == 0)).collect::<String>().into_bytes() };
    let mut wasm = Vec::new();
    let page = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/pages/stats/app.wasm.gz");
    flate2::read::GzDecoder::new(std::fs::File::open(page).unwrap()).read_to_end(&mut wasm).unwrap();
    let time = |f: &mut dyn FnMut()| {
        let started = Instant::now();
        f();
        started.elapsed().as_secs_f64() * 1000.0
    };
    let brotli_at = |bytes: &[u8], quality: i32| {
        let mut out = Vec::new();
        brotli::BrotliCompress(&mut &*bytes, &mut out, &brotli::enc::BrotliEncoderParams { quality, size_hint: bytes.len(), ..Default::default() }).unwrap();
        out.len()
    };
    for (name, bytes) in [("lista de 10 KB", list(160)), ("lista de 600 KB", list(9000)), ("wasm da página", wasm.clone())] {
        println!("{name}: {} bytes", bytes.len());
        let mut size = 0;
        let ms = time(&mut || {
            let mut out = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            out.write_all(&bytes).unwrap();
            size = out.finish().unwrap().len();
        });
        println!("  gzip 6: {size} bytes em {ms:.1} ms");
        for quality in [5, 11] {
            let ms = time(&mut || size = brotli_at(&bytes, quality));
            println!("  brotli {quality}: {size} bytes em {ms:.1} ms");
        }
    }
    // Pela API, com a compactação da resposta: 200 pedidos seguidos.
    for (mode, accepts) in [("none", "gzip, br"), ("gzip", "gzip, br"), ("brotli", "gzip, br")] {
        let mut ui = load(json!({ "compression": mode }), none(), &[("texto", none())], none());
        let port = start(&mut ui).unwrap();
        let mut size = 0;
        let ms = time(&mut || (0..200).for_each(|_| size = send(port, "GET", "/api/texto", &[("Accept-Encoding", accepts)]).bytes.len()));
        println!("rota de {} bytes, {mode}: {size} bytes, {:.2} ms por pedido", text().len(), ms / 200.0);
    }
}
