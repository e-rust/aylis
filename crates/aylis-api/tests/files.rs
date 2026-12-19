//! Os arquivos do site (o `ApiFiles`): da pasta, do projeto e da memória, o `index.html`, o que nunca
//! sai e o que as rotas continuam atendendo.
#![cfg(feature = "server")]

mod support;

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;

use aylis_api::{ApiResponse, files, register_route};
use aylis_core::platform::ResourceService;
use aylis_core::{PropValue, Ui};
use serde_json::{Value, json};
use support::{new_ui, start};

struct Reply {
    status: u16,
    head: String,
    body: Vec<u8>,
}

impl Reply {
    fn header(&self, name: &str) -> &str {
        self.head.lines().filter_map(|l| l.split_once(": ")).find(|(n, _)| n.eq_ignore_ascii_case(name)).map_or("", |(_, v)| v)
    }

    fn text(&self) -> &str {
        std::str::from_utf8(&self.body).unwrap()
    }
}

/// O pedido cru: o caminho vai como está, sem um cliente que o arrume.
fn ask(port: u16, method: &str, path: &str, headers: &[(&str, &str)]) -> Reply {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let headers: String = headers.iter().map(|(n, v)| format!("{n}: {v}\r\n")).collect();
    s.write_all(format!("{method} {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n{headers}\r\n").as_bytes()).unwrap();
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).unwrap();
    let end = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8(raw[..end].to_vec()).unwrap();
    Reply { status: head.split_whitespace().nth(1).unwrap().parse().unwrap(), head, body: raw[end + 4..].to_vec() }
}

fn get(port: u16, path: &str) -> Reply {
    ask(port, "GET", path, &[])
}

/// O navegador abrindo um endereço.
fn browse(port: u16, path: &str) -> Reply {
    ask(port, "GET", path, &[("Accept", "text/html,application/xhtml+xml,*/*;q=0.8"), ("Accept-Encoding", "gzip, br")])
}

