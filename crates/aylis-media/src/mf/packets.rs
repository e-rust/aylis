//! O decodificador de pacotes do Windows: o `IMFTransform` do sistema (o H.264 sempre; o H.265 e o
//! AV1 com as extensões deles), na placa de vídeo quando dá.

use std::time::Duration;

use windows::Win32::System::Com::CoTaskMemFree;

use super::textures::{CardColor, Readback, wants_texture};
use super::*;
use crate::h26x::PacketVideoCodec;
use crate::packet_decoder::{PacketDecoder, PacketDecoderOptions, PacketDecoderTarget};
use crate::yuv::{Matrix, Plane, Yuv};

pub(crate) fn open(options: &PacketDecoderOptions) -> Result<Box<dyn PacketDecoder>, String> {
    init();
    let small = u64::from(options.width) * u64::from(options.height) <= AUTO_CPU_MAX_PIXELS;
    let try_gpu = match options.decode {
        VideoDecode::Cpu => false,
        VideoDecode::Gpu => true,
        VideoDecode::Auto => !small,
    };
    let mut first = Err(String::new());
    for gpu in if try_gpu { [true, false] } else { [false, true] } {
        if gpu && options.decode == VideoDecode::Cpu {
            break;
        }
        match Transform::open(options, gpu) {
            Ok(t) => return Ok(Box::new(t)),
            Err(e) => first = first.or_else(|f: String| Err(if f.is_empty() { e } else { f })),
        }
    }
    first
}

/// Como os quadros saem agora.
#[derive(Clone, Copy, Default)]
struct Output {
    /// 10 bits (P010) no lugar do NV12.
    deep: bool,
    /// O quadro com o enchimento.
    coded: (u32, u32),
    /// A área visível.
    source: RECT,
    stride: usize,
    matrix: Option<u32>,
    range: Option<u32>,
    transfer: Option<u32>,
}

impl Output {
    fn color(&self, height: u32) -> CardColor {
        let hdr = match Transfer::from_mf(self.transfer) {
            Transfer::None => None,
            Transfer::Pq => Some(crate::HdrTransfer::Pq),
            Transfer::Hlg => Some(crate::HdrTransfer::Hlg),
        };
        let matrix = match self.matrix {
            Some(m) if m == MFVideoTransferMatrix_BT709.0 as u32 => Matrix::Bt709,
            Some(m) if m == MFVideoTransferMatrix_BT601.0 as u32 => Matrix::Bt601,
            Some(m) if m == MFVideoTransferMatrix_BT2020_10.0 as u32 => Matrix::Bt2020,
            _ if hdr.is_some() => Matrix::Bt2020,
            _ => Matrix::guess(height as usize),
        };
        CardColor { matrix, full: self.range == Some(MFNominalRange_0_255.0 as u32), hdr }
    }
}

struct Transform {
    decoder: IMFTransform,
    output: Option<Output>,
    /// Decodificando na placa: o gerente e a conversão para textura.
    gpu: Option<(Arc<VideoGpu>, IMFDXGIDeviceManager)>,
    texture: Option<TexturePath>,
    readback: Readback,
    target: PacketDecoderTarget,
    /// O decodificador não aceitava mais: vai antes dos próximos.
    held: std::collections::VecDeque<IMFSample>,
    finished: bool,
    /// Os tempos que entraram e ainda não saíram.
    times: std::collections::BTreeSet<i64>,
    pool: aylis_core::PixelPool,
}

/// Quantos tempos guardar: mais que isso, o decodificador pulou os mais antigos.
const TIMES: usize = 64;

fn subtype(codec: PacketVideoCodec) -> windows::core::GUID {
    match codec {
        PacketVideoCodec::H264 => MFVideoFormat_H264,
        PacketVideoCodec::H265 => MFVideoFormat_HEVC,
        // O `other` não chega aqui (o `SystemPacketDecoder` recusa).
        PacketVideoCodec::Av1 | PacketVideoCodec::Other => MFVideoFormat_AV1,
    }
}

