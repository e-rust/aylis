//! O projeto noutro Aylis, que não é o destas ferramentas: o designer, a verificação e o código gerado
//! seguem o catálogo dele (`crates/aylis/components.json`), nas duas direções (mais antigo e mais novo).

use aylis_designer::agent::form_tool;
use aylis_designer::project::project_document;
use aylis_project::{Project, bindings, catalog, check, codegen};
use serde_json::{Value, json};

/// Um projeto que aponta para a pasta de um Aylis sem o `Gauge` e sem o `Button.hint`, e com a classe
/// `Hologram` e o `Button.sparkle`.
fn project(name: &str) -> (std::path::PathBuf, Project) {
    let dir = std::env::temp_dir().join(format!("aylis-other-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut classes: Value = serde_json::from_str(&std::fs::read_to_string(catalog::own_file()).unwrap()).unwrap();
    let all = classes.as_object_mut().unwrap();
    all.remove("Gauge").expect("Gauge no catálogo");
    let mut hologram = all["Panel"].as_object().unwrap().clone();
    hologram.insert("depth".into(), json!("int"));
    hologram.insert("on_beam".into(), json!("event:float"));
    all.insert("Hologram".into(), Value::Object(hologram));
    all["$features"]["Hologram"] = json!("holo");
    let button = all["Button"].as_object_mut().unwrap();
    button.remove("hint").expect("Button.hint no catálogo");
    button.insert("sparkle".into(), json!("bool"));
    let other = dir.join("Other/crates/aylis");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("components.json"), classes.to_string()).unwrap();
    let mut project = aylis_project::create(&dir, "Loja").unwrap();
    project.sdk = dir.join("Other").to_string_lossy().replace('\\', "/");
    project.save().unwrap();
    (dir, project)
}

#[test]
fn the_designer_offers_what_the_project_has() {
    let (dir, project) = project("designer");
    let form = project.forms[0].name.clone();
    let mut doc = project_document(&project, &form, None).unwrap();
    let mut run = |name: &str, args: Value| form_tool(&mut doc, Some(&project), name, &args).unwrap();

    let classes = run("list_classes", json!({})).unwrap().to_string();
    assert!(!classes.contains("\"Gauge\"") && classes.contains("\"Hologram\""), "{classes}");
    let button = run("class_info", json!({ "class": "Button", "inherited": true })).unwrap();
    assert!(button["properties"].get("hint").is_none() && button["properties"]["sparkle"] == "bool", "{button}");
    assert_eq!(run("class_info", json!({ "class": "Hologram" })).unwrap()["events"], json!(["on_beam"]));
    assert!(run("add_component", json!({ "class": "Gauge" })).unwrap_err().contains("Gauge"));

    // O que só o Aylis do projeto tem entra pela ferramenta e vai ao arquivo.
    let holo = run("add_component", json!({ "class": "Hologram", "name": "holo" })).unwrap();
    assert_eq!(holo, "holo");
    run("set_property", json!({ "component": "holo", "property": "depth", "value": 3 })).unwrap();
    run("set_property", json!({ "component": "holo", "property": "on_beam", "value": "holo_beam" })).unwrap();
    run("set_property", json!({ "component": "holo", "property": "width", "value": 90 })).unwrap();
    assert!(run("set_property", json!({ "component": "holo", "property": "nada", "value": 3 })).is_err());
    run("add_component", json!({ "class": "Button", "name": "btn" })).unwrap();
    run("set_property", json!({ "component": "btn", "property": "sparkle", "value": true })).unwrap();
    assert!(run("set_property", json!({ "component": "btn", "property": "hint", "value": "x" })).unwrap_err().contains("hint"));
    let layout = run("get_layout", json!({})).unwrap();
    let children = layout["root"]["children"].as_array().unwrap();
    let node = |name: &str| children.iter().find(|c| c["name"] == name).unwrap();
    assert_eq!((&node("holo")["class"], &node("holo")["depth"], &node("holo")["width"]), (&json!("Hologram"), &json!(3), &json!(90)));
    assert_eq!(node("btn")["sparkle"], json!(true));
    assert!(run("list_components", json!({})).unwrap().to_string().contains("holo Hologram"));

    // O mesmo layout volta; um erro de verdade continua recusado; o desfazer não perde nada.
    run("set_layout", json!({ "layout": layout })).unwrap();
    let mut bad = layout.clone();
    bad["root"]["children"].as_array_mut().unwrap().push(json!({ "class": "Butto", "name": "x" }));
    assert!(run("set_layout", json!({ "layout": bad })).unwrap_err().contains("Butto"));
    run("delete_component", json!({ "component": "holo" })).unwrap();
    run("undo", json!({})).unwrap();
    assert_eq!(run("get_layout", json!({})).unwrap(), layout);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_check_and_the_code_follow_the_project() {
    let (dir, project) = project("check");
    let file = project.dir().join(&project.forms[0].file);
    let mut layout: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    layout["root"]["children"] = json!([
        { "class": "Hologram", "name": "holo", "depth": 3, "on_beam": "holo_beam" },
        { "class": "Button", "name": "btn", "sparkle": true, "hint": "x" },
        { "class": "Gauge", "name": "gau" }
    ]);
    std::fs::write(&file, layout.to_string()).unwrap();
    codegen::generate(&project).unwrap();

    let code = std::fs::read_to_string(codegen::form_source(&project, &project.forms[0].name).unwrap()).unwrap();
    assert!(code.contains("fn holo_beam(&mut self, ui: &mut Ui, sender: crate::generated::Hologram, value: f32)") || code.contains("fn holo_beam(&mut self, ui: &mut Ui, sender: crate::generated::Hologram, value: f64)"), "{code}");
    assert!(!bindings::suspicious_classes(&project).iter().any(|m| m.contains("Hologram")));
    let manifest = std::fs::read_to_string(project.code_dir().join("Cargo.toml")).unwrap();
    assert!(manifest.contains("\"holo\""), "a feature da classe nova: {manifest}");
    assert_eq!(codegen::pinned_version_note(&project), None);

    let mut ui = aylis_core::Ui::new();
    aylis_controls::register(&mut ui);
    let errors: Vec<String> = check::project(&project, Some(&mut ui), false).into_iter().filter(|i| i.error).map(|i| format!("{}: {}", i.component, i.message)).collect();
    assert_eq!(errors.len(), 2, "{errors:#?}");
    assert!(errors.iter().any(|e| e.starts_with("btn:") && e.contains("Button.hint")) && errors.iter().any(|e| e.starts_with("gau:") && e.contains("Gauge")), "{errors:#?}");
    std::fs::remove_dir_all(&dir).unwrap();
}
