//! Desenho na GPU no iOS: Skia com Metal, num `CAMetalLayer` posto por baixo do conteúdo da
//! view do winit.
//!
//! Antes, o iOS desenhava só na CPU, e o softbuffer (`backends/cg.rs`) alocava um buffer novo a
//! cada quadro, dizia idade 0 (sem repintar só o que mudou, sem as cópias da rolagem) e subia a
//! imagem inteira para o `CALayer`. Na tela 3x do iPhone isso deixava as listas e as transições
//! lentas. Aqui o Skia pinta na GPU (como o Flutter e o Compose fazem no iOS), guarda a imagem
//! do quadro anterior numa textura (repinta só o que mudou) e o quadro vai para a tela pelo
//! `presentDrawable` da fila do Metal.

use std::ffi::c_void;
use std::num::NonZeroU32;
use std::rc::Rc;

use aylis_core::{Color, RectF};
use aylis_skia::metal::MetalBackend as SkiaMetal;
use aylis_skia::{SkiaCanvas, SkiaRenderer};
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::msg_send;
use objc2_foundation::{CGPoint, CGRect, CGSize};
use winit::event_loop::ActiveEventLoop;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowAttributes};

use crate::Error;

// SAFETY: a assinatura é a do cabeçalho do Metal (`MTLDevice.h`): sem argumentos, devolve
// `id<MTLDevice>` com referência para quem chama (regra do `Create`), ou nulo.
#[link(name = "Metal", kind = "framework")]
unsafe extern "C" {
    fn MTLCreateSystemDefaultDevice() -> *mut AnyObject;
}

// Só liga o QuartzCore (o `CAMetalLayer` e o `CATransaction` são achados por nome).
#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {}

/// `MTLPixelFormatBGRA8Unorm`.
const BGRA8_UNORM: usize = 80;

pub(crate) struct MetalBackend {
    skia: SkiaMetal,
    /// `id<MTLDevice>`, `id<MTLCommandQueue>` e o `CAMetalLayer` (as três referências são nossas).
    device: *mut AnyObject,
    queue: *mut AnyObject,
    layer: *mut AnyObject,
    /// A view do winit (não é nossa: a janela a guarda).
    view: *mut AnyObject,
    /// O tamanho (pixels) com que o `CAMetalLayer` foi posto.
    size: (u32, u32),
    /// O próximo quadro repinta a janela inteira: um quadro foi pulado, e as áreas que o núcleo
    /// já deu por pintadas não chegaram à imagem guardada.
    full_next: bool,
    /// Os quadros enviados que leem texturas de fora (o vídeo direto): o `MTLCommandBuffer` (a
    /// referência é nossa) e o que as segura até ele terminar.
    in_flight: Vec<(*mut AnyObject, Vec<aylis_core::gpu::AfterFlush>)>,
    /// A janela vive tanto quanto a camada (e o quadro pulado pede outro por ela).
    _window: Rc<Window>,
}

/// Sem as animações implícitas do Core Animation (a camada mudaria de tamanho devagar).
fn without_animation(f: impl FnOnce()) {
    let Some(transaction) = AnyClass::get("CATransaction") else { return f() };
    // SAFETY: métodos de classe do `CATransaction`, sem argumentos de ponteiro; o `commit` fecha
    // o `begin` deste mesmo bloco.
    unsafe {
        let _: () = msg_send![transaction, begin];
        let _: () = msg_send![transaction, setDisableActions: Bool::YES];
    }
    f();
    // SAFETY: veja acima.
    unsafe {
        let _: () = msg_send![transaction, commit];
    }
}

