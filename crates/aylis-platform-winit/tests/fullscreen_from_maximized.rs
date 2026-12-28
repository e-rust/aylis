//! A tela cheia pedida com a janela maximizada (28/12): com barra própria (`border_style: custom`),
//! o form ficava sem a faixa da barra de tarefas (2560 × 1392 num monitor de 2560 × 1440), e a volta
//! deixava a janela por cima dela, em vez de maximizada como antes. E o `monitor` trocado pelo app
//! não vale mais depois que a janela foi levada a outro monitor (só com dois monitores).
//!
//! Abre janelas de verdade, por isso fica fora da bateria do `test-all`:
//!
//! ```text
//! cargo test -p aylis-platform-winit --features cpu --test fullscreen_from_maximized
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
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowRect, IsZoomed};
    use windows::core::PCWSTR;

    const TITLES: [&str; 2] = ["aylis — tela cheia, barra própria", "aylis — tela cheia, barra do sistema"];

    type Failures = Rc<RefCell<Vec<String>>>;

    /// O retângulo da janela e se ela está maximizada.
    fn state(title: &str) -> ((i32, i32, i32, i32), bool) {
        let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
        let mut r = RECT::default();
        // SAFETY: o título é uma string UTF-16 terminada em zero, viva durante a chamada; o
        // retângulo é local.
        let zoomed = unsafe {
            FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())).is_ok_and(|h| {
                let _ = GetWindowRect(h, &mut r);
                IsZoomed(h).as_bool()
            })
        };
        ((r.left, r.top, r.right - r.left, r.bottom - r.top), zoomed)
    }

    fn size(ui: &Ui, form: ComponentId) -> (f32, f32) {
        ui.control(form).map_or((0.0, 0.0), |cb| (cb.width().round(), cb.height().round()))
    }

    fn monitor_of(ui: &Ui, title: &str) -> Option<usize> {
        let ((x, y, w, h), _) = state(title);
        let (x, y) = (x + w / 2, y + h / 2);
        ui.monitors().iter().position(|m| x >= m.x && y >= m.y && x < m.x + m.width as i32 && y < m.y + m.height as i32)
    }

    pub fn run() {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let forms = [0, 1].map(|i| {
            let form = ui.add_root(Form::new(TITLES[i], 900.0, 600.0));
            ui.set_prop(form, "border_style", if i == 0 { "custom" } else { "sizeable" }).unwrap();
            ui.add(Label::new("Conferência da tela cheia"), form);
            form
        });
        let failures: Failures = Rc::default();
        let mut at = 900;
        for (i, form) in forms.into_iter().enumerate() {
            let title = TITLES[i];
            if i == 1 {
                ui.set_timeout(at - 500, move |ui| {
                    ui.show(form).unwrap();
                });
            }
            let before = Rc::new(RefCell::new((((0, 0, 0, 0), false), (0.0, 0.0))));
            let normal = Rc::new(RefCell::new((0, 0, 0, 0)));
            let n = normal.clone();
            ui.set_timeout(at, move |ui| {
                *n.borrow_mut() = state(title).0;
                ui.window_command(form, WindowCommand::Maximize);
            });
            let b = before.clone();
            ui.set_timeout(at + 700, move |ui| {
                *b.borrow_mut() = (state(title), size(ui, form));
                ui.window_command(form, WindowCommand::SetFullscreen(true));
            });
            let f = failures.clone();
            ui.set_timeout(at + 1500, move |ui| {
                let m = ui.monitors()[monitor_of(ui, title).unwrap_or(0)].clone();
                let (rect, _) = state(title);
                let form_px = (size(ui, form).0 * m.scale as f32, size(ui, form).1 * m.scale as f32);
                println!("{title}: tela cheia {rect:?}, form {form_px:?}");
                if (form_px.0 - m.width as f32).abs() > 2.0 || (form_px.1 - m.height as f32).abs() > 2.0 || rect != (m.x, m.y, m.width as i32, m.height as i32) {
                    f.borrow_mut().push(format!("{title}: em tela cheia, a janela é {rect:?} e o form {form_px:?}, num monitor de {} × {}", m.width, m.height));
                }
                ui.window_command(form, WindowCommand::SetFullscreen(false));
            });
            let (b, f) = (before.clone(), failures.clone());
            ui.set_timeout(at + 2300, move |ui| {
                let now = (state(title), size(ui, form));
                println!("{title}: de volta {now:?}, antes {:?}", b.borrow());
                if now != *b.borrow() {
                    f.borrow_mut().push(format!("{title}: de volta da tela cheia, {now:?}; antes, {:?}", b.borrow()));
                }
                ui.window_command(form, WindowCommand::Restore);
            });
            let (n, f) = (normal.clone(), failures.clone());
            ui.set_timeout(at + 3000, move |ui| {
                if state(title).0 != *n.borrow() {
                    f.borrow_mut().push(format!("{title}: restaurada, {:?}; antes de maximizar, {:?}", state(title).0, n.borrow()));
                }
                if i == 1 {
                    ui.close(form);
                }
            });
            at += 3600;
        }
        // O app escolhe o monitor em que a janela já está, e ela é levada para o outro: a tela
        // cheia é a de onde ela está.
        let form = forms[0];
        ui.set_timeout(at, move |ui| {
            if ui.monitors().len() > 1 {
                ui.window_command(form, WindowCommand::MoveToMonitor(1));
            }
        });
        ui.set_timeout(at + 600, move |ui| {
            if ui.monitors().len() > 1 {
                ui.set_prop(form, "monitor", PropValue::Int(1)).unwrap();
            }
        });
        ui.set_timeout(at + 1000, move |ui| {
            if ui.monitors().len() > 1 {
                ui.window_command(form, WindowCommand::Place { monitor: 0, x: 80, y: 80, width: 900, height: 600, activate: false });
            }
        });
        ui.set_timeout(at + 1600, move |ui| ui.window_command(form, WindowCommand::SetFullscreen(true)));
        let f = failures.clone();
        ui.set_timeout(at + 2400, move |ui| {
            if ui.monitors().len() > 1 {
                println!("tela cheia depois de mudar de monitor: {:?}", monitor_of(ui, TITLES[0]));
                if monitor_of(ui, TITLES[0]) != Some(0) {
                    f.borrow_mut().push(format!("a tela cheia foi para o monitor {:?}, e a janela estava no 0", monitor_of(ui, TITLES[0])));
                }
            } else {
                println!("fullscreen_from_maximized: um monitor só, a troca de monitor não foi conferida");
            }
            ui.request_close();
        });
        aylis_platform_winit::run(ui, forms[0]).expect("o laço da janela");
        let failures = failures.borrow();
        assert!(failures.is_empty(), "{}", failures.join("\n"));
        println!("fullscreen_from_maximized: ok");
    }
}
