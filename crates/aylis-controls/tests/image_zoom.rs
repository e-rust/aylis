//! O zoom do `Image` pelo mouse e pelo código (`wheel_zoom`, `drag_pan`, `max_zoom`,
//! `zoom_bounds`, `view`, `set_view`, `zoom_at`).

use std::cell::Cell;
use std::rc::Rc;

use aylis_controls::{Form, ImageView, ImageViewport};
use aylis_core::{ComponentId, CursorShape, Image, Modifiers, PointF, PointerButton, PointerEvent, PointerKind, PropValue, RectF, Ui, WheelEvent};

/// Uma imagem de 800 x 400 num controle de 300 x 300: sem zoom, fica em (0, 75), 300 x 150.
fn scene(props: &[(&str, PropValue)]) -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("f", 300.0, 300.0));
    let view = ui.add(ImageView::default(), form);
    ui.control_mut(view).unwrap().set_rect(0.0, 0.0, 300.0, 300.0);
    set_picture(&mut ui, view, 800, 400);
    for (name, value) in props {
        ui.set_prop(view, name, value.clone()).unwrap();
    }
    ui.layout();
    (ui, form, view)
}

fn mouse_scene() -> (Ui, ComponentId, ComponentId) {
    scene(&[("zoomable", true.into()), ("wheel_zoom", true.into()), ("drag_pan", true.into()), ("max_zoom", 8.0.into()), ("zoom_bounds", "image".into())])
}

fn set_picture(ui: &mut Ui, view: ComponentId, w: u32, h: u32) {
    ui.get_mut::<ImageView>(view).unwrap().set_picture(Some(Image::rgba(w, h, vec![200; (w * h * 4) as usize])));
}

fn wheel(ui: &mut Ui, form: ComponentId, at: PointF, delta: f32) {
    ui.wheel(form, WheelEvent { position: at, delta: PointF::new(0.0, delta), lines: true, ..Default::default() });
}

fn mouse(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), button: PointerButton::Primary, kind: PointerKind::Mouse, ..Default::default() }
}

fn view_of(ui: &Ui, view: ComponentId) -> ImageViewport {
    ImageView::view(ui, view).unwrap()
}

fn rect(ui: &Ui, view: ComponentId) -> RectF {
    ImageView::image_rect(ui, view).unwrap()
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.05
}

const WHOLE: RectF = RectF { x: 0.0, y: 75.0, width: 300.0, height: 150.0 };

#[test]
fn the_wheel_zooms_around_the_pointer_and_comes_back_whole() {
    let (mut ui, form, view) = mouse_scene();
    let at = PointF::new(100.0, 150.0);
    let under = ImageView::to_image(&ui, view, at).unwrap();
    // Longe das bordas, o ponto sob o mouse fica no lugar.
    for i in 1..=8 {
        wheel(&mut ui, form, at, 100.0);
        let now = ImageView::to_image(&ui, view, at).unwrap();
        assert!((now.x - under.x).abs() < 0.5 && (now.y - under.y).abs() < 0.5, "{i}: {under:?} -> {now:?}");
    }
    assert!((view_of(&ui, view).zoom - 1.0018f32.powi(800)).abs() < 0.01);
    for _ in 0..8 {
        wheel(&mut ui, form, at, -100.0);
    }
    assert_eq!(view_of(&ui, view), ImageViewport { zoom: 1.0, offset: PointF::ZERO });
    assert_eq!(rect(&ui, view), WHOLE);
    // O touchpad: passos pequenos também somam.
    for _ in 0..100 {
        wheel(&mut ui, form, at, 0.2);
    }
    assert!((view_of(&ui, view).zoom - 1.0018f32.powi(20)).abs() < 0.001);
    // O teto é o `max_zoom`, e baixar o teto baixa o zoom.
    for _ in 0..40 {
        wheel(&mut ui, form, at, 100.0);
    }
    assert_eq!(view_of(&ui, view).zoom, 8.0);
    ui.set_prop(view, "max_zoom", 3.0).unwrap();
    assert_eq!(view_of(&ui, view).zoom, 3.0);
}

