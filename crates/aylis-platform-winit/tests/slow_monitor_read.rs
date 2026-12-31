//! O sistema que demora a responder sobre os monitores não para a tela (Windows): com seis monitores
//! em duas placas, cada aviso de mudança prendia a janela por segundos, porque a leitura (os modos de
//! vídeo, a taxa, os nomes) corria na thread dela. Aqui a leitura é atrasada de propósito
//! (`AYLIS_TEST_MONITOR_DELAY_MS`, só nas compilações de depuração), e um timer mede as paradas.
//!
//! Abre uma janela de verdade, por isso fica fora da bateria do `test-all`:
//!
//! ```text
//! cargo test -p aylis-platform-winit --features cpu --test slow_monitor_read
//! ```

fn main() {
    #[cfg(windows)]
    windows_main::run();
}

#[cfg(windows)]
mod windows_main {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use aylis_controls::{Form, Label};
    use aylis_core::Ui;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_DISPLAYCHANGE};
    use windows::core::{PCWSTR, w};

    const TITLE: PCWSTR = w!("aylis — monitores lentos");

    fn tick(ui: &mut Ui, last: Rc<Cell<Instant>>, worst: Rc<Cell<Duration>>) {
        worst.set(worst.get().max(last.get().elapsed()));
        last.set(Instant::now());
        ui.set_timeout(20, move |ui| tick(ui, last, worst));
    }

    pub fn run() {
        // SAFETY: nenhuma outra thread existe ainda.
        unsafe { std::env::set_var("AYLIS_TEST_MONITOR_DELAY_MS", "1500") };
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let main = ui.add_root(Form::new("aylis — monitores lentos", 500.0, 300.0));
        ui.add(Label::new("a tela não pode parar"), main);

        let worst = Rc::new(Cell::new(Duration::ZERO));
        let before = Rc::new(Cell::new(0));
        let w = worst.clone();
        ui.set_timeout(1000, move |ui| tick(ui, Rc::new(Cell::new(Instant::now())), w));
        let b = before.clone();
        for at in [1500, 1700] {
            let b = b.clone();
            ui.set_timeout(at, move |ui| {
                b.set(ui.monitors().len());
                // SAFETY: a janela é deste processo; a mensagem não leva ponteiro.
                unsafe {
                    let hwnd = FindWindowW(None, TITLE).expect("a janela do teste");
                    PostMessageW(Some(hwnd), WM_DISPLAYCHANGE, WPARAM(32), LPARAM(0)).expect("o aviso");
                }
            });
        }
        ui.set_timeout(6500, move |ui| {
            let list = ui.monitors();
            assert!(!list.is_empty() && list.len() == before.get(), "a lista continua lá");
            assert!(list.iter().all(|m| !m.modes.is_empty() && m.refresh_hz > 0.0), "os modos vêm quando o app os pede");
            assert_eq!(ui.form_monitor(main).is_some(), true);
            ui.request_close();
        });
        aylis_platform_winit::run(ui, main).expect("o laço da janela");
        println!("a maior parada da tela: {} ms", worst.get().as_millis());
        assert!(worst.get() < Duration::from_millis(400), "a tela parou {} ms", worst.get().as_millis());
        println!("slow_monitor_read: ok");
    }
}
