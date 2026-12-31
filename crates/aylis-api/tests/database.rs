//! A API com um banco de verdade, nos quatro: o `ctx.db()`, quem chamou nas triggers, os erros, duas
//! cópias do programa dividindo as travas e as sessões, e as métricas guardadas. Os bancos vêm das
//! variáveis `AYLIS_TEST_*` (docs/testes-do-banco.md); sem elas, é pulado.
#![cfg(feature = "server")]

#[path = "../../aylis-db/tests/support/mod.rs"]
#[allow(dead_code)]
mod banks;
mod support;

use std::io::{Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use aylis_api::{ApiContext, ApiCredentials, ApiError, ApiResponse, ApiServer, ApiMessage, ApiUser, register_auth, register_events, register_route};
use aylis_core::Ui;
use aylis_db::DbErrorKind;
use banks::Bank::{self, *};
use serde_json::{Value, json};
use support::{Reply, send, start};

const SECRET: &str = "AYLIS_TEST_API_SECRET";

/// As tabelas `aylis_api_*` são as mesmas em todos os testes deste arquivo.
fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: com a trava, nenhuma outra thread deste processo lê o ambiente agora.
    unsafe { std::env::set_var(SECRET, "um segredo de teste com mais de 32 bytes") };
    one
}

fn driver(bank: Bank) -> &'static str {
    bank.driver()
}

/// Quantas vezes o handler que demora rodou, somando as cópias.
#[derive(Clone, Default)]
struct Work(Arc<AtomicUsize>);

