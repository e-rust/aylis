//! Os quadros do MediaCodec direto na placa: o decodificador escreve num `AImageReader`, e o canvas
//! no OpenGL lê cada `AHardwareBuffer` como textura, sem cópia nem conversão no processador. O mesmo
//! buffer também é legível pelo processador (o app que quer os pixels, a correção de cor, o Skia na
//! CPU).
//!
//! O leitor tem poucos buffers: cada um fica preso ao quadro ([`Picture`]) e só volta ao
//! decodificador depois de solto, com a cerca que avisa quando a placa termina de ler.

use std::os::fd::{AsRawFd, BorrowedFd, FromRawFd, IntoRawFd, OwnedFd};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aylis_core::gpu::Submitted;
use aylis_core::{GpuDevice, GpuSurface, Image, PixelPool};
use ndk_sys as sys;

use crate::video::{Frame, GpuFrame, GpuFrameSource};
use crate::yuv::{Matrix, Plane, Yuv};

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    returned: i16,
}

unsafe extern "C" {
    fn poll(list: *mut PollFd, count: std::ffi::c_uint, timeout_ms: i32) -> i32;
}

/// O leitor, solto depois do último quadro dele.
struct Reader {
    reader: *mut sys::AImageReader,
    /// Quantos quadros estão fora do decodificador.
    out: AtomicUsize,
    max: usize,
}

// SAFETY: o `AImageReader` pode ser usado de qualquer thread (ele tem a própria trava).
unsafe impl Send for Reader {}
// SAFETY: como acima.
unsafe impl Sync for Reader {}

impl Drop for Reader {
    fn drop(&mut self) {
        // SAFETY: criado em `Surface::new`, solto uma vez; nenhuma imagem dele está viva (cada uma
        // segura o `Arc`).
        unsafe { sys::AImageReader_delete(self.reader) };
    }
}

/// O destino do decodificador. Solte o codec antes.
pub(super) struct Surface {
    reader: Arc<Reader>,
    window: *mut sys::ANativeWindow,
}

impl Surface {
    /// `max`: quantos quadros podem estar fora do decodificador ao mesmo tempo.
    pub(super) fn new(width: u32, height: u32, max: usize) -> Option<Self> {
        let usage = sys::AHardwareBuffer_UsageFlags::AHARDWAREBUFFER_USAGE_GPU_SAMPLED_IMAGE.0 as u64 | sys::AHardwareBuffer_UsageFlags::AHARDWAREBUFFER_USAGE_CPU_READ_OFTEN.0 as u64;
        let format = sys::AIMAGE_FORMATS::AIMAGE_FORMAT_YUV_420_888.0 as i32;
        let ok = sys::media_status_t::AMEDIA_OK;
        // SAFETY: os ponteiros de saída são locais; a janela é do leitor e vale enquanto ele viver.
        unsafe {
            let mut reader = std::ptr::null_mut();
            // O tamanho é só o inicial: o decodificador pede os buffers no dele.
            if sys::AImageReader_newWithUsage(width.max(16) as i32, height.max(16) as i32, format, usage, max as i32, &mut reader) != ok || reader.is_null() {
                return None;
            }
            let reader = Arc::new(Reader { reader, out: AtomicUsize::new(0), max });
            let mut window = std::ptr::null_mut();
            (sys::AImageReader_getWindow(reader.reader, &mut window) == ok && !window.is_null()).then_some(Self { reader, window })
        }
    }

    pub(super) fn window(&self) -> *mut sys::ANativeWindow {
        self.window
    }

