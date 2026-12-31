//! O KpiCard abreviado, o CSV com aspas da PivotTable, os indicadores guardados do CandleChart e o
//! teclado do TimeAndSales.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use aylis_controls_charts::bi::{Aggregate, KpiCard, PivotSeparator, PivotTable, format_short};
use aylis_controls_charts::trader::{Candle, CandleChart, TimeAndSales, Trade};
use aylis_core::pages::{Op, RecordingCanvas};
use aylis_core::platform::LocaleInfo;
use aylis_core::*;

fn show(component: impl Component, w: f32, h: f32) -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    let id = ui.add_root(component);
    ui.control_mut(id).unwrap().set_rect(0.0, 0.0, w, h);
    ui.layout();
    (ui, id)
}

fn texts(ui: &mut Ui, id: ComponentId) -> Vec<String> {
    let mut canvas = RecordingCanvas::new(None);
    ui.paint(id, &mut canvas);
    canvas.ops.into_iter().filter_map(|op| if let Op::Text { text, .. } = op { Some(text.to_string()) } else { None }).collect()
}

fn key(ui: &mut Ui, id: ComponentId, key: Key) {
    ui.key_down(id, KeyEvent { key, ..Default::default() });
}

#[test]
fn short_numbers_follow_the_language() {
    let mut l = LocaleInfo::default();
    (l.decimal_separator, l.thousand_separator) = (',', '.');
    let short = |v: f64, d: usize| format_short(v, d, &l).replace('\u{a0}', " ");
    assert_eq!(short(1_234_567.0, 0), "1,2 M");
    assert_eq!(short(-1_234_567.0, 2), "-1,23 M");
    assert_eq!(short(999.0, 0), "999");
    assert_eq!(short(1_000.0, 0), "1 k");
    assert_eq!(short(999_990.0, 0), "1 M", "o arredondamento troca de unidade");
    assert_eq!(short(20e9, 0), "20 B");
    assert_eq!(short(3.4e12, 0), "3,4 T");
    assert_eq!(short(0.0, 1), "0,0");
}

#[test]
fn the_card_shortens_only_when_asked() {
    let (mut ui, id) = show(KpiCard { value: 1_250_000.0, prefix: String::new(), ..Default::default() }, 240.0, 130.0);
    let locale = ui.locale();
    let full = aylis_controls_charts::bi::format_number(1_250_000.0, 0, &locale);
    assert!(texts(&mut ui, id).contains(&full), "o padrão não muda");
    ui.set_prop(id, "value_format", "short").unwrap();
    assert!(texts(&mut ui, id).contains(&format_short(1_250_000.0, 0, &locale)));
    ui.set_prop(id, "value_format", "percent").unwrap();
    assert!(texts(&mut ui, id).contains(&format!("{full}%")));
}

fn pivot(data: &str, separator: PivotSeparator) -> aylis_controls_charts::bi::PivotResult {
    PivotTable::compute_with(data, separator, ("r", "c", "v"), Aggregate::Sum)
}

#[test]
fn quoted_fields_keep_the_separator() {
    let r = pivot("r;c;v\n\"Silva; João\";A;10\n\"diz \"\"oi\"\"\";A;2\r\n\"duas\nlinhas\" ;A;3\n\nTV 32\";B;4\n", PivotSeparator::Semicolon);
    assert_eq!(r.rows, ["Silva; João", "TV 32\"", "diz \"oi\"", "duas\nlinhas"]);
    assert_eq!(r.columns, ["A", "B"]);
    assert_eq!(r.total, 19.0);
    // A aspa que não fecha, ou com texto depois, vale como está.
    let r = pivot("r;c;v\n\"aberta;A;1\n\"a\" b;A;2", PivotSeparator::Semicolon);
    assert_eq!(r.rows, ["\"a\" b", "\"aberta"]);
    assert_eq!(r.total, 3.0);
}

