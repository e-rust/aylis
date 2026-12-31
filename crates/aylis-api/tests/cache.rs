//! As respostas guardadas das rotas (o `cache_time`): de quem é cada uma, os pedidos iguais juntos,
//! o que limpa, o 304 e as cópias do programa.
#![cfg(feature = "server")]

mod support;

use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aylis_api::{ApiContext, ApiCredentials, ApiError, ApiRepeated, ApiResponse, ApiSaved, ApiSharedStore, ApiUser, clear_cache, register_auth, register_route, set_shared_store};
use aylis_core::Ui;
use serde_json::{Value, json};
use support::{Reply, new_ui, send, start};

type Calls = Arc<AtomicUsize>;

/// `GET /clientes/{id}` com estas propriedades (o handler demora 100 ms e responde quantas vezes
/// rodou e para quem), a mesma rota pública em `/livre/{id}`, e as que gravam.
fn load(server: Value, route: Value) -> (Ui, Calls) {
    let merge = |mut base: Value, more: &Value| {
        more.as_object().unwrap().iter().for_each(|(k, v)| base[k] = v.clone());
        base
    };
    let server = merge(json!({ "class": "ApiServer", "name": "apiServer", "port": 0, "base_path": "/api", "log": false, "auth": ["api_key"], "auth_handler": "conferir", "metrics": true }), &server);
    let cache = merge(json!({ "cache_time": 60_000, "cache_names": ["clientes", "cliente {id}"] }), &route);
    let params = json!([{ "name": "id" }, { "name": "X-Idioma", "place": "header" }]);
    let read = merge(json!({ "class": "ApiRoute", "name": "rotLer", "path": "/clientes/{id}", "handler": "ler", "permission": ["ler"], "params": params }), &cache);
    let free = merge(json!({ "class": "ApiRoute", "name": "rotLivre", "path": "/livre/{id}", "handler": "ler", "access": "public", "params": params }), &cache);
    let write = |name: &str, path: &str, clear: &str| json!({ "class": "ApiRoute", "name": name, "methods": "post", "path": path, "handler": "gravar", "cache_clear": clear.split(';').map(str::trim).filter(|t| !t.is_empty()).collect::<Vec<_>>() });
    let layout = json!({ "aylis": 1, "root": { "class": "DataModule", "name": "dm", "children": [server, { "class": "ApiModule", "name": "mod", "children": [
        read, free,
        write("rotGravar", "/clientes/{id}", "cliente {id}"),
        write("rotTudo", "/tudo/{id}", "*"),
        write("rotCodigo", "/codigo/{id}", ""),
        { "class": "ApiRoute", "name": "rotNumeros", "path": "/numeros", "handler": "numeros", "access": "public" }
    ] }] } });
    let mut ui = new_ui();
    let calls = Calls::default();
    let c = calls.clone();
    register_route(&mut ui, "dm.ler", move |r, ctx| {
        let n = c.fetch_add(1, SeqCst) + 1;
        std::thread::sleep(Duration::from_millis(100));
        let who = ctx.user().map(|u| u.id.clone()).unwrap_or_default();
        let reply = ApiResponse::json(&json!({ "n": n, "who": who, "language": r.optional::<String>("X-Idioma")? }));
        match r.required::<String>("id")?.as_str() {
            "falha" => Err(ApiError::internal("caiu")),
            "biscoito" => Ok(reply.with_header("Set-Cookie", "a=1")),
            "nunca" => Ok(reply.with_header("Cache-Control", "no-store")),
            "criado" => Ok(reply.with_status(201)),
            "grande" => Ok(ApiResponse::bytes("text/plain", vec![b'a'; 300_000])),
            _ => Ok(reply),
        }
    });
    register_route(&mut ui, "dm.gravar", |r, ctx| {
        let id: String = r.required("id")?;
        if id == "recusa" {
            return Err(ApiError::conflict("não"));
        }
        if ctx.route().contains("/codigo/") {
            ctx.clear_cache(&format!("cliente {id}"));
        }
        Ok(ApiResponse::no_content())
    });
    register_route(&mut ui, "dm.numeros", |_, ctx| Ok(ApiResponse::json(&ctx.metrics())));
    register_auth(&mut ui, "dm.conferir", |c, _: &ApiContext| match c {
        ApiCredentials::ApiKey(k) => Ok(ApiUser::new(k, if k == "sem" { &[] } else { &["ler"] })),
        _ => Err(ApiError::unauthorized()),
    });
    aylis_json::load(&mut ui, &layout.to_string(), None).unwrap();
    (ui, calls)
}

