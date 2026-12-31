//! O MP4 e o MKV gravados sem recodificar, com H.264 e H.265 de verdade: o arquivo é lido de volta
//! pelo player do Aylis, pelo Symphonia (o som) e, com `AYLIS_FFMPEG_DIR` apontando para as
//! bibliotecas do FFmpeg, também por ele.

mod packets;

use std::path::{Path, PathBuf};

use aylis_core::{PropValue, Ui};
use aylis_media::*;
use packets::*;

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("aylis_packets_{}_{name}", std::process::id()))
}

fn codec_of(name: &str) -> PacketVideoCodec {
    if name.starts_with("h265") { PacketVideoCodec::H265 } else { PacketVideoCodec::H264 }
}

fn containers() -> Vec<(PacketContainer, &'static str)> {
    let mut list = vec![(PacketContainer::Mp4, "mp4")];
    if cfg!(feature = "mkv") {
        list.push((PacketContainer::Mkv, "mkv"));
    }
    list
}

/// Um segundo de tom de 440 Hz em PCM.
fn tone(rate: u32, channels: usize, seconds: f64) -> Vec<i16> {
    (0..(f64::from(rate) * seconds) as u32)
        .flat_map(|n| std::iter::repeat_n(((std::f64::consts::TAU * 440.0 * f64::from(n) / f64::from(rate)).sin() * 12_000.0) as i16, channels))
        .collect()
}

fn bytes(samples: &[i16]) -> Vec<u8> {
    samples.iter().flat_map(|s| s.to_le_bytes()).collect()
}

/// Os pacotes em tamanho e NAL, como vêm de um MP4 ou do WebRTC.
fn length_prefixed(annex: &[u8]) -> Vec<u8> {
    let starts: Vec<usize> = (0..annex.len().saturating_sub(3)).filter(|&i| annex[i..i + 3] == [0, 0, 1]).collect();
    let mut out = Vec::new();
    for (n, &s) in starts.iter().enumerate() {
        let mut end = starts.get(n + 1).copied().unwrap_or(annex.len());
        while annex[end - 1] == 0 {
            end -= 1;
        }
        out.extend_from_slice(&((end - s - 3) as u32).to_be_bytes());
        out.extend_from_slice(&annex[s + 3..end]);
    }
    out
}

fn write(path: &Path, container: PacketContainer, name: &str, sized: bool, audio: Option<PacketAudioTrack>, sound: &[(Vec<u8>, f64)]) {
    let mut w = PacketWriter::create(path, container, Some(PacketVideoTrack { codec: codec_of(name), parameters: Vec::new() }), audio).unwrap();
    // O relógio de quem manda não começa no zero.
    let base = 1234.5;
    let mut sound = sound.iter().peekable();
    for (data, time) in load(name) {
        let data = if sized { length_prefixed(&data) } else { data };
        assert!(w.write_video(&data, base + time).unwrap());
        while let Some((s, t)) = sound.next_if(|(_, t)| *t <= time) {
            assert!(w.write_audio(s, base + t).unwrap());
        }
    }
    let duration = w.finish().unwrap();
    assert!((duration - 2.3).abs() < 0.3, "{duration}");
}

fn read_sound(path: &Path) -> (u32, u16, Vec<f32>) {
    let mut source = SymphoniaSource::open_file(path).unwrap();
    let format = (source.sample_rate(), source.channels());
    let mut samples = Vec::new();
    while source.read(&mut samples) {}
    (format.0, format.1, samples)
}

