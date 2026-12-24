//! A dica e os eventos por item da legenda do Chart.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::{Chart, ChartClick, Form};
use aylis_core::{Color, ComponentId, EventValue, PointF, PointerEvent, PropValue, Ui};

type Log = Rc<RefCell<Vec<(&'static str, ChartClick)>>>;

fn scene(kind: &str, series: &str) -> (Ui, ComponentId, ComponentId, Log) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("f", 600.0, 400.0));
    let chart = ui.add(Chart::default(), form);
    ui.control_mut(chart).unwrap().set_rect(0.0, 0.0, 600.0, 400.0);
    for (name, value) in [("kind", PropValue::from(kind)), ("animate", false.into()), ("series", series.into()), ("hint", "O gráfico".into())] {
        ui.set_prop(chart, name, value).unwrap();
    }
    ui.set_prop(chart, "labels", PropValue::List(vec!["Norte".into(), "Sul".into()])).unwrap();
    ui.set_prop(chart, "legend_hints", PropValue::List(vec!["Dica 1".into(), String::new()])).unwrap();
    let log = Log::default();
    for (event, name) in [("on_legend_click", "click"), ("on_legend_hover", "hover"), ("on_click", "point")] {
        let log = log.clone();
        ui.on(chart, event, move |_, _, args| log.borrow_mut().push((name, ChartClick::from_args(args).unwrap())));
    }
    draw(&mut ui, form);
    (ui, form, chart, log)
}

fn draw(ui: &mut Ui, form: ComponentId) {
    ui.layout();
    aylis_skia::SkiaRenderer::new().render_rgba(600, 400, 1.0, Color::WHITE, |c| ui.paint(form, c)).unwrap();
}

fn item(ui: &Ui, chart: ComponentId, index: usize) -> PointerEvent {
    let items = ui.get::<Chart>(chart).unwrap().legend_items();
    let r = items.iter().find(|(_, i)| *i == index).unwrap().0;
    PointerEvent { position: PointF::new(r.x + r.width / 2.0, r.y + r.height / 2.0), ..Default::default() }
}

/// A dica aberta depois de o mouse ficar parado.
fn hint(ui: &mut Ui, form: ComponentId) -> Option<String> {
    ui.advance(2.0);
    ui.tick();
    ui.visible_hint(form).map(|(t, _)| t)
}

const TWO: &str = r#"[{"name":"Vendas","values":[10,20]},{"name":"Custos","values":[5,8]}]"#;

#[test]
fn each_item_has_its_hint_and_the_control_keeps_its_own() {
    let (mut ui, form, chart, log) = scene("bar", TWO);
    ui.pointer_move(form, item(&ui, chart, 0));
    assert_eq!(hint(&mut ui, form).as_deref(), Some("Dica 1"));
    ui.pointer_move(form, item(&ui, chart, 1));
    assert_eq!(hint(&mut ui, form).as_deref(), Some("O gráfico"), "o item sem dica mostra a do controle");
    ui.pointer_move(form, item(&ui, chart, 0));
    ui.pointer_leave(form);
    assert_eq!(ui.get_prop(chart, "hint").unwrap(), PropValue::from("O gráfico"), "fora da legenda, a do controle volta");
    let seen: Vec<_> = log.borrow().iter().map(|(n, c)| (*n, c.series, c.index, c.series_name.clone())).collect();
    let hover = |s: i64, name: &str| ("hover", s, -1, name.to_string());
    assert_eq!(seen, [hover(0, "Vendas"), hover(1, "Custos"), hover(0, "Vendas"), hover(-1, "")]);
}

#[test]
fn the_click_tells_the_item_and_still_hides_it_unless_refused() {
    let (mut ui, form, chart, log) = scene("bar", TWO);
    let click = |ui: &mut Ui, e: PointerEvent| {
        ui.pointer_down(form, e);
        ui.pointer_up(form, e);
        draw(ui, form);
    };
    let e = item(&ui, chart, 1);
    click(&mut ui, e);
    let clicks: Vec<_> = log.borrow().iter().filter(|(n, _)| *n != "hover").cloned().collect();
    assert_eq!(clicks, [("click", ChartClick { series: 1, index: -1, series_name: "Custos".into(), ..Default::default() })], "sem o on_click do ponto");
    let hidden = |ui: &Ui| ui.get_prop(chart, "series").unwrap().to_str().unwrap().contains("\"hidden\":true");
    assert!(hidden(&ui), "o clique continua escondendo a série");
    click(&mut ui, e);
    assert!(!hidden(&ui));
    ui.on(chart, "on_legend_click", |ui, _, _| ui.refuse(""));
    click(&mut ui, e);
    assert!(!hidden(&ui), "recusado: fica como está");
}

#[test]
fn in_the_pie_the_item_is_the_label() {
    let (mut ui, form, chart, log) = scene("pie", r#"[{"name":"Vendas","values":[10,20]}]"#);
    let e = item(&ui, chart, 1);
    ui.pointer_down(form, e);
    ui.pointer_up(form, e);
    let clicks: Vec<_> = log.borrow().iter().filter(|(n, _)| *n == "click").map(|(_, c)| c.clone()).collect();
    assert_eq!(clicks, [ChartClick { series: 0, index: 1, series_name: "Vendas".into(), label: "Sul".into(), value: 20.0 }]);
    assert!(ui.get::<Chart>(chart).unwrap().label_hidden(1));
}
