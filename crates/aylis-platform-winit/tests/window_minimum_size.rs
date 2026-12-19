//! O mínimo do form vale também quando outro programa muda o tamanho da janela (item 157): um
//! `SetWindowPos` de 200 × 60 vindo de outro processo (quem arruma as janelas) deixava o form
//! com 200 × 60, porque o winit responde ao `WM_WINDOWPOSCHANGING` sem o `DefWindowProc`, e o
//! `WM_GETMINMAXINFO` só valia ao arrastar a borda.
//!
//! O outro processo é o próprio executável do teste, relançado com `AYLIS_SET_WINDOW_POS=<hwnd>`
//! (o processo auxiliar só chama o `SetWindowPos` e sai). Abre uma janela de verdade, por isso
//! fica fora da bateria do `test-all` e precisa da área de trabalho (como o `ui_automation`).
//!
//! ```text
//! cargo test -p aylis-platform-winit --features cpu --test window_minimum_size
//! ```

/// A variável que faz do executável o processo auxiliar, com o HWND da janela do teste.
#[cfg(windows)]
const HELPER_ENV: &str = "AYLIS_SET_WINDOW_POS";

fn main() {
    #[cfg(windows)]
    {
        if let Ok(hwnd) = std::env::var(HELPER_ENV) {
            windows_main::helper(&hwnd);
            return;
        }
        windows_main::run();
    }
}

#[cfg(windows)]
mod windows_main {
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use aylis_controls::{Form, Label};
    use aylis_core::Ui;
    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetWindowRect, IsWindowVisible, MINMAXINFO, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SendMessageW, SetWindowPos, WM_GETMINMAXINFO,
    };
    use windows::core::PCWSTR;

    const TITLE: &str = "aylis — mínimo da janela";
    /// O mínimo do form, em pontos.
    const MIN: (f64, f64) = (480.0, 360.0);

    /// O processo auxiliar: o pedido de 200 × 60 de outro programa, sem mover nem ativar.
    pub fn helper(hwnd: &str) {
        let Ok(raw) = hwnd.parse::<isize>() else { std::process::exit(2) };
        // SAFETY: a janela é a do processo do teste, que espera este processo terminar.
        let ok = unsafe { SetWindowPos(HWND(raw as *mut _), None, 0, 0, 200, 60, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE) }.is_ok();
        std::process::exit(if ok { 0 } else { 1 });
    }

    fn size(hwnd: HWND) -> (i32, i32) {
        let mut r = RECT::default();
        // SAFETY: só lê o retângulo da janela do teste.
        let _ = unsafe { GetWindowRect(hwnd, &mut r) };
        (r.right - r.left, r.bottom - r.top)
    }

    /// O mínimo da janela inteira em pixels, como ela mesma responde (o `min_inner_size` com a
    /// moldura e a escala do monitor).
    fn minimum(hwnd: HWND) -> (i32, i32) {
        let mut info = MINMAXINFO::default();
        // SAFETY: a janela do teste preenche o `MINMAXINFO` local, vivo durante a chamada (o
        // `SendMessageW` espera a thread da janela responder).
        unsafe { SendMessageW(hwnd, WM_GETMINMAXINFO, None, Some(LPARAM(&mut info as *mut MINMAXINFO as isize))) };
        (info.ptMinTrackSize.x, info.ptMinTrackSize.y)
    }

    /// Pede o tamanho pelo processo auxiliar e confere o que ficou.
    fn check(hwnd: HWND) -> Result<String, String> {
        std::thread::sleep(Duration::from_millis(500));
        let before = size(hwnd);
        let min = minimum(hwnd);
        if min.0 <= 200 || min.1 <= 60 {
            return Err(format!("o mínimo da janela não chegou ao sistema: {min:?}"));
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let status = std::process::Command::new(exe)
            .env(super::HELPER_ENV, (hwnd.0 as isize).to_string())
            .status()
            .map_err(|e| format!("o processo auxiliar não abriu: {e}"))?;
        if !status.success() {
            return Err(format!("o SetWindowPos do processo auxiliar falhou ({status})"));
        }
        std::thread::sleep(Duration::from_millis(300));
        let after = size(hwnd);
        if after.0 < min.0 || after.1 < min.1 {
            return Err(format!("o SetWindowPos de outro processo deixou a janela com {after:?}, abaixo do mínimo {min:?} (antes: {before:?})"));
        }
        Ok(format!("antes {before:?}, depois do pedido de 200 × 60 {after:?}, mínimo {min:?}"))
    }

    pub fn run() {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let form = ui.add_root(Form::new(TITLE, 640.0, 480.0));
        ui.set_prop(form, "min_width", MIN.0).unwrap();
        ui.set_prop(form, "min_height", MIN.1).unwrap();
        ui.add(Label::new("O mínimo vale para os outros programas"), form);

        let outcome: Arc<Mutex<Option<Result<String, String>>>> = Arc::default();
        let (out, poster) = (outcome.clone(), ui.poster());
        std::thread::spawn(move || {
            let title: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
            let started = Instant::now();
            let hwnd = loop {
                // SAFETY: o título é uma string UTF-16 terminada em zero que vive até o fim do laço.
                if let Ok(h) = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) }
                    && !h.is_invalid()
                    // SAFETY: só consulta a janela achada.
                    && unsafe { IsWindowVisible(h) }.as_bool()
                {
                    break Some(HWND(h.0));
                }
                if started.elapsed() > Duration::from_secs(30) {
                    break None;
                }
                std::thread::sleep(Duration::from_millis(50));
            };
            let result = match hwnd {
                Some(hwnd) => check(hwnd),
                None => Err("a janela do teste não apareceu".into()),
            };
            *out.lock().unwrap() = Some(result);
            poster.post(|ui| ui.request_close());
        });

        aylis_platform_winit::run(ui, form).expect("o laço da janela");
        match outcome.lock().unwrap().take() {
            Some(Ok(seen)) => println!("window_minimum_size: ok ({seen})"),
            Some(Err(e)) => panic!("window_minimum_size: {e}"),
            None => panic!("o laço acabou antes da conferência"),
        }
    }
}