fn get(port: u16, path: &str, who: &str, more: &[(&str, &str)]) -> Reply {
    let mut headers = vec![("X-Api-Key", who)];
    headers.extend_from_slice(more);
    send(port, "GET", path, &headers, "")
}

/// Quantas vezes o handler tinha rodado quando esta resposta foi feita.
fn n(reply: &Reply) -> i64 {
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.json()["n"].as_i64().unwrap()
}

#[test]
fn each_user_has_their_own() {
    let (mut ui, calls) = load(json!({}), json!({}));
    let port = start(&mut ui).unwrap();
    let first = get(port, "/clientes/1", "ana", &[]);
    assert_eq!((n(&first), first.header("cache-status")), (1, Some("Aylis; fwd=miss")));
    let began = Instant::now();
    let again = get(port, "/clientes/1", "ana", &[]);
    assert_eq!((n(&again), again.header("cache-status"), again.body == first.body), (1, Some("Aylis; hit"), true));
    assert!(began.elapsed() < Duration::from_millis(90), "{:?}", began.elapsed());
    assert_eq!((again.header("content-type"), again.header("cache-control"), again.header("vary")), (Some("application/json"), Some("private, no-cache"), Some("Authorization, X-Api-Key, X-Idioma")));

    let other = get(port, "/clientes/1", "bia", &[]);
    assert_eq!((n(&other), other.json()["who"].as_str()), (2, Some("bia")));
    // O que muda a resposta é outra entrada; a ordem da query, não.
    assert_eq!(n(&get(port, "/clientes/2", "ana", &[])), 3);
    assert_eq!(n(&get(port, "/clientes/1", "ana", &[("X-Idioma", "fr")])), 4);
    assert_eq!(n(&get(port, "/clientes/1?a=1&b=2", "ana", &[])), 5);
    assert_eq!(n(&get(port, "/clientes/1?b=2&a=1", "ana", &[])), 5);
    // O acesso vem antes do guardado.
    assert_eq!((get(port, "/clientes/1", "sem", &[]).status, send(port, "GET", "/clientes/1", &[], "").status), (403, 401));
    assert_eq!(calls.load(SeqCst), 5);

    // Numa rota pública, e na que o autor marcou, uma só para todos.
    assert_eq!(n(&send(port, "GET", "/livre/1", &[], "")), 6);
    let free = get(port, "/livre/1", "ana", &[]);
    assert_eq!((n(&free), free.header("cache-control"), free.header("vary")), (6, Some("public, no-cache"), Some("X-Idioma")));
    let (mut ui, _calls) = load(json!({}), json!({ "cache_by": "everyone", "cache_browser": 30_000 }));
    let port = start(&mut ui).unwrap();
    assert_eq!([n(&get(port, "/clientes/1", "ana", &[])), n(&get(port, "/clientes/1", "bia", &[]))], [1, 1]);
    assert_eq!(get(port, "/clientes/1", "sem", &[]).status, 403);
    assert_eq!(get(port, "/clientes/1", "bia", &[]).header("cache-control"), Some("private, max-age=30"));
}

#[test]
fn the_same_requests_together_run_once() {
    let (mut ui, calls) = load(json!({}), json!({ "max_concurrent": 1 }));
    let port = start(&mut ui).unwrap();
    let together = |path: &'static str| -> Vec<u16> { std::thread::scope(|s| (0..20).map(|_| s.spawn(move || send(port, "GET", path, &[], "").status)).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).collect()) };
    assert_eq!(together("/livre/1"), [200; 20], "quem espera a resposta de outro não ocupa a vaga da rota");
    assert_eq!(calls.load(SeqCst), 1);

    // O que não se guarda não prende ninguém numa fila.
    let (mut ui, calls) = load(json!({}), json!({}));
    let port = start(&mut ui).unwrap();
    let began = Instant::now();
    let all: Vec<u16> = std::thread::scope(|s| (0..8).map(|_| s.spawn(move || send(port, "GET", "/livre/falha", &[], "").status)).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).collect());
    assert_eq!(all, [500; 8]);
    assert!(calls.load(SeqCst) >= 2 && began.elapsed() < Duration::from_millis(700), "{} em {:?}", calls.load(SeqCst), began.elapsed());
}

