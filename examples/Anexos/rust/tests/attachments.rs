//! O servidor de verdade, do jeito que roda em produção: o executável ligado numa pasta temporária,
//! chamado pela rede. Os arquivos são pequenos, e a pasta é apagada no fim.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// Uma pasta temporária só deste teste.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("aylis-anexos-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Server {
    child: Child,
    url: String,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn program(dir: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_anexos"));
    c.env("ANEXOS_DATA_DIR", dir).env("ANEXOS_PORT", "0").stdout(Stdio::piped());
    c
}

/// Um pedido: o status, os cabeçalhos e o corpo.
struct Reply {
    status: u16,
    headers: ureq::http::HeaderMap,
    body: Vec<u8>,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&self.body)))
    }

    fn header(&self, name: &str) -> &str {
        self.headers.get(name).map_or("", |v| v.to_str().unwrap())
    }
}

impl Server {
    fn start(dir: &Path) -> Self {
        let mut child = program(dir).spawn().unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok);
        let url = lines.find_map(|l| l.strip_prefix("API: ").map(String::from)).expect("o servidor ligou");
        // Ninguém mais lê a saída: sem isso, o cano enche.
        std::thread::spawn(move || lines.for_each(drop));
        Self { child, url }
    }

    fn call(&self, method: &str, path: &str, token: &str, headers: &[(&str, &str)], body: &[u8]) -> Reply {
        let mut r = ureq::http::Request::builder().method(method).uri(format!("{}{path}", self.url));
        if !token.is_empty() {
            r = r.header("authorization", format!("Bearer {token}"));
        }
        for (name, value) in headers {
            r = r.header(*name, *value);
        }
        let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).allow_non_standard_methods(true).timeout_global(Some(Duration::from_secs(60))).build().into();
        let mut reply = agent.run(r.body(body).unwrap()).unwrap();
        let body = reply.body_mut().with_config().limit(u64::MAX).read_to_vec().unwrap();
        Reply { status: reply.status().as_u16(), headers: reply.headers().clone(), body }
    }

    fn json(&self, method: &str, path: &str, token: &str, body: Value) -> Reply {
        self.call(method, path, token, &[("content-type", "application/json")], body.to_string().as_bytes())
    }

    fn login(&self, user: &str, password: &str) -> Reply {
        self.json("POST", "/conta/entrar", "", json!({ "user": user, "password": password }))
    }

    fn token(&self, user: &str, password: &str) -> String {
        let r = self.login(user, password);
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
        r.json()["token"].as_str().unwrap().into()
    }

    fn upload(&self, token: &str, name: &str, content: &[u8]) -> Value {
        let r = self.call("POST", &format!("/anexos?name={name}"), token, &[("content-type", "application/octet-stream")], content);
        assert_eq!(r.status, 201, "{}", String::from_utf8_lossy(&r.body));
        r.json()
    }

    fn names(&self, token: &str, query: &str) -> Vec<String> {
        self.call("GET", &format!("/anexos{query}"), token, &[], b"").json()["items"].as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap().into()).collect()
    }
}

fn first_password(dir: &Path) -> String {
    let text = std::fs::read_to_string(dir.join("first-access.txt")).unwrap();
    text.lines().find_map(|l| l.strip_prefix("senha: ")).unwrap().into()
}

fn content(size: usize, seed: usize) -> Vec<u8> {
    (0..size).map(|i| (i * 31 + i / 251 + seed) as u8).collect()
}

fn files_in(dir: &Path) -> usize {
    std::fs::read_dir(dir).unwrap().map(|e| e.unwrap()).map(|e| if e.path().is_dir() { files_in(&e.path()) } else { 1 }).sum()
}

/// O site vai dentro do executável: a pasta dos dados nem sabe dele.
#[test]
fn the_browser_opens_the_site_at_the_same_address() {
    let dir = Dir::new("site");
    let mut server = Server::start(&dir.0);
    server.url = server.url.trim_end_matches("/api").into();
    let home = server.call("GET", "/", "", &[], b"");
    assert_eq!((home.status, home.header("content-type")), (200, "text/html; charset=utf-8"));
    let html = String::from_utf8(home.body).unwrap();
    for file in ["site.css", "site.js"] {
        assert!(html.contains(file));
        assert_eq!(server.call("GET", &format!("/{file}"), "", &[], b"").status, 200, "{file}");
    }
    for path in ["/nada", "/api/nada", "/first-access.txt", "/../first-access.txt"] {
        assert_eq!(server.call("GET", path, "", &[], b"").status, 404, "{path}");
    }
}

