//! O `aylis-host` prepara a tela como o app em Rust (`aylis::prepare_ui`) e liga as features de
//! desktop dos componentes: os formatos da região do sistema chegam aos controles, e o
//! `FolderWatcher` avisa o backend de uma mudança na pasta.
//!
//! O backend é o próprio teste, um servidor WebSocket (`aylis-host --connect`), sem depender da
//! ferramenta de nenhuma linguagem.

use std::io::ErrorKind;
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tungstenite::{Message, WebSocket};

/// A próxima mensagem da tela (o texto), até o prazo.
fn next(ws: &mut WebSocket<TcpStream>, deadline: Instant) -> Option<String> {
    while Instant::now() < deadline {
        match ws.read() {
            Ok(Message::Text(t)) => return Some(t.to_string()),
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) => panic!("a conexão com o host caiu: {e}"),
        }
    }
    None
}

/// Manda o comando com `id` e espera a resposta dele (os eventos no meio ficam de fora).
fn call(ws: &mut WebSocket<TcpStream>, id: u64, mut command: Value) -> Value {
    command["id"] = json!(id);
    ws.send(Message::text(command.to_string())).unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    while let Some(text) = next(ws, deadline) {
        for line in text.lines() {
            let Ok(message) = serde_json::from_str::<Value>(line) else { continue };
            if message["id"] == json!(id) {
                return message;
            }
        }
    }
    panic!("sem resposta para {command}");
}

#[test]
fn the_host_gets_the_system_formats_and_watches_folders() {
    let base = std::env::temp_dir().join(format!("aylis_host_setup_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let watched = base.join("entrada");
    std::fs::create_dir_all(&watched).unwrap();

    // O idioma do projeto com o separador decimal diferente do da região: só os formatos do
    // sistema dão o da região.
    let region = aylis_platform_winit::system_formats();
    let mut project = aylis_project::create(&base.join("projeto"), "Regiao", aylis_project::Language::Python).unwrap();
    project.locale = match region.as_ref().map(|r| r.decimal_separator) {
        Some(',') => "en-US".into(),
        _ => "pt-BR".into(),
    };
    project.save().unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let png = base.join("tela.png");
    let mut host = Command::new(env!("CARGO_BIN_EXE_aylis-host"))
        .arg("--project")
        .arg(&project.path)
        .arg("--png")
        .arg(&png)
        .args(["--connect", &format!("ws://127.0.0.1:{port}")])
        .env_remove("AYLIS_LANG")
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    let (stream, _) = listener.accept().unwrap();
    stream.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
    let mut ws = tungstenite::accept(stream).unwrap();

    ws.send(Message::text(r#"{"cmd":"hello","protocol":1}"#)).unwrap();
    let layout = json!({
        "class": "Form", "name": "frmTeste", "width": 300, "height": 120,
        "children": [
            { "class": "NumberBox", "name": "numValor", "decimals": 2, "max": 1000000, "value": 1234.5 },
            { "class": "FolderWatcher", "name": "fwEntrada", "path": watched.to_string_lossy(), "on_change": "entrada_mudou" }
        ]
    });
    ws.send(Message::text(json!({ "cmd": "load", "layout": layout }).to_string())).unwrap();
    call(&mut ws, 1, json!({ "cmd": "run", "form": "frmTeste" }));

    // Os formatos: o valor com o separador da região (o `NumberBox` lê no primeiro layout, que o
    // `rect` assenta: no `--png` nenhum quadro foi pintado ainda).
    match &region {
        Some(region) => {
            call(&mut ws, 20, json!({ "cmd": "rect", "target": "numValor" }));
            let text = call(&mut ws, 2, json!({ "cmd": "get", "target": "numValor", "prop": "text" }));
            assert_eq!(text["result"], json!(format!("1234{}50", region.decimal_separator)), "o idioma do projeto é {}: {text}", project.locale);
        }
        None => eprintln!("o sistema não informa a região: os formatos não foram conferidos"),
    }

    // O `FolderWatcher` observando (a feature `folder-watcher`) e o aviso de um arquivo novo.
    let active = call(&mut ws, 3, json!({ "cmd": "get", "target": "fwEntrada", "prop": "active" }));
    assert_eq!(active["result"], json!(true), "o FolderWatcher não liga no host: {active}");
    std::fs::write(watched.join("pedido.txt"), "novo").unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut seen = Vec::new();
    let mut warned = false;
    while let Some(text) = next(&mut ws, deadline) {
        if text.contains("entrada_mudou") && text.contains("pedido.txt") {
            warned = true;
            break;
        }
        seen.push(text);
    }
    assert!(warned, "o backend não recebeu o on_change da pasta: {seen:?}");

    ws.send(Message::text(r#"{"cmd":"close"}"#)).unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    let status = loop {
        if let Some(status) = host.try_wait().unwrap() {
            break status;
        }
        if Instant::now() > deadline {
            let _ = host.kill();
            panic!("o host não fechou em 30 s");
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(status.success());
    let _ = std::fs::remove_dir_all(&base);
}
