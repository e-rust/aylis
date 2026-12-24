//! O decodificador de pacotes do macOS e do iOS: o VideoToolbox, com o hardware do aparelho. Os
//! quadros saem dele na ordem de decodificar; a ordem de mostrar é refeita aqui.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

use super::*;
use crate::h26x::{self, PacketVideoCodec};
use crate::packet_decoder::{PacketDecoder, PacketDecoderOptions};

pub(crate) fn open(options: &PacketDecoderOptions) -> Result<Box<dyn PacketDecoder>, String> {
    Session::open(options).map(|s| Box::new(s) as Box<dyn PacketDecoder>)
}

type Callback = extern "C" fn(*mut c_void, *mut c_void, i32, u32, *mut c_void, CMTime, CMTime);

#[repr(C)]
struct CallbackRecord {
    callback: Callback,
    context: *mut c_void,
}

#[link(name = "VideoToolbox", kind = "framework")]
unsafe extern "C" {
    fn VTDecompressionSessionCreate(allocator: *const c_void, format: *const c_void, specification: *const c_void, attributes: *const c_void, callback: *const CallbackRecord, session: *mut *mut c_void) -> i32;
    fn VTDecompressionSessionDecodeFrame(session: *mut c_void, sample: *mut c_void, flags: u32, frame: *mut c_void, info: *mut u32) -> i32;
    fn VTDecompressionSessionWaitForAsynchronousFrames(session: *mut c_void) -> i32;
    fn VTDecompressionSessionInvalidate(session: *mut c_void);
}

#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    fn CMVideoFormatDescriptionCreateFromH264ParameterSets(allocator: *const c_void, count: usize, sets: *const *const u8, sizes: *const usize, header: i32, out: *mut *const c_void) -> i32;
    fn CMVideoFormatDescriptionCreateFromHEVCParameterSets(allocator: *const c_void, count: usize, sets: *const *const u8, sizes: *const usize, header: i32, extensions: *const c_void, out: *mut *const c_void) -> i32;
    fn CMBlockBufferCreateWithMemoryBlock(allocator: *const c_void, memory: *mut c_void, length: usize, block_allocator: *const c_void, source: *const c_void, offset: usize, data_length: usize, flags: u32, out: *mut *mut c_void) -> i32;
    fn CMBlockBufferReplaceDataBytes(source: *const c_void, block: *mut c_void, offset: usize, length: usize) -> i32;
    fn CMSampleBufferCreateReady(allocator: *const c_void, block: *mut c_void, format: *const c_void, samples: isize, timing_count: isize, timing: *const [CMTime; 3], size_count: isize, sizes: *const usize, out: *mut *mut c_void) -> i32;
}

/// O que o VideoToolbox já entregou, pelo instante (em microssegundos).
#[derive(Default)]
struct Ready {
    frames: BTreeMap<i64, Frame>,
    error: Option<i32>,
    pool: aylis_core::PixelPool,
}

/// Recebe cada quadro, numa thread do sistema ou na de quem entregou o pacote.
extern "C" fn decoded(context: *mut c_void, _: *mut c_void, status: i32, _: u32, image: *mut c_void, time: CMTime, _: CMTime) {
    // SAFETY: o `context` é o `Ready` da sessão, vivo até ela ser invalidada.
    let ready = unsafe { &*context.cast::<Mutex<Ready>>() };
    let mut ready = ready.lock().unwrap_or_else(|e| e.into_inner());
    if status != 0 {
        ready.error = Some(status);
        return;
    }
    if image.is_null() || time.timescale <= 0 {
        return; // o decodificador pulou o quadro
    }
    // SAFETY: o quadro (BGRA, como pedido) fica travado enquanto é copiado, linha a linha.
    let frame = unsafe {
        if CVPixelBufferLockBaseAddress(image, 1) != 0 {
            return;
        }
        let (w, h, stride) = (CVPixelBufferGetWidth(image), CVPixelBufferGetHeight(image), CVPixelBufferGetBytesPerRow(image));
        let base = CVPixelBufferGetBaseAddress(image);
        let frame = (!base.is_null() && stride >= w * 4).then(|| {
            let mut pixels = ready.pool.take(w * h * 4);
            for (y, row) in pixels.chunks_exact_mut((w * 4).max(1)).enumerate() {
                row.copy_from_slice(std::slice::from_raw_parts(base.add(y * stride), w * 4));
            }
            Frame::bgra_in(w as u32, h as u32, pixels, time.value as f64 / f64::from(time.timescale), &ready.pool)
        });
        CVPixelBufferUnlockBaseAddress(image, 1);
        frame
    };
    if let Some(f) = frame {
        ready.frames.insert((f.time * 1e6).round() as i64, f);
    }
}

struct Session {
    session: *mut c_void,
    format: *const c_void,
    /// Numa caixa: o endereço vai para o sistema.
    ready: Box<Mutex<Ready>>,
    codec: PacketVideoCodec,
    /// Quantos quadros esperar para acertar a ordem.
    reorder: usize,
    finished: bool,
}

