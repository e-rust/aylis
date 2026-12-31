//! O gráfico para o leitor de tela (o ponto destacado), o Shift+arrasto que anda no eixo com o
//! `select_range` ligado e o índice de referências do `ChartSync`.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls_charts::{Chart, ChartKind, ChartSync, Series};
use aylis_core::pages::RecordingCanvas;
use aylis_core::*;

fn chart(ui: &mut Ui, kind: ChartKind) -> ComponentId {
    let c = ui.add_root(Chart::new(kind));
    ui.control_mut(c).unwrap().set_rect(0.0, 0.0, 600.0, 400.0);
    ui.set_prop(c, "animate", false).unwrap();
    let labels = ["Jan", "Fev", "Mar"].map(String::from).to_vec();
    ui.get_mut::<Chart>(c).unwrap().set_data(labels, vec![Series::new("Vendas", vec![10.0, 20.0, 30.0]), Series::new("Custos", vec![5.0, f64::NAN, 9.0])]);
    ui.layout();
    ui.paint(c, &mut RecordingCanvas::new(None));
    c
}

fn names(ui: &Ui, c: ComponentId) -> Vec<String> {
    ui.access_items(c).into_iter().map(|i| i.name).collect()
}

#[test]
fn the_reader_gets_the_lit_point() {
    let mut ui = Ui::new();
    let c = chart(&mut ui, ChartKind::Bar);
    assert!(names(&ui, c).is_empty(), "sem ponto destacado, nada a ler");
    ui.set_focus(c);
    ui.key_down(c, KeyEvent { key: Key::Right, ..Default::default() });
    assert_eq!(names(&ui, c), ["Vendas, Jan: 10", "Custos, Jan: 5"]);
    ui.key_down(c, KeyEvent { key: Key::Right, ..Default::default() });
    assert_eq!(names(&ui, c), ["Vendas, Fev: 20"], "o que falta não é lido");
    let item = &ui.access_items(c)[0];
    assert!(item.selected && item.rect.is_some_and(|r| r.width > 50.0 && r.height > 50.0), "{item:?}");
    ui.get_mut::<Chart>(c).unwrap().set_series_visible(0, false);
    ui.set_prop(c, "highlight_index", 2).unwrap();
    assert_eq!(names(&ui, c), ["Custos, Mar: 9"], "a série escondida não é lida");
    // A pizza mostra só a primeira série.
    let p = chart(&mut ui, ChartKind::Pie);
    ui.set_prop(p, "highlight_index", 1).unwrap();
    assert_eq!(names(&ui, p), ["Vendas, Fev: 20"]);
}

fn drag(ui: &mut Ui, c: ComponentId, from: f32, to: f32, shift: bool) {
    let at = |x: f32| PointerEvent {
        position: PointF::new(x, 200.0),
        button: PointerButton::Primary,
        click_count: 1,
        modifiers: Modifiers { shift, ..Default::default() },
        ..Default::default()
    };
    ui.pointer_down(c, at(from));
    ui.pointer_move(c, at(to));
    ui.pointer_up(c, at(to));
    ui.paint(c, &mut RecordingCanvas::new(None));
}

#[test]
fn shift_drag_walks_the_axis_with_select_range() {
    let mut ui = Ui::new();
    let c = chart(&mut ui, ChartKind::Line);
    ui.set_prop(c, "zoom", true).unwrap();
    ui.set_prop(c, "select_range", true).unwrap();
    drag(&mut ui, c, 200.0, 400.0, false);
    let (a, b) = ui.get::<Chart>(c).unwrap().zoom_window();
    assert!(b - a < 0.6, "o arrasto aproxima na faixa: {a} a {b}");
    drag(&mut ui, c, 400.0, 300.0, true);
    let (a2, b2) = ui.get::<Chart>(c).unwrap().zoom_window();
    assert!(a2 > a && ((b2 - a2) - (b - a)).abs() < 1e-9, "com Shift, a mesma largura anda: {a2} a {b2}");
}

/// O índice montado no meio do evento de um gráfico (que está fora do `Ui` nessa hora) fica
/// completo quando o evento termina, também em release, onde não há a conferência do debug.
#[test]
fn the_index_built_during_an_event_is_complete_after_it() {
    let mut ui = Ui::new();
    let sync = ui.add_root(ChartSync::new());
    let charts: Vec<ComponentId> = (0..3).map(|_| chart(&mut ui, ChartKind::Line)).collect();
    for &c in &charts {
        ui.set_prop(c, "sync", PropValue::Component(Some(sync))).unwrap();
        ui.paint(c, &mut RecordingCanvas::new(None));
    }
    // A primeira pergunta ao índice é no meio do evento do primeiro gráfico.
    let inside: Rc<RefCell<Vec<usize>>> = Rc::default();
    let seen = inside.clone();
    ui.on(charts[0], "on_hover", move |ui, _, _| seen.borrow_mut().push(ChartSync::charts(ui, sync).len()));
    ui.pointer_move(charts[0], PointerEvent { position: PointF::new(300.0, 200.0), ..Default::default() });
    assert!(!inside.borrow().is_empty());
    assert_eq!(ChartSync::charts(&ui, sync), charts, "depois do evento, os três");
    // E o cursor de outro gráfico chega ao primeiro.
    ui.pointer_move(charts[1], PointerEvent { position: PointF::new(150.0, 200.0), ..Default::default() });
    assert_eq!(ui.get::<ChartSync>(sync).unwrap().cursor(), Some("Jan"));
    assert_eq!(ChartSync::charts(&ui, sync), charts);
}
