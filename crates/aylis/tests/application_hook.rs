//! O gancho do `Application` antes dos forms do início (`open_with`, `bundled_with`): uma
//! classe do app registrada ali já vale para os forms marcados como "criar no início".

use aylis::Application;
use aylis::core::{Component, ControlBase};

/// Uma classe do app, que o Aylis não registra.
#[derive(Default)]
struct Gauge {
    base: ControlBase,
}

impl Component for Gauge {
    fn class_name(&self) -> &'static str {
        "Gauge"
    }
    fn control(&self) -> Option<&ControlBase> {
        Some(&self.base)
    }
    fn control_mut(&mut self) -> Option<&mut ControlBase> {
        Some(&mut self.base)
    }
}

/// Um projeto com um form criado no início que usa o `Gauge`.
fn project(name: &str) -> std::path::PathBuf {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(dir.join("forms")).unwrap();
    std::fs::write(
        dir.join("Teste.aylisproj"),
        r#"{"aylis_project": 1, "name": "Teste", "main_form": "frmPrincipal",
            "forms": [{"name": "frmPrincipal", "file": "forms/principal.json", "auto_create": true}]}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("forms/principal.json"),
        r#"{"aylis": 1, "root": {"class": "Form", "name": "frmPrincipal", "width": 300, "height": 200, "children": [
            {"class": "Gauge", "name": "gauNivel", "left": 10, "top": 10, "width": 100, "height": 20}
        ]}}"#,
    )
    .unwrap();
    dir.join("Teste.aylisproj")
}

#[test]
fn a_class_registered_before_the_forms_is_used_by_the_auto_created_form() {
    let path = project("application_hook_with");
    let app = Application::open_with(&path, |ui| ui.register_class::<Gauge>("Teste")).unwrap();
    let gauge = app.ui.find_in(app.main_form, "gauNivel").expect("o form do início tem o componente da classe do app");
    assert!(app.ui.get::<Gauge>(gauge).is_some());
}

#[test]
fn without_the_hook_the_class_is_unknown_when_the_forms_are_created() {
    let path = project("application_hook_without");
    let created = Application::open(&path).map(|app| app.ui.find_in(app.main_form, "gauNivel").and_then(|id| app.ui.get::<Gauge>(id).map(|_| ())));
    assert!(!matches!(created, Ok(Some(()))), "sem o gancho, a classe só existe depois dos forms do início");
}
