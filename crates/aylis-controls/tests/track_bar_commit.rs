//! O `on_commit` do TrackBar: o valor em que o usuário parou (soltou o mouse ou a tecla, girou
//! a roda), uma vez por gesto e só se o valor mudou.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::{Button, Form, TrackBar};
use aylis_core::{ComponentId, EventArgs, Key, KeyEvent, PointF, PointerButton, PointerEvent, PropValue, Ui, WheelEvent};

type Log = Rc<RefCell<Vec<(&'static str, f64)>>>;

fn scene() -> (Ui, ComponentId, ComponentId, ComponentId, Log) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("f", 300.0, 200.0));
    let bar = ui.add(TrackBar::default(), form);
    ui.control_mut(bar).unwrap().set_rect(0.0, 0.0, 200.0, 30.0);
    let other = ui.add(Button::new("ok"), form);
    ui.control_mut(other).unwrap().set_position(0.0, 100.0);
    let log = Log::default();
    for (event, name) in [("on_change", "change"), ("on_commit", "commit")] {
        let log = log.clone();
        ui.on(bar, event, move |_, _, args| {
            let EventArgs::Value(PropValue::Float(v)) = args else { panic!("{args:?}") };
            log.borrow_mut().push((name, *v));
        });
    }
    ui.layout();
    (ui, form, bar, other, log)
}

fn at(x: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, 15.0), ..Default::default() }
}

fn key(key: Key) -> KeyEvent {
    KeyEvent { key, ..Default::default() }
}

fn commits(log: &Log) -> Vec<f64> {
    std::mem::take(&mut *log.borrow_mut()).iter().filter(|(n, _)| *n == "commit").map(|(_, v)| *v).collect()
}

fn value(ui: &Ui, bar: ComponentId) -> f64 {
    ui.get_prop(bar, "value").unwrap().to_f64().unwrap()
}

#[test]
fn a_drag_commits_once_when_released() {
    let (mut ui, form, bar, _, log) = scene();
    ui.pointer_down(form, at(40.0));
    ui.pointer_move(form, at(80.0));
    ui.pointer_move(form, at(120.0));
    assert!(log.borrow().iter().all(|(n, _)| *n == "change"), "arrastando, só o on_change");
    ui.pointer_up(form, at(120.0));
    let last = *log.borrow().last().unwrap();
    assert_eq!(last, ("commit", value(&ui, bar)));
    assert_eq!(commits(&log).len(), 1);
    // Um clique onde a bolinha já está não muda nada.
    ui.pointer_down(form, at(120.0));
    ui.pointer_up(form, at(120.0));
    assert!(commits(&log).is_empty());
    // O arrasto cancelado (a janela perdeu o foco) termina no valor de agora.
    ui.pointer_down(form, at(40.0));
    ui.pointer_cancel(form);
    assert_eq!(commits(&log), [value(&ui, bar)]);
    // O botão direito solto no meio do arrasto não termina o do esquerdo.
    ui.pointer_down(form, at(90.0));
    ui.pointer_up(form, PointerEvent { button: PointerButton::Secondary, ..at(90.0) });
    assert!(commits(&log).is_empty());
    ui.pointer_up(form, at(90.0));
    assert_eq!(commits(&log).len(), 1);
}

#[test]
fn a_held_key_commits_when_released_or_when_the_focus_leaves() {
    let (mut ui, form, bar, other, log) = scene();
    ui.set_focus(bar);
    for _ in 0..5 {
        ui.key_down(form, key(Key::Right));
    }
    assert!(log.borrow().len() >= 5 && log.borrow().iter().all(|(n, _)| *n == "change"), "{:?}", log.borrow());
    ui.key_up(form, key(Key::Right));
    assert_eq!(commits(&log), [value(&ui, bar)]);
    ui.key_up(form, key(Key::Right));
    assert!(commits(&log).is_empty(), "nada mudou desde o último");
    ui.key_down(form, key(Key::Right));
    ui.set_focus(other);
    assert_eq!(commits(&log), [value(&ui, bar)]);
}

#[test]
fn each_wheel_step_commits_and_the_code_does_not() {
    let (mut ui, form, bar, _, log) = scene();
    ui.set_focus(bar);
    let wheel = WheelEvent { position: PointF::new(50.0, 15.0), delta: PointF::new(0.0, 40.0), ..Default::default() };
    ui.wheel(form, wheel);
    ui.wheel(form, wheel);
    assert_eq!(commits(&log).len(), 2);
    ui.set_prop(bar, "value", 7.0).unwrap();
    ui.key_up(form, key(Key::Right));
    assert!(commits(&log).is_empty(), "mudar pelo código não é um gesto");
}
