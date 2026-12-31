//! O vídeo por pacotes decodificado de verdade: o H.264 e o H.265 de `tests/data`, pelo sistema (na
//! placa e no processador) e, com `AYLIS_FFMPEG_DIR` apontando para as bibliotecas, pelo FFmpeg.

mod packets;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aylis_core::{ComponentId, PropValue, Ui};
use aylis_media::*;
use packets::*;

fn codec_name(name: &str) -> &'static str {
    match name {
        "h265" => "h265",
        "av1" => "av1",
        _ => "h264",
    }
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

/// O sistema decodifica (ou o teste pula, dizendo por quê): sempre no Windows, menos o H.265 e o
/// AV1 sem a extensão.
fn system_decodes(name: &str, log: &Mutex<Vec<String>>) -> bool {
    let log = log.lock().unwrap();
    let Some(e) = log.iter().find(|l| l.starts_with("on_error")) else { return true };
    assert!(!cfg!(windows) || matches!(name, "h265" | "av1"), "{name}: {e}");
    eprintln!("{name}: {e}");
    false
}

/// Cada formato, na placa e no processador, com a baixa latência e sem ela: todos os quadros, na
/// ordem, no instante certo e com a cor certa.
#[test]
fn the_system_decodes_every_frame() {
    for name in ["h264", "h265", "h264_b", "av1"] {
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
    for (name, decoder) in ["h264", "h265", "h264_b", "av1"].into_iter().flat_map(|n| ["cpu", "gpu"].map(|d| (n, d))) {
        for low_latency in [true, false] {
            let (id, seen, log) = new_decoder(&mut ui, name, decoder);
            ui.set_prop(id, "low_latency", low_latency).unwrap();
            ui.set_prop(id, "provider", PropValue::Component(Some(provider))).unwrap();
            let sink = VideoPacketDecoder::sink(&mut ui, id).unwrap();
            for (data, time) in &load(name) {
                assert!(sink.push(data, *time));
            }
            // Quem decodificou, antes de o `finish` fechar.
            wait(&mut ui, name, || !seen.lock().unwrap().is_empty() || log.lock().unwrap().iter().any(|l| l.starts_with("on_error")));
            println!("ffmpeg {name} {decoder} {low_latency}: na placa = {}", sink.is_hardware());
            assert!(decoder == "gpu" || !sink.is_hardware());
            sink.finish();
            wait(&mut ui, name, || seen.lock().unwrap().len() >= FRAMES || log.lock().unwrap().iter().any(|l| l.starts_with("on_error")));
            assert!(!log.lock().unwrap().iter().any(|l| l.starts_with("on_error")), "{name}: {log:?}");
            check_all(&format!("ffmpeg {name} {decoder} {low_latency}"), &seen, 0.0);
        }
    }
}

/// O codec `other`: os pacotes chegam ao provedor do app como vieram, e quem diz o quadro-chave é o app.
#[test]
fn another_codec_reaches_the_provider_untouched() {
    type Packets = Arc<Mutex<Vec<Vec<u8>>>>;
    struct Raw(Packets);
    impl PacketDecoderFactory for Raw {
        fn name(&self) -> &str {
            "próprio"
        }
        fn open(&self, options: &PacketDecoderOptions) -> Result<Box<dyn PacketDecoder>, String> {
            assert_eq!((options.codec, options.parameters.len()), (PacketVideoCodec::Other, 0));
            Ok(Box::new(Raw(self.0.clone())))
        }
    }
    impl PacketDecoder for Raw {
        fn push(&mut self, packet: &[u8], _: f64) -> Result<(), String> {
            self.0.lock().unwrap().push(packet.to_vec());
            Ok(())
        }
        fn next_frame(&mut self, _: Duration) -> Result<Option<Frame>, String> {
            Ok(None)
        }
        fn finish(&mut self) -> Result<(), String> {
            Ok(())
        }
    }
    struct Provider(Packets);
    impl aylis_core::Component for Provider {
        fn class_name(&self) -> &'static str {
            "RawProvider"
        }
        fn message(&mut self, _: &mut aylis_core::EventCtx<'_>, message: &dyn std::any::Any) {
            if let Some(r) = message.downcast_ref::<PacketDecoderRequest>() {
                r.answer(Arc::new(Raw(self.0.clone())));
            }
        }
    }
    let mut ui = Ui::new();
    aylis_media::register(&mut ui);
    let (id, _, log) = new_decoder(&mut ui, "h264", "auto");
    ui.set_prop(id, "codec", "other").unwrap();
    // Sem provedor, o sistema recusa com o motivo.
    let sink = VideoPacketDecoder::sink(&mut ui, id).unwrap();
    sink.push(&[1], 0.0);
    wait(&mut ui, "a recusa", || log.lock().unwrap().iter().any(|l| l.starts_with("on_error")));
    let packets = Packets::default();
    let provider = ui.add_root(Provider(packets.clone()));
    ui.set_prop(id, "provider", PropValue::Component(Some(provider))).unwrap();
    let sink = VideoPacketDecoder::sink(&mut ui, id).unwrap();
    assert!(!sink.push_keyed(&[0, 0, 1, 9], 0.0, false), "antes do quadro-chave");
    assert!(sink.push_keyed(&[0, 0, 1, 7], 0.0, true) && sink.push_keyed(&[0, 0, 0, 8], 0.1, false));
    let key = ui.invoke(id, "write_keyed", &[PropValue::String(aylis_core::image::encode_base64(&[5])), PropValue::Float(0.2), PropValue::Bool(false)]).unwrap();
    assert_eq!(key, PropValue::Bool(true));
    wait(&mut ui, "os três", || packets.lock().unwrap().len() == 3);
    assert_eq!(*packets.lock().unwrap(), [vec![0, 0, 1, 7], vec![0, 0, 0, 8], vec![5]]);
}

