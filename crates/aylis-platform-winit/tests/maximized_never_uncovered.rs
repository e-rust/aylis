//! A janela aberta maximizada só aparece com o primeiro quadro (24/12): o winit maximiza na criação
//! com o `ShowWindow(SW_MAXIMIZE)`, que mostra a janela, e só depois a esconde. Ela piscava em
//! branco, com a animação do Windows. O teste acompanha a janela desde a criação: do começo ao
//! primeiro quadro ela não pode estar mostrada e descoberta, e depois não pode sumir.
//!
//! Não olha os pixels (o `first_frame_maximized` olha): vale com o monitor desligado. Abre janelas
//! de verdade, por isso fica fora da bateria do `test-all`:
//!
//! ```text
//! cargo test -p aylis-platform-winit --features cpu --test maximized_never_uncovered
//! ```

fn main() {
    #[cfg(windows)]
    windows_main::run();
}

#[cfg(windows)]
mod windows_main {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use aylis_controls::{Form, Rectangle};
    use aylis_core::{Align, Color, Ui};
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, IsWindowVisible, IsZoomed};
    use windows::core::PCWSTR;

    const TITLE: &str = "aylis — maximizada sem piscar";

    /// Mostrada e descoberta, e maximizada. `None`: ainda não há janela.
    fn state(title: &[u16]) -> Option<(bool, bool)> {
        let mut cloaked = 0u32;
        // SAFETY: o título é uma string UTF-16 terminada em zero; o atributo é lido num `u32` local.
        unsafe {
            let h = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())).ok()?;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32);
            Some((IsWindowVisible(h).as_bool() && cloaked == 0, IsZoomed(h).as_bool()))
        }
    }

    /// Abre um form, com os `props` dele, e devolve as vezes em que a janela apareceu e sumiu.
    fn open(props: &[(&str, &str)]) -> (Vec<(f64, bool)>, bool) {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let form = ui.add_root(Form::new(TITLE, 900.0, 600.0));
        for (name, value) in props {
            ui.set_prop(form, name, *value).unwrap();
        }
        let body = ui.add(Rectangle::new(10.0, 10.0), form);
        ui.control_mut(body).unwrap().set_align(Align::Client);
        ui.set_prop(body, "fill", Color::rgb(0, 168, 132)).unwrap();
        let quit = Arc::new(AtomicBool::new(false));
        let seen: Arc<Mutex<(Vec<(f64, bool)>, bool)>> = Arc::default();
        let (q, s) = (quit.clone(), seen.clone());
        let watcher = std::thread::spawn(move || {
            let title: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
            let (started, mut last) = (Instant::now(), false);
            while !q.load(Ordering::Relaxed) {
                if let Some((shown, zoomed)) = state(&title) {
                    let mut s = s.lock().unwrap();
                    if shown != last {
                        s.0.push((started.elapsed().as_secs_f64() * 1000.0, shown));
                        last = shown;
                    }
                    s.1 = zoomed;
                }
                std::thread::sleep(Duration::from_micros(200));
            }
        });
        let q = quit.clone();
        ui.set_timeout(1500, move |ui| {
            // O fechar também esconde a janela: a conferência acaba antes.
            q.store(true, Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(5));
            ui.request_close();
        });
        aylis_platform_winit::run(ui, form).expect("o laço da janela");
        quit.store(true, Ordering::Relaxed);
        watcher.join().unwrap();
        let seen = seen.lock().unwrap();
        (seen.0.clone(), seen.1)
    }

    pub fn run() {
        // Um laço de janelas por processo: cada caso roda num processo próprio.
        const CASE: &str = "AYLIS_TEST_MAXIMIZED_CASE";
        let cases: [(&str, &[(&str, &str)]); 4] = [
            ("normal", &[]),
            ("maximizada", &[("window_state", "maximized")]),
            ("maximizada com barra própria", &[("window_state", "maximized"), ("border_style", "custom")]),
            ("em tela cheia", &[("window_state", "full_screen")]),
        ];
        if let Some(case) = std::env::var(CASE).ok().and_then(|c| c.parse::<usize>().ok()) {
            let (name, props) = cases[case];
            let (changes, zoomed) = open(props);
            let shown: Vec<bool> = changes.iter().map(|c| c.1).collect();
            println!("{name}: {changes:?}, maximizada {zoomed}");
            assert_eq!(shown, [true], "{name}: a janela tem de aparecer uma vez só, já pintada");
            assert_eq!(zoomed, name.starts_with("maximizada"), "{name}");
            return;
        }
        let exe = std::env::current_exe().unwrap();
        let failed: Vec<&str> = (0..cases.len()).filter(|i| !std::process::Command::new(&exe).env(CASE, i.to_string()).status().is_ok_and(|s| s.success())).map(|i| cases[i].0).collect();
        assert!(failed.is_empty(), "falharam: {failed:?}");
        println!("maximized_never_uncovered: ok");
    }
}
