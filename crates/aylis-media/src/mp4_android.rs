//! O [`Mp4Writer`] do Android: o `AMediaCodec` do NDK codifica (H.264 e AAC, no hardware do
//! aparelho quando houver) e o `AMediaMuxer` grava o MP4. Tudo na thread de quem grava (a da
//! câmera): cada quadro entra no codificador e o que ele já terminou vai para o arquivo.
//!
//! As chaves do formato são escritas como texto, como no decodificador ([`crate::mediacodec`]):
//! as constantes `AMEDIAFORMAT_KEY_*` nem todas existem no Android 8 (API 26). Pelo mesmo motivo,
//! o `AMediaCodec_getInputFormat` (API 28, o passo de linha que o codificador quer) é procurado
//! na hora; sem ele, o passo é a largura.

use std::ffi::{CString, c_char, c_void};
use std::os::fd::AsRawFd;
use std::path::Path;

use ndk_sys as sys;

use crate::camera::{Plane, YuvFrame};
use crate::mediacodec::{get_i32, key};
use crate::mp4_writer::{AudioTrack, ENCODER_COLORS, EncoderLayout, VideoTrack, audio_pts, even_size, fill_yuv420, next_pts, orientation_hint, rgba_to_nv12, video_bitrate};

/// Quanto esperar por um buffer de entrada livre, em microssegundos.
const INPUT_WAIT_US: i64 = 10_000;

/// Um codificador aberto e a trilha dele no MP4 (depois do primeiro formato de saída).
struct Encoder {
    codec: *mut sys::AMediaCodec,
    track: Option<usize>,
    /// O fim da entrada já foi mandado e o da saída já chegou.
    eos_sent: bool,
    eos_seen: bool,
}

impl Encoder {
    /// Cria e configura o codificador de `mime` com o formato que `setup` preenche.
    fn open(mime: &str, setup: impl Fn(*mut sys::AMediaFormat)) -> Result<Self, String> {
        let mime_c = CString::new(mime).map_err(|e| e.to_string())?;
        // SAFETY: o formato é criado, usado e liberado aqui; o codec, se não configurar, é
        // liberado antes de voltar.
        unsafe {
            let codec = sys::AMediaCodec_createEncoderByType(mime_c.as_ptr());
            if codec.is_null() {
                return Err(aylis_core::messages::tf("o sistema não tem codificador de {0}", &[&mime]));
            }
            let format = sys::AMediaFormat_new();
            sys::AMediaFormat_setString(format, key("mime").as_ptr(), mime_c.as_ptr());
            setup(format);
            let status = sys::AMediaCodec_configure(codec, format, std::ptr::null_mut(), std::ptr::null_mut(), sys::AMEDIACODEC_CONFIGURE_FLAG_ENCODE as u32);
            sys::AMediaFormat_delete(format);
            if status.0 != 0 || sys::AMediaCodec_start(codec).0 != 0 {
                sys::AMediaCodec_delete(codec);
                return Err(format!("gravação: o codificador de {mime} recusou o formato ({})", status.0));
            }
            Ok(Self { codec, track: None, eos_sent: false, eos_seen: false })
        }
    }

    /// Um buffer de entrada livre (índice e bytes), esperando até `wait` microssegundos.
    fn input(&mut self, wait: i64) -> Option<(usize, &mut [u8])> {
        // SAFETY: o índice e o buffer vêm do próprio codec; o buffer vale até o `queue`.
        unsafe {
            let idx = sys::AMediaCodec_dequeueInputBuffer(self.codec, wait);
            if idx < 0 {
                return None;
            }
            let mut size = 0usize;
            let buf = sys::AMediaCodec_getInputBuffer(self.codec, idx as usize, &mut size);
            if buf.is_null() {
                // Devolve o índice vazio (não fica preso).
                sys::AMediaCodec_queueInputBuffer(self.codec, idx as usize, 0, 0, 0, 0);
                return None;
            }
            Some((idx as usize, std::slice::from_raw_parts_mut(buf, size)))
        }
    }

