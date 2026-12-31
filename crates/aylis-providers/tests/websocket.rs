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

/// `queue_while_connecting`: o que se manda antes de abrir sai depois do `on_open`, na ordem; sem
/// a propriedade, é recusado; e a fila tem o tamanho de uma mensagem.
#[test]
fn messages_sent_while_connecting_wait_for_the_connection() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut ws = tungstenite::accept(stream).unwrap();
        (0..3).map(|_| ws.read().unwrap().into_text().unwrap().to_string()).collect::<Vec<_>>()
    });
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_providers::register(&mut ui);
    let form = ui.add_root(Form::new("frm", 400.0, 300.0));
    let ws = ui.create("WebSocketClient", Some(form)).unwrap();
    ui.set_prop(ws, "url", format!("ws://127.0.0.1:{port}/")).unwrap();
    ui.on(ws, "on_open", move |ui, _, _| {
        ui.invoke(ws, "send", &["entrar".into()]).unwrap();
    });
    let send = |ui: &mut Ui, text: &str| ui.invoke(ws, "send", &[text.into()]);
    ui.set_prop(ws, "queue_while_connecting", true).unwrap();
    assert!(send(&mut ui, "parado").is_err(), "sem conectar, não há o que esperar");
    ui.set_prop(ws, "active", true).unwrap();
    ui.set_prop(ws, "queue_while_connecting", false).unwrap();
    assert!(send(&mut ui, "sem fila").is_err());
    ui.set_prop(ws, "queue_while_connecting", true).unwrap();
    send(&mut ui, "um").unwrap();
    send(&mut ui, "dois").unwrap();
    let limit = ui.get_prop(ws, "max_message_size").unwrap().to_i64().unwrap() as usize;
    assert!(send(&mut ui, &"x".repeat(limit)).is_err(), "a fila cheia recusa");
    let start = Instant::now();
    while !server.is_finished() && start.elapsed().as_secs() < 10 {
        pump(&mut ui, 0.05);
    }
    assert_eq!(server.join().unwrap(), ["entrar", "um", "dois"]);
}
