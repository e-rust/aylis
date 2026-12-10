//! O form usado só pelo teclado (quem não usa mouse e quem usa leitor de tela): o Tab passa por
//! todos os controles na ordem e o Shift+Tab volta; o Espaço marca a caixa e o rádio; as setas
//! mudam o rádio do grupo, a lista, a caixa de opções e o controle deslizante; o Enter e o
//! Espaço clicam no botão.

use std::cell::Cell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

fn key(key: Key) -> KeyEvent {
    KeyEvent { key, ..Default::default() }
}

fn press(ui: &mut Ui, form: ComponentId, k: Key) {
    ui.key_down(form, key(k));
    ui.key_up(form, key(k));
}

fn shift_tab(ui: &mut Ui, form: ComponentId) {
    let e = KeyEvent { key: Key::Tab, modifiers: Modifiers { shift: true, ..Default::default() }, ..Default::default() };
    ui.key_down(form, e.clone());
    ui.key_up(form, e);
}

fn int(ui: &Ui, id: ComponentId, prop: &str) -> i64 {
    match ui.get_prop(id, prop) {
        Ok(PropValue::Int(v)) => v,
        other => panic!("{prop}: {other:?}"),
    }
}

fn bool_of(ui: &Ui, id: ComponentId, prop: &str) -> bool {
    ui.get_prop(id, prop) == Ok(PropValue::Bool(true))
}

#[test]
fn a_form_works_with_the_keyboard_alone() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("Cadastro", 600.0, 500.0));
    let mut y = 10.0;
    let mut place = |ui: &mut Ui, id: ComponentId, h: f32| {
        ui.control_mut(id).unwrap().set_rect(10.0, y, 260.0, h);
        y += h + 8.0;
        id
    };
    let edit = ui.add(Edit::new(""), form);
    place(&mut ui, edit, 28.0);
    let check = ui.add(CheckBox::new("Aceito os termos"), form);
    place(&mut ui, check, 24.0);
    let radio_a = ui.add(RadioButton::new("Pessoa física"), form);
    place(&mut ui, radio_a, 24.0);
    let radio_b = ui.add(RadioButton::new("Pessoa jurídica"), form);
    place(&mut ui, radio_b, 24.0);
    let combo = ui.add(ComboBox::new(&["Azul", "Verde", "Vermelho"]), form);
    place(&mut ui, combo, 28.0);
    let list = ui.add(ListBox::new(&["Um", "Dois", "Três"]), form);
    place(&mut ui, list, 80.0);
    let track = ui.add(TrackBar::new(5.0, 0.0, 10.0), form);
    place(&mut ui, track, 28.0);
    let button = ui.add(Button::new("Salvar"), form);
    place(&mut ui, button, 32.0);
    let clicks = Rc::new(Cell::new(0));
    let c = clicks.clone();
    ui.on(button, "on_click", move |_, _, _| c.set(c.get() + 1));
    ui.layout();

    // O Tab passa por todos, na ordem; o grupo de rádios é uma parada só (pelo marcado ou, sem
    // nenhum, pelo primeiro), como no Windows e nos navegadores.
    ui.set_focus(edit);
    let mut order = vec![ui.focused(form)];
    for _ in 0..6 {
        press(&mut ui, form, Key::Tab);
        order.push(ui.focused(form));
    }
    let expected: Vec<_> = [edit, check, radio_a, combo, list, track, button].into_iter().map(Some).collect();
    assert_eq!(order, expected, "a ordem do Tab");
    // E o Shift+Tab volta.
    shift_tab(&mut ui, form);
    assert_eq!(ui.focused(form), Some(track));

    // O campo de texto recebe o que se digita.
    ui.set_focus(edit);
    ui.text_input(form, "Ana");
    assert_eq!(ui.get_prop(edit, "text"), Ok(PropValue::String("Ana".into())));

    // O Espaço marca e desmarca a caixa.
    ui.set_focus(check);
    press(&mut ui, form, Key::Space);
    assert!(bool_of(&ui, check, "checked"), "o Espaço marca");
    press(&mut ui, form, Key::Space);
    assert!(!bool_of(&ui, check, "checked"), "e desmarca");

    // O Espaço marca o rádio, e a seta passa ao outro do grupo.
    ui.set_focus(radio_a);
    press(&mut ui, form, Key::Space);
    assert!(bool_of(&ui, radio_a, "checked"));
    press(&mut ui, form, Key::Down);
    assert!(bool_of(&ui, radio_b, "checked") && !bool_of(&ui, radio_a, "checked"), "a seta muda o rádio do grupo");
    assert_eq!(ui.focused(form), Some(radio_b), "o foco vai junto");

    // As setas na caixa de opções, na lista e no controle deslizante.
    ui.set_focus(combo);
    press(&mut ui, form, Key::Down);
    let first = int(&ui, combo, "item_index");
    press(&mut ui, form, Key::Down);
    assert_eq!(int(&ui, combo, "item_index"), first + 1, "a seta muda a opção");
    ui.set_focus(list);
    press(&mut ui, form, Key::Down);
    let first = int(&ui, list, "item_index");
    press(&mut ui, form, Key::Down);
    assert_eq!(int(&ui, list, "item_index"), first + 1, "a seta muda o item da lista");
    ui.set_focus(track);
    press(&mut ui, form, Key::Right);
    assert!(matches!(ui.get_prop(track, "value"), Ok(PropValue::Float(v)) if v > 5.0), "a seta move o deslizante");

    // O Enter e o Espaço clicam no botão.
    ui.set_focus(button);
    press(&mut ui, form, Key::Enter);
    assert_eq!(clicks.get(), 1, "o Enter clica");
    press(&mut ui, form, Key::Space);
    assert_eq!(clicks.get(), 2, "o Espaço clica");
}