/// Uma pasta temporária com o site, apagada no fim.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("aylis_api_files_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let site = dir.join("site");
        for (file, text) in [("index.html", "<h1>inicio</h1>"), ("js/app.js", "app()"), ("ajuda/index.html", "<h1>ajuda</h1>"), (".env", "SENHA=1"), (".git/config", "segredo"), ("sem/nada.txt", "x")] {
            let path = site.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        std::fs::write(dir.join("fora.txt"), "fora").unwrap();
        Self(dir)
    }

    fn site(&self) -> PathBuf {
        self.0.join("site")
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Um servidor com a rota `/api/ping`, a `/api/so` só de POST e estes sites.
fn load(server: Value, sites: &[Value]) -> Ui {
    let mut api = json!({ "class": "ApiServer", "name": "apiServer", "port": 0, "base_path": "/api", "log": false });
    server.as_object().unwrap().iter().for_each(|(k, v)| api[k] = v.clone());
    let route = |name: &str, method: &str, path: &str| json!({ "class": "ApiRoute", "name": name, "methods": method, "path": path, "handler": "ping", "access": "public" });
    let mut children = vec![api, json!({ "class": "ApiModule", "name": "mod", "children": [route("rotPing", "get", "/ping"), route("rotSo", "post", "/so")] })];
    for (i, site) in sites.iter().enumerate() {
        let mut node = json!({ "class": "ApiFiles", "name": format!("site{i}") });
        site.as_object().unwrap().iter().for_each(|(k, v)| node[k] = v.clone());
        children.push(node);
    }
    let mut ui = new_ui();
    register_route(&mut ui, "dm.ping", |_, _| Ok(ApiResponse::json(&json!("pong"))));
    aylis_json::load(&mut ui, &json!({ "aylis": 1, "root": { "class": "DataModule", "name": "dm", "children": children } }).to_string(), None).unwrap();
    ui
}

#[test]
fn a_folder_opens_its_index_and_never_shows_the_rest_of_the_disk() {
    let dir = Dir::new("folder");
    let mut ui = load(json!({}), &[json!({ "folder": dir.site() })]);
    let port = start(&mut ui).unwrap();
    let home = browse(port, "/");
    assert_eq!((home.status, home.text(), home.header("content-type")), (200, "<h1>inicio</h1>", "text/html; charset=utf-8"));
    assert_eq!(home.header("cache-control"), "no-cache");
    let js = get(port, "/js/app.js?v=2");
    assert_eq!((js.status, js.text(), js.header("content-type")), (200, "app()", "text/javascript; charset=utf-8"));

    // Sem a barra, o navegador procuraria os arquivos da página na pasta errada.
    let moved = browse(port, "/ajuda?x=1");
    assert_eq!((moved.status, moved.header("location")), (308, "./ajuda/?x=1"));
    assert_eq!(get(port, "/ajuda/").text(), "<h1>ajuda</h1>");

    let outside = dir.0.join("fora.txt").display().to_string().replace('\\', "/");
    let secret = ["/../fora.txt", "/js/../../fora.txt", "/%2e%2e/fora.txt", "/..%2ffora.txt", "/..%5cfora.txt", "/.env", "/%2eenv", "/.git/config", "/GIT~1/config", "/sem", "/sem/", "/js/", "/nao.txt", "//", "//js/app.js", "/index.html::$DATA", "/index.html.", "/nul", "/index.html/"];
    for path in secret.iter().map(|p| p.to_string()).chain([format!("/{outside}")]) {
        let r = browse(port, &path);
        assert_eq!(r.status, 404, "{path}: {}", r.head);
    }
    // Trocar um arquivo já vale, sem ligar de novo.
    std::fs::write(dir.site().join("js/app.js"), "novo_app()").unwrap();
    assert_eq!(get(port, "/js/app.js").text(), "novo_app()");
    std::fs::remove_file(dir.site().join("js/app.js")).unwrap();
    assert_eq!(get(port, "/js/app.js").status, 404);
}

#[cfg(unix)]
#[test]
fn a_link_to_outside_of_the_folder_is_not_followed() {
    let dir = Dir::new("link");
    std::os::unix::fs::symlink(dir.0.join("fora.txt"), dir.site().join("link.txt")).unwrap();
    let mut ui = load(json!({}), &[json!({ "folder": dir.site() })]);
    let port = start(&mut ui).unwrap();
    assert_eq!(get(port, "/link.txt").status, 404);
}

/// Uma junção: o atalho de pasta que o Windows deixa criar sem ser administrador.
#[cfg(windows)]
#[test]
fn a_link_to_outside_of_the_folder_is_not_followed() {
    let dir = Dir::new("link");
    let link = dir.site().join("atalho");
    let made = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(&link).arg(&dir.0).output().unwrap();
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    assert!(link.join("fora.txt").is_file());
    let mut ui = load(json!({}), &[json!({ "folder": dir.site() })]);
    let port = start(&mut ui).unwrap();
    let status = get(port, "/atalho/fora.txt").status;
    // Antes de apagar a pasta: só o atalho sai, e não o que ele aponta.
    std::fs::remove_dir(&link).unwrap();
    assert_eq!(status, 404);
}

#[test]
fn the_routes_win_and_the_api_keeps_its_errors() {
    let memory = json!({ "source": "memory", "single_page": true });
    let mut ui = load(json!({ "metrics": true, "metrics_path": "/metrics", "rate_limit": 6 }), &[memory, json!({ "path": "/admin", "source": "memory" })]);
    let store = files(&ui, ui.find("site0").unwrap()).unwrap();
    store.put("index.html", "raiz").unwrap();
    store.put("api/ping", "arquivo").unwrap();
    store.put("api/outro.html", "arquivo").unwrap();
    files(&ui, ui.find("site1").unwrap()).unwrap().put("/index.html", "admin").unwrap();
    let port = start(&mut ui).unwrap();
    assert_eq!(get(port, "/api/ping").text(), "\"pong\"");
    for path in ["/api/nao", "/api/outro.html", "/api"] {
        let r = browse(port, path);
        assert_eq!((r.status, r.header("content-type")), (404, "application/problem+json"), "{path}");
    }
    // O limite é das rotas: uma página pede dezenas de arquivos.
    for _ in 0..10 {
        assert_eq!(browse(port, "/").text(), "raiz");
    }
    // A tela é do app da página; um arquivo que falta ou um pedido de dados continua sendo 404.
    assert_eq!(browse(port, "/clientes/7").text(), "raiz");
    assert_eq!(browse(port, "/js/falta.js").status, 404);
    assert_eq!(get(port, "/clientes/7").status, 404);
    // O caminho mais longo vale.
    assert_eq!(browse(port, "/admin/").text(), "admin");
    assert_eq!(browse(port, "/admin").header("location"), "./admin/");
    assert_eq!(browse(port, "/admin/telas/7").status, 404);
    assert_eq!(browse(port, "/administrar").text(), "raiz");

    let post = ask(port, "POST", "/index.html", &[("Content-Length", "0")]);
    assert_eq!((post.status, post.header("allow")), (405, "GET, HEAD, OPTIONS"));
    let metrics = get(port, "/metrics");
    assert!(metrics.text().contains("GET /admin/*") || metrics.text().contains("/admin/*"), "{}", metrics.text());
}

#[test]
fn the_files_that_the_code_puts_in_memory() {
    let mut ui = load(json!({}), &[json!({ "source": "memory", "cache_browser": 3_600_000 })]);
    let port = start(&mut ui).unwrap();
    assert_eq!(browse(port, "/").status, 404);
    let id = ui.find("site0").unwrap();
    let text = |s: &str| PropValue::from(s);
    ui.invoke(id, "put_text", &[text("index.html"), text("<p>oi</p>")]).unwrap();
    assert_eq!(browse(port, "/").text(), "<p>oi</p>");

    // De outra thread, com bytes, e o servidor ligado.
    let store = files(&ui, id).unwrap();
    let image: Vec<u8> = (0..=255).cycle().take(5000).collect();
    let (other, bytes) = (store.clone(), image.clone());
    std::thread::spawn(move || other.put("img/a b.png", bytes).unwrap()).join().unwrap();
    let png = browse(port, "/img/a%20b.png");
    assert_eq!((png.status, png.header("content-type"), png.header("content-encoding")), (200, "image/png", ""));
    assert_eq!(png.body, image);
    assert_eq!(png.header("cache-control"), "public, max-age=3600");
    assert_eq!(browse(port, "/").header("cache-control"), "no-cache");

    // Uma parte, o que não mudou e só o cabeçalho.
    let part = ask(port, "GET", "/img/a%20b.png", &[("Range", "bytes=10-19")]);
    assert_eq!((part.status, part.body.as_slice()), (206, &image[10..20]));
    let same = ask(port, "GET", "/img/a%20b.png", &[("If-None-Match", png.header("etag"))]);
    assert_eq!((same.status, same.body.len()), (304, 0));
    let head = ask(port, "HEAD", "/img/a%20b.png", &[]);
    assert_eq!((head.status, head.body.len(), head.header("content-length")), (200, 0, "5000"));

    for bad in ["", "../x", "/", ".env", "a//b", "a\\b", "c:x", "nul.txt"] {
        assert!(store.put(bad, "x").is_err(), "{bad}");
    }
    assert_eq!(ui.invoke(id, "remove_file", &[text("img/a b.png")]).unwrap(), PropValue::Bool(true));
    assert_eq!(get(port, "/img/a%20b.png").status, 404);
    ui.invoke(id, "clear_files", &[]).unwrap();
    assert_eq!(browse(port, "/").status, 404);
}

struct Project(BTreeMap<String, Vec<u8>>);

impl ResourceService for Project {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.get(path).cloned()
    }

    fn list(&self, prefix: &str) -> Vec<String> {
        self.0.keys().filter(|k| k.starts_with(prefix)).cloned().collect()
    }
}

