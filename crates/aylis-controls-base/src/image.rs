//! Imagem.

use std::cell::{Cell, RefCell};

use aylis_core::{Canvas, Color, Component, ComponentId, ControlBase, CursorShape, EventArgs, EventCtx, GestureEvent, Image, ImageFit, MethodInfo, PaintCtx, PointF, PointerButton, PointerEvent, PointerKind, PropEnum, PropKind, PropValue, RectF, Stroke, Ui, WheelEvent, properties};

use crate::leaf_control;

#[path = "animated_image.rs"]
mod animated;
pub use animated::AnimatedImage;

/// O registro de um ponto (o `to_image` e o `to_view` do [`ImageView`]).
pub const IMAGE_POINT: aylis_core::RecordInfo = aylis_core::RecordInfo { name: "ImagePoint", fields: &[("x", PropKind::Float), ("y", PropKind::Float)] };

/// O registro do lugar da imagem no controle (o `image_rect` do [`ImageView`]).
pub const IMAGE_RECT: aylis_core::RecordInfo =
    aylis_core::RecordInfo { name: "ImageRect", fields: &[("x", PropKind::Float), ("y", PropKind::Float), ("width", PropKind::Float), ("height", PropKind::Float)] };

/// O registro do zoom e do deslocamento (o `view` do [`ImageView`]).
pub const IMAGE_VIEW: aylis_core::RecordInfo =
    aylis_core::RecordInfo { name: "ImageViewport", fields: &[("zoom", PropKind::Float), ("x", PropKind::Float), ("y", PropKind::Float)] };

/// A vista de uma imagem ampliada ([`ImageView::view`]): um ponto `p` do controle, sem zoom,
/// aparece em `offset + p * zoom`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageViewport {
    /// 1 = a imagem como o `fit` a põe.
    pub zoom: f32,
    /// Quanto a vista andou, em pontos do controle (`x` negativo: para a esquerda).
    pub offset: PointF,
}

/// O que não sai da área ao mover a imagem ampliada (o `zoom_bounds` do [`ImageView`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ZoomBounds {
    /// O controle inteiro: as faixas vazias do `contain` também andam.
    #[default]
    Control,
    /// Só a imagem: no eixo em que ela é maior que o controle, encosta na borda, sem abrir vão;
    /// no eixo em que ainda cabe, fica onde o `fit` a põe (no meio, no `contain`).
    Image,
}

impl PropEnum for ZoomBounds {
    const NAMES: &'static [&'static str] = &["control", "image"];

    fn from_index(index: usize) -> Option<Self> {
        [Self::Control, Self::Image].get(index).copied()
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// O zoom de cada unidade do delta da roda, com o `wheel_zoom`: um dente (100) dá uns 20%, e o
/// touchpad, que manda deltas pequenos, amplia aos poucos.
const WHEEL_ZOOM: f32 = 1.0018;
/// O zoom de cada dente do Ctrl+roda, sem o `wheel_zoom`.
const CTRL_WHEEL_ZOOM: f32 = 1.1;
/// Quanto o mouse anda, apertado, até deixar de ser um clique.
const DRAG_START: f32 = 4.0;

/// O que o desenho por cima da imagem ([`ImageView::set_overlay`]) sabe do espaço dela.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageSpace {
    /// O tamanho da imagem, em pixels dela: o desenho vai de (0, 0) a ele.
    pub size: aylis_core::SizeF,
    /// Quantos pontos da tela tem um pixel da imagem, na horizontal e na vertical (só o
    /// `stretch` faz os dois diferentes).
    pub scale: PointF,
    /// A parte da imagem à vista, em pixels dela: o que está fora pode ficar sem desenhar.
    pub visible: RectF,
}

impl ImageSpace {
    /// A medida, em pixels da imagem, que sai com `points` pontos na tela: a espessura de uma
    /// linha ou o tamanho de uma alça que não crescem com o zoom.
    pub fn points(&self, points: f32) -> f32 {
        points / self.scale.x.min(self.scale.y).max(f32::EPSILON)
    }
}