fn check(what: &str, status: i32) -> Result<(), String> {
    if status == 0 { Ok(()) } else { Err(format!("VideoToolbox: {what} ({status})")) }
}

impl Session {
    fn open(options: &PacketDecoderOptions) -> Result<Self, String> {
        let sets = h26x::nals(&options.parameters);
        let (pointers, sizes): (Vec<*const u8>, Vec<usize>) = sets.iter().map(|n| (n.as_ptr(), n.len())).unzip();
        let reorder = options.reorder.map_or(if options.low_latency { 0 } else { 4 }, |n| n.min(16)) as usize;
        let mut me = Self { session: std::ptr::null_mut(), format: std::ptr::null(), ready: Box::default(), codec: options.codec, reorder, finished: false };
        let null = std::ptr::null();
        // SAFETY: os parâmetros vivem durante a chamada; o formato e a sessão são soltos no `Drop`;
        // os atributos são um `NSDictionary` autoliberado (o mesmo que um `CFDictionary`).
        unsafe {
            let status = match options.codec {
                PacketVideoCodec::H264 => CMVideoFormatDescriptionCreateFromH264ParameterSets(null, sets.len(), pointers.as_ptr(), sizes.as_ptr(), 4, &mut me.format),
                PacketVideoCodec::H265 => CMVideoFormatDescriptionCreateFromHEVCParameterSets(null, sets.len(), pointers.as_ptr(), sizes.as_ptr(), 4, null, &mut me.format),
            };
            check("os parâmetros do vídeo", status)?;
            // kCVPixelFormatType_32BGRA
            let bgra: *mut AnyObject = msg_send![class!(NSNumber), numberWithUnsignedInt: 0x4247_5241u32];
            let attributes: *mut AnyObject = msg_send![class!(NSDictionary), dictionaryWithObject: bgra, forKey: kCVPixelBufferPixelFormatTypeKey];
            let record = CallbackRecord { callback: decoded, context: (&raw const *me.ready).cast_mut().cast() };
            check("abrir", VTDecompressionSessionCreate(null, me.format, null, attributes.cast_const().cast(), &record, &mut me.session))?;
        }
        Ok(me)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Ready> {
        self.ready.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl PacketDecoder for Session {
    fn push(&mut self, packet: &[u8], time: f64) -> Result<(), String> {
        // O VideoToolbox quer tamanho e NAL, sem os parâmetros.
        let mut data = Vec::with_capacity(packet.len());
        for n in h26x::nals(packet).into_iter().filter(|n| !self.codec.is_parameter(n)) {
            data.extend_from_slice(&(n.len() as u32).to_be_bytes());
            data.extend_from_slice(n);
        }
        let invalid = CMTime::default();
        let timing = [invalid, CMTime { value: (time * 1e6).round() as i64, timescale: 1_000_000, flags: 1, epoch: 0 }, invalid];
        let (mut block, mut sample) = (std::ptr::null_mut(), std::ptr::null_mut());
        let (null, size) = (std::ptr::null(), data.len());
        // SAFETY: o bloco é alocado pelo sistema com `size` bytes (a marca 1: já), que recebem os
        // dados; o bloco e a amostra são soltos aqui, e a sessão guarda o que precisar.
        unsafe {
            check("o pacote", CMBlockBufferCreateWithMemoryBlock(null, std::ptr::null_mut(), size, null, null, 0, size, 1, &mut block))?;
            let mut status = CMBlockBufferReplaceDataBytes(data.as_ptr().cast(), block, 0, size);
            if status == 0 {
                status = CMSampleBufferCreateReady(null, block, self.format, 1, 1, &timing, 1, &size, &mut sample);
            }
            if status == 0 {
                // A marca 1: decodifica sem segurar esta thread.
                status = VTDecompressionSessionDecodeFrame(self.session, sample, 1, std::ptr::null_mut(), std::ptr::null_mut());
                CFRelease(sample);
            }
            CFRelease(block);
            check("decodificar", status)
        }
    }

    fn next_frame(&mut self, wait: Duration) -> Result<Option<Frame>, String> {
        if !wait.is_zero() {
            // SAFETY: a sessão está viva.
            unsafe { VTDecompressionSessionWaitForAsynchronousFrames(self.session) };
        }
        let mut ready = self.lock();
        if let Some(status) = ready.error.take() {
            return Err(format!("VideoToolbox: decodificar ({status})"));
        }
        let keep = if self.finished { 0 } else { self.reorder };
        Ok(if ready.frames.len() > keep { ready.frames.pop_first().map(|f| f.1) } else { None })
    }

    fn finish(&mut self) -> Result<(), String> {
        self.finished = true;
        Ok(())
    }

    fn is_hardware(&self) -> bool {
        true
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: soltos uma vez; a sessão é esperada e invalidada antes de o `ready` morrer.
        unsafe {
            if !self.session.is_null() {
                VTDecompressionSessionWaitForAsynchronousFrames(self.session);
                VTDecompressionSessionInvalidate(self.session);
                CFRelease(self.session);
            }
            if !self.format.is_null() {
                CFRelease(self.format);
            }
        }
    }
}
