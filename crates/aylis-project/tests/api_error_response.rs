//! O `on_error_response` do `ApiServer` tem nome de evento, mas não é evento de tela: o gerador
//! o registra só pelo `generated/api.rs`. Registrado também como handler no `generated/mod.rs`,
//! o projeto não compilava (relatado por um app, 22/12).

use aylis_project::{codegen, create};

#[test]
fn the_error_response_is_registered_only_by_the_api() {
    let dir = std::env::temp_dir().join(format!("aylis-api-error-response-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let project = create(&dir, "Erros").unwrap();
    let form = &project.forms[0];
    let path = project.file(&form.file);
    let mut doc: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let root = doc.get_mut("root").unwrap();
    let children = root.as_object_mut().unwrap().entry("children").or_insert_with(|| serde_json::json!([]));
    children.as_array_mut().unwrap().push(serde_json::json!({ "class": "ApiServer", "name": "apiServer", "on_error_response": "formatar_erro" }));
    children.as_array_mut().unwrap().push(serde_json::json!({ "class": "Button", "name": "btnSalvar", "on_click": "salvar" }));
    std::fs::write(&path, serde_json::to_string_pretty(&doc).unwrap()).unwrap();

    codegen::generate(&project).unwrap();
    let generated = project.code_dir().join("generated");
    let module = std::fs::read_to_string(generated.join("mod.rs")).unwrap();
    let api = std::fs::read_to_string(generated.join("api.rs")).unwrap();
    assert!(module.contains(".salvar\""), "o evento de tela continua registrado:\n{module}");
    assert!(!module.contains("formatar_erro"), "o on_error_response virou handler de tela:\n{module}");
    assert!(api.contains("register_error_response") && api.contains("formatar_erro"), "{api}");
    let _ = std::fs::remove_dir_all(&dir);
}