/// O vídeo inteiro pelo player do Aylis: cada quadro no instante dele, e a busca.
#[cfg(windows)]
fn play(path: &Path, frames: usize) {
    let mut decoder = match open_video(&MediaSource::File(path.to_path_buf())) {
        Ok(d) => d,
        Err(e) => panic!("{}: {e}", path.display()),
    };
    // O tamanho e a duração só se sabem com o primeiro quadro.
    let mut next = decoder.next_frame();
    let info = decoder.info();
    assert_eq!((info.width, info.height), (WIDTH, HEIGHT), "{}", path.display());
    let duration = info.duration.unwrap_or(0.0);
    assert!((duration - frames as f64 / 10.0).abs() < 0.25, "{}: duração {duration}", path.display());
    let mut seen = 0;
    while let Some(f) = next {
        let expected = (f.time * 10.0).round() as usize;
        assert_eq!(expected, seen, "{}: na ordem, no instante {}, com o brilho {}", path.display(), f.time, brightness(f.image.source()));
        let light = brightness(f.image.source());
        assert!(light.abs_diff(gray(expected)) <= 6, "{}: o quadro {expected} saiu com o brilho {light}", path.display());
        seen += 1;
        next = decoder.next_frame();
    }
    assert_eq!(seen, frames, "{}", path.display());
    decoder.seek(1.5);
    let f = decoder.next_frame().expect("um quadro depois da busca");
    assert!((1.1..=1.65).contains(&f.time), "a busca parou em {}", f.time);
}

/// Se o Windows decodifica o H.265: a extensão dele não vem em todas as edições (o Server, por exemplo).
#[cfg(windows)]
fn plays_h265() -> bool {
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    let mut ui = Ui::new();
    aylis_media::register(&mut ui);
    let id = ui.create("VideoPacketDecoder", None).unwrap();
    ui.set_prop(id, "codec", "h265").unwrap();
    ui.set_prop(id, "decoder", "cpu").unwrap();
    // `Some(true)`: saiu um quadro; `Some(false)`: o erro de quem não tem o decodificador.
    let answer = Arc::new(Mutex::new(None));
    let (frame, error) = (answer.clone(), answer.clone());
    VideoPacketDecoder::set_frame_handler(&mut ui, id, move |_| *frame.lock().unwrap() = Some(true));
    ui.on(id, "on_error", move |_, _, _| *error.lock().unwrap() = Some(false));
    let sink = VideoPacketDecoder::sink(&mut ui, id).unwrap();
    for (data, time) in load("h265") {
        sink.push(&data, time);
    }
    sink.finish();
    let end = Instant::now() + Duration::from_secs(20);
    while answer.lock().unwrap().is_none() && Instant::now() < end {
        ui.process_posted();
        std::thread::sleep(Duration::from_millis(5));
    }
    let found = *answer.lock().unwrap();
    let plays = found.expect("um quadro ou o erro");
    if !plays {
        eprintln!("[aylis-skip] este Windows não tem o decodificador de H.265: o arquivo foi gravado, mas não tocado");
    }
    plays
}

/// H.264, H.265 e H.264 com quadros B, com som em PCM: tudo volta no lugar, no player do Aylis.
#[test]
fn real_video_goes_into_the_file_and_comes_back() {
    #[cfg(windows)]
    let h265 = plays_h265();
    for name in ["h264", "h265", "h264_b"] {
        for (container, extension) in containers() {
            for sized in [false, true] {
                let path = temp(&format!("{name}_{sized}.{extension}"));
                let track = PacketAudioTrack { codec: PacketAudioCodec::Pcm, rate: 48_000, channels: 2, config: Vec::new() };
                let pcm = tone(48_000, 2, 2.4);
                let sound: Vec<_> = pcm.chunks(1_920).enumerate().map(|(i, c)| (bytes(c), i as f64 * 0.02)).collect();
                write(&path, container, name, sized, Some(track), &sound);
                ffmpeg_opens(&path, 2);
                let (rate, channels, samples) = read_sound(&path);
                assert_eq!((rate, channels), (48_000, 2));
                assert!((samples.len() as f64 / 96_000.0 - 2.3).abs() < 0.05, "{}", samples.len());
                let same = samples.iter().zip(&pcm).all(|(a, b)| (a * 32_768.0 - f32::from(*b)).abs() < 1.0);
                assert!(same, "o PCM volta igual");
                #[cfg(windows)]
                if h265 || name != "h265" {
                    play(&path, FRAMES);
                }
                std::fs::remove_file(&path).unwrap();
            }
        }
    }
}

