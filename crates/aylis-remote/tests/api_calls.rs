//! Os comandos do cliente gerado das APIs (`api_call`, `api_credential`): usam a credencial do app,
//! então só o backend dele os chama. A conversa inteira está em `aylis-host/api_clients`.

use aylis_core::Ui;
use aylis_remote::{execute, execute_outside};
use serde_json::json;

#[test]
fn who_looks_from_outside_never_calls_the_api() {
    let mut ui = Ui::new();
    aylis_remote::register_all(&mut ui);
    aylis_json::load(&mut ui, &json!({ "aylis": 1, "root": { "class": "Form", "name": "frm", "children": [{ "class": "HttpClient", "name": "http" }] } }).to_string(), None).unwrap();
    for command in [json!({ "cmd": "api_call", "target": "http", "method": "GET", "path": "/x" }), json!({ "cmd": "api_credential", "target": "http", "value": "Bearer x" })] {
        let refused = execute_outside(&mut ui, &command).unwrap_err();
        assert!(refused.contains("só o backend do app"), "{refused}");
    }
    execute(&mut ui, &json!({ "cmd": "api_credential", "target": "http", "value": "Bearer x" })).unwrap();
    // Sem o id do comando não há a quem responder depois.
    assert!(execute(&mut ui, &json!({ "cmd": "api_call", "target": "http", "method": "GET", "path": "/x" })).is_err());
}