type OverlayFn = dyn Fn(&mut dyn Canvas, &PaintCtx<'_>, &ImageSpace);

/// Mostra uma imagem do aplicativo (`image: "assets/images/logo.png"`, lida pelo serviço
/// de recursos do projeto) ou uma [`Image`] definida por código ([`set_picture`]). Um arquivo
/// do disco ou bytes na memória (a capa de uma música) vêm pelo código:
/// [`ImageView::set_image_file`] e [`ImageView::set_image_bytes`] (decidido em 21/11: o form
/// não aponta para uma pasta da máquina de quem desenhou).
///
/// Na IDE (modo de design), sem imagem, mostra um contorno tracejado para ser encontrada.
///
/// A imagem que não existe ou não abre dispara o `on_error` com o caminho dela (vazio: a posta
/// pelo código), uma vez por imagem, quando o controle aparece; a do `fallback_image`, se houver,
/// entra no lugar.
///
/// Com `zoomable` (decidido em 14/11; desligado para o ícone e o logo não reagirem), a pinça
/// amplia de 1x ao `max_zoom` em volta dos dedos e os dois dedos arrastam; ampliada, um dedo
/// também arrasta (sem ampliar, o arrasto vai para a rolagem de fora), e o Ctrl+roda amplia em
/// volta do ponteiro. Para o mouse, desligados: o `wheel_zoom` (a roda sem o Ctrl) e o
/// `drag_pan` (o botão esquerdo arrasta, e dois cliques voltam à imagem inteira).
///
/// O código lê e muda a vista com [`ImageView::view`], [`ImageView::set_view`] e
/// [`ImageView::zoom_at`], também com o `zoomable` desligado: a tela em que o arrasto desenha
/// fica com o mouse e move a vista ela mesma. Trocar a imagem mantém o zoom.
///
/// Com `animate` (desligado: um GIF de um form existente continua parado no primeiro quadro),
/// o GIF e o WebP animados tocam com os quadros e as esperas do arquivo, iguais nos três
/// renderizadores (os quadros são decodificados aqui, sob demanda). Os quadros ficam na memória
/// até 32 MB por imagem; acima disso, cada volta decodifica de novo. O relógio anda só com o
/// controle pintado: escondido (ou a janela minimizada), não gasta nada.
///
/// O app desenha por cima, em pixels da imagem, com o [`ImageView::set_overlay`] (a marcação de
/// uma foto, as caixas de um detector), e o desenho segue o `fit`, o zoom e o deslocamento. Para
/// pôr componentes por cima ou achar o pixel de um clique: `image_rect`, `to_image` e `to_view`,
/// com o `on_transform` avisando do zoom e do deslocamento.
///
/// [`set_picture`]: ImageView::set_picture
pub struct ImageView {
    pub base: ControlBase,
    /// Caminho do arquivo, relativo à pasta do projeto (só os do projeto; um do disco, pelo
    /// [`ImageView::set_image_file`]).
    pub image: String,
    /// A imagem do app mostrada quando não há `image` ou quando ela não abre (a silhueta de quem
    /// não tem foto); vazio: nada aparece.
    pub fallback_image: String,
    /// Como a imagem ocupa o controle: `contain` (inteira, mantendo a proporção), `cover`
    /// (cobre, cortando as bordas), `stretch` (estica), `center` ou `original` (tamanho real).
    pub fit: ImageFit,
    /// Arredonda os cantos (recorta a imagem).
    pub radius: f32,
    /// A pinça amplia e o dedo arrasta a imagem ampliada.
    pub zoomable: bool,
    /// Com `zoomable`: a roda do mouse amplia em volta do ponteiro sem o Ctrl (o que está em
    /// volta não rola com o mouse em cima da imagem).
    pub wheel_zoom: bool,
    /// Com `zoomable`: o botão esquerdo do mouse arrasta a imagem ampliada, e dois cliques
    /// voltam à imagem inteira.
    pub drag_pan: bool,
    /// A maior ampliação (5 = cinco vezes).
    pub max_zoom: f32,
    /// O que não sai da área ao mover: `control` (as faixas vazias do `contain` andam junto) ou
    /// `image` (sem vão nas bordas, e no meio enquanto couber).
    pub zoom_bounds: ZoomBounds,
    /// Toca o GIF e o WebP animados (desligado: o primeiro quadro).
    pub animate: bool,
    /// `fast`: a imagem reduzida sai pelo filtro linear, mais barato e serrilhado na redução
    /// forte; `auto` (o padrão) segue o `image_quality` do form.
    pub image_quality: aylis_core::ImageQuality,
    /// A animação da imagem de agora (`None`: parada ou não animada).
    animation: RefCell<Option<Animation>>,
    /// A imagem que já se sabe não ser animada (o id), para não conferir de novo a cada quadro.
    still: Cell<Option<u64>>,
    /// A ampliação de agora (1 = sem; 0 vale 1) e o deslocamento da imagem ampliada.
    zoom: Cell<f32>,
    offset: Cell<PointF>,
    /// O arrasto do mouse em curso (`drag_pan`): onde apertou e o deslocamento de então.
    drag: Option<(PointF, PointF)>,
    /// O último aperto virou arrasto: o soltar não é um clique.
    dragged: bool,
    /// O cursor do app, enquanto a mão do `drag_pan` está no lugar dele.
    app_cursor: Option<CursorShape>,
    /// Imagem definida por código: tem prioridade sobre `image`.
    picture: Option<Image>,
    /// Último arquivo lido: (caminho, imagem).
    loaded: RefCell<Option<(String, Option<Image>)>>,
    /// O tamanho da última imagem pintada (e o id dela): o de um arquivo só o canvas sabe.
    painted: Cell<Option<(u64, aylis_core::SizeF)>>,
    /// O desenho do app por cima da imagem.
    overlay: Option<Box<OverlayFn>>,
    /// A `fallback_image` lida: (caminho, imagem).
    fallback: RefCell<Option<(String, Option<Image>)>>,
    /// A imagem que falhou e já foi avisada no `on_error`: o caminho, ou o id da posta pelo código.
    failed: RefCell<Option<(String, u64)>>,
}

impl Default for ImageView {
    fn default() -> Self {
        Self {
            base: ControlBase::default(),
            image: String::new(),
            fallback_image: String::new(),
            fit: ImageFit::default(),
            radius: 0.0,
            zoomable: false,
            wheel_zoom: false,
            drag_pan: false,
            max_zoom: 5.0,
            zoom_bounds: ZoomBounds::default(),
            animate: false,
            image_quality: Default::default(),
            animation: RefCell::default(),
            still: Cell::default(),
            zoom: Cell::default(),
            offset: Cell::default(),
            drag: None,
            dragged: false,
            app_cursor: None,
            picture: None,
            loaded: RefCell::default(),
            painted: Cell::default(),
            overlay: None,
            fallback: RefCell::default(),
            failed: RefCell::default(),
        }
    }
}

impl ImageView {
    pub fn new(path: impl Into<String>) -> Self {
        Self { image: path.into(), ..Default::default() }
    }

    /// Mostra uma imagem criada por código (gerada, baixada, um quadro de vídeo).
    pub fn set_picture(&mut self, picture: Option<Image>) {
        self.picture = picture;
    }

    pub fn picture(&self) -> Option<&Image> {
        self.picture.as_ref()
    }

    /// A imagem mostrada agora (a definida por código ou a do arquivo), fora da pintura: o
    /// `Clipboard` copia esta.
    pub fn current_image(&self, ui: &aylis_core::Ui) -> Option<Image> {
        if let Some(p) = &self.picture {
            return Some(p.clone());
        }
        if let Some((_, image)) = self.loaded.borrow().as_ref().filter(|(path, _)| *path == self.image) {
            return image.clone();
        }
        (!self.image.is_empty()).then(|| ui.services().resources.as_ref()?.read(&self.image).map(|b| Image::shared_file(&self.image, b))).flatten()
    }

    /// Mostra um arquivo do disco (ou um `memory:/` do [`aylis_core::files`]) no lugar do
    /// `image`. Erro: o arquivo não abre.
    pub fn set_image_file(ui: &mut Ui, id: ComponentId, path: &str) -> Result<(), String> {
        let bytes = aylis_core::files::read(path).map_err(|e| format!("{path}: {e}"))?;
        Self::set_image_bytes(ui, id, bytes);
        Ok(())
    }

    /// Mostra uma imagem de bytes (PNG, JPEG, GIF, BMP: a capa embutida num MP3, uma foto
    /// baixada) no lugar do `image`. Vazio: volta ao `image`.
    pub fn set_image_bytes(ui: &mut Ui, id: ComponentId, bytes: Vec<u8>) {
        if let Some(v) = ui.get_mut::<ImageView>(id) {
            v.picture = picture_of(bytes);
        }
    }

    /// A cor dominante da imagem mostrada ([`aylis_core::image::dominant_color`]): o fundo que
    /// segue a capa. `None` sem imagem ou com um arquivo que não decodifica.
    pub fn dominant_color(ui: &Ui, id: ComponentId) -> Option<Color> {
        dominant_of(&ui.get::<ImageView>(id)?.current_image(ui)?)
    }

    /// O desenho do app por cima da imagem, em pixels dela: (0, 0) é o canto de cima, à esquerda,
    /// e o canvas já vem recortado no controle e com o `fit`, o zoom e o deslocamento de agora.
    /// O `ctx` é o da pintura (o tema, o tempo); o `rect` dele continua o do controle. Roda a cada
    /// pintura com imagem; mudou o que ele desenha, peça a repintura (`ui.damage(id)`).
    pub fn set_overlay(ui: &mut Ui, id: ComponentId, paint: impl Fn(&mut dyn Canvas, &PaintCtx<'_>, &ImageSpace) + 'static) {
        if let Some(v) = ui.get_mut::<ImageView>(id) {
            v.overlay = Some(Box::new(paint));
            ui.damage(id);
        }
    }

    /// Tira o desenho do [`set_overlay`](Self::set_overlay).
    pub fn clear_overlay(ui: &mut Ui, id: ComponentId) {
        if let Some(v) = ui.get_mut::<ImageView>(id) {
            v.overlay = None;
            ui.damage(id);
        }
    }

    /// Onde a imagem inteira está agora, nas coordenadas do controle, com o `fit`, o zoom e o
    /// deslocamento; passa das bordas quando uma parte fica cortada. `None` sem imagem.
    pub fn image_rect(ui: &Ui, id: ComponentId) -> Option<RectF> {
        ui.get::<ImageView>(id)?.placed(ui).map(|(rect, _)| rect)
    }

    /// O ponto `p` do controle em pixels da imagem (pode cair fora dela). `None` sem imagem.
    pub fn to_image(ui: &Ui, id: ComponentId, p: PointF) -> Option<PointF> {
        ui.get::<ImageView>(id)?.point_to_image(ui, p)
    }

    /// O pixel `p` da imagem nas coordenadas do controle. `None` sem imagem.
    pub fn to_view(ui: &Ui, id: ComponentId, p: PointF) -> Option<PointF> {
        ui.get::<ImageView>(id)?.point_to_view(ui, p)
    }

    /// O zoom e o deslocamento de agora. `None`: `id` não é um `Image`.
    pub fn view(ui: &Ui, id: ComponentId) -> Option<ImageViewport> {
        Some(ui.get::<ImageView>(id)?.viewport(ui))
    }

    /// Muda o zoom (de 1 ao `max_zoom`) e o deslocamento, cortado para a imagem não sair da área
    /// (o `zoom_bounds`). `set_view(ui, id, 1.0, PointF::ZERO)` volta à imagem inteira.
    pub fn set_view(ui: &mut Ui, id: ComponentId, zoom: f32, offset: PointF) {
        let _ = ui.invoke(id, "set_view", &[zoom.into(), offset.x.into(), offset.y.into()]);
    }

    /// Muda o zoom (de 1 ao `max_zoom`) com o ponto `at` do controle parado no lugar.
    pub fn zoom_at(ui: &mut Ui, id: ComponentId, zoom: f32, at: PointF) {
        let _ = ui.invoke(id, "zoom_at", &[zoom.into(), at.x.into(), at.y.into()]);
    }

    fn point_to_image(&self, ui: &Ui, p: PointF) -> Option<PointF> {
        let (r, size) = self.placed(ui)?;
        Some(PointF::new((p.x - r.x) * size.width / r.width, (p.y - r.y) * size.height / r.height))
    }

    fn point_to_view(&self, ui: &Ui, p: PointF) -> Option<PointF> {
        let (r, size) = self.placed(ui)?;
        Some(PointF::new(r.x + p.x * r.width / size.width, r.y + p.y * r.height / size.height))
    }

    /// Onde a imagem inteira está no controle e o tamanho dela em pixels.
    fn placed(&self, ui: &Ui) -> Option<(RectF, aylis_core::SizeF)> {
        let size = self.image_size(ui)?;
        let (src, dest) = self.destination(size, self.area());
        if src.width <= 0.0 || src.height <= 0.0 || dest.width <= 0.0 || dest.height <= 0.0 {
            return None;
        }
        Some((whole_image(size, src, dest), size))
    }

    /// O controle, nas coordenadas dele.
    fn area(&self) -> RectF {
        let b = self.base.bounds();
        RectF::new(0.0, 0.0, b.width, b.height)
    }

    /// O tamanho da imagem mostrada, em pixels dela.
    fn image_size(&self, ui: &Ui) -> Option<aylis_core::SizeF> {
        let image = self.current_image(ui)?;
        let known = image.known_size().or_else(|| self.painted.get().filter(|(id, _)| *id == image.id()).map(|(_, s)| s));
        // Ainda não pintada: o tamanho do cabeçalho do arquivo, sem decodificar.
        known.or_else(|| {
            let aylis_core::ImageSource::Encoded(bytes) = image.source() else { return None };
            let (w, h) = ::image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_dimensions().ok()?;
            Some(aylis_core::SizeF::new(w as f32, h as f32))
        })
    }

    /// A parte da imagem desenhada e onde, no controle `r`, com o `fit`, o zoom e o deslocamento.
    fn destination(&self, size: aylis_core::SizeF, r: RectF) -> (RectF, RectF) {
        let (src, dest) = self.fit.place(size, r);
        // Ampliada (`zoomable`): o destino cresce a partir do canto, deslocado.
        let z = self.zoom();
        if z <= 1.0 {
            return (src, dest);
        }
        // Cortado aqui: o controle pode ter mudado de tamanho, ou a imagem, de proporção.
        let o = self.clamped(z, self.offset.get(), Some(dest), r);
        (src, RectF::new(r.x + o.x + (dest.x - r.x) * z, r.y + o.y + (dest.y - r.y) * z, dest.width * z, dest.height * z))
    }

    /// O deslocamento dentro do `zoom_bounds`, com a imagem, sem zoom, em `dest` (`None`: ainda
    /// sem o tamanho dela) no controle `r`.
    fn clamped(&self, z: f32, offset: PointF, dest: Option<RectF>, r: RectF) -> PointF {
        if z <= 1.0 {
            return PointF::ZERO;
        }
        match (self.zoom_bounds, dest) {
            (ZoomBounds::Image, Some(d)) => {
                PointF::new(clamp_axis(z, offset.x, d.x - r.x, d.width, r.width), clamp_axis(z, offset.y, d.y - r.y, d.height, r.height))
            }
            _ => PointF::new(offset.x.clamp(r.width - r.width * z, 0.0), offset.y.clamp(r.height - r.height * z, 0.0)),
        }
    }

    /// O zoom e o deslocamento que valem agora.
    fn viewport(&self, ui: &Ui) -> ImageViewport {
        let zoom = self.zoom();
        let offset = if zoom <= 1.0 { PointF::ZERO } else { self.clamped(zoom, self.offset.get(), self.unzoomed(ui), self.area()) };
        ImageViewport { zoom, offset }
    }

    /// Onde a imagem fica sem zoom, no controle.
    fn unzoomed(&self, ui: &Ui) -> Option<RectF> {
        self.image_size(ui).map(|size| self.fit.place(size, self.area()).1)
    }

    /// Grava o zoom e o deslocamento, nos limites; mudou algo: repinta e avisa (o
    /// `on_transform`).
    fn change_view(&mut self, ctx: &mut EventCtx<'_>, zoom: f32, offset: PointF) {
        let old = self.viewport(ctx.ui);
        let mut zoom = zoom.clamp(1.0, self.max_zoom.max(1.0));
        // Reduzir de volta para na imagem inteira, sem o resto das contas (ao ampliar, não: o
        // passo do touchpad pode ser menor que isso).
        if zoom < 1.001 && zoom < old.zoom {
            zoom = 1.0;
        }
        self.zoom.set(zoom);
        self.offset.set(self.clamped(zoom, offset, self.unzoomed(ctx.ui), self.area()));
        self.update_cursor();
        ctx.repaint();
        if self.viewport(ctx.ui) != old {
            ctx.fire("on_transform", EventArgs::None);
        }
    }

    /// Muda o zoom com o ponto `at` do controle no lugar, e anda `pan`.
    fn change_zoom(&mut self, ctx: &mut EventCtx<'_>, zoom: f32, at: PointF, pan: PointF) {
        let old = self.viewport(ctx.ui);
        let zoom = zoom.clamp(1.0, self.max_zoom.max(1.0));
        let (o, k) = (old.offset, zoom / old.zoom);
        self.change_view(ctx, zoom, PointF::new(at.x - (at.x - o.x) * k + pan.x, at.y - (at.y - o.y) * k + pan.y));
    }

    /// O botão esquerdo do mouse arrasta agora?
    fn can_drag(&self) -> bool {
        self.zoomable && self.drag_pan && self.zoom() > 1.0
    }

    /// A mão no cursor enquanto dá para arrastar; depois, o cursor do app volta.
    fn update_cursor(&mut self) {
        if self.can_drag() {
            if self.app_cursor.is_none() {
                self.app_cursor = Some(self.base.cursor());
            }
            self.base.set_cursor(if self.drag.is_some() { CursorShape::Grabbing } else { CursorShape::Grab });
        } else if let Some(cursor) = self.app_cursor.take() {
            self.base.set_cursor(cursor);
        }
    }

    fn zoom(&self) -> f32 {
        self.zoom.get().max(1.0)
    }

    /// O quadro de agora de uma imagem animada (com `animate`), e o pedido da pintura na hora
    /// do próximo; a própria imagem nos outros casos.
    fn frame_of(&self, image: Image, ctx: &PaintCtx<'_>) -> Image {
        if !self.animate || ctx.design || self.still.get() == Some(image.id()) {
            return image;
        }
        let mut slot = self.animation.borrow_mut();
        if slot.as_ref().is_none_or(|a| a.source.id() != image.id()) {
            *slot = Animation::new(&image);
            if slot.is_none() {
                self.still.set(Some(image.id()));
                return image;
            }
        }
        let Some(animation) = slot.as_mut() else { return image };
        let (frame, next) = animation.frame_at(ctx.time);
        if let Some(at) = next {
            ctx.request_frame_at(at);
        }
        frame
    }

    /// Avisa (o `on_error`) da imagem que não abriu, uma vez. O evento sai depois da pintura.
    fn report_failure(&self, ctx: &PaintCtx<'_>) {
        let key = match &self.picture {
            Some(p) => (String::new(), p.id()),
            None => (self.image.clone(), 0),
        };
        if self.failed.borrow().as_ref() == Some(&key) {
            return;
        }
        let (id, path) = (ctx.id, key.0.clone());
        *self.failed.borrow_mut() = Some(key);
        ctx.ui.poster().post(move |ui| {
            if ui.contains(id) {
                ui.fire(id, "on_error", &EventArgs::Text(path));
            }
        });
    }

    /// A `fallback_image`, lida uma vez.
    fn fallback(&self, ctx: &PaintCtx<'_>) -> Option<Image> {
        if self.fallback_image.is_empty() {
            return None;
        }
        let mut read = self.fallback.borrow_mut();
        if read.as_ref().is_none_or(|(path, _)| *path != self.fallback_image) {
            *read = Some((self.fallback_image.clone(), ctx.resource_image(&self.fallback_image)));
        }
        read.as_ref().and_then(|(_, image)| image.clone())
    }

    fn current(&self, ctx: &PaintCtx<'_>) -> Option<Image> {
        if let Some(p) = &self.picture {
            return Some(p.clone());
        }
        if self.image.is_empty() {
            return None;
        }
        let mut loaded = self.loaded.borrow_mut();
        if loaded.as_ref().is_none_or(|(path, _)| *path != self.image) {
            // O PNG de 16 bits (a imagem médica, a fotografia) é lido com os 16 bits: com a saída
            // de 10 bits ou a HDR (`color_output` do form), os tons chegam à tela.
            let image = ctx.resource(&self.image).map(|bytes| deep_png(&bytes).unwrap_or_else(|| Image::shared_file(&self.image, bytes)));
            // Não achou: o aviso, uma vez por caminho, no app compilado para depurar (o que a
            // IDE roda). Antes ficava vazio sem dizer nada (o relatório do player de música).
            if image.is_none() && !ctx.design && cfg!(debug_assertions) {
                let hint = if std::path::Path::new(&self.image).is_absolute() { " (um caminho do disco vai pelo set_image_file)" } else { "" };
                aylis_core::stderr_line!("aylis: aviso: Image: o arquivo {} não está no projeto{hint}", self.image);
            }
            *loaded = Some((self.image.clone(), image));
        }
        loaded.as_ref().and_then(|(_, image)| image.clone())
    }
}

/// A imagem mostrada, para quem lê ao vivo (o `source` do `FaceDetector`).
impl aylis_core::providers::FrameProvider for ImageView {
    fn current_image(&self, ui: &Ui) -> Option<Image> {
        ImageView::current_image(self, ui)
    }
}

impl Component for ImageView {
    leaf_control!("Image");

    fn provided(&self) -> Option<aylis_core::providers::Provided<'_>> {
        Some(aylis_core::providers::Provided::Frames(self))
    }

    // Sem fundo: o `fill` próprio vira o fundo do controle.
    fn transparent_background(&self) -> bool {
        true
    }

    properties! {
        image: String => "Appearance",
        fallback_image: String => "Appearance",
        fit: ImageFit => "Appearance",
        radius: f32 => "Appearance",
        zoomable: bool => "Behavior",
        wheel_zoom: bool => "Behavior",
        drag_pan: bool => "Behavior",
        max_zoom: f32 [min(1.0)] => "Behavior",
        zoom_bounds: ZoomBounds => "Behavior",
        animate: bool => "Appearance",
        image_quality: aylis_core::ImageQuality => "Appearance";
        events: on_transform: (), on_error: String
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("set_image_file", &[PropKind::String], None).params(&["path"]),
            MethodInfo::new("set_image_bytes", &[PropKind::String], None).params(&["data"]),
            MethodInfo::new("dominant_color", &[], Some(PropKind::Color)),
            MethodInfo::new("png", &[], Some(PropKind::String)),
            MethodInfo::new("image_rect", &[], Some(PropKind::Record(&IMAGE_RECT))),
            MethodInfo::new("to_image", &[PropKind::Float, PropKind::Float], Some(PropKind::Record(&IMAGE_POINT))).params(&["x", "y"]),
            MethodInfo::new("to_view", &[PropKind::Float, PropKind::Float], Some(PropKind::Record(&IMAGE_POINT))).params(&["x", "y"]),
            MethodInfo::new("view", &[], Some(PropKind::Record(&IMAGE_VIEW))),
            MethodInfo::new("set_view", &[PropKind::Float, PropKind::Float, PropKind::Float], None).params(&["zoom", "x", "y"]),
            MethodInfo::new("zoom_at", &[PropKind::Float, PropKind::Float, PropKind::Float], None).params(&["zoom", "x", "y"]),
        ];
        METHODS
    }

    /// Pelo nome: o `set_image_bytes` recebe os bytes em base64 (o JSON só leva texto); no
    /// código, o acesso tipado recebe os bytes.
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        let text = || args.first().and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        let axis = |i: usize| args.get(i).and_then(|v| v.to_f32().ok()).filter(|v| v.is_finite()).ok_or_else(|| format!("Image.{method}: falta o número {}", i + 1));
        match method {
            "view" => {
                let v = self.viewport(ctx.ui);
                return Ok(PropValue::String(serde_json::json!({"zoom": v.zoom, "x": v.offset.x, "y": v.offset.y}).to_string()));
            }
            "set_view" => {
                self.change_view(ctx, axis(0)?, PointF::new(axis(1)?, axis(2)?));
                return Ok(PropValue::Null);
            }
            "zoom_at" => {
                self.change_zoom(ctx, axis(0)?, PointF::new(axis(1)?, axis(2)?), PointF::ZERO);
                return Ok(PropValue::Null);
            }
            "set_image_file" => {
                let path = text();
                let bytes = aylis_core::files::read(&path).map_err(|e| format!("{path}: {e}"))?;
                self.picture = picture_of(bytes);
            }
            "set_image_bytes" => {
                let bytes = aylis_core::image::decode_base64(&text()).ok_or("set_image_bytes: os bytes vão em base64")?;
                self.picture = picture_of(bytes);
            }
            "dominant_color" => {
                let image = self.current_image(ctx.ui);
                return Ok(image.as_ref().and_then(dominant_of).map_or(PropValue::Null, PropValue::Color));
            }
            // A imagem mostrada num PNG comprimido, em base64 (vazio: sem imagem).
            "png" => {
                let bytes = self.current_image(ctx.ui).and_then(|i| crate::png::to_png(&i));
                return Ok(PropValue::String(bytes.map(|b| aylis_core::image::encode_base64(&b)).unwrap_or_default()));
            }
            "image_rect" => {
                let rect = self.placed(ctx.ui).map(|(r, _)| serde_json::json!({"x": r.x, "y": r.y, "width": r.width, "height": r.height}).to_string());
                return Ok(PropValue::String(rect.unwrap_or_default()));
            }
            "to_image" | "to_view" => {
                let p = PointF::new(axis(0)?, axis(1)?);
                let out = if method == "to_image" { self.point_to_image(ctx.ui, p) } else { self.point_to_view(ctx.ui, p) };
                return Ok(PropValue::String(out.map(|p| serde_json::json!({"x": p.x, "y": p.y}).to_string()).unwrap_or_default()));
            }
            _ => return Err(format!("Image não tem o método '{method}'")),
        }
        ctx.repaint();
        Ok(PropValue::Null)
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if name == "animate" {
            *self.animation.borrow_mut() = None;
            ctx.repaint();
        }
        // Com `zoomable`, o Ctrl+roda vem à imagem antes de virar o zoom do app.
        if name == "zoomable" {
            self.base.set_captures_zoom_wheel(self.zoomable);
        }
        match name {
            // Desligado, volta ao tamanho de antes.
            "zoomable" if !self.zoomable => {
                self.drag = None;
                self.change_view(ctx, 1.0, PointF::ZERO);
            }
            "max_zoom" | "zoom_bounds" => {
                let v = self.viewport(ctx.ui);
                self.change_view(ctx, v.zoom, v.offset);
            }
            "zoomable" | "drag_pan" => {
                self.drag = None;
                self.update_cursor();
            }
            _ => {}
        }
    }

    fn gesture(&mut self, ctx: &mut EventCtx<'_>, event: &GestureEvent) {
        if !self.zoomable {
            return;
        }
        // O ponto entre os dedos fica no lugar; o arrasto dos dois dedos anda junto.
        self.change_zoom(ctx, self.zoom() * event.delta_scale, event.center, event.pan);
        ctx.set_handled();
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        if !self.zoomable {
            return;
        }
        // Ampliada: o dedo arrasta a imagem (sem ampliar, a rolagem de fora recebe).
        if event.touch {
            let v = self.viewport(ctx.ui);
            if v.zoom > 1.0 {
                self.change_view(ctx, v.zoom, PointF::new(v.offset.x + event.delta.x, v.offset.y + event.delta.y));
                ctx.set_handled();
            }
            return;
        }
        // O mouse e o touchpad: em volta do ponteiro.
        let step = if self.wheel_zoom && event.delta.y != 0.0 {
            WHEEL_ZOOM.powf(event.delta.y)
        } else if event.modifiers.ctrl {
            let up = if event.delta.y != 0.0 { event.delta.y > 0.0 } else { event.delta.x > 0.0 };
            if up { CTRL_WHEEL_ZOOM } else { 1.0 / CTRL_WHEEL_ZOOM }
        } else {
            return;
        };
        self.change_zoom(ctx, self.zoom() * step, event.position, PointF::ZERO);
        // Arrastando com o botão apertado: o arrasto segue daqui.
        if self.drag.is_some() {
            self.drag = Some((event.position, self.viewport(ctx.ui).offset));
        }
        ctx.set_handled();
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        self.dragged = false;
        // O dedo arrasta pelo `wheel`.
        if event.button != PointerButton::Primary || event.kind == PointerKind::Touch || !self.can_drag() {
            return;
        }
        if event.click_count == 2 {
            self.change_view(ctx, 1.0, PointF::ZERO);
        } else {
            self.drag = Some((event.position, self.viewport(ctx.ui).offset));
            self.update_cursor();
        }
        ctx.set_handled();
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let Some((from, start)) = self.drag else { return };
        let (dx, dy) = (event.position.x - from.x, event.position.y - from.y);
        if !self.dragged && dx.abs().max(dy.abs()) < DRAG_START {
            return;
        }
        self.dragged = true;
        self.change_view(ctx, self.zoom(), PointF::new(start.x + dx, start.y + dy));
        ctx.set_handled();
    }

    fn pointer_up(&mut self, _ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button == PointerButton::Primary && self.drag.take().is_some() {
            self.update_cursor();
        }
    }

    fn pointer_cancel(&mut self, _ctx: &mut EventCtx<'_>) {
        self.drag = None;
        self.dragged = false;
        self.update_cursor();
    }

    /// Soltar depois de arrastar não é um clique.
    fn click(&mut self, ctx: &mut EventCtx<'_>) {
        if !std::mem::take(&mut self.dragged) {
            ctx.fire("on_click", EventArgs::None);
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let image = self.current(ctx).map(|i| self.frame_of(i, ctx));
        let size = image.as_ref().and_then(|i| canvas.image_size(i));
        let (Some(image), Some(size)) = (image, size) else {
            if !ctx.design && (self.picture.is_some() || !self.image.is_empty()) {
                self.report_failure(ctx);
            }
            if let Some((other, size)) = self.fallback(ctx).and_then(|i| canvas.image_size(&i).map(|s| (i, s))) {
                let (src, dest) = self.fit.place(size, r);
                canvas.save();
                canvas.clip_round_rect(r, self.radius);
                aylis_core::canvas::draw_image_with(canvas, self.image_quality, &other, src, dest, 1.0);
                canvas.restore();
                return;
            }
            if ctx.design {
                let color = ctx.theme.color("text_muted").with_opacity(0.6);
                canvas.stroke_rect(r.inflate(-0.5), self.radius, &Stroke::new(color, 1.0).dashed(vec![4.0, 3.0]));
            }
            return;
        };
        self.painted.set(Some((image.id(), size)));
        *self.failed.borrow_mut() = None;
        let (src, dest) = self.destination(size, r);
        canvas.save();
        if self.radius > 0.0 {
            canvas.clip_round_rect(r, self.radius);
        } else {
            canvas.clip_rect(r);
        }
        aylis_core::canvas::draw_image_with(canvas, self.image_quality, &image, src, dest, 1.0);
        if let Some(overlay) = self.overlay.as_ref().filter(|_| src.width > 0.0 && src.height > 0.0 && dest.width > 0.0 && dest.height > 0.0) {
            let whole = whole_image(size, src, dest);
            let scale = PointF::new(whole.width / size.width, whole.height / size.height);
            // O que aparece: a parte desenhada, cortada nas bordas do controle.
            let (x0, y0) = (dest.x.max(r.x), dest.y.max(r.y));
            let (x1, y1) = (dest.right().min(r.right()), dest.bottom().min(r.bottom()));
            let visible = RectF::new((x0 - whole.x) / scale.x, (y0 - whole.y) / scale.y, ((x1 - x0) / scale.x).max(0.0), ((y1 - y0) / scale.y).max(0.0));
            canvas.save();
            canvas.translate(whole.x, whole.y);
            canvas.scale(scale.x, scale.y);
            overlay(canvas, ctx, &ImageSpace { size, scale, visible });
            canvas.restore();
        }
        canvas.restore();
    }
}