#[test]
fn the_separator_is_a_choice() {
    for (separator, c) in [(PivotSeparator::Comma, ","), (PivotSeparator::Tab, "\t"), (PivotSeparator::Pipe, "|")] {
        let r = pivot(&"r;c;v\nSul;A;1\n;A;2".replace(';', c), separator);
        assert_eq!(r.rows, ["", "Sul"], "{c:?}");
        assert_eq!(r.total, 3.0);
    }
    let (mut ui, id) = show(PivotTable::default(), 400.0, 200.0);
    ui.set_prop(id, "separator", "comma").unwrap();
    ui.set_prop(id, "data", "regiao,produto,valor\n\"Sul, Norte\",Café,7").unwrap();
    assert_eq!(ui.get::<PivotTable>(id).unwrap().result().rows, ["Sul, Norte"]);
}

/// O que o código entrega volta igual, com qualquer texto.
#[test]
fn set_rows_quotes_what_needs() {
    let mut p = PivotTable::default();
    (p.rows_field, p.columns_field, p.values_field) = ("r".into(), "c".into(), "v".into());
    let names = ["a;b", "\"x\"", "um\ndois", " espaço ", "simples"];
    p.set_rows(&["r", "c", "v"], &names.map(|n| vec![n.to_string(), "A".into(), "1".into()]));
    let mut wanted = names.to_vec();
    wanted.sort();
    assert_eq!(p.result().rows, wanted);
    assert!(p.data.contains("\nsimples;A;1"), "sem aspas à toa: {}", p.data);
}

