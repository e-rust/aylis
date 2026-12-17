//! O `EventStreamClient` contra um servidor de teste em 127.0.0.1: os eventos, a credencial do
//! `HttpClient`, a volta de onde parou, a recusa, o silêncio e o encerramento na hora.

use std::cell::RefCell;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use aylis_core::{ComponentId, EventArgs, PropValue, Ui};

const SSE: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n";

/// Um servidor que entrega cada conexão, com o pedido já lido, ao teste.
fn server() -> (String, Receiver<(TcpStream, String)>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut head = String::new();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            while !head.ends_with("\r\n\r\n") && reader.read_line(&mut head).is_ok_and(|n| n > 0) {}
            if tx.send((stream, head)).is_err() {
                return;
            }
        }
    });
    (url, rx)
}

struct Screen {
    ui: Ui,
    id: ComponentId,
    log: Rc<RefCell<Vec<String>>>,
}

fn screen(props: &[(&str, PropValue)]) -> Screen {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_providers::register(&mut ui);
    let form = ui.add_root(aylis_controls::Form::new("frm", 400.0, 300.0));
    let id = ui.create("EventStreamClient", Some(form)).unwrap();
    ui.set_prop(id, "reconnect_delay", 100i64).unwrap();
    for (name, value) in props {
        ui.set_prop(id, name, value.clone()).unwrap();
    }
    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    for event in ["on_open", "on_event", "on_error", "on_close"] {
        let log = log.clone();
        ui.on(id, event, move |_, _, args: &EventArgs| log.borrow_mut().push(format!("{event} {}", args.text().unwrap_or_default())));
    }
    Screen { ui, id, log }
}

impl Screen {
    fn pump(&mut self) {
        self.ui.process_posted();
        std::thread::sleep(Duration::from_millis(5));
        self.ui.advance(0.005);
    }

    fn wait(&mut self, what: &str) {
        let start = Instant::now();
        while !self.log.borrow().iter().any(|l| l.contains(what)) {
            assert!(start.elapsed() < Duration::from_secs(10), "sem {what:?}: {:?}", self.log.borrow());
            self.pump();
        }
    }

    fn take(&mut self, rx: &Receiver<(TcpStream, String)>) -> (TcpStream, String) {
        let start = Instant::now();
        loop {
            if let Ok(got) = rx.try_recv() {
                return got;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "o app não conectou: {:?}", self.log.borrow());
            self.pump();
        }
    }
}

