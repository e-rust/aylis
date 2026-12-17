//! As tarefas agendadas (o `ApiTask`): rodam na hora, uma vez só entre as cópias, não se atropelam, e
//! uma que falha ou entra em pânico não para as seguintes.
#![cfg(feature = "server")]

mod support;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use aylis_api::{ApiContext, ApiError, ApiServer, register_task, set_state};
use aylis_core::{PropValue, Ui};
use serde_json::{Value, json};
use support::{new_ui, start};

fn second() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

fn wait(what: &str, ok: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_secs(20);
    while !ok() {
        assert!(Instant::now() < until, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn load(ui: &mut Ui, server: Value, children: Vec<Value>) {
    let mut api = json!({ "class": "ApiServer", "name": "apiServer", "port": 0, "log": false });
    server.as_object().unwrap().iter().for_each(|(k, v)| api[k] = v.clone());
    let all: Vec<Value> = children.into_iter().chain([api]).collect();
    let form = json!({ "aylis": 1, "root": { "class": "DataModule", "name": "dm", "children": all } });
    aylis_json::load(ui, &form.to_string(), None).unwrap();
}

fn server(ui: &Ui) -> aylis_core::ComponentId {
    ui.components().find(|id| ui.get::<ApiServer>(*id).is_some()).unwrap()
}

/// Liga e confere que ligou.
fn activate(ui: &mut Ui) {
    start(ui).unwrap();
}

fn task(name: &str, handler: &str) -> Value {
    json!({ "class": "ApiTask", "name": name, "every": 1000, "handler": handler })
}

#[test]
fn a_task_runs_with_the_context_of_the_routes() {
    let mut ui = new_ui();
    /// A rota, o número do pedido e quantas vezes a outra falhou.
    type Seen = Arc<Mutex<Vec<(String, String, u64)>>>;
    let seen = Seen::default();
    set_state(&mut ui, seen.clone());
    register_task(&mut ui, "dm.anotar", |ctx: &ApiContext| {
        let failures = ctx.metrics().iter().filter(|m| m.route == "TASK dm.tskFalhar").map(|m| m.failed).sum();
        ctx.state::<Seen>()?.lock().unwrap().push((ctx.route().to_string(), ctx.request_id().to_string(), failures));
        Ok(())
    });
    let failed = Arc::new(AtomicUsize::new(0));
    let count = failed.clone();
    register_task(&mut ui, "dm.falhar", move |_| {
        if count.fetch_add(1, SeqCst) == 0 { panic!("de propósito") } else { Err(ApiError::internal("de propósito")) }
    });
    load(&mut ui, json!({ "metrics": true }), vec![task("tskAnotar", "anotar"), task("tskFalhar", "falhar"), task("tskSemFuncao", "ainda_nao")]);
    activate(&mut ui);
    wait("rodou duas vezes, e o pânico não parou a outra", || seen.lock().unwrap().len() >= 3 && failed.load(SeqCst) >= 2);
    let seen = seen.lock().unwrap().clone();
    assert!(seen.iter().all(|(route, id, _)| route == "TASK dm.tskAnotar" && !id.is_empty()), "{seen:?}");
    assert_ne!(seen[0].1, seen[1].1, "cada vez com o seu número no registro");
    assert!(seen.last().unwrap().2 >= 1, "as falhas vão para as métricas: {seen:?}");
}

#[test]
fn a_slow_task_does_not_run_over_itself_and_stopping_waits_for_it() {
    let mut ui = new_ui();
    let (running, most, ended) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (r, m, e) = (running.clone(), most.clone(), ended.clone());
    register_task(&mut ui, "dm.lenta", move |_| {
        m.fetch_max(r.fetch_add(1, SeqCst) + 1, SeqCst);
        std::thread::sleep(Duration::from_millis(2300));
        r.fetch_sub(1, SeqCst);
        e.fetch_add(1, SeqCst);
        Ok(())
    });
    load(&mut ui, json!({}), vec![task("tskLenta", "lenta")]);
    activate(&mut ui);
    wait("acabou a primeira", || ended.load(SeqCst) == 1);
    wait("começou a segunda", || running.load(SeqCst) == 1);
    let id = server(&ui);
    ui.set_prop(id, "active", false).unwrap();
    assert_eq!((running.load(SeqCst), ended.load(SeqCst), most.load(SeqCst)), (0, 2, 1));
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(running.load(SeqCst), 0, "parado, nenhuma começa");
}

#[test]
fn refresh_reads_the_tasks_again_and_a_wrong_one_does_not_start() {
    let mut ui = new_ui();
    let times = Arc::new(AtomicUsize::new(0));
    let t = times.clone();
    register_task(&mut ui, "dm.contar", move |_| {
        t.fetch_add(1, SeqCst);
        Ok(())
    });
    load(&mut ui, json!({}), vec![task("tskContar", "contar")]);
    activate(&mut ui);
    wait("rodou", || times.load(SeqCst) >= 1);
    let (api, tsk) = (server(&ui), ui.find("tskContar").unwrap());
    ui.set_prop(tsk, "enabled", false).unwrap();
    ui.invoke(api, "refresh_routes", &[]).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let before = times.load(SeqCst);
    std::thread::sleep(Duration::from_millis(2100));
    assert_eq!(times.load(SeqCst), before, "desligada, não roda mais");
    ui.set_prop(api, "active", false).unwrap();
    ui.set_prop(tsk, "enabled", true).unwrap();
    ui.set_prop(tsk, "every", 0).unwrap();
    ui.set_prop(tsk, "at", PropValue::String("3h".into())).unwrap();
    let error = start(&mut ui).unwrap_err();
    assert!(error.contains("dm.tskContar") && error.contains("3h"), "{error}");
}

/// Três cópias do programa no mesmo banco: cada segundo roda numa só.
#[test]
fn every_time_runs_in_one_copy_only() {
    struct Bank(PathBuf);
    impl Drop for Bank {
        fn drop(&mut self) {
            ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", self.0.display()))));
        }
    }
    let bank = Bank(std::env::temp_dir().join(format!("aylis-api-tasks-{}.db", std::process::id())));
    let runs: Arc<Mutex<HashMap<u64, Vec<usize>>>> = Arc::default();
    let mut copies = Vec::new();
    for copy in 0..3 {
        let mut ui = new_ui();
        aylis_db::register(&mut ui);
        let r = runs.clone();
        register_task(&mut ui, "dm.contar", move |_| {
            r.lock().unwrap().entry(second()).or_default().push(copy);
            Ok(())
        });
        let database = json!({ "class": "Database", "name": "db", "provider": "driver", "database": bank.0.display().to_string() });
        load(&mut ui, json!({ "multi_instance": true, "database": "db" }), vec![json!({ "class": "SqliteDriver", "name": "driver" }), database, task("tskContar", "contar")]);
        activate(&mut ui);
        copies.push(ui);
    }
    wait("seis segundos diferentes", || runs.lock().unwrap().len() >= 6);
    drop(copies);
    let runs = runs.lock().unwrap();
    assert!(runs.values().all(|copies| copies.len() == 1), "{runs:?}");
}