/// Uma cópia do programa. `route` são as propriedades da rota `POST /pedidos/{pedido}`.
fn copy(bank: Bank, server: Value, database: Value, route: Value, work: &Work) -> Ui {
    let merge = |mut base: Value, more: Value| {
        more.as_object().unwrap().iter().for_each(|(k, v)| base[k] = v.clone());
        base
    };
    let server = merge(
        json!({ "class": "ApiServer", "name": "apiServer", "port": 0, "base_path": "/api", "log": false, "auth": ["jwt", "api_key"], "auth_handler": "conferir", "secret_env": SECRET }),
        server,
    );
    let database = merge(
        json!({ "class": "Database", "name": "db", "provider": "driver", "url_env": bank.env(), "log_statements": "off", "session_variables": ["app.user=@user", "app.empresa=@user.empresa"] }),
        database,
    );
    let body = json!([{ "name": "nome", "place": "body" }]);
    let order = merge(json!({ "class": "ApiRoute", "name": "rotPedido", "methods": "post", "path": "/pedidos/{pedido}", "handler": "pedido" }), route);
    let easy = |name: &str, method: &str, access: &str| json!({ "class": "ApiRoute", "name": format!("rot_{name}"), "methods": method, "path": format!("/{name}"), "handler": name, "access": access, "params": if method == "post" { body.clone() } else { json!([]) } });
    let routes = json!([order, easy("gravar", "post", "authenticated"), easy("trocar", "post", "authenticated"), easy("quem", "get", "public"), easy("lento", "get", "public"), easy("entrar", "post", "public"), easy("renovar", "post", "public"), easy("sair", "post", "authenticated"), easy("comandos", "get", "public"), easy("errado", "get", "public"), easy("avisar", "post", "public"),
        { "class": "ApiRoute", "name": "rotAvisos", "kind": "events", "path": "/avisos", "handler": "avisos" }]);
    let layout = json!({ "aylis": 1, "root": { "class": "DataModule", "name": "dm", "children": [
        { "class": driver(bank), "name": "driver" }, database, server, { "class": "ApiModule", "name": "mod", "children": routes }
    ] } });

    let mut ui = support::new_ui();
    aylis_db::register(&mut ui);
    let w = work.clone();
    register_route(&mut ui, "dm.pedido", move |_, ctx| {
        let n = w.0.fetch_add(1, SeqCst) + 1;
        let _lock = if ctx.path().ends_with("trava") { Some(ctx.lock("a mesma")?) } else { None };
        std::thread::sleep(Duration::from_millis(300));
        Ok(ApiResponse::created(&json!({ "n": n })).with_header("x-n", n.to_string()))
    });
    register_route(&mut ui, "dm.gravar", |r, ctx| {
        let nome: String = r.required("nome")?;
        ctx.db()?.execute("insert into t_api (nome) values (:nome)", &[("nome", &nome)])?;
        Ok(ApiResponse::no_content())
    });
    // A segunda linha repete a primeira: nada pode ficar.
    register_route(&mut ui, "dm.trocar", |r, ctx| {
        let nome: String = r.required("nome")?;
        ctx.transaction(|db| {
            db.execute("insert into t_api (nome) values (:nome)", &[("nome", &format!("{nome} 1"))])?;
            db.execute("insert into t_api (nome) values (:nome)", &[("nome", &nome)])?;
            Ok(ApiResponse::no_content())
        })
    });
    register_route(&mut ui, "dm.quem", |_, ctx| {
        let rows = ctx.db_named("db")?.query("select nome, quem, empresa from t_api order by nome", &[])?;
        Ok(ApiResponse::json(&rows))
    });
    register_route(&mut ui, "dm.lento", |_, ctx| {
        let _db = ctx.db()?;
        std::thread::sleep(Duration::from_millis(400));
        Ok(ApiResponse::no_content())
    });
    register_route(&mut ui, "dm.errado", |_, ctx| Ok(ApiResponse::json(&ctx.db()?.query("select senha from nao_existe", &[])?)));
    register_route(&mut ui, "dm.comandos", |_, ctx| Ok(ApiResponse::json(&ctx.statements())));
    register_route(&mut ui, "dm.entrar", |r, ctx| {
        let nome: String = r.required("nome")?;
        Ok(ApiResponse::json(&ctx.open_session(&ApiUser::new(nome, &["ler"]).with("empresa", 7))?))
    });
    register_route(&mut ui, "dm.renovar", |r, ctx| Ok(ApiResponse::json(&ctx.renew_session(&r.required::<String>("nome")?, Ok)?)));
    register_route(&mut ui, "dm.sair", |_, ctx| {
        ctx.close_session()?;
        Ok(ApiResponse::no_content())
    });
    register_events(&mut ui, "dm.avisos", |_, socket, _| {
        socket.join("todos");
        Ok(())
    });
    // Grava e avisa, como uma rota comum faria.
    register_route(&mut ui, "dm.avisar", |r, ctx| {
        let nome: String = r.required("nome")?;
        Ok(ApiResponse::json(&ctx.sockets("todos").send(ApiMessage::text(nome))))
    });
    register_auth(&mut ui, "dm.conferir", |c, _: &ApiContext| match c {
        ApiCredentials::ApiKey(k) => Ok(ApiUser::new(k, &[]).with("empresa", k.len())),
        ApiCredentials::Token(u) => Ok(u.clone()),
        _ => Err(ApiError::unauthorized()),
    });
    aylis_json::load(&mut ui, &layout.to_string(), None).unwrap();
    ui
}

fn key(port: u16, method: &str, path: &str, who: &str, more: &[(&str, &str)], body: &str) -> Reply {
    let mut headers = vec![("X-Api-Key", who)];
    headers.extend_from_slice(more);
    send(port, method, path, &headers, body)
}

fn name(n: &str) -> String {
    json!({ "nome": n }).to_string()
}

