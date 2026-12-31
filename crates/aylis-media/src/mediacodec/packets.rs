//! O decodificador de pacotes do Android: o `AMediaCodec` com os pacotes do app, com o hardware do
//! aparelho quando houver.

use std::collections::VecDeque;
use std::time::Duration;

use super::surface::{self, Surface};
use super::*;
use crate::h26x::{self, PacketVideoCodec};
use crate::packet_decoder::{PacketDecoder, PacketDecoderOptions, PacketDecoderTarget};
use crate::video::VideoDecode;
use crate::yuv::{Matrix, Plane, Yuv};

pub(crate) fn open(options: &PacketDecoderOptions) -> Result<Box<dyn PacketDecoder>, String> {
    // Direto na placa; o aparelho que não aceita fica com os quadros na memória.
    let open = |o: &PacketDecoderOptions| Codec::open(o, true).or_else(|_| Codec::open(o, false));
    // O de hardware atende poucos vídeos ao mesmo tempo (quatro, em alguns aparelhos): os outros vão
    // pelo de software.
    let codec = open(options).or_else(|e| if options.decode == VideoDecode::Cpu { Err(e) } else { open(&PacketDecoderOptions { decode: VideoDecode::Cpu, ..options.clone() }) });
    codec.map(|c| Box::new(c) as Box<dyn PacketDecoder>)
}

struct Codec {
    codec: *mut sys::AMediaCodec,
    video: PacketVideoCodec,
    size: (u32, u32),
    layout: Layout,
    /// O que ainda não coube na entrada.
    held: VecDeque<(Vec<u8>, u64)>,
    finished: bool,
    /// O instante do primeiro pacote (o codec não aceita tempo negativo).
    origin: Option<f64>,
    pool: aylis_core::PixelPool,
    /// O destino na placa (`None`: os quadros saem na memória).
    surface: Option<Surface>,
    /// A placa do canvas que mostra os quadros (`None`: o app quer os pixels).
    gpu: Option<aylis_core::GpuDevice>,
    options: PacketDecoderOptions,
    /// O que entrou antes do primeiro quadro: se a placa recusar, o decodificador da memória
    /// recomeça daqui. `None`: já saiu um.
    replay: Option<Vec<(Vec<u8>, u64)>>,
}

/// Quantos quadros podem estar fora do decodificador: o da fila, o da tela, os que a placa ainda lê e
/// uma folga.
const PICTURES: usize = 6;

/// Quantos pacotes guardar para recomeçar (sem um quadro depois deles, não recomeça).
const REPLAY: usize = 60;

/// O adiantamento dos tempos no codec: um quadro B pode vir antes do primeiro pacote.
const LEAD: f64 = 10.0;

impl Codec {
    fn open(options: &PacketDecoderOptions, direct: bool) -> Result<Self, String> {
        let mime = match options.codec {
            PacketVideoCodec::H264 => c"video/avc",
            PacketVideoCodec::H265 => c"video/hevc",
            // O `other` não chega aqui (o `SystemPacketDecoder` recusa).
            PacketVideoCodec::Av1 | PacketVideoCodec::Other => c"video/av01",
        };
        let unsupported = || aylis_core::messages::tf("formato de vídeo não suportado pelo sistema ({0})", &[&mime.to_string_lossy()]);
        let surface = if direct { Some(Surface::new(options.width, options.height, PICTURES).ok_or_else(unsupported)?) } else { None };
        // SAFETY: chamadas do NDK com objetos criados aqui; o codec é solto no `Drop`, e o formato,
        // logo depois do uso.
        unsafe {
            let codec = create_decoder(mime, options.decode == VideoDecode::Cpu);
            if codec.is_null() {
                return Err(unsupported());
            }
            let me = Self {
                codec,
                video: options.codec,
                size: (options.width, options.height),
                layout: Layout::default(),
                held: VecDeque::new(),
                finished: false,
                origin: None,
                pool: aylis_core::PixelPool::default(),
                surface,
                gpu: None,
                options: options.clone(),
                replay: direct.then(Vec::new),
            };
            let format = sys::AMediaFormat_new();
            sys::AMediaFormat_setString(format, key("mime").as_ptr(), mime.as_ptr());
            let mut numbers = vec![("width", options.width as i32), ("height", options.height as i32), ("color-transfer-request", 3)];
            if !direct {
                numbers.push(("color-format", 0x7F42_0888));
            }
            if options.low_latency {
                numbers.push(("low-latency", 1));
            }
            for (name, value) in numbers {
                sys::AMediaFormat_setInt32(format, key(name).as_ptr(), value);
            }
            let window = me.surface.as_ref().map_or(std::ptr::null_mut(), Surface::window);
            let configured = sys::AMediaCodec_configure(codec, format, window, std::ptr::null_mut(), 0).0 == 0;
            sys::AMediaFormat_delete(format);
            if !configured || sys::AMediaCodec_start(codec).0 != 0 {
                return Err(unsupported());
            }
            Ok(me)
        }
    }

