//! O servidor de verdade em 127.0.0.1: o pedido conferido antes do código do app, os handlers em
//! paralelo e a parada.
#![cfg(feature = "server")]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

use aylis_api::{ApiContext, ApiCredentials, ApiError, ApiResponse, ApiServer, ApiUser, model, register_auth, register_route, set_state};
use aylis_core::{ComponentId, Ui};
use serde_json::{Value, json};

const SECRET: &str = "um segredo de teste com mais de 32 bytes";

struct Reply {
    status: u16,
    head: String,
    body: String,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or(Value::Null)
    }
}

fn send(port: u16, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Reply {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let mut text = format!("{method} {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Length: {}\r\n", body.len());
    for (n, v) in headers {
        text.push_str(&format!("{n}: {v}\r\n"));
    }
    let _ = s.write_all(format!("{text}\r\n{body}").as_bytes());
    let mut raw = String::new();
    let _ = s.read_to_string(&mut raw);
    let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
    Reply { status: head.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0), head: head.to_ascii_lowercase(), body: body.to_string() }
}

fn layout(server: Value) -> Value {
    let mut props = json!({ "class": "ApiServer", "name": "apiServer", "port": 0, "base_path": "/api", "secret_env": "AYLIS_API_TEST_SECRET", "log": false });
    for (k, v) in server.as_object().unwrap() {
        props[k] = v.clone();
    }
    json!({ "aylis": 1, "root": { "class": "DataModule", "name": "dmApi", "children": [
        props,
        { "class": "ApiModule", "name": "modClientes", "title": "Clientes", "path": "/clientes", "children": [
            { "class": "ApiRoute", "name": "rotObter", "path": "/{id}", "handler": "obter", "permission": ["clientes.ler"],
              "params": [{ "name": "id", "kind": "integer", "min": "1" }, { "name": "detalhe", "kind": "boolean", "default": "false" }] },
            { "class": "ApiRoute", "name": "rotCriar", "methods": "post", "handler": "criar", "permission": ["clientes.gravar"],
              "params": [{ "name": "nome", "place": "body", "required": true, "min": "3" }, { "name": "tipo", "place": "body", "values": "pf;pj" }, { "name": "nascimento", "place": "body", "kind": "date" }] },
            { "class": "ApiRoute", "name": "rotOff", "path": "/desligada", "handler": "erro", "access": "public", "enabled": false } ] },
        { "class": "ApiModule", "name": "modAcesso", "title": "Acesso", "children": [
            { "class": "ApiRoute", "name": "rotLogin", "methods": "post", "path": "/login", "access": "public", "handler": "entrar" },
            { "class": "ApiRoute", "name": "rotLento", "path": "/lento", "access": "public", "handler": "lento" },
            { "class": "ApiRoute", "name": "rotPanico", "path": "/panico", "access": "public", "handler": "panico" },
            { "class": "ApiRoute", "name": "rotErro", "path": "/erro", "access": "public", "handler": "erro" },
            { "class": "ApiRoute", "name": "rotFalta", "path": "/falta", "access": "public", "handler": "falta" } ] } ] } })
}

fn app(server: Value) -> (Ui, ComponentId) {
    // SAFETY: todos os testes gravam o mesmo valor, e ninguém o apaga.
    unsafe { std::env::set_var("AYLIS_API_TEST_SECRET", SECRET) };
    let mut ui = Ui::new();
    ui.register_class::<aylis_controls_system::DataModule>("Standard");
    aylis_api::register(&mut ui);
    set_state(&mut ui, AtomicUsize::new(0));
    register_route(&mut ui, "dmApi.obter", |r, ctx: &ApiContext| {
        ctx.state::<AtomicUsize>()?.fetch_add(1, Ordering::SeqCst);
        Ok(ApiResponse::json(&json!({ "id": r.required::<i64>("id")?, "detalhe": r.required::<bool>("detalhe")?, "por": ctx.user()?.id })))
    });
    register_route(&mut ui, "dmApi.criar", |r, _| Ok(ApiResponse::created(&json!({ "nome": r.required::<String>("nome")?, "tipo": r.optional::<String>("tipo")? }))));
    register_route(&mut ui, "dmApi.entrar", |_, ctx| Ok(ApiResponse::json(&json!({ "token": ctx.issue_token(&ApiUser::new("ana", &["clientes.ler"]))? }))));
    register_route(&mut ui, "dmApi.panico", |_, _| panic!("estourou"));
    register_route(&mut ui, "dmApi.erro", |_, _| Err("senha do banco: 123".to_string())?);
    let both = Arc::new(Barrier::new(2));
    register_route(&mut ui, "dmApi.lento", move |_, _| {
        both.wait();
        Ok(ApiResponse::text("ok"))
    });
    let root = aylis_json::load(&mut ui, &layout(server).to_string(), None).unwrap();
    (ui, root)
}

