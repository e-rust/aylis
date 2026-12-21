//! O relógio de uma saída de som: toca 2 s de silêncio na saída padrão (ou na dada) e mostra, a
//! cada 250 ms, o entregue ao sistema, o que já saiu no alto-falante e a latência.
//!
//! ```text
//! cargo run -p aylis-media --example output_clock -- [saída]
//! ```

use std::sync::atomic::Ordering;

fn main() {
    let name = std::env::args().nth(1).unwrap_or_default();
    let sink = match aylis_media::output::Sink::open(&name) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("erro: {e}");
            std::process::exit(1);
        }
    };
    let q = &sink.queue;
    if let Ok(mut queue) = q.queue.lock() {
        queue.extend(std::iter::repeat_n(0.0, q.rate as usize * q.channels as usize * 2));
    }
    q.playing.store(true, Ordering::Relaxed);
    let start = std::time::Instant::now();
    for _ in 0..10 {
        std::thread::sleep(std::time::Duration::from_millis(250));
        let rate = f64::from(q.rate);
        println!(
            "{:>5.0} ms: entregue {:>6.0} ms, no alto-falante {:>6.0} ms, latência {:.1} ms",
            start.elapsed().as_secs_f64() * 1000.0,
            q.played.load(Ordering::Relaxed) as f64 / rate * 1000.0,
            q.heard_frames() as f64 / rate * 1000.0,
            q.latency_seconds() * 1000.0
        );
    }
}