/// A tabela com uma trigger que anota quem gravou, sem ninguém passar o usuário no `insert`.
fn create_table(bank: Bank) {
    let pool = banks::open(bank, |_| {});
    let db = pool.connect().unwrap();
    db.script(&bank.drop_table("t_api")).unwrap();
    db.script("create table t_api (nome varchar(60) not null primary key, quem varchar(60), empresa varchar(60))").unwrap();
    db.script(match bank {
        Postgres => {
            "create or replace function t_api_who() returns trigger language plpgsql as $$ begin new.quem := current_setting('app.user', true); new.empresa := current_setting('app.empresa', true); return new; end $$; create trigger t_api_tr before insert on t_api for each row execute function t_api_who()"
        }
        MySql | MariaDb => "create trigger t_api_tr before insert on t_api for each row begin set new.quem = @`app.user`; set new.empresa = @`app.empresa`; end",
        SqlServer => {
            "GO\ncreate trigger t_api_tr on t_api after insert as begin set nocount on; update t set quem = cast(session_context(N'app.user') as varchar(60)), empresa = cast(session_context(N'app.empresa') as varchar(60)) from t_api t join inserted i on i.nome = t.nome; end\nGO"
        }
        Firebird => "create trigger t_api_tr for t_api before insert as begin new.quem = rdb$get_context('USER_SESSION', 'app.user'); new.empresa = rdb$get_context('USER_SESSION', 'app.empresa'); end",
        Oracle => "create or replace trigger t_api_tr before insert on t_api for each row begin :new.quem := aylis_session.get_value('app.user'); :new.empresa := aylis_session.get_value('app.empresa'); end;",
    })
    .unwrap();
}

fn each_bank(job: impl Fn(Bank)) {
    let _one = alone();
    for bank in banks::banks() {
        eprintln!("--- {bank:?}");
        job(bank);
    }
}

/// Os mesmos pedidos ao mesmo tempo, em portas alternadas; os status, em ordem.
fn together(ports: &[u16], n: usize, call: impl Fn(u16, usize) -> Reply + Sync) -> Vec<u16> {
    let call = &call;
    let mut all: Vec<u16> = std::thread::scope(|s| {
        let threads: Vec<_> = (0..n).map(|i| s.spawn(move || call(ports[i % ports.len()], i).status)).collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });
    all.sort_unstable();
    all
}

#[test]
fn the_user_reaches_the_triggers_and_never_the_next_request() {
    each_bank(|bank| {
        create_table(bank);
        // Duas conexões para muitos pedidos: cada uma passa por várias pessoas.
        let mut ui = copy(bank, json!({}), json!({ "pool_size": 2 }), json!({}), &Work::default());
        let port = start(&mut ui).unwrap();
        let all = together(&[port], 24, |port, i| key(port, "POST", "/gravar", &"abc"[..1 + i % 3], &[], &name(&format!("n{i:02}"))));
        assert_eq!(all, [204; 24], "{bank:?}");
        let rows = send(port, "GET", "/quem", &[], "").json();
        for (i, row) in rows.as_array().unwrap().iter().enumerate() {
            let who = &"abc"[..1 + i % 3];
            assert_eq!(*row, json!({ "nome": format!("n{i:02}"), "quem": who, "empresa": who.len().to_string() }), "{bank:?}");
        }
        assert_eq!(rows.as_array().unwrap().len(), 24);

        // Os erros do banco: o status certo e nada do texto dele para quem chama.
        let twice = key(port, "POST", "/gravar", "a", &[], &name("n00"));
        assert_eq!(twice.status, 409, "{bank:?}: {}", twice.body);
        assert!(!twice.body.contains("t_api") && !twice.body.contains("n00"), "{}", twice.body);
        let wrong = send(port, "GET", "/errado", &[], "");
        assert!(wrong.status == 500 && !wrong.body.contains("nao_existe"), "{bank:?}: {} {}", wrong.status, wrong.body);
        // A transação que falhou no meio não deixa a primeira parte.
        assert_eq!(key(port, "POST", "/trocar", "a", &[], &name("n01")).status, 409);
        assert_eq!(key(port, "POST", "/trocar", "a", &[], &name("novo")).status, 204);
        let rows = send(port, "GET", "/quem", &[], "").json();
        assert_eq!(rows.as_array().unwrap().len(), 26, "{bank:?}: {rows}");

        // Os comandos, pela rota de quem os rodou.
        let all = send(port, "GET", "/comandos", &[], "").json();
        let one = all.as_array().unwrap().iter().find(|s| s["source"] == "POST /api/gravar").unwrap_or_else(|| panic!("{all}")).clone();
        assert_eq!((one["count"].as_u64(), one["errors"].as_u64(), one["database"].as_str()), (Some(25), Some(1), Some("db")), "{one}");
        assert!(!all.to_string().contains("n00"), "os valores não entram: {all}");
    });
}

