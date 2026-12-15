//! [`Mp4Writer`]: grava um MP4 (H.264 + AAC) ou um M4A (só AAC) aos poucos, quadro a quadro e
//! bloco a bloco, pelos codificadores do sistema (o `IMFSinkWriter` do Media Foundation no
//! Windows, na placa de vídeo quando ela tem; o `MediaCodec` e o `MediaMuxer` do NDK no Android).
//! Nas outras plataformas, `create` devolve erro.

#[cfg(not(target_os = "android"))]
use std::path::Path;

/// A trilha de vídeo: o tamanho (par: o H.264 corta a última linha ou coluna ímpar) e os
/// quadros por segundo nominais (o tempo de cada quadro vem de quem grava).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoTrack {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
}

/// A trilha de som: PCM de 16 bits intercalado na entrada, AAC no arquivo (44,1 ou 48 kHz).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioTrack {
    pub rate: u32,
    pub channels: u16,
}

/// O tamanho que o H.264 aceita: par, no mínimo 2.
#[cfg_attr(not(any(windows, target_os = "android")), allow(dead_code))]
pub(crate) fn even_size(width: u32, height: u32) -> (u32, u32) {
    ((width & !1).max(2), (height & !1).max(2))
}

/// Os bits por segundo do H.264: ~0,15 bit por pixel por quadro, nítido sem pesar (1080p30 ≈
/// 9 Mbps).
#[cfg_attr(not(any(windows, target_os = "android")), allow(dead_code))]
pub(crate) fn video_bitrate(width: u32, height: u32, fps: u32) -> u32 {
    (f64::from(width) * f64::from(height) * f64::from(fps) * 0.15).clamp(500_000.0, 40_000_000.0) as u32
}

/// O `color-format` do MediaCodec, na ordem em que o codificador é configurado até aceitar um:
/// `COLOR_FormatYUV420SemiPlanar` (21, NV12: o que quase todo codificador de hardware aceita),
/// `COLOR_FormatYUV420Planar` (19, I420) e o flexível (0x7F420888, que o Codec2 recebe em I420
/// num buffer de bytes).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) const ENCODER_COLORS: [i32; 3] = [21, 19, 0x7F42_0888];

/// Como o codificador quer o YUV 4:2:0 no buffer de entrada.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EncoderLayout {
    /// O Y, depois U e V intercalados, com o passo de linha do Y.
    Nv12,
    /// O Y, depois o U inteiro e o V inteiro, com metade do passo de linha.
    I420,
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
impl EncoderLayout {
    /// A arrumação de um `color-format` do MediaCodec (`None`: nenhuma que o Aylis escreva).
    pub(crate) fn of_color(color: i32) -> Option<Self> {
        match color {
            21 | 39 | 0x7FA3_0C00 => Some(Self::Nv12),
            19 | 20 | 0x7F42_0888 => Some(Self::I420),
            _ => None,
        }
    }

    /// Onde começam o U e o V e o passo de linha deles, com `stride` bytes por linha de Y e
    /// `slice` linhas até o fim do plano Y.
    fn chroma(self, stride: usize, slice: usize) -> (usize, usize, usize) {
        let base = stride * slice;
        match self {
            Self::Nv12 => (base, base + 1, stride),
            Self::I420 => (base, base + (stride / 2) * (slice / 2), stride / 2),
        }
    }

    /// Os bytes de um quadro inteiro (o que vai para o codificador).
    pub(crate) fn frame_len(self, stride: usize, slice: usize) -> usize {
        stride * slice + 2 * (stride / 2) * (slice / 2)
    }

    /// Os bytes que [`fill_yuv420`] escreve num quadro de `height` linhas (o buffer precisa ter).
    pub(crate) fn needed(self, stride: usize, slice: usize, width: usize, height: usize) -> usize {
        let (u, v, row) = self.chroma(stride, slice);
        let last = (height / 2).saturating_sub(1) * row;
        match self {
            Self::Nv12 => v + last + width.saturating_sub(1),
            Self::I420 => u.max(v) + last + width / 2,
        }
        .max(stride * height)
    }
}

