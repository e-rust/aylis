//! O decodificador de pacotes do Linux: um pipeline do GStreamer com os pacotes entrando pelo
//! `appsrc`. Quem decodifica é o melhor elemento instalado (a VA-API, a NVIDIA, o `libav`).

use std::collections::VecDeque;
use std::time::Duration;

use super::*;
use crate::h26x::PacketVideoCodec;
use crate::packet_decoder::{PacketDecoder, PacketDecoderOptions};
use crate::video::VideoDecode;

pub(crate) fn open(options: &PacketDecoderOptions) -> Result<Box<dyn PacketDecoder>, String> {
    Pipeline::open(options).map(|p| Box::new(p) as Box<dyn PacketDecoder>)
}

struct Pipeline {
    screen: GstScreen,
    source: Ptr,
    /// O instante do primeiro pacote: o pipeline conta do zero.
    origin: Option<f64>,
    ready: VecDeque<Frame>,
    pool: aylis_core::PixelPool,
}

/// O adiantamento dos tempos no pipeline: um quadro B pode vir antes do primeiro pacote.
const LEAD: f64 = 10.0;

impl Pipeline {
    fn open(options: &PacketDecoderOptions) -> Result<Self, String> {
        let (caps, parser) = match options.codec {
            PacketVideoCodec::H264 => ("video/x-h264,stream-format=byte-stream,alignment=au", "h264parse"),
            PacketVideoCodec::H265 => ("video/x-h265,stream-format=byte-stream,alignment=au", "h265parse"),
            // O `other` não chega aqui (o `SystemPacketDecoder` recusa).
            PacketVideoCodec::Av1 | PacketVideoCodec::Other => ("video/x-av1,stream-format=obu-stream,alignment=tu", "av1parse"),
        };
        let software = if options.decode == VideoDecode::Cpu { " force-sw-decoders=true" } else { "" };
        let screen = GstScreen::open(&format!(
            "appsrc name=src format=time is-live=true caps=\"{caps}\" ! {parser} name=parse ! decodebin{software} ! videoconvert ! video/x-raw,format=BGRA ! appsink name=sink sync=false"
        ))
        .map_err(missing)?;
        // SAFETY: o pipeline está vivo; a referência ao elemento é solta no `Drop`.
        let source = unsafe { (screen.gst.bin_get_by_name)(screen.pipeline, c"src".as_ptr()) };
        if source.is_null() {
            return Err("GStreamer: appsrc".into());
        }
        // Sem o plugin, o GStreamer monta o pipeline com um buraco e não reclama.
        // SAFETY: como acima; a referência é solta na hora.
        unsafe {
            let found = (screen.gst.bin_get_by_name)(screen.pipeline, c"parse".as_ptr());
            if found.is_null() {
                (screen.gst.object_unref)(source);
                return Err(missing(format!("GStreamer: {parser}")));
            }
            (screen.gst.object_unref)(found);
        }
        Ok(Self { screen, source, origin: None, ready: VecDeque::new(), pool: aylis_core::PixelPool::default() })
    }
}

/// O erro do pipeline com o que instalar, quando é o que falta.
fn missing(e: String) -> String {
    format!("{e} ({})", aylis_core::messages::t("o H.264 e o H.265 pedem os plugins do GStreamer: gstreamer1.0-plugins-bad e gstreamer1.0-libav"))
}

impl PacketDecoder for Pipeline {
    fn push(&mut self, packet: &[u8], time: f64) -> Result<(), String> {
        if let Some(e) = self.screen.error_text() {
            return Err(missing(e));
        }
        let origin = *self.origin.get_or_insert(time);
        let gst = self.screen.gst;
        // SAFETY: o buffer novo tem o tamanho do pacote; o `pts` fica no lugar documentado do
        // `GstBuffer` (depois do `GstMiniObject` e do pool); o `push_buffer` fica com o buffer.
        let flow = unsafe {
            let buffer = (gst.buffer_new_allocate)(std::ptr::null_mut(), packet.len(), std::ptr::null_mut());
            if buffer.is_null() {
                return Err("GStreamer: sem memória".into());
            }
            (gst.buffer_fill)(buffer, 0, packet.as_ptr().cast(), packet.len());
            buffer.cast::<u8>().add(72).cast::<u64>().write(((time - origin + LEAD).max(0.0) * SECOND) as u64);
            (gst.push_buffer)(self.source, buffer)
        };
        if flow != 0 {
            return Err(missing(self.screen.error_text().unwrap_or_else(|| format!("GStreamer: appsrc ({flow})"))));
        }
        Ok(())
    }

    fn next_frame(&mut self, wait: Duration) -> Result<Option<Frame>, String> {
        let (pool, origin) = (self.pool.clone(), self.origin.unwrap_or(0.0));
        // SAFETY: o pipeline está vivo.
        let base = unsafe { (self.screen.gst.get_base_time)(self.screen.pipeline) };
        let ready = &mut self.ready;
        let pulled = self.screen.pull(wait.as_millis() as u64, &mut |s| {
            let mut pixels = pool.take(s.pixels.len());
            pixels.copy_from_slice(s.pixels);
            let time = s.time_ns.saturating_sub(base) as f64 / SECOND - LEAD + origin;
            // O microssegundo que a conta em nanossegundos perdeu.
            ready.push_back(Frame::bgra_in(s.width, s.height, pixels, (time * 1e6).round() / 1e6, &pool));
        });
        match pulled {
            Err(ScreenPull::Ended(Some(e))) => Err(missing(e)),
            _ => Ok(self.ready.pop_front()),
        }
    }

    fn finish(&mut self) -> Result<(), String> {
        // SAFETY: o elemento está vivo.
        unsafe { (self.screen.gst.end_of_stream)(self.source) };
        Ok(())
    }
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        // SAFETY: a referência do `open`; o pipeline é solto depois, pelo `GstScreen`.
        unsafe { (self.screen.gst.object_unref)(self.source) };
    }
}
