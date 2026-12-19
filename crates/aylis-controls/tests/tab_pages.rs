//! TabControl sem a barra de abas (`show_tabs = false`): só as páginas, até as bordas,
//! trocadas pelo `tab_index`.

use aylis_controls::{Form, TabControl, TabItem};
use aylis_core::*;

#[test]
fn pages_without_the_tab_bar() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("t", 400.0, 300.0));
    let _ = ui.set_prop(form, "padding", 0i64);
    let tabs = ui.add(TabControl::default(), form);
    ui.control_mut(tabs).unwrap().set_align(Align::Client);
    let a = TabControl::add_tab(&mut ui, tabs, "A");
    let b = TabControl::add_tab(&mut ui, tabs, "B");
    ui.set_prop(tabs, "show_tabs", false).unwrap();
    for t in [a, b] {
        ui.set_prop(t, "padding", 0i64).unwrap();
    }
    ui.layout();
    // A página ocupa o controle inteiro (sem a barra de 38 px).
    assert_eq!(ui.bounds(a).unwrap(), RectF::new(0.0, 0.0, 400.0, 300.0));
    assert!(ui.control(a).unwrap().visible() && !ui.control(b).unwrap().visible());
    // Clicar onde seria a barra não troca a página; o código troca pelo tab_index.
    ui.pointer_down(form, PointerEvent { position: PointF::new(60.0, 10.0), button: PointerButton::Primary, ..Default::default() });
    assert!(ui.control(a).unwrap().visible());
    TabControl::select(&mut ui, tabs, 1);
    assert!(!ui.control(a).unwrap().visible() && ui.control(b).unwrap().visible());
}

/// As teclas das abas: as setas e Home/End só com o foco nas próprias abas (a seta que um
/// controle de dentro não usou não troca a página); o Ctrl+Tab de qualquer controle de dentro; e,
/// sem `show_tabs`, nenhuma tecla troca.
#[test]
fn tab_keys_need_the_focus_on_the_tabs_and_the_tab_bar() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("t", 400.0, 300.0));
    ui.show(form).unwrap();
    let tabs = ui.add(TabControl::default(), form);
    ui.control_mut(tabs).unwrap().set_align(Align::Client);
    let a = TabControl::add_tab(&mut ui, tabs, "A");
    TabControl::add_tab(&mut ui, tabs, "B");
    TabControl::add_tab(&mut ui, tabs, "C");
    let inner = ui.create("Panel", Some(a)).unwrap();
    ui.control_mut(inner).unwrap().set_can_focus(true);
    ui.layout();
    let index = |ui: &Ui| ui.get_prop(tabs, "tab_index").unwrap();
    let press = |ui: &mut Ui, key: Key, ctrl: bool| {
        let modifiers = Modifiers { ctrl, ..Default::default() };
        ui.key_down(form, KeyEvent { key, modifiers, ..Default::default() });
    };
    // O foco num controle de dentro: a seta não é das abas; o Ctrl+Tab é.
    ui.set_focus(inner);
    press(&mut ui, Key::Right, false);
    press(&mut ui, Key::End, false);
    assert_eq!(index(&ui), PropValue::Int(0));
    press(&mut ui, Key::Tab, true);
    assert_eq!(index(&ui), PropValue::Int(1));
    // O foco nas abas: as setas trocam.
    ui.set_focus(tabs);
    press(&mut ui, Key::Right, false);
    assert_eq!(index(&ui), PropValue::Int(2));
    press(&mut ui, Key::Home, false);
    assert_eq!(index(&ui), PropValue::Int(0));
    // Sem a barra, nenhuma tecla troca.
    ui.set_prop(tabs, "show_tabs", false).unwrap();
    press(&mut ui, Key::Right, false);
    press(&mut ui, Key::Tab, true);
    assert_eq!(index(&ui), PropValue::Int(0));
}