/// O decodificador do sistema para o formato.
fn find(codec: PacketVideoCodec) -> Result<IMFTransform, String> {
    let subtype = subtype(codec);
    let input = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: subtype };
    let missing = || {
        aylis_core::messages::tf("o Windows não tem decodificador de {0} instalado", &[&codec.label()])
    };
    // SAFETY: a lista vem do sistema, com `count` posições; cada objeto é tirado dela (e solto) uma
    // vez, e a memória dela é liberada depois.
    unsafe {
        let (mut list, mut count) = (std::ptr::null_mut(), 0);
        MFTEnumEx(MFT_CATEGORY_VIDEO_DECODER, MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_LOCALMFT | MFT_ENUM_FLAG_SORTANDFILTER, Some(&input), None, &mut list, &mut count).map_err(err)?;
        let mut found: Vec<IMFActivate> = Vec::new();
        for i in 0..count as usize {
            found.extend((*list.add(i)).take());
        }
        CoTaskMemFree(Some(list as *const _));
        found.iter().find_map(|a| a.ActivateObject::<IMFTransform>().ok()).ok_or_else(missing)
    }
}

impl Transform {
    fn open(options: &PacketDecoderOptions, gpu: bool) -> Result<Self, String> {
        let decoder = find(options.codec)?;
        // SAFETY: chamadas COM do Media Foundation com objetos vivos, criados aqui.
        unsafe {
            let attributes = decoder.GetAttributes().ok();
            if let Some(a) = &attributes {
                let _ = a.SetUINT32(&MF_LOW_LATENCY, u32::from(options.low_latency));
            }
            let mut device = None;
            if gpu {
                let aware = attributes.as_ref().and_then(|a| a.GetUINT32(&MF_SA_D3D11_AWARE).ok()).unwrap_or(0) != 0;
                let found = VideoGpu::get(None).filter(|_| aware).and_then(|g| g.manager().map(|m| (g, m)));
                let Some((g, manager)) = found else { return Err("Media Foundation: sem placa de vídeo".into()) };
                decoder.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, manager.as_raw() as usize).map_err(err)?;
                device = Some((g, manager));
            }
            let kind = MFCreateMediaType().map_err(err)?;
            kind.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(err)?;
            kind.SetGUID(&MF_MT_SUBTYPE, &subtype(options.codec)).map_err(err)?;
            kind.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_MixedInterlaceOrProgressive.0 as u32).map_err(err)?;
            if options.width > 0 && options.height > 0 {
                kind.SetUINT64(&MF_MT_FRAME_SIZE, u64::from(options.width) << 32 | u64::from(options.height)).map_err(err)?;
            }
            decoder.SetInputType(0, &kind, 0).map_err(err)?;
            let mut me =
                Self { decoder, output: None, gpu: device, texture: None, readback: Readback::default(), target: PacketDecoderTarget::default(), held: Default::default(), finished: false, times: Default::default(), pool: aylis_core::PixelPool::default() };
            me.choose_output()?;
            me.decoder.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0).map_err(err)?;
            me.decoder.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0).map_err(err)?;
            Ok(me)
        }
    }

    /// Escolhe a saída entre as oferecidas: NV12 ou, num vídeo de 10 bits, P010.
    fn choose_output(&mut self) -> Result<(), String> {
        // SAFETY: chamadas COM com objetos vivos; o blob da área visível tem o tamanho da estrutura.
        unsafe {
            for i in 0.. {
                let kind = self.decoder.GetOutputAvailableType(0, i).map_err(err)?;
                let subtype = kind.GetGUID(&MF_MT_SUBTYPE).map_err(err)?;
                if subtype != MFVideoFormat_NV12 && subtype != MFVideoFormat_P010 {
                    continue;
                }
                self.decoder.SetOutputType(0, &kind, 0).map_err(err)?;
                let size = kind.GetUINT64(&MF_MT_FRAME_SIZE).map_err(err)?;
                let coded = ((size >> 32) as u32, size as u32);
                let deep = subtype == MFVideoFormat_P010;
                let mut area = MFVideoArea::default();
                let bytes = std::slice::from_raw_parts_mut((&raw mut area).cast::<u8>(), std::mem::size_of::<MFVideoArea>());
                let whole = RECT { left: 0, top: 0, right: coded.0 as i32, bottom: coded.1 as i32 };
                let source = match kind.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, bytes, None) {
                    Ok(()) if area.Area.cx > 0 && area.Area.cy > 0 => {
                        let (x, y) = (i32::from(area.OffsetX.value).max(0), i32::from(area.OffsetY.value).max(0));
                        RECT { left: x, top: y, right: (x + area.Area.cx).min(whole.right), bottom: (y + area.Area.cy).min(whole.bottom) }
                    }
                    _ => whole,
                };
                let row = coded.0 as usize * if deep { 2 } else { 1 };
                self.output = Some(Output {
                    deep,
                    coded,
                    source,
                    stride: kind.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(row, |s| (s as i32).unsigned_abs() as usize).max(row),
                    matrix: kind.GetUINT32(&MF_MT_YUV_MATRIX).ok(),
                    range: kind.GetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE).ok(),
                    transfer: kind.GetUINT32(&MF_MT_TRANSFER_FUNCTION).ok(),
                });
                return Ok(());
            }
        }
        unreachable!("a lista acaba num erro")
    }

    /// Entrega ao decodificador o que ele aceitar.
    fn feed(&mut self) -> Result<(), String> {
        while let Some(sample) = self.held.front() {
            // SAFETY: a amostra é nossa e está completa.
            match unsafe { self.decoder.ProcessInput(0, sample, 0) } {
                Ok(()) => {
                    self.held.pop_front();
                }
                // Cheio: os quadros prontos saem antes.
                Err(e) if e.code() == MF_E_NOTACCEPTING => return Ok(()),
                Err(e) => return Err(err(e)),
            }
        }
        if self.finished {
            self.finished = false;
            // SAFETY: mensagens sem parâmetro.
            unsafe {
                self.decoder.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0).map_err(err)?;
                self.decoder.ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0).map_err(err)?;
            }
        }
        Ok(())
    }

    /// Uma saída do decodificador, se houver.
    fn pull(&mut self) -> Result<Option<IMFSample>, String> {
        loop {
            // SAFETY: chamadas COM com objetos vivos; os campos da estrutura (que não se soltam
            // sozinhos) são tirados dela logo depois da chamada.
            unsafe {
                let info = self.decoder.GetOutputStreamInfo(0).map_err(err)?;
                let own = info.dwFlags & (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0) as u32 != 0;
                let sample = if own {
                    None
                } else {
                    let sample = MFCreateSample().map_err(err)?;
                    sample.AddBuffer(&MFCreateAlignedMemoryBuffer(info.cbSize, info.cbAlignment.saturating_sub(1).max(15)).map_err(err)?).map_err(err)?;
                    Some(sample)
                };
                let mut out = [MFT_OUTPUT_DATA_BUFFER { pSample: std::mem::ManuallyDrop::new(sample), ..Default::default() }];
                let mut status = 0;
                let result = self.decoder.ProcessOutput(0, &mut out, &mut status);
                let sample = std::mem::ManuallyDrop::take(&mut out[0].pSample);
                std::mem::ManuallyDrop::drop(&mut out[0].pEvents);
                match result {
                    Ok(()) => return Ok(sample),
                    Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(None),
                    Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => self.choose_output()?,
                    Err(e) => return Err(err(e)),
                }
            }
        }
    }

    fn frame(&mut self, sample: &IMFSample) -> Result<Frame, String> {
        let o = self.output.ok_or("Media Foundation: saída")?;
        // SAFETY: a amostra está viva.
        let said = unsafe { sample.GetSampleTime() }.unwrap_or(0);
        // O primeiro quadro depois da troca de formato sai com o tempo zerado: vale o do pacote mais
        // antigo que ainda não saiu.
        let time = if self.times.remove(&said) { said } else { self.times.pop_first().unwrap_or(said) };
        let time = time as f64 / 1e7;
        let visible = ((o.source.right - o.source.left) as u32, (o.source.bottom - o.source.top) as u32);
        if let Some((gpu, _)) = &self.gpu {
            if !wants_texture(&self.target, gpu) {
                let (texture, index) = sample_texture(sample)?;
                return self.readback.frame(gpu, &texture, index, o.source, o.color(visible.1), time);
            }
            if self.texture.is_none() {
                let gpu = self.gpu.as_ref().map(|g| g.0.clone());
                self.texture = Some(gpu.and_then(TexturePath::new).ok_or("Media Foundation: a placa não converte o quadro")?);
            }
            let Some(path) = &mut self.texture else { unreachable!("criado acima") };
            let size = scaled(visible, self.target.size);
            let card = o.color(visible.1);
            // O HDR fica com o conversor, que mapeia os tons.
            if card.hdr.is_none() {
                let (texture, index) = sample_texture(sample)?;
                if let Some(frame) = path.convert_exact(&texture, index, o.source, size, card, time)? {
                    return Ok(frame);
                }
            }
            let color = color_bits(o.matrix, o.range, visible.1);
            let key = (o.coded, o.source, size, color, Transfer::from_mf(o.transfer), false);
            return path.convert(sample, key, 30.0, time);
        }
        // SAFETY: o buffer fica travado enquanto os pixels são lidos, e `size` é o tamanho dele.
        unsafe {
            let buffer = sample.ConvertToContiguousBuffer().map_err(err)?;
            let (mut at, mut size) = (std::ptr::null_mut(), 0);
            buffer.Lock(&mut at, None, Some(&mut size)).map_err(err)?;
            let picture = self.pixels(&o, std::slice::from_raw_parts(at, size as usize), visible, time);
            buffer.Unlock().map_err(err)?;
            picture
        }
    }

    fn pixels(&self, o: &Output, data: &[u8], (width, height): (u32, u32), time: f64) -> Result<Frame, String> {
        let bytes = if o.deep { 2 } else { 1 };
        let (left, top) = (o.source.left as usize, o.source.top as usize);
        let y = data.get(top * o.stride + left * bytes..);
        let color = o.stride * o.coded.1 as usize + top / 2 * o.stride + left / 2 * 2 * bytes;
        let short = || "Media Foundation: o quadro veio cortado".to_string();
        let plane = |data| Plane { data, stride: o.stride };
        let (width, height) = (width as usize, height as usize);
        let CardColor { matrix, full, hdr } = o.color(height as u32);
        let mut out = self.pool.take(width * height * 4);
        Yuv {
            width,
            height,
            y: plane(y.ok_or_else(short)?),
            u: plane(data.get(color..).ok_or_else(short)?),
            v: plane(data.get(color + bytes..).ok_or_else(short)?),
            step: 2,
            shift: (1, 1),
            wide: o.deep.then_some(8),
            matrix,
            full,
        }
        .to_bgra(&mut out)
        .ok_or_else(short)?;
        if let Some(h) = hdr {
            crate::hdr_to_sdr(&mut out, h, false);
        }
        Ok(Frame::bgra_in(width as u32, height as u32, out, time, &self.pool))
    }
}