#[test]
fn the_bounds_of_the_image_leave_no_gap() {
    let (mut ui, _, view) = mouse_scene();
    // A 4x, 1200 x 600: maior nos dois eixos, encosta em cada borda.
    ImageView::set_view(&mut ui, view, 4.0, PointF::new(9999.0, 9999.0));
    let r = rect(&ui, view);
    assert!(close(r.x, 0.0) && close(r.y, 0.0) && close(r.width, 1200.0) && close(r.height, 600.0), "{r:?}");
    ImageView::set_view(&mut ui, view, 4.0, PointF::new(-9999.0, -9999.0));
    let r = rect(&ui, view);
    assert!(close(r.right(), 300.0) && close(r.bottom(), 300.0), "{r:?}");
    // A 1,5x, 450 x 225: cabe na altura, e fica no meio dela.
    for y in [-9999.0, 9999.0] {
        ImageView::set_view(&mut ui, view, 1.5, PointF::new(0.0, y));
        let r = rect(&ui, view);
        assert!(close(r.y, 37.5) && close(r.height, 225.0) && close(r.x, 0.0), "{r:?}");
    }
    // Outra proporção com o mesmo zoom (ou o controle de outro tamanho): continua sem vão.
    ImageView::set_view(&mut ui, view, 4.0, PointF::new(-9999.0, -9999.0));
    set_picture(&mut ui, view, 400, 800);
    let r = rect(&ui, view);
    assert_eq!(view_of(&ui, view).zoom, 4.0, "trocar a imagem mantém o zoom");
    assert!(r.x <= 0.05 && r.y <= 0.05 && r.right() >= 299.95 && r.bottom() >= 299.95, "{r:?}");
    ui.control_mut(view).unwrap().set_rect(0.0, 0.0, 500.0, 200.0);
    ui.layout();
    let r = rect(&ui, view);
    assert!(r.y <= 0.05 && r.bottom() >= 199.95 && close(r.x, (500.0 - r.width) / 2.0), "{r:?}");
}

#[test]
fn the_mouse_drags_and_two_clicks_bring_the_whole_image_back() {
    let (mut ui, form, view) = mouse_scene();
    let clicks = Rc::new(Cell::new(0));
    let c = clicks.clone();
    ui.on(view, "on_click", move |_, _, _| c.set(c.get() + 1));
    let drag = |ui: &mut Ui| {
        ui.pointer_down(form, mouse(150.0, 150.0));
        let pressed = ui.cursor(form);
        ui.pointer_move(form, mouse(120.0, 140.0));
        ui.pointer_up(form, mouse(120.0, 140.0));
        ui.process_events();
        pressed
    };
    ui.set_prop(view, "cursor", "pointer").unwrap();
    ui.pointer_move(form, mouse(150.0, 150.0));
    // Sem ampliar: nada anda, o cursor é o do app e o clique é um clique.
    assert_ne!(drag(&mut ui), CursorShape::Grabbing);
    assert_eq!((rect(&ui, view), clicks.get()), (WHOLE, 1));
    ui.set_time(10.0);
    ImageView::zoom_at(&mut ui, view, 4.0, PointF::new(150.0, 150.0));
    assert_eq!(ui.cursor(form), CursorShape::Grab);
    let before = rect(&ui, view);
    assert_eq!(drag(&mut ui), CursorShape::Grabbing);
    let after = rect(&ui, view);
    assert!(close(after.x, before.x - 30.0) && close(after.y, before.y - 10.0), "{before:?} -> {after:?}");
    assert_eq!((ui.cursor(form), clicks.get()), (CursorShape::Grab, 1), "arrastar não é clicar");
    // O clique parado continua sendo um clique; o segundo volta à imagem inteira.
    ui.set_time(20.0);
    for time in [20.0, 20.1] {
        ui.set_time(time);
        ui.pointer_down(form, mouse(200.0, 200.0));
        ui.pointer_up(form, mouse(200.0, 200.0));
    }
    ui.process_events();
    assert_eq!((rect(&ui, view), clicks.get()), (WHOLE, 3));
    assert_eq!(ui.get_prop(view, "cursor").ok(), Some(PropValue::enum_value(CursorShape::Pointer)), "o cursor do app volta");
    // Arraste cancelado (a janela perdeu o foco): solto.
    ui.set_time(30.0);
    ImageView::zoom_at(&mut ui, view, 4.0, PointF::new(150.0, 150.0));
    ui.pointer_down(form, mouse(150.0, 150.0));
    ui.pointer_cancel(form);
    let before = rect(&ui, view);
    ui.pointer_move(form, mouse(100.0, 100.0));
    assert_eq!(rect(&ui, view), before);
}