    /// Entrega ao codec o que couber na entrada.
    fn feed(&mut self) -> Result<(), String> {
        while !self.held.is_empty() || self.finished {
            // SAFETY: o índice e o buffer são do próprio codec, e só `size` bytes são escritos.
            unsafe {
                let index = sys::AMediaCodec_dequeueInputBuffer(self.codec, 0);
                if index < 0 {
                    return Ok(());
                }
                let index = index as usize;
                let Some((data, time)) = self.held.pop_front() else {
                    self.finished = false;
                    sys::AMediaCodec_queueInputBuffer(self.codec, index, 0, 0, 0, sys::AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM);
                    return Ok(());
                };
                let mut size = 0;
                let buffer = sys::AMediaCodec_getInputBuffer(self.codec, index, &mut size);
                let fits = !buffer.is_null() && size >= data.len();
                if fits {
                    std::ptr::copy_nonoverlapping(data.as_ptr(), buffer, data.len());
                }
                let queued = sys::AMediaCodec_queueInputBuffer(self.codec, index, 0, if fits { data.len() } else { 0 }, time, 0).0;
                if !fits || queued != 0 {
                    return Err(format!("MediaCodec: um pacote de {} bytes não entrou", data.len()));
                }
            }
        }
        Ok(())
    }

    /// A placa recusou antes do primeiro quadro: o decodificador da memória, com os mesmos pacotes.
    fn back_to_memory(&mut self, error: String) -> Result<(), String> {
        let Some(sent) = self.replay.take() else { return Err(error) };
        crate::android_camera::log(&format!("vídeo direto recusado, os quadros vão pela memória: {error}"));
        let mut other = Self::open(&self.options, false)?;
        other.held = sent.into();
        (other.origin, other.finished, other.gpu) = (self.origin, self.finished, self.gpu);
        *self = other;
        self.feed()
    }

    fn picture(&self, data: &[u8], time: f64) -> Option<Frame> {
        let l = self.layout;
        let (width, height) = l.visible();
        let (w, h) = (width as usize, height as usize);
        let (left, top, ..) = l.crop;
        // Os arranjos da memória são os do `convert` do arquivo.
        let planar = matches!(l.color, 19 | 20 | 0x7F42_0888);
        let color = l.stride * l.slice;
        let (stride, step) = if planar { (l.stride / 2, 1) } else { (l.stride, 2) };
        let v = if planar { stride * (l.slice / 2) } else { 1 };
        let at = color + top / 2 * stride + left / 2 * step;
        let mut out = self.pool.take(w * h * 4);
        Yuv {
            width: w,
            height: h,
            y: Plane { data: data.get(top * l.stride + left..)?, stride: l.stride },
            u: Plane { data: data.get(at..)?, stride },
            v: Plane { data: data.get(at + v..)?, stride },
            step,
            shift: (1, 1),
            wide: None,
            matrix: Matrix::guess(h),
            full: false,
        }
        .to_bgra(&mut out)?;
        if let Some(t) = l.hdr {
            crate::hdr_to_sdr(&mut out, t, false);
        }
        Some(Frame::bgra_in(width, height, out, time, &self.pool))
    }
}

