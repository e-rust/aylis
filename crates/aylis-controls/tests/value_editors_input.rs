//! Os editores de valor (AngleDial, ShadowEditor, EasingEditor, TimingEditor): a demonstração
//! que para, o botão do mouse, a confirmação só com mudança, os limites pelo código e o teclado.
//! Os casos vêm da auditoria do lote visuais-feedback (10/12).

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

struct Null;

impl Canvas for Null {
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
    fn draw_text(&mut self, _: &str, _: RectF, _: &TextStyle) {}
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

fn paint(ui: &mut Ui, f: ComponentId) {
    ui.layout();
    ui.paint(f, &mut Null);
}

fn run(ui: &mut Ui, f: ComponentId, seconds: f64) {
    for _ in 0..(seconds * 60.0).ceil() as usize {
        ui.advance(1.0 / 60.0);
        paint(ui, f);
    }
}

fn pe(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), ..Default::default() }
}

fn key(ui: &mut Ui, f: ComponentId, key: Key, modifiers: Modifiers) {
    ui.key_down(f, KeyEvent { key, modifiers, ..Default::default() });
    ui.key_up(f, KeyEvent { key, modifiers, ..Default::default() });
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

fn float(ui: &Ui, id: ComponentId, name: &str) -> f64 {
    match ui.get_prop(id, name) {
        Ok(PropValue::Float(v)) => v,
        v => panic!("{name}: {v:?}"),
    }
}

#[test]
fn easing_and_timing_demos_stop_after_one_cycle() {
    let (mut ui, f) = setup();
    let e = ui.add(EasingEditor::default(), f);
    place(&mut ui, e, 0.0, 0.0, 300.0, 360.0);
    paint(&mut ui, f);
    assert!(ui.is_animating(), "a bolinha anda ao aparecer");
    run(&mut ui, f, 1.2);
    assert!(!ui.is_animating(), "depois de uma volta, para (antes, um quadro por vsync sem fim)");
    ui.set_prop(e, "y1", 0.9).unwrap();
    paint(&mut ui, f);
    assert!(ui.is_animating(), "mudou: mostra de novo");
    ui.free(e);

    let t = ui.add(TimingEditor::default(), f);
    place(&mut ui, t, 0.0, 0.0, 480.0, 170.0);
    run(&mut ui, f, 0.1);
    assert!(ui.is_animating(), "a agulha anda ao aparecer");
    run(&mut ui, f, 3.0);
    assert!(!ui.is_animating(), "depois de uma volta, a agulha para");
}

#[test]
fn easing_editor_clamps_x_and_ignores_secondary_button() {
    let (mut ui, f) = setup();
    let e = ui.add(EasingEditor::default(), f);
    place(&mut ui, e, 0.0, 0.0, 300.0, 360.0);
    ui.set_prop(e, "x1", 1.5).unwrap();
    ui.set_prop(e, "x2", -2.0).unwrap();
    assert_eq!((float(&ui, e, "x1"), float(&ui, e, "x2")), (1.0, 0.0), "x fica em 0..1");
    ui.set_prop(e, "y1", f64::NAN).ok();
    assert!(float(&ui, e, "y1").is_finite());

    let changes = log(&mut ui, e, "on_change");
    let commits = log(&mut ui, e, "on_commit");
    paint(&mut ui, f);
    let right = PointerEvent { button: PointerButton::Secondary, ..pe(150.0, 150.0) };
    ui.pointer_down(f, right);
    ui.pointer_move(f, PointerEvent { button: PointerButton::Secondary, ..pe(60.0, 60.0) });
    ui.pointer_up(f, right);
    assert!(changes.borrow().is_empty() && commits.borrow().is_empty(), "o botão direito não arrasta");

    // Teclado: Espaço troca o ponto, as setas movem.
    ui.set_focus(e);
    let before = float(&ui, e, "y1");
    key(&mut ui, f, Key::Up, Modifiers::default());
    assert!((float(&ui, e, "y1") - before - 0.01).abs() < 1e-4, "↑ sobe o primeiro ponto");
    key(&mut ui, f, Key::Space, Modifiers::default());
    let x2 = float(&ui, e, "x2");
    key(&mut ui, f, Key::Right, Modifiers { shift: true, ..Default::default() });
    assert!((float(&ui, e, "x2") - x2 - 0.1).abs() < 1e-4, "Shift+→ anda 0,1 no segundo");
    assert_eq!(commits.borrow().len(), 2);
}

#[test]
fn timing_editor_commit_only_on_change_and_values() {
    let (mut ui, f) = setup();
    let t = ui.add(TimingEditor::default(), f);
    place(&mut ui, t, 0.0, 0.0, 480.0, 170.0);
    ui.set_prop(t, "playing", false).unwrap();
    let commits = log(&mut ui, t, "on_commit");
    paint(&mut ui, f);
    // O clique sem mover não confirma.
    ui.pointer_down(f, pe(60.0, 40.0));
    ui.pointer_up(f, pe(60.0, 40.0));
    assert!(commits.borrow().is_empty(), "clique sem mudança não dispara on_commit: {:?}", commits.borrow());

    // Pelo código, negativo vira 0.
    ui.set_prop(t, "delay", -50.0).ok();
    ui.set_prop(t, "duration", -10.0).ok();
    assert!(float(&ui, t, "delay") >= 0.0 && float(&ui, t, "duration") >= 0.0);

    // Duração curta: a alça do começo responde (puxar para a esquerda dela).
    ui.set_prop(t, "delay", 200.0).unwrap();
    ui.set_prop(t, "duration", 10.0).unwrap();
    paint(&mut ui, f);
    let lane_x = |ms: f32, scale: f32| 12.0 + (480.0 - 24.0) * ms / scale;
    let scale = ui.get::<TimingEditor>(t).unwrap().scale();
    let start = lane_x(200.0, scale);
    ui.pointer_down(f, pe(start - 2.0, 40.0));
    ui.pointer_move(f, pe(start - 60.0, 40.0));
    ui.pointer_up(f, pe(start - 60.0, 40.0));
    assert!(float(&ui, t, "delay") < 200.0, "a alça do começo mudou o atraso ({})", float(&ui, t, "delay"));
    assert!(float(&ui, t, "delay") >= 0.0);
    // O argumento é o valor (no formato do CSS), não um resumo em português.
    let last = commits.borrow().last().cloned().unwrap();
    assert!(last.ends_with("ms") && last.contains("ms "), "on_commit com os valores: {last}");
    assert!(!last.contains("duração"), "{last}");

    // Teclado: ←/→ na duração, Ctrl no atraso.
    ui.set_focus(t);
    let d = float(&ui, t, "duration");
    key(&mut ui, f, Key::Right, Modifiers::default());
    assert_eq!(float(&ui, t, "duration"), d + 10.0);
    let delay = float(&ui, t, "delay");
    key(&mut ui, f, Key::Right, Modifiers { ctrl: true, ..Default::default() });
    assert_eq!(float(&ui, t, "delay"), delay + 10.0);
}

#[test]
fn shadow_editor_keyboard_and_secondary_button() {
    let (mut ui, f) = setup();
    let s = ui.add(ShadowEditor::default(), f);
    place(&mut ui, s, 0.0, 0.0, 340.0, 196.0);
    let commits = log(&mut ui, s, "on_commit");
    paint(&mut ui, f);
    let right = PointerEvent { button: PointerButton::Secondary, ..pe(40.0, 40.0) };
    ui.pointer_down(f, right);
    ui.pointer_up(f, right);
    assert!(commits.borrow().is_empty(), "o botão direito não mexe");
    ui.set_focus(s);
    key(&mut ui, f, Key::Right, Modifiers::default());
    assert_eq!(float(&ui, s, "offset_x"), 1.0);
    key(&mut ui, f, Key::Down, Modifiers { shift: true, ..Default::default() });
    assert_eq!(float(&ui, s, "offset_y"), 14.0);
    assert_eq!(commits.borrow().len(), 2);
}

#[test]
fn angle_dial_home_and_page_keys() {
    let (mut ui, f) = setup();
    let a = ui.add(AngleDial::default(), f);
    place(&mut ui, a, 0.0, 0.0, 96.0, 96.0);
    ui.set_prop(a, "angle", 91.0).unwrap();
    ui.set_focus(a);
    key(&mut ui, f, Key::PageUp, Modifiers::default());
    assert_eq!(float(&ui, a, "angle"), 105.0, "PgUp vai ao múltiplo seguinte do snap");
    key(&mut ui, f, Key::PageDown, Modifiers::default());
    assert_eq!(float(&ui, a, "angle"), 90.0);
    key(&mut ui, f, Key::Home, Modifiers::default());
    assert_eq!(float(&ui, a, "angle"), 0.0);
}