/// Copia um quadro YUV 4:2:0 (os planos da câmera, com os passos dela) para o buffer de entrada
/// do codificador, na arrumação dele (`stride` bytes por linha, `slice` linhas no plano Y). Só
/// copia: sem girar (o giro vai no MP4) nem converter as cores. `width` e `height` pares. `false`
/// se `out` não tem o tamanho de [`EncoderLayout::needed`].
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn fill_yuv420(out: &mut [u8], layout: EncoderLayout, stride: usize, slice: usize, width: usize, height: usize, y: crate::camera::Plane<'_>, u: crate::camera::Plane<'_>, v: crate::camera::Plane<'_>) -> bool {
    if stride < width || slice < height || out.len() < layout.needed(stride, slice, width, height) {
        return false;
    }
    for row in 0..height {
        let to = &mut out[row * stride..row * stride + width];
        match y.data.get(row * y.row..row * y.row + width) {
            Some(from) => to.copy_from_slice(from),
            None => to.fill(16),
        }
    }
    let (u_at, v_at, chroma_row) = layout.chroma(stride, slice);
    let step = if layout == EncoderLayout::Nv12 { 2 } else { 1 };
    for row in 0..height / 2 {
        for col in 0..width / 2 {
            let cu = u.data.get(row * u.row + col * u.pixel).copied().unwrap_or(128);
            let cv = v.data.get(row * v.row + col * v.pixel).copied().unwrap_or(128);
            out[u_at + row * chroma_row + col * step] = cu;
            out[v_at + row * chroma_row + col * step] = cv;
        }
    }
    true
}

/// O giro gravado no MP4 (`AMediaMuxer_setOrientationHint`): o do quadro arredondado para 0, 90,
/// 180 ou 270 (o único que o MP4 aceita).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn orientation_hint(degrees: i32) -> i32 {
    ((degrees.rem_euclid(360) + 45) / 90 * 90) % 360
}

/// O tempo do quadro em microssegundos, sempre depois do anterior (o MP4 recusa dois quadros no
/// mesmo tempo ou voltando).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn next_pts(last: Option<u64>, seconds: f64) -> u64 {
    let pts = (seconds.max(0.0) * 1_000_000.0).round() as u64;
    match last {
        Some(last) if pts <= last => last + 1,
        _ => pts,
    }
}

/// O tempo do som em microssegundos, pelos quadros já escritos (o relógio do som é ele mesmo).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn audio_pts(frames: u64, rate: u32) -> u64 {
    frames * 1_000_000 / u64::from(rate.max(1))
}

