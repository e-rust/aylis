//! O `Lottie` tocando: parar pela propriedade, o fim sem `repeat` e a animação sem duração
//! (auditoria do lote mídia, 10/12).

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::Form;
use aylis_core::*;
use aylis_vector::Lottie;

struct NullCanvas;

impl Canvas for NullCanvas {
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
    fn measure_text(&mut self, _: &str, _: &TextStyle) -> SizeF {
        SizeF::new(0.0, 0.0)
    }
}

/// Uma animação vazia de `seconds` segundos (30 quadros por segundo).
fn animation(seconds: u32) -> Vec<u8> {
    format!(r#"{{"v":"5.7","w":100,"h":100,"fr":30,"ip":0,"op":{},"layers":[]}}"#, seconds * 30).into_bytes()
}

fn setup(seconds: u32) -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_vector::register(&mut ui);
    let f = ui.add_root(Form::new("lottie", 400.0, 300.0));
    let l = ui.add(Lottie::default(), f);
    ui.control_mut(l).unwrap().set_rect(0.0, 0.0, 96.0, 96.0);
    ui.get_mut::<Lottie>(l).unwrap().load_json(&animation(seconds)).unwrap();
    (ui, f, l)
}

fn paint_at(ui: &mut Ui, f: ComponentId, time: f64) {
    ui.set_time(time);
    ui.layout();
    ui.paint(f, &mut NullCanvas);
    ui.process_posted();
}

fn wants_frame(ui: &Ui) -> bool {
    ui.needs_repaint() || ui.next_paint_wake().is_some()
}

fn position(ui: &Ui, l: ComponentId) -> f64 {
    match ui.get_prop(l, "position").unwrap() {
        PropValue::Float(v) => v,
        other => panic!("{other:?}"),
    }
}

#[test]
fn turning_playing_off_keeps_the_position() {
    let (mut ui, f, l) = setup(4);
    paint_at(&mut ui, f, 1.0);
    paint_at(&mut ui, f, 1.7);
    ui.set_prop(l, "playing", false).unwrap();
    assert!((position(&ui, l) - 0.7).abs() < 0.01, "parou em {}", position(&ui, l));
    // Ligado de novo, continua dali.
    ui.set_prop(l, "playing", true).unwrap();
    paint_at(&mut ui, f, 5.0);
    paint_at(&mut ui, f, 5.5);
    ui.set_prop(l, "playing", false).unwrap();
    assert!((position(&ui, l) - 1.2).abs() < 0.01, "continuou de {}", position(&ui, l));
}

#[test]
fn the_end_without_repeat_stops_and_tells() {
    let (mut ui, f, l) = setup(2);
    ui.set_prop(l, "repeat", false).unwrap();
    let ends = Rc::new(RefCell::new(0));
    let e = ends.clone();
    ui.on(l, "on_end", move |_, _, _| *e.borrow_mut() += 1);
    paint_at(&mut ui, f, 1.0);
    paint_at(&mut ui, f, 10.0);
    paint_at(&mut ui, f, 11.0);
    assert_eq!(*ends.borrow(), 1, "on_end no fim, uma vez");
    assert_eq!(ui.get_prop(l, "playing").unwrap(), PropValue::Bool(false));
    assert!((position(&ui, l) - 2.0).abs() < 0.01, "a position fica no último quadro: {}", position(&ui, l));
    paint_at(&mut ui, f, 12.0);
    assert!(!wants_frame(&ui), "parada no fim não pede quadros");
}

#[test]
fn zero_duration_does_not_request_frames() {
    let (mut ui, f, _) = setup(0);
    paint_at(&mut ui, f, 1.0);
    paint_at(&mut ui, f, 2.0);
    assert!(!wants_frame(&ui), "sem duração, nada anda: {:?}", ui.next_paint_wake());
}

/// A fonte que não abre avisa uma vez pelo `on_error` (inexistente, JSON inválido, sem `layers`);
/// no designer, nada.
#[test]
fn a_source_that_does_not_open_fires_on_error_once() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_vector::register(&mut ui);
    let f = ui.add_root(Form::new("lottie", 400.0, 300.0));
    let l = ui.add(Lottie::default(), f);
    let errors: Rc<RefCell<Vec<String>>> = Rc::default();
    let seen = errors.clone();
    ui.on(l, "on_error", move |_, _, args| {
        if let EventArgs::Text(text) = args {
            seen.borrow_mut().push(text.clone());
        }
    });
    ui.put_resource("assets/vazio.json", b"{".to_vec());
    ui.put_resource("assets/sem.json", b"{\"w\": 10}".to_vec());
    ui.put_resource("assets/bom.json", animation(1));
    let sources = ["assets/vazio.json", "assets/sem.json", "assets/lottie/nao-existe.json"];
    for (i, source) in sources.iter().enumerate() {
        ui.set_prop(l, "source", *source).unwrap();
        paint_at(&mut ui, f, i as f64);
        paint_at(&mut ui, f, i as f64 + 0.5);
        assert_eq!(errors.borrow().len(), i + 1, "{:?}", errors.borrow());
        assert!(errors.borrow()[i].contains(*source), "{:?}", errors.borrow());
    }
    ui.set_prop(l, "source", "assets/bom.json").unwrap();
    paint_at(&mut ui, f, 9.0);
    ui.set_design_mode(true);
    ui.set_prop(l, "source", "assets/lottie/outro.json").unwrap();
    paint_at(&mut ui, f, 10.0);
    assert_eq!(errors.borrow().len(), 3, "{:?}", errors.borrow());
}
