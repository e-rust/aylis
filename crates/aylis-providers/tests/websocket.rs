//! O `WebSocketClient` com a configuração recusada (o `ws://` para fora, o esquema errado):
//! tentar de novo não adianta, então ele avisa uma vez e não entra no laço de reconexão.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use aylis_controls::Form;
use aylis_core::*;

fn pump(ui: &mut Ui, secs: f64) {
    let start = Instant::now();
    while start.elapsed().as_secs_f64() < secs {
        ui.process_posted();
        std::thread::sleep(Duration::from_millis(5));
        ui.advance(0.005);
    }
}

#[test]
fn a_refused_address_does_not_reconnect() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_providers::register(&mut ui);
    let form = ui.add_root(Form::new("frm", 400.0, 300.0));
    let ws = ui.create("WebSocketClient", Some(form)).unwrap();
    ui.set_prop(ws, "reconnect_delay", 100i64).unwrap();
    ui.set_prop(ws, "url", "ws://example.invalid/").unwrap();
    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    for event in ["on_error", "on_close"] {
        let log = log.clone();
        ui.on(ws, event, move |_, _, args| log.borrow_mut().push(format!("{event}:{}", args.text().unwrap_or_default())));
    }
    ui.set_prop(ws, "active", true).unwrap();
    pump(&mut ui, 1.5);
    let log = log.borrow();
    assert_eq!(log.len(), 2, "{log:?}");
    assert!(log[1].contains("\"reconnecting\":false"), "{log:?}");
}
