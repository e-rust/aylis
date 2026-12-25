//! O quadro do sistema (`CVPixelBuffer`) como textura do Metal, sem cópia: no iPhone, o canvas lê a
//! mesma memória em que o decodificador escreveu. O buffer fica preso ao quadro e só volta ao
//! sistema depois que a placa termina de ler.

use std::sync::Arc;

use aylis_core::gpu::Submitted;
use aylis_core::{GpuDevice, GpuSurface, Image, PixelPool};

use super::*;
use crate::video::{GpuFrame, GpuFrameSource};

#[link(name = "CoreVideo", kind = "framework")]
unsafe extern "C" {
    static kCVPixelBufferMetalCompatibilityKey: *const AnyObject;
    static kCVPixelBufferIOSurfacePropertiesKey: *const AnyObject;
    fn CVMetalTextureCacheCreate(allocator: *const c_void, attributes: *const c_void, device: *mut c_void, texture_attributes: *const c_void, out: *mut *mut c_void) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn CVMetalTextureCacheCreateTextureFromImage(allocator: *const c_void, cache: *mut c_void, image: *mut c_void, attributes: *const c_void, format: usize, width: usize, height: usize, plane: usize, out: *mut *mut c_void) -> i32;
    fn CVMetalTextureCacheFlush(cache: *mut c_void, options: u64);
    fn CVMetalTextureGetTexture(texture: *mut c_void) -> *mut c_void;
}

#[link(name = "Metal", kind = "framework")]
unsafe extern "C" {
    fn MTLCreateSystemDefaultDevice() -> *mut c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRetain(obj: *const c_void) -> *const c_void;
}

/// `MTLPixelFormatBGRA8Unorm`.
const BGRA8: usize = 80;

/// O que se pede ao decodificador: BGRA e, no iPhone, um buffer que o Metal lê (um `NSDictionary`
/// autoliberado).
///
/// # Safety
/// Com um `autoreleasepool` da thread, ou para usar logo.
pub(super) unsafe fn attributes() -> *mut AnyObject {
    // SAFETY: mensagens a classes do Foundation, com chaves do próprio CoreVideo.
    unsafe {
        let d: *mut AnyObject = msg_send![class!(NSMutableDictionary), dictionary];
        // kCVPixelFormatType_32BGRA
        let bgra: *mut AnyObject = msg_send![class!(NSNumber), numberWithUnsignedInt: 0x4247_5241u32];
        let _: () = msg_send![d, setObject: bgra, forKey: kCVPixelBufferPixelFormatTypeKey];
        if cfg!(target_os = "ios") {
            let yes: *mut AnyObject = msg_send![class!(NSNumber), numberWithBool: true];
            let _: () = msg_send![d, setObject: yes, forKey: kCVPixelBufferMetalCompatibilityKey];
            let empty: *mut AnyObject = msg_send![class!(NSDictionary), dictionary];
            let _: () = msg_send![d, setObject: empty, forKey: kCVPixelBufferIOSurfacePropertiesKey];
        }
        d
    }
}

/// Faz as texturas no aparelho (`MTLDevice`) do canvas.
#[derive(Default)]
pub(super) struct Textures {
    device: usize,
    cache: Option<Cache>,
}

struct Cache(*mut c_void);

impl Drop for Cache {
    fn drop(&mut self) {
        // SAFETY: criado em `Textures::frame`, solto uma vez; as texturas têm as próprias referências.
        unsafe { CFRelease(self.0) };
    }
}

impl Textures {
    /// O canvas que mostra o vídeo desenha nesta placa.
    pub(super) fn set_device(&mut self, device: Option<GpuDevice>) {
        let device = match device {
            Some(GpuDevice::Metal { device }) => device,
            _ => 0,
        };
        if device != self.device {
            *self = Self { device, cache: None };
        }
    }

    /// Os quadros vão como textura.
    pub(super) fn active(&self) -> bool {
        self.device != 0
    }

