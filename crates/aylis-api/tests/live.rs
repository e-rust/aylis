//! As rotas que ficam abertas: o WebSocket (com um cliente de verdade) e os eventos.
#![cfg(feature = "server")]

mod support;

use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aylis_api::{ApiContext, ApiCredentials, ApiError, ApiMessage, ApiRequest, ApiResponse, ApiSocket, ApiUser, register_auth, register_events, register_route, register_socket};
use aylis_core::Ui;
use serde_json::{Value, json};
use support::{new_ui, send, start};
use tungstenite::client::IntoClientRequest;
use tungstenite::{Error, Message, WebSocket};

type Client = WebSocket<TcpStream>;
type Journal = Arc<Mutex<Vec<String>>>;

fn load(server: Value, route: Value) -> (Ui, Journal) {
    let mut props = json!({ "class": "ApiServer", "name": "apiServer", "port": 0, "base_path": "/api", "log": false, "auth": "api_key", "auth_handler": "entrar" });
    for (k, v) in server.as_object().unwrap() {
        props[k] = v.clone();
    }
    let mut chat = json!({ "class": "ApiRoute", "name": "rotChat", "kind": "websocket", "path": "/salas/{sala}", "handler": "conversar", "params": [{ "name": "sala", "place": "path", "kind": "integer" }, { "name": "nome" }] });
    for (k, v) in route.as_object().unwrap() {
        chat[k] = v.clone();
    }
    let layout = json!({ "aylis": 1, "root": { "class": "DataModule", "name": "dmApi", "children": [props, {
        "class": "ApiModule", "name": "modChat", "children": [chat,
            { "class": "ApiRoute", "name": "rotAvisos", "kind": "events", "path": "/avisos", "handler": "avisos" },
            { "class": "ApiRoute", "name": "rotPublica", "kind": "websocket", "path": "/publica/{sala}", "handler": "conversar", "access": "public", "params": [{ "name": "sala", "place": "path", "kind": "integer" }, { "name": "nome" }] },
            { "class": "ApiRoute", "name": "rotAvisar", "methods": "post", "path": "/avisar", "handler": "avisar", "access": "public", "params": [{ "name": "sala", "place": "body" }, { "name": "usuario", "place": "body" }, { "name": "fechar", "place": "body", "kind": "boolean" }] } ] }] } });
    let mut ui = new_ui();
    let journal = Journal::default();
    register_auth(&mut ui, "dmApi.entrar", |c, _: &ApiContext| match c {
        ApiCredentials::ApiKey(name) => Ok(ApiUser::new(name, &[])),
        _ => Err(ApiError::unauthorized()),
    });
    let (opened, closed) = (journal.clone(), journal.clone());
    register_socket(
        &mut ui,
        "dmApi.conversar",
        move |r, socket, ctx| {
            let sala: i64 = r.optional("sala")?.unwrap_or(0);
            if sala == 13 {
                return Err(ApiError::not_found("a sala"));
            }
            socket.join(&format!("sala {sala}"));
            opened.lock().unwrap().push(format!("entrou {}", who(ctx)));
            socket.send(ApiMessage::json(&json!({ "oi": who(ctx), "nome": r.optional::<String>("nome")? })));
            Ok(())
        },
        |r: &ApiRequest, message: ApiMessage, socket: &ApiSocket, ctx: &ApiContext| {
            if message.is_binary() {
                socket.send(ApiMessage::bytes(message.as_bytes().iter().rev().copied().collect()));
                return Ok(());
            }
            match message.as_text()? {
                "cair" => panic!("de propósito"),
                "sair" => socket.close(),
                "recusar" => return Err(ApiError::forbidden()),
                "lento" => std::thread::sleep(Duration::from_millis(300)),
                text if text.starts_with('#') => return message.read::<i32>().map(|_| ()),
                text => {
                    let sala: i64 = r.optional("sala")?.unwrap_or(0);
                    ctx.sockets(&format!("sala {sala}")).send(ApiMessage::text(format!("{}: {text}", who(ctx))));
                }
            }
            Ok(())
        },
        move |_, socket, ctx| {
            assert!(!socket.is_open());
            closed.lock().unwrap().push(format!("saiu {} de {:?}", who(ctx), socket.groups()));
            Ok(())
        },
    );
    register_events(&mut ui, "dmApi.avisos", |_, socket, ctx| {
        socket.join("avisos");
        if let Some(last) = ctx.header("last-event-id") {
            socket.send(ApiMessage::text(format!("depois do {last}")));
        }
        Ok(())
    });
    register_route(&mut ui, "dmApi.avisar", |r, ctx| {
        let target = match (r.optional::<String>("usuario")?, r.optional::<String>("sala")?) {
            (Some(user), _) => ctx.user_sockets(&user),
            (_, sala) => ctx.sockets(&sala.unwrap_or_default()),
        };
        if r.optional::<bool>("fechar")?.unwrap_or_default() {
            target.close();
            return Ok(ApiResponse::no_content());
        }
        Ok(ApiResponse::json(&target.send(ApiMessage::json(&json!({ "novo": 1 })).with_event("pedido").with_id(42))))
    });
    aylis_json::load(&mut ui, &layout.to_string(), None).unwrap();
    (ui, journal)
}

