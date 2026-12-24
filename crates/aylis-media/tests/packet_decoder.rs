//! O vídeo por pacotes decodificado de verdade: o H.264 e o H.265 de `tests/data`, pelo sistema (na
//! placa e no processador) e, com `AYLIS_FFMPEG_DIR` apontando para as bibliotecas, pelo FFmpeg.

mod packets;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aylis_core::{ComponentId, PropValue, Ui};
use aylis_media::*;
use packets::*;

fn codec_name(name: &str) -> &'static str {
    if name.starts_with("h265") { "h265" } else { "h264" }
}

/// Os quadros que saíram: o instante e o brilho.
type Seen = Arc<Mutex<Vec<(f64, u8)>>>;

fn new_decoder(ui: &mut Ui, name: &str, decoder: &str) -> (ComponentId, Seen, Arc<Mutex<Vec<String>>>) {
    let id = ui.create("VideoPacketDecoder", None).unwrap();
    ui.set_prop(id, "codec", codec_name(name)).unwrap();
    ui.set_prop(id, "decoder", decoder).unwrap();
    let seen = Seen::default();
    let frames = seen.clone();
    VideoPacketDecoder::set_frame_handler(ui, id, move |f| {
        assert_eq!(f.size().map(|s| (s.width as u32, s.height as u32)), Some((WIDTH, HEIGHT)));
        frames.lock().unwrap().push((f.time, brightness(f.image.source())));
    });
    let log = Arc::new(Mutex::new(Vec::new()));
    for event in ["on_start", "on_error", "on_keyframe_needed"] {
        let log = log.clone();
        ui.on(id, event, move |_, _, args| {
            let text = if let aylis_core::EventArgs::Text(t) = args { format!(" {t}") } else { String::new() };
            log.lock().unwrap().push(format!("{event}{text}"));
        });
    }
    (id, seen, log)
}

/// Espera, com prazo, processando os avisos da tela.
fn wait(ui: &mut Ui, what: &str, done: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end, "não chegou: {what}");
        ui.process_posted();
        std::thread::sleep(Duration::from_millis(5));
    }
    ui.process_posted();
}

fn check_all(name: &str, seen: &Seen, base: f64) {
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), FRAMES, "{name}: {seen:?}");
    for (i, (time, light)) in seen.iter().enumerate() {
        assert!((time - base - i as f64 / 10.0).abs() < 1e-3, "{name}: o quadro {i} no instante {time}: {seen:?}");
        assert!(light.abs_diff(gray(i)) <= 6, "{name}: o quadro {i} com o brilho {light}");
    }
}

/// O sistema decodifica (ou o teste pula, dizendo por quê): sempre no Windows, menos o H.265 sem a
/// extensão.
fn system_decodes(name: &str, log: &Mutex<Vec<String>>) -> bool {
    let log = log.lock().unwrap();
    let Some(e) = log.iter().find(|l| l.starts_with("on_error")) else { return true };
    assert!(!cfg!(windows) || name.starts_with("h265"), "{name}: {e}");
    eprintln!("{name}: {e}");
    false
}

/// Cada formato, na placa e no processador, com a baixa latência e sem ela: todos os quadros, na
/// ordem, no instante certo e com a cor certa.
#[test]
fn the_system_decodes_every_frame() {
    for name in ["h264", "h265", "h264_b"] {
        for decoder in ["cpu", "gpu"] {
            for low_latency in [true, false] {
                let mut ui = Ui::new();
                aylis_media::register(&mut ui);
                let (id, seen, log) = new_decoder(&mut ui, name, decoder);
                ui.set_prop(id, "low_latency", low_latency).unwrap();
                let sink = VideoPacketDecoder::sink(&mut ui, id).unwrap();
                let video = load(name);
                assert!(!sink.push(&video[3].0, 1.0), "antes do quadro-chave");
                // De outra thread, como a da rede.
                let sender = sink.clone();
                std::thread::spawn(move || {
                    for (data, time) in &video {
                        assert!(sender.push(data, 50.0 + time));
                    }
                    sender.finish();
                })
                .join()
                .unwrap();
                let begin = Instant::now();
                wait(&mut ui, name, || seen.lock().unwrap().len() >= FRAMES || log.lock().unwrap().iter().any(|l| l.starts_with("on_error")));
                if system_decodes(name, &log) {
                    println!("{name} {decoder} latência baixa {low_latency}: {FRAMES} quadros em {:?}", begin.elapsed());
                    check_all(&format!("{name} {decoder} {low_latency}"), &seen, 50.0);
                    assert_eq!(log.lock().unwrap().first().map(String::as_str), Some("on_start"));
                }
            }
        }
    }
}

