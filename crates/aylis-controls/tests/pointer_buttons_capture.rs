//! O arrasto com o botão do meio e com o direito: quem recebeu o apertar segue recebendo os
//! movimentos e o soltar fora dele, como no esquerdo; o menu de contexto e o clique do meio
//! continuam como eram.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::{Form, MenuItem, Panel, PopupMenu, Tab, TabStrip};
use aylis_core::{ComponentId, EventArgs, PointF, PointerButton, PointerEvent, ScrollOptions, Ui};

type Log = Rc<RefCell<Vec<String>>>;

fn at(x: f32, y: f32, button: PointerButton) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), button, ..Default::default() }
}

/// Dois painéis lado a lado (100 x 100 cada), que anotam o que recebem do ponteiro.
fn scene() -> (Ui, ComponentId, ComponentId, ComponentId, Log) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("f", 300.0, 200.0));
    let left = ui.add(Panel::new(100.0, 100.0), form);
    let right = ui.add(Panel::new(100.0, 100.0), form);
    ui.control_mut(right).unwrap().set_position(100.0, 0.0);
    let log = Log::default();
    for (id, name) in [(left, "a"), (right, "b")] {
        for event in ["on_pointer_down", "on_pointer_move", "on_pointer_up", "on_click"] {
            let log = log.clone();
            ui.on(id, event, move |_, _, args| {
                let x = if let EventArgs::Pointer(e) = args { e.position.x } else { -1.0 };
                log.borrow_mut().push(format!("{name}.{} {x}", event.trim_start_matches("on_")));
            });
        }
    }
    ui.layout();
    (ui, form, left, right, log)
}

fn taken(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.borrow_mut())
}

#[test]
fn the_middle_and_the_right_button_drag_outside_the_control() {
    for button in [PointerButton::Middle, PointerButton::Secondary] {
        let (mut ui, form, _, _, log) = scene();
        ui.pointer_down(form, at(50.0, 50.0, button));
        // Os movimentos da plataforma chegam com o botão padrão, como do winit.
        ui.pointer_move(form, at(150.0, 50.0, PointerButton::Primary));
        ui.pointer_leave(form);
        ui.pointer_move(form, at(-40.0, 50.0, PointerButton::Primary));
        ui.pointer_up(form, at(150.0, 50.0, button));
        assert_eq!(taken(&log), ["a.pointer_down 50", "a.pointer_move 150", "a.pointer_move -40", "a.pointer_up 150"], "{button:?}");
        // Solto, o ponteiro volta a quem está embaixo dele, e nada disso é um clique.
        ui.pointer_move(form, at(150.0, 60.0, PointerButton::Primary));
        ui.pointer_up(form, at(150.0, 60.0, button));
        assert_eq!(taken(&log), ["b.pointer_move 50", "b.pointer_up 50"], "{button:?}");
    }
}

#[test]
fn only_the_button_that_started_the_drag_ends_it_and_the_left_keeps_its_own() {
    let (mut ui, form, _, _, log) = scene();
    ui.pointer_down(form, at(50.0, 50.0, PointerButton::Middle));
    // Um clique do esquerdo no vizinho, no meio do arrasto: clique normal.
    ui.pointer_down(form, at(150.0, 50.0, PointerButton::Primary));
    ui.pointer_up(form, at(150.0, 50.0, PointerButton::Primary));
    assert_eq!(taken(&log), ["a.pointer_down 50", "b.pointer_down 50", "b.pointer_up 50", "b.click -1"]);
    // O arrasto do meio continua no primeiro.
    ui.pointer_move(form, at(170.0, 50.0, PointerButton::Primary));
    ui.pointer_up(form, at(170.0, 50.0, PointerButton::Middle));
    assert_eq!(taken(&log), ["a.pointer_move 170", "a.pointer_up 170"]);
}

