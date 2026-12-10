//! Os industriais clicáveis (botoeira, chave seletora, emergência, válvula, motor) com o
//! mouse e o teclado, e os mostradores: o separador decimal, os valores que não são número,
//! as luzes da torre e as animações paradas.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

/// Canvas que guarda os textos, as linhas e os retângulos pintados.
#[derive(Default)]
struct Probe {
    texts: Vec<String>,
    lines: Vec<(PointF, PointF)>,
    rects: Vec<(RectF, Brush)>,
}

impl Canvas for Probe {
    fn save(&mut self) {}
    fn restore(&mut self) {}
    fn translate(&mut self, _: f32, _: f32) {}
    fn scale(&mut self, _: f32, _: f32) {}
    fn rotate(&mut self, _: f32) {}
    fn clip_rect(&mut self, _: RectF) {}
    fn save_layer(&mut self, _: f32) {}
    fn fill_rect(&mut self, r: RectF, _: f32, b: &Brush) {
        self.rects.push((r, b.clone()));
    }
    fn stroke_rect(&mut self, _: RectF, _: f32, _: &Stroke) {}
    fn fill_ellipse(&mut self, _: RectF, _: &Brush) {}
    fn stroke_ellipse(&mut self, _: RectF, _: &Stroke) {}
    fn draw_line(&mut self, a: PointF, b: PointF, _: &Stroke) {
        self.lines.push((a, b));
    }
    fn draw_text(&mut self, text: &str, _: RectF, _: &TextStyle) {
        self.texts.push(text.to_string());
    }
    fn measure_text(&mut self, text: &str, _: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * 8.0, 16.0)
    }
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

fn paint(ui: &mut Ui, f: ComponentId) -> Probe {
    let mut p = Probe::default();
    ui.layout();
    ui.paint(f, &mut p);
    p
}

fn pe(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), ..Default::default() }
}

fn click(ui: &mut Ui, f: ComponentId, x: f32, y: f32) {
    let e = pe(x, y);
    ui.pointer_move(f, e);
    ui.pointer_down(f, e);
    ui.pointer_up(f, e);
}