/// Ao vivo, cada quadro sai logo, sem esperar os próximos (nem o fim).
#[cfg(windows)]
#[test]
fn a_live_frame_comes_out_at_once() {
    for decoder in ["cpu", "gpu"] {
        let mut ui = Ui::new();
        aylis_media::register(&mut ui);
        let (id, seen, _) = new_decoder(&mut ui, "h264", decoder);
        let sink = VideoPacketDecoder::sink(&mut ui, id).unwrap();
        for (i, (data, time)) in load("h264").iter().enumerate() {
            sink.push(data, *time);
            wait(&mut ui, &format!("{decoder}: o quadro {i}"), || seen.lock().unwrap().len() == i + 1);
        }
    }
}

/// No `VideoPlayer` do `target`, só pelos nomes; a placa e o tamanho são os do player.
#[cfg(windows)]
#[test]
fn shows_in_a_video_player_by_name() {
    let mut ui = Ui::new();
    aylis_media::register(&mut ui);
    let player = ui.create("VideoPlayer", None).unwrap();
    let id = ui.create("VideoPacketDecoder", None).unwrap();
    ui.set_prop(id, "target", PropValue::Component(Some(player))).unwrap();
    let video = load("h264");
    for (data, time) in &video {
        let sent = ui.invoke(id, "write", &[PropValue::String(aylis_core::image::encode_base64(data)), PropValue::Float(*time)]).unwrap();
        assert_eq!(sent, PropValue::Bool(true));
    }
    ui.invoke(id, "finish", &[]).unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    while ui.invoke(id, "frames", &[]).unwrap() != PropValue::Int(FRAMES as i64) {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(5));
    }
    // Depois do `reset`, só um quadro-chave serve.
    ui.invoke(id, "reset", &[]).unwrap();
    let mut write = |n: usize| ui.invoke(id, "write", &[PropValue::String(aylis_core::image::encode_base64(&video[n].0)), PropValue::Float(9.0)]).unwrap();
    assert_eq!((write(1), write(0), write(1)), (PropValue::Bool(false), PropValue::Bool(true), PropValue::Bool(true)));
}