/// O deslocamento `offset` num eixo, com a imagem ampliada `z` vezes: maior que o controle
/// (`area`), sem abrir vão nas bordas; menor, com a sobra repartida como sem zoom (`start` e
/// `size`: onde a imagem fica sem ele).
fn clamp_axis(z: f32, offset: f32, start: f32, size: f32, area: f32) -> f32 {
    let (zoomed, free) = (size * z, area - size);
    let at = if zoomed >= area {
        (offset + start * z).clamp(area - zoomed, 0.0)
    } else {
        (area - zoomed) * if free > 0.0 { start / free } else { 0.5 }
    };
    at - start * z
}

/// Onde ficaria a imagem inteira, de tamanho `size`, com a parte `src` dela desenhada em `dest`
/// (o `cover` só desenha uma parte).
fn whole_image(size: aylis_core::SizeF, src: RectF, dest: RectF) -> RectF {
    let (sx, sy) = (dest.width / src.width, dest.height / src.height);
    RectF::new(dest.x - src.x * sx, dest.y - src.y * sy, size.width * sx, size.height * sy)
}

/// A cor dominante de uma imagem: a de pixels direto; a de um arquivo, decodificado reduzido
/// (a conta usa uns poucos milhares de pixels).
fn dominant_of(image: &Image) -> Option<Color> {
    if let Some(c) = image.dominant_color() {
        return Some(c);
    }
    let aylis_core::ImageSource::Encoded(bytes) = image.source() else { return None };
    let decoded = ::image::load_from_memory(bytes).ok()?.thumbnail(128, 128).to_rgba8();
    aylis_core::image::dominant_color(decoded.width(), decoded.height(), decoded.as_raw())
}