#[test]
fn the_events_arrive_and_continue_after_a_drop() {
    let (url, rx) = server();
    let mut s = screen(&[]);
    let form = s.ui.parent(s.id);
    let http = s.ui.create("HttpClient", form).unwrap();
    s.ui.set_prop(http, "base_url", url).unwrap();
    s.ui.set_prop(http, "headers", r#"[{"name":"Authorization","value":"Bearer um"}]"#).unwrap();
    s.ui.set_prop(s.id, "http_client", PropValue::Component(Some(http))).unwrap();
    s.ui.set_prop(s.id, "url", "/avisos?sala=1").unwrap();
    s.ui.set_prop(s.id, "active", true).unwrap();

    let (mut peer, head) = s.take(&rx);
    assert!(head.starts_with("GET /avisos?sala=1 HTTP/1.1") && head.to_lowercase().contains("authorization: bearer um") && !head.to_lowercase().contains("last-event-id"), "{head}");
    write!(peer, "{SSE}retry: 150\n\nid: 41\nevent: novo\ndata: {{\"a\":").unwrap();
    peer.flush().unwrap();
    s.wait("on_open");
    assert_eq!(s.ui.get_prop(s.id, "connected").unwrap(), PropValue::Bool(true));
    assert_eq!(s.log.borrow().len(), 1, "meio evento ainda não é um evento");
    write!(peer, "\"ação\"}}\n\n: vivo\n\ndata: dois\n\n").unwrap();
    s.wait(r#"{"event":"novo","data":"{\"a\":\"ação\"}","id":"41"}"#);
    s.wait(r#"{"event":"message","data":"dois","id":"41"}"#);

    // Caiu: volta com a credencial de agora e o último evento recebido.
    s.ui.set_prop(http, "headers", r#"[{"name":"Authorization","value":"Bearer dois"}]"#).unwrap();
    drop(peer);
    s.wait(r#""reconnecting":true,"retry_ms":150"#);
    let (_peer, head) = s.take(&rx);
    let head = head.to_lowercase();
    assert!(head.contains("last-event-id: 41") && head.contains("authorization: bearer dois"), "{head}");
}

#[test]
fn turning_it_off_ends_the_connection_at_once() {
    let (url, rx) = server();
    let mut s = screen(&[("url", url.into())]);
    s.ui.invoke(s.id, "connect", &[]).unwrap();
    let (mut peer, _) = s.take(&rx);
    peer.write_all(SSE.as_bytes()).unwrap();
    s.wait("on_open");
    let began = Instant::now();
    s.ui.invoke(s.id, "disconnect", &[]).unwrap();
    // O servidor parado percebe na hora: a leitura do app não espera o próximo evento.
    peer.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    assert!(matches!(peer.read(&mut [0; 8]), Ok(0) | Err(_)) && began.elapsed() < Duration::from_secs(2), "{:?}", began.elapsed());
    for _ in 0..60 {
        s.pump();
    }
    assert_eq!(s.log.borrow().len(), 1, "quem desligou não precisa de aviso: {:?}", s.log.borrow());

    // Liberar o componente também encerra.
    s.ui.invoke(s.id, "connect", &[]).unwrap();
    let (mut peer, _) = s.take(&rx);
    s.ui.free(s.id);
    peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    assert!(!matches!(peer.read(&mut [0; 8]), Err(e) if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock)));
}

#[test]
fn a_refusal_is_not_repeated_and_a_failure_is() {
    let (url, rx) = server();
    let mut s = screen(&[("url", url.clone().into())]);
    let answer = |s: &mut Screen, text: &str| {
        let (mut peer, _) = s.take(&rx);
        write!(peer, "HTTP/1.1 {text}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
    };
    s.ui.set_prop(s.id, "active", true).unwrap();
    answer(&mut s, "503 Cheio");
    s.wait(r#""status":503,"reason":"HTTP 503","reconnecting":true,"retry_ms":100"#);
    answer(&mut s, "502 Fora");
    s.wait(r#""reconnecting":true,"retry_ms":200"#);
    answer(&mut s, "401 Entre");
    s.wait(r#""status":401,"reason":"HTTP 401","reconnecting":false"#);
    for _ in 0..60 {
        s.pump();
    }
    assert!(rx.try_recv().is_err(), "o 401 não se repete sozinho");
    s.ui.invoke(s.id, "connect", &[]).unwrap();
    answer(&mut s, "200 OK\r\nContent-Type: text/html");
    s.wait("text/event-stream");
}

#[test]
fn silence_means_the_connection_is_lost() {
    let (url, rx) = server();
    let mut s = screen(&[("url", url.into()), ("idle_timeout", 300i64.into()), ("active", true.into())]);
    let (mut peer, _) = s.take(&rx);
    peer.write_all(SSE.as_bytes()).unwrap();
    s.wait("on_open");
    let began = Instant::now();
    // O sinal de vida renova o prazo.
    for _ in 0..5 {
        peer.write_all(b":\n\n").unwrap();
        for _ in 0..20 {
            s.pump();
        }
    }
    assert!(began.elapsed() > Duration::from_millis(400) && s.log.borrow().len() == 1, "{:?}", s.log.borrow());
    s.wait("sem mandar nada");
    s.take(&rx);
}

#[test]
fn an_address_without_tls_outside_this_computer_is_refused() {
    let mut s = screen(&[("url", "http://example.invalid/".into()), ("active", true.into())]);
    s.wait(r#""status":0"#);
    assert!(s.log.borrow().last().unwrap().contains(r#""reconnecting":false"#), "{:?}", s.log.borrow());
}