/// Um quadro H.264 4:4:4 (High 4:4:4 Predictive) com os pixels sem comprimir (`I_PCM`): cinza, com a
/// cor trocando a cada coluna, o que o 4:2:0 não guarda.
fn h264_444() -> Vec<u8> {
    #[derive(Default)]
    struct Writer(Vec<u8>, usize);
    impl Writer {
        fn bits(&mut self, value: u32, n: u32) {
            for i in (0..n).rev() {
                if self.1 % 8 == 0 {
                    self.0.push(0);
                }
                *self.0.last_mut().unwrap() |= ((value >> i & 1) as u8) << (7 - self.1 % 8);
                self.1 += 1;
            }
        }
        fn ue(&mut self, value: u32) {
            let n = (value + 1).ilog2();
            self.bits(0, n);
            self.bits(value + 1, n + 1);
        }
        fn align(&mut self) {
            while self.1 % 8 != 0 {
                self.bits(0, 1);
            }
        }
        /// O NAL em Annex-B, com o fim e os bytes de proteção.
        fn nal(mut self, head: u8) -> Vec<u8> {
            self.bits(1, 1);
            self.align();
            let mut out = vec![0, 0, 0, 1, head];
            let mut zeros = 0;
            for b in self.0 {
                if zeros >= 2 && b <= 3 {
                    out.push(3);
                    zeros = 0;
                }
                zeros = if b == 0 { zeros + 1 } else { 0 };
                out.push(b);
            }
            out
        }
    }
    let mut sps = Writer::default();
    sps.bits(244 << 16 | 30, 24);
    // O id, 4:4:4, os 8 bits, sem escala; o POC do tipo 2, sem referências.
    sps.ue(0);
    sps.ue(3);
    sps.bits(0, 1);
    sps.ue(0);
    sps.ue(0);
    sps.bits(0, 2);
    sps.ue(0);
    sps.ue(2);
    sps.ue(0);
    sps.bits(0, 1);
    sps.ue(WIDTH / 16 - 1);
    sps.ue(HEIGHT / 16 - 1);
    sps.bits(0b1100, 4);
    let mut pps = Writer::default();
    pps.ue(0);
    pps.ue(0);
    pps.bits(0, 2);
    pps.ue(0);
    pps.ue(0);
    pps.ue(0);
    pps.bits(0, 3);
    pps.ue(0);
    pps.ue(0);
    pps.ue(0);
    pps.bits(0, 3);
    let mut slice = Writer::default();
    slice.ue(0);
    slice.ue(7);
    slice.ue(0);
    slice.bits(0, 4);
    slice.ue(0);
    slice.bits(0, 2);
    slice.ue(0);
    for _ in 0..WIDTH / 16 * (HEIGHT / 16) {
        slice.ue(25);
        slice.align();
        for plane in 0..3 {
            for i in 0..256 {
                slice.bits(if plane == 1 { [60, 196][i % 2] } else { 128 }, 8);
            }
        }
    }
    [sps.nal(0x67), pps.nal(0x68), slice.nal(0x65)].concat()
}

