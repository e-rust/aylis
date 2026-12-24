//! O gancho de teclado do Windows com a janela do próprio app na frente (o `swallow` do
//! `GlobalHotkey`, o `KeyboardCapture`): o raw input que o winit registra o calava, e o Aylis o
//! desliga. O teste abre uma janela por um instante, manda a si mesmo a F24 (que nenhum teclado
//! tem) e conta quantas o gancho viu; depois, o mesmo com o winit puro, como era antes.
//!
//! Abre janelas de verdade e toma o foco: fica fora da bateria do `test-all`.
//!
//! ```text
//! cargo test -p aylis-platform-winit --features cpu --test keyboard_hook
//! ```

fn main() {
    #[cfg(windows)]
    windows_main::run();
}

#[cfg(windows)]
mod windows_main {
    use std::process::Command;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::{Duration, Instant};

    use aylis_controls::Form;
    use aylis_core::Ui;
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_F24};
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetForegroundWindow, GetWindowThreadProcessId, KBDLLHOOKSTRUCT, MSG, PM_REMOVE, PeekMessageW, SetWindowsHookExW, WH_KEYBOARD_LL, WM_KEYDOWN,
    };
    use winit::application::ApplicationHandler;
    use winit::event::WindowEvent;
    use winit::event_loop::{ActiveEventLoop, EventLoop};
    use winit::window::{Window, WindowId};

    const CHILD: &str = "AYLIS_KEYBOARD_HOOK_CHILD";
    const KEYS: u32 = 5;
    /// O código de saída de quem não conseguiu ficar na frente (o teste não vale).
    const NOT_IN_FRONT: i32 = 100;
    static SEEN: AtomicU32 = AtomicU32::new(0);

    unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        // SAFETY: com `code` 0, o `lParam` do gancho de baixo nível é um `KBDLLHOOKSTRUCT`.
        if code == 0 && wparam.0 as u32 == WM_KEYDOWN && unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) }.vkCode == VK_F24.0 as u32 {
            SEEN.fetch_add(1, Ordering::Relaxed);
        }
        // SAFETY: repassa os mesmos argumentos.
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }

    fn in_front() -> bool {
        let mut pid = 0;
        // SAFETY: só lê a janela da frente e o processo dela.
        unsafe {
            GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
            pid == GetCurrentProcessId()
        }
    }

    /// Numa thread com o gancho: espera a janela ir para a frente, manda as teclas e sai com
    /// quantas o gancho viu.
    fn probe() {
        std::thread::spawn(|| {
            // SAFETY: o gancho roda nesta thread, que lê as mensagens abaixo.
            let _hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0) }.expect("o gancho");
            let pump = |time: Duration| {
                let until = Instant::now() + time;
                while Instant::now() < until {
                    let mut msg = MSG::default();
                    // SAFETY: as mensagens desta thread.
                    unsafe { while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {} }
                    std::thread::sleep(Duration::from_millis(2));
                }
            };
            let limit = Instant::now() + Duration::from_secs(5);
            while !in_front() && Instant::now() < limit {
                pump(Duration::from_millis(20));
            }
            pump(Duration::from_millis(300));
            for _ in 0..KEYS {
                if !in_front() {
                    std::process::exit(NOT_IN_FRONT);
                }
                let key = |flags| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_F24, dwFlags: flags, ..Default::default() } } };
                // SAFETY: entradas montadas aqui, com o tamanho certo.
                unsafe { SendInput(&[key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)], size_of::<INPUT>() as i32) };
                pump(Duration::from_millis(40));
            }
            std::process::exit(SEEN.load(Ordering::Relaxed) as i32);
        });
    }

    /// O winit sem o Aylis.
    struct Plain(Option<Window>);

    impl ApplicationHandler for Plain {
        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            self.0 = event_loop.create_window(Window::default_attributes().with_title("winit")).ok();
            if let Some(w) = &self.0 {
                w.focus_window();
            }
        }
        fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
    }

    pub fn run() {
        match std::env::var(CHILD).as_deref() {
            Ok("aylis") => {
                probe();
                let mut ui = Ui::new();
                aylis_controls::register(&mut ui);
                let form = ui.add_root(Form::new("Gancho de teclado", 320.0, 120.0));
                aylis_platform_winit::run(ui, form).expect("o app");
            }
            Ok(_) => {
                probe();
                EventLoop::new().and_then(|l| l.run_app(&mut Plain(None))).expect("o winit");
            }
            Err(_) => {
                let one = |mode: &str| Command::new(std::env::current_exe().expect("o teste")).env(CHILD, mode).status().expect("o filho").code();
                let (aylis, plain) = (one("aylis"), one("winit"));
                println!("keyboard_hook: o gancho viu, de {KEYS} teclas, {aylis:?} no Aylis e {plain:?} no winit puro ({NOT_IN_FRONT}: a janela não ficou na frente)");
                assert_eq!(aylis, Some(KEYS as i32));
            }
        }
    }
}
