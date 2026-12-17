//! O `on_pointer_down_outside` com as camadas dos controles: a lista de um ComboBox fica no form,
//! por cima de tudo, mas o clique nela é no painel que tem o ComboBox.

use std::cell::Cell;
use std::rc::Rc;

use aylis_controls::{ComboBox, Form, Panel};
use aylis_core::{PointF, PointerEvent, Ui};

#[test]
fn a_click_in_the_list_of_an_inner_combo_is_not_outside() {
    let mut ui = Ui::new();
    let form = ui.add_root(Form::new("F", 400.0, 400.0));
    let panel = ui.add(Panel::new(200.0, 50.0), form);
    let cb = ui.control_mut(panel).unwrap();
    cb.set_position(10.0, 10.0);
    cb.set_size(200.0, 50.0);
    let combo = ui.add(ComboBox::new(&["a", "b", "c"]), panel);
    let cb = ui.control_mut(combo).unwrap();
    cb.set_position(10.0, 10.0);
    cb.set_size(150.0, 30.0);
    let outside = Rc::new(Cell::new(0));
    let seen = outside.clone();
    ui.on(panel, "on_pointer_down_outside", move |_, _, _| seen.set(seen.get() + 1));
    ui.layout();
    let click = |ui: &mut Ui, p: PointF| {
        let e = PointerEvent { position: p, ..Default::default() };
        ui.pointer_down(form, e);
        ui.pointer_up(form, e);
    };

    click(&mut ui, PointF::new(30.0, 35.0));
    ui.layout();
    let list = *ui.open_popups(form).first().expect("a lista aberta");
    let r = ui.absolute_rect(list).unwrap();
    let item = PointF::new(r.x + 20.0, r.bottom() - 12.0);
    assert!(item.y > 60.0, "o item fica fora do painel: {item:?}");
    click(&mut ui, item);
    assert_eq!(outside.get(), 0, "na lista do ComboBox do painel");
    click(&mut ui, PointF::new(300.0, 300.0));
    assert_eq!(outside.get(), 1);
}
