//! O acorde que o Windows recusa não cala a tela para sempre (30/12). Com a fila de mensagens cheia
//! (10 mil), o `PostMessageW` do winit falha e ninguém fica sabendo: o acorde continuava "pendente",
//! os `post` seguintes não acordavam mais, e a tela deixava de atender as outras threads (a IDE sem
//! responder ao MCP), embora a janela funcionasse. Aqui a fila enche de propósito.
//!
//! Abre uma janela de verdade, por isso fica fora da bateria do `test-all`:
//!
//! ```text
//! cargo test -p aylis-platform-winit --features cpu --test lost_wake
//! ```

fn main() {
    #[cfg(windows)]
    windows_main::run();
}

#[cfg(windows)]
mod windows_main {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    use aylis_controls::Form;
    use aylis_core::Ui;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_NULL};
    use windows::core::w;

    pub fn run() {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let main = ui.add_root(Form::new("aylis — acorde perdido", 400.0, 200.0));
        let ran = Arc::new(AtomicU32::new(0));
        let poster = ui.poster();
        let count = ran.clone();
        ui.set_timeout(800, move |_| {
            // A thread da tela para aqui, com a fila enchendo: o acorde do `post` é recusado.
            let refused = std::thread::spawn(move || {
                // SAFETY: a janela é deste processo, e a mensagem não leva nada.
                let refused = unsafe {
                    let hwnd = FindWindowW(None, w!("aylis — acorde perdido")).expect("a janela do teste");
                    (0..20_000).any(|_| PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0)).is_err())
                };
                let add = |count: Arc<AtomicU32>, n| move |_: &mut Ui| {
                    count.fetch_add(n, Ordering::SeqCst);
                };
                poster.post(add(count.clone(), 1));
                std::thread::spawn(move || {
                    // Com a fila vazia de novo, outra thread pede (o `status` do MCP).
                    std::thread::sleep(Duration::from_millis(2500));
                    poster.post(add(count, 10));
                });
                refused
            })
            .join()
            .unwrap();
            assert!(refused, "a fila encheu");
        });
        let end = ran.clone();
        // Sem timers no meio: eles acordariam o laço por fora.
        ui.set_timeout(5000, move |ui| {
            println!("rodaram: {}", end.load(Ordering::SeqCst));
            ui.request_close();
        });
        aylis_platform_winit::run(ui, main).expect("o laço da janela");
        assert_eq!(ran.load(Ordering::SeqCst), 11, "o trabalho das outras threads roda, mesmo com um acorde perdido");
        println!("lost_wake: ok");
    }
}