    /// O quadro como textura. `None`: o canvas não é Metal ou o sistema recusou (vão os pixels).
    ///
    /// # Safety
    /// `image` é um `CVPixelBuffer` BGRA vivo.
    pub(super) unsafe fn frame(&mut self, image: *mut c_void, time: f64, pool: &PixelPool) -> Option<Frame> {
        if self.device == 0 {
            return None;
        }
        let null = std::ptr::null();
        // SAFETY: o `MTLDevice` é nosso até o cache o reter; `image` está vivo (quem chama
        // garante), e a imagem e a textura guardadas têm uma referência nossa.
        unsafe {
            if self.cache.is_none() {
                // A placa padrão, e não o endereço que veio do canvas: a janela dele pode já ter
                // fechado. O iPhone só tem uma; se não for a mesma, vão os pixels.
                let device = MTLCreateSystemDefaultDevice();
                let mut cache = std::ptr::null_mut();
                let made = device as usize == self.device && CVMetalTextureCacheCreate(null, null, device, null, &mut cache) == 0;
                if !device.is_null() {
                    CFRelease(device);
                }
                if !made || cache.is_null() {
                    self.device = 0;
                    return None;
                }
                self.cache = Some(Cache(cache));
            }
            let cache = self.cache.as_ref()?.0;
            // As texturas dos quadros já soltos saem.
            CVMetalTextureCacheFlush(cache, 0);
            let (width, height) = (CVPixelBufferGetWidth(image), CVPixelBufferGetHeight(image));
            let mut texture = std::ptr::null_mut();
            if CVMetalTextureCacheCreateTextureFromImage(null, cache, image, null, BGRA8, width, height, 0, &mut texture) != 0 || texture.is_null() {
                return None;
            }
            CFRetain(image);
            let picture = Picture { image, texture };
            let metal = CVMetalTextureGetTexture(texture);
            if metal.is_null() {
                return None;
            }
            let surface = GpuSurface::MetalTexture { id: crate::video::next_texture_id(), texture: metal as usize, width: width as u32, height: height as u32 };
            Some(Frame::texture(GpuFrame::new(surface, Source { picture: Arc::new(picture), pool: pool.clone() }), time))
        }
    }
}

/// O buffer do sistema e a textura dele.
struct Picture {
    image: *mut c_void,
    texture: *mut c_void,
}

// SAFETY: os dois só são lidos e soltos, o que o CoreVideo aceita de qualquer thread.
unsafe impl Send for Picture {}
// SAFETY: como acima.
unsafe impl Sync for Picture {}

impl Drop for Picture {
    fn drop(&mut self) {
        // SAFETY: as referências tomadas em `Textures::frame`, soltas uma vez.
        unsafe {
            CFRelease(self.texture);
            CFRelease(self.image);
        }
    }
}

struct Source {
    picture: Arc<Picture>,
    pool: PixelPool,
}

impl GpuFrameSource for Source {
    fn drawn(&self) {
        // O quadro pode ser trocado antes de a placa ler: o buffer fica preso até ela terminar.
        let picture = self.picture.clone();
        aylis_core::gpu::after_flush(move |_: Submitted| drop(picture));
    }

    fn download(&self) -> Option<Image> {
        // SAFETY: o buffer está vivo com `picture`.
        unsafe { pixels(self.picture.image, &self.pool) }.map(|(w, h, px)| Image::bgra_in(w, h, px, &self.pool))
    }
}

/// Os pixels do `CVPixelBuffer`, copiados linha a linha. `None`: não é o BGRA pedido.
///
/// # Safety
/// `image` é um `CVPixelBuffer` vivo.
pub(super) unsafe fn pixels(image: *mut c_void, pool: &PixelPool) -> Option<(u32, u32, Vec<u8>)> {
    // SAFETY: o buffer fica travado enquanto é lido, e nenhuma leitura passa do tamanho dele.
    unsafe {
        if CVPixelBufferLockBaseAddress(image, 1) != 0 {
            return None;
        }
        let (w, h) = (CVPixelBufferGetWidth(image), CVPixelBufferGetHeight(image));
        let row = CVPixelBufferGetBytesPerRow(image);
        let base = CVPixelBufferGetBaseAddress(image);
        // Cada linha tem pelo menos `w * 4` bytes e todas cabem no buffer (o BGRA pedido garante;
        // outro formato descarta o quadro em vez de ler fora).
        let fits = w.checked_mul(4).is_some_and(|line| {
            row >= line && row.checked_mul(h.saturating_sub(1)).and_then(|r| r.checked_add(line)).is_some_and(|need| need <= CVPixelBufferGetDataSize(image))
        });
        let copied = (!base.is_null() && w > 0 && h > 0 && fits).then(|| {
            // Todas as linhas são copiadas: o buffer reaproveitado não precisa ser zerado.
            let mut out = pool.take(w * h * 4);
            for (y, line) in out.chunks_exact_mut(w * 4).enumerate() {
                line.copy_from_slice(std::slice::from_raw_parts(base.add(y * row), w * 4));
            }
            (w as u32, h as u32, out)
        });
        CVPixelBufferUnlockBaseAddress(image, 1);
        copied
    }
}
