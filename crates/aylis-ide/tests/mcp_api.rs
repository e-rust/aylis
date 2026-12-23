//! O MCP num projeto de API (relatado por um app): um parâmetro de rota inválido é recusado na
//! hora pelo `set_layout` e pelo `set_property`, e o que já estava no form aparece no
//! `generate_code`, sem esperar o executar.

#![cfg(feature = "desktop")]

use std::io::{Read, Write};
use std::net::TcpStream;

use aylis_ide::apiview::Routes;
use aylis_ide::document::Document;
use aylis_ide::state::shared;
use aylis_ide::{actions, app, mcp};
use aylis_project::new_project::{API_TEMPLATE, NewProjectOptions, create_with};
use aylis_project::ProjectKind;
use serde_json::{Value, json};

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

thread_local! {
    /// A IDE do teste: enquanto espera a resposta, as mensagens dos trabalhos (compilar,
    /// executar) andam como no laço da IDE.
    static IDE: std::cell::RefCell<Option<(aylis_ide::state::Shared, app::Ids)>> = const { std::cell::RefCell::new(None) };
}

fn post(ui: &mut aylis_core::Ui, port: u16, body: Value) -> Value {
    let client = std::thread::spawn(move || {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let text = body.to_string();
        write!(s, "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nAuthorization: Bearer {TOKEN}\r\nContent-Length: {}\r\n\r\n{text}", text.len()).unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    });
    while !client.is_finished() {
        ui.process_posted();
        if let Some((state, ids)) = IDE.with(|i| i.borrow().clone()) {
            aylis_ide::jobs::drain(ui, &state, &ids);
        }
        std::thread::yield_now();
    }
    let raw = client.join().unwrap();
    let body = raw.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or_default();
    serde_json::from_str(body).unwrap_or(Value::Null)
}

fn call(ui: &mut aylis_core::Ui, port: u16, tool: &str, args: Value) -> (bool, String) {
    let r = post(ui, port, json!({ "jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": { "name": tool, "arguments": args } }));
    let result = &r["result"];
    (result["isError"] == true, result["content"][0]["text"].as_str().unwrap_or_default().to_string())
}

/// Põe `params` na rota `route` do JSON do form.
fn with_params(node: &mut Value, route: &str, params: &Value) {
    if node["name"] == route {
        node["params"] = params.clone();
    }
    if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
        children.iter_mut().for_each(|c| with_params(c, route, params));
    }
}

#[test]
fn an_invalid_route_parameter_is_refused_and_reported_by_generate_code() {
    let dir = std::env::temp_dir().join(format!("aylis_ide_mcp_api_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let options = NewProjectOptions { kind: ProjectKind::Console, template: API_TEMPLATE.into(), ..Default::default() };
    let project = create_with(&dir, "Loja", &options).unwrap();
    // Confiável, como o criado pela IDE: o Executar (abaixo) não roda no modo restrito.
    aylis_tools::trust::trust(&project.dir()).unwrap();
    let state = shared(Document::new());
    let mut ide = app::build(state.clone());
    actions::open_project(&mut ide.ui, &state, &ide.ids, &project.path);
    IDE.with(|i| *i.borrow_mut() = Some((state.clone(), *ide.ids)));
    let server = mcp::start(ide.ui.poster(), 0, TOKEN.into()).unwrap();
    let port = server.port();
    let ui = &mut ide.ui;

    let (form, route) = {
        let routes = Routes::load(&state);
        let m = routes.modules.iter().find(|m| m.routes.iter().any(|r| r.table.is_none())).expect("o modelo tem uma rota");
        (m.form.clone(), m.routes.iter().find(|r| r.table.is_none()).unwrap().name.clone())
    };
    let (err, out) = call(ui, port, "open_form", json!({ "name": form }));
    assert!(!err, "{out}");
    let bad = json!([{ "name": "area left", "place": "query" }]);

    // set_layout: recusado, e nada muda.
    let (_, layout) = call(ui, port, "get_layout", json!({}));
    let mut layout: Value = serde_json::from_str(&layout).unwrap();
    with_params(&mut layout["root"], &route, &bad);
    let (err, out) = call(ui, port, "set_layout", json!({ "layout": layout.to_string() }));
    assert!(err && out.contains("nome inválido") && out.contains(&route), "{out}");
    assert!(!state.borrow().doc.to_json().unwrap().contains("area left"), "nada foi trocado");

    // set_property: o mesmo.
    let (err, out) = call(ui, port, "set_property", json!({ "component": route, "property": "params", "value": bad.to_string() }));
    assert!(err && out.contains("nome inválido"), "{out}");
    let (err, out) = call(ui, port, "set_properties", json!({ "components": [route], "properties": { "params": bad.to_string() } }));
    assert!(err && out.contains("nome inválido"), "{out}");
    // Um parâmetro bom passa.
    let (err, out) = call(ui, port, "set_property", json!({ "component": route, "property": "params", "value": json!([{ "name": "top", "place": "query", "kind": "integer" }]).to_string() }));
    assert!(!err, "{out}");

    // O `on_error_response` tem nome de evento, mas é uma propriedade de texto: o vazio limpa.
    let api = state.borrow().doc.ui.components().find(|&c| state.borrow().doc.ui.class_name(c) == Some("ApiServer"));
    let api = api.map(|c| state.borrow().doc.ui.name(c).unwrap().to_string()).unwrap_or_else(|| {
        let (err, out) = call(ui, port, "add_component", json!({ "class": "ApiServer", "parent": "", "name": "apiConferencia" }));
        assert!(!err, "{out}");
        "apiConferencia".into()
    });
    for value in ["formatar_erro", ""] {
        let (err, out) = call(ui, port, "set_property", json!({ "component": api, "property": "on_error_response", "value": value }));
        assert!(!err, "{value:?}: {out}");
        let (_, got) = call(ui, port, "get_component", json!({ "component": api }));
        let got: Value = serde_json::from_str(&got).unwrap();
        assert_eq!(got["on_error_response"].as_str().unwrap_or_default(), value);
    }

    // O que entrou por fora (o form gravado assim) aparece no generate_code.
    {
        let mut st = state.borrow_mut();
        let id = st.doc.ui.find_in(st.doc.root, &route).unwrap();
        st.doc.set_prop(id, "params", &Value::String(bad.to_string())).unwrap();
    }
    let (err, out) = call(ui, port, "generate_code", json!({}));
    assert!(!err, "{out}");
    let report: Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("{out}"));
    assert!(report["errors"].as_u64().unwrap() >= 1, "{report}");
    assert!(report["issues"].as_array().unwrap().iter().any(|i| i["level"] == "error" && i["message"].as_str().unwrap().contains("nome inválido")), "{report}");
    assert!(report["files"].is_array(), "{report}");

    // Com o erro, o Executar não compila nem abre o executável da compilação anterior: para na
    // conferência e diz o porquê.
    let (mut err, mut out) = call(ui, port, "run_without_debug", json!({}));
    while out.contains("ainda compilando") {
        (err, out) = call(ui, port, "build_wait", json!({}));
    }
    assert!(err && out.contains("erro(s) no projeto"), "{out}");
    assert!(state.borrow().job.is_none(), "nada rodando");
    aylis_tools::trust::forget_dir(&project.dir());
    let _ = std::fs::remove_dir_all(&dir);
}
