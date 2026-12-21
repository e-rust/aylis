//! A captura contínua da tela, sem janela: conta os quadros e mostra o intervalo entre eles.
//!
//! `cargo run -p aylis-media --example screen_capture -- [segundos] [restore_token]`
//! (no Linux, o sistema pergunta a tela na primeira vez; o token impresso evita a pergunta).
//! `node=N` no lugar do token lê o nó N do PipeWire, sem perguntar; `area=x,y,l,a` captura a
//! área e `window=N` a janela N (no X11, no Windows e no macOS). Um terceiro argumento `separate` (ou
//! `hidden`) escolhe o cursor.

use std::sync::{Arc, Mutex};

fn main() {
    let mut args = std::env::args().skip(1);
    let seconds: f64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(5.0);
    let restore_token = args.next().unwrap_or_default();
    let cursor = match args.next().as_deref() {
        Some("separate") => aylis_media::CaptureCursor::Separate,
        Some("hidden") => aylis_media::CaptureCursor::Hidden,
        _ => aylis_media::CaptureCursor::Embedded,
    };
    let area: Option<Vec<i32>> = restore_token.strip_prefix("area=").map(|a| a.split(',').filter_map(|n| n.parse().ok()).collect());
    let target = if let Some(node) = restore_token.strip_prefix("node=").and_then(|n| n.parse().ok()) {
        Some(aylis_media::CaptureTarget::PipeWireNode(node))
    } else if let Some([x, y, w, h]) = area.as_deref() {
        Some(aylis_media::CaptureTarget::Area { x: *x, y: *y, width: *w as u32, height: *h as u32 })
    } else {
        restore_token.strip_prefix("window=").and_then(|n| n.parse().ok()).map(aylis_media::CaptureTarget::Window)
    };
    let options = match target {
        Some(target) => aylis_media::CaptureOptions { target, cursor, ..Default::default() },
        None => aylis_media::CaptureOptions { restore_token, cursor, ..Default::default() },
    };
    let cursors = Arc::new(Mutex::new((0usize, None::<(i32, i32, u32, u32)>)));
    let cursors_t = cursors.clone();
    let times = Arc::new(Mutex::new(Vec::<(u64, u32, u32)>::new()));
    let delays = Arc::new(Mutex::new(Vec::<f64>::new()));
    let delays_t = delays.clone();
    let (seen, ended) = (times.clone(), Arc::new(Mutex::new(None::<Option<String>>)));
    let ended_t = ended.clone();
    let handlers = aylis_media::CaptureHandlers {
        frame: Box::new(move |f| {
            seen.lock().unwrap().push((f.time_ns, f.width, f.height));
            delays_t.lock().unwrap().push(aylis_media::monotonic_ns().saturating_sub(f.time_ns) as f64 / 1e6);
            if let Some(c) = f.cursor {
                let mut seen = cursors_t.lock().unwrap();
                seen.0 += 1;
                seen.1 = Some((c.x, c.y, c.width, c.height));
            }
        }),
        ended: Box::new(move |e| *ended_t.lock().unwrap() = Some(e)),
    };
    let session = match aylis_media::capture_screen(&options, handlers) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("erro: {e}");
            std::process::exit(1);
        }
    };
    println!("backend {} token {}", session.backend(), session.restore_token());
    std::thread::sleep(std::time::Duration::from_secs_f64(seconds));
    session.stop();
    let times = times.lock().unwrap();
    let gaps: Vec<f64> = times.windows(2).map(|w| (w[1].0 - w[0].0) as f64 / 1e6).collect();
    let mean = if gaps.is_empty() { 0.0 } else { gaps.iter().sum::<f64>() / gaps.len() as f64 };
    let crescente = times.windows(2).all(|w| w[1].0 > w[0].0);
    println!("quadros {} tamanho {:?} intervalo médio {mean:.1} ms crescente {crescente}", times.len(), times.first().map(|t| (t.1, t.2)));
    let delays = delays.lock().unwrap();
    if !delays.is_empty() {
        println!("do instante do quadro à entrega: média {:.1} ms, máximo {:.1} ms", delays.iter().sum::<f64>() / delays.len() as f64, delays.iter().cloned().fold(0.0, f64::max));
    }
    let cursors = cursors.lock().unwrap();
    if cursors.0 > 0 {
        println!("cursor à parte em {} quadros, o último {:?}", cursors.0, cursors.1);
    }
    println!("fim {:?}", ended.lock().unwrap());
}
