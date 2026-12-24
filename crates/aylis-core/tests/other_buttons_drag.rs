//! O arrasto com o botão do meio e com o direito no núcleo: o componente que recebeu o apertar
//! recebe os movimentos e o soltar fora dele, e o cancelamento.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use aylis_core::*;
use common::boxy;

struct Probe {
    base: ControlBase,
    log: Rc<RefCell<Vec<&'static str>>>,
}

impl Component for Probe {
    fn class_name(&self) -> &'static str {
        "Probe"
    }
    fn control(&self) -> Option<&ControlBase> {
        Some(&self.base)
    }
    fn control_mut(&mut self) -> Option<&mut ControlBase> {
        Some(&mut self.base)
    }
    fn pointer_down(&mut self, _: &mut EventCtx<'_>, _: &PointerEvent) {
        self.log.borrow_mut().push("down");
    }
    fn pointer_move(&mut self, _: &mut EventCtx<'_>, _: &PointerEvent) {
        self.log.borrow_mut().push("move");
    }
    fn pointer_up(&mut self, _: &mut EventCtx<'_>, _: &PointerEvent) {
        self.log.borrow_mut().push("up");
    }
    fn pointer_cancel(&mut self, _: &mut EventCtx<'_>) {
        self.log.borrow_mut().push("cancel");
    }
    fn click(&mut self, _: &mut EventCtx<'_>) {
        self.log.borrow_mut().push("click");
    }
}

fn at(x: f32, button: PointerButton) -> PointerEvent {
    PointerEvent { position: PointF::new(x, 10.0), button, ..Default::default() }
}

#[test]
fn the_other_buttons_keep_the_pointer_until_released() {
    for button in [PointerButton::Middle, PointerButton::Secondary] {
        let mut ui = Ui::new();
        let root = ui.add_root(boxy(300.0, 100.0));
        let log = Rc::default();
        ui.add(Probe { base: ControlBase::new(50.0, 50.0), log: Rc::clone(&log) }, root);
        ui.layout();
        ui.pointer_down(root, at(10.0, button));
        ui.pointer_move(root, at(200.0, PointerButton::Primary));
        ui.pointer_up(root, at(200.0, button));
        ui.pointer_move(root, at(210.0, PointerButton::Primary));
        assert_eq!(*log.borrow(), ["down", "move", "up"], "{button:?}");
        log.borrow_mut().clear();
        ui.pointer_down(root, at(10.0, button));
        ui.pointer_cancel(root);
        ui.pointer_move(root, at(200.0, PointerButton::Primary));
        assert_eq!(*log.borrow(), ["down", "cancel"], "{button:?}");
    }
}