impl PacketDecoder for Codec {
    fn push(&mut self, packet: &[u8], time: f64) -> Result<(), String> {
        let origin = *self.origin.get_or_insert(time);
        // O decodificador de software do Android segura quadros pelo nível do SPS quando ele não diz
        // que nada sai fora de ordem: passa a dizer.
        let nals = if self.video == PacketVideoCodec::H264 { h26x::nals(packet) } else { Vec::new() };
        let fixed: Vec<Option<Vec<u8>>> = nals.iter().map(|n| (self.video == PacketVideoCodec::H264 && self.video.is_sps(n)).then(|| h26x::sps_without_reorder(n)).flatten()).collect();
        let data = if fixed.iter().any(Option::is_some) { h26x::annex_b(nals.iter().zip(&fixed).map(|(n, f)| f.as_deref().unwrap_or(n))) } else { packet.to_vec() };
        let time = ((time - origin + LEAD).max(0.0) * 1e6).round() as u64;
        match &mut self.replay {
            Some(sent) if sent.len() < REPLAY => sent.push((data.clone(), time)),
            replay => *replay = None,
        }
        self.held.push_back((data, time));
        self.feed()
    }

    fn set_target(&mut self, target: &PacketDecoderTarget) {
        self.gpu = target.gpu;
    }

    fn next_frame(&mut self, wait: Duration) -> Result<Option<Frame>, String> {
        loop {
            self.feed()?;
            let mut info = sys::AMediaCodecBufferInfo { offset: 0, size: 0, presentationTimeUs: 0, flags: 0 };
            // SAFETY: codec válido; o buffer de saída vale até o `release`, e só a parte válida é
            // lida.
            unsafe {
                let index = sys::AMediaCodec_dequeueOutputBuffer(self.codec, &mut info, wait.as_micros() as i64);
                if index < 0 {
                    match index as i32 {
                        sys::AMEDIACODEC_INFO_OUTPUT_FORMAT_CHANGED => {
                            self.layout = output_layout(self.codec, self.size.0, self.size.1).unwrap_or(self.layout);
                            // O HDR que o aparelho não converteu para SDR: o Aylis converte, na memória.
                            if self.surface.is_some() && self.layout.hdr.is_some() {
                                self.back_to_memory("vídeo HDR".into())?;
                            }
                            continue;
                        }
                        sys::AMEDIACODEC_INFO_OUTPUT_BUFFERS_CHANGED => continue,
                        sys::AMEDIACODEC_INFO_TRY_AGAIN_LATER => return Ok(None),
                        code => return Err(format!("MediaCodec: {code}")),
                    }
                }
                let time = info.presentationTimeUs as f64 / 1e6 - LEAD + self.origin.unwrap_or(0.0);
                if let Some(s) = &self.surface {
                    let end = info.flags & sys::AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM != 0;
                    // Sem lugar, o app segura todos os quadros: este não aparece.
                    let show = (info.size > 0 || !end) && s.has_room(Duration::from_millis(20));
                    let sent = sys::AMediaCodec_releaseOutputBuffer(self.codec, index as usize, show).0;
                    if !show {
                        if end {
                            return Ok(None);
                        }
                        continue;
                    }
                    let made = if sent == 0 { s.take() } else { Err(format!("MediaCodec: {sent}")) };
                    match made.and_then(|p| surface::frame(p, time, self.gpu, &self.pool).ok_or_else(|| "MediaCodec: formato de cor não suportado".into())) {
                        Ok(f) => {
                            self.replay = None;
                            return Ok(Some(f));
                        }
                        Err(e) => {
                            self.back_to_memory(e)?;
                            continue;
                        }
                    }
                }
                let mut size = 0;
                let buffer = sys::AMediaCodec_getOutputBuffer(self.codec, index as usize, &mut size);
                let frame = if buffer.is_null() || info.size <= 0 {
                    None
                } else {
                    let start = (info.offset.max(0) as usize).min(size);
                    let end = (start + info.size as usize).min(size);
                    Some(self.picture(std::slice::from_raw_parts(buffer.add(start), end - start), time))
                };
                sys::AMediaCodec_releaseOutputBuffer(self.codec, index as usize, false);
                match frame {
                    Some(Some(f)) => return Ok(Some(f)),
                    Some(None) => return Err(format!("MediaCodec: formato de cor {:#x} não suportado", self.layout.color)),
                    None if info.flags & sys::AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM != 0 => return Ok(None),
                    None => {}
                }
            }
        }
    }

    fn finish(&mut self) -> Result<(), String> {
        self.finished = true;
        self.feed()
    }
}

impl Drop for Codec {
    fn drop(&mut self) {
        // SAFETY: solto uma vez.
        unsafe {
            sys::AMediaCodec_stop(self.codec);
            sys::AMediaCodec_delete(self.codec);
        }
    }
}