#[test]
fn a_full_pool_answers_that_it_is_busy() {
    each_bank(|bank| {
        let mut ui = copy(bank, json!({}), json!({ "pool_size": 1, "pool_wait": 100 }), json!({}), &Work::default());
        let port = start(&mut ui).unwrap();
        assert_eq!(together(&[port], 3, |port, _| send(port, "GET", "/lento", &[], "")), [204, 503, 503], "{bank:?}");
        assert_eq!(send(port, "GET", "/lento", &[], "").status, 204);
    });
}

#[test]
fn two_copies_share_the_locks_the_limits_and_the_repeats() {
    each_bank(|bank| {
        // Sem as tabelas: as duas cópias as criam ao mesmo tempo.
        let pool = banks::open(bank, |_| {});
        for table in ["locks", "counts", "repeats", "sessions", "metrics", "statements", "notices"] {
            pool.connect().unwrap().script(&bank.drop_table(&format!("aylis_api_{table}"))).unwrap();
        }
        let shared = json!({ "multi_instance": true });
        // A chave muda a cada rodada: o banco lembra da anterior.
        let round = format!("{:?}", std::time::SystemTime::now());
        let pair = |route: Value, work: &Work| {
            let mut all = [copy(bank, shared.clone(), json!({}), route.clone(), work), copy(bank, shared.clone(), json!({}), route, work)];
            let ports = [start(&mut all[0]).unwrap(), start(&mut all[1]).unwrap()];
            (all, ports)
        };
        let work = Work::default();
        let (copies, ports) = pair(json!({ "max_concurrent": 1 }), &work);
        assert_eq!(together(&ports, 6, |p, _| key(p, "POST", "/pedidos/1", "ana", &[], "")), [201, 429, 429, 429, 429, 429], "{bank:?}");
        assert_eq!(work.0.load(SeqCst), 1);
        for i in 0..6 {
            assert_eq!(key(ports[i % 2], "POST", "/pedidos/1", "ana", &[], "").status, 201, "{bank:?}: solta antes de responder");
        }
        drop(copies);

        // Três vagas, seis pedidos que esperam: duas voltas.
        let (copies, ports) = pair(json!({ "max_concurrent": 3, "when_busy": "wait" }), &work);
        let began = Instant::now();
        assert_eq!(together(&ports, 6, |p, _| key(p, "POST", "/pedidos/1", "ana", &[], "")), [201; 6], "{bank:?}");
        assert!(began.elapsed() > Duration::from_millis(590), "{bank:?}: {:?}", began.elapsed());
        drop(copies);

        let (copies, ports) = pair(json!({ "lock_by": ["pedido"] }), &work);
        assert_eq!(together(&ports, 4, |p, i| key(p, "POST", if i < 2 { "/pedidos/1" } else { "/pedidos/2" }, "ana", &[], "")), [201, 201, 409, 409], "{bank:?}");
        assert_eq!(together(&ports, 2, |p, i| key(p, "POST", if i == 0 { "/pedidos/a-trava" } else { "/pedidos/b-trava" }, "ana", &[], "")), [201, 409], "{bank:?}: o ctx.lock");
        drop(copies);

        let (copies, ports) = pair(json!({ "repeat": "key", "rate_limit": 12, "rate_by": "caller" }), &work);
        let before = work.0.load(SeqCst);
        let who = format!("ana {round}");
        let call = |port, k: &str, body: &str| key(port, "POST", "/pedidos/1", &who, &[("Idempotency-Key", k)], body);
        assert_eq!(together(&ports, 8, |p, _| call(p, "k1", "")), [201, 409, 409, 409, 409, 409, 409, 409], "{bank:?}");
        assert_eq!(work.0.load(SeqCst), before + 1, "{bank:?}: um só rodou");
        let (one, two) = (call(ports[0], "k1", ""), call(ports[1], "k1", ""));
        assert_eq!((one.status, two.status, &one.body, one.header("x-n"), two.header("idempotency-replayed")), (201, 201, &two.body, two.header("x-n"), Some("true")), "{bank:?}");
        assert_eq!(work.0.load(SeqCst), before + 1);
        assert_eq!(call(ports[1], "k2", "").status, 201);
        assert_eq!(call(ports[0], "k3", "").status, 201);
        let over = call(ports[1], "k4", "");
        let wait: u64 = over.header("retry-after").unwrap_or("0").parse().unwrap();
        assert!(over.status == 429 && (1..=60).contains(&wait), "{bank:?}: o limite conta as duas: {} {wait}", over.status);
        drop(copies);
    });
}

