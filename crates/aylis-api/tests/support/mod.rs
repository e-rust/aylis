//! O que os testes do servidor dividem: um pedido simples e ligar o servidor de um form.
#![allow(dead_code)]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use aylis_api::ApiServer;
use aylis_core::Ui;
use serde_json::Value;

/// A resposta de um pedido.
pub struct Reply {
    pub status: u16,
    pub head: String,
    pub body: String,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or(Value::Null)
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.head.lines().filter_map(|l| l.split_once(": ")).find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v)
    }

    pub fn text(&self, key: &str) -> String {
        self.json()[key].as_str().unwrap_or_else(|| panic!("sem {key}: {} {}", self.status, self.body)).to_string()
    }
}

/// Um pedido numa conexão nova.
pub fn send(port: u16, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Reply {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    // O JSON, a não ser que o teste diga outro tipo.
    let kind = if headers.iter().any(|(n, _)| n.eq_ignore_ascii_case("content-type")) { "" } else { "Content-Type: application/json\r\n" };
    let mut text = format!("{method} /api{path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n{kind}Content-Length: {}\r\n", body.len());
    for (n, v) in headers {
        text.push_str(&format!("{n}: {v}\r\n"));
    }
    s.write_all(format!("{text}\r\n{body}").as_bytes()).unwrap();
    let mut raw = String::new();
    s.read_to_string(&mut raw).unwrap();
    let (head, body) = raw.split_once("\r\n\r\n").unwrap();
    Reply { status: head.split_whitespace().nth(1).unwrap().parse().unwrap(), head: head.to_string(), body: body.to_string() }
}

/// Um `Ui` com as classes da API.
pub fn new_ui() -> Ui {
    let mut ui = Ui::new();
    ui.register_class::<aylis_controls_system::DataModule>("Standard");
    aylis_api::register(&mut ui);
    ui
}

/// Tenta ligar: a porta ou o motivo de não ligar.
pub fn start(ui: &mut Ui) -> Result<u16, String> {
    let id = ui.find("apiServer").unwrap();
    ui.set_prop(id, "active", true).unwrap();
    ui.set_time(ui.time() + 1.0);
    ui.run_timers();
    let server = ui.get::<ApiServer>(id).unwrap();
    if !server.running() {
        return Err(server.last_error());
    }
    Ok(server.url().trim_start_matches("http://127.0.0.1:").trim_end_matches("/api").parse().unwrap())
}
