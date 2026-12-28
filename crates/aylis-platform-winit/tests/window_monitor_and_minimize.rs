//! Três defeitos de janela no Windows (24/12): a minimizada com barra própria tem 160 × 28 e não
//! zero, e o form refazia o layout e pintava nesse tamanho (a volta mostrava o quadro esticado); a
//! janela maior que a tela abria centrada, com a barra de título acima dela; e a tela cheia levava
//! a janela ao monitor em que ela abriu, e não ao que ela está (só com dois monitores).
//!
//! Abre janelas de verdade, por isso fica fora da bateria do `test-all`:
//!
//! ```text
//! cargo test -p aylis-platform-winit --features cpu --test window_monitor_and_minimize
//! ```

fn main() {
    #[cfg(windows)]
    windows_main::run();
}

#[cfg(windows)]
mod windows_main {
    use std::cell::RefCell;
    use std::rc::Rc;

    use aylis_controls::{Form, Label};
    use aylis_core::{ComponentId, PropValue, Ui, WindowCommand};
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowRect};
    use windows::core::PCWSTR;

    const MAIN: &str = "aylis — janela com barra própria";
    const HUGE: &str = "aylis — janela maior que a tela";
    const FITTED: &str = "aylis — janela do tamanho da tela";

    type Failures = Rc<RefCell<Vec<String>>>;

    fn rect(title: &str) -> RECT {
        let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
        let mut r = RECT::default();
        // SAFETY: o título é uma string UTF-16 terminada em zero, viva durante a chamada; o
        // retângulo é local.
        unsafe {
            if let Ok(h) = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) {
                let _ = GetWindowRect(h, &mut r);
            }
        }
        r
    }

    fn size(ui: &Ui, form: ComponentId) -> (f32, f32) {
        ui.control(form).map_or((0.0, 0.0), |cb| (cb.width(), cb.height()))
    }

    /// O índice do monitor em que está o meio da janela.
    fn monitor_of(ui: &Ui, title: &str) -> Option<usize> {
        let r = rect(title);
        let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        ui.monitors().iter().position(|m| x >= m.x && y >= m.y && x < m.x + m.width as i32 && y < m.y + m.height as i32)
    }

    pub fn run() {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let form = ui.add_root(Form::new(MAIN, 900.0, 600.0));
        ui.set_prop(form, "border_style", "custom").unwrap();
        ui.set_prop(form, "monitor", 0i64).unwrap();
        ui.add(Label::new("Conferência das janelas"), form);
        let huge = ui.add_root(Form::new(HUGE, 6000.0, 5000.0));
        ui.set_prop(huge, "position", "center").unwrap();
        let fitted = ui.add_root(Form::new(FITTED, 6000.0, 5000.0));
        ui.set_prop(fitted, "fit_to_screen", true).unwrap();

        let failures: Failures = Rc::default();
        let resized: Rc<RefCell<usize>> = Rc::default();
        let count = resized.clone();
        ui.on(form, "on_resize", move |_, _, _| *count.borrow_mut() += 1);

        let before = Rc::new(RefCell::new(((0.0, 0.0), 0usize, None)));
        let (b, r) = (before.clone(), resized.clone());
        ui.set_timeout(800, move |ui| {
            *b.borrow_mut() = (size(ui, form), *r.borrow(), None);
            ui.window_command(form, WindowCommand::Minimize);
        });
        let b = before.clone();
        ui.set_timeout(1500, move |ui| {
            b.borrow_mut().2 = ui.last_frame();
            ui.request_repaint();
        });
        let (b, r, f) = (before.clone(), resized.clone(), failures.clone());
        ui.set_timeout(2100, move |ui| {
            let (was, resizes, frame) = *b.borrow();
            if size(ui, form) != was || *r.borrow() != resizes {
                f.borrow_mut().push(format!("minimizada, o form foi de {was:?} a {:?} ({} on_resize)", size(ui, form), *r.borrow() - resizes));
            }
            if ui.last_frame() != frame {
                f.borrow_mut().push("minimizada, a janela pintou um quadro".into());
            }
            ui.window_command(form, WindowCommand::Restore);
        });
        let (b, f) = (before.clone(), failures.clone());
        ui.set_timeout(2900, move |ui| {
            if size(ui, form) != b.borrow().0 || ui.last_frame() == b.borrow().2 {
                f.borrow_mut().push(format!("na volta, o form está com {:?} e o quadro é {:?}", size(ui, form), ui.last_frame()));
            }
            ui.show(huge).unwrap();
        });
        let f = failures.clone();
        ui.set_timeout(3900, move |ui| {
            let (r, primary) = (rect(HUGE), ui.monitors().iter().find(|m| m.primary).cloned());
            if primary.is_some_and(|m| r.top < m.work_y || r.right == r.left) {
                f.borrow_mut().push(format!("a janela maior que a tela abriu em {r:?}, com a barra de título para fora"));
            }
            ui.close(huge);
            ui.show(fitted).unwrap();
            if ui.monitors().len() > 1 {
                ui.window_command(form, WindowCommand::MoveToMonitor(1));
            }
        });
        let f = failures.clone();
        ui.set_timeout(4600, move |ui| {
            // Com `fit_to_screen`, a mesma janela cabe na área útil (a borda invisível do Windows
            // passa uns pixels dos lados).
            let (r, primary) = (rect(FITTED), ui.monitors().iter().find(|m| m.primary).cloned());
            if let Some(m) = primary {
                let (_, _, w, h) = m.work_area();
                let slack = (12.0 * m.scale) as i32;
                println!("fit_to_screen: {r:?} em {:?}, form {:?}", m.work_area(), size(ui, fitted));
                if r.top < m.work_y || r.left < m.x - slack || r.right - r.left > w as i32 + slack || r.bottom > m.work_y + h as i32 + slack || r.bottom - r.top < h as i32 - 3 * slack {
                    f.borrow_mut().push(format!("com fit_to_screen, a janela é {r:?} numa área útil de {w} x {h}"));
                }
            }
            ui.close(fitted);
        });
        ui.set_timeout(4900, move |ui| ui.window_command(form, WindowCommand::SetFullscreen(true)));
        let f = failures.clone();
        ui.set_timeout(5700, move |ui| {
            if ui.monitors().len() > 1 {
                if monitor_of(ui, MAIN) != Some(1) {
                    f.borrow_mut().push(format!("a tela cheia foi para o monitor {:?}, e a janela estava no 1", monitor_of(ui, MAIN)));
                }
                ui.window_command(form, WindowCommand::SetFullscreen(false));
            } else {
                println!("window_monitor_and_minimize: um monitor só, a tela cheia não foi conferida");
            }
        });
        // O `monitor` trocado com a janela aberta é um pedido do app: a tela cheia vai para ele.
        ui.set_timeout(6500, move |ui| {
            if ui.monitors().len() > 1 {
                ui.window_command(form, WindowCommand::MoveToMonitor(0));
                ui.set_prop(form, "monitor", PropValue::Int(1)).unwrap();
                ui.window_command(form, WindowCommand::SetFullscreen(true));
            }
        });
        let f = failures.clone();
        ui.set_timeout(7500, move |ui| {
            if ui.monitors().len() > 1 && monitor_of(ui, MAIN) != Some(1) {
                f.borrow_mut().push(format!("com o `monitor` trocado para 1, a tela cheia foi para {:?}", monitor_of(ui, MAIN)));
            }
            ui.request_close();
        });
        aylis_platform_winit::run(ui, form).expect("o laço da janela");
        let failures = failures.borrow();
        assert!(failures.is_empty(), "{}", failures.join("\n"));
        println!("window_monitor_and_minimize: ok");
    }
}
