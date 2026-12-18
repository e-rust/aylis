//! O GIF e o WebP animados para desenhar pelo código, dentro de uma pintura do app.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use aylis_core::{Canvas, Image, PaintCtx, RectF, SizeF, Ui};

use super::Animation;

/// Um GIF ou um WebP animado que o app desenha onde quiser, no `on_paint` de um controle ou no
/// [`Memo::paint_under_text`](crate::Memo::paint_under_text) (o efeito numa palavra). Para só
/// mostrar a animação na tela, use o `Image` com `animate`.
///
/// Os quadros são decodificados aqui, com o limite de memória do `Image`. Desenhar pede a pintura
/// na hora do próximo quadro: sem ser desenhado, não gasta nada. No mesmo quadro da tela, dá para
/// desenhá-lo em vários lugares, todos no mesmo ponto da animação.
///
/// O `clone` é outra animação do mesmo arquivo, do começo e com o relógio dela (uma por tecla
/// digitada), e reaproveita os quadros já decodificados. Uma imagem parada também vale: desenha
/// sempre igual.
pub struct AnimatedImage {
    source: Image,
    /// `None`: ainda não aberta, ou parada (veja `still`).
    animation: RefCell<Option<Animation>>,
    still: Cell<bool>,
    once: bool,
    /// Todos os quadros, depois da primeira volta de qualquer um dos clones.
    shared: Rc<RefCell<Option<Vec<(Image, f64)>>>>,
}

impl Clone for AnimatedImage {
    fn clone(&self) -> Self {
        Self { source: self.source.clone(), animation: RefCell::new(None), still: self.still.clone(), once: self.once, shared: self.shared.clone() }
    }
}

impl AnimatedImage {
    pub fn new(image: Image) -> Self {
        Self { source: image, animation: RefCell::new(None), still: Cell::new(false), once: false, shared: Rc::default() }
    }

    /// Dos bytes de um arquivo (`include_bytes!`, um download).
    pub fn from_bytes(bytes: impl Into<Vec<u8>>) -> Self {
        Self::new(Image::encoded(bytes.into()))
    }

    /// De um arquivo do projeto (`assets/images/fogo.gif`); `None` se ele não existe.
    pub fn from_asset(ui: &Ui, path: &str) -> Option<Self> {
        let bytes = ui.services().resources.as_ref()?.read(path)?;
        Some(Self::new(Image::shared_file(path, bytes)))
    }

    /// Toca uma vez só, mesmo que o arquivo peça mais, e some ao acabar.
    pub fn once(mut self) -> Self {
        self.once = true;
        self.restart();
        self
    }

    /// Volta ao começo na próxima vez que for desenhado.
    pub fn restart(&self) {
        *self.animation.borrow_mut() = None;
    }

    /// A animação acabou (só a [`once`](Self::once) e a de arquivo com número de voltas acabam).
    pub fn finished(&self) -> bool {
        self.animation.borrow().as_ref().is_some_and(|a| a.stopped)
    }

    /// O tamanho em pixels; `None` se o arquivo não dá para ler.
    pub fn size(&self) -> Option<SizeF> {
        if let Some(size) = self.source.known_size() {
            return Some(size);
        }
        let aylis_core::ImageSource::Encoded(bytes) = self.source.source() else { return None };
        let (w, h) = ::image::ImageReader::new(std::io::Cursor::new(&bytes[..])).with_guessed_format().ok()?.into_dimensions().ok()?;
        Some(SizeF::new(w as f32, h as f32))
    }

    /// O quadro da hora desta pintura (e o pedido da pintura do próximo); `None` depois do fim da
    /// que toca [`once`](Self::once). No designer, fica no primeiro.
    pub fn frame(&self, ctx: &PaintCtx<'_>) -> Option<Image> {
        if ctx.design || self.still.get() {
            return Some(self.source.clone());
        }
        let mut slot = self.animation.borrow_mut();
        if slot.is_none() {
            let ready = self.shared.borrow().clone();
            *slot = match ready {
                Some(frames) => Animation::of_frames(&self.source, frames),
                None => Animation::new(&self.source),
            };
            if self.once {
                slot.iter_mut().for_each(|a| a.plays_left = Some(1));
            }
        }
        let Some(animation) = slot.as_mut() else {
            self.still.set(true);
            return Some(self.source.clone());
        };
        let (frame, next) = animation.frame_at(ctx.time);
        if animation.complete && self.shared.borrow().is_none() {
            *self.shared.borrow_mut() = Some(animation.frames.clone());
        }
        if let Some(at) = next {
            ctx.request_frame_at(at);
        }
        (!self.once || !animation.stopped).then_some(frame)
    }

    /// Desenha o quadro de agora em `dest`, esticado nele, com a opacidade `opacity` (0 a 1).
    pub fn draw(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, dest: RectF, opacity: f32) {
        let Some(frame) = self.frame(ctx) else { return };
        if let Some(size) = canvas.image_size(&frame) {
            canvas.draw_image(&frame, RectF::new(0.0, 0.0, size.width, size.height), dest, opacity);
        }
    }
}