    fn queue(&self, idx: usize, len: usize, pts: u64, flags: u32) -> Result<(), String> {
        // SAFETY: `idx` veio do `input` e ainda não foi devolvido.
        let status = unsafe { sys::AMediaCodec_queueInputBuffer(self.codec, idx, 0, len, pts, flags) };
        if status.0 == 0 { Ok(()) } else { Err(format!("gravação: o codificador recusou o buffer ({})", status.0)) }
    }

    /// Manda o fim da entrada (uma vez); `false` se ainda não havia buffer livre.
    fn send_eos(&mut self, pts: u64) -> bool {
        if self.eos_sent {
            return true;
        }
        let Some((idx, _)) = self.input(INPUT_WAIT_US) else { return false };
        self.eos_sent = self.queue(idx, 0, pts, sys::AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM).is_ok();
        self.eos_sent
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        // SAFETY: o codec é nosso e é liberado uma vez.
        unsafe {
            sys::AMediaCodec_stop(self.codec);
            sys::AMediaCodec_delete(self.codec);
        }
    }
}

/// Uma amostra codificada que saiu antes de o MP4 começar (ele só começa com o formato de todas
/// as trilhas).
struct Pending {
    video: bool,
    data: Vec<u8>,
    info: sys::AMediaCodecBufferInfo,
}

/// Grava um MP4/M4A aos poucos. [`finish`](Self::finish) fecha o arquivo; solto sem ele, o
/// arquivo fica incompleto.
pub struct Mp4Writer {
    // Os codificadores saem antes do muxer, e o muxer antes do arquivo (a ordem dos campos).
    video: Option<(Encoder, VideoTrack, EncoderLayout, usize, usize)>,
    audio: Option<(Encoder, AudioTrack)>,
    muxer: *mut sys::AMediaMuxer,
    _file: std::fs::File,
    started: bool,
    orientation: i32,
    pending: Vec<Pending>,
    last_video: Option<u64>,
    audio_frames: u64,
    nv12: Vec<u8>,
}