#[test]
fn a_session_opened_in_one_copy_is_closed_in_the_other() {
    each_bank(|bank| {
        let shared = json!({ "multi_instance": true });
        let work = Work::default();
        let mut all = [copy(bank, shared.clone(), json!({}), json!({}), &work), copy(bank, shared, json!({}), json!({}), &work)];
        let (a, b) = (start(&mut all[0]).unwrap(), start(&mut all[1]).unwrap());
        create_table(bank);
        let opened = send(a, "POST", "/entrar", &[], &name("Ana çã😀"));
        assert_eq!(opened.status, 200, "{bank:?}: {}", opened.body);
        let bearer = |t: &Reply| format!("Bearer {}", t.text("access_token"));
        assert_eq!(send(b, "POST", "/gravar", &[("Authorization", &bearer(&opened))], &name("1")).status, 204, "{bank:?}");
        let rows = send(b, "GET", "/quem", &[], "").json();
        assert_eq!((rows[0]["empresa"].as_str(), rows[0]["quem"].as_str().unwrap().starts_with("Ana ")), (Some("7"), true), "{bank:?}: {rows}");

        // Dois pedidos juntos não renovam os dois com números diferentes, e a renovação vale nas duas.
        let refresh = opened.text("refresh_token");
        assert_eq!(together(&[a, b], 4, |p, _| send(p, "POST", "/renovar", &[], &name(&refresh))), [200; 4], "{bank:?}");
        let renewed = send(b, "POST", "/renovar", &[], &name(&refresh));
        assert_eq!(renewed.status, 200);
        assert_eq!(send(a, "POST", "/sair", &[("Authorization", &bearer(&renewed))], "").status, 204, "{bank:?}");
        for port in [a, b] {
            assert_eq!(send(port, "POST", "/gravar", &[("Authorization", &bearer(&renewed))], &name("2")).status, 401, "{bank:?}: saiu");
            assert_eq!(send(port, "POST", "/renovar", &[], &name(&renewed.text("refresh_token"))).status, 401);
        }
    });
}