fn key(ui: &mut Ui, f: ComponentId, key: Key) {
    ui.key_down(f, KeyEvent { key, ..Default::default() });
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

/// Pinta, avança o relógio e pinta de novo: o controle ainda pede quadros?
fn still_animating(ui: &mut Ui, f: ComponentId) -> bool {
    paint(ui, f);
    ui.advance(2.0);
    paint(ui, f);
    ui.advance(2.0);
    paint(ui, f);
    ui.needs_repaint() || ui.next_wake().is_some()
}

// ===========================================================================
// PushButtons
// ===========================================================================

#[test]
fn push_buttons_click_presses_the_button_under_the_pointer() {
    let (mut ui, f) = setup();
    let b = ui.add(PushButtons::default(), f);
    place(&mut ui, b, 0.0, 0.0, 170.0, 80.0);
    paint(&mut ui, f);
    let clicks = log(&mut ui, b, "on_click");
    click(&mut ui, f, 40.0, 30.0);
    ui.process_events();
    click(&mut ui, f, 130.0, 30.0);
    ui.process_events();
    assert_eq!(*clicks.borrow(), vec!["Liga".to_string(), "Desliga".to_string()]);
    assert_eq!(ui.get_prop(b, "item_index").unwrap(), PropValue::Int(1));
}

#[test]
fn push_buttons_fire_only_on_release_over_the_same_button() {
    let (mut ui, f) = setup();
    let b = ui.add(PushButtons::default(), f);
    place(&mut ui, b, 0.0, 0.0, 170.0, 80.0);
    paint(&mut ui, f);
    let clicks = log(&mut ui, b, "on_click");
    // O botão direito não aperta.
    let e = PointerEvent { position: PointF::new(40.0, 30.0), button: PointerButton::Secondary, ..Default::default() };
    ui.pointer_move(f, e);
    ui.pointer_down(f, e);
    ui.pointer_up(f, e);
    // Aperta no "Liga" e solta fora (desistiu), ou no "Desliga".
    ui.pointer_down(f, pe(40.0, 30.0));
    ui.pointer_move(f, pe(400.0, 300.0));
    ui.pointer_up(f, pe(400.0, 300.0));
    ui.pointer_move(f, pe(40.0, 30.0));
    ui.pointer_down(f, pe(40.0, 30.0));
    ui.pointer_move(f, pe(130.0, 30.0));
    ui.pointer_up(f, pe(130.0, 30.0));
    ui.process_events();
    assert!(clicks.borrow().is_empty(), "{:?}", clicks.borrow());
    assert_eq!(ui.get_prop(b, "item_index").unwrap(), PropValue::Int(-1));
}

#[test]
fn push_buttons_keyboard_chooses_and_presses() {
    let (mut ui, f) = setup();
    let b = ui.add(PushButtons::default(), f);
    place(&mut ui, b, 0.0, 0.0, 170.0, 80.0);
    paint(&mut ui, f);
    let clicks = log(&mut ui, b, "on_click");
    key(&mut ui, f, Key::Tab);
    assert_eq!(ui.focused(f), Some(b));
    key(&mut ui, f, Key::Right);
    key(&mut ui, f, Key::Space);
    ui.process_events();
    assert_eq!(*clicks.borrow(), vec!["Desliga".to_string()]);
}

// ===========================================================================
// SelectorSwitch
// ===========================================================================

#[test]
fn selector_switch_click_goes_to_the_clicked_position() {
    let (mut ui, f) = setup();
    let s = ui.add(SelectorSwitch::default(), f);
    place(&mut ui, s, 0.0, 0.0, 110.0, 100.0);
    paint(&mut ui, f);
    let changes = log(&mut ui, s, "on_change");
    // Em "0" (o meio): o rótulo "Man", em cima à esquerda.
    click(&mut ui, f, 15.0, 15.0);
    ui.process_events();
    assert_eq!(ui.get_prop(s, "item_index").unwrap(), PropValue::Int(0));
    // De novo no "Man": não muda, nenhum on_change.
    click(&mut ui, f, 15.0, 15.0);
    ui.process_events();
    assert_eq!(changes.borrow().len(), 1, "{:?}", changes.borrow());
    // Na manopla: passa para a próxima.
    click(&mut ui, f, 55.0, 60.0);
    ui.process_events();
    assert_eq!(ui.get_prop(s, "item_index").unwrap(), PropValue::Int(1));
}

#[test]
fn selector_switch_arrows_move_both_ways() {
    let (mut ui, f) = setup();
    let s = ui.add(SelectorSwitch::default(), f);
    place(&mut ui, s, 0.0, 0.0, 110.0, 100.0);
    paint(&mut ui, f);
    key(&mut ui, f, Key::Tab);
    assert_eq!(ui.focused(f), Some(s));
    key(&mut ui, f, Key::Left);
    assert_eq!(ui.get_prop(s, "item_index").unwrap(), PropValue::Int(0));
    key(&mut ui, f, Key::Left);
    assert_eq!(ui.get_prop(s, "item_index").unwrap(), PropValue::Int(0), "para na primeira");
    key(&mut ui, f, Key::Right);
    key(&mut ui, f, Key::Right);
    key(&mut ui, f, Key::Right);
    assert_eq!(ui.get_prop(s, "item_index").unwrap(), PropValue::Int(2), "para na última");
}

// ===========================================================================
// EmergencyStop
// ===========================================================================

#[test]
fn emergency_stop_click_only_latches() {
    let (mut ui, f) = setup();
    let e = ui.add(EmergencyStop::default(), f);
    place(&mut ui, e, 0.0, 0.0, 90.0, 90.0);
    paint(&mut ui, f);
    let changes = log(&mut ui, e, "on_change");
    // O duplo clique nervoso: o segundo não solta o que o primeiro travou.
    let first = pe(45.0, 45.0);
    let second = PointerEvent { click_count: 2, ..first };
    ui.pointer_move(f, first);
    ui.pointer_down(f, first);
    ui.pointer_up(f, first);
    ui.pointer_down(f, second);
    ui.pointer_up(f, second);
    ui.process_events();
    assert_eq!(ui.get_prop(e, "pressed").unwrap(), PropValue::Bool(true));
    assert_eq!(changes.borrow().len(), 1, "um on_change só: {:?}", changes.borrow());
    // Destravar é pelo código.
    ui.set_prop(e, "pressed", false).unwrap();
    assert_eq!(ui.get_prop(e, "pressed").unwrap(), PropValue::Bool(false));
}

// ===========================================================================
// O foco e o teclado
// ===========================================================================

#[test]
fn clickable_industrials_take_the_focus_and_the_keyboard() {
    for class in ["EmergencyStop", "SelectorSwitch", "PushButtons", "Valve", "Motor", "Pump", "Fan"] {
        let (mut ui, f) = setup();
        let id = ui.create(class, Some(f)).unwrap();
        place(&mut ui, id, 0.0, 0.0, 120.0, 90.0);
        paint(&mut ui, f);
        key(&mut ui, f, Key::Tab);
        assert_eq!(ui.focused(f), Some(id), "{class}: o Tab chega nele");
    }
    let (mut ui, f) = setup();
    let e = ui.add(EmergencyStop::default(), f);
    place(&mut ui, e, 0.0, 0.0, 90.0, 90.0);
    paint(&mut ui, f);
    key(&mut ui, f, Key::Tab);
    key(&mut ui, f, Key::Space);
    assert_eq!(ui.get_prop(e, "pressed").unwrap(), PropValue::Bool(true), "Tab + Espaço aperta a emergência");
    for class in ["Valve", "Motor", "Pump", "Fan"] {
        let (mut ui, f) = setup();
        let id = ui.create(class, Some(f)).unwrap();
        place(&mut ui, id, 0.0, 0.0, 120.0, 90.0);
        paint(&mut ui, f);
        let clicks = log(&mut ui, id, "on_click");
        key(&mut ui, f, Key::Tab);
        key(&mut ui, f, Key::Enter);
        ui.process_events();
        assert_eq!(clicks.borrow().len(), 1, "{class}: Enter é o clique");
    }
}

// ===========================================================================
// Os mostradores
// ===========================================================================

#[test]
fn gauges_follow_the_locale_decimal_separator() {
    let (mut ui, f) = setup();
    ui.services_mut().locale = Some(Box::new(aylis_core::platform::LocaleInfo::pt_br()));
    let m = ui.add(Manometer::default(), f);
    place(&mut ui, m, 0.0, 0.0, 140.0, 140.0);
    let t = ui.add(Thermometer::default(), f);
    place(&mut ui, t, 200.0, 0.0, 60.0, 180.0);
    let p = paint(&mut ui, f);
    assert!(p.texts.contains(&"4,2 bar".to_string()) && p.texts.contains(&"36,5°C".to_string()), "{:?}", p.texts);
    // `decimal_point` força o ponto.
    ui.set_prop(m, "decimal_point", true).unwrap();
    ui.set_prop(t, "decimal_point", true).unwrap();
    let p = paint(&mut ui, f);
    assert!(p.texts.contains(&"4.2 bar".to_string()) && p.texts.contains(&"36.5°C".to_string()), "{:?}", p.texts);
}

#[test]
fn gauges_show_dashes_for_values_that_are_not_numbers() {
    let (mut ui, f) = setup();
    let m = ui.add(Manometer::default(), f);
    place(&mut ui, m, 0.0, 0.0, 140.0, 140.0);
    // O `set_prop` recusa NaN; pelo campo do componente (o código Rust do app), ele chega.
    for v in [f64::NAN, f64::INFINITY] {
        ui.get_mut::<Manometer>(m).unwrap().value = v;
        let p = paint(&mut ui, f);
        assert!(p.texts.iter().any(|t| t.starts_with("--")), "{v}: {:?}", p.texts);
        assert!(!p.texts.iter().any(|t| t.contains("NaN") || t.contains("inf")), "{v}: {:?}", p.texts);
        let finite = |q: &PointF| q.x.is_finite() && q.y.is_finite();
        assert!(p.lines.iter().all(|(a, b)| finite(a) && finite(b)), "{v}: o ponteiro sai com coordenadas que não são número");
    }
}

#[test]
fn signal_light_blue_and_white_light_up() {
    let (mut ui, f) = setup();
    let s = ui.add(SignalLight::default(), f);
    place(&mut ui, s, 0.0, 0.0, 50.0, 140.0);
    let lit = |p: &Probe, rgb: fn(&Color) -> bool| p.rects.iter().any(|(_, b)| matches!(b, Brush::Solid(c) if c.a == 255 && rgb(c)));
    ui.set_prop(s, "state", PropValue::Enum("blue".into())).unwrap();
    let p = paint(&mut ui, f);
    assert!(lit(&p, |c| c.b > 150 && c.r < 120 && c.g < 180), "state = blue acende a luz azul");
    ui.set_prop(s, "state", PropValue::Enum("white".into())).unwrap();
    let p = paint(&mut ui, f);
    assert!(lit(&p, |c| c.r > 220 && c.g > 220 && c.b > 220), "state = white acende a luz branca");
}

#[test]
fn idle_animations_do_not_request_frames() {
    for class in ["Motor", "Conveyor", "Fan"] {
        let (mut ui, f) = setup();
        let id = ui.create(class, Some(f)).unwrap();
        place(&mut ui, id, 0.0, 0.0, 120.0, 90.0);
        ui.set_prop(id, "speed", 0.0).unwrap();
        assert!(!still_animating(&mut ui, f), "{class}: velocidade 0 não muda o desenho");
    }
    // O tanque cheio: a onda não tem altura.
    let (mut ui, f) = setup();
    let k = ui.add(TankLevel::default(), f);
    place(&mut ui, k, 0.0, 0.0, 120.0, 160.0);
    ui.set_prop(k, "value", 100.0).unwrap();
    assert!(!still_animating(&mut ui, f), "o tanque cheio não pede quadros");
    // A torre piscando sem luz acesa.
    let (mut ui, f) = setup();
    let s = ui.add(SignalLight::default(), f);
    place(&mut ui, s, 0.0, 0.0, 50.0, 140.0);
    ui.set_prop(s, "blink", true).unwrap();
    assert!(still_animating(&mut ui, f), "acesa, pisca");
    ui.set_prop(s, "state", PropValue::Enum("off".into())).unwrap();
    assert!(!still_animating(&mut ui, f), "apagada, não acorda para piscar");
}