/// A imagem mostrada a partir de bytes, igual pelo Rust e pelo `invoke`
/// (o PNG de 16 bits com os 16 bits); vazio: nenhuma (volta ao `image`).
fn picture_of(bytes: Vec<u8>) -> Option<Image> {
    (!bytes.is_empty()).then(|| deep_png(&bytes).unwrap_or_else(|| Image::encoded(bytes)))
}

/// Um PNG de 16 bits por canal (a profundidade no cabeçalho IHDR) como imagem de 16 bits
/// ([`aylis_core::ImageSource::Rgba16`]); `None` nos outros (o renderizador decodifica, em 8).
pub(crate) fn deep_png(bytes: &[u8]) -> Option<Image> {
    // A assinatura (8), o tamanho e o "IHDR" (8), a largura e a altura (8): a profundidade.
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if bytes.len() < 25 || !bytes.starts_with(&SIGNATURE) || &bytes[12..16] != b"IHDR" || bytes[24] != 16 {
        return None;
    }
    let (w, h) = (u32::from_be_bytes(bytes[16..20].try_into().ok()?), u32::from_be_bytes(bytes[20..24].try_into().ok()?));
    aylis_core::image::checked_size(w, h).ok()?;
    let decoded = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?.to_rgba16();
    Some(Image::rgba16(decoded.width(), decoded.height(), decoded.into_raw()))
}