/// Quem não acompanha perde os pacotes do meio, avisa uma vez e volta no próximo quadro-chave; o
/// provedor é o componente do app que responde à mensagem.
#[test]
fn a_slow_decoder_skips_to_the_next_keyframe() {
    struct Slow(Arc<Mutex<Vec<f64>>>);
    impl PacketDecoderFactory for Slow {
        fn name(&self) -> &str {
            "lento"
        }
        fn open(&self, options: &PacketDecoderOptions) -> Result<Box<dyn PacketDecoder>, String> {
            assert_eq!((options.width, options.height), (WIDTH, HEIGHT));
            Ok(Box::new(Slow(self.0.clone())))
        }
    }
    impl PacketDecoder for Slow {
        fn push(&mut self, _: &[u8], time: f64) -> Result<(), String> {
            std::thread::sleep(Duration::from_millis(3));
            self.0.lock().unwrap().push(time);
            Ok(())
        }
        fn next_frame(&mut self, _: Duration) -> Result<Option<Frame>, String> {
            Ok(None)
        }
        fn finish(&mut self) -> Result<(), String> {
            Ok(())
        }
    }
    #[derive(Default)]
    struct Provider(Arc<Mutex<Vec<f64>>>);
    impl aylis_core::Component for Provider {
        fn class_name(&self) -> &'static str {
            "SlowProvider"
        }
        fn message(&mut self, _: &mut aylis_core::EventCtx<'_>, message: &dyn std::any::Any) {
            if let Some(r) = message.downcast_ref::<PacketDecoderRequest>() {
                r.answer(Arc::new(Slow(self.0.clone())));
            }
        }
    }
    let mut ui = Ui::new();
    aylis_media::register(&mut ui);
    let (id, _, log) = new_decoder(&mut ui, "h264", "auto");
    // Um componente que não é provedor é recusado com o motivo.
    let wrong = ui.create("Playlist", None).unwrap();
    ui.set_prop(id, "provider", PropValue::Component(Some(wrong))).unwrap();
    assert!(VideoPacketDecoder::sink(&mut ui, id).is_none());
    assert!(log.lock().unwrap()[0].starts_with("on_error"));
    let times = Arc::new(Mutex::new(Vec::new()));
    let provider = ui.add_root(Provider(times.clone()));
    ui.set_prop(id, "provider", PropValue::Component(Some(provider))).unwrap();
    let sink = VideoPacketDecoder::sink(&mut ui, id).unwrap();
    let video = load("h264");
    let mut accepted = Vec::new();
    for n in 0..20 {
        for (i, (data, _)) in video.iter().enumerate() {
            if sink.push(data, (n * FRAMES + i) as f64) {
                accepted.push(n * FRAMES + i);
            }
        }
    }
    assert!((60..200).contains(&accepted.len()), "{}", accepted.len());
    // Cada recomeço é num quadro-chave (um a cada 12).
    assert!(accepted.windows(2).all(|w| w[1] == w[0] + 1 || w[1] % 12 == 0), "{accepted:?}");
    wait(&mut ui, "os aceitos", || times.lock().unwrap().len() == accepted.len());
    assert!(log.lock().unwrap().iter().any(|l| l == "on_keyframe_needed"));
    // Solto o componente, o sink guardado não entrega mais.
    ui.free(id);
    assert!(!sink.push(&video[0].0, 0.0));
}

/// O FFmpeg carregado em execução. Sem as bibliotecas, o erro diz o que falta.
#[cfg(feature = "ffmpeg")]
#[test]
fn ffmpeg_decodes_every_frame() {
    let mut ui = Ui::new();
    aylis_media::register(&mut ui);
    let provider = ui.create("FfmpegPacketDecoder", None).unwrap();
    let version = ui.invoke(provider, "version", &[]);
    println!("{version:?}");
    if std::env::var_os("AYLIS_FFMPEG_DIR").is_none() {
        return;
    }
    version.unwrap();
    for name in ["h264", "h265", "h264_b"] {
        for low_latency in [true, false] {
            let (id, seen, log) = new_decoder(&mut ui, name, "auto");
            ui.set_prop(id, "low_latency", low_latency).unwrap();
            ui.set_prop(id, "provider", PropValue::Component(Some(provider))).unwrap();
            let sink = VideoPacketDecoder::sink(&mut ui, id).unwrap();
            for (data, time) in &load(name) {
                assert!(sink.push(data, *time));
            }
            sink.finish();
            wait(&mut ui, name, || seen.lock().unwrap().len() >= FRAMES || log.lock().unwrap().iter().any(|l| l.starts_with("on_error")));
            assert!(!log.lock().unwrap().iter().any(|l| l.starts_with("on_error")), "{name}: {log:?}");
            check_all(&format!("ffmpeg {name} {low_latency}"), &seen, 0.0);
            assert!(!sink.is_hardware());
        }
    }
}