fn who(ctx: &ApiContext) -> String {
    ctx.user().map(|u| u.id.clone()).unwrap_or_else(|_| "ninguém".into())
}

/// Abre um WebSocket; a recusa vem como o status e o corpo.
fn connect(port: u16, path: &str, headers: &[(&'static str, &str)]) -> Result<(Client, http::HeaderMap), (u16, String)> {
    let mut request = format!("ws://127.0.0.1:{port}/api{path}").into_client_request().unwrap();
    for (n, v) in headers {
        request.headers_mut().insert(*n, v.parse().unwrap());
    }
    let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(15))).unwrap();
    match tungstenite::client(request, stream) {
        Ok((client, reply)) => Ok((client, reply.headers().clone())),
        Err(tungstenite::HandshakeError::Failure(Error::Http(r))) => Err((r.status().as_u16(), String::from_utf8_lossy(r.body().as_deref().unwrap_or_default()).into_owned())),
        Err(e) => panic!("{e}"),
    }
}

/// Entra numa sala e lê a primeira mensagem.
fn enter(port: u16, sala: i32, who: &str) -> Client {
    let (mut c, _) = connect(port, &format!("/salas/{sala}"), &[("x-api-key", who)]).unwrap();
    assert_eq!(read(&mut c), json!({ "oi": who, "nome": null }).to_string());
    c
}

/// O próximo texto, pulando os avisos da conexão.
fn read(c: &mut Client) -> String {
    loop {
        match c.read().unwrap() {
            Message::Text(text) => return text.to_string(),
            Message::Ping(_) | Message::Pong(_) => {}
            other => panic!("{other:?}"),
        }
    }
}

