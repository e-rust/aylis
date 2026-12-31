//! Quanto uma rota aceita: um por vez, um por valor, por minuto, o pedido repetido e os números que
//! sobram disso (as métricas). Os mesmos casos com duas cópias do servidor dividindo um lugar comum.
#![cfg(feature = "server")]

mod support;

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aylis_api::{ApiContext, ApiError, ApiRepeated, ApiResponse, ApiSaved, ApiSharedStore, ApiUser, register_auth, register_route, set_shared_store};
use aylis_core::Ui;
use serde_json::{Value, json};
use support::{Reply, new_ui, send, start};

/// O que os handlers fizeram.
#[derive(Default)]
struct Work {
    calls: AtomicUsize,
    now: AtomicUsize,
    most: AtomicUsize,
}

impl Work {
    fn run(&self, ms: u64) -> usize {
        let n = self.calls.fetch_add(1, SeqCst) + 1;
        self.most.fetch_max(self.now.fetch_add(1, SeqCst) + 1, SeqCst);
        std::thread::sleep(Duration::from_millis(ms));
        self.now.fetch_sub(1, SeqCst);
        n
    }

    fn calls(&self) -> usize {
        self.calls.load(SeqCst)
    }

    fn most(&self) -> usize {
        self.most.load(SeqCst)
    }
}

/// Um servidor com uma rota `POST /pedidos/{pedido}` (200 ms) com estas propriedades, e outra
/// (`/cancelar/{numero}`) com as de `other`.
fn load(server: Value, route: Value, other: Value) -> (Ui, Arc<Work>) {
    let merge = |mut base: Value, more: Value| {
        more.as_object().unwrap().iter().for_each(|(k, v)| base[k] = v.clone());
        base
    };
    let server = merge(json!({ "class": "ApiServer", "name": "apiServer", "port": 0, "base_path": "/api", "log": false, "auth": ["api_key"], "auth_handler": "conferir" }), server);
    let body = json!([{ "name": "nota", "place": "body" }]);
    let one = merge(json!({ "class": "ApiRoute", "name": "rotFaturar", "methods": "post", "path": "/pedidos/{pedido}", "handler": "faturar", "params": body }), route);
    let two = merge(json!({ "class": "ApiRoute", "name": "rotCancelar", "methods": "post", "path": "/cancelar/{numero}", "handler": "cancelar" }), other);
    let read = json!({ "class": "ApiRoute", "name": "rotNumeros", "path": "/numeros", "handler": "numeros" });
    let layout = json!({ "aylis": 1, "root": { "class": "DataModule", "name": "dm", "children": [server, { "class": "ApiModule", "name": "mod", "children": [one, two, read] }] } });
    let mut ui = new_ui();
    let work = Arc::new(Work::default());
    let w = work.clone();
    register_route(&mut ui, "dm.faturar", move |r, ctx| {
        let pedido: String = r.required("pedido")?;
        let _lock = if pedido.starts_with("trava") { Some(ctx.lock("a mesma")?) } else { None };
        let n = w.run(200);
        match pedido.as_str() {
            "falha" if n == 1 => Err(ApiError::internal("caiu no meio")),
            "panico" if n == 1 => panic!("estourou"),
            "recusa" if n == 1 => Err(ApiError::conflict("sem estoque")),
            "grande" => Ok(ApiResponse::bytes("text/plain", vec![b'a'; 300 * 1024])),
            _ => Ok(ApiResponse::created(&json!({ "n": n })).with_header("x-numero", n.to_string())),
        }
    });
    let w = work.clone();
    register_route(&mut ui, "dm.cancelar", move |_, _| Ok(ApiResponse::json(&json!({ "n": w.run(200) }))));
    register_route(&mut ui, "dm.numeros", |_, ctx| Ok(ApiResponse::json(&ctx.metrics())));
    register_auth(&mut ui, "dm.conferir", |c, _: &ApiContext| match c {
        aylis_api::ApiCredentials::ApiKey(k) => Ok(ApiUser::new(k, &[]).with("empresa", k.split('-').next().unwrap_or_default())),
        _ => Err(ApiError::unauthorized()),
    });
    aylis_json::load(&mut ui, &layout.to_string(), None).unwrap();
    (ui, work)
}

fn post(port: u16, path: &str, who: &str, more: &[(&str, &str)], body: &str) -> Reply {
    let mut headers = vec![("X-Api-Key", who)];
    headers.extend_from_slice(more);
    send(port, "POST", path, &headers, body)
}

