//! As classes que nascem escondidas (o `Popover`) no designer: o `visible` lido é o do
//! construtor, e salvar o form não o muda.

use aylis_core::{PropValue, Ui};
use serde_json::Value;

fn design() -> Ui {
    let mut ui = Ui::new();
    aylis_automation::register_all(&mut ui);
    ui.set_design_mode(true);
    ui
}

fn load(json: &Value) -> Ui {
    let mut ui = design();
    aylis_json::load_value(&mut ui, json, None).unwrap();
    ui
}

fn saved(ui: &Ui) -> Value {
    aylis_json::save_value(ui, ui.roots()[0]).unwrap()
}

#[test]
fn saving_a_form_does_not_change_the_visibility_of_a_popover() {
    let without = serde_json::json!({"aylis": 1, "root": {"class": "Form", "name": "frmA", "children": [{"class": "Popover", "name": "popMenu"}]}});
    let mut explicit = without.clone();
    explicit["root"]["children"][0]["visible"] = false.into();
    let mut open = without.clone();
    open["root"]["children"][0]["visible"] = true.into();
    for (original, visible) in [(&without, false), (&explicit, false), (&open, true)] {
        let mut json = original.clone();
        // Salvar, reabrir e salvar de novo.
        for _ in 0..3 {
            let ui = load(&json);
            let pop = ui.find("popMenu").unwrap();
            assert_eq!(ui.get_prop(pop, "visible").unwrap(), PropValue::Bool(visible), "{original}");
            json = saved(&ui);
            let line = json["root"]["children"][0].get("visible").cloned();
            assert_eq!(line, visible.then(|| Value::Bool(true)), "{original}");
        }
    }
}

/// Escondido, ele aparece no designer quando é o selecionado, como qualquer `visible: false`.
#[test]
fn the_selected_popover_is_shown_in_the_designer() {
    let json = serde_json::json!({"aylis": 1, "root": {"class": "Form", "name": "frmA", "children": [{"class": "Popover", "name": "popMenu"}]}});
    let mut ui = load(&json);
    let pop = ui.find("popMenu").unwrap();
    assert!(!ui.control(pop).unwrap().visible());
    ui.set_design_reveal(&[pop], false);
    assert!(ui.control(pop).unwrap().visible(), "o selecionado aparece");
    ui.set_design_reveal(&[], false);
    assert!(!ui.control(pop).unwrap().visible());
    assert!(saved(&ui)["root"]["children"][0].get("visible").is_none());
}

/// Em qualquer classe, o `visible` de um componente novo é o padrão dela (não vai para o JSON).
#[test]
fn a_new_component_of_any_class_is_saved_without_visible() {
    let mut ui = design();
    let form = ui.create("Form", None).unwrap();
    let mut classes: Vec<String> = ui.registry().iter().map(|c| c.name.to_string()).collect();
    classes.sort();
    for class in classes {
        let Ok(id) = ui.create(&class, Some(form)) else { continue };
        let json = saved(&ui);
        let child = json["root"]["children"].as_array().and_then(|c| c.last()).cloned().unwrap_or_default();
        assert!(child.get("visible").is_none(), "{class}: {child}");
        ui.free(id);
    }
}