/// RGBA (ou BGRA) em NV12 (o Y inteiro, depois U e V intercalados a cada 2x2), BT.601 de
/// faixa limitada. `width` e `height` pares; `stride` em bytes.
#[cfg_attr(not(any(windows, target_os = "android")), allow(dead_code))]
pub(crate) fn rgba_to_nv12(pixels: &[u8], stride: usize, width: usize, height: usize, bgra: bool, out: &mut Vec<u8>) {
    out.clear();
    out.resize(width * height * 3 / 2, 0);
    let (r_at, b_at) = if bgra { (2, 0) } else { (0, 2) };
    let (luma, chroma) = out.split_at_mut(width * height);
    for y in 0..height {
        let row = &pixels[y * stride..];
        for x in 0..width {
            let p = &row[x * 4..x * 4 + 4];
            let (r, g, b) = (i32::from(p[r_at]), i32::from(p[1]), i32::from(p[b_at]));
            luma[y * width + x] = (((66 * r + 129 * g + 25 * b + 128) >> 8) + 16).clamp(0, 255) as u8;
        }
    }
    for y in (0..height).step_by(2) {
        for x in (0..width).step_by(2) {
            let (mut r, mut g, mut b) = (0i32, 0i32, 0i32);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let p = &pixels[(y + dy) * stride + (x + dx) * 4..];
                r += i32::from(p[r_at]);
                g += i32::from(p[1]);
                b += i32::from(p[b_at]);
            }
            let (r, g, b) = (r / 4, g / 4, b / 4);
            let at = (y / 2) * width + x;
            chroma[at] = (((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128).clamp(0, 255) as u8;
            chroma[at + 1] = (((112 * r - 94 * g - 18 * b + 128) >> 8) + 128).clamp(0, 255) as u8;
        }
    }
}

#[cfg(windows)]
pub use windows_impl::Mp4Writer;

#[cfg(windows)]
mod windows_impl {
    use super::*;
    use windows::Win32::Media::MediaFoundation::*;
    use windows::core::HSTRING;

    /// Grava um MP4/M4A aos poucos. [`finish`](Self::finish) fecha o arquivo; solto sem ele, o
    /// arquivo fica incompleto.
    pub struct Mp4Writer {
        writer: IMFSinkWriter,
        video: Option<(u32, VideoTrack)>,
        audio: Option<(u32, AudioTrack)>,
        /// Quadros de som já escritos (o tempo do próximo bloco).
        audio_frames: u64,
        nv12: Vec<u8>,
    }

    fn err(e: windows::core::Error) -> String {
        format!("gravação: {e}")
    }

    impl Mp4Writer {
        /// Cria o arquivo com as trilhas pedidas (pelo menos uma).
        pub fn create(path: &Path, video: Option<VideoTrack>, audio: Option<AudioTrack>) -> Result<Self, String> {
            if video.is_none() && audio.is_none() {
                return Err("gravação: nenhuma trilha".into());
            }
            crate::mf::init();
            // SAFETY: chamadas do Media Foundation na ordem documentada do Sink Writer (tipos de
            // saída, AddStream, tipos de entrada, BeginWriting); os objetos COM são contados.
            unsafe {
                let mut attributes = None;
                MFCreateAttributes(&mut attributes, 2).map_err(err)?;
                let attributes = attributes.ok_or("gravação: sem atributos")?;
                attributes.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1).map_err(err)?;
                // A extensão `.m4a` também vira MPEG-4.
                attributes.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4).map_err(err)?;
                let writer = MFCreateSinkWriterFromURL(&HSTRING::from(path.as_os_str()), None, &attributes).map_err(err)?;
                let video = match video {
                    Some(v) => {
                        let (width, height) = even_size(v.width, v.height);
                        let v = VideoTrack { width, height, fps: v.fps.clamp(1, 240) };
                        let size = (u64::from(width) << 32) | u64::from(height);
                        let rate = (u64::from(v.fps) << 32) | 1;
                        let out = MFCreateMediaType().map_err(err)?;
                        out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(err)?;
                        out.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264).map_err(err)?;
                        let bitrate = video_bitrate(width, height, v.fps);
                        out.SetUINT32(&MF_MT_AVG_BITRATE, bitrate).map_err(err)?;
                        out.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).map_err(err)?;
                        out.SetUINT64(&MF_MT_FRAME_SIZE, size).map_err(err)?;
                        out.SetUINT64(&MF_MT_FRAME_RATE, rate).map_err(err)?;
                        out.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1).map_err(err)?;
                        let stream = writer.AddStream(&out).map_err(err)?;
                        let input = MFCreateMediaType().map_err(err)?;
                        input.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(err)?;
                        input.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12).map_err(err)?;
                        input.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).map_err(err)?;
                        input.SetUINT64(&MF_MT_FRAME_SIZE, size).map_err(err)?;
                        input.SetUINT64(&MF_MT_FRAME_RATE, rate).map_err(err)?;
                        input.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1).map_err(err)?;
                        writer.SetInputMediaType(stream, &input, None).map_err(err)?;
                        Some((stream, v))
                    }
                    None => None,
                };
                let audio = match audio {
                    Some(a) => {
                        let channels = a.channels.clamp(1, 2);
                        let a = AudioTrack { rate: if a.rate == 44_100 { 44_100 } else { 48_000 }, channels };
                        let out = MFCreateMediaType().map_err(err)?;
                        out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(err)?;
                        out.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC).map_err(err)?;
                        out.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16).map_err(err)?;
                        out.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, a.rate).map_err(err)?;
                        out.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, u32::from(channels)).map_err(err)?;
                        // 128 kbps em estéreo, 96 em mono (os valores que o codificador aceita).
                        out.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, if channels == 2 { 16_000 } else { 12_000 }).map_err(err)?;
                        let stream = writer.AddStream(&out).map_err(err)?;
                        let input = MFCreateMediaType().map_err(err)?;
                        input.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(err)?;
                        input.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM).map_err(err)?;
                        input.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16).map_err(err)?;
                        input.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, a.rate).map_err(err)?;
                        input.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, u32::from(channels)).map_err(err)?;
                        input.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, u32::from(channels) * 2).map_err(err)?;
                        input.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, a.rate * u32::from(channels) * 2).map_err(err)?;
                        writer.SetInputMediaType(stream, &input, None).map_err(err)?;
                        Some((stream, a))
                    }
                    None => None,
                };
                writer.BeginWriting().map_err(err)?;
                Ok(Self { writer, video, audio, audio_frames: 0, nv12: Vec::new() })
            }
        }

        /// O tamanho da trilha de vídeo (par).
        pub fn video_size(&self) -> Option<(u32, u32)> {
            self.video.map(|(_, v)| (v.width, v.height))
        }

        fn write(&self, stream: u32, bytes: &[u8], time: f64, duration: f64) -> Result<(), String> {
            // SAFETY: o buffer é travado, recebe `bytes.len()` bytes (o tamanho com que foi
            // criado) e é destravado antes de ir para a amostra.
            unsafe {
                let buffer = MFCreateMemoryBuffer(bytes.len() as u32).map_err(err)?;
                let mut data = std::ptr::null_mut();
                buffer.Lock(&mut data, None, None).map_err(err)?;
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), data, bytes.len());
                buffer.Unlock().map_err(err)?;
                buffer.SetCurrentLength(bytes.len() as u32).map_err(err)?;
                let sample = MFCreateSample().map_err(err)?;
                sample.AddBuffer(&buffer).map_err(err)?;
                sample.SetSampleTime((time.max(0.0) * 10_000_000.0) as i64).map_err(err)?;
                sample.SetSampleDuration((duration.max(0.0) * 10_000_000.0) as i64).map_err(err)?;
                self.writer.WriteSample(stream, &sample).map_err(err)
            }
        }

        /// Escreve um quadro RGBA (ou BGRA) do tamanho da trilha ou maior (o excesso é cortado),
        /// no tempo `time` (segundos desde o começo).
        pub fn write_video(&mut self, pixels: &[u8], width: u32, height: u32, bgra: bool, time: f64) -> Result<(), String> {
            let Some((stream, track)) = self.video else { return Err("gravação: sem trilha de vídeo".into()) };
            if width < track.width || height < track.height || pixels.len() < width as usize * height as usize * 4 {
                return Err("gravação: quadro menor que o vídeo".into());
            }
            let mut nv12 = std::mem::take(&mut self.nv12);
            rgba_to_nv12(pixels, width as usize * 4, track.width as usize, track.height as usize, bgra, &mut nv12);
            let result = self.write(stream, &nv12, time, 1.0 / f64::from(track.fps));
            self.nv12 = nv12;
            result
        }

        /// Escreve um quadro YUV 4:2:0 cru, do tamanho da trilha (a câmera do Android; aqui, para a
        /// mesma API em todas as plataformas).
        pub fn write_yuv(&mut self, frame: &crate::camera::YuvFrame, time: f64) -> Result<(), String> {
            let Some((stream, track)) = self.video else { return Err("gravação: sem trilha de vídeo".into()) };
            let (w, h) = (track.width as usize, track.height as usize);
            let mut nv12 = std::mem::take(&mut self.nv12);
            nv12.resize(EncoderLayout::Nv12.frame_len(w, h), 0);
            let (y, u, v) = frame.planes();
            let filled = fill_yuv420(&mut nv12, EncoderLayout::Nv12, w, h, w, h, y, u, v);
            let result = if filled { self.write(stream, &nv12, time, 1.0 / f64::from(track.fps)) } else { Err("gravação: quadro menor que o vídeo".into()) };
            self.nv12 = nv12;
            result
        }

        /// O giro do vídeo: aqui os quadros já chegam de pé (veja o do Android). `false`.
        pub fn set_orientation(&mut self, degrees: i32) -> bool {
            let _ = degrees;
            false
        }

        /// Escreve um bloco de som (PCM de 16 bits intercalado, na taxa e nos canais da trilha),
        /// logo depois do anterior.
        pub fn write_audio(&mut self, samples: &[i16]) -> Result<(), String> {
            let Some((stream, track)) = self.audio else { return Err("gravação: sem trilha de som".into()) };
            let frames = samples.len() / track.channels as usize;
            if frames == 0 {
                return Ok(());
            }
            let rate = f64::from(track.rate);
            let bytes: Vec<u8> = samples[..frames * track.channels as usize].iter().flat_map(|s| s.to_le_bytes()).collect();
            // Em pedaços de até 1 s (um M4A longo de uma vez é um buffer enorme).
            let step = track.rate as usize * track.channels as usize * 2;
            for chunk in bytes.chunks(step) {
                let n = chunk.len() / (track.channels as usize * 2);
                self.write(stream, chunk, self.audio_frames as f64 / rate, n as f64 / rate)?;
                self.audio_frames += n as u64;
            }
            Ok(())
        }

        /// O tempo do som já escrito (segundos).
        pub fn audio_time(&self) -> f64 {
            self.audio.map_or(0.0, |(_, a)| self.audio_frames as f64 / f64::from(a.rate))
        }

        /// Fecha o arquivo (escreve o índice do MP4).
        pub fn finish(self) -> Result<(), String> {
            // SAFETY: o Finalize é a última chamada no Sink Writer.
            unsafe { self.writer.Finalize().map_err(err) }
        }
    }
}