/// Liga e devolve a porta.
fn start(ui: &mut Ui) -> u16 {
    let id = ui.find("apiServer").unwrap();
    ui.set_prop(id, "active", true).unwrap();
    ui.set_time(ui.time() + 1.0);
    ui.run_timers();
    let server = ui.get::<ApiServer>(id).unwrap();
    assert!(server.running(), "{}", server.last_error());
    server.url().trim_start_matches("http://127.0.0.1:").trim_end_matches("/api").parse().unwrap()
}

fn refused(ui: &mut Ui) -> String {
    let id = ui.find("apiServer").unwrap();
    ui.set_prop(id, "active", true).unwrap();
    ui.set_time(ui.time() + 1.0);
    ui.run_timers();
    let server = ui.get::<ApiServer>(id).unwrap();
    assert!(!server.running());
    server.last_error()
}

#[test]
fn a_protected_route_checks_who_calls_and_what_they_can() {
    let (mut ui, _) = app(json!({}));
    let port = start(&mut ui);
    let r = send(port, "GET", "/api/clientes/7", &[], "");
    assert_eq!(r.status, 401);
    assert!(r.head.contains("www-authenticate: bearer"), "{}", r.head);
    assert_eq!(send(port, "GET", "/api/clientes/7", &[("Authorization", "Bearer a.b.c")], "").status, 401);

    let token = send(port, "POST", "/api/login", &[], "").json()["token"].as_str().unwrap().to_string();
    let auth = format!("Bearer {token}");
    let r = send(port, "GET", "/api/clientes/7?detalhe=true", &[("Authorization", &auth)], "");
    assert_eq!((r.status, r.json()), (200, json!({ "id": 7, "detalhe": true, "por": "ana" })));
    // Sem a permissão de gravar: 403, antes de olhar o corpo.
    assert_eq!(send(port, "POST", "/api/clientes", &[("Authorization", &auth)], "lixo").status, 403);
}