#[cfg(test)]
mod deep_png_tests {
    #[test]
    fn a_16_bit_png_keeps_its_16_bits() {
        let mut bytes = Vec::new();
        let ramp: Vec<u16> = (0..256u32).flat_map(|i| {
            let v = (i * 257) as u16;
            [v, v, v, u16::MAX]
        }).collect();
        let buf = image::ImageBuffer::<image::Rgba<u16>, Vec<u16>>::from_raw(256, 1, ramp.clone()).unwrap();
        image::DynamicImage::ImageRgba16(buf).write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
        let img = super::deep_png(&bytes).expect("o PNG de 16 bits");
        match img.source() {
            aylis_core::ImageSource::Rgba16 { width, height, pixels } => {
                assert_eq!((*width, *height), (256, 1));
                assert_eq!(pixels, &ramp);
            }
            other => panic!("{other:?}"),
        }
        // O de 8 bits fica para o renderizador.
        let mut eight = Vec::new();
        image::DynamicImage::ImageRgba8(image::RgbaImage::new(4, 4)).write_to(&mut std::io::Cursor::new(&mut eight), image::ImageFormat::Png).unwrap();
        assert!(super::deep_png(&eight).is_none());
    }

    /// O `invoke` (o caminho pelo nome) lê o PNG de 16 bits como o Rust: com os 16
    /// bits (a auditoria de 10/12, O6).
    #[test]
    fn invoke_keeps_the_16_bits_like_the_rust_call() {
        use aylis_core::{PropValue, Ui};
        let mut bytes = Vec::new();
        let buf = image::ImageBuffer::<image::Rgba<u16>, Vec<u16>>::from_raw(2, 1, vec![1000, 2000, 3000, u16::MAX, 4000, 5000, 6000, u16::MAX]).unwrap();
        image::DynamicImage::ImageRgba16(buf).write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
        let mut ui = Ui::new();
        let form = ui.add_root(crate::Form::new("teste", 200.0, 200.0));
        let view = ui.add(super::ImageView::default(), form);
        ui.invoke(view, "set_image_bytes", &[PropValue::String(aylis_core::image::encode_base64(&bytes))]).unwrap();
        let picture = ui.get::<super::ImageView>(view).and_then(|v| v.picture.clone()).expect("a imagem");
        assert!(matches!(picture.source(), aylis_core::ImageSource::Rgba16 { .. }), "{:?}", picture.source());
    }
}