/// O AAC de verdade (o do codificador do sistema), com ADTS e cru, volta com as mesmas amostras.
#[cfg(windows)]
#[test]
fn aac_goes_as_it_is() {
    use symphonia::core::{codecs::CODEC_TYPE_AAC, formats::FormatOptions, io::MediaSourceStream, meta::MetadataOptions, probe::Hint};
    let sample = temp("source.mp4");
    let mut source = Mp4Writer::create(&sample, None, Some(AudioTrack { rate: 48_000, channels: 2 })).unwrap();
    source.write_audio(&tone(48_000, 2, 1.0)).unwrap();
    source.finish().unwrap();
    let stream = MediaSourceStream::new(Box::new(std::fs::File::open(&sample).unwrap()), Default::default());
    let mut format = symphonia::default::get_probe().format(&Hint::new(), stream, &FormatOptions::default(), &MetadataOptions::default()).unwrap().format;
    let track = format.tracks().iter().find(|t| t.codec_params.codec == CODEC_TYPE_AAC).unwrap().clone();
    let config = track.codec_params.extra_data.clone().unwrap().to_vec();
    let mut frames = Vec::new();
    while let Ok(p) = format.next_packet() {
        if p.track_id() == track.id {
            frames.push(p.data.to_vec());
        }
    }
    let index = u32::from(config[0] & 7) << 1 | u32::from(config[1] >> 7);
    let rate = [96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000][index as usize];
    let channels = u16::from(config[1] >> 3 & 0x0F);
    let (_, _, original) = read_sound(&sample);
    std::fs::remove_file(&sample).unwrap();
    for (container, extension) in containers() {
        for adts in [false, true] {
            let path = temp(&format!("aac_{adts}.{extension}"));
            let given = if adts { Vec::new() } else { config.clone() };
            let mut w = PacketWriter::create(&path, container, None, Some(PacketAudioTrack { codec: PacketAudioCodec::Aac, rate, channels, config: given })).unwrap();
            for (i, f) in frames.iter().enumerate() {
                let time = 5.0 + i as f64 * 1024.0 / f64::from(rate);
                let size = f.len() + 7;
                let head = [0xFF, 0xF1, 0x40 | (index as u8) << 2 | (channels >> 2) as u8, ((channels & 3) << 6) as u8 | (size >> 11) as u8, (size >> 3) as u8, (size << 5) as u8 | 0x1F, 0xFC];
                let data = if adts { [&head[..], f].concat() } else { f.clone() };
                assert!(w.write_audio(&data, time).unwrap());
            }
            w.finish().unwrap();
            ffmpeg_opens(&path, 1);
            let (r, c, samples) = read_sound(&path);
            assert_eq!((r, c), (rate, channels));
            // O arquivo de origem pode dizer quanto cortar no começo e no fim; aqui vão os quadros
            // inteiros.
            assert_eq!(samples.len(), frames.len() * 1024 * usize::from(channels), "{}", path.display());
            assert!(samples.len() >= original.len() && samples.iter().any(|s| s.abs() > 0.01));
            std::fs::remove_file(&path).unwrap();
        }
    }
}