#[test]
fn a_cancel_or_a_freed_control_ends_the_capture() {
    let (mut ui, form, left, _, log) = scene();
    ui.pointer_down(form, at(50.0, 50.0, PointerButton::Middle));
    ui.pointer_cancel(form);
    taken(&log);
    ui.pointer_move(form, at(150.0, 50.0, PointerButton::Primary));
    assert_eq!(taken(&log), ["b.pointer_move 50"]);
    ui.pointer_down(form, at(50.0, 50.0, PointerButton::Secondary));
    ui.free(left);
    taken(&log);
    ui.pointer_move(form, at(150.0, 50.0, PointerButton::Primary));
    ui.pointer_up(form, at(150.0, 50.0, PointerButton::Secondary));
    assert_eq!(taken(&log), ["b.pointer_move 50", "b.pointer_up 50"]);
}

/// O menu de contexto abre como antes: no controle embaixo do ponteiro ao soltar.
#[test]
fn the_context_menu_opens_on_what_is_under_the_pointer_as_before() {
    let (mut ui, form, left, right, _) = scene();
    let menu = ui.add(PopupMenu::default(), form);
    ui.add(MenuItem::new("Abrir"), menu);
    ui.set_prop(left, "popup_menu", menu).unwrap();
    let opened = |ui: &mut Ui, down: f32, up: f32| {
        ui.pointer_down(form, at(down, 50.0, PointerButton::Secondary));
        ui.pointer_up(form, at(up, 50.0, PointerButton::Secondary));
        let open = !ui.open_popups(form).is_empty() || ui.children(form).len() > 3;
        // Fecha para a volta seguinte.
        ui.pointer_down(form, at(280.0, 190.0, PointerButton::Primary));
        ui.pointer_up(form, at(280.0, 190.0, PointerButton::Primary));
        open
    };
    assert!(opened(&mut ui, 50.0, 50.0), "o clique direito abre");
    assert!(!opened(&mut ui, 150.0, 150.0), "o vizinho não tem menu");
    assert!(opened(&mut ui, 150.0, 50.0), "soltar em cima de quem tem menu abre");
    assert!(!opened(&mut ui, 50.0, 150.0), "soltar em cima de quem não tem menu não abre");
    let _ = right;
}

#[test]
fn the_middle_click_still_closes_a_tab_and_the_auto_scroll_takes_the_gesture() {
    let (mut ui, form, _, _, _) = scene();
    let strip = ui.add(TabStrip::default(), form);
    ui.control_mut(strip).unwrap().set_rect(0.0, 120.0, 300.0, 36.0);
    let tab = |title: &str| Tab { title: title.into(), ..Default::default() };
    ui.get_mut::<TabStrip>(strip).unwrap().set_tabs(vec![tab("um"), tab("dois")], 0);
    ui.set_prop(strip, "closable", true).unwrap();
    let closed = Log::default();
    let l = closed.clone();
    ui.on(strip, "on_close", move |_, _, args| l.borrow_mut().push(format!("{args:?}")));
    ui.layout();
    let _ = aylis_skia::SkiaRenderer::new().render_rgba(300, 200, 1.0, aylis_core::Color::WHITE, |c| ui.paint(form, c));
    ui.pointer_down(form, at(20.0, 135.0, PointerButton::Middle));
    ui.pointer_up(form, at(20.0, 135.0, PointerButton::Middle));
    assert_eq!(closed.borrow().len(), 1, "o clique do meio fecha a aba");

    // Sobre algo que rola, com a rolagem do meio ligada, o gesto é dela: depois de soltar, o
    // ponteiro não fica preso em quem foi apertado.
    let (mut ui, form, _, right, log) = scene();
    ui.set_scroll_options(ScrollOptions { middle_button: true, ..Default::default() });
    let sb = ui.add(aylis_controls::ScrollBox::default(), form);
    ui.control_mut(sb).unwrap().set_rect(0.0, 100.0, 100.0, 100.0);
    let tall = ui.add(Panel::new(80.0, 900.0), sb);
    let l = log.clone();
    ui.on(tall, "on_pointer_move", move |_, _, _| l.borrow_mut().push("tall.move".into()));
    ui.layout();
    ui.pointer_down(form, at(20.0, 150.0, PointerButton::Middle));
    ui.pointer_move(form, at(20.0, 190.0, PointerButton::Primary));
    ui.pointer_up(form, at(20.0, 190.0, PointerButton::Middle));
    taken(&log);
    ui.pointer_move(form, at(150.0, 50.0, PointerButton::Primary));
    assert_eq!(taken(&log), ["b.pointer_move 50"]);
    let _ = right;
}
