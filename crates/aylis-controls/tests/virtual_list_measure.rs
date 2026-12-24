//! O `measure_items` com linhas que encolhem na medida: as que aparecem por causa disso são
//! medidas com o conteúdo delas (o `on_bind` já entregue), e não com o do item anterior.

use aylis_controls::{Form, Panel, VirtualList};
use aylis_core::*;

fn tall(i: usize) -> f64 {
    if i % 3 == 0 { 20.0 } else { 30.0 + (i % 7) as f64 * 25.0 }
}

fn list() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("frm", 400.0, 400.0));
    let list = ui.add(VirtualList::default(), form);
    ui.control_mut(list).unwrap().set_rect(0.0, 0.0, 300.0, 300.0);
    let template = ui.add(Panel::new(300.0, 100.0), list);
    ui.set_prop(template, "auto_size", true).unwrap();
    ui.set_prop(template, "padding", Bounds::all(0.0)).unwrap();
    let inner = ui.add(Panel::new(300.0, 100.0), template);
    ui.set_name(inner, "pnlCaixa").unwrap();
    ui.set_prop(inner, "align", "top").unwrap();
    ui.set_prop(list, "item_height", 100.0).unwrap();
    ui.set_prop(list, "measure_items", true).unwrap();
    ui.on(list, "on_bind", |ui, list, args| {
        let EventArgs::Value(PropValue::Int(i)) = args else { return };
        let inner = VirtualList::part_named(ui, list, *i as usize, "pnlCaixa").unwrap();
        ui.set_prop(inner, "height", tall(*i as usize)).unwrap();
    });
    ui.set_prop(list, "item_count", 40i64).unwrap();
    (ui, list)
}

fn frame(ui: &mut Ui) {
    ui.process_events();
    ui.update_layout();
    ui.tick();
}

/// Os itens com linha e com a altura errada: (item, altura na lista, altura do conteúdo).
fn wrong(ui: &Ui, list: ComponentId) -> Vec<(usize, f32, f32)> {
    (0..40)
        .filter(|&i| VirtualList::part_named(ui, list, i, "pnlCaixa").is_some())
        .filter_map(|i| {
            let (_, size) = VirtualList::item_span(ui, list, i)?;
            ((size - tall(i) as f32).abs() > 0.5).then_some((i, size, tall(i) as f32))
        })
        .collect()
}

#[test]
fn rows_that_appear_during_the_measure_get_their_own_height() {
    let (mut ui, list) = list();
    for _ in 0..10 {
        frame(&mut ui);
    }
    assert_eq!(wrong(&ui, list), []);
    // Rolando, a cada passo: nenhuma fica com a altura da linha que foi reaproveitada.
    for step in (0..40).chain((0..40).rev()) {
        ui.invoke(list, "scroll_to", &[PropValue::Int(step), PropValue::Bool(step % 2 == 0)]).unwrap();
        for _ in 0..40 {
            ui.set_time(ui.time() + 0.016);
            frame(&mut ui);
        }
        assert_eq!(wrong(&ui, list), [], "passo {step}");
    }
}

/// Tudo no mesmo quadro: as linhas novas não aparecem uma vez com a estimativa.
#[test]
fn the_first_frame_is_already_measured() {
    let (mut ui, list) = list();
    frame(&mut ui);
    frame(&mut ui);
    assert_eq!(wrong(&ui, list), []);
}