// ---------------------------------------------------------------------------
// GIF e WebP animados

/// Quanto os quadros guardados de uma animação podem ocupar; acima disso, cada volta
/// decodifica de novo (um GIF enorme não come a memória).
const ANIMATION_CACHE_BYTES: usize = 32 << 20;

/// A espera mínima de um quadro: um GIF com 0 ou 10 ms toca a 10 quadros por segundo, como nos
/// navegadores.
const MIN_DELAY: f64 = 0.02;
const SHORT_DELAY: f64 = 0.1;

/// Os bytes do arquivo de uma imagem, sem copiar (para o leitor ler aos poucos).
struct EncodedBytes(Image);

impl AsRef<[u8]> for EncodedBytes {
    fn as_ref(&self) -> &[u8] {
        match self.0.source() {
            aylis_core::ImageSource::Encoded(bytes) => bytes,
            _ => &[],
        }
    }
}

type Cursor = std::io::Cursor<EncodedBytes>;

/// Lê os quadros de um GIF ou de um WebP animado, um a um, já compostos no tamanho da imagem.
enum FrameReader {
    Gif {
        decoder: Box<gif::Decoder<Cursor>>,
        width: usize,
        height: usize,
        /// A tela composta até o quadro anterior.
        screen: Vec<u8>,
        /// O que fazer com o retângulo do quadro anterior antes do próximo.
        dispose: Option<(gif::DisposalMethod, [usize; 4], Option<Vec<u8>>)>,
    },
    WebP {
        decoder: Box<image_webp::WebPDecoder<Cursor>>,
        width: u32,
        height: u32,
        alpha: bool,
        buffer: Vec<u8>,
    },
}

/// Quantas vezes a animação toca (`None`: sem fim).
fn plays_of_gif(repeat: gif::Repeat) -> Option<u32> {
    match repeat {
        gif::Repeat::Finite(n) if n > 0 => Some(u32::from(n) + 1),
        _ => None,
    }
}

impl FrameReader {
    /// O leitor, se for um GIF ou um WebP animado; e quantas vezes toca.
    fn open(image: &Image) -> Option<(Self, Option<u32>)> {
        let bytes = EncodedBytes(image.clone());
        let data = bytes.as_ref();
        if data.starts_with(b"GIF8") {
            let mut options = gif::DecodeOptions::new();
            options.set_color_output(gif::ColorOutput::RGBA);
            let decoder = options.read_info(std::io::Cursor::new(bytes)).ok()?;
            let (width, height) = (usize::from(decoder.width()), usize::from(decoder.height()));
            aylis_core::image::checked_size(width as u32, height as u32).ok()?;
            let plays = plays_of_gif(decoder.repeat());
            return Some((Self::Gif { decoder: Box::new(decoder), width, height, screen: vec![0; width * height * 4], dispose: None }, plays));
        }
        if data.len() > 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
            let decoder = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).ok()?;
            if !decoder.is_animated() || decoder.num_frames() < 2 {
                return None;
            }
            let (width, height) = decoder.dimensions();
            aylis_core::image::checked_size(width, height).ok()?;
            let plays = match decoder.loop_count() {
                image_webp::LoopCount::Forever => None,
                image_webp::LoopCount::Times(n) => Some(u32::from(n.get())),
            };
            let alpha = decoder.has_alpha();
            let size = decoder.output_buffer_size()?;
            return Some((Self::WebP { decoder: Box::new(decoder), width, height, alpha, buffer: vec![0; size] }, plays));
        }
        None
    }

    /// O próximo quadro composto e a espera dele (s); `None` no fim.
    fn next(&mut self) -> Option<(Image, f64)> {
        match self {
            Self::Gif { decoder, width, height, screen, dispose } => {
                let (w, h) = (*width, *height);
                // O descarte do anterior: limpar o retângulo ou voltar ao que havia antes dele.
                if let Some((method, [x, y, fw, fh], before)) = dispose.take() {
                    match method {
                        gif::DisposalMethod::Background => {
                            for row in y..(y + fh).min(h) {
                                let from = (row * w + x.min(w)) * 4;
                                let to = (row * w + (x + fw).min(w)) * 4;
                                screen[from..to].fill(0);
                            }
                        }
                        gif::DisposalMethod::Previous => {
                            if let Some(before) = before {
                                screen.copy_from_slice(&before);
                            }
                        }
                        _ => {}
                    }
                }
                let frame = decoder.read_next_frame().ok()??;
                let (x, y, fw, fh) = (usize::from(frame.left), usize::from(frame.top), usize::from(frame.width), usize::from(frame.height));
                let before = (frame.dispose == gif::DisposalMethod::Previous).then(|| screen.clone());
                for row in 0..fh {
                    let sy = y + row;
                    if sy >= h {
                        break;
                    }
                    for col in 0..fw {
                        let sx = x + col;
                        if sx >= w {
                            break;
                        }
                        let src = (row * fw + col) * 4;
                        let Some(px) = frame.buffer.get(src..src + 4) else { break };
                        // O transparente do quadro deixa ver o que estava embaixo.
                        if px[3] != 0 {
                            let dst = (sy * w + sx) * 4;
                            screen[dst..dst + 4].copy_from_slice(px);
                        }
                    }
                }
                let delay = f64::from(frame.delay) / 100.0;
                *dispose = Some((frame.dispose, [x, y, fw, fh], before));
                Some((Image::rgba(w as u32, h as u32, screen.clone()), delay))
            }
            Self::WebP { decoder, width, height, alpha, buffer } => {
                let ms = decoder.read_frame(buffer).ok()?;
                let pixels = if *alpha { buffer.clone() } else { buffer.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect() };
                Some((Image::rgba(*width, *height, pixels), f64::from(ms) / 1000.0))
            }
        }
    }
}

/// A animação de uma imagem: os quadros guardados (até o limite) e o relógio.
struct Animation {
    /// A imagem do arquivo (a chave: o id dela).
    source: Image,
    reader: Option<FrameReader>,
    /// Os quadros guardados na primeira volta (todos, se couberem no limite).
    frames: Vec<(Image, f64)>,
    frames_bytes: usize,
    /// A primeira volta terminou com todos os quadros guardados.
    complete: bool,
    /// Passou do limite: nada fica guardado, e cada volta lê de novo.
    streaming: bool,
    /// O quadro mostrado, o índice dele e a hora (da interface) em que entrou.
    current: (Image, f64),
    index: usize,
    started: Option<f64>,
    /// O próximo quadro já lido (o segundo, lido para saber se a imagem é animada).
    ahead: Option<(Image, f64)>,
    /// Voltas que faltam (`None`: sem fim); a última para no último quadro.
    plays_left: Option<u32>,
    stopped: bool,
}