pub(crate) fn create(event_loop: &ActiveEventLoop, attributes: WindowAttributes) -> Result<(Rc<Window>, MetalBackend), Error> {
    // O Metal primeiro e a janela por último: se algo faltar, nenhuma janela fica criada, e a
    // volta à CPU abre a única janela do app.
    let parts = MetalParts::new()?;
    // SAFETY: `device` e `queue` acabaram de ser criados (não nulos) e são do mesmo aparelho; o
    // Skia guarda as próprias referências (e é solto antes de `parts` num erro abaixo).
    let skia = unsafe { SkiaMetal::new(parts.device as *const c_void, parts.queue as *const c_void) }
        .ok_or("Metal: o Skia não criou o contexto")?;
    let window = Rc::new(event_loop.create_window(attributes)?);
    let view = match window.window_handle()?.as_raw() {
        RawWindowHandle::UiKit(h) => h.ui_view.as_ptr() as *mut AnyObject,
        _ => return Err("Metal: a janela não é uma UIView".into()),
    };
    let (device, queue, layer) = parts.into_raw();
    // SAFETY: `layer` é um `CAMetalLayer` nosso e `device`, um `MTLDevice` válido; `view` é a
    // `UIView` viva da janela (o `Rc<Window>` fica no backend), e o `layer` dela existe sempre.
    unsafe {
        let _: () = msg_send![layer, setDevice: device];
        let _: () = msg_send![layer, setPixelFormat: BGRA8_UNORM];
        let _: () = msg_send![layer, setOpaque: Bool::YES];
        // O quadro só é pintado (o Skia não lê a textura da tela): a mais rápida.
        let _: () = msg_send![layer, setFramebufferOnly: Bool::YES];
        // Por baixo das subviews (o teclado, o WebView, a acessibilidade): índice 0.
        let host: *mut AnyObject = msg_send![view, layer];
        let _: () = msg_send![host, insertSublayer: layer, atIndex: 0u32];
    }
    Ok((window.clone(), MetalBackend { skia, device, queue, layer, view, size: (0, 0), full_next: true, in_flight: Vec::new(), _window: window }))
}

/// O aparelho, a fila e a camada, soltos juntos se a criação parar no meio.
struct MetalParts {
    device: *mut AnyObject,
    queue: *mut AnyObject,
    layer: *mut AnyObject,
}

impl MetalParts {
    fn new() -> Result<Self, Error> {
        // SAFETY: função do Metal sem argumentos; devolve um objeto com referência nossa, ou nulo.
        let device = unsafe { MTLCreateSystemDefaultDevice() };
        if device.is_null() {
            return Err("Metal: sem aparelho (MTLCreateSystemDefaultDevice)".into());
        }
        let mut parts = MetalParts { device, queue: std::ptr::null_mut(), layer: std::ptr::null_mut() };
        // SAFETY: `device` é um `MTLDevice` válido; `newCommandQueue` devolve referência nossa.
        parts.queue = unsafe { msg_send![device, newCommandQueue] };
        if parts.queue.is_null() {
            return Err("Metal: sem fila de comandos".into());
        }
        let class = AnyClass::get("CAMetalLayer").ok_or("Metal: sem a classe CAMetalLayer")?;
        // SAFETY: `+new` de uma classe do Core Animation: devolve referência nossa, ou nulo.
        parts.layer = unsafe { msg_send![class, new] };
        if parts.layer.is_null() {
            return Err("Metal: sem o CAMetalLayer".into());
        }
        Ok(parts)
    }

    /// O aparelho, a fila e a camada, sem soltá-los (passam a ser do `MetalBackend`).
    fn into_raw(self) -> (*mut AnyObject, *mut AnyObject, *mut AnyObject) {
        let raw = (self.device, self.queue, self.layer);
        std::mem::forget(self);
        raw
    }
}

impl Drop for MetalParts {
    fn drop(&mut self) {
        // SAFETY: cada ponteiro não nulo tem uma referência nossa (de `new`/`newCommandQueue`/
        // `MTLCreateSystemDefaultDevice`), solta uma vez só.
        unsafe {
            for object in [self.layer, self.queue, self.device] {
                if !object.is_null() {
                    let _: () = msg_send![object, release];
                }
            }
        }
    }
}

impl MetalBackend {
    /// Põe o `CAMetalLayer` do tamanho da view, com `width` × `height` pixels.
    fn fit(&mut self, width: u32, height: u32) {
        if self.size == (width, height) {
            return;
        }
        self.size = (width, height);
        let (layer, view) = (self.layer, self.view);
        // SAFETY: `layer` é o nosso `CAMetalLayer` e `view`, a `UIView` viva da janela (o
        // `Rc<Window>` fica no backend).
        without_animation(|| unsafe {
            let bounds: CGRect = msg_send![view, bounds];
            let frame = CGRect::new(CGPoint::new(0.0, 0.0), bounds.size);
            let _: () = msg_send![layer, setFrame: frame];
            if bounds.size.width > 0.0 {
                let _: () = msg_send![layer, setContentsScale: width as f64 / bounds.size.width];
            }
            let _: () = msg_send![layer, setDrawableSize: CGSize::new(width as f64, height as f64)];
        });
    }