    /// Há lugar para mais um quadro (espera até `wait`). Sem lugar, o app está segurando todos.
    pub(super) fn has_room(&self, wait: Duration) -> bool {
        let until = Instant::now() + wait;
        while self.reader.out.load(Ordering::Acquire) >= self.reader.max {
            if Instant::now() >= until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        true
    }

    /// O quadro que o decodificador acabou de mandar para cá. Erro: o leitor não aceita o que este
    /// decodificador entrega (um formato de 10 bits, por exemplo).
    pub(super) fn take(&self) -> Result<Arc<Picture>, String> {
        let until = Instant::now() + Duration::from_millis(500);
        let failed = |code: i32| format!("MediaCodec: a imagem não chegou ({code})");
        loop {
            let (mut image, mut fence) = (std::ptr::null_mut(), -1);
            // SAFETY: os ponteiros de saída são locais; a imagem e a cerca passam a ser nossas.
            let status = unsafe { sys::AImageReader_acquireNextImageAsync(self.reader.reader, &mut image, &mut fence) };
            // SAFETY: o descritor, quando vem, é nosso.
            let fence = (fence >= 0).then(|| unsafe { OwnedFd::from_raw_fd(fence) });
            match status {
                sys::media_status_t::AMEDIA_OK if !image.is_null() => {
                    self.reader.out.fetch_add(1, Ordering::AcqRel);
                    let mut picture = Picture { reader: self.reader.clone(), image, reading: Mutex::new(None), buffer: 0, crop: (0, 0, 0, 0), size: (0, 0) };
                    // O decodificador termina de escrever.
                    if let Some(f) = fence {
                        let mut wait = PollFd { fd: f.as_raw_fd(), events: 1, returned: 0 };
                        // SAFETY: uma entrada, viva durante a chamada.
                        unsafe { poll(&mut wait, 1, 1000) };
                    }
                    picture.measure().ok_or_else(|| failed(0))?;
                    return Ok(Arc::new(picture));
                }
                sys::media_status_t::AMEDIA_IMGREADER_NO_BUFFER_AVAILABLE if Instant::now() < until => std::thread::sleep(Duration::from_micros(300)),
                code => return Err(failed(code.0)),
            }
        }
    }
}

/// Uma imagem do leitor. Solta, o buffer volta ao decodificador.
pub(super) struct Picture {
    reader: Arc<Reader>,
    image: *mut sys::AImage,
    /// A cerca do último quadro da tela que leu este buffer.
    reading: Mutex<Option<OwnedFd>>,
    /// O `AHardwareBuffer`, que é da imagem.
    buffer: usize,
    /// A parte visível: esquerda, topo, largura e altura.
    crop: (u32, u32, u32, u32),
    /// O tamanho do buffer.
    size: (u32, u32),
}

// SAFETY: a imagem só é lida (os planos, o buffer) e solta uma vez, no `Drop`; o NDK aceita as duas
// coisas de qualquer thread.
unsafe impl Send for Picture {}
// SAFETY: como acima.
unsafe impl Sync for Picture {}

impl Picture {
    fn measure(&mut self) -> Option<()> {
        let ok = sys::media_status_t::AMEDIA_OK;
        // SAFETY: a imagem está viva; os ponteiros de saída são locais.
        unsafe {
            let mut buffer = std::ptr::null_mut();
            if sys::AImage_getHardwareBuffer(self.image, &mut buffer) != ok || buffer.is_null() {
                return None;
            }
            let mut desc: sys::AHardwareBuffer_Desc = std::mem::zeroed();
            sys::AHardwareBuffer_describe(buffer, &mut desc);
            let mut crop: sys::AImageCropRect = std::mem::zeroed();
            let (mut width, mut height) = (0, 0);
            sys::AImage_getWidth(self.image, &mut width);
            sys::AImage_getHeight(self.image, &mut height);
            if sys::AImage_getCropRect(self.image, &mut crop) != ok || crop.right <= crop.left || crop.bottom <= crop.top {
                (crop.left, crop.top, crop.right, crop.bottom) = (0, 0, width, height);
            }
            self.buffer = buffer as usize;
            self.size = (desc.width, desc.height);
            let (left, top) = (crop.left.max(0) as u32, crop.top.max(0) as u32);
            self.crop = (left, top, (crop.right.max(0) as u32).min(desc.width).saturating_sub(left), (crop.bottom.max(0) as u32).min(desc.height).saturating_sub(top));
        }
        (self.crop.2 > 0 && self.crop.3 > 0).then_some(())
    }