/// Os mesmos pedidos ao mesmo tempo; os status, em ordem.
fn together(calls: Vec<Box<dyn Fn() -> Reply + Send + Sync>>) -> Vec<u16> {
    let mut all: Vec<u16> = std::thread::scope(|s| calls.iter().map(|c| s.spawn(|| c().status)).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).collect());
    all.sort_unstable();
    all
}

fn same(port: u16, n: usize, path: &'static str, who: &'static str) -> Vec<u16> {
    together((0..n).map(|_| Box::new(move || post(port, path, who, &[], "")) as _).collect())
}

#[test]
fn one_at_a_time() {
    let (mut ui, work) = load(json!({}), json!({ "max_concurrent": 1 }), json!({}));
    let port = start(&mut ui).unwrap();
    assert_eq!(same(port, 5, "/pedidos/1", "ana"), [201, 429, 429, 429, 429]);
    assert_eq!((work.calls(), work.most()), (1, 1));
    // Livre assim que a resposta chega: em seguida, nunca é recusado.
    for _ in 0..5 {
        assert_eq!(post(port, "/pedidos/1", "ana", &[], "").status, 201);
    }
    let busy = std::thread::scope(|s| {
        s.spawn(|| post(port, "/pedidos/1", "ana", &[], ""));
        std::thread::sleep(Duration::from_millis(60));
        post(port, "/pedidos/1", "ana", &[], "")
    });
    assert_eq!((busy.status, busy.header("retry-after")), (429, Some("1")));
}

#[test]
fn waiting_for_the_turn() {
    let (mut ui, work) = load(json!({}), json!({ "max_concurrent": 2, "when_busy": "wait" }), json!({}));
    let port = start(&mut ui).unwrap();
    let began = Instant::now();
    assert_eq!(same(port, 6, "/pedidos/1", "ana"), [201; 6]);
    assert_eq!((work.calls(), work.most()), (6, 2));
    assert!(began.elapsed() >= Duration::from_millis(590), "três voltas de dois: {:?}", began.elapsed());

    // Esperar também tem prazo, e quem desistiu não fica com a vaga.
    let (mut ui, work) = load(json!({ "request_timeout": 300 }), json!({ "max_concurrent": 1, "when_busy": "wait" }), json!({}));
    let port = start(&mut ui).unwrap();
    let all = same(port, 4, "/pedidos/1", "ana");
    assert!(all.contains(&201) && all.contains(&504), "{all:?}");
    std::thread::sleep(Duration::from_millis(450));
    assert_eq!(post(port, "/pedidos/1", "ana", &[], "").status, 201);
    assert_eq!(work.most(), 1);
}