    /// Solta as texturas dos quadros que a placa já leu (`all`: espera e solta todas).
    fn release_finished(&mut self, all: bool) {
        /// `MTLCommandBufferStatusCompleted`; acima dele, só o erro.
        const COMPLETED: usize = 4;
        let mut waiting = Vec::new();
        for (buffer, held) in std::mem::take(&mut self.in_flight) {
            // SAFETY: `buffer` é um `MTLCommandBuffer` já enviado, retido em `draw` e solto aqui.
            unsafe {
                if all {
                    let _: () = msg_send![buffer, waitUntilCompleted];
                }
                let status: usize = msg_send![buffer, status];
                if !all && status < COMPLETED {
                    waiting.push((buffer, held));
                    continue;
                }
                let _: () = msg_send![buffer, release];
            }
            for f in held {
                f(aylis_core::gpu::Submitted::Finished);
            }
        }
        self.in_flight = waiting;
    }

    #[allow(clippy::type_complexity, clippy::too_many_arguments)]
    pub(crate) fn draw(
        &mut self,
        renderer: &SkiaRenderer,
        (width, height): (NonZeroU32, NonZeroU32),
        scale: f32,
        background: Color,
        parts: Option<(&[aylis_core::ScrollMove], &[RectF])>,
        paint: impl FnOnce(&mut SkiaCanvas<'_>, Option<&[RectF]>),
        _capture: bool,
    ) -> Result<Option<Vec<u8>>, Error> {
        self.fit(width.get(), height.get());
        self.release_finished(false);
        let full = std::mem::take(&mut self.full_next);
        let parts = parts.filter(|_| !full && self.skia.keeps_image(width.get(), height.get()));
        // Quadro que não sai (sem quadro livre, com o app indo para o fundo, ou o Skia que
        // falhou) é pulado, não erro: um erro no desenho fecha o app. O seguinte repinta tudo.
        let shown = objc2::rc::autoreleasepool(|_| {
            // Espera um dos (três) quadros da camada ficar livre: é o ritmo da tela.
            // SAFETY: `layer` é o nosso `CAMetalLayer`, com aparelho e formato postos.
            let drawable: *mut AnyObject = unsafe { msg_send![self.layer, nextDrawable] };
            if drawable.is_null() {
                return false;
            }
            // SAFETY: `drawable` não é nulo e vive até o fim deste `autoreleasepool`.
            let texture: *mut AnyObject = unsafe { msg_send![drawable, texture] };
            if texture.is_null() {
                return false;
            }
            // SAFETY: `texture` é a textura BGRA8 do quadro, do mesmo aparelho do contexto do Skia.
            let done = unsafe { self.skia.render_parts(renderer, texture as *const c_void, width.get(), height.get(), scale, background, parts, paint) };
            if done.is_none() {
                return false;
            }
            // SAFETY: `queue` é a nossa `MTLCommandQueue`; o buffer é autoliberado (deste pool),
            // e `drawable` segue vivo até o `commit`.
            unsafe {
                let buffer: *mut AnyObject = msg_send![self.queue, commandBuffer];
                if buffer.is_null() {
                    return false;
                }
                let _: () = msg_send![buffer, presentDrawable: drawable];
                let _: () = msg_send![buffer, commit];
                // Este buffer vem depois do que o Skia enviou, na mesma fila: concluído, a placa já
                // leu as texturas do quadro.
                let held = self.skia.take_held();
                if !held.is_empty() {
                    let _: *mut AnyObject = msg_send![buffer, retain];
                    self.in_flight.push((buffer, held));
                }
            }
            true
        });
        if !shown {
            self.full_next = true;
            self._window.request_redraw();
        }
        Ok(None)
    }
}

impl Drop for MetalBackend {
    fn drop(&mut self) {
        self.release_finished(true);
        self.skia.abandon();
        // SAFETY: as três referências são nossas (de `create`), soltas uma vez só; a camada sai
        // da view antes.
        unsafe {
            let _: () = msg_send![self.layer, removeFromSuperlayer];
            let _: () = msg_send![self.layer, release];
            let _: () = msg_send![self.queue, release];
            let _: () = msg_send![self.device, release];
        }
    }
}