/// O G.711 da câmera vira PCM; o buraco da rede vira silêncio (e não adianta o que vem depois), e
/// o som de antes do vídeo fica fora.
#[test]
fn camera_sound_keeps_its_place() {
    for (container, extension) in containers() {
        let path = temp(&format!("g711.{extension}"));
        let track = PacketAudioTrack { codec: PacketAudioCodec::Alaw, rate: 8_000, channels: 1, config: Vec::new() };
        let mut w = PacketWriter::create(&path, container, Some(PacketVideoTrack::default()), Some(track)).unwrap();
        let codes = g711_encode(G711Law::A, &tone(8_000, 1, 2.4));
        assert!(!w.write_audio(&codes[..160], 99.0).unwrap(), "antes do vídeo");
        let video = load("h264");
        // Sem o quadro-chave, ainda não há por onde começar.
        assert!(!w.write_video(&video[1].0, 99.9).unwrap());
        for (data, time) in &video {
            assert!(w.write_video(data, 100.0 + time).unwrap());
        }
        for (i, block) in codes.chunks(160).enumerate() {
            let time = i as f64 * 0.02;
            // Meio segundo perdido no meio.
            if !(1.0..1.5).contains(&time) {
                w.write_audio(block, 100.0 + time).unwrap();
            }
        }
        w.finish().unwrap();
        ffmpeg_opens(&path, 2);
        if container == PacketContainer::Mp4 {
            let (rate, channels, samples) = read_sound(&path);
            assert_eq!((rate, channels, samples.len()), (8_000, 1, 19_200));
            let loud = |from: usize, to: usize| samples[from..to].iter().fold(0f32, |m, s| m.max(s.abs()));
            assert!(loud(0, 8_000) > 0.3 && loud(8_100, 11_900) == 0.0 && loud(12_000, 19_200) > 0.3);
        }
        #[cfg(windows)]
        play(&path, FRAMES);
        std::fs::remove_file(&path).unwrap();
    }
}

/// O que o MKV já gravou abre mesmo sem fechar (o programa caiu); o MP4 não promete isso.
#[cfg(feature = "mkv")]
#[test]
fn an_interrupted_mkv_opens() {
    let path = temp("whole.mkv");
    let cut = temp("cut.mkv");
    let mut w = PacketWriter::create(&path, PacketContainer::Mkv, Some(PacketVideoTrack::default()), None).unwrap();
    for (data, time) in &load("h264")[..18] {
        w.write_video(data, *time).unwrap();
    }
    // O disco como está agora, com a gravação ainda aberta.
    std::fs::copy(&path, &cut).unwrap();
    drop(w);
    ffmpeg_opens(&cut, 1);
    #[cfg(windows)]
    {
        let mut decoder = open_video(&MediaSource::File(cut.clone())).unwrap();
        let mut n = 0;
        while decoder.next_frame().is_some() {
            n += 1;
        }
        assert!(n >= 17, "{n} de 18 quadros");
    }
    let _ = std::fs::remove_file(cut);
    std::fs::remove_file(path).unwrap();
}

/// Nada gravado não deixa arquivo, e o que não faz sentido é recusado.
#[test]
fn refuses_what_makes_no_sense() {
    let path = temp("nothing.mp4");
    assert!(PacketWriter::create(&path, PacketContainer::Mp4, None, None).is_err());
    let w = PacketWriter::create(&path, PacketContainer::Mp4, Some(PacketVideoTrack::default()), None).unwrap();
    assert!(w.finish().is_err());
    assert!(!path.exists());
    let video = load("h264");
    let mut w = PacketWriter::create(&path, PacketContainer::Mp4, Some(PacketVideoTrack::default()), None).unwrap();
    assert!(w.write_audio(&[1, 2], 0.0).is_err(), "sem trilha de som");
    assert!(w.write_video(&video[0].0, 1.0).unwrap());
    assert!(w.write_video(&video[1].0, f64::NAN).is_err());
    assert!(w.write_video(&video[1].0, 1e9).is_err(), "um salto de anos");
    assert!(!w.write_video(b"lixo qualquer", 1.1).unwrap());
    drop(w);
    std::fs::remove_file(&path).unwrap();
}