#[cfg(target_os = "android")]
pub use crate::mp4_android::Mp4Writer;

/// Fora do Windows e do Android: o tipo existe e não abre (a gravação degrada com o erro).
#[cfg(not(any(windows, target_os = "android")))]
pub struct Mp4Writer;

#[cfg(not(any(windows, target_os = "android")))]
impl Mp4Writer {
    pub fn create(path: &Path, _: Option<VideoTrack>, _: Option<AudioTrack>) -> Result<Self, String> {
        Err(format!("{}: {}", path.display(), aylis_core::messages::t("gravar MP4 ainda não existe nesta plataforma")))
    }
    pub fn video_size(&self) -> Option<(u32, u32)> {
        None
    }
    pub fn write_video(&mut self, _: &[u8], _: u32, _: u32, _: bool, _: f64) -> Result<(), String> {
        Err("gravação: indisponível".into())
    }
    pub fn write_yuv(&mut self, _: &crate::camera::YuvFrame, _: f64) -> Result<(), String> {
        Err("gravação: indisponível".into())
    }
    pub fn set_orientation(&mut self, _: i32) -> bool {
        false
    }
    pub fn write_audio(&mut self, _: &[i16]) -> Result<(), String> {
        Err("gravação: indisponível".into())
    }
    pub fn audio_time(&self) -> f64 {
        0.0
    }
    pub fn finish(self) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn nv12_of_white_and_black() {
        let mut out = Vec::new();
        let white = vec![255u8; 4 * 4 * 4];
        super::rgba_to_nv12(&white, 16, 4, 4, false, &mut out);
        assert_eq!(out.len(), 24);
        assert!(out[..16].iter().all(|&y| y == 235), "{:?}", &out[..16]);
        assert!(out[16..].iter().all(|&c| (127..=129).contains(&c)));
        let black = vec![0u8; 4 * 4 * 4];
        super::rgba_to_nv12(&black, 16, 4, 4, true, &mut out);
        assert!(out[..16].iter().all(|&y| y == 16));
        assert_eq!(super::even_size(641, 481), (640, 480));
    }