/// Um texto enorme e cheio de aspas é lido em tempo linear.
#[test]
fn hostile_quotes_are_linear() {
    let start = Instant::now();
    for piece in ["\"a;", "\"\"b;", "\"", ";\"\"\"x"] {
        pivot(&format!("r;c;v\n{}", piece.repeat(400_000)), PivotSeparator::Semicolon);
    }
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

fn candles(n: usize) -> Vec<Candle> {
    (0..n)
        .map(|i| {
            let p = 100.0 + (i as f64 * 0.01).sin() * 10.0;
            Candle { time: i.to_string(), open: p, high: p + 1.0, low: p - 1.0, close: p + 0.5, volume: 10.0 }
        })
        .collect()
}

/// Os indicadores são calculados uma vez por mudança dos candles, não por pintura.
#[test]
fn indicators_are_kept_between_paints() {
    let (mut ui, id) = show(CandleChart::default(), 640.0, 400.0);
    ui.set_prop(id, "indicators", r#"[{"kind":"sma","period":9},{"kind":"ema","period":21},{"kind":"bollinger","period":20}]"#).unwrap();
    ui.set_prop(id, "lower", "macd").unwrap();
    ui.get_mut::<CandleChart>(id).unwrap().set_candles(candles(100_000));
    let paint = |ui: &mut Ui| {
        let start = Instant::now();
        ui.paint(id, &mut RecordingCanvas::new(None));
        start.elapsed().as_secs_f64() * 1000.0
    };
    let passes = |ui: &Ui| ui.get::<CandleChart>(id).unwrap().indicator_passes();
    let first = paint(&mut ui);
    assert_eq!(passes(&ui), 1);
    let mut again = 0.0;
    for i in 0..20 {
        ui.pointer_move(id, PointerEvent { position: PointF::new(100.0 + i as f32, 100.0), ..Default::default() });
        again += paint(&mut ui);
    }
    println!("100 mil candles: {first:.2} ms calculando, {:.2} ms com os indicadores guardados", again / 20.0);
    assert_eq!(passes(&ui), 1, "mexer o mouse não recalcula");
    // O que muda a conta recalcula.
    CandleChart::push(&mut ui, id, Candle { time: "novo".into(), close: 500.0, high: 500.0, low: 1.0, ..Default::default() });
    paint(&mut ui);
    assert_eq!(passes(&ui), 2);
    ui.set_prop(id, "lower", "rsi").unwrap();
    paint(&mut ui);
    ui.set_prop(id, "indicators", "[]").unwrap();
    paint(&mut ui);
    paint(&mut ui);
    assert_eq!(passes(&ui), 4);
}

/// Guardado ou não, o desenho é o mesmo.
#[test]
fn a_kept_indicator_paints_the_same() {
    for lower in ["rsi", "macd", "volume", "none"] {
        let make = |pushes: usize| {
            let (mut ui, id) = show(CandleChart::default(), 640.0, 400.0);
            ui.set_prop(id, "indicators", r#"[{"kind":"bollinger","period":20},{"kind":"ema","period":5}]"#).unwrap();
            ui.set_prop(id, "lower", lower).unwrap();
            ui.get_mut::<CandleChart>(id).unwrap().set_candles(candles(90 - pushes));
            for c in candles(90).split_off(90 - pushes) {
                ui.paint(id, &mut RecordingCanvas::new(None));
                CandleChart::push(&mut ui, id, c);
            }
            let mut canvas = RecordingCanvas::new(None);
            ui.paint(id, &mut canvas);
            format!("{:?}", canvas.ops)
        };
        assert_eq!(make(0), make(5), "{lower}");
    }
}

fn trades() -> (Ui, ComponentId, Rc<RefCell<Vec<Trade>>>) {
    let (mut ui, id) = show(TimeAndSales::default(), 280.0, 200.0);
    for i in 0..50 {
        TimeAndSales::add(&mut ui, id, Trade { time: format!("t{i}"), price: i as f64, size: 1.0, buy: i % 2 == 0 });
    }
    let log = Rc::new(RefCell::new(Vec::new()));
    let sink = log.clone();
    ui.on(id, "on_trade_click", move |_, _, e| sink.borrow_mut().push(<Trade as EventValue>::from_args(e).unwrap()));
    ui.paint(id, &mut RecordingCanvas::new(None));
    ui.set_focus(id);
    (ui, id, log)
}

fn first_time(ui: &mut Ui, id: ComponentId) -> String {
    texts(ui, id).into_iter().find(|t| t.starts_with('t') && t[1..].parse::<u32>().is_ok()).unwrap()
}

#[test]
fn the_trades_scroll_and_choose() {
    let (mut ui, id, log) = trades();
    assert_eq!(first_time(&mut ui, id), "t49");
    key(&mut ui, id, Key::Down);
    key(&mut ui, id, Key::Down);
    key(&mut ui, id, Key::Enter);
    assert_eq!(log.borrow().last().unwrap().time, "t48");
    // O negócio novo não troca o escolhido.
    TimeAndSales::add(&mut ui, id, Trade { time: "t50".into(), ..Default::default() });
    key(&mut ui, id, Key::Enter);
    assert_eq!(log.borrow().last().unwrap().time, "t48");
    key(&mut ui, id, Key::End);
    key(&mut ui, id, Key::Enter);
    assert_eq!(log.borrow().last().unwrap().time, "t0");
    // Rolada, a lista fica parada quando chega um negócio.
    ui.wheel(id, WheelEvent { delta: PointF::new(0.0, 100.0), position: PointF::new(50.0, 100.0), ..Default::default() });
    let shown = first_time(&mut ui, id);
    TimeAndSales::add(&mut ui, id, Trade { time: "t51".into(), ..Default::default() });
    assert_eq!(first_time(&mut ui, id), shown);
    key(&mut ui, id, Key::Home);
    assert_eq!(first_time(&mut ui, id), "t51");
    // O clique numa linha.
    let at = PointerEvent { position: PointF::new(50.0, 60.0), button: PointerButton::Primary, click_count: 1, ..Default::default() };
    ui.pointer_down(id, at);
    ui.pointer_up(id, at);
    let clicked = log.borrow().last().unwrap().time.clone();
    assert_eq!(clicked, ui.get::<TimeAndSales>(id).unwrap().selected().unwrap().time);
    ui.invoke(id, "clear", &[]).unwrap();
    assert!(ui.get::<TimeAndSales>(id).unwrap().selected().is_none());
}
