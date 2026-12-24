//! A grade da VirtualList que se ajusta à largura (`min_column_width`), a altura pela proporção
//! (`item_aspect_ratio` e `item_extra_height`), e o `set_part_prop` numa peça da linha.

use aylis_controls::{Form, Label, Panel, VirtualList};
use aylis_core::{Bounds, ComponentId, PointF, PropValue, Ui, WheelEvent};

/// A lista de 300 de altura com o modelo (um painel com um rótulo), sem barra de rolagem.
fn scene(width: f32, count: i64) -> (Ui, ComponentId, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("lista", 1200.0, 400.0));
    let list = ui.add(VirtualList::default(), form);
    ui.control_mut(list).unwrap().set_rect(0.0, 0.0, width, 300.0);
    let template = ui.add(Panel::new(100.0, 50.0), list);
    let label = ui.add(Label::new("modelo"), template);
    ui.set_name(label, "lblNome").unwrap();
    ui.set_prop(list, "item_height", 50.0).unwrap();
    ui.set_prop(list, "scroll_bar", "none").unwrap();
    ui.set_prop(list, "item_count", count).unwrap();
    ui.layout();
    (ui, form, list, label)
}

fn resize(ui: &mut Ui, list: ComponentId, width: f32) {
    ui.control_mut(list).unwrap().set_rect(0.0, 0.0, width, 300.0);
    ui.layout();
}

fn columns(ui: &mut Ui, list: ComponentId) -> i64 {
    ui.invoke(list, "column_count", &[]).unwrap().to_i64().unwrap()
}

fn row(ui: &mut Ui, list: ComponentId, index: usize) -> aylis_core::RectF {
    let item = VirtualList::item(ui, list, index);
    let item = item.unwrap_or_else(|| panic!("o item {index} não está à vista: {:?}", VirtualList::visible(ui, list)));
    ui.bounds(item).unwrap()
}

#[test]
fn without_the_new_properties_nothing_changes() {
    let (mut ui, _, list, _) = scene(640.0, 1000);
    ui.set_prop(list, "columns", 3).unwrap();
    ui.layout();
    assert_eq!(columns(&mut ui, list), 3);
    let r = row(&mut ui, list, 1);
    assert!((r.width - 640.0 / 3.0).abs() < 0.6 && r.height == 50.0, "{r:?}");
}

#[test]
fn the_columns_follow_the_width() {
    let (mut ui, _, list, _) = scene(640.0, 1000);
    ui.set_prop(list, "min_column_width", 150.0).unwrap();
    ui.layout();
    assert_eq!(columns(&mut ui, list), 4);
    let r = row(&mut ui, list, 3);
    assert_eq!((r.x, r.y, r.width, r.height), (480.0, 0.0, 160.0, 50.0), "esticadas para preencher");
    assert_eq!(row(&mut ui, list, 4).y, 50.0, "o quinto na linha de baixo");
    for (width, expected) in [(300.0, 2), (299.0, 1), (80.0, 1), (1200.0, 8)] {
        resize(&mut ui, list, width);
        assert_eq!(columns(&mut ui, list), expected, "{width}");
    }
    // Só o que aparece existe, com a lista grande.
    assert!(VirtualList::visible(&ui, list).len() <= 8 * 8, "{}", VirtualList::visible(&ui, list).len());
    // Desligada, volta ao `columns`.
    ui.set_prop(list, "min_column_width", 0.0).unwrap();
    ui.layout();
    assert_eq!(columns(&mut ui, list), 1);
    assert_eq!(row(&mut ui, list, 1).width, 1200.0);
}

#[test]
fn the_height_follows_the_width_plus_the_footer() {
    let (mut ui, _, list, _) = scene(800.0, 1000);
    ui.set_prop(list, "min_column_width", 200.0).unwrap();
    ui.set_prop(list, "item_aspect_ratio", 2.0).unwrap();
    ui.layout();
    assert_eq!(row(&mut ui, list, 0).height, 100.0, "200 de largura, 2:1");
    ui.set_prop(list, "item_extra_height", 24.0).unwrap();
    ui.layout();
    assert_eq!(row(&mut ui, list, 0).height, 124.0);
    assert_eq!(row(&mut ui, list, 4).y, 124.0);
    resize(&mut ui, list, 1000.0);
    assert_eq!(row(&mut ui, list, 0).height, 124.0, "5 colunas de 200");
    resize(&mut ui, list, 1190.0);
    assert_eq!(row(&mut ui, list, 0).height, 238.0 / 2.0 + 24.0);
}

/// Com margens no modelo, a proporção é a da linha desenhada, não a da célula.
#[test]
fn the_ratio_is_of_the_drawn_row() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("lista", 800.0, 400.0));
    let list = ui.add(VirtualList::default(), form);
    ui.control_mut(list).unwrap().set_rect(0.0, 0.0, 800.0, 300.0);
    let template = ui.add(Panel::new(100.0, 50.0), list);
    ui.set_prop(template, "margins", PropValue::Bounds(Bounds::all(10.0))).unwrap();
    for (name, value) in [("scroll_bar", PropValue::from("none")), ("item_count", 100.into()), ("min_column_width", 200.0.into()), ("item_aspect_ratio", 2.0.into())] {
        ui.set_prop(list, name, value).unwrap();
    }
    ui.layout();
    let r = row(&mut ui, list, 0);
    assert_eq!((r.x, r.y, r.width, r.height), (10.0, 10.0, 180.0, 90.0));
}