#[test]
fn the_metrics_stay_in_the_database() {
    each_bank(|bank| {
        create_table(bank);
        let check = banks::open(bank, |_| {});
        let db = check.connect().unwrap();
        for table in ["aylis_api_metrics", "aylis_api_statements"] {
            let _ = db.execute(&format!("delete from {table}"), &[]);
        }
        let mut ui = copy(bank, json!({ "metrics": true, "metrics_days": 30, "metrics_path": "/metrics" }), json!({}), json!({}), &Work::default());
        let port = start(&mut ui).unwrap();
        for n in ["a", "b", "a"] {
            key(port, "POST", "/gravar", "ana", &[], &name(n));
        }
        // No Prometheus, na hora.
        let text = page(port, "/metrics");
        for line in ["aylis_db_statements_total{database=\"db\",route=\"POST /api/gravar\"} 3", "aylis_db_statement_errors_total{database=\"db\",route=\"POST /api/gravar\"} 1", "aylis_db_connections{database=\"db\",state=\"limit\"} 10"] {
            assert!(text.lines().any(|l| l == line), "{bank:?}: {line}\n{text}");
        }
        // Parar grava o que falta.
        let id = ui.find("apiServer").unwrap();
        ui.set_prop(id, "active", false).unwrap();
        ui.set_time(ui.time() + 1.0);
        ui.run_timers();
        assert!(!ui.get::<ApiServer>(id).unwrap().running());
        let (requests, refused, times, instance): (i64, i64, String, String) =
            db.first_as("select requests, refused, times, instance from aylis_api_metrics where route = 'POST /api/gravar'", &[]).unwrap().unwrap_or_else(|| panic!("{bank:?}: nada guardado"));
        assert_eq!((requests, refused, instance.ends_with(&format!(":{port}"))), (3, 1, true), "{bank:?}: {instance}");
        assert_eq!(serde_json::from_str::<Vec<u64>>(&times).unwrap().iter().sum::<u64>(), 3);
        let (runs, errors, statement): (i64, i64, String) = db.first_as("select runs, errors, statement from aylis_api_statements where route = 'POST /api/gravar'", &[]).unwrap().unwrap();
        assert_eq!((runs, errors, statement.starts_with("insert into t_api")), (3, 1, true), "{bank:?}: {statement}");
        // A hora é a do banco, em UTC: tem de bater com a de agora.
        let age = bank.pick(
            "select cast(abs(extract(epoch from (now() at time zone 'utc') - max(saved_at))) as bigint) from aylis_api_metrics",
            "select abs(timestampdiff(second, max(saved_at), utc_timestamp())) from aylis_api_metrics",
            "select abs(datediff(second, max(saved_at), sysutcdatetime())) from aylis_api_metrics",
            "select abs(datediff(second from max(saved_at) to cast(current_timestamp at time zone 'GMT' as timestamp))) from aylis_api_metrics",
            "select round(abs(cast(sys_extract_utc(systimestamp) as date) - cast(max(saved_at) as date)) * 86400) from aylis_api_metrics",
        );
        assert!(db.value::<i64>(age, &[]).unwrap() < 30, "{bank:?}");
    });
}

