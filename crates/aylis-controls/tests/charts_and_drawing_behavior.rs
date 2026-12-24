//! O comportamento dos gráficos, do BI, do Trader, do mapa, do NodeGraph, do PaintCanvas, do
//! fio, das animações e do Path: cada teste fixa uma correção (falhava antes dela).

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::bi::{ChoroplethMap, PivotTable, Slicer};
use aylis_controls::trader::{CandleChart, TickerTape, TimeAndSales, Watchlist};
use aylis_controls::*;
use aylis_core::*;

/// Canvas que grava os textos com o retângulo.
#[derive(Default)]
struct Texts(Vec<(String, RectF)>);

impl Canvas for Texts {
    fn save(&mut self) {}
    fn restore(&mut self) {}
    fn translate(&mut self, _: f32, _: f32) {}
    fn scale(&mut self, _: f32, _: f32) {}
    fn rotate(&mut self, _: f32) {}
    fn clip_rect(&mut self, _: RectF) {}
    fn save_layer(&mut self, _: f32) {}
    fn fill_rect(&mut self, _: RectF, _: f32, _: &Brush) {}
    fn stroke_rect(&mut self, _: RectF, _: f32, _: &Stroke) {}
    fn fill_ellipse(&mut self, _: RectF, _: &Brush) {}
    fn stroke_ellipse(&mut self, _: RectF, _: &Stroke) {}
    fn draw_line(&mut self, _: PointF, _: PointF, _: &Stroke) {}
    fn draw_text(&mut self, text: &str, rect: RectF, _: &TextStyle) {
        self.0.push((text.to_string(), rect));
    }
    fn measure_text(&mut self, text: &str, _: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * 7.0, 16.0)
    }
    fn fill_path(&mut self, _: &Path, _: &Brush) {}
    fn stroke_path(&mut self, _: &Path, _: &Stroke) {}
    fn draw_image(&mut self, _: &Image, _: RectF, _: RectF, _: f32) {}
}

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let f = ui.add_root(Form::new("teste", 800.0, 600.0));
    (ui, f)
}

fn place(ui: &mut Ui, id: ComponentId, x: f32, y: f32, w: f32, h: f32) {
    ui.control_mut(id).unwrap().set_rect(x, y, w, h);
}

fn paint(ui: &mut Ui, f: ComponentId) -> Vec<(String, RectF)> {
    let mut c = Texts::default();
    ui.layout();
    ui.paint(f, &mut c);
    c.0
}

fn at(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), ..Default::default() }
}

fn click(ui: &mut Ui, f: ComponentId, x: f32, y: f32) {
    ui.pointer_move(f, at(x, y));
    ui.pointer_down(f, at(x, y));
    ui.pointer_up(f, at(x, y));
}

fn key(ui: &mut Ui, f: ComponentId, key: Key) {
    ui.key_down(f, KeyEvent { key, ..Default::default() });
}

fn ctrl_key(ui: &mut Ui, f: ComponentId, key: Key) {
    ui.key_down(f, KeyEvent { key, modifiers: Modifiers { ctrl: true, ..Default::default() }, ..Default::default() });
}

fn log(ui: &mut Ui, id: ComponentId, event: &str) -> Rc<RefCell<Vec<String>>> {
    let l = Rc::new(RefCell::new(Vec::new()));
    let c = l.clone();
    ui.on(id, event, move |_, _, args| {
        c.borrow_mut().push(match args {
            EventArgs::Text(t) => t.clone(),
            EventArgs::Value(v) => format!("{v:?}"),
            other => format!("{other:?}"),
        })
    });
    l
}

fn chart(ui: &mut Ui, f: ComponentId, kind: &str) -> ComponentId {
    let c = ui.add(Chart::default(), f);
    place(ui, c, 0.0, 0.0, 600.0, 400.0);
    ui.set_prop(c, "kind", PropValue::Enum(kind.into())).unwrap();
    ui.set_prop(c, "animate", false).unwrap();
    c
}

// ===========================================================================
// Chart