fn delay_of(seconds: f64) -> f64 {
    if seconds < MIN_DELAY { SHORT_DELAY } else { seconds }
}

fn bytes_of(image: &Image) -> usize {
    image.known_size().map_or(0, |s| s.width as usize * s.height as usize * 4)
}

impl Animation {
    /// A animação de `image`, se ela for um GIF ou um WebP com mais de um quadro.
    fn new(image: &Image) -> Option<Self> {
        let (mut reader, plays) = FrameReader::open(image)?;
        let first = reader.next()?;
        let second = reader.next()?;
        let mut animation = Self {
            source: image.clone(),
            reader: Some(reader),
            frames: Vec::new(),
            frames_bytes: 0,
            complete: false,
            streaming: false,
            current: first.clone(),
            index: 0,
            started: None,
            ahead: Some(second),
            plays_left: plays,
            stopped: false,
        };
        animation.keep(first);
        Some(animation)
    }

    /// Outra animação da mesma imagem, do começo, com os quadros que outra já leu.
    fn of_frames(image: &Image, frames: Vec<(Image, f64)>) -> Option<Self> {
        let (_, plays) = FrameReader::open(image)?;
        Some(Self {
            source: image.clone(),
            reader: None,
            frames_bytes: 0,
            complete: true,
            streaming: false,
            current: frames.first()?.clone(),
            frames,
            index: 0,
            started: None,
            ahead: None,
            plays_left: plays,
            stopped: false,
        })
    }

    /// Guarda o quadro lido na primeira volta, enquanto couber.
    fn keep(&mut self, frame: (Image, f64)) {
        if self.streaming || self.complete {
            return;
        }
        let bytes = bytes_of(&frame.0);
        if self.frames_bytes + bytes > ANIMATION_CACHE_BYTES {
            self.streaming = true;
            self.frames.clear();
            self.frames_bytes = 0;
            return;
        }
        self.frames_bytes += bytes;
        self.frames.push(frame);
    }

    /// O quadro seguinte (voltando ao começo no fim); `None`: a animação acabou.
    fn advance(&mut self) -> Option<(Image, f64)> {
        if self.complete {
            let next = self.index + 1;
            if next < self.frames.len() {
                self.index = next;
                return self.frames.get(next).cloned();
            }
            return self.restart().then(|| {
                self.index = 0;
                self.frames[0].clone()
            });
        }
        let read = self.ahead.take().or_else(|| self.reader.as_mut()?.next());
        match read {
            Some(frame) => {
                self.index += 1;
                self.keep(frame.clone());
                Some(frame)
            }
            None => {
                // O fim da volta: guardada inteira, ou lida de novo do começo.
                if !self.streaming {
                    self.complete = true;
                    self.reader = None;
                }
                if !self.restart() {
                    return None;
                }
                self.index = 0;
                if self.complete {
                    return self.frames.first().cloned();
                }
                let (reader, _) = FrameReader::open(&self.source)?;
                self.reader = Some(reader);
                self.reader.as_mut()?.next()
            }
        }
    }

    /// Começa outra volta, se ainda houver.
    fn restart(&mut self) -> bool {
        match &mut self.plays_left {
            None => true,
            Some(n) if *n > 1 => {
                *n -= 1;
                true
            }
            Some(_) => false,
        }
    }

    /// O quadro da hora `now` (da interface) e quando o próximo entra (`None`: parada).
    fn frame_at(&mut self, now: f64) -> (Image, Option<f64>) {
        let mut started = *self.started.get_or_insert(now);
        if !self.stopped {
            // No máximo uma volta de quadros por pintura: atrasado demais (o controle ficou
            // escondido), recomeça a contar do quadro de agora.
            let mut steps = 0;
            while now >= started + delay_of(self.current.1) {
                if steps > 500 || now - (started + delay_of(self.current.1)) > 1.0 {
                    started = now;
                    break;
                }
                started += delay_of(self.current.1);
                match self.advance() {
                    Some(frame) => self.current = frame,
                    None => {
                        self.stopped = true;
                        break;
                    }
                }
                steps += 1;
            }
            self.started = Some(started);
        }
        let next = (!self.stopped).then(|| started + delay_of(self.current.1));
        (self.current.0.clone(), next)
    }
}

#[cfg(test)]
mod animation_tests {
    use super::*;