fn page(port: u16, path: &str) -> String {
    use std::io::{Read, Write};
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.write_all(format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").as_bytes()).unwrap();
    let mut text = String::new();
    s.read_to_string(&mut text).unwrap();
    text
}

#[test]
fn a_database_that_is_down_does_not_stop_the_api() {
    each_bank(|bank| {
        // SAFETY: a trava do `each_bank` garante que só este teste mexe no ambiente.
        unsafe { std::env::set_var("AYLIS_TEST_DOWN", format!("{}://x:y@127.0.0.1:9/z", bank.pick("postgres", "mysql", "sqlserver", "firebird", "oracle"))) };
        let down = json!({ "url_env": "AYLIS_TEST_DOWN", "connect_timeout": 1000 });
        let mut ui = copy(bank, json!({ "multi_instance": true, "metrics": true, "metrics_days": 1 }), down, json!({ "lock_by": ["pedido"] }), &Work::default());
        let port = start(&mut ui).unwrap();
        let r = send(port, "GET", "/quem", &[], "");
        assert!(r.status == 503 && !r.body.contains("127.0.0.1") && r.header("retry-after") == Some("1"), "{bank:?}: {} {}", r.status, r.body);
        assert_eq!(key(port, "POST", "/pedidos/1", "ana", &[], "").status, 503, "{bank:?}: sem a trava, não arrisca");
        assert_eq!(send(port, "GET", "/comandos", &[], "").status, 200, "o que não usa o banco segue");
    });
}

#[test]
fn what_is_missing_is_said_when_starting() {
    let _one = alone();
    let start = |server: Value, database: Value| start(&mut copy(Postgres, server, database, json!({}), &Work::default())).unwrap_err();
    let none = json!({ "url_env": "AYLIS_NAO_EXISTE" });
    assert!(start(json!({ "multi_instance": true, "secret_env": "" }), none.clone()).contains("secret_env"));
    assert!(start(json!({ "metrics_days": 3 }), none.clone()).contains("ligue também o metrics"));
    let found = start(json!({ "database": "db" }), none);
    assert!(found.contains("AYLIS_NAO_EXISTE") && found.contains("db"), "{found}");
}

#[test]
fn an_error_of_the_database_as_a_reply() {
    let status = |kind| ApiError::from(aylis_db::DbError::new(kind, "tabela secreta")).status;
    let all = [DbErrorKind::Connection, DbErrorKind::Busy, DbErrorKind::Conflict, DbErrorKind::Duplicate, DbErrorKind::ForeignKey, DbErrorKind::Constraint, DbErrorKind::Raised, DbErrorKind::Timeout, DbErrorKind::Other];
    assert_eq!(all.map(status), [503, 503, 503, 409, 409, 500, 500, 500, 500]);
    let e = ApiError::from(aylis_db::DbError::new(DbErrorKind::Duplicate, "tabela secreta"));
    assert!(!e.message.contains("secreta") && e.detail.contains("secreta"));
}

/// Um aviso dado numa cópia chega a quem está ligado na outra, na ordem e uma vez só; e sair numa
/// encerra as conexões abertas na outra.
#[test]
fn a_notice_reaches_who_is_on_the_other_copy() {
    each_bank(|bank| {
        create_table(bank);
        let shared = json!({ "multi_instance": true });
        let work = Work::default();
        let mut all = [copy(bank, shared.clone(), json!({}), json!({}), &work), copy(bank, shared, json!({}), json!({}), &work)];
        let (a, b) = (start(&mut all[0]).unwrap(), start(&mut all[1]).unwrap());
        let opened = send(a, "POST", "/entrar", &[], &name("ana"));
        assert_eq!(opened.status, 200, "{bank:?}: {}", opened.body);
        let bearer = format!("Bearer {}", opened.text("access_token"));
        let mut listener = std::net::TcpStream::connect(("127.0.0.1", b)).unwrap();
        listener.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        listener.write_all(format!("GET /api/avisos HTTP/1.1\r\nHost: x\r\nAuthorization: {bearer}\r\n\r\n").as_bytes()).unwrap();
        let mut got = String::new();
        let mut until = |text: &str| {
            let mut data = [0; 4096];
            while !got.contains(text) {
                let n = listener.read(&mut data).unwrap();
                assert!(n > 0, "{bank:?}: acabou antes do {text:?}: {got}");
                got.push_str(&String::from_utf8_lossy(&data[..n]));
            }
            got.clone()
        };
        until("retry:");
        // A leitura de uma cópia sem ninguém é de 2 em 2 segundos, e a primeira marca o começo.
        std::thread::sleep(Duration::from_millis(2500));
        let began = Instant::now();
        assert_eq!(send(a, "POST", "/avisar", &[], &name("çã😀 0")).body, "0", "nesta cópia não há ninguém");
        until("data: çã😀 0\n");
        eprintln!("{bank:?}: de uma cópia à outra em {:?}", began.elapsed());
        for i in 1..100 {
            send(if i % 2 == 0 { a } else { b }, "POST", "/avisar", &[], &name(&format!("m{i};")));
        }
        for i in 1..100 {
            until(&format!("data: m{i};\n"));
        }
        let text = until("data: m99;\n");
        assert_eq!(text.matches("data: ").count(), 100, "{bank:?}: {text}");
        // Os de cada cópia, na ordem em que saíram dela.
        for half in [0, 1] {
            let order: Vec<usize> = (1..100).filter(|i| i % 2 == half).map(|i| text.find(&format!("data: m{i};")).unwrap()).collect();
            assert!(order.is_sorted(), "{bank:?}: {text}");
        }
        assert_eq!(send(a, "POST", "/sair", &[("Authorization", &bearer)], "").status, 204);
        let mut rest = Vec::new();
        listener.read_to_end(&mut rest).expect("a conexão da outra cópia acabou");
    });
}