/// Lê até o fim da conexão: o código com que ela acabou (0: caiu sem dizer).
fn end(c: &mut Client) -> u16 {
    loop {
        match c.read() {
            Ok(Message::Close(frame)) => return frame.map_or(0, |f| f.code.into()),
            Ok(_) => {}
            Err(Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => panic!("a conexão não acabou"),
            Err(_) => return 0,
        }
    }
}

fn until(what: &str, mut ok: impl FnMut() -> bool) {
    let limit = Instant::now() + Duration::from_secs(15);
    while !ok() {
        assert!(Instant::now() < limit, "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_conversation() {
    let (mut ui, journal) = load(json!({}), json!({}));
    let port = start(&mut ui).unwrap();
    let (mut ana, mut bia, mut caio) = (enter(port, 7, "ana"), enter(port, 7, "bia"), enter(port, 8, "caio"));
    ana.send("olá".into()).unwrap();
    assert_eq!((read(&mut ana), read(&mut bia)), ("ana: olá".into(), "ana: olá".into()));
    // As mensagens de uma conexão são atendidas na ordem, uma por vez.
    ana.send("lento".into()).unwrap();
    for i in 0..50 {
        ana.send(i.to_string().into()).unwrap();
    }
    for i in 0..50 {
        assert_eq!(read(&mut bia), format!("ana: {i}"));
    }
    // De uma rota comum, para um grupo e para um usuário, com nome e número.
    let told = send(port, "POST", "/avisar", &[], &json!({ "sala": "sala 7" }).to_string());
    assert_eq!(told.body, "2");
    assert_eq!(serde_json::from_str::<Value>(&read(&mut bia)).unwrap(), json!({ "event": "pedido", "id": "42", "data": { "novo": 1 } }));
    assert_eq!(send(port, "POST", "/avisar", &[], &json!({ "usuario": "caio" }).to_string()).body, "1");
    assert!(read(&mut caio).contains("pedido"));
    // A recusa e até a falha de uma mensagem voltam por mensagem, e a conexão segue.
    for (text, status) in [("recusar", 403), ("cair", 500), ("#x", 400)] {
        caio.send(text.into()).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&read(&mut caio)).unwrap()["status"], status, "{text}");
    }
    caio.send(Message::Binary(vec![1, 2, 255].into())).unwrap();
    assert_eq!(caio.read().unwrap(), Message::Binary(vec![255, 2, 1].into()));
    caio.send(Message::Ping(vec![9].into())).unwrap();
    assert_eq!(caio.read().unwrap(), Message::Pong(vec![9].into()));

    // O fim, pedido por cada lado.
    caio.send("sair".into()).unwrap();
    assert_eq!(end(&mut caio), 1000);
    bia.close(None).unwrap();
    end(&mut bia);
    drop(ana);
    until("os três saíram", || journal.lock().unwrap().len() == 6);
    let mut out = journal.lock().unwrap()[3..].to_vec();
    out.sort();
    assert_eq!(out, ["saiu ana de [\"sala 7\"]", "saiu bia de [\"sala 7\"]", "saiu caio de [\"sala 8\"]"]);
    assert_eq!(send(port, "POST", "/avisar", &[], &json!({ "sala": "sala 7" }).to_string()).body, "0");
}

#[test]
fn who_can_open() {
    let (mut ui, journal) = load(json!({ "cors_origins": ["https://loja.example"] }), json!({}));
    let port = start(&mut ui).unwrap();
    let status = |path: &str, headers: &[(&'static str, &str)]| connect(port, path, headers).err().map_or(101, |e| e.0);
    let key = ("x-api-key", "ana");
    assert_eq!((status("/salas/1", &[]), status("/salas/x", &[key]), status("/salas/13", &[key]), status("/nada", &[key])), (401, 400, 404, 404));
    // O navegador: só a página do mesmo endereço e as do cors_origins.
    let same = format!("http://127.0.0.1:{port}");
    for (origin, expected) in [("https://mau.example", 403), ("null", 403), ("https://loja.example.mau", 403), ("https://loja.example", 101), (&same, 101)] {
        assert_eq!(status("/publica/1", &[("origin", origin)]), expected, "{origin}");
    }
    // A credencial pelo protocolo, que uma página consegue mandar; ela não volta na resposta.
    let (_c, reply) = connect(port, "/salas/1?nome=x", &[("sec-websocket-protocol", "api-key, a%6Ea%2F")]).unwrap();
    assert_eq!(reply.get("sec-websocket-protocol").unwrap(), "api-key");
    // Um pedido comum numa rota de WebSocket.
    let plain = send(port, "GET", "/publica/1", &[], "");
    assert_eq!((plain.status, plain.header("upgrade")), (426, Some("websocket")));
    assert_eq!((send(port, "POST", "/publica/1", &[], "").status, send(port, "HEAD", "/avisos", &[], "").status), (405, 405));
    until("só quem entrou", || journal.lock().unwrap().iter().filter(|l| l.starts_with("entrou")).count() == 3);
}

#[test]
fn the_limits() {
    let (mut ui, _) = load(json!({ "max_sockets": 3, "sockets_per_user": 2, "max_body": 1000, "max_connections": 8 }), json!({}));
    let port = start(&mut ui).unwrap();
    let mut a = enter(port, 1, "ana");
    let b = enter(port, 1, "ana");
    assert_eq!(connect(port, "/salas/1", &[("x-api-key", "ana")]).unwrap_err().0, 429);
    let _c = enter(port, 1, "bia");
    assert_eq!(connect(port, "/salas/1", &[("x-api-key", "caio")]).unwrap_err().0, 503);
    // A vaga de quem saiu, e a de quem foi recusado, voltam.
    drop(b);
    until("a vaga volta", || connect(port, "/salas/13", &[("x-api-key", "caio")]).unwrap_err().0 == 404);
    for _ in 0..5 {
        assert_eq!(connect(port, "/salas/13", &[("x-api-key", "caio")]).unwrap_err().0, 404);
    }
    // Uma mensagem maior que o max_body, inteira ou em pedaços.
    a.send("x".repeat(1001).into()).unwrap();
    assert_eq!(end(&mut a), 1009);
}

#[test]
fn who_does_not_answer_or_read_is_cut() {
    let (mut ui, journal) = load(json!({ "socket_ping": 100 }), json!({}));
    let port = start(&mut ui).unwrap();
    // Quem responde os avisos continua.
    let mut alive = enter(port, 1, "viva");
    alive.get_ref().set_read_timeout(Some(Duration::from_millis(50))).unwrap();
    // Uma conexão que sumiu sem se despedir: aberta, mas muda.
    let _mute = enter(port, 1, "muda");
    let left = |who: &str| journal.lock().unwrap().iter().any(|l| l.starts_with(&format!("saiu {who}")));
    until("a muda foi cortada", || {
        let _ = alive.read();
        left("muda")
    });
    assert!(!left("viva"));

    // Quem não lê: os outros não esperam por ela.
    let (mut ui, journal) = load(json!({ "max_body": 2_000_000 }), json!({}));
    let port = start(&mut ui).unwrap();
    let _slow = enter(port, 1, "lenta");
    let mut sender = enter(port, 1, "ana");
    let big = "x".repeat(1_000_000);
    for _ in 0..60 {
        sender.send(big.clone().into()).unwrap();
        assert_eq!(read(&mut sender).len(), big.len() + 5);
    }
    until("a lenta foi cortada", || journal.lock().unwrap().iter().any(|l| l.starts_with("saiu lenta")));
}

#[test]
fn the_server_stops_or_closes_them() {
    let (mut ui, journal) = load(json!({}), json!({}));
    let port = start(&mut ui).unwrap();
    let mut ana = enter(port, 1, "ana");
    send(port, "POST", "/avisar", &[], &json!({ "usuario": "ana", "fechar": true }).to_string());
    assert_eq!(end(&mut ana), 1000);
    let mut bia = enter(port, 1, "bia");
    let events = Events::open(port, &[("X-Api-Key", "bia")]);
    let id = ui.find("apiServer").unwrap();
    let reader = std::thread::spawn(move || end(&mut bia));
    let started = Instant::now();
    ui.set_prop(id, "active", false).unwrap();
    ui.set_time(ui.time() + 1.0);
    ui.run_timers();
    assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
    assert_eq!(reader.join().unwrap(), 1001);
    assert!(events.rest().is_empty());
    assert!(journal.lock().unwrap().iter().any(|l| l.starts_with("saiu bia")), "o app soube antes de parar");
}

/// Uma conexão de eventos, lida linha a linha.
struct Events(std::io::BufReader<TcpStream>);

impl Events {
    fn open(port: u16, headers: &[(&str, &str)]) -> Self {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(15))).unwrap();
        let more: String = headers.iter().map(|(n, v)| format!("{n}: {v}\r\n")).collect();
        s.write_all(format!("GET /api/avisos HTTP/1.1\r\nHost: x\r\nAccept: text/event-stream\r\n{more}\r\n").as_bytes()).unwrap();
        let mut e = Self(std::io::BufReader::new(s));
        let head = e.until("\r\n\r\n").to_ascii_lowercase();
        assert!(head.starts_with("http/1.1 200") && head.contains("content-type: text/event-stream") && head.contains("cache-control: no-cache"), "{head}");
        assert_eq!(e.next(), "retry: 3000\n\n");
        e
    }

    /// O texto até `end`, sem os tamanhos dos pedaços.
    fn until(&mut self, end: &str) -> String {
        let (mut out, mut byte) = (Vec::new(), [0]);
        while !out.ends_with(end.as_bytes()) {
            self.0.read_exact(&mut byte).unwrap();
            out.push(byte[0]);
        }
        String::from_utf8(out).unwrap()
    }

    /// O próximo pedaço.
    fn next(&mut self) -> String {
        let size = usize::from_str_radix(self.until("\r\n").trim(), 16).unwrap();
        let mut data = vec![0; size + 2];
        self.0.read_exact(&mut data).unwrap();
        String::from_utf8(data[..size].to_vec()).unwrap()
    }

    fn rest(mut self) -> String {
        let mut out = String::new();
        let _ = self.0.read_to_string(&mut out);
        out.trim_matches(['0', '\r', '\n']).to_string()
    }
}

#[test]
fn the_events() {
    // Com poucas conexões comuns: as abertas não as ocupam.
    let (mut ui, _) = load(json!({ "max_connections": 2, "socket_ping": 200, "metrics": true, "metrics_path": "/metrics" }), json!({}));
    let port = start(&mut ui).unwrap();
    assert_eq!(send(port, "GET", "/avisos", &[], "").status, 401);
    let mut all: Vec<Events> = (0..5).map(|i| Events::open(port, &[("X-Api-Key", &format!("u{i}"))])).collect();
    assert_eq!(send(port, "POST", "/avisar", &[], &json!({ "sala": "avisos" }).to_string()).body, "5");
    for e in &mut all {
        let mut got = e.next();
        while got == ":\n\n" {
            got = e.next();
        }
        assert_eq!(got, "event: pedido\nid: 42\ndata: {\"novo\":1}\n\n");
    }
    assert_eq!(all[0].next(), ":\n\n", "o aviso de que a conexão vive");
    let mut back = Events::open(port, &[("X-Api-Key", "volta"), ("Last-Event-ID", "42")]);
    assert_eq!(back.next(), "data: depois do 42\n\n");
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.write_all(b"GET /metrics HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").unwrap();
    let mut numbers = String::new();
    s.read_to_string(&mut numbers).unwrap();
    assert!(numbers.contains("aylis_api_connections{route=\"GET /api/avisos\"} 6"), "{numbers}");
    assert!(numbers.contains("way=\"out\"} 6"), "{numbers}");
    drop(all);
    until("quem saiu sai da conta", || send(port, "POST", "/avisar", &[], &json!({ "sala": "avisos" }).to_string()).body == "1");
}

#[test]
fn the_session_ends_the_connection() {
    let (mut ui, _) = load(json!({ "auth": "jwt", "auth_handler": "", "token_lifetime": 1000 }), json!({}));
    register_route(&mut ui, "dmApi.avisar", |r, ctx| match r.optional::<String>("usuario")?.as_deref() {
        Some("entrar") => Ok(ApiResponse::json(&ctx.open_session(&ApiUser::new("ana", &[]))?)),
        Some("simples") => Ok(ApiResponse::json(&json!({ "access_token": ctx.issue_token(&ApiUser::new("ana", &[]))? }))),
        _ => ctx.close_user_sessions("ana").map(|()| ApiResponse::no_content()),
    });
    let port = start(&mut ui).unwrap();
    let call = |what: &str| send(port, "POST", "/avisar", &[], &json!({ "usuario": what }).to_string());
    let enter = |token: &str| {
        let mut c = connect(port, "/salas/1", &[("sec-websocket-protocol", &format!("bearer, {token}"))]).unwrap().0;
        assert!(read(&mut c).contains("\"oi\":\"ana\""));
        c
    };
    let mut c = enter(&call("entrar").text("access_token"));
    // O token vence, e a conexão de uma sessão segue enquanto ela durar.
    std::thread::sleep(Duration::from_millis(6500));
    c.send("oi".into()).unwrap();
    assert_eq!(read(&mut c), "ana: oi");
    call("sair");
    assert_eq!(end(&mut c), 1000, "sair encerra na hora");
    // Sem sessão, a conexão dura o que o token durar.
    let mut c = enter(&call("simples").text("access_token"));
    assert_eq!(end(&mut c), 1000, "o token venceu");
}

#[test]
fn the_wrong_registers() {
    for (route, expected) in [
        (json!({ "methods": "post" }), "sempre GET"),
        (json!({ "max_concurrent": 1 }), "não usa"),
        (json!({ "stream_body": true }), "stream_body"),
        (json!({ "handler": "avisos" }), "tipos diferentes"),
    ] {
        let (mut ui, _) = load(json!({}), route.clone());
        let error = start(&mut ui).unwrap_err();
        assert!(error.contains(expected), "{route}: {error}");
    }
}