#[test]
fn one_for_each_value() {
    let (mut ui, work) = load(json!({}), json!({ "lock_by": ["pedido"] }), json!({}));
    let port = start(&mut ui).unwrap();
    let call = |path: &'static str| Box::new(move || post(port, path, "ana", &[], "")) as Box<dyn Fn() -> Reply + Send + Sync>;
    assert_eq!(together(vec![call("/pedidos/1"), call("/pedidos/1"), call("/pedidos/2"), call("/pedidos/3"), call("/pedidos/3")]), [201, 201, 201, 409, 409]);
    assert_eq!((work.calls(), work.most()), (3, 3));

    // A mesma trava em duas rotas, com nomes de parâmetro diferentes; e por empresa.
    let lock = |name: &str| json!({ "lock_by": ["@user.empresa", name], "lock_name": "pedido" });
    let (mut ui, _) = load(json!({}), lock("pedido"), lock("numero"));
    let port = start(&mut ui).unwrap();
    let call = |path: &'static str, who: &'static str| Box::new(move || post(port, path, who, &[], "")) as Box<dyn Fn() -> Reply + Send + Sync>;
    let mut two = together(vec![call("/pedidos/1", "a-ana"), call("/cancelar/1", "a-bia")]);
    two.sort_unstable();
    assert!(two == [200, 409] || two == [201, 409], "{two:?}");
    assert_eq!(together(vec![call("/pedidos/1", "a-ana"), call("/cancelar/1", "b-caio")]), [200, 201], "outra empresa, outro pedido");

    // A chave que depende de um parâmetro que não veio não trava.
    let (mut ui, _) = load(json!({}), json!({ "lock_by": ["nota"] }), json!({}));
    let port = start(&mut ui).unwrap();
    assert_eq!(same(port, 3, "/pedidos/1", "ana"), [201; 3]);
    let with = |nota: &'static str| Box::new(move || post(port, "/pedidos/1", "ana", &[], nota)) as Box<dyn Fn() -> Reply + Send + Sync>;
    assert_eq!(together(vec![with(r#"{"nota":"a"}"#), with(r#"{"nota":"a"}"#), with(r#"{"nota":"b"}"#)]), [201, 201, 409]);
}

#[test]
fn a_lock_from_the_handler() {
    let (mut ui, work) = load(json!({}), json!({}), json!({}));
    let port = start(&mut ui).unwrap();
    let call = |path: &'static str| Box::new(move || post(port, path, "ana", &[], "")) as Box<dyn Fn() -> Reply + Send + Sync>;
    assert_eq!(together(vec![call("/pedidos/trava1"), call("/pedidos/trava2"), call("/pedidos/3")]), [201, 201, 409]);
    assert_eq!(post(port, "/pedidos/trava1", "ana", &[], "").status, 201);
    assert_eq!(work.calls(), 3);
}

#[test]
fn a_limit_per_minute_for_each_one() {
    let (mut ui, _) = load(json!({}), json!({ "rate_limit": 2 }), json!({ "rate_limit": 3, "rate_by": "everyone" }));
    let port = start(&mut ui).unwrap();
    let status = |path: &str, who: &str| post(port, path, who, &[], "").status;
    assert_eq!([status("/pedidos/1", "ana"), status("/pedidos/2", "ana"), status("/pedidos/3", "ana"), status("/pedidos/1", "bia")], [201, 201, 429, 201]);
    let wait: u32 = post(port, "/pedidos/1", "ana", &[], "").header("retry-after").unwrap().parse().unwrap();
    assert!((1..=60).contains(&wait), "{wait}");
    assert_eq!([status("/cancelar/1", "ana"), status("/cancelar/1", "bia"), status("/cancelar/1", "caio"), status("/cancelar/1", "davi")], [200, 200, 200, 429]);
    let (mut ui, _) = load(json!({}), json!({ "rate_limit": 1, "rate_by": "address" }), json!({}));
    let port = start(&mut ui).unwrap();
    assert_eq!(post(port, "/pedidos/1", "", &[], "").status, 401);
    assert_eq!(post(port, "/pedidos/1", "ana", &[], "").status, 429, "a tentativa sem credencial contou");
}

#[test]
fn a_repeated_request_gets_the_first_reply() {
    let (mut ui, work) = load(json!({}), json!({ "repeat": "key" }), json!({ "repeat": "key_required" }));
    let port = start(&mut ui).unwrap();
    let key = |k: &'static str, who: &str, path: &str, body: &str| post(port, path, who, &[("Idempotency-Key", k)], body);
    let one = key("k1", "ana", "/pedidos/1", r#"{"nota":"a"}"#);
    let two = key("k1", "ana", "/pedidos/1", r#"{"nota":"a"}"#);
    assert_eq!((two.status, &two.body, two.header("x-numero")), (201, &one.body, Some("1")));
    assert_eq!((one.header("idempotency-replayed"), two.header("idempotency-replayed")), (None, Some("true")));
    assert_eq!(work.calls(), 1);
    assert_eq!(key("k1", "ana", "/pedidos/1", r#"{"nota":"b"}"#).status, 422, "a mesma chave com outro conteúdo");
    assert_eq!(key("k1", "bia", "/pedidos/1", r#"{"nota":"a"}"#).json()["n"], 2, "a chave é de cada um");
    assert_eq!(post(port, "/pedidos/1", "ana", &[], "").json()["n"], 3, "sem a chave, é outro pedido");
    assert_eq!((post(port, "/cancelar/1", "ana", &[], "").status, key("k1", "ana", "/cancelar/1", "").status), (400, 200));
    let long = "x".repeat(300);
    assert_eq!(post(port, "/pedidos/1", "ana", &[("Idempotency-Key", &long)], "").status, 400);

    // Ao mesmo tempo: um roda, os outros sabem que já está em andamento.
    let before = work.calls();
    let all = together((0..8).map(|_| Box::new(move || post(port, "/pedidos/5", "ana", &[("Idempotency-Key", "k2")], "")) as _).collect());
    assert_eq!((all, work.calls()), (vec![201, 409, 409, 409, 409, 409, 409, 409], before + 1));

    // O grande demais para guardar não roda de novo, mesmo sem a resposta.
    assert_eq!(key("k3", "ana", "/pedidos/grande", "").status, 200);
    let calls = work.calls();
    assert_eq!((key("k3", "ana", "/pedidos/grande", "").status, work.calls()), (409, calls));
}

#[test]
fn what_failed_can_be_tried_again() {
    for (path, first) in [("/pedidos/falha", 500), ("/pedidos/panico", 500), ("/pedidos/recusa", 409)] {
        let (mut ui, work) = load(json!({}), json!({ "repeat": "key", "max_concurrent": 1, "lock_by": ["pedido"] }), json!({}));
        let port = start(&mut ui).unwrap();
        let call = || post(port, path, "ana", &[("Idempotency-Key", "k")], "").status;
        assert_eq!((call(), call(), call(), work.calls()), (first, 201, 201, 2), "{path}");
    }
}

#[test]
fn the_double_click() {
    let (mut ui, work) = load(json!({}), json!({ "repeat": "content", "repeat_window": 700 }), json!({}));
    let port = start(&mut ui).unwrap();
    let call = |body: &str| post(port, "/pedidos/1", "ana", &[], body);
    assert_eq!((call("").json()["n"].clone(), call("").json()["n"].clone()), (json!(1), json!(1)));
    assert_eq!(call(r#"{"nota":"b"}"#).json()["n"], 2);
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(call("").json()["n"], 3, "passado o tempo, é um pedido novo");
    assert_eq!(work.calls(), 3);
}

#[test]
fn the_wrong_registers() {
    for (change, text) in [
        (json!({ "lock_by": ["outro"] }), "'outro'"),
        (json!({ "lock_by": ["@empresa"] }), "@empresa"),
        (json!({ "lock_by": ["@user"], "access": "public" }), "pública"),
        (json!({ "lock_name": "pedido" }), "lock_by"),
        (json!({ "repeat": "key", "methods": "get", "params": [] }), "GET"),
        (json!({ "repeat": "content", "stream_body": true, "params": [] }), "repeat = key"),
    ] {
        let found = start(&mut load(json!({}), change, json!({})).0).unwrap_err();
        assert!(found.contains(text), "{text}: {found}");
    }
    let found = start(&mut load(json!({ "metrics": true, "metrics_path": "/m", "metrics_token_env": "AYLIS_NAO_EXISTE" }), json!({}), json!({})).0).unwrap_err();
    assert!(found.contains("AYLIS_NAO_EXISTE"), "{found}");
}

#[test]
fn the_numbers_of_each_route() {
    let (mut ui, _) = load(json!({ "metrics": true, "metrics_path": "/metrics" }), json!({ "max_concurrent": 1 }), json!({}));
    let port = start(&mut ui).unwrap();
    same(port, 3, "/pedidos/1", "ana");
    post(port, "/pedidos/falha", "ana", &[], r#"{"nota":"123"}"#);
    post(port, "/nao-existe", "ana", &[], "");
    send(port, "GET", "/outra", &[], "");
    let all = send(port, "GET", "/numeros", &[("X-Api-Key", "ana")], "").json();
    let find = |name: &str| all.as_array().unwrap().iter().find(|m| m["route"] == name).unwrap_or_else(|| panic!("{name}: {all}")).clone();
    let m = find("POST /api/pedidos/{pedido}");
    assert_eq!((m["requests"].as_u64(), m["refused"].as_u64(), m["failed"].as_u64(), m["bytes_in"].as_u64()), (Some(4), Some(2), Some(0), Some(14)));
    assert!(m["max_ms"].as_f64().unwrap() >= 200.0 && m["bytes_out"].as_u64().unwrap() > 50, "{m}");
    assert_eq!(find("-")["requests"], 2, "o que não é rota fica junto");
    // Fora do `base_path`.
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    use std::io::{Read, Write};
    s.write_all(b"GET /metrics HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").unwrap();
    let mut text = String::new();
    s.read_to_string(&mut text).unwrap();
    assert!(text.contains("aylis_api_requests_total{route=\"POST /api/pedidos/{pedido}\",result=\"refused\"} 2"), "{text}");
    assert!(send(port, "GET", "/metrics", &[], "").status == 404);
}

/// Um lugar comum de mentira, com as regras do [`ApiSharedStore`] e chamadas que demoram.
#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Places>>);

#[derive(Default)]
struct Places {
    taken: Vec<(String, String, Instant)>,
    seen: HashMap<String, (ApiRepeated, String, Instant)>,
    counts: HashMap<String, (u32, Instant)>,
    broken: bool,
}

impl Shared {
    fn open(&self) -> Result<std::sync::MutexGuard<'_, Places>, ApiError> {
        std::thread::sleep(Duration::from_millis(5));
        let p = self.0.lock().unwrap();
        if p.broken { Err(ApiError::unavailable("fora do ar")) } else { Ok(p) }
    }
}

impl ApiSharedStore for Shared {
    fn acquire(&self, key: &str, holder: &str, limit: u32, lease: Duration) -> Result<bool, ApiError> {
        let mut p = self.open()?;
        let now = Instant::now();
        p.taken.retain(|t| t.2 > now);
        if p.taken.iter().filter(|t| t.0 == key).count() >= limit as usize {
            return Ok(false);
        }
        p.taken.push((key.into(), holder.into(), now + lease));
        Ok(true)
    }

    fn renew(&self, holder: &str, lease: Duration) -> Result<(), ApiError> {
        self.open()?.taken.iter_mut().filter(|t| t.1 == holder).for_each(|t| t.2 = Instant::now() + lease);
        Ok(())
    }

    fn release(&self, holder: &str) -> Result<(), ApiError> {
        self.open()?.taken.retain(|t| t.1 != holder);
        Ok(())
    }

    fn count(&self, key: &str, window: Duration) -> Result<(u32, Duration), ApiError> {
        let mut p = self.open()?;
        let e = p.counts.entry(key.into()).or_insert((0, Instant::now() + window));
        e.0 += 1;
        Ok((e.0, e.1 - Instant::now()))
    }

    fn begin(&self, key: &str, holder: &str, mark: &str, lease: Duration) -> Result<ApiRepeated, ApiError> {
        let mut p = self.open()?;
        if let Some((r, _, until)) = p.seen.get(key).filter(|s| s.2 > Instant::now()) {
            let _ = until;
            return Ok(r.clone());
        }
        p.seen.insert(key.into(), (ApiRepeated::Running { mark: mark.into() }, holder.into(), Instant::now() + lease));
        Ok(ApiRepeated::New)
    }

    fn finish(&self, key: &str, holder: &str, saved: Option<&ApiSaved>, window: Duration) -> Result<(), ApiError> {
        let mut p = self.open()?;
        match saved {
            Some(s) => drop(p.seen.insert(key.into(), (ApiRepeated::Done(s.clone()), holder.into(), Instant::now() + window))),
            None => drop(p.seen.remove(key)),
        }
        Ok(())
    }
}

#[test]
fn two_copies_of_the_program() {
    let shared = Shared::default();
    let copy = |route: Value| {
        let (mut ui, work) = load(json!({}), route, json!({}));
        set_shared_store(&mut ui, shared.clone());
        let port = start(&mut ui).unwrap();
        (ui, work, port)
    };
    let route = json!({ "max_concurrent": 1 });
    let (a, b) = (copy(route.clone()), copy(route));
    let on = |port: u16, k: &'static str| Box::new(move || post(port, "/pedidos/1", "ana", &[("Idempotency-Key", k)], "")) as Box<dyn Fn() -> Reply + Send + Sync>;
    assert_eq!(together(vec![on(a.2, ""), on(b.2, ""), on(a.2, ""), on(b.2, "")]), [201, 429, 429, 429]);
    for port in [a.2, b.2, a.2, b.2] {
        assert_eq!(on(port, "")().status, 201, "solta antes de responder");
    }
    assert!(shared.0.lock().unwrap().taken.is_empty());

    let route = json!({ "max_concurrent": 1, "when_busy": "wait", "repeat": "key", "rate_limit": 9 });
    let (a, b) = (copy(route.clone()), copy(route));
    assert_eq!(together(vec![on(a.2, "1"), on(b.2, "2"), on(a.2, "3"), on(b.2, "4")]), [201; 4]);
    let before = a.1.calls() + b.1.calls();
    let again = on(b.2, "1")();
    assert_eq!((again.status, again.header("idempotency-replayed"), a.1.calls() + b.1.calls()), (201, Some("true"), before), "a resposta da outra cópia");
    assert_eq!(together(vec![on(a.2, "5"), on(b.2, "5")]), [201, 409]);
    assert_eq!([on(a.2, "1")().status, on(b.2, "1")().status, on(a.2, "1")().status], [201, 201, 429], "o limite conta as duas");

    // Sem o lugar comum, a rota que depende dele não arrisca.
    let (c, _) = (copy(json!({ "lock_by": ["pedido"] })), ());
    shared.0.lock().unwrap().broken = true;
    assert_eq!(on(c.2, "")().status, 503);
    assert_eq!(c.1.calls(), 0);
    shared.0.lock().unwrap().broken = false;
    assert_eq!(on(c.2, "")().status, 201);
}
