//! A senha nunca sai da tela (N3 da auditoria de usabilidade): todo controle de toda classe
//! registrada que se declara senha (`password`) recebe um segredo conhecido, e o teste confere
//! que ele não aparece em nada que leva a tela para fora: os comandos de quem olha de fora (o
//! Inspetor e o `app_command` da IDE: `get`, `props`, `save`, `batch`), o `ui_get` do agente do
//! `McpServer` (pelo HTTP de verdade) e a gravação do `EventRecorder` (com o Espaço e o AltGr
//! digitados). O backend, que é o próprio app, continua lendo a senha. A árvore de
//! acessibilidade tem o teste dela no `aylis-platform-winit` (`access.rs`, a árvore é interna).

use std::io::{Read, Write};
use std::net::TcpStream;

use aylis::controls::{EventRecorder, Form};
use aylis::core::*;
use serde_json::{Value, json};

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// Põe um segredo que a classe aceita (o `OtpInput` só de dígitos) e devolve o que ficou.
fn put_secret(ui: &mut Ui, id: ComponentId) -> String {
    for secret in ["Xk9segredo", "739146"] {
        let _ = ui.set_prop(id, "text", secret);
        let now = ui.get_prop(id, "text").ok().and_then(|v| v.to_str().ok().map(str::to_string)).unwrap_or_default();
        if now.len() >= 4 {
            return now;
        }
    }
    panic!("{}: não aceitou nenhum segredo de teste", ui.class_name(id).unwrap_or("?"));
}

/// Um `tools/call` ao `McpServer` (o cliente numa thread; a tela atende nesta).
fn mcp_call(ui: &mut Ui, port: u16, tool: &str, args: Value) -> String {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": args } }).to_string();
    let request = format!("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nAuthorization: Bearer {TOKEN}\r\nContent-Length: {}\r\n\r\n{body}", body.len());
    let client = std::thread::spawn(move || {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(request.as_bytes()).unwrap();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        out
    });
    let start = std::time::Instant::now();
    while !client.is_finished() {
        assert!(start.elapsed().as_secs() < 30, "o MCP não respondeu");
        ui.process_posted();
        std::thread::yield_now();
    }
    let out = client.join().unwrap();
    assert!(out.starts_with("HTTP/1.1 200"), "{out}");
    out
}