    /// Um quadro 4x4 com Y, U e V diferentes em cada ponto.
    fn sample_frame(chroma_pixel: usize) -> crate::camera::YuvFrame {
        let y: Vec<u8> = (0..16).collect();
        // U = 100 + i e V = 200 + i para os 2x2 pontos de cor; intercalados (passo 2) como a
        // câmera do Android entrega (NV21: o V num buffer, o U no seguinte).
        let (u, v) = if chroma_pixel == 2 { (vec![100, 200, 101, 201, 102, 202, 103, 203], vec![200, 100, 201, 101, 202, 102, 203, 103]) } else { (vec![100, 101, 102, 103], vec![200, 201, 202, 203]) };
        crate::camera::YuvFrame { y, u, v, rows: (4, 2 * chroma_pixel, 2 * chroma_pixel), pixels: (chroma_pixel, chroma_pixel), width: 4, height: 4, degrees: 90 }
    }

    /// A cópia para o codificador: as linhas no passo dele, U e V no lugar de cada arrumação,
    /// venham os planos da câmera separados ou intercalados.
    #[test]
    fn the_camera_planes_go_to_the_encoder_layout() {
        use super::{EncoderLayout, fill_yuv420};
        for chroma_pixel in [1, 2] {
            let frame = sample_frame(chroma_pixel);
            let (y, u, v) = frame.planes();
            // Passo 8 e 6 linhas no plano Y (o codificador alinha).
            let (stride, slice) = (8, 6);
            let mut nv12 = vec![0u8; EncoderLayout::Nv12.frame_len(stride, slice)];
            assert!(fill_yuv420(&mut nv12, EncoderLayout::Nv12, stride, slice, 4, 4, y, u, v));
            assert_eq!(&nv12[8..12], &[4, 5, 6, 7], "a 2ª linha de Y no passo 8");
            assert_eq!(&nv12[48..52], &[100, 200, 101, 201], "U e V intercalados depois de 8x6");
            assert_eq!(&nv12[56..60], &[102, 202, 103, 203]);
            let mut i420 = vec![0u8; EncoderLayout::I420.frame_len(stride, slice)];
            assert!(fill_yuv420(&mut i420, EncoderLayout::I420, stride, slice, 4, 4, y, u, v));
            assert_eq!(&i420[48..50], &[100, 101], "o U com metade do passo");
            assert_eq!(&i420[52..54], &[102, 103]);
            // O V depois do U inteiro: 48 + 4 x 3.
            assert_eq!(&i420[60..62], &[200, 201]);
            assert_eq!(&i420[64..66], &[202, 203]);
            // Buffer curto: recusa em vez de escrever pela metade.
            assert!(!fill_yuv420(&mut vec![0u8; 40], EncoderLayout::Nv12, stride, slice, 4, 4, y, u, v));
        }
        assert_eq!(EncoderLayout::of_color(21), Some(EncoderLayout::Nv12));
        assert_eq!(EncoderLayout::of_color(0x7F42_0888), Some(EncoderLayout::I420));
        assert_eq!(EncoderLayout::of_color(0x7F00_0789), None, "a superfície não é buffer de bytes");
        assert!(super::ENCODER_COLORS.iter().all(|&c| EncoderLayout::of_color(c).is_some()));
    }

    /// O giro do MP4 e os tempos: só 0, 90, 180 ou 270; os quadros sempre andando para a frente;
    /// o som pelo que já foi escrito.
    #[test]
    fn orientation_and_timestamps() {
        use super::{audio_pts, next_pts, orientation_hint};
        assert_eq!([90, 270, -90, 360, 450, 0, 180, 100, 316].map(orientation_hint), [90, 270, 270, 0, 90, 0, 180, 90, 0]);
        assert_eq!(next_pts(None, 0.0), 0);
        assert_eq!(next_pts(Some(0), 0.0), 1, "o mesmo tempo anda um microssegundo");
        assert_eq!(next_pts(Some(500_000), 0.4), 500_001, "um tempo voltando não volta");
        assert_eq!(next_pts(Some(500_000), 0.5333334), 533_333);
        assert_eq!(next_pts(None, -1.0), 0);
        assert_eq!(audio_pts(48_000, 48_000), 1_000_000);
        assert_eq!(audio_pts(1_024, 44_100), 23_219);
        assert_eq!(super::video_bitrate(1920, 1080, 30), 9_331_200);
        assert_eq!(super::video_bitrate(160, 96, 10), 500_000);
    }
}
