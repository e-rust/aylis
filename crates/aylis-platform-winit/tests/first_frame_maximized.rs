//! A janela principal aberta maximizada já aparece pintada (item 10): ela aparecia um instante
//! sem pintura (o fundo vazio) antes do primeiro quadro. O teste abre um form maximizado com um
//! retângulo de cor conhecida ocupando a área, espera a janela ficar visível e, na hora, pega a
//! imagem dela pelo `PrintWindow` com o `PW_RENDERFULLCONTENT` (o que o DWM compõe): o primeiro
//! quadro visível tem de ser o do form.
//!
//! O `PrintWindow` manda mensagens à thread da janela e espera: se ela estiver no meio da
//! pintura, a imagem sai depois dela. A captura conta o que a janela já entregou ao DWM.
//!
//! Abre uma janela de verdade, por isso fica fora da bateria do `test-all` e precisa da área de
//! trabalho. O renderizador é o do modo automático; `AYLIS_RENDERER=d2d` (com a feature `d2d`)
//! ou `cpu` escolhe outro:
//!
//! ```text
//! cargo test -p aylis-platform-winit --features cpu --test first_frame_maximized
//! cargo test -p aylis-platform-winit --features cpu,d2d --test first_frame_maximized   # com AYLIS_RENDERER=d2d
//! ```

fn main() {
    #[cfg(windows)]
    windows_main::run();
}

#[cfg(windows)]
mod windows_main {
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use aylis_controls::{Form, Rectangle};
    use aylis_core::{Align, Color, Ui};
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, SelectObject,
    };
    use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowRect, IsWindowVisible, IsZoomed};
    use windows::core::PCWSTR;

    const TITLE: &str = "aylis — primeiro quadro maximizado";
    /// A cor do retângulo que ocupa o form.
    const FILL: [u8; 3] = [32, 160, 96];
    /// `PW_RENDERFULLCONTENT` (o crate não tem o nome).
    const RENDER_FULL_CONTENT: u32 = 2;

    /// A imagem da janela inteira (BGRA, de cima para baixo) pelo `PrintWindow`.
    fn capture(hwnd: HWND) -> Option<(i32, i32, Vec<u8>)> {
        let mut r = RECT::default();
        // SAFETY: só lê o retângulo da janela do teste.
        unsafe { GetWindowRect(hwnd, &mut r) }.ok()?;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w <= 0 || h <= 0 {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                // Negativa: as linhas de cima para baixo.
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: o DC e o bitmap criados aqui são soltos antes da volta; os pixels são lidos
        // enquanto o bitmap existe (`w × h × 4` bytes).
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return None;
            }
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(dc);
                return None;
            };
            let old = SelectObject(dc, bitmap.into());
            let ok = !bits.is_null() && PrintWindow(hwnd, dc, PRINT_WINDOW_FLAGS(RENDER_FULL_CONTENT)).as_bool();
            let _ = GdiFlush();
            let pixels = if ok { Some(std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec()) } else { None };
            SelectObject(dc, old);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(dc);
            pixels.map(|p| (w, h, p))
        }
    }

    /// Encoberta: mostrada para o sistema, mas ainda não para o usuário (espera o primeiro quadro).
    fn cloaked(hwnd: HWND) -> bool {
        let mut value = 0u32;
        // SAFETY: o atributo é um `u32`, lido na variável local.
        let read = unsafe { DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut value).cast(), size_of::<u32>() as u32) };
        read.is_ok() && value != 0
    }

    /// A parte dos pontos do miolo da janela (de 30% a 70% nos dois sentidos, longe da barra de
    /// título e das bordas) com a cor do retângulo.
    fn filled(w: i32, h: i32, px: &[u8]) -> f64 {
        let (mut hit, mut total) = (0, 0);
        for i in 0..=10 {
            for j in 0..=10 {
                let x = w * (30 + i * 4) / 100;
                let y = h * (30 + j * 4) / 100;
                let at = ((y * w + x) * 4) as usize;
                let [b, g, r] = [px[at], px[at + 1], px[at + 2]];
                let near = |a: u8, e: u8| a.abs_diff(e) <= 6;
                if near(r, FILL[0]) && near(g, FILL[1]) && near(b, FILL[2]) {
                    hit += 1;
                }
                total += 1;
            }
        }
        hit as f64 / total as f64
    }

    /// Espera a janela aparecer e confere o primeiro quadro visível; devolve o que viu.
    fn check() -> Result<String, String> {
        let title: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
        let started = Instant::now();
        let hwnd = loop {
            // SAFETY: o título é uma string UTF-16 terminada em zero que vive até o fim do laço.
            if let Ok(h) = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) }
                && !h.is_invalid()
                // SAFETY: só consulta a janela achada.
                && unsafe { IsWindowVisible(h) }.as_bool()
                && !cloaked(h)
            {
                break h;
            }
            if started.elapsed() > Duration::from_secs(30) {
                return Err("a janela do teste não apareceu".into());
            }
            // Sem dormir muito: a captura tem de ser a do instante em que ela aparece.
            std::thread::sleep(Duration::from_micros(200));
        };
        let shown = Instant::now();
        let (w, h, first) = capture(hwnd).ok_or("o PrintWindow falhou")?;
        let first_filled = filled(w, h, &first);
        // SAFETY: só consulta a janela do teste.
        let zoomed = unsafe { IsZoomed(hwnd) }.as_bool();
        // Quanto tempo até a janela mostrar o form (o diagnóstico de quando falha).
        let mut painted_after = None;
        while shown.elapsed() < Duration::from_secs(3) {
            if let Some((w, h, px)) = capture(hwnd)
                && filled(w, h, &px) >= 0.9
            {
                painted_after = Some(shown.elapsed().as_secs_f64() * 1000.0);
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let seen = format!(
            "{w} × {h}, maximizada {zoomed}; primeiro quadro visível com {:.0}% do miolo pintado; o form inteiro em {}",
            first_filled * 100.0,
            painted_after.map_or("nunca (3 s)".to_string(), |ms| format!("{ms:.0} ms"))
        );
        if !zoomed {
            return Err(format!("a janela não abriu maximizada ({seen})"));
        }
        if first_filled < 0.9 {
            return Err(format!("o primeiro quadro visível não é o do form ({seen})"));
        }
        Ok(seen)
    }

    pub fn run() {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let form = ui.add_root(Form::new(TITLE, 640.0, 480.0));
        ui.set_prop(form, "window_state", "maximized").unwrap();
        let fill = ui.add(Rectangle::new(100.0, 100.0), form);
        ui.control_mut(fill).unwrap().set_align(Align::Client);
        ui.set_prop(fill, "fill", Color::rgb(FILL[0], FILL[1], FILL[2])).unwrap();

        let outcome: Arc<Mutex<Option<Result<String, String>>>> = Arc::default();
        let (out, poster) = (outcome.clone(), ui.poster());
        std::thread::spawn(move || {
            let result = check();
            *out.lock().unwrap() = Some(result);
            poster.post(|ui| ui.request_close());
        });

        aylis_platform_winit::run(ui, form).expect("o laço da janela");
        match outcome.lock().unwrap().take() {
            Some(Ok(seen)) => println!("first_frame_maximized: ok ({seen})"),
            Some(Err(e)) => panic!("first_frame_maximized: {e}"),
            None => panic!("o laço acabou antes da conferência"),
        }
    }
}