/// O 4:4:4 no decodificador do sistema: mostra ou diz que não dá, nunca cala.
#[test]
fn full_color_is_shown_or_refused_with_the_reason() {
    let mut ui = Ui::new();
    aylis_media::register(&mut ui);
    let (id, seen, log) = new_decoder(&mut ui, "h264", "auto");
    let sink = VideoPacketDecoder::sink(&mut ui, id).unwrap();
    assert!(sink.push(&h264_444(), 0.0));
    sink.finish();
    wait(&mut ui, "o 4:4:4", || !seen.lock().unwrap().is_empty() || log.lock().unwrap().iter().any(|l| l.starts_with("on_error")));
    if cfg!(windows) {
        assert!(log.lock().unwrap()[0].contains("4:4:4"), "{log:?}");
    }
}

/// Um canvas da mesma placa recebe a textura, sem passar pela memória, com a mesma imagem.
#[cfg(all(feature = "ffmpeg", windows))]
#[test]
fn ffmpeg_hands_the_texture_to_a_canvas_of_the_same_card() {
    use aylis_media::PacketDecoderFactory;
    let (Some(_), Some(adapter_luid)) = (std::env::var_os("AYLIS_FFMPEG_DIR"), aylis_media::mf::video_adapter()) else { return };
    let options = PacketDecoderOptions { decode: aylis_media::VideoDecode::Gpu, ..Default::default() };
    let mut d = aylis_media::FfmpegDecoderFactory::default().open(&options).unwrap();
    d.set_target(&aylis_media::PacketDecoderTarget { size: (0, 0), gpu: Some(aylis_core::GpuDevice::Direct3D11 { adapter_luid }) });
    let mut count = 0;
    for (data, time) in &load("h264") {
        d.push(data, *time).unwrap();
        while let Some(f) = d.next_frame(Duration::ZERO).unwrap() {
            assert!(f.gpu.is_some(), "o quadro {count} veio em pixels");
            let image = f.to_image().unwrap();
            let aylis_core::ImageSource::Bgra { pixels, .. } = image.source() else { panic!("sem pixels") };
            assert!(pixels[pixels.len() / 2].abs_diff(gray(count)) <= 6, "o quadro {count}");
            count += 1;
        }
    }
    assert!(count > 0 && d.is_hardware());
}

/// A placa não decodifica o 4:4:4: sem o aviso de que ele vem, o FFmpeg recomeça no processador
/// desde o primeiro pacote, e o quadro sai.
#[cfg(feature = "ffmpeg")]
#[test]
fn ffmpeg_goes_back_to_the_processor_without_losing_a_frame() {
    use aylis_media::PacketDecoderFactory;
    if std::env::var_os("AYLIS_FFMPEG_DIR").is_none() {
        return;
    }
    let options = PacketDecoderOptions { decode: aylis_media::VideoDecode::Gpu, width: 1920, height: 1080, ..Default::default() };
    let mut d = aylis_media::FfmpegDecoderFactory::default().open(&options).unwrap();
    let card = d.is_hardware();
    println!("abriu na placa: {card}");
    for i in 0..3 {
        d.push(&h264_444(), f64::from(i)).unwrap();
    }
    d.finish().unwrap();
    let times: Vec<f64> = std::iter::from_fn(|| d.next_frame(Duration::ZERO).unwrap()).map(|f| f.time).collect();
    assert_eq!(times, [0.0, 1.0, 2.0]);
    assert!(!d.is_hardware());
}

/// Pelo FFmpeg, o 4:4:4 sai com a cor de cada coluna.
#[cfg(feature = "ffmpeg")]
#[test]
fn ffmpeg_keeps_the_color_of_each_pixel() {
    if std::env::var_os("AYLIS_FFMPEG_DIR").is_none() {
        return;
    }
    let mut ui = Ui::new();
    aylis_media::register(&mut ui);
    let provider = ui.create("FfmpegPacketDecoder", None).unwrap();
    let id = ui.create("VideoPacketDecoder", None).unwrap();
    ui.set_prop(id, "provider", PropValue::Component(Some(provider))).unwrap();
    let blue = Arc::new(Mutex::new(Vec::new()));
    let out = blue.clone();
    VideoPacketDecoder::set_frame_handler(&ui, id, move |f| {
        let aylis_core::ImageSource::Bgra { pixels, width, .. } = f.image.source() else { panic!("um quadro em pixels") };
        let row = (100 * width * 4) as usize;
        *out.lock().unwrap() = (0..4).map(|x| pixels[row + 400 + x * 4]).collect();
    });
    let sink = VideoPacketDecoder::sink(&mut ui, id).unwrap();
    assert!(sink.push(&h264_444(), 0.0));
    sink.finish();
    wait(&mut ui, "o quadro", || !blue.lock().unwrap().is_empty());
    let blue = blue.lock().unwrap();
    assert!(blue[0] < 60 && blue[1] > 200 && blue[0] == blue[2] && blue[1] == blue[3], "{blue:?}");
}