#[test]
fn chart_log_scale_without_positive_values_paints() {
    let (mut ui, f) = setup();
    let c = chart(&mut ui, f, "line");
    ui.set_prop(c, "labels", ["A", "B", "C"]).unwrap();
    ui.set_prop(c, "log_scale", true).unwrap();
    for values in ["[0,0,0]", "[-1,-2,-3]"] {
        ui.set_prop(c, "series", format!(r#"[{{"name":"S","values":{values}}}]"#)).unwrap();
        // Antes o laço das marcas não terminava e a memória crescia até o processo abortar.
        let _ = paint(&mut ui, f);
    }
}

#[test]
fn chart_legend_click_does_not_fire_on_click() {
    let (mut ui, f) = setup();
    let c = chart(&mut ui, f, "bar");
    let clicks = log(&mut ui, c, "on_click");
    let texts = paint(&mut ui, f);
    let (_, r) = texts.iter().find(|(t, _)| t == "Custos").cloned().expect("a legenda");
    click(&mut ui, f, r.x + 4.0, r.y + 8.0);
    assert!(ui.get::<Chart>(c).unwrap().data()[1].hidden, "a legenda esconde a série");
    assert!(clicks.borrow().is_empty(), "{:?}", clicks.borrow());
}

#[test]
fn chart_legend_wraps_inside_the_chart() {
    let (mut ui, f) = setup();
    let c = chart(&mut ui, f, "line");
    let series: Vec<String> = (0..30).map(|i| format!(r#"{{"name":"Série número {i}","values":[1,2,3]}}"#)).collect();
    ui.set_prop(c, "labels", ["a", "b", "c"]).unwrap();
    ui.set_prop(c, "series", format!("[{}]", series.join(","))).unwrap();
    for pos in ["top_right", "top", "bottom", "top_left"] {
        ui.set_prop(c, "legend_position", PropValue::Enum(pos.into())).unwrap();
        let texts = paint(&mut ui, f);
        let legend: Vec<&(String, RectF)> = texts.iter().filter(|(t, _)| t.starts_with("Série número")).collect();
        assert!(!legend.is_empty());
        assert!(legend.iter().all(|(_, r)| r.x >= 0.0 && r.right() <= 600.0), "legenda {pos} fora do gráfico");
    }
}

#[test]
fn chart_heatmap_tooltip_uses_its_own_value_format() {
    let (mut ui, f) = setup();
    let other = chart(&mut ui, f, "bar");
    ui.set_prop(other, "value_format", PropValue::Enum("percent".into())).unwrap();
    place(&mut ui, other, 0.0, 420.0, 300.0, 150.0);
    let c = chart(&mut ui, f, "heatmap");
    ui.set_prop(c, "labels", ["a", "b"]).unwrap();
    ui.set_prop(c, "series", r#"[{"name":"S","values":[12345,2]}]"#).unwrap();
    ui.set_prop(c, "value_format", PropValue::Enum("full".into())).unwrap();
    let _ = paint(&mut ui, f);
    ui.pointer_move(f, at(100.0, 150.0));
    let texts = paint(&mut ui, f);
    let tip: Vec<&String> = texts.iter().map(|(t, _)| t).filter(|t| t.starts_with("S:")).collect();
    assert!(!tip.is_empty());
    assert!(tip.iter().all(|t| !t.ends_with('%')), "{tip:?}");
}

#[test]
fn chart_keyboard_moves_the_highlight_and_escape_cancels_the_range() {
    let (mut ui, f) = setup();
    let c = chart(&mut ui, f, "bar");
    let hover = log(&mut ui, c, "on_hover");
    let clicks = log(&mut ui, c, "on_click");
    let _ = paint(&mut ui, f);
    assert!(ui.set_focus(c), "o Chart recebe o foco");
    key(&mut ui, f, Key::Right);
    key(&mut ui, f, Key::Right);
    key(&mut ui, f, Key::Enter);
    assert_eq!(*hover.borrow(), vec!["Int(0)".to_string(), "Int(1)".to_string()]);
    assert_eq!(clicks.borrow().len(), 1);
    assert!(clicks.borrow()[0].contains(r#""index":1"#), "{:?}", clicks.borrow());

    ui.set_prop(c, "select_range", true).unwrap();
    let _ = paint(&mut ui, f);
    let before = ui.get::<Chart>(c).unwrap().zoom_window();
    ui.pointer_move(f, at(100.0, 200.0));
    ui.pointer_down(f, at(100.0, 200.0));
    ui.pointer_move(f, at(400.0, 200.0));
    key(&mut ui, f, Key::Escape);
    ui.pointer_up(f, at(400.0, 200.0));
    assert_eq!(ui.get::<Chart>(c).unwrap().zoom_window(), before, "o Esc desiste da faixa");
    assert_eq!(clicks.borrow().len(), 1, "nem clica: {:?}", clicks.borrow());
}

#[test]
fn chart_wheel_zooms_down_to_a_few_points() {
    let (mut ui, f) = setup();
    let c = chart(&mut ui, f, "line");
    ui.set_prop(c, "zoom", true).unwrap();
    let n = 100_000usize;
    ui.get_mut::<Chart>(c).unwrap().set_data((0..n).map(|i| i.to_string()).collect(), vec![Series::new("S", (0..n).map(|i| i as f64).collect())]);
    let _ = paint(&mut ui, f);
    for _ in 0..80 {
        ui.wheel(f, WheelEvent { position: PointF::new(300.0, 200.0), delta: PointF::new(0.0, 120.0), ..Default::default() });
    }
    let (a, b) = ui.get::<Chart>(c).unwrap().zoom_window();
    let points = (b - a) * n as f64;
    assert!(points <= 20.0, "a roda parou em {points} pontos à vista");
}

// ===========================================================================
// PivotTable, Slicer, ChoroplethMap

#[test]
fn pivot_table_reads_numbers_in_the_brazilian_format() {
    let r = PivotTable::compute("r;c;v\nSul;A;1.200\nSul;A;1.234,56\nSul;A;2,5", "r", "c", "v", Default::default());
    assert!((r.total - 2437.06).abs() < 1e-6, "{}", r.total);
    let en = PivotTable::compute("r;c;v\nSul;A;1,234.5\nSul;A;2.5", "r", "c", "v", Default::default());
    assert!((en.total - 1237.0).abs() < 1e-6, "{}", en.total);
}

fn pivot(ui: &mut Ui, f: ComponentId) -> ComponentId {
    let p = ui.add(PivotTable::default(), f);
    place(ui, p, 0.0, 0.0, 520.0, 260.0);
    let _ = paint(ui, f);
    p
}

#[test]
fn pivot_table_tap_without_hover_clicks_the_cell() {
    let (mut ui, f) = setup();
    let p = pivot(&mut ui, f);
    let cells = log(&mut ui, p, "on_cell_click");
    let touch = |x, y| PointerEvent { kind: PointerKind::Touch, ..at(x, y) };
    ui.pointer_down(f, touch(200.0, 45.0));
    ui.pointer_up(f, touch(200.0, 45.0));
    assert_eq!(cells.borrow().len(), 1, "o toque numa célula dispara o evento");
}

#[test]
fn pivot_table_press_and_release_on_different_cells_is_no_click() {
    let (mut ui, f) = setup();
    let p = pivot(&mut ui, f);
    let cells = log(&mut ui, p, "on_cell_click");
    ui.pointer_move(f, at(200.0, 45.0));
    ui.pointer_down(f, at(200.0, 45.0));
    ui.pointer_move(f, at(200.0, 100.0));
    ui.pointer_up(f, at(200.0, 100.0));
    assert!(cells.borrow().is_empty(), "{:?}", cells.borrow());
}

#[test]
fn pivot_table_scrolls_the_columns_that_do_not_fit() {
    let (mut ui, f) = setup();
    let p = ui.add(PivotTable::default(), f);
    place(&mut ui, p, 0.0, 0.0, 400.0, 200.0);
    let mut data = String::from("regiao;produto;valor");
    for i in 0..30 {
        data.push_str(&format!("\nSul;Coluna{i:02};1"));
    }
    ui.set_prop(p, "data", data).unwrap();
    let texts = paint(&mut ui, f);
    let start = texts.iter().find(|(t, _)| t == "Coluna29").map(|(_, r)| r.x);
    assert!(start.is_none_or(|x| x >= 400.0), "a última coluna começa fora: {start:?}");
    ui.wheel(f, WheelEvent { position: PointF::new(200.0, 100.0), delta: PointF::new(-5000.0, 0.0), ..Default::default() });
    let texts = paint(&mut ui, f);
    let last = texts.iter().find(|(t, _)| t == "Coluna29").map(|(_, r)| *r);
    assert!(last.is_some_and(|r| r.x >= 0.0 && r.x < 400.0), "a roda de lado traz a última coluna: {last:?}");
    // O teclado também anda pelas células.
    assert!(ui.set_focus(p));
    let cells = log(&mut ui, p, "on_cell_click");
    key(&mut ui, f, Key::Down);
    key(&mut ui, f, Key::Enter);
    assert_eq!(cells.borrow().len(), 1);
}

#[test]
fn slicer_ignores_case_and_survives_items_changed_after_paint() {
    let (mut ui, f) = setup();
    let s = ui.add(Slicer::default(), f);
    place(&mut ui, s, 0.0, 0.0, 300.0, 120.0);
    ui.set_prop(s, "selected", ["sul"]).unwrap();
    let texts = paint(&mut ui, f);
    let (_, r) = texts.iter().find(|(t, _)| t == "Sul").cloned().unwrap();
    click(&mut ui, f, r.x + r.width / 2.0, r.y + r.height / 2.0);
    assert_eq!(ui.get_prop(s, "selected").unwrap(), PropValue::List(Vec::new()), "clicar em Sul desmarca o sul");
    ui.set_prop(s, "items", ["Só um"]).unwrap();
    click(&mut ui, f, r.x + r.width / 2.0, r.y + r.height / 2.0);
    // Com o foco, as setas e o Espaço marcam.
    let _ = paint(&mut ui, f);
    assert!(ui.set_focus(s));
    key(&mut ui, f, Key::Space);
    assert_eq!(ui.get_prop(s, "selected").unwrap(), PropValue::from(["Só um"]));
}

#[test]
fn choropleth_rereads_a_geojson_of_the_same_length() {
    let (mut ui, f) = setup();
    let m = ui.add(ChoroplethMap::default(), f);
    place(&mut ui, m, 0.0, 0.0, 400.0, 300.0);
    let geo = |name: &str| format!(r#"{{"type":"FeatureCollection","features":[{{"type":"Feature","properties":{{"name":"{name}"}},"geometry":{{"type":"Polygon","coordinates":[[[0,0],[10,0],[10,10],[0,10],[0,0]]]}}}}]}}"#);
    ui.set_prop(m, "geojson", geo("AAAA")).unwrap();
    let _ = paint(&mut ui, f);
    ui.set_prop(m, "geojson", geo("BBBB")).unwrap();
    let _ = paint(&mut ui, f);
    ui.pointer_move(f, at(200.0, 150.0));
    assert_eq!(ui.get::<ChoroplethMap>(m).unwrap().hovered_region().as_deref(), Some("BBBB"));
}

// ===========================================================================
// Trader

#[test]
fn trader_data_enters_by_name() {
    let (mut ui, f) = setup();
    let c = ui.add(CandleChart::default(), f);
    ui.set_prop(c, "data", "").unwrap();
    assert!(ui.get::<CandleChart>(c).unwrap().candles().is_empty(), "data vazio limpa");
    ui.invoke(c, "push", &["01/01".into(), 30.0.into(), 31.0.into(), 29.0.into(), 30.5.into(), 1000.0.into()]).unwrap();
    let data = ui.get_prop(c, "data").unwrap();
    assert!(matches!(&data, PropValue::String(s) if s.contains("30.5")), "o data reflete o push: {data:?}");
    ui.set_prop(c, "drawings", r#"[{"kind":"trend","from_index":1,"from_price":2,"to_index":3,"to_price":4}]"#).unwrap();
    assert_eq!(ui.get::<CandleChart>(c).unwrap().drawings.len(), 1);
    ui.invoke(c, "clear_drawings", &[]).unwrap();
    assert!(ui.get::<CandleChart>(c).unwrap().drawings.is_empty());

    let w = ui.add(Watchlist::default(), f);
    ui.invoke(w, "update", &["NOVO3".into(), 10.0.into(), 1.5.into()]).unwrap();
    assert!(ui.get::<Watchlist>(w).unwrap().quotes().iter().any(|q| q.symbol == "NOVO3" && q.last == 10.0));
    assert!(matches!(ui.get_prop(w, "symbols").unwrap(), PropValue::String(s) if s.ends_with("NOVO3")), "o ativo novo entra no symbols");

    let t = ui.add(TimeAndSales::default(), f);
    ui.invoke(t, "add", &["10:00:01".into(), 30.2.into(), 500.0.into(), true.into()]).unwrap();
    assert_eq!(ui.get::<TimeAndSales>(t).unwrap().trades().count(), 1);
    ui.invoke(t, "clear", &[]).unwrap();
    assert_eq!(ui.get::<TimeAndSales>(t).unwrap().trades().count(), 0);
}

#[test]
fn watchlist_scrolls_and_follows_the_keyboard() {
    let (mut ui, f) = setup();
    let w = ui.add(Watchlist::default(), f);
    place(&mut ui, w, 0.0, 0.0, 300.0, 200.0);
    let symbols: Vec<String> = (0..100).map(|i| format!("ATV{i:02}")).collect();
    ui.set_prop(w, "symbols", symbols.join(";")).unwrap();
    let selected = log(&mut ui, w, "on_select");
    let _ = paint(&mut ui, f);
    assert!(ui.set_focus(w));
    key(&mut ui, f, Key::End);
    let texts = paint(&mut ui, f);
    assert_eq!(selected.borrow().last().map(String::as_str), Some("ATV99"));
    assert!(texts.iter().any(|(t, r)| t == "ATV99" && r.bottom() <= 200.0), "a lista rolou até o último");
}

#[test]
fn ticker_tape_with_negative_speed_has_no_gap() {
    let (mut ui, f) = setup();
    let t = ui.add(TickerTape::default(), f);
    place(&mut ui, t, 0.0, 0.0, 600.0, 32.0);
    ui.set_prop(t, "speed", -60.0).unwrap();
    let _ = paint(&mut ui, f);
    // Andando para a direita: o vão à esquerda nunca passa do espaço entre dois itens (36, mais
    // os 8 entre o preço e a variação).
    // Antes, o resto negativo abria um vão que crescia até uma volta inteira.
    for _ in 0..80 {
        ui.advance(0.25);
        let texts = paint(&mut ui, f);
        let first = texts.iter().map(|(_, r)| r.x).fold(f32::MAX, f32::min);
        assert!(first <= 48.0, "a fita começa em {first}");
    }
}

// ===========================================================================
// MapView

/// HTTP que falha até `online` virar verdadeiro e conta os pedidos.
struct FlakyHttp {
    online: Rc<std::cell::Cell<bool>>,
    asked: Rc<std::cell::Cell<usize>>,
}

impl aylis_core::platform::HttpService for FlakyHttp {
    fn get(&mut self, _url: &str, done: Box<dyn FnOnce(Result<Vec<u8>, String>) + Send>) {
        self.asked.set(self.asked.get() + 1);
        if self.online.get() {
            let mut png = Vec::new();
            let img = ::image::RgbaImage::new(256, 256);
            img.write_to(&mut std::io::Cursor::new(&mut png), ::image::ImageFormat::Png).unwrap();
            done(Ok(png));
        } else {
            done(Err("sem rede".into()));
        }
    }
}

#[test]
fn map_view_retries_the_tiles_after_the_network_returns() {
    let (mut ui, f) = setup();
    let online = Rc::new(std::cell::Cell::new(false));
    let asked = Rc::new(std::cell::Cell::new(0));
    ui.services_mut().http = Some(Box::new(FlakyHttp { online: online.clone(), asked: asked.clone() }));
    let m = ui.add(MapView::default(), f);
    place(&mut ui, m, 0.0, 0.0, 400.0, 300.0);
    let _ = paint(&mut ui, f);
    ui.process_posted();
    let _ = paint(&mut ui, f);
    ui.process_posted();
    let offline = asked.get();
    assert!(offline > 0);
    online.set(true);
    // Um passo de arrasto: o mapa se mexe e pede de novo o que falhou.
    ui.pointer_down(f, at(200.0, 150.0));
    ui.pointer_move(f, at(210.0, 150.0));
    ui.pointer_up(f, at(210.0, 150.0));
    let _ = paint(&mut ui, f);
    ui.process_posted();
    assert!(asked.get() > offline, "os blocos que falharam não foram pedidos de novo");
}

#[test]
fn map_view_double_click_zooms_without_a_map_click() {
    let (mut ui, f) = setup();
    let m = ui.add(MapView::default(), f);
    place(&mut ui, m, 0.0, 0.0, 400.0, 300.0);
    ui.set_prop(m, "zoom", 10.0).unwrap();
    let clicks = log(&mut ui, m, "on_map_click");
    let _ = paint(&mut ui, f);
    click(&mut ui, f, 200.0, 150.0);
    ui.pointer_down(f, PointerEvent { click_count: 2, ..at(200.0, 150.0) });
    ui.pointer_up(f, PointerEvent { click_count: 2, ..at(200.0, 150.0) });
    assert_eq!(clicks.borrow().len(), 1, "{:?}", clicks.borrow());
    assert!(ui.get::<MapView>(m).unwrap().zoom > 10.0);
    // O teclado: o + aproxima mais.
    assert!(ui.set_focus(m));
    let before = ui.get::<MapView>(m).unwrap().zoom;
    key(&mut ui, f, Key::Char('+'));
    assert!(ui.get::<MapView>(m).unwrap().zoom > before);
}

// ===========================================================================
// NodeGraph

#[test]
fn node_graph_delete_removes_the_node_unless_refused() {
    let (mut ui, f) = setup();
    let g = ui.add(NodeGraph::default(), f);
    place(&mut ui, g, 0.0, 0.0, 700.0, 500.0);
    ui.set_prop(g, "nodes", r#"[{"id":"a","title":"A","x":40,"y":40,"source":true},{"id":"b","title":"B","x":400,"y":40}]"#).unwrap();
    ui.set_prop(g, "cables", r#"[{"id":"c1","from":"a","to":"b"}]"#).unwrap();
    let first = "a".to_string();
    let refuse = Rc::new(std::cell::Cell::new(true));
    let r = refuse.clone();
    ui.on(g, "on_node_delete", move |ui, _, _| {
        if r.get() {
            ui.refuse("");
        }
    });
    ui.get_mut::<NodeGraph>(g).unwrap().select(GraphSelection::Node(first.clone()));
    assert!(ui.set_focus(g));
    key(&mut ui, f, Key::Delete);
    assert!(ui.get::<NodeGraph>(g).unwrap().node(&first).is_some(), "recusado, o nó fica");
    refuse.set(false);
    key(&mut ui, f, Key::Delete);
    let graph = ui.get::<NodeGraph>(g).unwrap();
    assert!(graph.node(&first).is_none(), "aceito, o nó sai");
    assert!(graph.cables().iter().all(|c| c.from != first && c.to != first), "com os cabos dele");
}

// ===========================================================================
// PaintCanvas

fn paint_canvas(ui: &mut Ui, f: ComponentId) -> ComponentId {
    let c = ui.add(PaintCanvas::default(), f);
    place(ui, c, 0.0, 0.0, 600.0, 500.0);
    ui.invoke(c, "new", &[300i64.into(), 200i64.into()]).unwrap();
    ui.set_prop(c, "zoom", 1.0).unwrap();
    c
}

fn checksum(ui: &mut Ui, c: ComponentId) -> PropValue {
    ui.invoke(c, "checksum", &[]).unwrap()
}

#[test]
fn paint_canvas_click_outside_the_image_is_no_undo_step() {
    let (mut ui, f) = setup();
    let c = paint_canvas(&mut ui, f);
    let changes = log(&mut ui, c, "on_change");
    let blank = checksum(&mut ui, c);
    ui.pointer_down(f, at(50.0, 50.0));
    ui.pointer_move(f, at(120.0, 90.0));
    ui.pointer_up(f, at(120.0, 90.0));
    let drawn = checksum(&mut ui, c);
    assert_ne!(blank, drawn);
    let after_stroke = changes.borrow().len();
    click(&mut ui, f, 500.0, 450.0);
    assert_eq!(changes.borrow().len(), after_stroke, "o clique fora não é mudança");
    ui.invoke(c, "undo", &[]).unwrap();
    assert_eq!(checksum(&mut ui, c), blank, "o primeiro undo tira o traço");
}

#[test]
fn paint_canvas_ctrl_z_and_ctrl_y() {
    let (mut ui, f) = setup();
    let c = paint_canvas(&mut ui, f);
    let blank = checksum(&mut ui, c);
    ui.pointer_down(f, at(50.0, 50.0));
    ui.pointer_move(f, at(120.0, 90.0));
    ui.pointer_up(f, at(120.0, 90.0));
    let drawn = checksum(&mut ui, c);
    assert!(ui.set_focus(c));
    ctrl_key(&mut ui, f, Key::Char('z'));
    assert_eq!(checksum(&mut ui, c), blank);
    ctrl_key(&mut ui, f, Key::Char('y'));
    assert_eq!(checksum(&mut ui, c), drawn);
}

// ===========================================================================
// Wire, animações, Path

#[test]
fn wire_reaches_components_in_other_containers() {
    let (mut ui, f) = setup();
    let a = ui.create("ElectricalSymbol", Some(f)).unwrap();
    place(&mut ui, a, 20.0, 20.0, 60.0, 60.0);
    let panel = ui.add(Panel::default(), f);
    place(&mut ui, panel, 300.0, 300.0, 200.0, 200.0);
    let b = ui.create("ElectricalSymbol", Some(panel)).unwrap();
    place(&mut ui, b, 50.0, 50.0, 60.0, 60.0);
    let w = ui.create("Wire", Some(f)).unwrap();
    ui.set_prop(w, "from", PropValue::Component(Some(a))).unwrap();
    ui.set_prop(w, "to", PropValue::Component(Some(b))).unwrap();
    let _ = paint(&mut ui, f);
    let r = ui.control(w).unwrap().bounds();
    // O fio vai do símbolo do form (20..80) ao do painel (350..410 no form). Antes, o destino
    // era lido em coordenadas do painel (50..110) e o fio ficava perto do primeiro símbolo.
    assert!(r.x < 100.0 && r.right() >= 300.0 && r.bottom() >= 300.0, "o fio não chegou ao outro contêiner: {r:?}");
    // Sem cor própria, o fio segue o tema (antes nascia com uma cor fixa).
    assert_eq!(ui.get_prop(w, "color").unwrap(), PropValue::Null);
}

#[test]
fn looping_animation_stops_when_disabled() {
    let (mut ui, f) = setup();
    let target = ui.add(Panel::default(), f);
    let a = ui.create("FloatAnimation", Some(target)).unwrap();
    ui.set_prop(a, "property", "opacity").unwrap();
    ui.set_prop(a, "stop_value", 0.2).unwrap();
    ui.set_prop(a, "looping", true).unwrap();
    ui.invoke(a, "start", &[]).unwrap();
    ui.advance(0.1);
    assert!(ui.is_animating());
    ui.set_prop(a, "enabled", false).unwrap();
    ui.advance(0.1);
    assert!(!ui.is_animating(), "desligada, a animação para");
}

#[test]
fn path_refuses_data_that_is_not_a_path() {
    let (mut ui, f) = setup();
    let p = ui.create("Path", Some(f)).unwrap();
    ui.set_prop(p, "data", "M0 0 L10 10 Z").unwrap();
    assert!(ui.set_prop(p, "data", "isto não é um caminho").is_err());
    assert_eq!(ui.get_prop(p, "data").unwrap(), PropValue::String("M0 0 L10 10 Z".into()));
    ui.set_prop(p, "data", "").unwrap();
}