#[test]
fn the_project_files_come_from_the_program() {
    let script = "console.log('aylis');\n".repeat(500);
    let project = || Project([("assets/site/index.html", "site"), ("assets/site/js/app.js", &script), ("assets/site/.env", "x"), ("assets/senha.txt", "segredo"), ("forms/dm.json", "{}")].into_iter().map(|(k, v)| (k.to_string(), v.as_bytes().to_vec())).collect());
    let mut ui = load(json!({}), &[json!({ "source": "project", "folder": "assets/site" })]);
    ui.services_mut().resources = Some(Box::new(project()));
    let port = start(&mut ui).unwrap();
    assert_eq!(browse(port, "/").text(), "site");
    for path in ["/.env", "/senha.txt", "/../senha.txt", "/assets/senha.txt"] {
        assert_eq!(get(port, path).status, 404, "{path}");
    }
    // O posto pelo código vale mais que o do programa, e tirá-lo volta ao de antes.
    let store = files(&ui, ui.find("site0").unwrap()).unwrap();
    store.put("index.html", "trocado").unwrap();
    assert_eq!(browse(port, "/").text(), "trocado");
    assert!(store.remove("/index.html"));
    assert_eq!(browse(port, "/").text(), "site");

    // Compactado para quem aceita, com outro ETag; uma parte sai do original.
    let packed = browse(port, "/js/app.js");
    assert_eq!((packed.header("content-encoding"), packed.header("vary")), ("gzip", "Accept-Encoding"));
    assert!(packed.body.len() < script.len() / 10);
    let mut out = String::new();
    flate2::read::GzDecoder::new(packed.body.as_slice()).read_to_string(&mut out).unwrap();
    assert_eq!(out, script);
    let plain = ask(port, "GET", "/js/app.js", &[("Accept-Encoding", "gzip;q=0")]);
    assert_eq!((plain.header("content-encoding"), plain.text()), ("", script.as_str()));
    assert_ne!(plain.header("etag"), packed.header("etag"));
    let again = ask(port, "GET", "/js/app.js", &[("Accept-Encoding", "gzip"), ("If-None-Match", packed.header("etag"))]);
    assert_eq!(again.status, 304);
    let part = ask(port, "GET", "/js/app.js", &[("Accept-Encoding", "gzip"), ("Range", "bytes=0-6")]);
    assert_eq!((part.status, part.text()), (206, "console"));
}