#[test]
fn the_defaults_stay_as_they_were() {
    let (mut ui, form, view) = scene(&[("zoomable", true.into())]);
    let at = PointF::new(150.0, 150.0);
    wheel(&mut ui, form, at, 100.0);
    assert_eq!(view_of(&ui, view).zoom, 1.0, "a roda sem o Ctrl não amplia");
    for i in 1..=30 {
        ui.zoom_wheel(form, WheelEvent { position: at, delta: PointF::new(0.0, 100.0), modifiers: Modifiers { ctrl: true, ..Default::default() }, ..Default::default() });
        assert!((view_of(&ui, view).zoom - 1.1f32.powi(i).min(5.0)).abs() < 0.001, "de 10 em 10%, até 5x");
    }
    let before = rect(&ui, view);
    ui.pointer_down(form, mouse(150.0, 150.0));
    ui.pointer_move(form, mouse(100.0, 100.0));
    ui.pointer_up(form, mouse(100.0, 100.0));
    assert_eq!((rect(&ui, view), ui.cursor(form)), (before, CursorShape::Default), "o mouse não arrasta");
    // As faixas vazias do `contain` andam junto.
    ImageView::set_view(&mut ui, view, 4.0, PointF::new(0.0, 9999.0));
    assert!(close(rect(&ui, view).y, 300.0));
}

/// A tela em que o arrasto desenha: `zoomable` desligado, e o código move a vista.
#[test]
fn the_code_reads_and_moves_the_view() {
    let (mut ui, _, view) = scene(&[("zoom_bounds", "image".into())]);
    let changes = Rc::new(Cell::new(0));
    let n = changes.clone();
    ui.on(view, "on_transform", move |_, _, _| n.set(n.get() + 1));
    let at = PointF::new(100.0, 150.0);
    let under = ImageView::to_image(&ui, view, at).unwrap();
    ImageView::zoom_at(&mut ui, view, 3.0, at);
    let now = ImageView::to_image(&ui, view, at).unwrap();
    assert!((now.x - under.x).abs() < 0.5 && (now.y - under.y).abs() < 0.5);
    let v = view_of(&ui, view);
    ImageView::set_view(&mut ui, view, v.zoom, PointF::new(v.offset.x - 20.0, v.offset.y));
    assert_eq!(view_of(&ui, view), ImageViewport { zoom: 3.0, offset: PointF::new(v.offset.x - 20.0, v.offset.y) });
    ui.process_events();
    assert_eq!(changes.get(), 2);
    // O mesmo lugar não avisa de novo.
    let v = view_of(&ui, view);
    ImageView::set_view(&mut ui, view, v.zoom, v.offset);
    ui.process_events();
    assert_eq!(changes.get(), 2);
    // Pelo nome, e com número inválido.
    let json = ui.invoke(view, "view", &[]).unwrap();
    let json: serde_json::Value = serde_json::from_str(json.to_str().unwrap()).unwrap();
    assert_eq!(json["zoom"], 3.0);
    assert!(ui.invoke(view, "set_view", &[2.0.into()]).is_err());
    assert!(ui.invoke(view, "zoom_at", &[f32::NAN.into(), 0.0.into(), 0.0.into()]).is_err());
    ImageView::set_view(&mut ui, view, 1.0, PointF::ZERO);
    assert_eq!(rect(&ui, view), WHOLE);
}