/// O `AMediaCodec_getInputFormat` (API 28), se o sistema tiver: procurado na hora, para a
/// biblioteca do app continuar carregando no Android 8.
fn input_format(codec: *mut sys::AMediaCodec) -> *mut sys::AMediaFormat {
    unsafe extern "C" {
        fn dlopen(name: *const c_char, flags: i32) -> *mut c_void;
        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    type GetInputFormat = unsafe extern "C" fn(*mut sys::AMediaCodec) -> *mut sys::AMediaFormat;
    // SAFETY: a `libmediandk.so` já está carregada (o app liga a ela); o símbolo, se existir, tem
    // a assinatura do NDK (um codec, devolve um formato que é nosso).
    unsafe {
        // 1 = RTLD_LAZY (o mesmo valor no Android de 32 e de 64 bits).
        let lib = dlopen(c"libmediandk.so".as_ptr(), 1);
        if lib.is_null() {
            return std::ptr::null_mut();
        }
        let f = dlsym(lib, c"AMediaCodec_getInputFormat".as_ptr());
        if f.is_null() {
            return std::ptr::null_mut();
        }
        let f: GetInputFormat = std::mem::transmute(f);
        f(codec)
    }
}

impl Mp4Writer {
    /// Cria o arquivo com as trilhas pedidas (pelo menos uma).
    pub fn create(path: &Path, video: Option<VideoTrack>, audio: Option<AudioTrack>) -> Result<Self, String> {
        if video.is_none() && audio.is_none() {
            return Err("gravação: nenhuma trilha".into());
        }
        // O muxer escreve e volta para escrever o índice: o arquivo aberto para ler e escrever.
        let file = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(true).open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        // SAFETY: o descritor vale enquanto o `File` (guardado no writer) existir.
        let muxer = unsafe { sys::AMediaMuxer_new(file.as_raw_fd(), sys::OutputFormat::AMEDIAMUXER_OUTPUT_FORMAT_MPEG_4) };
        if muxer.is_null() {
            return Err("gravação: AMediaMuxer".into());
        }
        let mut me = Self { video: None, audio: None, muxer, _file: file, started: false, orientation: 0, pending: Vec::new(), last_video: None, audio_frames: 0, nv12: Vec::new() };
        if let Some(v) = video {
            let (width, height) = even_size(v.width, v.height);
            let v = VideoTrack { width, height, fps: v.fps.clamp(1, 240) };
            // A primeira arrumação de cor que o codificador aceitar.
            let mut last_error = String::new();
            for color in ENCODER_COLORS {
                let opened = Encoder::open("video/avc", |format| {
                    // SAFETY: o formato vale durante o `setup`.
                    unsafe {
                        sys::AMediaFormat_setInt32(format, key("width").as_ptr(), width as i32);
                        sys::AMediaFormat_setInt32(format, key("height").as_ptr(), height as i32);
                        sys::AMediaFormat_setInt32(format, key("color-format").as_ptr(), color);
                        sys::AMediaFormat_setInt32(format, key("bitrate").as_ptr(), video_bitrate(width, height, v.fps) as i32);
                        sys::AMediaFormat_setInt32(format, key("frame-rate").as_ptr(), v.fps as i32);
                        // Um quadro-chave por segundo (cortar e avançar no player).
                        sys::AMediaFormat_setInt32(format, key("i-frame-interval").as_ptr(), 1);
                    }
                });
                match opened {
                    Ok(encoder) => {
                        let (mut stride, mut slice) = (width as usize, height as usize);
                        let mut layout = EncoderLayout::of_color(color).unwrap_or(EncoderLayout::Nv12);
                        let format = input_format(encoder.codec);
                        if !format.is_null() {
                            stride = get_i32(format, "stride").filter(|&s| s as usize >= stride).map_or(stride, |s| s as usize);
                            slice = get_i32(format, "slice-height").filter(|&s| s as usize >= slice).map_or(slice, |s| s as usize);
                            if let Some(l) = get_i32(format, "color-format").and_then(EncoderLayout::of_color) {
                                layout = l;
                            }
                            // SAFETY: o formato devolvido é nosso.
                            unsafe { sys::AMediaFormat_delete(format) };
                        }
                        crate::android_camera::log(&format!("gravação: H.264 {width}x{height}, color-format {color:#x}, {layout:?}, stride {stride}, slice {slice}"));
                        me.video = Some((encoder, v, layout, stride, slice));
                        break;
                    }
                    Err(e) => last_error = e,
                }
            }
            if me.video.is_none() {
                return Err(last_error);
            }
        }
        if let Some(a) = audio {
            let channels = a.channels.clamp(1, 2);
            let a = AudioTrack { rate: if a.rate == 44_100 { 44_100 } else { 48_000 }, channels };
            let encoder = Encoder::open("audio/mp4a-latm", |format| {
                // SAFETY: o formato vale durante o `setup`.
                unsafe {
                    sys::AMediaFormat_setInt32(format, key("sample-rate").as_ptr(), a.rate as i32);
                    sys::AMediaFormat_setInt32(format, key("channel-count").as_ptr(), i32::from(channels));
                    // 128 kbps em estéreo, 96 em mono (os do Windows).
                    sys::AMediaFormat_setInt32(format, key("bitrate").as_ptr(), if channels == 2 { 128_000 } else { 96_000 });
                    // AAC-LC (`MediaCodecInfo.CodecProfileLevel.AACObjectLC`).
                    sys::AMediaFormat_setInt32(format, key("aac-profile").as_ptr(), 2);
                    sys::AMediaFormat_setInt32(format, key("max-input-size").as_ptr(), 16_384);
                }
            })?;
            me.audio = Some((encoder, a));
        }
        Ok(me)
    }

    /// O tamanho da trilha de vídeo (par).
    pub fn video_size(&self) -> Option<(u32, u32)> {
        self.video.as_ref().map(|(_, v, ..)| (v.width, v.height))
    }

    /// O giro do vídeo (graus no sentido do relógio; 0, 90, 180 ou 270), gravado no MP4 para o
    /// player girar: a câmera entrega os quadros como o sensor vê. Vale até o primeiro quadro
    /// sair do codificador; `false` depois.
    pub fn set_orientation(&mut self, degrees: i32) -> bool {
        if self.started {
            return false;
        }
        self.orientation = orientation_hint(degrees);
        true
    }

    /// Escreve um quadro RGBA (ou BGRA) do tamanho da trilha ou maior (o excesso é cortado), no
    /// tempo `time` (segundos desde o começo).
    pub fn write_video(&mut self, pixels: &[u8], width: u32, height: u32, bgra: bool, time: f64) -> Result<(), String> {
        let Some((_, track, ..)) = &self.video else { return Err("gravação: sem trilha de vídeo".into()) };
        let (w, h) = (track.width as usize, track.height as usize);
        if width < track.width || height < track.height || pixels.len() < width as usize * height as usize * 4 {
            return Err("gravação: quadro menor que o vídeo".into());
        }
        let mut nv12 = std::mem::take(&mut self.nv12);
        rgba_to_nv12(pixels, width as usize * 4, w, h, bgra, &mut nv12);
        let (luma, chroma) = nv12.split_at(w * h);
        let planes = (Plane { data: luma, row: w, pixel: 1 }, Plane { data: chroma, row: w, pixel: 2 }, Plane { data: chroma.get(1..).unwrap_or_default(), row: w, pixel: 2 });
        let result = self.encode_video(planes, time);
        self.nv12 = nv12;
        result
    }

    /// Escreve um quadro YUV 4:2:0 cru da câmera, do tamanho da trilha ou maior, sem converter
    /// nem girar (o giro vai pelo [`set_orientation`](Self::set_orientation)).
    pub fn write_yuv(&mut self, frame: &YuvFrame, time: f64) -> Result<(), String> {
        let Some((_, track, ..)) = &self.video else { return Err("gravação: sem trilha de vídeo".into()) };
        if frame.width < track.width as usize || frame.height < track.height as usize {
            return Err("gravação: quadro menor que o vídeo".into());
        }
        self.encode_video(frame.planes(), time)
    }

    fn encode_video(&mut self, (y, u, v): (Plane<'_>, Plane<'_>, Plane<'_>), time: f64) -> Result<(), String> {
        self.drain(false)?;
        let Some((encoder, track, layout, stride, slice)) = &mut self.video else { return Ok(()) };
        let (w, h, layout, stride, slice) = (track.width as usize, track.height as usize, *layout, *stride, *slice);
        // Sem buffer livre (o codificador atrasado): o quadro fica de fora, e a gravação segue.
        let Some((idx, buf)) = encoder.input(INPUT_WAIT_US) else { return Ok(()) };
        if !fill_yuv420(buf, layout, stride, slice, w, h, y, u, v) {
            let capacity = buf.len();
            let _ = encoder.queue(idx, 0, 0, 0);
            return Err(format!("gravação: o buffer do codificador tem {capacity} bytes, menos que um quadro {w}x{h}"));
        }
        let len = layout.frame_len(stride, slice).min(buf.len());
        let pts = next_pts(self.last_video, time);
        encoder.queue(idx, len, pts, 0)?;
        self.last_video = Some(pts);
        self.drain(false)
    }

    /// Escreve um bloco de som (PCM de 16 bits intercalado, na taxa e nos canais da trilha),
    /// logo depois do anterior.
    pub fn write_audio(&mut self, samples: &[i16]) -> Result<(), String> {
        let Some((_, track)) = &self.audio else { return Err("gravação: sem trilha de som".into()) };
        let (rate, channels) = (track.rate, track.channels as usize);
        let frames = samples.len() / channels;
        let bytes: Vec<u8> = samples[..frames * channels].iter().flat_map(|s| s.to_le_bytes()).collect();
        let frame_bytes = channels * 2;
        let mut at = 0;
        let mut tries = 0;
        while at < bytes.len() {
            self.drain(false)?;
            let Some((encoder, _)) = &mut self.audio else { break };
            let Some((idx, buf)) = encoder.input(INPUT_WAIT_US) else {
                // O som não pode ficar de fora (o tempo dele é a contagem): espera até ~1 s.
                tries += 1;
                if tries > 100 {
                    return Err("gravação: o codificador de som parou".into());
                }
                continue;
            };
            let n = ((bytes.len() - at).min(buf.len()) / frame_bytes) * frame_bytes;
            buf[..n].copy_from_slice(&bytes[at..at + n]);
            encoder.queue(idx, n, audio_pts(self.audio_frames, rate), 0)?;
            self.audio_frames += (n / frame_bytes) as u64;
            at += n;
            if n == 0 {
                return Err("gravação: buffer de som vazio".into());
            }
        }
        self.drain(false)
    }

    /// O tempo do som já escrito (segundos).
    pub fn audio_time(&self) -> f64 {
        self.audio.as_ref().map_or(0.0, |(_, a)| self.audio_frames as f64 / f64::from(a.rate))
    }

    /// Leva para o arquivo o que os codificadores já terminaram. `to_end`: espera cada um
    /// mandar o fim (o `finish`).
    fn drain(&mut self, to_end: bool) -> Result<(), String> {
        let started = std::time::Instant::now();
        loop {
            let mut idle = true;
            for video in [true, false] {
                let encoder = if video { self.video.as_mut().map(|v| &mut v.0) } else { self.audio.as_mut().map(|a| &mut a.0) };
                let Some(encoder) = encoder else { continue };
                if encoder.eos_seen {
                    continue;
                }
                let mut info = sys::AMediaCodecBufferInfo { offset: 0, size: 0, presentationTimeUs: 0, flags: 0 };
                // SAFETY: codec válido; o buffer de saída vale até o release.
                let idx = unsafe { sys::AMediaCodec_dequeueOutputBuffer(encoder.codec, &mut info, if to_end { 5_000 } else { 0 }) };
                if idx >= 0 {
                    idle = false;
                    let mut size = 0usize;
                    // SAFETY: lemos só a parte válida do buffer e devolvemos ao codec em seguida.
                    let data = unsafe {
                        let buf = sys::AMediaCodec_getOutputBuffer(encoder.codec, idx as usize, &mut size);
                        let start = (info.offset.max(0) as usize).min(size);
                        let end = (start + info.size.max(0) as usize).min(size);
                        let data = if buf.is_null() || info.flags & sys::AMEDIACODEC_BUFFER_FLAG_CODEC_CONFIG != 0 { Vec::new() } else { std::slice::from_raw_parts(buf.add(start), end - start).to_vec() };
                        sys::AMediaCodec_releaseOutputBuffer(encoder.codec, idx as usize, false);
                        data
                    };
                    if info.flags & sys::AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM != 0 {
                        encoder.eos_seen = true;
                    }
                    if !data.is_empty() {
                        // O muxer lê a partir do começo do que copiamos.
                        info.offset = 0;
                        info.size = data.len() as i32;
                        info.flags &= !sys::AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM;
                        self.pending.push(Pending { video, data, info });
                    }
                } else if idx as i32 == sys::AMEDIACODEC_INFO_OUTPUT_FORMAT_CHANGED {
                    idle = false;
                    if self.started {
                        return Err("gravação: o formato do codificador mudou no meio".into());
                    }
                    // SAFETY: o formato devolvido é nosso; o muxer copia o que precisa.
                    unsafe {
                        let format = sys::AMediaCodec_getOutputFormat(encoder.codec);
                        let track = sys::AMediaMuxer_addTrack(self.muxer, format);
                        sys::AMediaFormat_delete(format);
                        if track < 0 {
                            return Err("gravação: o MP4 recusou a trilha".into());
                        }
                        encoder.track = Some(track as usize);
                    }
                } else if idx as i32 == sys::AMEDIACODEC_INFO_OUTPUT_BUFFERS_CHANGED {
                    idle = false;
                }
            }
            self.start_and_flush()?;
            let done = [self.video.as_ref().map(|v| &v.0), self.audio.as_ref().map(|a| &a.0)].into_iter().flatten().all(|e| e.eos_seen);
            if !to_end && idle {
                return Ok(());
            }
            if to_end && (done || started.elapsed() > std::time::Duration::from_secs(5)) {
                return Ok(());
            }
        }
    }

    /// Começa o MP4 quando todas as trilhas têm formato e escreve o que estava esperando.
    fn start_and_flush(&mut self) -> Result<(), String> {
        if !self.started {
            let ready = [self.video.as_ref().map(|v| &v.0), self.audio.as_ref().map(|a| &a.0)].into_iter().flatten().all(|e| e.track.is_some());
            if !ready {
                return Ok(());
            }
            // SAFETY: muxer válido, com as trilhas já acrescentadas.
            unsafe {
                sys::AMediaMuxer_setOrientationHint(self.muxer, self.orientation);
                if sys::AMediaMuxer_start(self.muxer).0 != 0 {
                    return Err("gravação: o MP4 não começou".into());
                }
            }
            self.started = true;
        }
        for p in std::mem::take(&mut self.pending) {
            let track = if p.video { self.video.as_ref().and_then(|v| v.0.track) } else { self.audio.as_ref().and_then(|a| a.0.track) };
            let Some(track) = track else { continue };
            // SAFETY: os bytes e a informação da amostra valem durante a chamada.
            let status = unsafe { sys::AMediaMuxer_writeSampleData(self.muxer, track, p.data.as_ptr(), &p.info) };
            if status.0 != 0 {
                return Err(format!("gravação: o MP4 recusou a amostra ({})", status.0));
            }
        }
        Ok(())
    }

    /// Fecha o arquivo: o fim vai para os codificadores, o que falta sai, e o muxer escreve o
    /// índice do MP4.
    pub fn finish(mut self) -> Result<(), String> {
        // Uma trilha de som sem nenhum som não teria formato, e o MP4 não começaria: um instante
        // de silêncio.
        if let Some((encoder, a)) = &self.audio
            && encoder.track.is_none()
            && self.audio_frames == 0
        {
            let silence = vec![0i16; 1_024 * a.channels as usize];
            self.write_audio(&silence)?;
        }
        let video_end = self.last_video.map_or(0, |t| t + 1);
        let audio_end = self.audio.as_ref().map_or(0, |(_, a)| audio_pts(self.audio_frames, a.rate));
        let started = std::time::Instant::now();
        loop {
            let video_sent = self.video.as_mut().is_none_or(|v| v.0.send_eos(video_end));
            let audio_sent = self.audio.as_mut().is_none_or(|a| a.0.send_eos(audio_end));
            if video_sent && audio_sent {
                break;
            }
            self.drain(false)?;
            if started.elapsed() > std::time::Duration::from_secs(3) {
                break;
            }
        }
        self.drain(true)?;
        if !self.started {
            return Err(aylis_core::messages::t("a gravação terminou sem nenhum quadro"));
        }
        self.started = false;
        // SAFETY: o muxer começou e é parado uma vez (o `Drop` só libera).
        let status = unsafe { sys::AMediaMuxer_stop(self.muxer) };
        if status.0 != 0 {
            return Err(format!("gravação: o MP4 não fechou ({})", status.0));
        }
        Ok(())
    }
}

impl Drop for Mp4Writer {
    fn drop(&mut self) {
        // Os codificadores primeiro (o `Drop` de cada um), depois o muxer.
        self.video = None;
        self.audio = None;
        // SAFETY: o muxer é nosso; parado aqui só se ficou aberto (gravação largada).
        unsafe {
            if self.started {
                sys::AMediaMuxer_stop(self.muxer);
            }
            sys::AMediaMuxer_delete(self.muxer);
        }
    }
}
