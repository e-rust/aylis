//! O tempo do backend nas outras linguagens (item 38, 3b): com o profiler ligado, o handler
//! que roda em outro processo é medido pela tela, do envio do evento até o `done` do cliente,
//! e entra nos tempos do roteiro com `"profile"` como o handler do Rust. Arquivo próprio: o
//! profiler é um estado global, e outro teste ligando e desligando ao mesmo tempo mudaria a
//! medida.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use aylis_core::{ComponentId, Ui};
use aylis_remote::*;
use serde_json::{Value, json};

fn run(ui: &mut Ui, command: Value) -> Value {
    execute(ui, &command).unwrap_or_else(|e| panic!("{command}: {e}"))
}

#[test]
fn the_script_measures_the_backend_handler_until_done() {
    let mut ui = Ui::new();
    register_all(&mut ui);
    let events = Rc::new(RefCell::new(Vec::<Value>::new()));
    let e = events.clone();
    forward_events(&mut ui, move |_, event| e.borrow_mut().push(event));
    // O cliente que responde `done` (os 7 clientes anunciam no `hello`).
    run(&mut ui, json!({ "cmd": "hello", "protocol": PROTOCOL_VERSION, "features": ["done"] }));
    let form = run(&mut ui, json!({ "cmd": "create", "class": "Form", "name": "frmX" }));
    let form = ComponentId::from_u64(form["id"].as_u64().unwrap());
    run(&mut ui, json!({ "cmd": "create", "class": "Button", "parent": "frmX", "name": "btnLento", "props": { "on_click": "btnLentoClick" } }));
    run(&mut ui, json!({ "cmd": "create", "class": "Button", "parent": "frmX", "name": "btnRapido", "props": { "on_click": "btnRapidoClick" } }));
    ui.show(form).unwrap();

    // O "backend": o lento leva 30 ms, o rápido nada; depois, o `done`.
    let mut pump = |ui: &mut Ui| {
        let pending: Vec<Value> = events.borrow_mut().drain(..).collect();
        for event in pending {
            let Some(seq) = event["seq"].as_u64() else { continue };
            if event["handler"] == "btnLentoClick" {
                std::thread::sleep(Duration::from_millis(30));
            }
            run(ui, json!({ "cmd": "done", "seq": seq }));
        }
    };
    let s = json!({ "profile": true, "steps": [{ "click": "btnLento" }, { "click": "btnRapido" }, { "click": "btnLento" }] });
    let times = script::play_profiled(&mut ui, form, &s, &mut pump).unwrap().expect("o roteiro pediu o rastro");

    let slow = &times["handlers"]["frmX.btnLentoClick"];
    // Uma vez por clique: o envio pelo `event_sink` não conta como outro handler.
    assert_eq!(slow["count"], 2, "{times}");
    assert!(slow["max_ms"].as_f64().unwrap() >= 25.0, "o tempo do backend, não o de mandar a linha: {times}");
    let fast = &times["handlers"]["frmX.btnRapidoClick"];
    assert_eq!(fast["count"], 1, "{times}");
    assert!(fast["max_ms"].as_f64().unwrap() < 25.0, "{times}");

    // O limite do roteiro vale para o backend também.
    let limited = json!({ "profile": { "max_handler_ms": { "frmX.btnLentoClick": 5, "*": 1000 } }, "steps": [] });
    let over = script::over_limit(&limited, &times);
    assert_eq!(over.len(), 1, "{over:?}");
    assert!(over[0].starts_with("frmX.btnLentoClick"), "{over:?}");
}

/// Sem o profiler ligado, nada é guardado por evento (o `done` só libera a tela).
#[test]
fn without_profile_nothing_is_measured() {
    let mut ui = Ui::new();
    register_all(&mut ui);
    let events = Rc::new(RefCell::new(Vec::<Value>::new()));
    let e = events.clone();
    forward_events(&mut ui, move |_, event| e.borrow_mut().push(event));
    run(&mut ui, json!({ "cmd": "hello", "protocol": PROTOCOL_VERSION, "features": ["done"] }));
    let form = run(&mut ui, json!({ "cmd": "create", "class": "Form", "name": "frmY" }));
    let form = ComponentId::from_u64(form["id"].as_u64().unwrap());
    run(&mut ui, json!({ "cmd": "create", "class": "Button", "parent": "frmY", "name": "btnOk", "props": { "on_click": "btnOkClick" } }));
    ui.show(form).unwrap();
    let mut pump = |ui: &mut Ui| {
        let pending: Vec<Value> = events.borrow_mut().drain(..).collect();
        for event in pending {
            if let Some(seq) = event["seq"].as_u64() {
                run(ui, json!({ "cmd": "done", "seq": seq }));
            }
        }
    };
    let times = script::play_profiled(&mut ui, form, &json!({ "steps": [{ "click": "btnOk" }] }), &mut pump).unwrap();
    assert!(times.is_none());
    assert!(!ui.backend_busy());
}