    /// Os pixels em BGRA, pelo processador.
    fn pixels(&self, pool: &PixelPool) -> Option<(u32, u32, Vec<u8>)> {
        let (left, top, w, h) = (self.crop.0 as usize, self.crop.1 as usize, self.crop.2 as usize, self.crop.3 as usize);
        // SAFETY: a imagem está viva, e os planos valem enquanto ela viver.
        let plane = |i: i32| unsafe {
            let (mut data, mut len, mut row, mut pixel) = (std::ptr::null_mut(), 0, 0, 0);
            sys::AImage_getPlaneData(self.image, i, &mut data, &mut len);
            sys::AImage_getPlaneRowStride(self.image, i, &mut row);
            sys::AImage_getPlanePixelStride(self.image, i, &mut pixel);
            let slice: &[u8] = if data.is_null() { &[] } else { std::slice::from_raw_parts(data, len.max(0) as usize) };
            (slice, row.max(0) as usize, pixel.max(1) as usize)
        };
        let ((y, ys, _), (u, us, step), (v, vs, _)) = (plane(0), plane(1), plane(2));
        let at = |stride: usize| top / 2 * stride + left / 2 * step;
        let mut out = pool.take(w * h * 4);
        Yuv {
            width: w,
            height: h,
            y: Plane { data: y.get(top * ys + left..)?, stride: ys },
            u: Plane { data: u.get(at(us)..)?, stride: us },
            v: Plane { data: v.get(at(vs)..)?, stride: vs },
            step,
            shift: (1, 1),
            wide: None,
            matrix: Matrix::guess(h),
            full: false,
        }
        .to_bgra(&mut out)?;
        Some((w as u32, h as u32, out))
    }

    /// A placa vai ler: o buffer só pode ser reescrito depois da cerca.
    fn read_by_gpu(&self, submitted: Submitted) {
        if let Submitted::Fence(fd) = submitted {
            // SAFETY: o descritor vale durante a chamada, e é duplicado aqui.
            let fence = unsafe { BorrowedFd::borrow_raw(fd) }.try_clone_to_owned().ok();
            if let Ok(mut r) = self.reading.lock() {
                *r = fence;
            }
        }
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        let fence = self.reading.get_mut().ok().and_then(Option::take).map_or(-1, IntoRawFd::into_raw_fd);
        // SAFETY: a imagem é solta uma vez, e a cerca passa a ser do leitor.
        unsafe { sys::AImage_deleteAsync(self.image, fence) };
        self.reader.out.fetch_sub(1, Ordering::AcqRel);
    }
}

struct Source {
    picture: Arc<Picture>,
    pool: PixelPool,
}

impl GpuFrameSource for Source {
    fn drawn(&self) {
        // O quadro pode ser trocado antes de a pintura ser enviada: o buffer fica seguro até lá.
        let picture = self.picture.clone();
        aylis_core::gpu::after_flush(move |s| picture.read_by_gpu(s));
    }

    fn download(&self) -> Option<Image> {
        self.picture.pixels(&self.pool).map(|(w, h, px)| Image::bgra_in(w, h, px, &self.pool))
    }
}

/// O quadro para o canvas em `gpu`: a textura no OpenGL, os pixels nos outros. `None`: a imagem veio
/// num arranjo que não se sabe ler.
pub(super) fn frame(picture: Arc<Picture>, time: f64, gpu: Option<GpuDevice>, pool: &PixelPool) -> Option<Frame> {
    if !matches!(gpu, Some(GpuDevice::OpenGl { .. })) {
        return picture.pixels(pool).map(|(w, h, px)| Frame::bgra_in(w, h, px, time, pool));
    }
    let (left, top, width, height) = picture.crop;
    let surface = GpuSurface::AndroidBuffer { id: crate::video::next_texture_id(), buffer: picture.buffer, width, height, left, top, buffer_width: picture.size.0, buffer_height: picture.size.1 };
    Some(Frame::texture(GpuFrame::new(surface, Source { picture, pool: pool.clone() }), time))
}