#[test]
fn the_password_of_every_class_never_leaves_the_screen() {
    let mut ui = Ui::new();
    aylis::register_all(&mut ui);
    let form = ui.add_root(Form::new("Senhas", 800.0, 600.0));
    ui.set_name(form, "frmSenhas").unwrap();
    ui.show(form).unwrap();

    // Um de cada classe que se declara senha.
    let classes: Vec<&'static str> = ui.registry().iter().map(|c| c.name).collect();
    let mut secrets = Vec::new();
    for class in classes {
        let Ok(id) = ui.create(class, Some(form)) else { continue };
        if ui.prop_info(id, "password").is_none() || ui.prop_info(id, "text").is_none() {
            ui.free(id);
            continue;
        }
        ui.set_name(id, &format!("sec{class}")).unwrap();
        ui.control_mut(id).unwrap().set_rect(10.0, 10.0 + 40.0 * secrets.len() as f32, 200.0, 32.0);
        ui.set_prop(id, "password", true).unwrap();
        // Posto na tela antes de digitar, como no app: o primeiro layout dá ao campo de data o
        // formato da região (e ele refaz o texto a partir da data).
        ui.layout();
        let secret = put_secret(&mut ui, id);
        secrets.push((class, id, secret));
    }
    let found: Vec<&str> = secrets.iter().map(|(c, ..)| *c).collect();
    assert!(found.contains(&"Edit") && found.contains(&"OtpInput"), "as classes com senha: {found:?}");

    let server = ui.create("McpServer", Some(form)).unwrap();
    ui.set_name(server, "mcpSenhas").unwrap();
    ui.set_prop(server, "token", TOKEN).unwrap();
    ui.set_prop(server, "expose_ui", true).unwrap();
    ui.set_prop(server, "active", true).unwrap();
    let url = ui.get_prop(server, "url").unwrap().to_str().unwrap().to_string();
    let port: u16 = url.trim_start_matches("http://127.0.0.1:").trim_end_matches("/mcp").parse().unwrap();

    let dir = std::env::temp_dir().join(format!("aylis_password_never_leaves_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut recorder = EventRecorder::default();
    recorder.folder = dir.display().to_string();
    recorder.active = false;
    let recorder = ui.add(recorder, form);
    let file = EventRecorder::start(&mut ui, recorder).unwrap();
    ui.layout();

    for (class, id, secret) in &secrets {
        let (class, id) = (*class, *id);
        let leaks = |what: &str, text: &str| assert!(!text.contains(secret.as_str()), "{class}: a senha sai em {what}: {text}");
        let target = id.to_u64();

        // O backend é o app: lê a senha.
        let own = aylis_automation::execute(&mut ui, &json!({ "cmd": "get", "target": target, "prop": "text" })).unwrap();
        assert_eq!(own, json!(secret), "{class}: o backend lê a senha");

        // Quem olha de fora (o Inspetor e o `app_command` da IDE), por todos os comandos de leitura.
        for command in [
            json!({ "cmd": "get", "target": target, "prop": "text" }),
            json!({ "cmd": "get", "target": target, "props": ["text", "sel_text"] }),
            json!({ "cmd": "props", "target": target }),
            json!({ "cmd": "save", "target": form.to_u64() }),
            json!({ "cmd": "batch", "commands": [{ "cmd": "get", "target": target, "prop": "text" }] }),
        ] {
            let out = aylis_automation::execute_outside(&mut ui, &command).map(|v| v.to_string()).unwrap_or_else(|e| e);
            leaks(&format!("{command}"), &out);
        }
        let masked = aylis_automation::execute_outside(&mut ui, &json!({ "cmd": "get", "target": target, "prop": "text" })).unwrap();
        assert_eq!(masked, json!("•".repeat(secret.chars().count())), "{class}: o valor de fora é só `•`");

        // O agente do `McpServer`: uma propriedade e todas.
        let path = format!("frmSenhas.sec{class}");
        leaks("ui_get text", &mcp_call(&mut ui, port, "ui_get", json!({ "target": path, "prop": "text" })));
        leaks("ui_get (todas)", &mcp_call(&mut ui, port, "ui_get", json!({ "target": path })));

        // A gravação: o foco no campo, letras, Espaço, AltGr (Ctrl+Alt+Q é a `/` do ABNT2),
        // Backspace e o texto digitado.
        ui.set_focus(id);
        for key in [Key::Char('z'), Key::Space, Key::Backspace] {
            ui.key_down(form, KeyEvent { key, ..Default::default() });
            ui.key_up(form, KeyEvent { key, ..Default::default() });
        }
        let altgr = KeyEvent { key: Key::Char('q'), modifiers: Modifiers { ctrl: true, alt: true, ..Default::default() }, ..Default::default() };
        ui.key_down(form, altgr);
        ui.key_up(form, altgr);
        ui.text_input(form, "Wq5");
        ui.process_events();
    }
    EventRecorder::stop(&mut ui, recorder);
    let recording = std::fs::read_to_string(&file).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    for (class, _, secret) in &secrets {
        assert!(!recording.contains(secret.as_str()), "{class}: a senha na gravação");
    }
    let keys: Vec<&str> = recording.lines().filter(|l| l.contains("\"type\":\"key\"") || l.contains("\"type\":\"text\"")).collect();
    assert!(keys.len() >= secrets.len() * 5, "a gravação pegou as teclas: {keys:?}");
    for line in keys {
        let entry: Value = serde_json::from_str(line).unwrap();
        let value = entry.get("key").or_else(|| entry.get("text")).and_then(Value::as_str).unwrap_or_default();
        assert!(value.chars().all(|c| c == '*'), "uma tecla do campo de senha entrou como é: {line}");
    }
}
