//! As entradas e as saídas de áudio do sistema e o som de uma saída (o loopback), sem janela:
//! lista as duas, abre `loopback:<saída>` e mostra o nível e o instante de cada pedaço que
//! chega.
//!
//! `cargo run -p aylis-media --example audio_loopback -- [segundos] [saída]` (sem a saída: a
//! padrão). Com `process:<pid>` ou `loopback:exclude-self` no lugar da saída, o som de um
//! programa só ou o de todos menos este.

fn main() {
    let mut args = std::env::args().skip(1);
    let seconds: f64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(3.0);
    let outputs = aylis_media::output_devices();
    for o in &outputs {
        println!("saída: {} [{}]{}", o.name, o.id, if o.is_default { " (padrão)" } else { "" });
    }
    for i in aylis_media::input_devices() {
        println!("entrada: {} [{}]{}{}", i.name, i.id, if i.is_default { " (padrão)" } else { "" }, if i.is_loopback { " (loopback)" } else { "" });
    }
    let output = args.next().or_else(|| outputs.iter().find(|o| o.is_default).map(|o| o.id.clone())).unwrap_or_default();
    let device = if output.starts_with(aylis_media::PROCESS_PREFIX) || output == aylis_media::EXCLUDE_SELF { output } else { format!("{}{output}", aylis_media::capture::LOOPBACK_PREFIX) };
    let input = match aylis_media::capture::AudioInput::open(&device) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("erro ao abrir {device}: {e}");
            std::process::exit(1);
        }
    };
    let tap = input.tap_with_limit(None);
    let (mut out, mut peak, mut frames, mut first, mut last) = (Vec::new(), 0f32, 0usize, None, None);
    let end = std::time::Instant::now() + std::time::Duration::from_secs_f64(seconds);
    while std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(50));
        peak = peak.max(input.level());
        if let Some(t) = tap.drain_timed(&mut out) {
            first.get_or_insert(t);
            last = Some(t);
        }
        frames += out.len() / 2;
    }
    let span = match (first, last) {
        (Some(a), Some(b)) => format!("{:.2} s", (b - a) as f64 / 1e9),
        _ => "sem instante".into(),
    };
    let lag = last.map(|t| (aylis_media::monotonic_ns().saturating_sub(t)) as f64 / 1e6);
    println!("{device}: {frames} quadros a 48 kHz, pico {peak:.3}, do primeiro ao último pedaço {span}, o último começou há {lag:.1?} ms");
}