/// O componente, só pelos nomes: propriedades, métodos e os bytes em base64.
#[test]
fn the_component_records_by_name() {
    let mut ui = Ui::new();
    aylis_media::register(&mut ui);
    let id = ui.create("PacketRecorder", None).unwrap();
    let path = temp("component.mp4");
    let text = |s: &str| PropValue::String(s.into());
    ui.set_prop(id, "video_codec", "h265").unwrap();
    assert!(ui.invoke(id, "stop", &[]).is_err(), "não estava gravando");
    ui.invoke(id, "start", &[text(&path.to_string_lossy())]).unwrap();
    assert!(ui.invoke(id, "start", &[text(&path.to_string_lossy())]).is_err(), "já grava");
    // Metade pelo nome, metade pelo sink, de outra thread.
    let video = load("h265");
    for (data, time) in &video[..12] {
        let sent = ui.invoke(id, "write_video", &[text(&aylis_core::image::encode_base64(data)), PropValue::Float(*time)]).unwrap();
        assert_eq!(sent, PropValue::Bool(true));
    }
    let sink = PacketRecorder::sink(&ui, id).unwrap();
    std::thread::spawn(move || {
        for (data, time) in &video[12..] {
            assert!(sink.write_video(data, *time).unwrap());
        }
    })
    .join()
    .unwrap();
    let duration = ui.invoke(id, "stop", &[]).unwrap().to_f64().unwrap();
    assert!((duration - 2.3).abs() < 0.01, "{duration}");
    assert_eq!(ui.invoke(id, "is_recording", &[]).unwrap(), PropValue::Bool(false));
    ffmpeg_opens(&path, 1);
    #[cfg(windows)]
    if plays_h265() {
        play(&path, FRAMES);
    }
    std::fs::remove_file(path).unwrap();
}

/// Confere o arquivo com o FFmpeg (o `ffprobe` da biblioteca): as trilhas e todos os quadros, sem
/// tempos fora de ordem. Sem `AYLIS_FFMPEG_DIR`, não faz nada.
fn ffmpeg_opens(_path: &Path, _tracks: u32) {
    #[cfg(all(windows, feature = "ffmpeg"))]
    if let Some(dir) = std::env::var_os("AYLIS_FFMPEG_DIR") {
        probe::check(&PathBuf::from(dir), _path, _tracks);
    }
}

#[cfg(all(windows, feature = "ffmpeg"))]
mod probe {
    use std::ffi::{CString, c_char, c_int, c_void};
    use std::path::Path;

    use libloading::os::windows::{LOAD_WITH_ALTERED_SEARCH_PATH, Library};

    type P = *mut c_void;

