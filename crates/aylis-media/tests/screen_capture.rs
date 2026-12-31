//! A captura da tela no Windows (o Windows.Graphics.Capture): uma área do monitor e uma janela
//! (a barra de tarefas), com o cursor à parte e o instante no mesmo relógio do som (pedido de um
//! app de gravação).

#![cfg(windows)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use aylis_media::{CaptureCursor, CaptureHandlers, CaptureOptions, CaptureTarget, capture_screen};

/// O que chegou: (largura, altura, atraso do instante até a entrega em ns, cursor à parte).
type Seen = Arc<Mutex<Vec<(u32, u32, i64, Option<(u32, u32, usize)>)>>>;

fn capture(target: CaptureTarget, cursor: CaptureCursor) -> (Vec<(u32, u32, i64, Option<(u32, u32, usize)>)>, Option<String>) {
    let seen: Seen = Arc::default();
    let seen_t = seen.clone();
    let ended = Arc::new(Mutex::new(None::<Option<String>>));
    let ended_t = ended.clone();
    let handlers = CaptureHandlers {
        frame: Box::new(move |f| {
            let delay = aylis_media::monotonic_ns() as i64 - f.time_ns as i64;
            let cursor = f.cursor.map(|c| (c.width, c.height, c.image.len()));
            assert_eq!(f.pixels.len(), (f.width * f.height * 4) as usize);
            seen_t.lock().unwrap().push((f.width, f.height, delay, cursor));
        }),
        ended: Box::new(move |e| *ended_t.lock().unwrap() = Some(e)),
    };
    let session = capture_screen(&CaptureOptions { target, cursor, ..Default::default() }, handlers).expect("a captura");
    assert_eq!(session.backend(), "wgc");
    // O primeiro quadro vem logo; os outros, quando a tela muda.
    for _ in 0..40 {
        if !seen.lock().unwrap().is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    session.stop();
    let result = ended.lock().unwrap().clone().expect("o fim avisado");
    (seen.lock().unwrap().clone(), result)
}

/// A sessão da máquina da CI não tem mouse nem uma barra de tarefas que o Windows deixe capturar.
fn on_ci(what: &str) -> bool {
    let ci = std::env::var_os("GITHUB_ACTIONS").is_some();
    if ci {
        eprintln!("[aylis-skip] {what}: não há na máquina da CI");
    }
    ci
}

#[test]
fn an_area_of_the_monitor_with_the_cursor_apart() {
    let (frames, ended) = capture(CaptureTarget::Area { x: 10, y: 20, width: 320, height: 200 }, CaptureCursor::Separate);
    assert_eq!(ended, None, "parado pelo app, sem erro");
    let (w, h, delay, cursor) = frames.first().copied().expect("um quadro");
    assert_eq!((w, h), (320, 200), "cortado na área");
    assert!((0..1_000_000_000).contains(&delay), "o instante no mesmo relógio: {delay} ns");
    if on_ci("o cursor do mouse") {
        return;
    }
    let (cw, ch, bytes) = cursor.expect("o cursor à parte");
    assert!(cw > 0 && ch > 0 && bytes == (cw * ch * 4) as usize);
}

#[test]
fn a_window_even_when_covered() {
    if on_ci("a barra de tarefas") {
        return;
    }
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    // SAFETY: só procura a janela pelo nome da classe.
    let taskbar = unsafe { FindWindowW(windows::core::w!("Shell_TrayWnd"), None) }.expect("a barra de tarefas");
    let (frames, _) = capture(CaptureTarget::Window(taskbar.0 as u64), CaptureCursor::Hidden);
    let (w, h, _, cursor) = frames.first().copied().expect("um quadro");
    assert!(w > 0 && h > 0);
    assert_eq!(cursor, None, "sem o cursor à parte");
}

#[test]
fn a_window_that_does_not_exist_is_refused() {
    let handlers = CaptureHandlers { frame: Box::new(|_| {}), ended: Box::new(|_| {}) };
    let result = capture_screen(&CaptureOptions { target: CaptureTarget::Window(0x7fff_fff0), ..Default::default() }, handlers);
    assert!(result.is_err(), "uma janela que não existe");
}