/// Mudar de largura não perde o lugar: o item do começo da área continua nela.
#[test]
fn a_resize_keeps_the_item_in_view() {
    let (mut ui, form, list, _) = scene(800.0, 10_000);
    ui.set_prop(list, "min_column_width", 200.0).unwrap();
    ui.set_prop(list, "item_aspect_ratio", 2.0).unwrap();
    ui.layout();
    ui.wheel(form, WheelEvent { position: PointF::new(50.0, 50.0), delta: PointF::new(0.0, -20_000.0), ..Default::default() });
    ui.layout();
    let first = VirtualList::visible(&ui, list)[0];
    assert_eq!(first, 800);
    for width in [600.0, 1150.0, 400.0, 1000.0] {
        resize(&mut ui, list, width);
        let visible = VirtualList::visible(&ui, list);
        assert!(visible.contains(&first), "{width}: {visible:?}");
        let r = row(&mut ui, list, first);
        assert!(r.y > -r.height && r.y <= 1.0, "{width}: {r:?}");
    }
    resize(&mut ui, list, 800.0);
    assert_eq!(VirtualList::visible(&ui, list)[0], first, "de volta à largura, ao mesmo lugar");
}

/// A barra `auto` tira lugar das colunas só quando os itens não cabem sem ela, e a conta não
/// fica trocando de resposta.
#[test]
fn the_bar_only_takes_room_when_it_shows() {
    let (mut ui, _, list, _) = scene(604.0, 6);
    ui.set_prop(list, "scroll_bar", "auto").unwrap();
    ui.set_prop(list, "min_column_width", 200.0).unwrap();
    ui.layout();
    assert_eq!(columns(&mut ui, list), 3, "cabem todos: sem barra");
    ui.set_prop(list, "item_count", 5000).unwrap();
    ui.layout();
    assert_eq!(columns(&mut ui, list), 2, "com a barra não cabem três");
    let before = row(&mut ui, list, 1);
    for _ in 0..3 {
        ui.layout();
    }
    assert_eq!(row(&mut ui, list, 1), before);
    ui.set_prop(list, "item_count", 6).unwrap();
    ui.layout();
    assert_eq!(columns(&mut ui, list), 3);
}

/// Com `auto_size`, a lista fica da altura de todos na largura que tem.
#[test]
fn auto_size_counts_the_fitted_rows() {
    let (mut ui, _, list, _) = scene(640.0, 10);
    ui.set_prop(list, "min_column_width", 150.0).unwrap();
    ui.set_prop(list, "auto_size", true).unwrap();
    ui.layout();
    assert_eq!(ui.bounds(list).unwrap().height, 150.0, "10 itens em 4 colunas: 3 linhas de 50");
}

#[test]
fn a_property_of_a_part_is_set_in_one_step() {
    let (mut ui, _, list, label) = scene(400.0, 1000);
    let text = |ui: &Ui, i: usize| ui.get_prop(VirtualList::part(ui, list, i, label).unwrap(), "text").unwrap();
    assert!(VirtualList::set_part_prop(&mut ui, list, 2, label, "text", "Ana").unwrap());
    assert_eq!(text(&ui, 2), PropValue::from("Ana"));
    assert_eq!(text(&ui, 1), PropValue::from("modelo"), "só aquela linha");
    assert!(!VirtualList::set_part_prop(&mut ui, list, 900, label, "text", "x").unwrap(), "fora da vista");
    assert!(VirtualList::set_part_prop(&mut ui, list, 2, label, "nao_existe", 1).is_err());
    // Pelo nome: o texto vira o tipo da propriedade.
    let mut call = |index: i64, name: &str, value: PropValue| ui.invoke(list, "set_part_prop", &[PropValue::Int(index), PropValue::Component(Some(label)), name.into(), value]);
    assert_eq!(call(3, "visible", "false".into()), Ok(PropValue::Bool(true)));
    assert_eq!(call(3, "opacity", "0.5".into()), Ok(PropValue::Bool(true)));
    assert_eq!(call(3, "text", "12".into()), Ok(PropValue::Bool(true)));
    assert_eq!(call(900, "text", "x".into()), Ok(PropValue::Bool(false)));
    assert!(call(3, "nao_existe", "x".into()).is_err());
    let part = VirtualList::part(&ui, list, 3, label).unwrap();
    assert_eq!(ui.get_prop(part, "visible").unwrap(), PropValue::Bool(false));
    assert_eq!(ui.get_prop(part, "opacity").unwrap().to_f64().unwrap(), 0.5);
    assert_eq!(ui.get_prop(part, "text").unwrap(), PropValue::from("12"));
}
