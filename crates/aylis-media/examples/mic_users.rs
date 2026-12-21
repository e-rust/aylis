//! Mostra quem mais está usando o microfone, a cada mudança (o `watch_others` do
//! `Microphone`), por `[segundos]` (padrão 20).
//!
//! ```text
//! cargo run -p aylis-media --example mic_users -- 30
//! ```
//!
//! Com `--record [segundos]`, em vez de mostrar, abre a entrada padrão (o som é descartado):
//! uma cópia do exemplo com outro nome faz o papel do outro programa.

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--record") {
        let seconds: f64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(5.0);
        let input = aylis_media::capture::AudioInput::open("").expect("a entrada padrão");
        let tap = input.tap_with_limit(None);
        let (mut out, mut frames) = (Vec::new(), 0usize);
        let end = std::time::Instant::now() + std::time::Duration::from_secs_f64(seconds);
        while std::time::Instant::now() < end {
            std::thread::sleep(std::time::Duration::from_millis(50));
            tap.drain_timed(&mut out);
            frames += out.len();
            out.clear();
        }
        println!("gravou {seconds} s: {frames} amostras (nível {:.3})", input.level());
        return;
    }
    let seconds: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(20);
    let watch = aylis_media::MicrophoneWatch::start(Box::new(|list| {
        println!("{} programa(s): {}", list.len(), aylis_media::format_microphone_users(&list));
    }));
    match watch {
        Ok(_watch) => std::thread::sleep(std::time::Duration::from_secs(seconds)),
        Err(e) => eprintln!("erro: {e}"),
    }
}