    /// Um GIF de 2x2 com três quadros (vermelho, verde, azul), esperas de 100, 200 e 300 ms.
    fn three_frames(repeat: gif::Repeat) -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let palette = [255, 0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0];
            let mut encoder = gif::Encoder::new(&mut bytes, 2, 2, &palette).unwrap();
            encoder.set_repeat(repeat).unwrap();
            for (i, delay) in [10u16, 20, 30].into_iter().enumerate() {
                let mut frame = gif::Frame::from_indexed_pixels(2, 2, vec![i as u8; 4], None);
                frame.delay = delay;
                encoder.write_frame(&frame).unwrap();
            }
        }
        bytes
    }

    fn color(image: &Image) -> [u8; 4] {
        match image.source() {
            aylis_core::ImageSource::Rgba { pixels, .. } => [pixels[0], pixels[1], pixels[2], pixels[3]],
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_gif_plays_its_frames_with_its_delays() {
        let image = Image::encoded(three_frames(gif::Repeat::Infinite));
        let mut a = Animation::new(&image).expect("animado");
        let (f, next) = a.frame_at(10.0);
        assert_eq!(color(&f), [255, 0, 0, 255]);
        assert!((next.unwrap() - 10.1).abs() < 1e-9, "{next:?}");
        assert_eq!(color(&a.frame_at(10.05).0), [255, 0, 0, 255]);
        let (f, next) = a.frame_at(10.1);
        assert_eq!(color(&f), [0, 255, 0, 255]);
        assert!((next.unwrap() - 10.3).abs() < 1e-9);
        assert_eq!(color(&a.frame_at(10.35).0), [0, 0, 255, 255]);
        // A volta: depois de 600 ms, o vermelho de novo, já com os quadros guardados.
        assert_eq!(color(&a.frame_at(10.61).0), [255, 0, 0, 255]);
        assert!(a.complete && a.frames.len() == 3);
        // Escondido por muito tempo: não corre atrás dos quadros perdidos, segue dali.
        let (_, next) = a.frame_at(500.0);
        assert!(next.unwrap() > 500.0);
    }

    #[test]
    fn a_gif_with_a_loop_count_stops_on_the_last_frame() {
        let image = Image::encoded(three_frames(gif::Repeat::Finite(1)));
        let mut a = Animation::new(&image).unwrap();
        a.frame_at(0.0);
        let mut t = 0.0;
        while t < 2.0 {
            a.frame_at(t);
            t += 0.05;
        }
        let (f, next) = a.frame_at(2.0);
        assert_eq!(color(&f), [0, 0, 255, 255], "parou no último");
        assert!(next.is_none(), "parada não pede quadro");
    }

    #[test]
    fn a_still_gif_is_not_animated() {
        let mut bytes = Vec::new();
        {
            let mut encoder = gif::Encoder::new(&mut bytes, 1, 1, &[1, 2, 3, 4, 5, 6]).unwrap();
            encoder.write_frame(&gif::Frame::from_indexed_pixels(1, 1, vec![0], None)).unwrap();
        }
        assert!(Animation::new(&Image::encoded(bytes)).is_none());
        assert!(Animation::new(&Image::encoded(b"\x89PNG....".to_vec())).is_none());
    }

    #[test]
    fn a_big_animation_is_not_kept_in_memory() {
        // 2.000 x 1.500 x 4 = 12 MB por quadro: o terceiro passa dos 32 MB.
        let (w, h) = (2000u16, 1500u16);
        let mut bytes = Vec::new();
        {
            let mut encoder = gif::Encoder::new(&mut bytes, w, h, &[0, 0, 0, 255, 255, 255]).unwrap();
            encoder.set_repeat(gif::Repeat::Infinite).unwrap();
            for i in 0..4u8 {
                let mut frame = gif::Frame::from_indexed_pixels(w, h, vec![i % 2; w as usize * h as usize], None);
                frame.delay = 5;
                encoder.write_frame(&frame).unwrap();
            }
        }
        let mut a = Animation::new(&Image::encoded(bytes)).unwrap();
        let mut t = 0.0;
        for _ in 0..12 {
            a.frame_at(t);
            t += 0.051;
        }
        assert!(a.streaming, "passou do limite");
        assert!(a.frames.is_empty() && a.frames_bytes == 0);
        assert!(!a.stopped, "e continua tocando");
    }
}

#[cfg(test)]
mod animated_view_tests {
    use aylis_core::*;

    use super::ImageView;

    /// Canvas que guarda a última imagem desenhada.
    #[derive(Default)]
    struct Probe {
        last: Option<Image>,
    }

    impl Canvas for Probe {
        fn save(&mut self) {}
        fn restore(&mut self) {}
        fn translate(&mut self, _: f32, _: f32) {}
        fn scale(&mut self, _: f32, _: f32) {}
        fn rotate(&mut self, _: f32) {}
        fn clip_rect(&mut self, _: RectF) {}
        fn save_layer(&mut self, _: f32) {}
        fn fill_rect(&mut self, _: RectF, _: f32, _: &Brush) {}
        fn stroke_rect(&mut self, _: RectF, _: f32, _: &Stroke) {}
        fn fill_ellipse(&mut self, _: RectF, _: &Brush) {}
        fn stroke_ellipse(&mut self, _: RectF, _: &Stroke) {}
        fn draw_line(&mut self, _: PointF, _: PointF, _: &Stroke) {}
        fn draw_text(&mut self, _: &str, _: RectF, _: &TextStyle) {}
        fn measure_text(&mut self, _: &str, _: &TextStyle) -> SizeF {
            SizeF::new(0.0, 0.0)
        }
        fn image_size(&mut self, image: &Image) -> Option<SizeF> {
            image.known_size().or(Some(SizeF::new(2.0, 2.0)))
        }
        fn draw_image(&mut self, image: &Image, _: RectF, _: RectF, _: f32) {
            self.last = Some(image.clone());
        }
    }

    fn shown(ui: &mut Ui, form: ComponentId) -> Option<Image> {
        let mut probe = Probe::default();
        ui.request_repaint();
        ui.paint(form, &mut probe);
        probe.last
    }

    fn red(image: &Image) -> Option<u8> {
        match image.source() {
            ImageSource::Rgba { pixels, .. } => Some(pixels[0]),
            _ => None,
        }
    }

    /// Um GIF de 2x2 que troca de vermelho (100 ms) para preto (100 ms), sem fim.
    fn blink() -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = gif::Encoder::new(&mut bytes, 2, 2, &[255, 0, 0, 0, 0, 0]).unwrap();
            encoder.set_repeat(gif::Repeat::Infinite).unwrap();
            for i in 0..2u8 {
                let mut frame = gif::Frame::from_indexed_pixels(2, 2, vec![i; 4], None);
                frame.delay = 10;
                encoder.write_frame(&frame).unwrap();
            }
        }
        bytes
    }

    #[test]
    fn the_image_view_animates_a_gif_only_when_asked_and_shown() {
        let mut ui = Ui::new();
        let form = ui.add_root(crate::Form::new("f", 100.0, 100.0));
        let view = ui.add(ImageView::default(), form);
        ui.control_mut(view).unwrap().set_rect(0.0, 0.0, 50.0, 50.0);
        ImageView::set_image_bytes(&mut ui, view, blink());
        ui.set_time(1.0);
        // Desligado (o padrão): a imagem do arquivo, como antes (o renderizador decodifica).
        let still = shown(&mut ui, form).expect("pintou");
        assert!(matches!(still.source(), ImageSource::Encoded(_)));
        assert!(ui.next_paint_wake().is_none(), "parada não pede quadro");

        ui.set_prop(view, "animate", true).unwrap();
        assert_eq!(shown(&mut ui, form).as_ref().and_then(red), Some(255), "o primeiro quadro");
        let wake = ui.next_paint_wake().expect("pede o próximo quadro");
        assert!((wake - 1.1).abs() < 1e-6, "na espera do arquivo: {wake}");
        ui.set_time(1.12);
        assert_eq!(shown(&mut ui, form).as_ref().and_then(red), Some(0), "o segundo");
        ui.set_time(1.21);
        assert_eq!(shown(&mut ui, form).as_ref().and_then(red), Some(255), "a volta");

        // Escondido: não pinta e não pede outro quadro (o pedido que já estava vence uma vez,
        // como o núcleo faz com todo controle, e some).
        ui.set_prop(view, "visible", false).unwrap();
        assert!(shown(&mut ui, form).is_none(), "escondido não pinta");
        if let Some(due) = ui.next_paint_wake() {
            ui.set_time(due);
            ui.take_due_frames(due);
            let _ = shown(&mut ui, form);
        }
        assert!(ui.next_paint_wake().is_none(), "escondido não gasta");
    }

    /// O mesmo GIF desenhado pelo app em dois lugares (o mesmo quadro nos dois), um clone com o
    /// relógio dele e o `once`, que some no fim e deixa de pedir quadro.
    #[test]
    fn the_app_draws_an_animated_image_in_its_own_paint() {
        use std::{cell::RefCell, rc::Rc};
        use super::AnimatedImage;
        let mut ui = Ui::new();
        let form = ui.add_root(crate::Form::new("f", 100.0, 100.0));
        let view = ui.add(ImageView::default(), form);
        ui.control_mut(view).unwrap().set_rect(0.0, 0.0, 50.0, 50.0);
        let fire = AnimatedImage::from_bytes(blink());
        assert_eq!(fire.size(), Some(SizeF::new(2.0, 2.0)));
        let once = Rc::new(RefCell::new(None::<AnimatedImage>));
        let seen = Rc::new(RefCell::new(Vec::new()));
        let (o, s, f) = (once.clone(), seen.clone(), fire.clone());
        ui.on_paint(view, move |canvas, ctx, _| {
            let one = |a: &AnimatedImage| a.frame(ctx).as_ref().and_then(red);
            s.borrow_mut().push((one(&f), one(&f), o.borrow().as_ref().map(one)));
            f.draw(canvas, ctx, ctx.rect, 1.0);
        });
        let at = |ui: &mut Ui, t: f64| {
            ui.set_time(t);
            assert!(shown(ui, form).is_some());
            seen.borrow_mut().pop().unwrap()
        };
        assert_eq!(at(&mut ui, 1.0), (Some(255), Some(255), None));
        assert!((ui.next_paint_wake().unwrap() - 1.1).abs() < 1e-6, "pede a hora do próximo");
        assert_eq!(at(&mut ui, 1.12), (Some(0), Some(0), None));
        // Começa do vermelho com o outro já no preto; e toca uma volta só.
        *once.borrow_mut() = Some(fire.clone().once());
        assert_eq!(at(&mut ui, 1.13), (Some(0), Some(0), Some(Some(255))));
        assert_eq!(at(&mut ui, 1.24).2, Some(Some(0)));
        assert!(!once.borrow().as_ref().unwrap().finished());
        assert_eq!(at(&mut ui, 1.35).2, Some(None), "acabou: não desenha");
        assert!(once.borrow().as_ref().unwrap().finished());
        // De novo, agora com os quadros já lidos pelo outro.
        once.borrow().as_ref().unwrap().restart();
        assert_eq!(at(&mut ui, 1.36).2, Some(Some(255)));
        assert_eq!(at(&mut ui, 1.47).2, Some(Some(0)));
        assert_eq!(at(&mut ui, 1.58).2, Some(None));
        // A parada desenha sempre, sem pedir quadro.
        let still = AnimatedImage::new(Image::rgba(1, 1, vec![9, 9, 9, 255]));
        ui.on_paint(view, move |canvas, ctx, _| still.draw(canvas, ctx, ctx.rect, 1.0));
        let due = ui.next_paint_wake().unwrap_or(2.0).max(2.0);
        ui.take_due_frames(due);
        ui.set_time(due);
        assert_eq!(shown(&mut ui, form).as_ref().and_then(red), Some(9));
        assert!(ui.next_paint_wake().is_none());
    }
}