#[test]
fn what_is_not_kept() {
    let (mut ui, calls) = load(json!({ "cache_size": 1_000_000 }), json!({}));
    let port = start(&mut ui).unwrap();
    for (path, status) in [("/livre/falha", 500), ("/livre/biscoito", 200), ("/livre/nunca", 200), ("/livre/criado", 201), ("/livre/grande", 200)] {
        let before = calls.load(SeqCst);
        for _ in 0..2 {
            let r = send(port, "GET", path, &[], "");
            assert_eq!(r.status, status, "{path}");
            assert!(r.header("cache-status").is_none_or(|c| !c.contains("hit")), "{path}");
        }
        assert_eq!(calls.load(SeqCst), before + 2, "{path}");
    }
    assert_eq!(send(port, "GET", "/livre/nunca", &[], "").header("cache-control"), Some("no-store"));
    assert_eq!(send(port, "GET", "/livre/grande", &[], "").body.len(), 300_000);
    // Sem memória, a rota só responde; e o tempo acaba.
    let (mut ui, calls) = load(json!({ "cache_size": 0 }), json!({}));
    let port = start(&mut ui).unwrap();
    assert_eq!([n(&send(port, "GET", "/livre/1", &[], "")), n(&send(port, "GET", "/livre/1", &[], ""))], [1, 2]);
    assert_eq!(calls.load(SeqCst), 2);
    let (mut ui, _calls) = load(json!({}), json!({ "cache_time": 300 }));
    let port = start(&mut ui).unwrap();
    assert_eq!([n(&send(port, "GET", "/livre/1", &[], "")), n(&send(port, "GET", "/livre/1", &[], ""))], [1, 1]);
    std::thread::sleep(Duration::from_millis(350));
    assert_eq!(n(&send(port, "GET", "/livre/1", &[], "")), 2);
}

#[test]
fn writing_clears_what_it_changed() {
    let (mut ui, _calls) = load(json!({}), json!({}));
    let port = start(&mut ui).unwrap();
    let read = |id: &str| n(&get(port, &format!("/clientes/{id}"), "ana", &[]));
    let write = |path: &str| send(port, "POST", path, &[("X-Api-Key", "ana")], "").status;
    assert_eq!([read("1"), read("2"), read("recusa")], [1, 2, 3]);
    assert_eq!(write("/clientes/1"), 204);
    assert_eq!([read("1"), read("2")], [4, 2]);
    assert_eq!(write("/clientes/recusa"), 409);
    assert_eq!(read("recusa"), 3, "a que falhou não mudou nada");
    assert_eq!(write("/codigo/2"), 204);
    assert_eq!([read("1"), read("2")], [4, 5]);
    assert_eq!(write("/tudo/9"), 204);
    assert_eq!([read("1"), read("2")], [6, 7]);
    // A partir dos componentes.
    clear_cache(&mut ui, "clientes");
    assert_eq!([read("1"), read("2")], [8, 9]);

    // Limpo enquanto o handler lê: o que ele leu antes não fica.
    write("/tudo/9");
    let old = std::thread::scope(|s| {
        let old = s.spawn(|| read("1"));
        std::thread::sleep(Duration::from_millis(40));
        assert_eq!(write("/clientes/1"), 204);
        old.join().unwrap()
    });
    assert_eq!((old, read("1")), (10, 11));
}

