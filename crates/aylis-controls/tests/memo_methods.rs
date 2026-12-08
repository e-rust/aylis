//! Os métodos do `Memo` pelo nome (o `invoke`: o JSON, o protocolo, a API C e os clientes):
//! o desfazer (`undo`, `redo`, `can_undo`, `can_redo`, `clear_undo`, que antes era só da API
//! Rust), a seleção, as linhas e o localizar.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("x", 600.0, 400.0));
    ui.show(form).unwrap();
    ui.layout();
    (ui, form)
}

fn text_of(ui: &Ui, id: ComponentId) -> String {
    match ui.get_prop(id, "text").unwrap() {
        PropValue::String(s) => s,
        other => panic!("texto: {other:?}"),
    }
}

fn s(text: &str) -> PropValue {
    PropValue::String(text.to_string())
}

#[test]
fn the_memo_lists_the_undo_and_line_methods() {
    let (mut ui, form) = setup();
    let memo = ui.add(Memo::new(""), form);
    let names: Vec<&str> = ui.component(memo).unwrap().methods().iter().map(|m| m.name).collect();
    for m in ["undo", "redo", "can_undo", "can_redo", "clear_undo", "select_all", "select", "add_line", "line_count", "line_text", "find", "replace_all"] {
        assert!(names.contains(&m), "o Memo lista {m}");
    }
    // O CodeEditor é o Memo por dentro: os mesmos métodos.
    let code = ui.add(CodeEditor::default(), form);
    assert_eq!(ui.invoke(code, "can_undo", &[]).unwrap(), PropValue::Bool(false));
}

#[test]
fn undo_redo_and_clear_undo_by_name() {
    let (mut ui, form) = setup();
    let memo = ui.add(Memo::new(""), form);
    let changes = Rc::new(RefCell::new(0));
    let c = changes.clone();
    ui.on(memo, "on_change", move |_, _, _| *c.borrow_mut() += 1);

    ui.invoke(memo, "insert_text", &[s("um")]).unwrap();
    ui.invoke(memo, "insert_text", &[s(" dois")]).unwrap();
    assert_eq!(text_of(&ui, memo), "um dois");
    assert_eq!(ui.invoke(memo, "can_undo", &[]).unwrap(), PropValue::Bool(true));
    assert_eq!(ui.invoke(memo, "can_redo", &[]).unwrap(), PropValue::Bool(false));

    let before = *changes.borrow();
    assert_eq!(ui.invoke(memo, "undo", &[]).unwrap(), PropValue::Bool(true));
    assert_eq!(text_of(&ui, memo), "um");
    assert_eq!(*changes.borrow(), before + 1, "o desfazer avisa o on_change, como o Ctrl+Z");
    assert_eq!(ui.invoke(memo, "can_redo", &[]).unwrap(), PropValue::Bool(true));
    assert_eq!(ui.invoke(memo, "redo", &[]).unwrap(), PropValue::Bool(true));
    assert_eq!(text_of(&ui, memo), "um dois");

    // Depois do `clear_undo`, nada para desfazer nem refazer.
    ui.invoke(memo, "clear_undo", &[]).unwrap();
    assert_eq!(ui.invoke(memo, "can_undo", &[]).unwrap(), PropValue::Bool(false));
    assert_eq!(ui.invoke(memo, "undo", &[]).unwrap(), PropValue::Bool(false));
    assert_eq!(text_of(&ui, memo), "um dois");
}

#[test]
fn selection_lines_and_find_by_name() {
    let (mut ui, form) = setup();
    let memo = ui.add(Memo::new("alfa\nbeta\nalfa"), form);
    assert_eq!(ui.invoke(memo, "line_count", &[]).unwrap(), PropValue::Int(3));
    assert_eq!(ui.invoke(memo, "line_text", &[PropValue::Int(1)]).unwrap(), s("beta"));
    assert_eq!(ui.invoke(memo, "line_text", &[PropValue::Int(9)]).unwrap(), s(""));

    ui.invoke(memo, "select", &[PropValue::Int(5), PropValue::Int(9)]).unwrap();
    assert_eq!(ui.get_prop(memo, "sel_text").unwrap(), s("beta"));
    ui.invoke(memo, "select_all", &[]).unwrap();
    assert_eq!(ui.get_prop(memo, "sel_length").unwrap(), PropValue::Int(14));

    // Do começo, sem diferenciar maiúsculas: a "alfa" da primeira linha.
    ui.invoke(memo, "select", &[PropValue::Int(0), PropValue::Int(0)]).unwrap();
    let found = ui.invoke(memo, "find", &[s("ALFA"), PropValue::Bool(false), PropValue::Bool(true), PropValue::Bool(true)]).unwrap();
    assert_eq!(found, PropValue::Bool(true));
    assert_eq!(ui.get_prop(memo, "sel_start").unwrap(), PropValue::Int(0));
    // Diferenciando maiúsculas, não acha.
    let found = ui.invoke(memo, "find", &[s("ALFA"), PropValue::Bool(true), PropValue::Bool(false), PropValue::Bool(true)]).unwrap();
    assert_eq!(found, PropValue::Bool(false));

    let n = ui.invoke(memo, "replace_all", &[s("alfa"), s("gama"), PropValue::Bool(true), PropValue::Bool(true)]).unwrap();
    assert_eq!(n, PropValue::Int(2));
    assert_eq!(text_of(&ui, memo), "gama\nbeta\ngama");
    // Um passo só do desfazer.
    assert_eq!(ui.invoke(memo, "undo", &[]).unwrap(), PropValue::Bool(true));
    assert_eq!(text_of(&ui, memo), "alfa\nbeta\nalfa");

    ui.invoke(memo, "add_line", &[s("delta")]).unwrap();
    assert_eq!(ui.invoke(memo, "line_text", &[PropValue::Int(3)]).unwrap(), s("delta"));

    // No somente leitura, o `replace_all` não troca e diz 0.
    ui.set_prop(memo, "read_only", PropValue::Bool(true)).unwrap();
    let n = ui.invoke(memo, "replace_all", &[s("beta"), s("x"), PropValue::Bool(true), PropValue::Bool(true)]).unwrap();
    assert_eq!(n, PropValue::Int(0));
}