#[test]
fn an_attachment_goes_and_comes_back_whole() {
    let dir = Dir::new("whole");
    let server = Server::start(&dir.0);
    assert_eq!(server.call("GET", "/status", "", &[], b"").json()["name"], "Anexos");
    let admin = server.token("admin", &first_password(&dir.0));

    let sent = content(3 * 1024 * 1024 + 17, 0);
    // O nome vem com pasta e acento: nada disso chega ao disco.
    let item = server.upload(&admin, "..%2F..%2Frelat%C3%B3rio.html", &sent);
    assert_eq!((item["name"].as_str(), item["size"].as_u64(), item["owner"].as_str()), (Some("relatório.html"), Some(sent.len() as u64), Some("admin")));
    assert_eq!(files_in(&dir.0.join("files")), 1);
    let path = format!("/anexos/{}", item["id"].as_str().unwrap());
    assert_eq!(server.call("GET", &path, &admin, &[], b"").json(), item);

    let r = server.call("GET", &format!("{path}/conteudo"), &admin, &[], b"");
    assert!(r.status == 200 && r.body == sent);
    assert_eq!(r.header("content-type"), "application/octet-stream");
    assert!(r.header("content-disposition").starts_with("attachment") && r.header("content-disposition").contains("relat%C3%B3rio.html"), "{}", r.header("content-disposition"));
    assert_eq!(r.header("etag"), format!("\"{}\"", item["sha256"].as_str().unwrap()));
    // Continuar de onde parou, e não baixar de novo o que já se tem.
    let etag = r.header("etag").to_string();
    let part = server.call("GET", &format!("{path}/conteudo"), &admin, &[("range", "bytes=3000000-"), ("if-range", &etag)], b"");
    assert!(part.status == 206 && part.body == sent[3_000_000..]);
    assert_eq!(server.call("GET", &format!("{path}/conteudo"), &admin, &[("if-none-match", &etag)], b"").status, 304);

    assert_eq!(server.call("DELETE", &path, &admin, &[], b"").status, 204);
    for p in [path.clone(), format!("{path}/conteudo")] {
        assert_eq!(server.call("GET", &p, &admin, &[], b"").status, 404);
    }
    assert_eq!(server.call("DELETE", &path, &admin, &[], b"").status, 404);
    assert_eq!(files_in(&dir.0.join("files")), 0);
}

#[test]
fn each_one_does_only_what_it_may() {
    let dir = Dir::new("permissions");
    let server = Server::start(&dir.0);
    let first = first_password(&dir.0);
    for (user, password) in [("admin", "outra"), ("ninguem", first.as_str())] {
        assert_eq!(server.login(user, password).status, 401);
    }
    let admin = server.token("admin", &first);
    assert_eq!(server.call("GET", "/anexos", "", &[], b"").status, 401);

    let create = |user: &str, permissions: Value| server.json("POST", "/usuarios", &admin, json!({ "user": user, "password": "uma senha comprida", "permissions": permissions })).status;
    assert_eq!(create("ana", json!(["anexos.ler", "anexos.enviar"])), 201);
    assert_eq!(create("ana", json!([])), 409);
    assert_eq!(create("bia", json!(["anexos.ler"])), 201);
    assert_eq!(create("caio", json!(["tudo"])), 400);
    let (ana, bia) = (server.token("ana", "uma senha comprida"), server.token("bia", "uma senha comprida"));
    assert_eq!(server.call("GET", "/usuarios", &ana, &[], b"").status, 403);
    assert_eq!(server.call("POST", "/anexos?name=a.txt", &bia, &[], b"x").status, 403);

    let item = server.upload(&ana, "a.txt", b"da ana");
    let path = format!("/anexos/{}", item["id"].as_str().unwrap());
    assert_eq!(server.call("GET", &format!("{path}/conteudo"), &bia, &[], b"").body, b"da ana");
    // Apagar é de quem enviou, ou de quem administra.
    assert_eq!(server.call("DELETE", &path, &bia, &[], b"").status, 403);
    assert_eq!(server.call("DELETE", &path, &admin, &[], b"").status, 204);

    // Trocada a senha, a primeira não serve mais e o arquivo dela some.
    let change = |current: &str| server.json("PUT", "/conta/senha", &admin, json!({ "current": current, "password": "agora é outra senha" })).status;
    assert_eq!(change("errada"), 400);
    assert_eq!(change(&first), 204);
    assert!(!dir.0.join("first-access.txt").exists());
    assert_eq!(server.login("admin", &first).status, 401);
    server.token("admin", "agora é outra senha");
    let saved = std::fs::read_to_string(dir.0.join("users.json")).unwrap();
    assert!(!saved.contains(&first) && !saved.contains("senha"));
}