#[test]
fn wrong_parameters_never_reach_the_handler() {
    let (mut ui, _) = app(json!({ "auth": "custom", "auth_handler": "todos" }));
    register_auth(&mut ui, "dmApi.todos", |_, _| Ok(ApiUser::new("x", &["clientes.ler", "clientes.gravar"])));
    let port = start(&mut ui);
    for path in ["/api/clientes/abc", "/api/clientes/0", "/api/clientes/%FF", "/api/clientes/1?detalhe=talvez"] {
        assert_eq!(send(port, "GET", path, &[], "").status, 400, "{path}");
    }
    let json_type = [("Content-Type", "application/json")];
    let r = send(port, "POST", "/api/clientes", &json_type, r#"{"nome":"Li","tipo":"x","nascimento":"2026-02-31"}"#);
    let fields: Vec<String> = r.json()["errors"].as_array().unwrap().iter().map(|e| e["field"].as_str().unwrap().to_string()).collect();
    assert_eq!((r.status, fields), (400, vec!["nome".to_string(), "tipo".into(), "nascimento".into()]), "todos os erros de uma vez");
    assert_eq!(send(port, "POST", "/api/clientes", &json_type, "{").status, 400);
    assert_eq!(send(port, "POST", "/api/clientes", &[], r#"{"nome":"Ana"}"#).status, 415);
    let r = send(port, "POST", "/api/clientes", &json_type, r#"{"nome":"Ana"}"#);
    assert_eq!((r.status, r.json()), (201, json!({ "nome": "Ana", "tipo": null })));
}

#[test]
fn paths_and_methods_that_do_not_exist() {
    let (mut ui, _) = app(json!({}));
    let port = start(&mut ui);
    assert_eq!(send(port, "GET", "/api/nada", &[], "").status, 404);
    let r = send(port, "DELETE", "/api/login", &[], "");
    assert_eq!(r.status, 405);
    assert!(r.head.contains("allow: post, options"), "{}", r.head);
    // Escrita no cadastro e ainda não no código.
    assert_eq!(send(port, "GET", "/api/falta", &[], "").status, 501);
}

#[test]
fn internal_errors_do_not_leak() {
    let (mut ui, _) = app(json!({}));
    let port = start(&mut ui);
    for path in ["/api/erro", "/api/panico"] {
        let r = send(port, "GET", path, &[], "");
        assert_eq!(r.status, 500);
        assert!(!r.body.contains("123") && !r.body.contains("estourou"), "{}", r.body);
    }
}

/// Dois pedidos que só terminam juntos: num servidor de um por vez, travariam.
#[test]
fn handlers_run_at_the_same_time() {
    let (mut ui, _) = app(json!({}));
    let port = start(&mut ui);
    let calls: Vec<_> = (0..2).map(|_| std::thread::spawn(move || send(port, "GET", "/api/lento", &[], "").status)).collect();
    assert_eq!(calls.into_iter().map(|c| c.join().unwrap()).collect::<Vec<_>>(), [200, 200]);
}

#[test]
fn limits() {
    let (mut ui, _) = app(json!({ "max_body": 50, "request_timeout": 300, "rate_limit": 4 }));
    let port = start(&mut ui);
    assert_eq!(send(port, "POST", "/api/login", &[], &"x".repeat(51)).status, 413);
    // Um só no `lento` espera para sempre: o pedido volta no prazo.
    let since = Instant::now();
    assert_eq!(send(port, "GET", "/api/lento", &[], "").status, 504);
    assert!(since.elapsed() < Duration::from_secs(5));
    // Solta o que ficou esperando, para o servidor parar sem demora.
    assert_eq!(send(port, "GET", "/api/lento", &[], "").status, 200);
    assert_eq!(send(port, "GET", "/api/nada", &[], "").status, 404);
    assert_eq!(send(port, "GET", "/api/nada", &[], "").status, 429);
}

#[test]
fn cors_only_for_the_listed_sites() {
    let (mut ui, _) = app(json!({ "cors_origins": ["https://loja.com"] }));
    let port = start(&mut ui);
    let ask = |origin| send(port, "OPTIONS", "/api/clientes/1", &[("Origin", origin), ("Access-Control-Request-Method", "GET")], "");
    let r = ask("https://loja.com");
    assert_eq!(r.status, 204);
    assert!(r.head.contains("access-control-allow-origin: https://loja.com") && r.head.contains("access-control-allow-methods: get"), "{}", r.head);
    assert!(!ask("https://outra.com").head.contains("access-control"));
    // O erro também leva a origem: sem ela, o site nem vê o 401.
    assert!(send(port, "GET", "/api/clientes/1", &[("Origin", "https://loja.com")], "").head.contains("access-control-allow-origin"));
}

/// Os cabeçalhos que a página de outro site lê, e o cache que não mistura as origens.
#[test]
fn another_site_reads_the_headers_of_the_reply() {
    let (mut ui, _) = app(json!({ "cors_origins": ["HTTPS://Loja.com:443/"] }));
    let port = start(&mut ui);
    let ask = |headers: &[(&str, &str)]| send(port, "GET", "/api/clientes/1", headers, "").head.to_lowercase();
    let head = ask(&[("Origin", "https://loja.com")]);
    let exposed = head.lines().find_map(|l| l.strip_prefix("access-control-expose-headers: ")).unwrap_or_else(|| panic!("{head}"));
    assert!(exposed.contains("www-authenticate") && !exposed.contains("content-type"), "{exposed}");
    for origin in [None, Some("https://outra.com")] {
        let headers: Vec<(&str, &str)> = origin.map(|o| ("Origin", o)).into_iter().collect();
        let head = ask(&headers);
        assert!(head.contains("vary: origin") && !head.contains("access-control"), "{head}");
    }
}

/// O `cors_headers`: a lista vai junto com os de sempre, e o `*` devolve os que o navegador pediu (só
/// os nomes que existem de verdade: o texto volta na resposta).
#[test]
fn the_headers_another_site_may_send() {
    let asked = |headers: &str, origin: &str| {
        let (mut ui, _) = app(json!({ "cors_origins": ["https://loja.com"], "cors_headers": headers.split(';').map(str::trim).filter(|t| !t.is_empty()).collect::<Vec<_>>() }));
        let port = start(&mut ui);
        let head = send(port, "OPTIONS", "/api/clientes/7", &[("Origin", origin), ("Access-Control-Request-Method", "GET"), ("Access-Control-Request-Headers", "authorization, x-outro, com espaco, *")], "").head;
        let allowed = head.lines().find_map(|l| l.strip_prefix("access-control-allow-headers: ")).map(|l| l.trim().to_string());
        (allowed, head)
    };
    let list = |headers: &str| asked(headers, "https://loja.com").0.unwrap();
    assert!(!list("").contains("x-outro"));
    let named = list("X-Empresa; X-Versao");
    assert!(named.starts_with("authorization, content-type") && named.contains("x-empresa, x-versao") && !named.contains("x-outro"), "{named}");
    let (any, head) = asked("*", "https://loja.com");
    let any = any.unwrap();
    assert!(any.contains("x-outro") && !any.contains('*') && !any.contains("espa"), "{any}");
    assert!(head.to_ascii_lowercase().contains("vary: access-control-request-headers"), "{head}");
    assert_eq!(asked("*", "https://outra.com").0, None, "só para os sites do cors_origins");
    use aylis_api::model::cors_header_list;
    assert!(cors_header_list("X Empresa").is_err() && cors_header_list("a:b").is_err());
}

#[test]
fn an_origin_the_browser_never_sends_is_an_error() {
    use aylis_api::model::cors_list;
    assert_eq!(cors_list(" https://Loja.com/ ;http://localhost:5173;https://loja.com:443;; http://[::1]:80").unwrap(), ["https://loja.com", "http://localhost:5173", "http://[::1]"]);
    assert_eq!(cors_list("*").unwrap(), ["*"]);
    assert!(cors_list("").unwrap().is_empty());
    for bad in ["loja.com", "https://", "https://loja.com/app", "https://*.loja.com", "null", "https://a.com,https://b.com", "https://a b.com"] {
        assert!(cors_list(bad).is_err(), "{bad}");
    }
}

#[test]
fn api_key_and_basic_go_through_the_app() {
    let (mut ui, _) = app(json!({ "auth": "api_key", "auth_handler": "conferir" }));
    let check = |c: &ApiCredentials, _: &ApiContext| match c {
        ApiCredentials::ApiKey(k) if k == "abc" => Ok(ApiUser::new("sistema", &["clientes.ler"])),
        ApiCredentials::Basic { user, password } if user == "ana" && password == "a:b" => Ok(ApiUser::new("ana", &["clientes.ler"])),
        _ => Err(ApiError::unauthorized()),
    };
    register_auth(&mut ui, "dmApi.conferir", check);
    let port = start(&mut ui);
    assert_eq!(send(port, "GET", "/api/clientes/1", &[("X-Api-Key", "abc")], "").status, 200);
    assert_eq!(send(port, "GET", "/api/clientes/1", &[("X-Api-Key", "abd")], "").status, 401);
    let id = ui.find("apiServer").unwrap();
    ui.set_prop(id, "auth", "basic").unwrap();
    let port = start(&mut ui);
    assert_eq!(send(port, "GET", "/api/clientes/1", &[("Authorization", "Basic YW5hOmE6Yg==")], "").status, 200);
}

#[test]
fn it_is_born_closed() {
    let (mut ui, _) = app(json!({ "address": "0.0.0.0" }));
    assert!(refused(&mut ui).contains("allow_network"));
    let (mut ui, _) = app(json!({ "secret_env": "", "allow_network": true }));
    assert!(refused(&mut ui).contains("secret_env"));
    let (mut ui, _) = app(json!({ "secret_env": "AYLIS_API_NAO_EXISTE" }));
    assert!(refused(&mut ui).contains("AYLIS_API_NAO_EXISTE"));
    let (mut ui, _) = app(json!({ "auth": "basic" }));
    assert!(refused(&mut ui).contains("auth_handler"));
}

/// Sem `secret_env`, só neste computador: o segredo é sorteado, e o token de uma execução não
/// entra na outra.
#[test]
fn without_a_secret_each_run_has_its_own() {
    let (mut one, _) = app(json!({ "secret_env": "" }));
    let (mut two, _) = app(json!({ "secret_env": "" }));
    let (a, b) = (start(&mut one), start(&mut two));
    let token = send(a, "POST", "/api/login", &[], "").body;
    let token: Value = serde_json::from_str(&token).unwrap_or(Value::String(token.clone()));
    let token = token.as_str().or_else(|| token["token"].as_str()).unwrap().to_string();
    let bearer = format!("Bearer {token}");
    assert_eq!(send(a, "GET", "/api/clientes/1", &[("Authorization", &bearer)], "").status, 200);
    assert_eq!(send(b, "GET", "/api/clientes/1", &[("Authorization", &bearer)], "").status, 401);
    assert_eq!(send(a, "GET", "/api/clientes/1", &[], "").status, 401);
}

/// O pedido que a tela Rotas e o `aylis-tool routes` montam.
#[test]
fn a_call_is_built_from_the_register() {
    use aylis_api::model::{call, modules_in, server_in};
    let layout = layout(json!({ "port": 9000 }));
    let (server, modules) = (server_in(&layout).unwrap(), modules_in(&layout));
    let route = |name: &str| modules.iter().find_map(|m| m.routes.iter().find(|r| r.name == name).map(|r| (m, r))).unwrap();
    let values = |list: &[(&str, &str)]| list.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>();
    let (m, r) = route("rotObter");
    let c = call(&server, m, r, &values(&[("id", "7"), ("detalhe", "a b&c")]), server.default_mode(), "abc").unwrap();
    assert_eq!((c.method, c.url.as_str()), ("GET", "http://127.0.0.1:9000/api/clientes/7?detalhe=a%20b%26c"));
    assert_eq!(c.headers, [("Authorization".to_string(), "Bearer abc".to_string())]);
    assert!(call(&server, m, r, &values(&[("id", "../x")]), server.default_mode(), "").unwrap().url.ends_with("/clientes/..%2Fx"));
    assert!(call(&server, m, r, &[], server.default_mode(), "").is_err(), "o caminho precisa do id");
    assert!(call(&server, m, r, &values(&[("id", "1")]), server.default_mode(), "a\r\nX: 1").is_err(), "sem cabeçalho a mais");
    let (m, r) = route("rotCriar");
    let c = call(&server, m, r, &values(&[("nome", "Ana \"A\"")]), server.default_mode(), "").unwrap();
    assert_eq!(serde_json::from_str::<Value>(&c.body.unwrap()).unwrap(), json!({ "nome": "Ana \"A\"" }));
}

#[test]
fn the_log_event_and_the_program_stays_alive() {
    let (mut ui, _) = app(json!({}));
    let id = ui.find("apiServer").unwrap();
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let list = seen.clone();
    ui.on(id, "on_request", move |_, _, args| list.borrow_mut().push(args.text().unwrap_or_default().to_string()));
    let port = start(&mut ui);
    ui.process_posted();
    assert!(!ui.is_idle(), "o console não pode terminar com a API ligada");
    send(port, "GET", "/api/nada?senha=1", &[], "");
    let since = Instant::now();
    while seen.borrow().is_empty() && since.elapsed() < Duration::from_secs(5) {
        ui.process_posted();
        ui.process_events();
        std::thread::sleep(Duration::from_millis(5));
    }
    let log: Value = serde_json::from_str(&seen.borrow()[0]).unwrap();
    assert_eq!((log["status"].as_i64(), log["path"].as_str()), (Some(404), Some("/api/nada")), "sem a query");
    ui.set_prop(id, "active", false).unwrap();
    assert!(TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(1)).is_err(), "parou de ouvir");
}

#[test]
fn turning_a_route_on_without_restarting() {
    let (mut ui, _) = app(json!({}));
    let port = start(&mut ui);
    assert_eq!(send(port, "GET", "/api/falta", &[], "").status, 501);
    let route = ui.find("rotFalta").unwrap();
    ui.set_prop(route, "enabled", false).unwrap();
    let id = ui.find("apiServer").unwrap();
    ui.invoke(id, "refresh_routes", &[]).unwrap();
    assert_eq!(send(port, "GET", "/api/falta", &[], "").status, 404);
}

#[test]
fn the_model_finds_the_mistakes() {
    let module = |routes: Value| json!({ "root": { "class": "DataModule", "name": "dm", "children": [{ "class": "ApiModule", "name": "m", "path": "/a", "children": routes }] } });
    let check = |routes: Value| model::check(&model::modules_in(&module(routes))).into_iter().map(|p| p.message).collect::<Vec<_>>().join(" | ");
    let route = |extra: Value| {
        let mut r = json!({ "class": "ApiRoute", "name": "r", "handler": "h" });
        r.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        r
    };
    assert_eq!(check(json!([route(json!({ "path": "/{id}" }))])), "");
    for (extra, text) in [
        (json!({ "handler": "" }), "sem handler"),
        (json!({ "handler": "x(){}" }), "handler inválido"),
        (json!({ "path": "/a b" }), "trecho inválido"),
        (json!({ "path": "/{id}/{id}" }), "repete"),
        (json!({ "params": [{ "name": "x", "place": "body" }] }), "não leva corpo"),
        (json!({ "params": [{ "name": "x", "place": "path" }] }), "não tem {x}"),
        (json!({ "params": [{ "name": "x", "kind": "integer", "default": "y" }] }), "valor padrão"),
        (json!({ "params": [{ "name": "x" }, { "name": "X" }] }), "repetido"),
        (json!({ "access": "public", "permission": ["p"] }), "pública"),
    ] {
        let found = check(json!([route(extra)]));
        assert!(found.contains(text), "esperado '{text}', veio '{found}'");
    }
    assert!(check(json!([route(json!({ "path": "/{id}" })), route(json!({ "path": "/{cod}", "handler": "g" }))])).contains("rota repetida"));
}

#[test]
fn the_documentation_page() {
    let docs_url = |ui: &Ui| ui.get::<ApiServer>(ui.find("apiServer").unwrap()).unwrap().docs_url();
    let (mut ui, _) = app(json!({ "title": "Loja", "description": "A API <b>da</b> loja" }));
    let port = start(&mut ui);
    assert_eq!(docs_url(&ui), format!("http://127.0.0.1:{port}/docs"));
    if cfg!(feature = "docs") {
        // Os endereços da página são relativos à pasta dela.
        let moved = send(port, "GET", "/docs", &[], "");
        assert!(moved.status == 308 && moved.head.contains("location: ./docs/"), "{}", moved.head);
        let html = send(port, "GET", "/docs/", &[], "");
        assert!(html.status == 200 && html.body.contains("app.wasm"), "{}", html.status);
        assert!(html.head.contains("script-src 'self' 'wasm-unsafe-eval' 'sha256-") && html.head.contains("connect-src 'self'") && html.head.contains("worker-src 'none'"), "{}", html.head);
        assert_eq!(send(port, "GET", "/docs/app.js", &[], "").status, 200);
    }
    assert_eq!(send(port, "GET", "/docs/nada.js", &[], "").status, 404);
    let reply = send(port, "GET", "/docs/openapi.json", &[], "");
    let doc: Value = serde_json::from_str(&reply.body).unwrap_or_else(|e| panic!("{e}: {} {}", reply.head, reply.body));
    let paths: Vec<&String> = doc["paths"].as_object().unwrap().keys().collect();
    assert!(paths.contains(&&"/api/clientes/{id}".to_string()) && !paths.iter().any(|p| p.contains("desligada")), "{paths:?}");
    assert_eq!(doc["paths"]["/api/clientes/{id}"]["get"]["responses"]["403"]["content"]["application/problem+json"]["schema"]["$ref"], "#/components/schemas/Problem");
    // Só para este computador, ela não existe para quem vem por um proxy que roda nele.
    for header in ["X-Forwarded-For", "X-Real-IP", "Forwarded"] {
        assert_eq!(send(port, "GET", "/docs/", &[(header, "203.0.113.5")], "").status, 404, "{header}");
        assert_eq!(send(port, "GET", "/docs/openapi.json", &[(header, "203.0.113.5")], "").status, 404);
    }
    assert_eq!(send(port, "GET", "/docs2", &[], "").status, 404);

    let status = |server: Value, path: &str| {
        let (mut ui, _) = app(server);
        let port = start(&mut ui);
        send(port, "GET", path, &[("X-Forwarded-For", "203.0.113.5")], "").status
    };
    assert_eq!(status(json!({ "docs": "public", "docs_path": "/ajuda" }), "/ajuda/openapi.json"), 200);
    let (mut ui, _) = app(json!({ "docs": "off" }));
    let port = start(&mut ui);
    assert_eq!((send(port, "GET", "/docs", &[], "").status, docs_url(&ui)), (404, String::new()));
    // Uma rota do app no mesmo caminho vale mais que a página.
    let (mut ui, _) = app(json!({ "docs_path": "/api/erro" }));
    let port = start(&mut ui);
    assert_eq!(send(port, "GET", "/api/erro", &[], "").status, 500);
}

struct Files(Vec<(&'static str, &'static str)>);

impl aylis_core::platform::ResourceService for Files {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.iter().find(|(p, _)| *p == path).map(|(_, text)| text.as_bytes().to_vec())
    }

    fn list(&self, prefix: &str) -> Vec<String> {
        self.0.iter().filter(|(p, _)| p.starts_with(prefix)).map(|(p, _)| p.to_string()).collect()
    }
}

/// O arquivo das estatísticas de um teste, apagado no fim.
struct StatsFile(std::path::PathBuf);

impl StatsFile {
    fn new(name: &str) -> StatsFile {
        let dir = std::env::temp_dir().join(format!("aylis-api-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        StatsFile(dir)
    }

    fn path(&self) -> String {
        self.0.join("stats.db").to_string_lossy().into_owned()
    }
}

impl Drop for StatsFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
#[cfg(feature = "stats")]
fn a_custom_page_comes_from_the_assets_of_the_project() {
    let (mut ui, _) = app(json!({ "docs_page": "assets/docs", "metrics": true, "stats_path": "/numeros", "stats_page": "assets/stats", "stats_days": 0 }));
    ui.services_mut().resources = Some(Box::new(Files(vec![("assets/docs/index.html", "<p>a minha</p>"), ("assets/docs/pkg/x.js", "1"), ("assets/stats/index.html", "<p>os meus</p>"), ("assets/senha.txt", "segredo")])));
    let port = start(&mut ui);
    assert_eq!(send(port, "GET", "/docs/", &[], "").body, "<p>a minha</p>");
    assert_eq!(send(port, "GET", "/docs/pkg/x.js", &[], "").body, "1");
    assert_eq!(send(port, "GET", "/numeros/", &[], "").body, "<p>os meus</p>");
    // Os dados são os mesmos, e o resto dos assets não aparece.
    assert_eq!(send(port, "GET", "/docs/openapi.json", &[], "").json()["openapi"], "3.0.3");
    assert!(send(port, "GET", "/numeros/data.json", &[], "").json()["routes"].is_array());
    for path in ["/docs/senha.txt", "/docs/../senha.txt", "/docs/%2e%2e/senha.txt", "/numeros/pkg/x.js"] {
        assert_eq!(send(port, "GET", path, &[], "").status, 404, "{path}");
    }

    let (mut ui, _) = app(json!({ "docs_page": "assets/docs" }));
    ui.services_mut().resources = Some(Box::new(Files(vec![("assets/outra/index.html", "x")])));
    assert!(refused(&mut ui).contains("assets/docs"));
    for (bad, text) in [(json!({ "docs_page": "../docs" }), "docs_page"), (json!({ "stats_path": "/stats" }), "metrics"), (json!({ "metrics": true, "stats_path": "/docs" }), "não podem ser o mesmo")] {
        let (mut ui, _) = app(bad);
        let found = refused(&mut ui);
        assert!(found.contains(text), "esperado '{text}', veio '{found}'");
    }
}

#[test]
#[cfg(feature = "stats")]
fn the_numbers_of_the_statistics_page() {
    // SAFETY: só este teste usa a variável.
    unsafe { std::env::set_var("AYLIS_API_TEST_STATS", "um-token-de-teste") };
    let custom = || Some(Box::new(Files(vec![("assets/stats/index.html", "a página")])) as Box<dyn aylis_core::platform::ResourceService>);
    let file = StatsFile::new("numbers");
    let server = json!({ "title": "Loja", "metrics": true, "stats_path": "/stats", "stats_page": "assets/stats", "stats_days": 3, "stats_file": file.path() });
    let (mut ui, _) = app(server.clone());
    ui.services_mut().resources = custom();
    let port = start(&mut ui);
    let url = ui.get_prop(ui.find("apiServer").unwrap(), "stats_url").unwrap();
    assert_eq!(url.to_str().unwrap(), format!("http://127.0.0.1:{port}/stats"));
    for path in ["/api/login", "/api/erro", "/api/erro", "/nada"] {
        send(port, if path == "/api/login" { "POST" } else { "GET" }, path, &[], "");
    }
    // Reler a página não muda os números.
    for _ in 0..3 {
        send(port, "GET", "/stats/data.json", &[], "");
        send(port, "GET", "/stats/", &[], "");
    }
    let data = send(port, "GET", "/stats/data.json", &[], "").json();
    let of = |route: &str, name: &str| data["routes"].as_array().unwrap().iter().find(|r| r["route"] == route).unwrap_or_else(|| panic!("{route}: {data}"))[name].as_i64();
    assert_eq!((of("GET /api/erro", "requests"), of("GET /api/erro", "failed"), of("POST /api/login", "failed"), of("-", "requests")), (Some(2), Some(2), Some(0), Some(1)));
    assert!(data["title"] == "Loja" && data["days"] == 3 && data["calls"] == true && data["now"].as_i64() >= data["since"].as_i64(), "{data}");
    // O mesmo, guardado: a rota, de onde veio, quem era e quanto demorou.
    let calls = |route: &str, more: &str| send(port, "GET", &format!("/stats/calls.json?route={}{more}", route.replace(' ', "%20").replace('/', "%2F")), &[], "");
    let token = send(port, "POST", "/api/login", &[], "").json()["token"].as_str().unwrap().to_string();
    let trusted = [("Authorization", format!("Bearer {token}"))];
    send(port, "GET", "/api/clientes/7?detalhe=true", &trusted.iter().map(|(n, v)| (*n, v.as_str())).collect::<Vec<_>>(), "");
    let found = calls("GET /api/clientes/{id}", "").json();
    let call = &found["calls"][0];
    assert_eq!((call["ip"].as_str(), call["user"].as_str(), call["status"].as_i64(), call["path"].as_str()), (Some("127.0.0.1"), Some("ana"), Some(200), Some("/api/clientes/7")), "{found}");
    assert!(call["ms"].as_f64().unwrap() > 0.0 && call["bytes_out"].as_i64().unwrap() > 10, "{call}");
    let logins = calls("POST /api/login", "").json();
    assert_eq!((logins["calls"].as_array().unwrap().len(), logins["calls"][0]["user"].as_str(), logins["more"].as_bool()), (2, Some(""), Some(false)), "quem ainda não entrou não tem nome");
    assert_eq!(calls("POST /api/login", &format!("&before={}", logins["calls"][0]["id"])).json()["calls"].as_array().unwrap().len(), 1);
    assert_eq!(calls("POST /api/login", "&before=x").status, 400);
    assert_eq!(calls("GET /nada", "").json()["calls"], json!([]));
    for bad in ["minutes=0", "minutes=x", "minutes=99999999", "minutes=60&step=7", "minutes=43200&step=10"] {
        assert_eq!(send(port, "GET", &format!("/stats/history.json?{bad}"), &[], "").status, 400, "{bad}");
    }
    let past = send(port, "GET", "/stats/history.json?minutes=1440&step=10", &[], "").json();
    assert_eq!(past["points"]["requests"].as_array().unwrap().len(), 8640);
    // Sem um token, a página e os números são só deste computador.
    let outside = ("X-Forwarded-For", "203.0.113.5");
    assert_eq!(send(port, "GET", "/stats/", &[outside], "").status, 404);
    for path in ["data.json", "history.json", "calls.json?route=x"] {
        assert_eq!(send(port, "GET", &format!("/stats/{path}"), &[outside], "").status, 401, "{path}");
    }

    // Com ele, a página abre para todos, e os números pedem o token até aqui.
    let mut server = server;
    server["metrics_token_env"] = "AYLIS_API_TEST_STATS".into();
    let (mut ui, _) = app(server);
    ui.services_mut().resources = custom();
    let port = start(&mut ui);
    assert_eq!(send(port, "GET", "/stats/", &[outside], "").status, 200);
    for wrong in [vec![], vec![("Authorization", "Bearer outro")], vec![("Authorization", "um-token-de-teste")]] {
        assert_eq!(send(port, "GET", "/stats/data.json", &wrong, "").status, 401, "{wrong:?}");
    }
    let reply = send(port, "GET", "/stats/data.json", &[outside, ("Authorization", "Bearer um-token-de-teste")], "");
    assert!(reply.status == 200 && reply.head.contains("cache-control: no-store"), "{}", reply.head);
}

/// Quem vê a página das estatísticas (o `stats`), para quem está neste computador e na rede.
#[test]
#[cfg(feature = "stats")]
fn who_sees_the_statistics() {
    // SAFETY: só este teste usa a variável.
    unsafe { std::env::set_var("AYLIS_API_TEST_STATS_WHO", "um-token-de-teste") };
    let outside = ("X-Forwarded-For", "203.0.113.5");
    let seen = |stats: &str, token: &str| {
        let (mut ui, _) = app(json!({ "metrics": true, "metrics_path": "/metrics", "metrics_token_env": token, "stats": stats, "stats_path": "/stats", "stats_page": "assets/stats", "stats_days": 0 }));
        ui.services_mut().resources = Some(Box::new(Files(vec![("assets/stats/index.html", "a página")])));
        let port = start(&mut ui);
        let get = |path: &str, headers: &[(&str, &str)]| send(port, "GET", path, headers, "").status;
        // As métricas do Prometheus não seguem o `stats`.
        assert_eq!(get("/metrics", &[outside]), 401, "{stats}");
        [get("/stats/", &[]), get("/stats/data.json", &[]), get("/stats/", &[outside]), get("/stats/data.json", &[outside])]
    };
    assert_eq!(seen("auto", ""), [200, 200, 404, 401]);
    assert_eq!(seen("auto", "AYLIS_API_TEST_STATS_WHO"), [200, 401, 200, 401]);
    for token in ["", "AYLIS_API_TEST_STATS_WHO"] {
        assert_eq!(seen("local", token), [200, 200, 404, 404]);
        assert_eq!(seen("public", token), [200; 4]);
        assert_eq!(seen("off", token), [404; 4]);
    }
}

#[test]
#[cfg(feature = "stats-page")]
fn the_ready_statistics_page() {
    let (mut ui, _) = app(json!({ "metrics": true, "stats_path": "/stats", "stats_days": 0 }));
    let port = start(&mut ui);
    assert!(send(port, "GET", "/stats/", &[], "").body.contains("app.wasm"));
}

#[test]
#[cfg(feature = "stats")]
fn what_was_counted_survives_a_restart() {
    let file = StatsFile::new("restart");
    let server = json!({ "metrics": true, "stats_path": "/stats", "stats_page": "assets/stats", "stats_file": file.path(), "stats_calls": 0 });
    let open = || {
        let (mut ui, _) = app(server.clone());
        ui.services_mut().resources = Some(Box::new(Files(vec![("assets/stats/index.html", "x")])));
        let port = start(&mut ui);
        (ui, port)
    };
    for round in 1..=2 {
        let (mut ui, port) = open();
        (0..3).for_each(|_| drop(send(port, "GET", "/api/erro", &[], "")));
        // Parar grava o que falta.
        let id = ui.find("apiServer").unwrap();
        ui.set_prop(id, "active", false).unwrap();
        ui.set_time(ui.time() + 1.0);
        ui.run_timers();
        drop(ui);
        let (_ui, port) = open();
        for step in ["10", "60", "3600"] {
            let past = send(port, "GET", &format!("/stats/history.json?minutes=60&step={step}"), &[], "").json();
            let failed: i64 = past["points"]["failed"].as_array().unwrap().iter().filter_map(Value::as_i64).sum();
            assert_eq!((failed, past["routes"][0]["requests"].as_i64()), (round * 3, Some(round * 3)), "{step}: {past}");
        }
        // Sem guardar as chamadas, a lista fica vazia.
        assert_eq!(send(port, "GET", "/stats/calls.json?route=GET%20%2Fapi%2Ferro", &[], "").json()["calls"], json!([]));
        assert_eq!(send(port, "GET", "/stats/data.json", &[], "").json()["calls"], false);
    }
}

#[test]
#[cfg(feature = "stats")]
fn a_file_that_does_not_open_does_not_stop_the_api() {
    let file = StatsFile::new("blocked");
    std::fs::create_dir_all(file.path()).unwrap();
    let (mut ui, _) = app(json!({ "metrics": true, "stats_path": "/stats", "stats_page": "assets/stats", "stats_file": file.path() }));
    ui.services_mut().resources = Some(Box::new(Files(vec![("assets/stats/index.html", "x")])));
    let port = start(&mut ui);
    assert_eq!(send(port, "GET", "/stats/data.json", &[], "").json()["days"], 0);
    assert_eq!(send(port, "GET", "/stats/history.json", &[], "").status, 404);
}