#[test]
fn a_big_file_of_the_folder_is_packed_once_and_follows_the_change() {
    let dir = Dir::new("packed");
    let css = "a { color: red }\n".repeat(2000);
    std::fs::write(dir.site().join("a.css"), &css).unwrap();
    let mut ui = load(json!({}), &[json!({ "folder": dir.site() })]);
    let port = start(&mut ui).unwrap();
    let unpack = |r: &Reply| {
        let mut out = String::new();
        flate2::read::GzDecoder::new(r.body.as_slice()).read_to_string(&mut out).unwrap();
        out
    };
    for _ in 0..2 {
        assert_eq!(unpack(&browse(port, "/a.css")), css);
    }
    std::fs::write(dir.site().join("a.css"), css.replace("red", "blue")).unwrap();
    assert!(unpack(&browse(port, "/a.css")).contains("blue"));
}

#[test]
fn what_does_not_let_the_server_start() {
    let refuse = |site: Value, expected: &str| {
        let mut ui = load(json!({}), &[site]);
        let error = start(&mut ui).unwrap_err();
        assert!(error.contains(expected), "{error}");
    };
    refuse(json!({}), "folder");
    refuse(json!({ "folder": "pasta-que-nao-existe" }), "não existe");
    refuse(json!({ "folder": std::env::current_exe().unwrap().parent().unwrap() }), "próprio programa");
    refuse(json!({ "source": "project", "folder": "forms" }), "assets");
    refuse(json!({ "source": "project", "folder": "assets" }), "assets");
    refuse(json!({ "source": "project", "folder": "assets/../forms" }), "assets");
    refuse(json!({ "source": "memory", "path": "/{id}" }), "parâmetros");
    refuse(json!({ "source": "memory", "index_page": "../a.html" }), "index_page");
    // Desligado, não atrapalha.
    start(&mut load(json!({}), &[json!({ "enabled": false })])).unwrap();
}
