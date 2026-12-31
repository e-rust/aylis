//! A captura direta da tela por alguns segundos, com o que mudou em cada quadro. Nada é gravado.
//!
//! `cargo run -p aylis-media --example direct_capture -- [monitor]`; no Linux, o número do nó do
//! PipeWire.

use std::time::{Duration, Instant};

use aylis_media::{DirectCapture, DirectCaptureError, DirectSource, capture_outputs, monotonic_ns};

fn main() {
    let number: Option<u32> = std::env::args().nth(1).and_then(|a| a.parse().ok());
    println!("{:#?}", capture_outputs());
    #[cfg(target_os = "linux")]
    let source = || DirectSource::PipeWireNode { node: number.expect("o número do nó"), remote: None };
    #[cfg(not(target_os = "linux"))]
    let source = || DirectSource::Monitor(number.unwrap_or(0));
    let begin = Instant::now();
    let mut capture = DirectCapture::open(source()).unwrap();
    println!("aberta em {:?}: {:?}", begin.elapsed(), capture.size());
    let end = Instant::now() + Duration::from_secs(4);
    let (mut images, mut cursors, mut lost) = (0, 0, 0);
    while Instant::now() < end {
        match capture.acquire(Duration::from_millis(200)) {
            Ok(None) => {}
            Ok(Some(f)) => {
                images += u32::from(f.image);
                let begin = Instant::now();
                let light = if f.image { capture.pixels().unwrap().chunks_exact(4).step_by(997).map(|p| u64::from(p[1])).sum::<u64>() } else { 0 };
                let read = begin.elapsed();
                if let Some(c) = &f.cursor {
                    cursors += 1;
                    assert_eq!(c.image.len(), (c.width * c.height * 4) as usize);
                }
                if images + cursors < 30 {
                    let cursor = f.cursor.map(|c| (c.x, c.y, c.visible, c.width, c.height, c.serial));
                    println!("imagem {} há {:.1} ms; mudou {:?}; movidos {}; cursor {cursor:?}; memória em {read:?}; soma {light}", f.image, monotonic_ns().saturating_sub(f.time_ns) as f64 / 1e6, f.changed.map(|c| c.len()), f.moved.len());
                }
            }
            Err(DirectCaptureError::AccessLost) => {
                lost += 1;
                std::thread::sleep(Duration::from_millis(100));
                if let Ok(c) = DirectCapture::open(source()) {
                    capture = c;
                }
            }
            Err(e) => panic!("{e}"),
        }
    }
    println!("{images} imagens, {cursors} avisos do cursor, {lost} recomeços");
    assert!(images > 0, "nenhuma imagem");
}
