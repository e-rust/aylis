//! As teclas mortas (o `~` e o `´` do ABNT2) em rajada, misturadas com a tecla Windows: o app não
//! pode cair. Numa rajada postada por outro programa, o `WM_DEADCHAR` chega depois da tecla seguinte,
//! e o winit 0.30 entrava em pânico (`keyboard.rs`, o `take().unwrap()`). As mensagens vão **só para a
//! janela do próprio exemplo** (`PostMessageW`). Só no Windows, com o teclado ABNT2.
//!
//! ```text
//! cargo run -p aylis-platform-winit --example dead_keys --features cpu
//! ```

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    return windows_main::run();
    #[cfg(not(windows))]
    {
        eprintln!("o exemplo dead_keys é só do Windows (PostMessageW)");
        Ok(())
    }
}

#[cfg(windows)]
mod windows_main {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::Duration;

    use aylis_controls::*;
    use aylis_core::*;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE, WM_KEYDOWN, WM_KEYUP};
    use windows::core::PCWSTR;

    const TITLE: &str = "aylis — teclas mortas";
    /// A tecla e o scancode: o til, o acento agudo e a tecla Windows.
    const KEYS: [(usize, u32); 3] = [(0xDE, 0x28), (0xDB, 0x1A), (0x5B, 0x15B)];
    const ROUNDS: usize = 200;

    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let form = ui.add_root(Form::new(TITLE, 400.0, 200.0));
        let downs = Rc::new(Cell::new(0usize));
        let count = downs.clone();
        ui.on(form, "on_key_down", move |_, _, _| count.set(count.get() + 1));
        std::thread::spawn(|| {
            let title: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
            let hwnd = loop {
                // SAFETY: o título é uma string UTF-16 terminada em zero, viva até o fim do laço.
                if let Ok(h) = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) } {
                    break h;
                }
                std::thread::sleep(Duration::from_millis(50));
            };
            std::thread::sleep(Duration::from_millis(500));
            let post = |message, wparam, lparam: u32| {
                // SAFETY: só posta na fila da janela do próprio exemplo.
                let _ = unsafe { PostMessageW(Some(hwnd), message, WPARAM(wparam), LPARAM(lparam as i32 as isize)) };
            };
            for _ in 0..ROUNDS {
                for (key, scan) in KEYS {
                    post(WM_KEYDOWN, key, 1 | (scan << 16));
                    post(WM_KEYUP, key, 1 | (scan << 16) | (3 << 30));
                }
            }
            std::thread::sleep(Duration::from_secs(2));
            post(WM_CLOSE, 0, 0);
        });
        aylis_platform_winit::run(ui, form)?;
        println!("{} de {} teclas chegaram", downs.get(), ROUNDS * KEYS.len());
        if downs.get() < ROUNDS * KEYS.len() { Err("perdeu teclas".into()) } else { Ok(()) }
    }
}