    pub fn check(dir: &Path, path: &Path, tracks: u32) {
        let find = |prefix: &str| {
            let name = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(prefix))).unwrap();
            // SAFETY: a biblioteca do FFmpeg que quem roda o teste apontou.
            unsafe { Library::load_with_flags(name, LOAD_WITH_ALTERED_SEARCH_PATH) }.unwrap()
        };
        let (format, codec, util) = (find("avformat-"), find("avcodec-"), find("avutil-"));
        let file = CString::new(path.to_string_lossy().as_bytes()).unwrap();
        // SAFETY: as assinaturas da API pública do FFmpeg; os campos lidos (a quantidade de
        // trilhas em 44; no pacote, pts em 8, dts em 16, tamanho em 32, trilha em 36) estão no
        // mesmo lugar das versões 4 a 8; tudo é solto no fim.
        unsafe {
            let level = util.get::<unsafe extern "C" fn(c_int)>(b"av_log_set_level").unwrap();
            level(24);
            let open = format.get::<unsafe extern "C" fn(*mut P, *const c_char, P, P) -> c_int>(b"avformat_open_input").unwrap();
            let info = format.get::<unsafe extern "C" fn(P, P) -> c_int>(b"avformat_find_stream_info").unwrap();
            let read = format.get::<unsafe extern "C" fn(P, P) -> c_int>(b"av_read_frame").unwrap();
            let close = format.get::<unsafe extern "C" fn(*mut P)>(b"avformat_close_input").unwrap();
            let dump = format.get::<unsafe extern "C" fn(P, c_int, *const c_char, c_int)>(b"av_dump_format").unwrap();
            let alloc = codec.get::<unsafe extern "C" fn() -> P>(b"av_packet_alloc").unwrap();
            let free = codec.get::<unsafe extern "C" fn(*mut P)>(b"av_packet_free").unwrap();
            let unref = codec.get::<unsafe extern "C" fn(P)>(b"av_packet_unref").unwrap();
            let mut ctx: P = std::ptr::null_mut();
            assert_eq!(open(&mut ctx, file.as_ptr(), std::ptr::null_mut(), std::ptr::null_mut()), 0, "o FFmpeg não abre {}", path.display());
            assert!(info(ctx, std::ptr::null_mut()) >= 0);
            if std::env::var_os("AYLIS_FFMPEG_DUMP").is_some() {
                level(32);
                dump(ctx, 0, file.as_ptr(), 0);
                level(24);
            }
            assert_eq!(ctx.cast::<u8>().add(44).cast::<u32>().read(), tracks, "{}", path.display());
            let mut packet = alloc();
            let mut counts = [0; 8];
            let mut last = [i64::MIN; 8];
            while read(ctx, packet) >= 0 {
                let at = packet.cast::<u8>();
                let track = at.add(36).cast::<i32>().read() as usize;
                let (pts, dts) = (at.add(8).cast::<i64>().read(), at.add(16).cast::<i64>().read());
                assert!(at.add(32).cast::<i32>().read() > 0);
                assert!(dts == i64::MIN || (dts > last[track] && pts >= dts), "{}: trilha {track}, dts {dts} depois de {}, pts {pts}", path.display(), last[track]);
                last[track] = dts;
                counts[track] += 1;
                unref(packet);
            }
            free(&mut packet);
            close(&mut ctx);
            assert!(counts[..tracks as usize].iter().all(|&c| c >= 17), "{}: {counts:?}", path.display());
        }
        std::mem::forget((format, codec, util));
    }
}