#[test]
fn what_did_not_change_goes_without_the_body() {
    let (mut ui, calls) = load(json!({}), json!({}));
    let port = start(&mut ui).unwrap();
    let first = send(port, "GET", "/livre/1", &[], "");
    let mark = first.header("etag").unwrap().to_string();
    let again = send(port, "GET", "/livre/1", &[("If-None-Match", &mark)], "");
    assert_eq!((again.status, again.body.as_str(), again.header("etag"), again.header("cache-control")), (304, "", Some(mark.as_str()), Some("public, no-cache")));
    // O HEAD aproveita, com o tamanho de verdade, e sozinho não guarda.
    let head = send(port, "HEAD", "/livre/1", &[], "");
    assert_eq!((head.status, head.body.as_str(), head.header("content-length").map(|l| l.parse().unwrap())), (200, "", Some(first.body.len())));
    assert_eq!(calls.load(SeqCst), 1);
    send(port, "HEAD", "/livre/2", &[], "");
    assert!(!send(port, "GET", "/livre/2", &[], "").body.is_empty());
    assert_eq!(calls.load(SeqCst), 3);

    let numbers = send(port, "GET", "/numeros", &[], "").json();
    let m = numbers.as_array().unwrap().iter().find(|m| m["route"] == "GET /api/livre/{id}").unwrap();
    assert_eq!((m["requests"].as_u64(), m["cached"].as_u64()), (Some(5), Some(2)), "{m}");
}

/// Um lugar comum que só leva os avisos.
#[derive(Clone, Default)]
struct Notices {
    all: Arc<Mutex<Vec<Vec<u8>>>>,
    read: Arc<Mutex<usize>>,
}

impl ApiSharedStore for Notices {
    fn acquire(&self, _: &str, _: &str, _: u32, _: Duration) -> Result<bool, ApiError> {
        Ok(true)
    }
    fn renew(&self, _: &str, _: Duration) -> Result<(), ApiError> {
        Ok(())
    }
    fn release(&self, _: &str) -> Result<(), ApiError> {
        Ok(())
    }
    fn count(&self, _: &str, window: Duration) -> Result<(u32, Duration), ApiError> {
        Ok((1, window))
    }
    fn begin(&self, _: &str, _: &str, _: &str, _: Duration) -> Result<ApiRepeated, ApiError> {
        Ok(ApiRepeated::New)
    }
    fn finish(&self, _: &str, _: &str, _: Option<&ApiSaved>, _: Duration) -> Result<(), ApiError> {
        Ok(())
    }
    fn publish(&self, messages: &[Vec<u8>]) -> Result<(), ApiError> {
        self.all.lock().unwrap().extend_from_slice(messages);
        Ok(())
    }
    fn received(&self) -> Result<Vec<Vec<u8>>, ApiError> {
        let (all, mut read) = (self.all.lock().unwrap(), self.read.lock().unwrap());
        let new = all[*read..].to_vec();
        *read = all.len();
        Ok(new)
    }
}

#[test]
fn clearing_reaches_the_other_copies() {
    let all = Arc::new(Mutex::new(Vec::new()));
    let copy = || {
        let (mut ui, calls) = load(json!({}), json!({}));
        set_shared_store(&mut ui, Notices { all: all.clone(), read: Arc::default() });
        let port = start(&mut ui).unwrap();
        (ui, calls, port)
    };
    let (a, b) = (copy(), copy());
    let read = |port: u16, id: &str| n(&get(port, &format!("/clientes/{id}"), "ana", &[]));
    // Cada cópia tem a sua memória.
    assert_eq!([read(a.2, "1"), read(b.2, "1"), read(b.2, "2")], [1, 1, 2]);
    assert_eq!(send(a.2, "POST", "/clientes/1", &[("X-Api-Key", "ana")], "").status, 204);
    assert_eq!(read(a.2, "1"), 2, "na que gravou, na hora");
    let began = Instant::now();
    while read(b.2, "1") == 1 {
        assert!(began.elapsed() < Duration::from_secs(1), "a outra cópia não limpou");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!((read(b.2, "1"), read(b.2, "2")), (3, 2));
}

#[test]
fn the_wrong_registers() {
    for (route, what) in [
        (json!({ "methods": "post" }), "o cache_time é para as rotas GET"),
        (json!({ "cache_time": 0 }), "diga no cache_time por quanto tempo"),
        (json!({ "cache_names": ["cliente {codigo}"] }), "a rota não tem o parâmetro 'codigo'"),
        (json!({ "cache_names": ["cliente {id"] }), "falta fechar a chave"),
        (json!({ "cache_names": ["outros"] }), "nenhuma rota guarda com o nome 'cliente {id}'"),
    ] {
        let (mut ui, _) = load(json!({}), route);
        let error = start(&mut ui).unwrap_err();
        assert!(error.contains(what), "{error}");
    }
}
