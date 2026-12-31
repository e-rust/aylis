//! O `RecordButton` parado não pede quadros: numa janela de verdade, a tela só volta a pintar
//! gravando (o pulso) ou finalizando (o arco). A sonda sem janela não vê o laço.
//!
//! Abre uma janela, por isso fica fora da bateria do `test-all`:
//!
//! ```text
//! cargo test -p aylis-platform-winit --features cpu --test idle_record_button
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::{Form, RecordButton};
use aylis_core::{Canvas, Component, ControlBase, PaintCtx, Ui};

/// O botão dentro de um componente que conta as pinturas da tela.
struct Counter {
    base: ControlBase,
    paints: Rc<RefCell<u32>>,
}

impl Component for Counter {
    aylis_core::leaf_control!("PaintCounter");

    fn paint(&self, _: &mut dyn Canvas, _: &PaintCtx<'_>) {
        *self.paints.borrow_mut() += 1;
    }
}

fn main() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("aylis — o botão de gravar parado", 300.0, 200.0));
    let paints: Rc<RefCell<u32>> = Rc::default();
    let counter = ui.add(Counter { base: ControlBase::new(200.0, 160.0), paints: paints.clone() }, form);
    let button = ui.add(RecordButton::default(), counter);

    let failures: Rc<RefCell<Vec<String>>> = Rc::default();
    // Cada estado: 300 ms para assentar e 1 s contando.
    let states: [(&str, &[(&str, bool)], bool); 4] = [
        ("parado", &[], false),
        ("gravando", &[("recording", true)], true),
        ("pausado", &[("paused", true)], false),
        ("parado de novo", &[("recording", false), ("paused", false)], false),
    ];
    for (i, (name, props, moves)) in states.into_iter().enumerate() {
        let at = 800 + i as u64 * 1500;
        let start: Rc<RefCell<u32>> = Rc::default();
        ui.set_timeout(at, move |ui| {
            for (prop, value) in props {
                ui.set_prop(button, prop, *value).unwrap();
            }
        });
        let (p, s) = (paints.clone(), start.clone());
        ui.set_timeout(at + 300, move |_| *s.borrow_mut() = *p.borrow());
        let (p, f) = (paints.clone(), failures.clone());
        ui.set_timeout(at + 1300, move |_| {
            let count = *p.borrow() - *start.borrow();
            println!("{name}: {count} quadros em 1 s");
            if (count > 5) != moves {
                f.borrow_mut().push(format!("{name}: {count} quadros em 1 s"));
            }
        });
    }
    ui.set_timeout(7000, |ui| ui.request_close());
    aylis_platform_winit::run(ui, form).expect("o laço da janela");
    let failures = failures.borrow();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    println!("idle_record_button: ok");
}