impl PacketDecoder for Transform {
    fn push(&mut self, packet: &[u8], time: f64) -> Result<(), String> {
        let size = u32::try_from(packet.len()).map_err(|e| e.to_string())?;
        // SAFETY: o buffer criado aqui tem `size` bytes, todos escritos enquanto está travado.
        let sample = unsafe {
            let buffer = MFCreateMemoryBuffer(size).map_err(err)?;
            let mut at = std::ptr::null_mut();
            buffer.Lock(&mut at, None, None).map_err(err)?;
            std::ptr::copy_nonoverlapping(packet.as_ptr(), at, packet.len());
            buffer.Unlock().map_err(err)?;
            buffer.SetCurrentLength(size).map_err(err)?;
            let sample = MFCreateSample().map_err(err)?;
            sample.AddBuffer(&buffer).map_err(err)?;
            sample.SetSampleTime((time * 1e7).round() as i64).map_err(err)?;
            sample
        };
        self.times.insert((time * 1e7).round() as i64);
        if self.times.len() > TIMES {
            self.times.pop_first();
        }
        self.held.push_back(sample);
        self.feed()
    }

    /// O decodificador do Windows decodifica na própria chamada: não há o que esperar.
    fn next_frame(&mut self, _: Duration) -> Result<Option<Frame>, String> {
        let sample = match self.pull()? {
            Some(s) => Some(s),
            // Saiu o que havia: agora cabe o que esperava.
            None if !self.held.is_empty() => {
                self.feed()?;
                self.pull()?
            }
            None => None,
        };
        sample.map(|s| self.frame(&s)).transpose()
    }

    fn finish(&mut self) -> Result<(), String> {
        self.finished = true;
        self.feed()
    }

    fn set_target(&mut self, target: &PacketDecoderTarget) {
        self.target = *target;
    }

    fn is_hardware(&self) -> bool {
        self.gpu.is_some()
    }
}