#[test]
fn many_at_once_then_a_restart_keeps_everything() {
    let dir = Dir::new("restart");
    let server = Server::start(&dir.0);
    let password = first_password(&dir.0);
    let token = server.token("admin", &password);
    std::thread::scope(|s| {
        for t in 0..16 {
            let (server, token) = (&server, &token);
            s.spawn(move || {
                for i in 0..4 {
                    let sent = content(50_000 + t * 1000 + i, t * 10 + i);
                    let item = server.upload(token, &format!("arquivo-{t}-{i}.bin"), &sent);
                    let r = server.call("GET", &format!("/anexos/{}/conteudo", item["id"].as_str().unwrap()), token, &[], b"");
                    assert!(r.status == 200 && r.body == sent);
                    if i == 3 {
                        assert_eq!(server.call("DELETE", &format!("/anexos/{}", item["id"].as_str().unwrap()), token, &[], b"").status, 204);
                    }
                }
            });
        }
    });
    let all = server.names(&token, "?limit=200");
    assert_eq!(all.len(), 48);
    // De dez em dez, sai a mesma lista.
    let (mut paged, mut query) = (Vec::new(), "?limit=10".to_string());
    loop {
        let page = server.call("GET", &format!("/anexos{query}"), &token, &[], b"").json();
        paged.extend(page["items"].as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap().to_string()));
        let Some(next) = page["next"].as_str() else { break };
        query = format!("?limit=10&before={next}");
    }
    assert_eq!(paged, all);
    assert_eq!(server.names(&token, "?search=ARQUIVO-7-").len(), 3);

    // Outra cópia do programa na mesma pasta estragaria o índice: ela não começa.
    let second = program(&dir.0).stderr(Stdio::piped()).output().unwrap();
    assert!(!second.status.success() && String::from_utf8_lossy(&second.stderr).contains("está em uso"), "{second:?}");

    drop(server);
    // Como se a energia tivesse caído no meio de uma gravação.
    std::fs::OpenOptions::new().append(true).open(dir.0.join("index.jsonl")).unwrap().write_all(b"{\"added\":{\"id\":\"00").unwrap();
    let server = Server::start(&dir.0);
    // O segredo é sorteado a cada execução: o token de antes caiu.
    assert_eq!(server.call("GET", "/anexos", &token, &[], b"").status, 401);
    let token = server.token("admin", &password);
    assert_eq!(server.names(&token, "?limit=200"), all);
    server.upload(&token, "depois.txt", b"x");
    assert_eq!(server.names(&token, "?limit=1"), ["depois.txt"]);
}

#[test]
fn an_upload_cut_in_the_middle_leaves_nothing() {
    let dir = Dir::new("cut");
    let server = Server::start(&dir.0);
    let token = server.token("admin", &first_password(&dir.0));
    let address = server.url.strip_prefix("http://").unwrap().split('/').next().unwrap();
    let mut s = TcpStream::connect(address).unwrap();
    write!(s, "POST /api/anexos?name=metade.bin HTTP/1.1\r\nhost: x\r\nauthorization: Bearer {token}\r\ncontent-length: 1000000\r\n\r\n").unwrap();
    s.write_all(&content(400_000, 0)).unwrap();
    let partial = dir.0.join("partial");
    let wait = |n: usize| {
        let start = Instant::now();
        while files_in(&partial) != n {
            assert!(start.elapsed() < Duration::from_secs(20), "{} arquivos em partial", files_in(&partial));
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    wait(1);
    s.shutdown(Shutdown::Write).unwrap();
    let _ = s.read_to_end(&mut Vec::new());
    wait(0);
    assert_eq!(files_in(&dir.0.join("files")), 0);
    assert!(server.names(&token, "").is_empty());
}

#[test]
fn who_is_watching_knows_at_once() {
    let dir = Dir::new("live");
    let server = Server::start(&dir.0);
    let token = server.token("admin", &first_password(&dir.0));
    let address = server.url.strip_prefix("http://").unwrap().split('/').next().unwrap();
    let open = |path: &str, more: &str| {
        let mut s = TcpStream::connect(address).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        write!(s, "GET /api{path} HTTP/1.1\r\nhost: x\r\n{more}\r\n").unwrap();
        s
    };
    let until = |s: &mut TcpStream, text: &str| {
        let (mut got, mut data) = (Vec::new(), [0; 4096]);
        while !String::from_utf8_lossy(&got).contains(text) {
            let n = s.read(&mut data).unwrap();
            assert!(n > 0, "sem {text:?}: {}", String::from_utf8_lossy(&got));
            got.extend_from_slice(&data[..n]);
        }
    };
    let login = format!("authorization: Bearer {token}\r\n");
    let mut events = open("/anexos/avisos", &login);
    until(&mut events, "retry:");
    let item = server.upload(&token, "novo.txt", b"x");
    until(&mut events, "event: enviado\ndata: {\"id\":");

    // A conversa: só de um anexo que existe, e com a credencial do jeito que uma página a manda.
    let socket = format!("connection: upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\nsec-websocket-protocol: bearer, {token}\r\n");
    until(&mut open("/anexos/nada/conversa", &socket), "404");
    let path = format!("/anexos/{}/conversa", item["id"].as_str().unwrap());
    let mut ana = open(&path, &socket);
    until(&mut ana, "101");
    let mut other = open(&path, &socket);
    until(&mut ana, "entrou");
    // "oi", mascarado com zeros.
    other.write_all(&[0x81, 0x82, 0, 0, 0, 0, b'o', b'i']).unwrap();
    until(&mut ana, "\"text\":\"oi\"");
    drop(other);
    until(&mut ana, "saiu");
    assert_eq!(server.call("DELETE", &format!("/anexos/{}", item["id"].as_str().unwrap()), &token, &[], b"").status, 204);
    until(&mut events, "event: apagado");
}