/// Refaz os `tests/data/*.packets` com o codificador do Windows (o H.265 pede a extensão HEVC e
/// uma placa que o codifique): `cargo test -p aylis-media --test packet_writer -- --ignored`.
#[cfg(windows)]
#[test]
#[ignore = "regrava os pacotes dos testes"]
fn make_the_packets() {
    use windows::Win32::Media::MediaFoundation::*;
    use windows::core::HSTRING;
    // SAFETY: chamadas COM do Media Foundation com objetos criados aqui.
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_FULL).unwrap();
        for (name, subtype, b_frames) in [("h264", MFVideoFormat_H264, 0), ("h264_b", MFVideoFormat_H264, 2), ("h265", MFVideoFormat_HEVC, 0)] {
            let path = temp(&format!("make_{name}.mp4"));
            let mut attributes = None;
            MFCreateAttributes(&mut attributes, 1).unwrap();
            let attributes = attributes.unwrap();
            attributes.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, u32::from(name == "h265")).unwrap();
            let writer = MFCreateSinkWriterFromURL(&HSTRING::from(path.as_os_str()), None, &attributes).unwrap();
            let kind = |subtype| {
                let t = MFCreateMediaType().unwrap();
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).unwrap();
                t.SetGUID(&MF_MT_SUBTYPE, &subtype).unwrap();
                t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).unwrap();
                t.SetUINT64(&MF_MT_FRAME_SIZE, u64::from(WIDTH) << 32 | u64::from(HEIGHT)).unwrap();
                t.SetUINT64(&MF_MT_FRAME_RATE, 10 << 32 | 1).unwrap();
                t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1 << 32 | 1).unwrap();
                t
            };
            let out = kind(subtype);
            out.SetUINT32(&MF_MT_AVG_BITRATE, 300_000).unwrap();
            out.SetUINT32(&MF_MT_MAX_KEYFRAME_SPACING, 12).unwrap();
            if b_frames > 0 {
                out.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_Main.0 as u32).unwrap();
            }
            let stream = writer.AddStream(&out).unwrap();
            let mut parameters = None;
            MFCreateAttributes(&mut parameters, 2).unwrap();
            let parameters = parameters.unwrap();
            parameters.SetUINT32(&CODECAPI_AVEncMPVGOPSize, 12).unwrap();
            parameters.SetUINT32(&CODECAPI_AVEncMPVDefaultBPictureCount, b_frames).unwrap();
            writer.SetInputMediaType(stream, &kind(MFVideoFormat_NV12), &parameters).unwrap();
            writer.BeginWriting().unwrap();
            for i in 0..FRAMES {
                let y = (WIDTH * HEIGHT) as usize;
                let mut frame = vec![128u8; y * 3 / 2];
                // O brilho em faixa limitada.
                frame[..y].fill((16.0 + f64::from(gray(i)) * 219.0 / 255.0).round() as u8);
                let buffer = MFCreateMemoryBuffer(frame.len() as u32).unwrap();
                let mut at = std::ptr::null_mut();
                buffer.Lock(&mut at, None, None).unwrap();
                std::ptr::copy_nonoverlapping(frame.as_ptr(), at, frame.len());
                buffer.Unlock().unwrap();
                buffer.SetCurrentLength(frame.len() as u32).unwrap();
                let sample = MFCreateSample().unwrap();
                sample.AddBuffer(&buffer).unwrap();
                sample.SetSampleTime(i as i64 * 1_000_000).unwrap();
                sample.SetSampleDuration(1_000_000).unwrap();
                writer.WriteSample(stream, &sample).unwrap();
            }
            writer.Finalize().unwrap();

            // De volta, comprimido como está.
            let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), None).unwrap();
            let video = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            let native = reader.GetNativeMediaType(video, 0).unwrap();
            let size = native.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER).unwrap_or(0);
            let mut head = vec![0u8; size as usize];
            if size > 0 {
                native.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut head, None).unwrap();
            }
            reader.SetCurrentMediaType(video, None, &native).unwrap();
            let mut packets = Vec::new();
            loop {
                let (mut flags, mut time, mut sample) = (0, 0, None);
                reader.ReadSample(video, 0, None, Some(&mut flags), Some(&mut time), Some(&mut sample)).unwrap();
                if let Some(s) = sample {
                    let buffer: IMFMediaBuffer = s.ConvertToContiguousBuffer().unwrap();
                    let (mut at, mut size) = (std::ptr::null_mut(), 0);
                    buffer.Lock(&mut at, None, Some(&mut size)).unwrap();
                    packets.push((std::slice::from_raw_parts(at, size as usize).to_vec(), time));
                    buffer.Unlock().unwrap();
                }
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    break;
                }
            }
            let first = packets.iter().map(|p| p.1).min().unwrap();
            println!("{name}: {} pacotes, cabeçalho {head:02x?}", packets.len());
            let mut out = Vec::new();
            for (i, (data, time)) in packets.iter().enumerate() {
                println!("  {:.1} s, {} bytes: {:02x?}", (time - first) as f64 / 1e7, data.len(), &data[..data.len().min(48)]);
                // Os parâmetros do cabeçalho, no primeiro quadro, se ele não os traz.
                let data = if i == 0 && !data.starts_with(&head) { [&head[..], data].concat() } else { data.clone() };
                out.extend_from_slice(&(data.len() as u32).to_le_bytes());
                out.extend_from_slice(&(time - first).to_le_bytes());
                out.extend_from_slice(&data);
            }
            std::fs::write(format!("{}/tests/data/{name}.packets", env!("CARGO_MANIFEST_DIR")), out).unwrap();
            drop(reader);
            std::fs::remove_file(path).unwrap();
        }
    }
}
