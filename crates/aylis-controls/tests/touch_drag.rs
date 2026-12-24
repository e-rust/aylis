//! Os controles em que arrastar É o uso (desenhar, escolher a cor, recortar) ficam com o dedo; nos
//! outros, arrastar o dedo rola o contêiner. O `pan_on_touch` diz qual é o caso.

use aylis_controls::{ColorPicker, CropBox, Form, PaintCanvas};
use aylis_core::*;

fn finger(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), kind: PointerKind::Touch, ..Default::default() }
}

fn swipe(ui: &mut Ui, form: ComponentId, from: (f32, f32), to: (f32, f32)) {
    ui.pointer_down(form, finger(from.0, from.1));
    ui.pointer_move(form, finger((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0));
    ui.pointer_move(form, finger(to.0, to.1));
    ui.pointer_up(form, finger(to.0, to.1));
}

#[test]
fn the_finger_draws_on_the_paint_canvas() {
    for tool in ["arrow", "pencil", "line"] {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let form = ui.add_root(Form::new("p", 400.0, 300.0));
        let pc = ui.add(PaintCanvas::default(), form);
        ui.control_mut(pc).unwrap().set_rect(0.0, 0.0, 200.0, 100.0);
        ui.invoke(pc, "new", &[PropValue::Int(200), PropValue::Int(100)]).unwrap();
        ui.set_prop(pc, "tool", tool).unwrap();
        ui.layout();
        swipe(&mut ui, form, (20.0, 50.0), (150.0, 50.0));
        let at = |x| ui.get::<PaintCanvas>(pc).unwrap().bitmap().get(x, 50).unwrap();
        assert_eq!(at(85), Color::rgb(0, 0, 0), "{tool}: o dedo desenha");
    }
}

#[test]
fn pan_on_touch_is_a_property() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("p", 400.0, 300.0));
    let pc = ui.add(PaintCanvas::default(), form);
    let crop = ui.add(CropBox::default(), form);
    let color = ui.add(ColorPicker::default(), form);
    let panel = ui.add(aylis_controls::Panel::new(50.0, 50.0), form);
    for id in [pc, crop, color] {
        assert_eq!(ui.get_prop(id, "pan_on_touch").unwrap(), PropValue::Bool(false));
    }
    assert_eq!(ui.get_prop(panel, "pan_on_touch").unwrap(), PropValue::Bool(true));
    ui.set_prop(panel, "pan_on_touch", false).unwrap();
    assert_eq!(ui.get_prop(panel, "pan_on_touch").unwrap(), PropValue::Bool(false));
}
