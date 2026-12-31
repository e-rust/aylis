//! # aylis-skia
//!
//! Implementa o [`Canvas`](aylis_core::Canvas) e o [`TextService`](aylis_core::TextService)
//! do aylis com o Skia.
//!
//! Hoje desenha na CPU (superfície raster). A GPU entra na fase 3 trocando só a
//! superfície: o [`SkiaCanvas`] é o mesmo nos dois casos, então o resultado é idêntico.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use aylis_core::{
    Brush, Canvas, Color, FontSpec, FontWeight, Image, ImageSource, LineCap, LineJoin, PointF, RectF, SizeF, Stroke, TextAlign,
    TextService, TextStyle,
};
use skia_safe as sk;
use aylis_core::bidi::CharBox;
use skia_safe::textlayout::{FontCollection, Paragraph, ParagraphBuilder, ParagraphStyle, RectHeightStyle, RectWidthStyle, TextDirection, TypefaceFontProvider};

/// Dono dos recursos compartilhados do Skia (fontes, imagens decodificadas). Crie um por
/// aplicativo.
#[derive(Clone)]
pub struct SkiaRenderer {
    fonts: FontCollection,
    images: Rc<RefCell<ImageCache>>,
    font_sync: Rc<FontSync>,
    /// Os desenhos guardados como imagem (`Canvas::begin_cached`: o `cache_layer` de um
    /// controle, um mapa parado), pela chave.
    layers: Rc<RefCell<aylis_core::LayerCache<sk::Image>>>,
    /// Quantos contextos da placa já tinham sido soltos na última limpeza das camadas.
    released: Rc<std::cell::Cell<usize>>,
}

thread_local! {
    /// Quantos contextos da placa esta thread já soltou (uma janela fechada, o app do Android em
    /// segundo plano): as camadas guardadas deles não valem mais.
    static RELEASED_CONTEXTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Até que geração do registro de fontes (`aylis_core::fonts`) a coleção está em dia.
#[derive(Default)]
struct FontSync {
    generation: std::cell::Cell<u64>,
}

/// Carrega na coleção as fontes de arquivo registradas desde a última vez (as do projeto,
/// `assets/fonts`). Elas são procuradas antes das do sistema.
fn sync_fonts(fonts: &FontCollection, sync: &FontSync) {
    let generation = aylis_core::fonts::generation();
    if sync.generation.get() == generation {
        return;
    }
    sync.generation.set(generation);
    let manager = sk::FontMgr::new();
    let mut provider = TypefaceFontProvider::new();
    for font in aylis_core::fonts::registered() {
        if let Some(typeface) = manager.new_from_data(sk::Data::new_copy(&font.data), None) {
            provider.register_typeface(typeface, Some(font.family.as_str()));
        }
    }
    // A coleção é compartilhada (o serviço de medição usa a mesma).
    let mut shared = fonts.clone();
    shared.set_asset_font_manager(Some(provider.into()));
    shared.clear_caches();
}

/// Imagens de arquivo já decodificadas, até o limite `files` do projeto, e as em pixels
/// (RGBA/BGRA: um print, um quadro de vídeo) já copiadas para o Skia, até o `pixels_mb`.
struct ImageCache {
    decoded: aylis_core::ImageCache<Option<sk::Image>>,
    /// As imagens em pixels: antes, cada pintura copiava os pixels todos para um `sk::Data`
    /// novo (um print 4K, 33 MB por quadro: ~6 ms de um arrasto que repinta 0,01% da tela,
    /// `medicoes/drag_4k.json`). Guardada, a cópia é uma por imagem (o quadro de vídeo, que
    /// aparece uma vez, custa o mesmo de antes e sai quando o app solta), e o Skia na GPU sobe
    /// a textura uma vez em vez de a cada quadro.
    pixels: aylis_core::ImageCache<PixelImage>,
    /// As imagens em pixels que o Skia lê sem cópia e que a pintura de agora desenhou: ficam
    /// seguras até a pintura seguinte do renderizador começar (veja [`PixelImage`]).
    drawn: Vec<Image>,
}

impl Default for ImageCache {
    fn default() -> Self {
        Self {
            decoded: aylis_core::ImageCache::named("Skia · arquivos decodificados"),
            pixels: aylis_core::ImageCache::named("Skia · imagens em pixels"),
            drawn: Vec::new(),
        }
    }
}

/// Uma imagem em pixels guardada. Nas pinturas do próprio renderizador (com o `frame_reuse_kb`
/// do projeto ligado), o Skia lê os pixels direto da imagem do app, sem cópia: antes, cada
/// quadro de vídeo novo era copiado para um `sk::Data` (81 vídeos: ~1.200 cópias de 230 KB por
/// segundo, metade do tempo da thread da tela no perfil do Skia na GPU). A imagem do app
/// desenhada numa pintura fica segura até a seguinte começar (`ImageCache::drawn`): o Skia na
/// GPU sobe a textura só no `flush`, no fim da pintura, e o app pode soltar o quadro no meio
/// dela (o `VideoPlayer` solta o anterior ao trocar).
struct PixelImage {
    image: Option<sk::Image>,
    /// `image` lê os pixels da imagem do app (sem cópia).
    borrowed: bool,
}

/// Quantas vezes os pixels de um quadro (RGBA/BGRA de 8 bits) foram copiados para o Skia.
static PIXEL_COPIES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Diagnóstico: quantas vezes os pixels de uma imagem em pixels foram copiados para o Skia até
/// agora (com a leitura sem cópia, nenhuma nas pinturas do renderizador; com o
/// `frame_reuse_kb` em 0, uma por quadro).
pub fn pixel_copies() -> u64 {
    PIXEL_COPIES.load(std::sync::atomic::Ordering::Relaxed)
}

impl ImageCache {
    /// A imagem em pixels, copiada uma vez ou lida sem cópia (veja [`PixelImage`]). `reuse`: a
    /// pintura é do próprio renderizador, que envia à placa antes da seguinte.
    fn pixels(&mut self, image: &Image, info: &sk::ImageInfo, pixels: &[u8], width: u32, reuse: bool) -> Option<sk::Image> {
        let stride = width as usize * 4;
        if let Some(cached) = self.pixels.get(image) {
            let (made, borrowed) = (cached.image.clone(), cached.borrowed);
            if !borrowed {
                return made;
            }
            if !reuse {
                // Um canvas de fora pode guardar o desenho para depois: recebe uma cópia sua.
                PIXEL_COPIES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                return sk::images::raster_from_data(info, sk::Data::new_copy(pixels), stride);
            }
            self.keep(image);
            return made;
        }
        let borrowed = reuse && aylis_core::image_cache::frame_reuse_kb() > 0;
        let data = if borrowed {
            // O `sk::Data` lê os pixels da imagem do app sem cópia. A imagem do Skia guardada só
            // é pedida de novo com a imagem do app viva (o cache é pelo id dela); um canvas de
            // fora recebe uma cópia.
            // SAFETY: os pixels vivem enquanto a imagem viver (o `Arc` dela não muda o `Vec`), e
            // a imagem fica segura em `drawn` até a pintura seguinte do renderizador, depois do
            // `flush` desta.
            unsafe { sk::Data::new_bytes(pixels) }
        } else {
            PIXEL_COPIES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            sk::Data::new_copy(pixels)
        };
        let made = sk::images::raster_from_data(info, data, stride);
        self.pixels.insert(image, PixelImage { image: made.clone(), borrowed }, pixels.len(), usize::MAX, aylis_core::image_cache::limits().pixels_bytes());
        if borrowed {
            self.keep(image);
        }
        made
    }

    /// Segura a imagem do app até a pintura seguinte (veja [`PixelImage`]).
    fn keep(&mut self, image: &Image) {
        if !self.drawn.iter().any(|d| d.id() == image.id()) {
            self.drawn.push(image.clone());
        }
    }

    /// Uma pintura do renderizador começou: a anterior já foi enviada à placa, e as imagens que
    /// ela desenhou podem sair (veja [`PixelImage`]).
    fn frame_started(&mut self) {
        self.drawn.clear();
    }

    fn get(&mut self, image: &Image, reuse: bool) -> Option<sk::Image> {
        match image.source() {
            ImageSource::Rgba { width, height, pixels } => {
                let info = rgba_info(*width, *height).with_alpha_type(sk::AlphaType::Unpremul);
                self.pixels(image, &info, pixels, *width, reuse)
            }
            ImageSource::Rgba16 { width, height, pixels } => {
                // 16 bits por canal: na imagem guardada de meia precisão (a saída de 10 bits, a
                // HDR), sem perder os tons; numa de 8 bits, o Skia arredonda.
                if let Some(cached) = self.pixels.get(image) {
                    return cached.image.clone();
                }
                let info = sk::ImageInfo::new((*width as i32, *height as i32), sk::ColorType::R16G16B16A16UNorm, sk::AlphaType::Unpremul, None);
                let bytes: Vec<u8> = pixels.iter().flat_map(|v| v.to_ne_bytes()).collect();
                let made = sk::images::raster_from_data(&info, sk::Data::new_copy(&bytes), *width as usize * 8);
                let entry = PixelImage { image: made.clone(), borrowed: false };
                self.pixels.insert(image, entry, bytes.len(), usize::MAX, aylis_core::image_cache::limits().pixels_bytes());
                made
            }
            ImageSource::Bgra { width, height, pixels } => {
                // O contrato do tipo: opaco ou já pré-multiplicado, como o Direct2D usa (antes o
                // Skia tratava como não pré-multiplicado, e o semitransparente saía diferente; o
                // relatório do Tabernáculo, T08).
                let info = sk::ImageInfo::new((*width as i32, *height as i32), sk::ColorType::BGRA8888, sk::AlphaType::Premul, None);
                self.pixels(image, &info, pixels, *width, reuse)
            }
            ImageSource::Encoded(bytes) => {
                if let Some(cached) = self.decoded.get(image) {
                    return cached.clone();
                }
                let _profile = aylis_core::profile::scope(aylis_core::profile::Lane::Resource, || format!("imagem ({} KB)", bytes.len() / 1024));
                // O tamanho vem do cabeçalho, antes de decodificar: uma bomba de imagem não chega
                // a reservar memória.
                let decoded = sk::Image::from_encoded(sk::Data::new_copy(bytes))
                    .filter(|i| aylis_core::image::checked_size(i.width() as u32, i.height() as u32).is_ok())
                    .and_then(|i| i.make_raster_image(None, None));
                let files = aylis_core::image_cache::limits().files as usize;
                let bytes = decoded.as_ref().map_or(0, |i| i.width() as usize * i.height() as usize * 4);
                self.decoded.insert(image, decoded.clone(), bytes, files, usize::MAX);
                decoded
            }
        }
    }
}

impl Default for SkiaRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl SkiaRenderer {
    pub fn new() -> Self {
        let mut fonts = FontCollection::new();
        fonts.set_default_font_manager(sk::FontMgr::new(), None);
        Self { fonts, images: Rc::default(), font_sync: Rc::default(), layers: Rc::new(RefCell::new(aylis_core::LayerCache::named("Skia · camadas guardadas"))), released: Rc::default() }
    }

    /// Embrulha um canvas do Skia como um canvas do aylis.
    pub fn canvas<'a>(&'a self, canvas: &'a sk::Canvas) -> SkiaCanvas<'a> {
        self.make_canvas(canvas, false)
    }

    /// O canvas das pinturas do próprio renderizador (`draw_area`, `draw_areas`), que enviam à
    /// placa antes da pintura seguinte: o Skia lê os quadros em pixels sem cópia (veja
    /// [`PixelImage`]).
    /// Num canvas de fora ([`canvas`](Self::canvas)), quem pinta pode guardar o desenho para
    /// depois, e o Skia fica com a cópia dele, como antes.
    fn frame_canvas<'a>(&'a self, canvas: &'a sk::Canvas) -> SkiaCanvas<'a> {
        self.make_canvas(canvas, true)
    }

    fn make_canvas<'a>(&'a self, canvas: &'a sk::Canvas, reuse: bool) -> SkiaCanvas<'a> {
        sync_fonts(&self.fonts, &self.font_sync);
        // As camadas de um contexto já solto: a placa não as tem mais, só o cache as conta.
        let released = RELEASED_CONTEXTS.get();
        if self.released.replace(released) != released {
            self.layers.borrow_mut().retain(|image| image.is_valid(None));
        }
        SkiaCanvas { canvas, fonts: &self.fonts, images: &self.images, masks: Vec::new(), layers: &self.layers, cached: Vec::new(), reuse_frames: reuse, image_quality: aylis_core::ImageQuality::Auto }
    }

    /// Serviço de medição de texto com as mesmas fontes usadas na pintura.
    pub fn text_service(&self) -> SkiaTextService {
        SkiaTextService { fonts: self.fonts.clone(), font_sync: self.font_sync.clone() }
    }

    /// Pinta direto num buffer de pixels `0x00RRGGBB` (o formato do `softbuffer`), sem
    /// cópia. `scale` é a escala de DPI: o aylis trabalha em unidades lógicas.
    ///
    /// Devolve `false` se o buffer não tiver o tamanho `width * height`.
    pub fn render_to_pixels(
        &self,
        pixels: &mut [u32],
        width: u32,
        height: u32,
        scale: f32,
        background: Color,
        paint: impl FnOnce(&mut SkiaCanvas<'_>),
    ) -> bool {
        self.render_area_to_pixels(pixels, width, height, scale, background, None, paint)
    }

    /// Como [`render_to_pixels`](Self::render_to_pixels), repintando só `area` (unidades
    /// lógicas) por cima do que já está em `pixels` (o quadro anterior); `None` é tudo.
    #[allow(clippy::too_many_arguments)]
    pub fn render_area_to_pixels(
        &self,
        pixels: &mut [u32],
        width: u32,
        height: u32,
        scale: f32,
        background: Color,
        area: Option<aylis_core::RectF>,
        paint: impl FnOnce(&mut SkiaCanvas<'_>),
    ) -> bool {
        if width == 0 || height == 0 || pixels.len() != (width as usize) * (height as usize) {
            return false;
        }
        // BGRA em little-endian lido como u32 é 0xAARRGGBB.
        let info = sk::ImageInfo::new(
            (width as i32, height as i32),
            sk::ColorType::BGRA8888,
            sk::AlphaType::Premul,
            None,
        );
        // SAFETY: u8 não tem requisito de alinhamento e o slice cobre exatamente a mesma
        // memória dos u32, que fica emprestada só durante este bloco.
        let bytes = unsafe { std::slice::from_raw_parts_mut(pixels.as_mut_ptr().cast::<u8>(), pixels.len() * 4) };
        let Some(mut surface) = sk::surfaces::wrap_pixels(&info, bytes, Some(width as usize * 4), surface_props(background).as_ref()) else {
            return false;
        };
        self.draw_area(surface.canvas(), scale, background, area, paint);
        drop(surface);
        // Alguns backends do softbuffer exigem o byte alto zerado (só onde pintou: numa tela
        // gigante, passar em todos os pixels a cada quadro custava mais que a pintura).
        clear_alpha(pixels, width, height, scale, area.as_slice());
        true
    }

    /// Um quadro por parte em `pixels` (o quadro anterior): primeiro as cópias (os pixels que
    /// andaram, a rolagem), depois as áreas, pintadas de uma vez com o recorte nelas (`paint`
    /// recebe as áreas, para pintar só o que toca alguma, `Ui::paint_regions`). Unidades lógicas, como em
    /// [`render_area_to_pixels`](Self::render_area_to_pixels).
    #[allow(clippy::too_many_arguments)]
    pub fn render_parts_to_pixels(
        &self,
        pixels: &mut [u32],
        width: u32,
        height: u32,
        scale: f32,
        background: Color,
        moves: &[aylis_core::ScrollMove],
        areas: &[aylis_core::RectF],
        paint: impl FnOnce(&mut SkiaCanvas<'_>, &[aylis_core::RectF]),
    ) -> bool {
        if width == 0 || height == 0 || pixels.len() != (width as usize) * (height as usize) {
            return false;
        }
        // As cópias da rolagem no próprio buffer, linha a linha (`move_pixels`): antes iam por
        // uma imagem intermediária do Skia (alocar e copiar a região, desenhá-la de volta e zerar
        // o byte alto de novo), e com 2,625 a cópia custava mais que repintar (3,69 contra
        // 1,95 ms). `AYLIS_SCROLL_COPY=image` volta ao caminho antigo, para medir o antes.
        let in_buffer = scroll_copy_in_buffer();
        if in_buffer {
            move_pixels(pixels, width, height, scale, moves);
        }
        let info = sk::ImageInfo::new((width as i32, height as i32), sk::ColorType::BGRA8888, sk::AlphaType::Premul, None);
        // SAFETY: como em `render_area_to_pixels`.
        let bytes = unsafe { std::slice::from_raw_parts_mut(pixels.as_mut_ptr().cast::<u8>(), pixels.len() * 4) };
        let Some(mut surface) = sk::surfaces::wrap_pixels(&info, bytes, Some(width as usize * 4), surface_props(background).as_ref()) else {
            return false;
        };
        if !in_buffer {
            apply_moves(&mut surface, scale, moves);
        }
        self.draw_areas(surface.canvas(), scale, background, areas, paint);
        drop(surface);
        clear_alpha(pixels, width, height, scale, areas);
        // Copiados no buffer, os pixels vêm de quadros já entregues, com o byte alto já zerado;
        // pela imagem do Skia, ele volta.
        if !in_buffer && !moves.is_empty() {
            let moved: Vec<aylis_core::RectF> = moves.iter().map(|m| m.rect.offset(m.delta.x, m.delta.y)).collect();
            clear_alpha(pixels, width, height, scale, &moved);
        }
        true
    }

    /// Pinta numa imagem e devolve o PNG (útil para testes e capturas de tela).
    pub fn render_png(
        &self,
        width: u32,
        height: u32,
        scale: f32,
        background: Color,
        paint: impl FnOnce(&mut SkiaCanvas<'_>),
    ) -> Option<Vec<u8>> {
        aylis_core::image::checked_size(width, height).ok()?;
        let info = sk::ImageInfo::new_n32_premul((width as i32, height as i32), None);
        let mut surface = sk::surfaces::raster(&info, None, surface_props(background).as_ref())?;
        self.draw(surface.canvas(), scale, background, paint);
        let image = surface.image_snapshot();
        let data = image.encode(None, sk::EncodedImageFormat::PNG, 100)?;
        Some(data.as_bytes().to_vec())
    }

    /// Pinta numa imagem e devolve os pixels RGBA (4 bytes por pixel, linha a linha).
    pub fn render_rgba(
        &self,
        width: u32,
        height: u32,
        scale: f32,
        background: Color,
        paint: impl FnOnce(&mut SkiaCanvas<'_>),
    ) -> Option<Vec<u8>> {
        aylis_core::image::checked_size(width, height).ok()?;
        // O subpixel do rasterizador só sai no formato nativo (BGRA, o da janela): com ele, a
        // pintura vai nesse formato e a leitura converte para RGBA.
        let props = surface_props(background);
        let info = if props.is_some() { sk::ImageInfo::new_n32_premul((width as i32, height as i32), None) } else { rgba_info(width, height) };
        let mut surface = sk::surfaces::raster(&info, None, props.as_ref())?;
        self.draw(surface.canvas(), scale, background, paint);
        read_rgba(&mut surface, width, height)
    }

    pub(crate) fn draw(&self, canvas: &sk::Canvas, scale: f32, background: Color, paint: impl FnOnce(&mut SkiaCanvas<'_>)) {
        self.draw_area(canvas, scale, background, None, paint);
    }

    /// Como [`draw_area`](Self::draw_area), com várias áreas pintadas de uma vez: o recorte é
    /// a união delas (nos pixels inteiros) e `paint` recebe as áreas (um controle caro que
    /// aparece em duas áreas é pintado uma vez só; um que não toca nenhuma, nem é pintado).
    pub(crate) fn draw_areas(&self, canvas: &sk::Canvas, scale: f32, background: Color, areas: &[aylis_core::RectF], paint: impl FnOnce(&mut SkiaCanvas<'_>, &[aylis_core::RectF])) {
        if areas.is_empty() {
            return;
        }
        self.images.borrow_mut().frame_started();
        let mut region = sk::Region::new();
        let mut pixels = 0i64;
        for a in areas {
            let r = pixel_rect(*a, scale);
            pixels += r.width() as i64 * r.height() as i64;
            region.op_rect(r, sk::region::RegionOp::Union);
        }
        self.draw_region(canvas, scale, background, &region, pixels, |c| paint(c, areas));
    }

    /// Como [`draw`](Self::draw), só na área `area` (unidades lógicas): o resto do canvas
    /// fica como estava (a imagem do quadro anterior). O recorte é sem suavização, nos
    /// pixels inteiros, para não aparecer emenda na borda.
    pub(crate) fn draw_area(&self, canvas: &sk::Canvas, scale: f32, background: Color, area: Option<aylis_core::RectF>, paint: impl FnOnce(&mut SkiaCanvas<'_>)) {
        self.images.borrow_mut().frame_started();
        match area {
            Some(a) => {
                let r = pixel_rect(a, scale);
                self.draw_region(canvas, scale, background, &sk::Region::from_rect(r), r.width() as i64 * r.height() as i64, paint)
            }
            None => {
                canvas.save();
                canvas.clear(to_sk(background));
                canvas.scale((scale, scale));
                paint(&mut self.frame_canvas(canvas));
                canvas.restore();
            }
        }
    }

    /// Pinta só em `region` (pixels do canvas). Na CPU, a pintura vai para uma superfície à
    /// parte, [`REGION_MARGIN`] pixels maior de cada lado, e só a região volta ao canvas: o
    /// rasterizador do Skia corta as curvas na borda do recorte e as refaz em retas de novo,
    /// e um círculo cortado pela área (o polegar de um TrackBar ao lado do controle que mudou)
    /// saía com a beirada até uns 100 tons diferente da pintura inteira, até 4 pixels para
    /// dentro. Com a margem, o corte fica fora do que volta. Pintam direto: a GPU (que recorta
    /// sem refazer as curvas), as áreas espalhadas (o retângulo que as junta passa do dobro
    /// delas: a tela gigante, deslizando, ia de 3 para 8 ms) e as grandes (mais de
    /// [`REGION_ASIDE_MAX`] pixels), em que copiar custa mais que a beirada vale.
    fn draw_region(&self, canvas: &sk::Canvas, scale: f32, background: Color, region: &sk::Region, pixels: i64, paint: impl FnOnce(&mut SkiaCanvas<'_>)) {
        let size = canvas.base_layer_size();
        let device = sk::IRect::from_wh(size.width, size.height);
        let bounds = region.bounds();
        let outer = sk::IRect::from_ltrb(bounds.left - REGION_MARGIN, bounds.top - REGION_MARGIN, bounds.right + REGION_MARGIN, bounds.bottom + REGION_MARGIN);
        let outer = sk::IRect::intersect(&outer, &device).unwrap_or_default();
        let together = bounds.width() as i64 * bounds.height() as i64 <= pixels * 2;
        let small = together && (outer.width() as i64 * outer.height() as i64) <= REGION_ASIDE_MAX;
        #[cfg(any(feature = "gl", feature = "metal"))]
        let gpu = canvas.direct_context().is_some();
        #[cfg(not(any(feature = "gl", feature = "metal")))]
        let gpu = false;
        let info = canvas.image_info().with_dimensions(outer.size());
        let aside = if small && !gpu && !outer.is_empty() { canvas.new_surface(&info, None) } else { None };
        canvas.save();
        canvas.clip_region(region, sk::ClipOp::Intersect);
        match aside {
            Some(mut surface) => {
                let target = surface.canvas();
                target.clear(to_sk(background));
                target.translate((-outer.left as f32, -outer.top as f32));
                target.scale((scale, scale));
                paint(&mut self.frame_canvas(target));
                let mut copy = sk::Paint::default();
                copy.set_blend_mode(sk::BlendMode::Src);
                canvas.draw_image(surface.image_snapshot(), (outer.left as f32, outer.top as f32), Some(&copy));
            }
            None => {
                canvas.clear(to_sk(background));
                canvas.scale((scale, scale));
                paint(&mut self.frame_canvas(canvas));
            }
        }
        canvas.restore();
    }
}

/// Quanto a superfície da pintura por parte passa da área, em pixels (veja
/// [`SkiaRenderer::draw_region`]): com 16, a beirada de um círculo cortado muda no máximo uns
/// poucos tons (com 4, ainda uns 45).
const REGION_MARGIN: i32 = 16;

/// Até quantos pixels a pintura por parte vai para a superfície à parte (uns 2 MB).
const REGION_ASIDE_MAX: i64 = 512 * 1024;

/// A área (unidades lógicas) alargada até os pixels inteiros.
fn pixel_rect(a: aylis_core::RectF, scale: f32) -> sk::IRect {
    sk::IRect::from_ltrb((a.x * scale).floor() as i32, (a.y * scale).floor() as i32, (a.right() * scale).ceil() as i32, (a.bottom() * scale).ceil() as i32)
}

#[cfg(feature = "gl")]
thread_local! {
    /// O contexto OpenGL do quadro sendo pintado (função das funções e identificação),
    /// para quem desenha por fora, como o 3D, usar o mesmo.
    static GL_FRAME: std::cell::Cell<Option<(usize, usize)>> = const { std::cell::Cell::new(None) };
    /// Quantas vezes a tela da janela sendo pintada passa do branco (o EDR do macOS; 1,0 sem
    /// HDR): o `hdr_headroom` do canvas.
    static HDR_HEADROOM: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

#[cfg(feature = "metal")]
thread_local! {
    /// O `MTLDevice` do quadro sendo pintado (0: nenhum), para o vídeo entregar texturas dele.
    static METAL_FRAME: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Canvas do aylis sobre um canvas do Skia.
pub struct SkiaCanvas<'a> {
    canvas: &'a sk::Canvas,
    fonts: &'a FontCollection,
    images: &'a RefCell<ImageCache>,
    /// Máscaras abertas: com `inverse`.
    masks: Vec<bool>,
    layers: &'a RefCell<aylis_core::LayerCache<sk::Image>>,
    /// Os `begin_cached` abertos (`None`: não deu para guardar, desenha direto).
    cached: Vec<Option<CacheState<'a>>>,
    /// Pintura do próprio renderizador: o Skia lê os quadros em pixels sem cópia (veja
    /// [`PixelImage`]).
    reuse_frames: bool,
    /// Como as imagens reduzidas saem ([`Canvas::set_image_quality`]).
    image_quality: aylis_core::ImageQuality,
}

/// Um desenho sendo guardado: o canvas de antes e a superfície onde ele vai.
struct CacheState<'a> {
    main: &'a sk::Canvas,
    surface: sk::Surface,
    key: u64,
    /// A chave do núcleo (para soltar pela `forget_cached`).
    owner: u64,
    at: (f32, f32),
}

impl SkiaCanvas<'_> {
    /// O canvas do Skia por baixo, para quem quiser desenhar algo que o trait não cobre.
    pub fn skia(&self) -> &sk::Canvas {
        self.canvas
    }
}

impl SkiaCanvas<'_> {
    /// Desenha um parágrafo de uma linha no retângulo, com os alinhamentos do estilo.
    fn paint_line(&mut self, paragraph: &Paragraph, rect: RectF, style: &TextStyle) {
        let width = line_width(paragraph, style);
        let x = match style.h_align {
            TextAlign::Leading | TextAlign::Justify => rect.x,
            TextAlign::Center => rect.x + (rect.width - width) / 2.0,
            TextAlign::Trailing => rect.right() - width,
        };
        let free = rect.height - paragraph.height();
        let y = match style.v_align {
            TextAlign::Leading | TextAlign::Justify => rect.y,
            TextAlign::Center => rect.y + free / 2.0,
            TextAlign::Trailing => rect.y + free,
        };
        self.paint_paragraph(paragraph, x + spacing_shift(style), y);
    }

    /// Pinta com a linha de base num pixel inteiro do aparelho. O Skia já a arredonda, mas a que cai
    /// no meio de dois pixels ia para um ou para outro conforme o resto da conta: rolando por cópia
    /// numa escala quebrada, a mesma linha saía um pixel acima ou abaixo da pintura inteira. A conta
    /// em 1/64 de pixel tira esse resto.
    fn paint_paragraph(&self, paragraph: &Paragraph, x: f32, y: f32) {
        let m = self.canvas.local_to_device_as_3x3();
        let mut y = y;
        if m.skew_x() == 0.0 && m.skew_y() == 0.0 && m.scale_y() > 0.0 {
            // O Skia soma a altura da letra já arredondada, em pontos.
            let baseline = m.scale_y() * (y + paragraph.alphabetic_baseline().round()) + m.translate_y();
            let pixel = ((baseline * 64.0).round() / 64.0 + 0.5).floor();
            y += (pixel - baseline) / m.scale_y();
        }
        paragraph.paint(self.canvas, (x, y));
    }
}

impl<'a> Canvas for SkiaCanvas<'a> {
    fn device_scale(&self) -> f32 {
        let m = self.canvas.local_to_device_as_3x3();
        (m.scale_x() * m.scale_y() - m.skew_x() * m.skew_y()).abs().sqrt()
    }

    #[cfg(feature = "gl")]
    fn hdr_headroom(&self) -> f32 {
        HDR_HEADROOM.try_with(|h| h.get()).unwrap_or(1.0)
    }

    #[cfg(any(feature = "gl", feature = "metal"))]
    fn gpu_device(&self) -> Option<aylis_core::GpuDevice> {
        self.canvas.direct_context()?;
        #[cfg(feature = "metal")]
        if let Some(device) = METAL_FRAME.try_with(|m| m.get()).ok().filter(|d| *d != 0) {
            return Some(aylis_core::GpuDevice::Metal { device });
        }
        #[cfg(feature = "gl")]
        if let Some((loader, context)) = GL_FRAME.try_with(|g| g.get()).ok().flatten() {
            return Some(aylis_core::GpuDevice::OpenGl { loader, context });
        }
        None
    }

    #[cfg(any(feature = "gl", feature = "metal"))]
    fn draw_gpu_surface(&mut self, dest: RectF, surface: &aylis_core::GpuSurface) -> bool {
        use skia_safe::gpu;
        let Some(mut context) = self.canvas.direct_context() else { return false };
        // A textura, a ordem das cores e a parte visível (`None`: toda).
        let (backend, color, visible): (gpu::BackendTexture, sk::ColorType, Option<sk::Rect>) = match *surface {
            #[cfg(feature = "gl")]
            aylis_core::GpuSurface::GlTexture { texture, width, height, .. } => {
                // Quem desenhou mexeu no estado do OpenGL: o Skia não pode confiar no que guardou.
                context.reset(None);
                let info = gpu::gl::TextureInfo { target: 0x0DE1, id: texture, format: 0x8058, ..Default::default() };
                // SAFETY: a textura é do contexto deste canvas e vive até o fim do quadro.
                (unsafe { gpu::backend_textures::make_gl((width as i32, height as i32), gpu::Mipmapped::No, info, "aylis-3d") }, sk::ColorType::RGBA8888, None)
            }
            #[cfg(all(feature = "gl", target_os = "android"))]
            aylis_core::GpuSurface::AndroidBuffer { buffer, width, height, left, top, buffer_width, buffer_height, .. } => {
                let Some(texture) = android_buffer::texture(buffer) else { return false };
                // A textura foi ligada por fora do Skia.
                context.reset(None);
                let info = gpu::gl::TextureInfo { target: android_buffer::TEXTURE_EXTERNAL, id: texture, format: 0x8058, ..Default::default() };
                // SAFETY: a textura acabou de ser criada neste contexto e só sai depois do flush.
                let backend = unsafe { gpu::backend_textures::make_gl((buffer_width as i32, buffer_height as i32), gpu::Mipmapped::No, info, "aylis-video") };
                let whole = (left, top, width, height) == (0, 0, buffer_width, buffer_height);
                (backend, sk::ColorType::RGBA8888, (!whole).then(|| sk::Rect::from_xywh(left as f32, top as f32, width as f32, height as f32)))
            }
            #[cfg(feature = "metal")]
            aylis_core::GpuSurface::MetalTexture { texture, width, height, .. } => {
                // SAFETY: quem entregou garante uma `MTLTexture` BGRA8 viva, do aparelho deste canvas.
                let backend = unsafe {
                    let info = gpu::mtl::TextureInfo::new(texture as gpu::mtl::Handle);
                    gpu::backend_textures::make_mtl((width as i32, height as i32), gpu::Mipmapped::No, &info, "aylis-video")
                };
                (backend, sk::ColorType::BGRA8888, None)
            }
            _ => return false,
        };
        let Some(image) = gpu::images::borrow_texture_from(&mut context, &backend, gpu::SurfaceOrigin::TopLeft, color, sk::AlphaType::Premul, None) else {
            return false;
        };
        let paint = sk::Paint::default();
        self.canvas.draw_image_rect_with_sampling_options(
            image,
            // Sem ler além da borda visível: o resto do buffer é enchimento do decodificador.
            visible.as_ref().map(|r| (r, sk::canvas::SrcRectConstraint::Strict)),
            sk::Rect::from_xywh(dest.x, dest.y, dest.width, dest.height),
            sk::SamplingOptions::new(sk::FilterMode::Linear, sk::MipmapMode::None),
            &paint,
        );
        true
    }

    #[cfg(feature = "gl")]
    fn gpu_state_changed(&mut self) {
        if let Some(mut context) = self.canvas.direct_context() {
            context.reset(None);
        }
    }

    fn save(&mut self) {
        self.canvas.save();
    }

    fn restore(&mut self) {
        self.canvas.restore();
    }

    fn translate(&mut self, dx: f32, dy: f32) {
        self.canvas.translate((dx, dy));
    }

    fn scale(&mut self, sx: f32, sy: f32) {
        self.canvas.scale((sx, sy));
    }

    fn rotate(&mut self, degrees: f32) {
        self.canvas.rotate(degrees, None);
    }

    fn clip_rect(&mut self, rect: RectF) {
        self.canvas.clip_rect(to_rect(rect), sk::ClipOp::Intersect, true);
    }

    fn save_layer(&mut self, opacity: f32) {
        self.canvas.save_layer_alpha_f(None, opacity);
    }

    fn save_layer_blend(&mut self, opacity: f32, mode: aylis_core::BlendMode, bounds: RectF) {
        use aylis_core::BlendMode as B;
        let blend = match mode {
            B::Normal => sk::BlendMode::SrcOver,
            B::Multiply => sk::BlendMode::Multiply,
            B::Screen => sk::BlendMode::Screen,
            B::Overlay => sk::BlendMode::Overlay,
            B::Darken => sk::BlendMode::Darken,
            B::Lighten => sk::BlendMode::Lighten,
            B::ColorDodge => sk::BlendMode::ColorDodge,
            B::ColorBurn => sk::BlendMode::ColorBurn,
            B::HardLight => sk::BlendMode::HardLight,
            B::SoftLight => sk::BlendMode::SoftLight,
            B::Difference => sk::BlendMode::Difference,
            B::Exclusion => sk::BlendMode::Exclusion,
            B::Hue => sk::BlendMode::Hue,
            B::Saturation => sk::BlendMode::Saturation,
            B::Color => sk::BlendMode::Color,
            B::Luminosity => sk::BlendMode::Luminosity,
        };
        let mut paint = sk::Paint::default();
        paint.set_alpha_f(opacity).set_blend_mode(blend);
        let bounds = to_rect(bounds);
        self.canvas.save_layer(&sk::canvas::SaveLayerRec::default().bounds(&bounds).paint(&paint));
    }

    fn save_layer_effects(&mut self, effects: &aylis_core::Effects, bounds: RectF) {
        let mut paint = sk::Paint::default();
        if let Some(m) = effects.color_matrix() {
            paint.set_color_filter(sk::color_filters::matrix_row_major(&m, None));
        }
        if effects.blur > 0.0 {
            // As cores antes, como nos outros renderizadores: o filtro de cor entra no de imagem.
            let colors = paint.color_filter().and_then(|f| sk::image_filters::color_filter(f, None, None));
            paint.set_color_filter(None);
            paint.set_image_filter(sk::image_filters::blur((effects.blur, effects.blur), sk::TileMode::Decal, colors, None));
        }
        let bounds = to_rect(bounds);
        self.canvas.save_layer(&sk::canvas::SaveLayerRec::default().bounds(&bounds).paint(&paint));
    }

    fn backdrop_blur(&mut self, rect: RectF, radius: f32, blur: f32) -> bool {
        let Some(filter) = sk::image_filters::blur((blur, blur), sk::TileMode::Clamp, None, None) else { return false };
        self.canvas.save();
        self.canvas.clip_rrect(sk::RRect::new_rect_xy(to_rect(rect), radius, radius), sk::ClipOp::Intersect, true);
        let bounds = to_rect(rect);
        self.canvas.save_layer(&sk::canvas::SaveLayerRec::default().bounds(&bounds).backdrop(&filter));
        self.canvas.restore();
        self.canvas.restore();
        true
    }

    fn caches_glyphs(&self) -> bool {
        // O cache de glifos do Skia: o emoji colorido redesenhado custa como uma imagem.
        true
    }

    fn set_image_quality(&mut self, quality: aylis_core::ImageQuality) {
        self.image_quality = quality;
    }

    fn image_quality(&self) -> aylis_core::ImageQuality {
        self.image_quality
    }

    fn begin_cached(&mut self, key: u64, r: RectF) -> bool {
        use std::hash::{Hash, Hasher};
        let m = self.canvas.local_to_device_as_3x3();
        // Só sem giro: a imagem vai para a tela pixel a pixel.
        if m.skew_x() != 0.0 || m.skew_y() != 0.0 || m.scale_x() <= 0.0 || m.scale_y() <= 0.0 || m.has_perspective() {
            self.cached.push(None);
            return false;
        }
        let x0 = (r.x * m.scale_x() + m.translate_x()).round();
        let y0 = (r.y * m.scale_y() + m.translate_y()).round();
        let (w, h) = ((r.width * m.scale_x()).ceil(), (r.height * m.scale_y()).ceil());
        if w < 1.0 || h < 1.0 || w > 8192.0 || h > 8192.0 {
            self.cached.push(None);
            return false;
        }
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (key, w as u32, h as u32, m.scale_x().to_bits(), m.scale_y().to_bits()).hash(&mut hasher);
        // Na GPU, a imagem guardada é uma textura do contexto da janela que a desenhou, e o
        // renderizador é um só para todas as janelas: a chave leva o contexto (a aba de código
        // arrastada para uma janela nova achava a imagem da outra e o minimapa ficava vazio;
        // relatado pelo autor em 07/11).
        #[cfg(any(feature = "gl", feature = "metal"))]
        if let Some(context) = self.canvas.direct_context() {
            format!("{:?}", context.id()).hash(&mut hasher);
        }
        let full = hasher.finish();
        if let Some(image) = self.layers.borrow_mut().get(full) {
            draw_at_device(self.canvas, image, (x0, y0));
            return true;
        }
        // Sem lugar no limite das camadas (`image_cache.layers_mb`), ou um passo do zoom animado:
        // desenha direto.
        if !self.layers.borrow_mut().worth_keeping(key, full, w as usize * h as usize * 4) {
            self.cached.push(None);
            return false;
        }
        let info = sk::ImageInfo::new_n32_premul((w as i32, h as i32), None);
        // A camada guardada é transparente: sem o subpixel (o texto nela em cinza).
        let Some(mut surface) = self.canvas.new_surface(&info, Some(&sk::SurfaceProps::default())) else {
            self.cached.push(None);
            return false;
        };
        // SAFETY: o canvas é da superfície, que fica guardada em `cached` (no heap do Skia,
        // não anda com o `Surface`) até o `end_cached`, que volta para `main` antes de soltá-la.
        let target: &'a sk::Canvas = unsafe { &*std::ptr::from_ref(surface.canvas()) };
        target.clear(sk::Color::TRANSPARENT);
        // A mesma escala; a origem da imagem é o canto dela na tela.
        target.translate((-x0, -y0));
        target.concat(&m);
        let main = std::mem::replace(&mut self.canvas, target);
        self.cached.push(Some(CacheState { main, surface, key: full, owner: key, at: (x0, y0) }));
        false
    }

    fn end_cached(&mut self) {
        let Some(mut state) = self.cached.pop().flatten() else { return };
        self.canvas = state.main;
        let image = state.surface.image_snapshot();
        drop(state.surface);
        draw_at_device(self.canvas, &image, state.at);
        // O limite é em bytes (`image_cache.layers_mb`): cada destaque novo de um mapa é uma
        // imagem nova, e sai a usada há mais tempo.
        let bytes = image.width().max(0) as usize * image.height().max(0) as usize * 4;
        self.layers.borrow_mut().insert(state.owner, state.key, image, bytes);
    }

    fn forget_cached(&mut self, key: u64) {
        self.layers.borrow_mut().forget(key);
    }

    fn begin_masked(&mut self, inverse: bool) -> bool {
        self.canvas.save_layer(&sk::canvas::SaveLayerRec::default());
        self.masks.push(inverse);
        true
    }

    fn begin_mask(&mut self) {
        let inverse = self.masks.last().copied().unwrap_or(false);
        let mut paint = sk::Paint::default();
        paint.set_blend_mode(if inverse { sk::BlendMode::DstOut } else { sk::BlendMode::DstIn });
        self.canvas.save_layer(&sk::canvas::SaveLayerRec::default().paint(&paint));
    }

    // O brilho da máscara vira o alfa (o `LumaColorFilter`, nas cores pré-multiplicadas: o
    // brilho vezes o alfa), e o resultado recorta o conteúdo.
    fn begin_luminance_mask(&mut self) {
        let inverse = self.masks.last().copied().unwrap_or(false);
        let mut paint = sk::Paint::default();
        paint.set_blend_mode(if inverse { sk::BlendMode::DstOut } else { sk::BlendMode::DstIn });
        paint.set_color_filter(sk::luma_color_filter::new());
        self.canvas.save_layer(&sk::canvas::SaveLayerRec::default().paint(&paint));
    }

    fn end_mask(&mut self) {
        if self.masks.pop().is_some() {
            self.canvas.restore();
            self.canvas.restore();
        }
    }

    fn clip_path(&mut self, path: &aylis_core::Path, inverse: bool) {
        let op = if inverse { sk::ClipOp::Difference } else { sk::ClipOp::Intersect };
        self.canvas.clip_path(&to_path(path), op, true);
    }

    fn fill_rect(&mut self, rect: RectF, radius: f32, brush: &Brush) {
        let paint = fill_paint(brush);
        if radius > 0.0 {
            self.canvas.draw_rrect(sk::RRect::new_rect_xy(to_rect(rect), radius, radius), &paint);
        } else {
            self.canvas.draw_rect(to_rect(rect), &paint);
        }
    }

    /// O traço fica do lado de dentro do retângulo, para não ser cortado pelo clip do pai.
    fn stroke_rect(&mut self, rect: RectF, radius: f32, stroke: &Stroke) {
        if stroke.width <= 0.0 {
            return;
        }
        let inset = rect.inflate(-stroke.width / 2.0);
        let paint = stroke_paint(stroke);
        if radius > 0.0 {
            let r = (radius - stroke.width / 2.0).max(0.0);
            self.canvas.draw_rrect(sk::RRect::new_rect_xy(to_rect(inset), r, r), &paint);
        } else {
            self.canvas.draw_rect(to_rect(inset), &paint);
        }
    }

    fn fill_ellipse(&mut self, rect: RectF, brush: &Brush) {
        self.canvas.draw_oval(to_rect(rect), &fill_paint(brush));
    }

    fn stroke_ellipse(&mut self, rect: RectF, stroke: &Stroke) {
        if stroke.width > 0.0 {
            self.canvas.draw_oval(to_rect(rect.inflate(-stroke.width / 2.0)), &stroke_paint(stroke));
        }
    }

    fn draw_line(&mut self, from: PointF, to: PointF, stroke: &Stroke) {
        self.canvas.draw_line((from.x, from.y), (to.x, to.y), &stroke_paint(stroke));
    }

    fn fill_path(&mut self, path: &aylis_core::Path, brush: &Brush) {
        self.canvas.draw_path(&to_path(path), &fill_paint(brush));
    }

    fn stroke_path(&mut self, path: &aylis_core::Path, stroke: &Stroke) {
        if stroke.width > 0.0 {
            self.canvas.draw_path(&to_path(path), &stroke_paint(stroke));
        }
    }

    fn draw_shadow(&mut self, rect: RectF, radius: f32, shadow: &aylis_core::Shadow) {
        if shadow.color.a == 0 {
            return;
        }
        let r = rect.inflate(shadow.spread);
        let r = RectF::new(r.x + shadow.offset.x, r.y + shadow.offset.y, r.width, r.height);
        let mut paint = sk::Paint::default();
        paint.set_anti_alias(true);
        paint.set_color(to_sk(shadow.color));
        if shadow.blur > 0.0 {
            // O "raio" do CSS equivale a ~2 sigmas.
            paint.set_mask_filter(sk::MaskFilter::blur(sk::BlurStyle::Normal, shadow.blur / 2.0, false));
        }
        let radius = (radius + shadow.spread).max(0.0);
        self.canvas.draw_rrect(sk::RRect::new_rect_xy(to_rect(r), radius, radius), &paint);
    }

    fn draw_text(&mut self, text: &str, rect: RectF, style: &TextStyle) {
        if text.is_empty() || rect.width <= 0.0 {
            return;
        }
        // Linhas pela regra comum (quebra e reticências iguais em todos os renderizadores).
        let fonts = self.fonts;
        let mut plain = style.clone();
        plain.h_align = TextAlign::Leading;
        plain.wrap = true; // sem o "…" do próprio Skia: o corte já vem feito
        // Caso comum (uma linha que cabe, ou sem corte): um parágrafo só.
        if !style.wrap && !text.contains('\n') {
            let mut paragraph = line_paragraph(fonts, text, &plain);
            let width = line_width(&paragraph, &plain);
            if width > rect.width && style.trimming != aylis_core::Trimming::None {
                let mut measure = |s: &str| measure_line(fonts, s, &plain).width;
                let cut = aylis_core::text::trim_line(text, rect.width, style.trimming, &mut measure);
                paragraph = line_paragraph(fonts, &cut, &plain);
            }
            self.paint_line(&paragraph, rect, style);
            return;
        }
        let line_height = measure_line(fonts, "Ag", &plain).height.max(1.0);
        let max_lines = ((rect.height + 1.0) / line_height).floor().max(1.0) as usize;
        let mut measure = |s: &str| measure_line(fonts, s, &plain).width;
        let lines = aylis_core::text::layout_lines_marked(text, rect.width, max_lines, style.wrap, style.trimming, &mut measure);
        let total = line_height * lines.len() as f32;
        let top = match style.v_align {
            TextAlign::Leading | TextAlign::Justify => rect.y,
            TextAlign::Center => rect.y + (rect.height - total) / 2.0,
            TextAlign::Trailing => rect.bottom() - total,
        };
        for (i, (line, end)) in lines.iter().enumerate() {
            if line.is_empty() {
                continue;
            }
            // Justificado: cada palavra no lugar dela (a última linha do parágrafo fica à
            // esquerda).
            let words = (style.h_align == TextAlign::Justify && !end).then(|| aylis_core::text::justify_line(line, rect.width, &mut measure)).flatten();
            if let Some(words) = words {
                for (x, word) in words {
                    self.paint_paragraph(&line_paragraph(fonts, &word, &plain), rect.x + x + spacing_shift(style), top + line_height * i as f32);
                }
                continue;
            }
            let paragraph = line_paragraph(fonts, line, &plain);
            let width = line_width(&paragraph, &plain);
            let x = match style.h_align {
                TextAlign::Leading | TextAlign::Justify => rect.x,
                TextAlign::Center => rect.x + (rect.width - width) / 2.0,
                TextAlign::Trailing => rect.right() - width,
            };
            self.paint_paragraph(&paragraph, x + spacing_shift(style), top + line_height * i as f32);
        }
    }

    fn measure_text(&mut self, text: &str, style: &TextStyle) -> SizeF {
        measure_line(self.fonts, text, style)
    }

    fn measure_text_wrapped(&mut self, text: &str, style: &TextStyle, max_width: f32) -> SizeF {
        let fonts = self.fonts;
        let mut plain = style.clone();
        plain.h_align = TextAlign::Leading;
        plain.wrap = true;
        WRAPPED.with(|w| {
            w.borrow_mut().get_or(text, style, max_width, || {
                let line_height = measure_line(fonts, "Ag", &plain).height.max(1.0);
                aylis_core::canvas::wrapped_size(text, max_width, line_height, &mut |s| measure_line(fonts, s, &plain).width)
            })
        })
    }

    fn draw_image(&mut self, image: &Image, src: RectF, dest: RectF, opacity: f32) {
        let Some(sk_image) = self.images.borrow_mut().get(image, self.reuse_frames) else { return };
        let mut paint = sk::Paint::default();
        paint.set_anti_alias(true);
        paint.set_alpha_f(opacity.clamp(0.0, 1.0));
        // Reduzida a menos da metade (em pixels da tela), o linear lê só 2 × 2 pixels do original
        // por pixel e a imagem serrilha: ali vão os mipmaps (a média da área, como o Direct2D com o
        // cúbico de alta qualidade). No tamanho real e na ampliação, o linear de sempre.
        let m = self.canvas.local_to_device_as_3x3();
        let (sx, sy) = ((m.scale_x() * m.scale_x() + m.skew_y() * m.skew_y()).sqrt(), (m.skew_x() * m.skew_x() + m.scale_y() * m.scale_y()).sqrt());
        let reduced = src.width > 0.0 && src.height > 0.0 && (dest.width * sx / src.width < 0.5 || dest.height * sy / src.height < 0.5);
        // Os mipmaps saem da própria imagem e ficam no cache do Skia (o da imagem na memória e o
        // da textura na placa): a redução seguinte da mesma imagem não os refaz. O quadro de um
        // fluxo (vídeo, câmera) dura uma entrega: montar os mipmaps de cada um custava mais que
        // o resto da pintura, e ele vai pelo linear (veja `Image::as_frame`), como tudo com
        // `image_quality = fast`.
        let fast = self.image_quality == aylis_core::ImageQuality::Fast;
        let mipmap = if reduced && !image.is_frame() && !fast { sk::MipmapMode::Linear } else { sk::MipmapMode::None };
        let sampling = sk::SamplingOptions::new(sk::FilterMode::Linear, mipmap);
        self.canvas.draw_image_rect_with_sampling_options(
            &sk_image,
            Some((&to_rect(src), sk::canvas::SrcRectConstraint::Fast)),
            to_rect(dest),
            sampling,
            &paint,
        );
    }

    fn image_size(&mut self, image: &Image) -> Option<SizeF> {
        if let Some(size) = image.known_size() {
            return Some(size);
        }
        let decoded = self.images.borrow_mut().get(image, self.reuse_frames)?;
        Some(SizeF::new(decoded.width() as f32, decoded.height() as f32))
    }

    fn clip_round_rect(&mut self, rect: RectF, radius: f32) {
        let rrect = sk::RRect::new_rect_xy(to_rect(rect), radius, radius);
        self.canvas.clip_rrect(rrect, sk::ClipOp::Intersect, true);
    }
}

fn measure_line(fonts: &FontCollection, text: &str, style: &TextStyle) -> SizeF {
    if text.is_empty() {
        return SizeF::new(0.0, style.font.size * 1.3);
    }
    // O texto longo, em blocos somados: montar um parágrafo de 1 MB de texto só para a
    // largura passava de 1 GB e de meio segundo. A diferença é só o kerning entre o fim de um
    // bloco e o começo do outro.
    if text.len() > LONG_TEXT {
        let (mut width, mut height, mut start) = (0.0f32, 0.0f32, 0usize);
        while start < text.len() {
            let mut end = (start + LONG_TEXT / 4).min(text.len());
            while !text.is_char_boundary(end) {
                end += 1;
            }
            let paragraph = line_paragraph(fonts, &text[start..end], style);
            width += line_width(&paragraph, style) + style.letter_spacing;
            height = height.max(paragraph.height());
            start = end;
        }
        return SizeF::new(width - style.letter_spacing, height);
    }
    // Só o tamanho, num cache à parte e leve (como as larguras do Direct2D): a quebra mede
    // muitos trechos (cada começo de linha até a próxima palavra), e com eles no cache dos
    // parágrafos 1000 rótulos com quebra (a grade de vídeos com marca d'água) passavam do
    // limite a cada quadro, o cache se esvaziava e cada medida e cada desenho montavam o
    // parágrafo de novo. A cor e o alinhamento não mudam o tamanho.
    if !width_cache_enabled() {
        // O caminho de antes (a medida pelo cache dos parágrafos), para comparar.
        let paragraph = line_paragraph(fonts, text, style);
        return SizeF::new(line_width(&paragraph, style), paragraph.height());
    }
    let mut key = line_key(fonts, text, style);
    key.color = 0;
    key.align = 0;
    if let Some(size) = WIDTHS.with(|w| w.borrow().get(&key).copied()) {
        return size;
    }
    let mut paragraph = build_paragraph(fonts, text, style);
    paragraph.layout(1.0e6);
    let size = SizeF::new(line_width(&paragraph, style), paragraph.height());
    WIDTHS.with(|w| {
        let mut w = w.borrow_mut();
        if w.len() >= MAX_WIDTHS {
            w.clear();
        }
        w.insert(key, size);
    });
    size
}

/// Quantos tamanhos o cache de medidas guarda antes de esvaziar (texto e número: alguns MB no
/// máximo; o `WIDTH_CACHE` do Direct2D).
const MAX_WIDTHS: usize = 65_536;

/// `AYLIS_TEXT_WIDTH_CACHE=0` desliga o cache de medidas (medir sem ele, o "antes" do
/// `text_grid` em `tests/text_grid.rs`); lido uma vez.
fn width_cache_enabled() -> bool {
    thread_local! {
        static ON: bool = std::env::var("AYLIS_TEXT_WIDTH_CACHE").map_or(true, |v| v != "0");
    }
    ON.with(|on| *on)
}

/// O Skia põe metade do `letter_spacing` antes de cada letra e metade depois; o Direct2D e o
/// navegador, tudo depois. O parágrafo anda meio espaço para a esquerda para as letras caírem no
/// mesmo lugar nos três.
fn spacing_shift(style: &TextStyle) -> f32 {
    -style.letter_spacing / 2.0
}

/// A largura de um parágrafo de uma linha: o Skia põe o `letter_spacing` depois de cada letra,
/// e a regra do `TextStyle` não conta o da última (igual no Direct2D e no navegador).
fn line_width(paragraph: &Paragraph, style: &TextStyle) -> f32 {
    paragraph.max_intrinsic_width() - style.letter_spacing
}

/// A chave de um parágrafo de uma linha já montado: o texto e tudo do estilo que muda a forma
/// ou a cor das letras.
#[derive(Clone, PartialEq, Eq, Hash)]
struct LineKey {
    text: String,
    family: String,
    size: u32,
    weight: u16,
    flags: u8,
    color: u32,
    align: u8,
    /// O `letter_spacing` (bits do `f32`) e o `color_glyphs`.
    spacing: u32,
    color_glyphs: bool,
    /// A coleção de fontes (a do renderizador e a do serviço de medição são outras) e a
    /// geração das fontes do projeto.
    fonts: usize,
    generation: u64,
}

thread_local! {
    /// Os parágrafos de uma linha já montados e medidos (o HarfBuzz e a busca das fontes
    /// custam caro): a tela repintada a cada quadro (a rolagem, uma animação) desenha e mede
    /// os mesmos textos de novo. Cheio, esvazia.
    static LINES: RefCell<HashMap<LineKey, Rc<Paragraph>>> = RefCell::new(HashMap::new());
    /// Os tamanhos já medidos (`measure_line`), sem o parágrafo: a chave com a cor e o
    /// alinhamento zerados.
    static WIDTHS: RefCell<HashMap<LineKey, SizeF>> = RefCell::new(HashMap::new());
    /// Os tamanhos de `measure_text_wrapped` já calculados.
    static WRAPPED: RefCell<aylis_core::canvas::WrapCache> = RefCell::new(aylis_core::canvas::WrapCache::default());
}

/// Quantos parágrafos o cache guarda antes de esvaziar.
const MAX_LINES: usize = 8192;

/// A partir de quantos bytes o texto vai para o cache dos longos, e quantos ele guarda.
const LONG_TEXT: usize = 4096;
const MAX_LONG_LINES: usize = 1;

thread_local! {
    static LONG_LINES: RefCell<Vec<(LineKey, Rc<Paragraph>)>> = const { RefCell::new(Vec::new()) };
}

/// A chave de `text` com `style` nos caches de linhas.
fn line_key(fonts: &FontCollection, text: &str, style: &TextStyle) -> LineKey {
    let font = &style.font;
    LineKey {
        text: text.to_string(),
        family: font.family.clone(),
        size: font.size.to_bits(),
        weight: font.weight as u16,
        flags: u8::from(font.italic) | u8::from(font.underline) << 1 | u8::from(font.strikeout) << 2 | u8::from(style.wrap) << 3 | u8::from(lcd_text()) << 4,
        color: u32::from_be_bytes([style.color.r, style.color.g, style.color.b, style.color.a]),
        align: style.h_align as u8,
        spacing: style.letter_spacing.to_bits(),
        color_glyphs: style.color_glyphs,
        fonts: fonts as *const FontCollection as usize,
        generation: aylis_core::fonts::generation(),
    }
}

/// O parágrafo de uma linha (`layout` sem limite de largura), montado ou do cache.
fn line_paragraph(fonts: &FontCollection, text: &str, style: &TextStyle) -> Rc<Paragraph> {
    let key = line_key(fonts, text, style);
    // Um texto longo (a linha de um JSON minificado) num cache à parte, de poucos: o parágrafo
    // de 1 MB de texto passa de 200 MB, e o cache comum guardava milhares (medido em 26/11:
    // 9 GB numa linha de 1 MB editada, cada prefixo até o cursor guardado).
    if text.len() > LONG_TEXT {
        if let Some(hit) = LONG_LINES.with(|c| c.borrow().iter().find(|(k, _)| *k == key).map(|(_, p)| p.clone())) {
            return hit;
        }
        let mut paragraph = build_paragraph(fonts, text, style);
        paragraph.layout(1.0e6);
        let paragraph = Rc::new(paragraph);
        LONG_LINES.with(|c| {
            let mut c = c.borrow_mut();
            if c.len() >= MAX_LONG_LINES {
                c.remove(0);
            }
            c.push((key, paragraph.clone()));
        });
        return paragraph;
    }
    if let Some(hit) = LINES.with(|c| c.borrow().get(&key).cloned()) {
        return hit;
    }
    let mut paragraph = build_paragraph(fonts, text, style);
    paragraph.layout(1.0e6);
    let paragraph = Rc::new(paragraph);
    LINES.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= MAX_LINES {
            c.clear();
        }
        c.insert(key, paragraph.clone());
    });
    paragraph
}

/// Medição de texto com Skia.
pub struct SkiaTextService {
    fonts: FontCollection,
    font_sync: Rc<FontSync>,
}

impl TextService for SkiaTextService {
    fn measure(&self, text: &str, style: &TextStyle, max_width: Option<f32>) -> SizeF {
        sync_fonts(&self.fonts, &self.font_sync);
        if max_width.is_none() {
            return measure_line(&self.fonts, text, style);
        }
        if text.is_empty() {
            return SizeF::ZERO;
        }
        let mut paragraph = build_paragraph(&self.fonts, text, style);
        paragraph.layout(max_width.unwrap_or(1.0e6));
        let width = match max_width {
            Some(w) => paragraph.longest_line().min(w),
            None => paragraph.max_intrinsic_width(),
        };
        SizeF::new(width.ceil(), paragraph.height().ceil())
    }

    fn has_glyphs(&self, text: &str, style: &TextStyle) -> Option<bool> {
        sync_fonts(&self.fonts, &self.font_sync);
        Some(has_glyphs(&self.fonts, text, style))
    }

    fn grapheme_boxes(&self, text: &str, style: &TextStyle, ranges: &[std::ops::Range<usize>]) -> Option<Vec<CharBox>> {
        // A linha longa demais não vira um parágrafo a cada tecla (veja o `LONG_TEXT`): o cursor
        // dela continua contado da esquerda.
        if text.len() > 2 * LONG_TEXT {
            return None;
        }
        sync_fonts(&self.fonts, &self.font_sync);
        let shift = spacing_shift(style);
        if let Some(boxes) = boxes_by_glyphs(&self.fonts, text, style, ranges, shift) {
            return Some(boxes);
        }
        self.boxes_by_rects(text, style, ranges)
    }
}

/// As caixas pelas posições das letras já montadas, numa passada só. Perguntar ao Skia caixa por
/// caixa percorre a linha toda a cada vez: 2520 letras custavam 251 ms por tecla.
/// `None` quando uma letra não aparece no desenho (quem chama pergunta caixa por caixa).
fn boxes_by_glyphs(fonts: &FontCollection, text: &str, style: &TextStyle, ranges: &[std::ops::Range<usize>], shift: f32) -> Option<Vec<CharBox>> {
    struct Cluster {
        start: usize,
        end: usize,
        left: f32,
        right: f32,
        run: usize,
    }
    let mut paragraph = build_paragraph(fonts, text, style);
    paragraph.layout(1.0e6);
    let mut clusters: Vec<Cluster> = Vec::new();
    let mut runs = 0;
    // Com espaçamento, o Skia empurra os sinais e a letra de jeitos diferentes: só ele sabe a conta.
    let mut spaced_marks = false;
    // (O `advance_x` é a borda direita do trecho, contada do começo da linha.)
    paragraph.visit(|_, info| {
        let Some(info) = info else { return };
        let mut widths = vec![0.0; info.count()];
        info.font().get_widths(info.glyphs(), &mut widths);
        let (starts, positions, origin) = (info.utf8_starts(), info.positions(), info.origin().x);
        let first = clusters.len();
        let mut i = 0;
        while i < info.count() {
            // Os sinais de um mesmo caractere (as vogais do hebraico) têm o mesmo começo.
            let mut next = i + 1;
            while next < info.count() && starts[next] == starts[i] {
                next += 1;
            }
            // A posição do sinal traz o deslocamento dele por cima da letra; a da letra, não.
            let base = (i..next).find(|&g| widths[g] > 0.0).unwrap_or(i);
            let left = origin + positions[base].x;
            if clusters.len() > first {
                clusters.last_mut().unwrap().right = left;
            }
            clusters.push(Cluster { start: starts[i] as usize, end: 0, left, right: info.advance_x(), run: runs });
            spaced_marks |= next > i + 1 && style.letter_spacing != 0.0;
            i = next;
        }
        if clusters.len() > first {
            runs += 1;
        }
    });
    if clusters.is_empty() || spaced_marks {
        return None;
    }
    clusters.sort_by_key(|c| c.start);
    for i in 0..clusters.len() {
        clusters[i].end = clusters.get(i + 1).map_or(text.len(), |c| c.start);
    }
    // O sentido é o do trecho: uma pergunta por trecho, e não por letra.
    let mut directions: Vec<Option<bool>> = vec![None; runs];
    let mut utf16 = 0;
    let mut at_byte = 0;
    for cluster in &clusters {
        utf16 += text.get(at_byte..cluster.start)?.encode_utf16().count();
        at_byte = cluster.start;
        if directions[cluster.run].is_none() {
            let length = text.get(cluster.start..cluster.end)?.encode_utf16().count();
            let found = paragraph.get_rects_for_range(utf16..utf16 + length, RectHeightStyle::Tight, RectWidthStyle::Tight);
            directions[cluster.run] = found.first().map(|b| b.direct == TextDirection::RTL);
        }
    }
    let mut boxes: Vec<Option<CharBox>> = vec![None; ranges.len()];
    let mut first = 0;
    for cluster in &clusters {
        // Os caracteres deste desenho: mais de um só na ligadura, que se divide por igual.
        while first < ranges.len() && ranges[first].start < cluster.start {
            first += 1;
        }
        let count = ranges[first..].iter().take_while(|r| r.start < cluster.end).count();
        let rtl = directions[cluster.run]?;
        let part = (cluster.right - cluster.left) / count.max(1) as f32;
        for k in 0..count {
            let left = cluster.left + part * if rtl { count - 1 - k } else { k } as f32;
            boxes[first + k] = Some(CharBox { left: left + shift, right: left + part + shift, rtl });
        }
        // O caractere com vários desenhos (a tabulação, que são quatro espaços) vai de ponta a ponta.
        if count == 0 && let Some(b) = first.checked_sub(1).and_then(|i| boxes[i].as_mut()) {
            b.left = b.left.min(cluster.left + shift);
            b.right = b.right.max(cluster.right + shift);
        }
        first += count;
    }
    boxes.into_iter().collect()
}

impl SkiaTextService {
    /// As caixas perguntadas ao Skia uma a uma: a reserva do [`boxes_by_glyphs`], e a referência
    /// do teste que compara as duas.
    #[doc(hidden)]
    pub fn boxes_by_rects(&self, text: &str, style: &TextStyle, ranges: &[std::ops::Range<usize>]) -> Option<Vec<CharBox>> {
        let paragraph = line_paragraph(&self.fonts, text, style);
        let shift = spacing_shift(style);
        let mut boxes: Vec<CharBox> = Vec::with_capacity(ranges.len());
        let mut at = 0;
        for range in ranges {
            let length = text[range.clone()].encode_utf16().count();
            let found = paragraph.get_rects_for_range(at..at + length, RectHeightStyle::Tight, RectWidthStyle::Tight);
            at += length;
            boxes.push(match found.first() {
                Some(first) => CharBox {
                    left: found.iter().map(|b| b.rect.left).fold(f32::MAX, f32::min) + shift,
                    right: found.iter().map(|b| b.rect.right).fold(f32::MIN, f32::max) + shift,
                    rtl: first.direct == TextDirection::RTL,
                },
                None => CharBox::after(boxes.last()),
            });
        }
        Some(boxes)
    }
}

impl SkiaTextService {
    /// A resposta do `has_glyphs` pelo parágrafo, sem o caminho rápido nem o cache: o teste
    /// confere que os dois concordam em todo o catálogo de emojis.
    #[doc(hidden)]
    pub fn has_glyphs_by_paragraph(&self, text: &str, style: &TextStyle) -> bool {
        sync_fonts(&self.fonts, &self.font_sync);
        paragraph_has_glyphs(&self.fonts, text, style)
    }
}

thread_local! {
    /// As respostas do `has_glyphs` (família + texto), da geração de fontes registradas
    /// guardada junto (`aylis_core::fonts::generation`): cada consulta monta um parágrafo.
    static GLYPH_ANSWERS: RefCell<(u64, HashMap<(String, String), bool>)> = RefCell::default();
}

/// O parágrafo do Skia (a fonte pedida e as de reserva do sistema) acha todos os caracteres
/// de `text`; e a sequência com ZWJ sai numa figura só (sem ela, as partes saem lado a lado,
/// bem mais largas que um emoji).
fn has_glyphs(fonts: &FontCollection, text: &str, style: &TextStyle) -> bool {
    let generation = aylis_core::fonts::generation();
    let cache_key = (style.font.family.clone(), text.to_string());
    let known = GLYPH_ANSWERS.with(|a| {
        let a = a.borrow();
        if a.0 == generation { a.1.get(&cache_key).copied() } else { None }
    });
    if let Some(known) = known {
        return known;
    }
    // A bandeira: as letras existem na fonte, e a figura pode não existir.
    if aylis_core::emoji_flags::is_flag(text) {
        return aylis_core::emoji_flags::draws_flag(text, ENGINE, &mut |t, f| flag_width(fonts, t, f));
    }
    // Sem ZWJ, basta cada caractere ter fonte (a pedida ou uma de reserva), o mesmo que o
    // parágrafo diz, sem montar um: o `EmojiPicker` pergunta pelos ~1.900 emojis na primeira
    // pintura, e o parágrafo (~0,7 ms cada) parava a tela ~1,4 s no Skia.
    if !text.contains('\u{200D}') {
        let found = text.chars().filter(|c| !invisible(*c)).all(|c| char_has_glyph(fonts, c, style));
        remember_glyphs(generation, cache_key, found);
        return found;
    }
    let found = paragraph_has_glyphs(fonts, text, style);
    remember_glyphs(generation, cache_key, found);
    found
}

/// Pelo parágrafo: todos os caracteres achados e, com ZWJ, uma figura só (a largura de um
/// emoji, não a das partes lado a lado).
fn paragraph_has_glyphs(fonts: &FontCollection, text: &str, style: &TextStyle) -> bool {
    let width = |t: &str| -> (f32, Option<usize>) {
        let mut paragraph = build_paragraph(fonts, t, style);
        paragraph.layout(1.0e6);
        (paragraph.max_intrinsic_width(), paragraph.unresolved_glyphs())
    };
    let (w, unresolved) = width(text);
    let found = unresolved.is_none_or(|n| n == 0);
    if found && text.contains('\u{200D}') {
        return w < width("\u{1F600}").0 * 1.4;
    }
    found
}

/// Os caracteres que não desenham (o seletor de variação e as marcas das bandeiras das regiões):
/// o parágrafo não procura fonte para eles.
fn invisible(c: char) -> bool {
    matches!(c, '\u{FE00}'..='\u{FE0F}' | '\u{E0000}'..='\u{E007F}' | '\u{E0100}'..='\u{E01EF}')
}

/// A geração das fontes e, por família e caractere, se há fonte.
type CharAnswers = (u64, HashMap<(String, char), bool>);

fn remember_glyphs(generation: u64, key: (String, String), found: bool) {
    GLYPH_ANSWERS.with(|a| {
        let mut a = a.borrow_mut();
        if a.0 != generation {
            *a = (generation, HashMap::new());
        }
        a.1.insert(key, found);
    });
}

thread_local! {
    /// Os caracteres com fonte (família + caractere), da geração de fontes guardada junto: os
    /// emojis repetem caracteres (os tons de pele, o seletor de variação, as letras das
    /// bandeiras).
    static CHAR_ANSWERS: RefCell<CharAnswers> = RefCell::default();
    /// As fontes de reserva já achadas, tentadas antes de perguntar ao sistema.
    static FALLBACKS: RefCell<Vec<sk::Typeface>> = RefCell::default();
    /// As fontes da família pedida (a geração, a família, o peso e o itálico da última consulta).
    #[allow(clippy::type_complexity)]
    static OWN_FONTS: RefCell<Option<((u64, String, u8, bool), Vec<sk::Typeface>)>> = RefCell::default();
}

/// A fonte pedida ou uma de reserva do sistema tem o caractere.
fn char_has_glyph(fonts: &FontCollection, c: char, style: &TextStyle) -> bool {
    let generation = aylis_core::fonts::generation();
    let key = (style.font.family.clone(), c);
    let known = CHAR_ANSWERS.with(|a| {
        let a = a.borrow();
        if a.0 == generation { a.1.get(&key).copied() } else { None }
    });
    if let Some(known) = known {
        return known;
    }
    let mut collection = fonts.clone();
    let weight = font_style(&style.font);
    // A LastResort do macOS tem um glifo para qualquer caractere: o quadrado de "sem fonte".
    let has = |t: &sk::Typeface| t.unichar_to_glyph(c as i32) != 0 && !t.family_name().contains("LastResort");
    // Com as famílias (como o parágrafo): o `default_fallback_char` sem elas passa uma lista
    // vazia como ponteiro nulo, que o Rust em depuração recusa.
    let families = font_families(&style.font);
    // Como o parágrafo: a fonte pedida, as de reserva já achadas (a de emoji desde o começo; a
    // consulta do sistema, sozinha, não leva os emojis mais novos nem as marcas das bandeiras
    // à fonte de emoji) e, por último, a reserva do sistema para o caractere.
    let own = OWN_FONTS.with(|o| {
        let mut o = o.borrow_mut();
        let key = (generation, style.font.family.clone(), style.font.weight as u8, style.font.italic);
        if o.as_ref().is_none_or(|(k, _)| *k != key) {
            *o = Some((key, collection.find_typefaces(&families, weight)));
        }
        o.as_ref().is_some_and(|(_, t)| t.iter().any(has))
    });
    let found = own
        || FALLBACKS.with(|f| {
            let mut f = f.borrow_mut();
            if f.is_empty()
                && let Some(emoji) = collection.default_fallback_char_and_families(0x1F600, &families, weight, "", None)
            {
                f.push(emoji);
            }
            if f.iter().any(has) {
                return true;
            }
            match collection.default_fallback_char_and_families(c as i32, &families, weight, "", None).filter(has) {
                Some(t) => {
                    f.push(t);
                    true
                }
                None => false,
            }
        });
    CHAR_ANSWERS.with(|a| {
        let mut a = a.borrow_mut();
        if a.0 != generation {
            *a = (generation, HashMap::new());
        }
        a.1.insert(key, found);
    });
    found
}

/// Converte pixels RGBA (como os de [`SkiaRenderer::render_rgba`]) em PNG.
pub fn encode_png(rgba: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let info = rgba_info(width, height);
    let image = sk::images::raster_from_data(&info, sk::Data::new_copy(rgba), width as usize * 4)?;
    let data = image.encode(None, sk::EncodedImageFormat::PNG, 100)?;
    Some(data.as_bytes().to_vec())
}

/// Decodifica uma imagem (PNG, JPEG, WebP...) em pixels RGBA sem pré-multiplicar:
/// `(pixels, largura, altura)`.
pub fn decode_rgba(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let image = sk::Image::from_encoded(sk::Data::new_copy(bytes))?;
    let (w, h) = (image.width() as u32, image.height() as u32);
    let info = rgba_info(w, h).with_alpha_type(sk::AlphaType::Unpremul);
    let mut pixels = vec![0u8; aylis_core::image::checked_size(w, h).ok()?];
    image.read_pixels(&info, &mut pixels, w as usize * 4, (0, 0), sk::image::CachingHint::Allow).then_some((pixels, w, h))
}

thread_local! {
    /// O modo de texto (subpixel ou não) com que cada coleção de fontes guardou as linhas
    /// já montadas.
    static SHAPED_LCD: RefCell<HashMap<usize, bool>> = RefCell::new(HashMap::new());
}

/// O cache de parágrafos do Skia não leva a suavização na chave (só as fontes): a linha
/// montada num modo voltaria no outro. Trocou o modo, a coleção esquece o que montou.
fn forget_shaping_on_mode_change(fonts: &FontCollection) {
    let lcd = lcd_text();
    let id = fonts as *const FontCollection as usize;
    let changed = SHAPED_LCD.with(|m| m.borrow_mut().insert(id, lcd).is_some_and(|before| before != lcd));
    if changed {
        fonts.clone().paragraph_cache_mut().reset();
    }
}

/// O `text_antialias` do projeto pede o ClearType.
fn lcd_text() -> bool {
    aylis_core::canvas::text_antialias() == aylis_core::TextAntialias::ClearType
}

/// As propriedades da superfície da janela (ou da imagem): com o ClearType do projeto e o
/// fundo opaco, a geometria do subpixel (RGB na horizontal, a dos monitores comuns); senão,
/// as padrão (sem subpixel: o texto em cinza, como no navegador).
fn surface_props(background: Color) -> Option<sk::SurfaceProps> {
    (lcd_text() && background.a == 255).then(|| sk::SurfaceProps::new(sk::SurfacePropsFlags::default(), sk::PixelGeometry::RGBH))
}

fn rgba_info(width: u32, height: u32) -> sk::ImageInfo {
    sk::ImageInfo::new((width as i32, height as i32), sk::ColorType::RGBA8888, sk::AlphaType::Premul, None)
}

fn read_rgba(surface: &mut sk::Surface, width: u32, height: u32) -> Option<Vec<u8>> {
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    surface
        .read_pixels(&rgba_info(width, height), &mut pixels, width as usize * 4, (0, 0))
        .then_some(pixels)
}

#[cfg(all(feature = "gl", target_os = "android"))]
mod android_buffer;

/// Desenho na GPU via OpenGL.
#[cfg(feature = "gl")]
pub mod gl {
    use std::ffi::c_void;

    use aylis_core::Color;
    use skia_safe as sk;
    use skia_safe::gpu;

    use crate::{SkiaCanvas, SkiaRenderer};

    /// Contexto do Skia sobre um contexto OpenGL já criado pela plataforma.
    ///
    /// O contexto OpenGL precisa estar ativo ("current") em todas as chamadas.
    pub struct GlBackend {
        context: gpu::DirectContext,
        target: Option<(sk::Surface, (i32, i32))>,
        /// A imagem da janela guardada entre os quadros (na GPU): o quadro repinta só a área
        /// que mudou nela e a copia inteira para a janela (o buffer da janela fica indefinido
        /// depois da troca).
        layer: Option<(sk::Surface, (i32, i32))>,
        samples: usize,
        stencil: usize,
        /// Função que acha as funções do OpenGL (veja [`GlBackend::set_gl_loader`]).
        loader: usize,
        /// O framebuffer da janela é de 10 bits por cor (`color_output = deep`): a imagem
        /// guardada é de 16 bits e vai para ele sem perder os tons ([`GlBackend::set_deep`]).
        deep: bool,
        /// O framebuffer é de ponto flutuante com o EDR do macOS (`color_output = hdr`): os
        /// valores são os do sRGB e podem passar de 1 (mais claro que o branco).
        edr: bool,
        /// Quantas vezes a tela passa do branco agora ([`GlBackend::set_headroom`]).
        headroom: f32,
    }

    impl GlBackend {
        /// `load` devolve o endereço de uma função OpenGL pelo nome (vem da plataforma).
        /// `samples` e `stencil` descrevem o framebuffer da janela.
        pub fn new(load: impl FnMut(&str) -> *const c_void, samples: usize, stencil: usize) -> Option<Self> {
            let interface = gpu::gl::Interface::new_load_with(load)?;
            let context = gpu::direct_contexts::make_gl(interface, None)?;
            Some(Self { context, target: None, layer: None, samples, stencil, loader: 0, deep: false, edr: false, headroom: 1.0 })
        }

        /// O framebuffer da janela é de 10 bits por cor (a plataforma conseguiu a configuração de
        /// 10 bits do OpenGL): a imagem guardada passa a 16 bits e o alvo, a `RGB10_A2`.
        pub fn set_deep(&mut self, deep: bool) {
            if deep != self.deep {
                self.deep = deep;
                self.target = None;
                self.layer = None;
            }
        }

        /// O framebuffer da janela é de ponto flutuante com o EDR (macOS): a imagem guardada e o
        /// alvo passam a meia precisão, e os valores acima de 1 aparecem mais claros que o
        /// branco.
        pub fn set_edr(&mut self, edr: bool) {
            if edr != self.edr {
                self.edr = edr;
                self.target = None;
                self.layer = None;
            }
        }

        /// Quantas vezes a tela passa do branco (a plataforma lê do sistema a cada quadro).
        pub fn set_headroom(&mut self, headroom: f32) {
            self.headroom = headroom.max(1.0);
        }

        /// Quantos bits por cor vão para a janela.
        pub fn bits(&self) -> u32 {
            if self.edr {
                16
            } else if self.deep {
                10
            } else {
                8
            }
        }

        /// Endereço de uma `unsafe extern "C" fn(*const c_char) -> *const c_void` que acha
        /// as funções do OpenGL deste contexto. Com ela, o canvas oferece o contexto a quem
        /// desenha por fora (o 3D), que entrega texturas sem cópia.
        pub fn set_gl_loader(&mut self, loader: usize) {
            self.loader = loader;
        }

        /// Pinta no framebuffer padrão da janela (o chamador faz o `swap_buffers`).
        pub fn render(
            &mut self,
            renderer: &SkiaRenderer,
            width: u32,
            height: u32,
            scale: f32,
            background: Color,
            paint: impl FnOnce(&mut SkiaCanvas<'_>),
        ) -> bool {
            self.render_area(renderer, width, height, scale, background, None, paint).is_some()
        }

        /// A imagem do quadro anterior está guardada, neste tamanho: o próximo quadro pode
        /// repintar só uma área ([`render_area`](Self::render_area)).
        pub fn keeps_image(&self, width: u32, height: u32) -> bool {
            self.layer.as_ref().is_some_and(|(_, s)| *s == (width as i32, height as i32))
        }

        /// Como [`render`](Self::render), repintando só `area` (unidades lógicas, alinhada
        /// ao pixel) na imagem guardada do quadro anterior; `None` é a janela inteira.
        /// Devolve se a área foi respeitada (`Some(true)`) ou se a janela foi repintada
        /// inteira (`Some(false)`: a imagem guardada é nova); `None` se falhou.
        pub fn render_area(
            &mut self,
            renderer: &SkiaRenderer,
            width: u32,
            height: u32,
            scale: f32,
            background: Color,
            area: Option<aylis_core::RectF>,
            paint: impl FnOnce(&mut SkiaCanvas<'_>),
        ) -> Option<bool> {
            let list: Vec<aylis_core::RectF> = area.into_iter().collect();
            let parts = area.map(|_| (&[][..], &list[..]));
            self.render_parts(renderer, width, height, scale, background, parts, |c, _| paint(c))
        }

        /// Como [`render_area`](Self::render_area), com as cópias da rolagem (`moves`, feitas
        /// na imagem guardada) e várias áreas pintadas de uma vez (`paint` recebe as áreas;
        /// `None` é a janela inteira).
        #[allow(clippy::type_complexity)]
        pub fn render_parts(
            &mut self,
            renderer: &SkiaRenderer,
            width: u32,
            height: u32,
            scale: f32,
            background: Color,
            parts: Option<(&[aylis_core::ScrollMove], &[aylis_core::RectF])>,
            paint: impl FnOnce(&mut SkiaCanvas<'_>, Option<&[aylis_core::RectF]>),
        ) -> Option<bool> {
            let size = (width as i32, height as i32);
            if self.target.as_ref().is_none_or(|(_, s)| *s != size) {
                let (format, color) = if self.edr {
                    (gpu::gl::Format::RGBA16F, sk::ColorType::RGBAF16)
                } else if self.deep {
                    (gpu::gl::Format::RGB10_A2, sk::ColorType::RGBA1010102)
                } else {
                    (gpu::gl::Format::RGBA8, sk::ColorType::RGBA8888)
                };
                let info = gpu::gl::FramebufferInfo { fboid: 0, format: format.into(), ..Default::default() };
                let target = gpu::backend_render_targets::make_gl(size, self.samples, self.stencil, info);
                self.target = gpu::surfaces::wrap_backend_render_target(
                    &mut self.context,
                    &target,
                    gpu::SurfaceOrigin::BottomLeft,
                    color,
                    None,
                    None,
                )
                .map(|surface| (surface, size));
            }
            self.target.as_ref()?;
            // A imagem guardada, do tamanho da janela; nova (ou outro tamanho), o quadro é inteiro.
            let mut parts = parts;
            // O subpixel (o ClearType do projeto, com o fundo opaco) é da imagem em que se pinta.
            let props = crate::surface_props(background).unwrap_or_default();
            if self.layer.as_ref().is_none_or(|(l, s)| *s != size || *l.props() != props) {
                // Na saída de 10 bits, a imagem guardada é de meia precisão (16 bits por cor).
                let color = if self.deep || self.edr { sk::ColorType::RGBAF16 } else { sk::ColorType::RGBA8888 };
                let info = sk::ImageInfo::new(size, color, sk::AlphaType::Premul, None);
                self.layer = gpu::surfaces::render_target(&mut self.context, gpu::Budgeted::Yes, &info, None, gpu::SurfaceOrigin::TopLeft, Some(&props), false, None)
                    .map(|surface| (surface, size));
                parts = None;
            }
            let id = &self.context as *const _ as usize;
            if self.loader != 0 {
                super::GL_FRAME.with(|g| g.set(Some((self.loader, id))));
            }
            let headroom = if self.edr { self.headroom } else { 1.0 };
            super::HDR_HEADROOM.with(|h| h.set(headroom));
            let (target, _) = self.target.as_mut()?;
            let partial = match self.layer.as_mut() {
                Some((layer, _)) => {
                    match parts {
                        Some((moves, areas)) => {
                            crate::apply_moves(layer, scale, moves);
                            renderer.draw_areas(layer.canvas(), scale, background, areas, |c, a| paint(c, Some(a)));
                        }
                        None => renderer.draw_area(layer.canvas(), scale, background, None, |c| paint(c, None)),
                    }
                    layer.draw(target.canvas(), (0, 0), sk::SamplingOptions::default(), None);
                    parts.is_some()
                }
                // Sem a imagem guardada (a GPU não deu): direto na janela, inteira.
                None => {
                    renderer.draw(target.canvas(), scale, background, |c| paint(c, None));
                    false
                }
            };
            super::GL_FRAME.with(|g| g.set(None));
            // O que o 3D gravou durante a pintura vai antes de o Skia executar os desenhos dele.
            if aylis_core::gpu::run_before_flush() {
                self.context.reset(None);
            }
            self.send();
            Some(partial)
        }

        /// Envia o quadro à placa e entrega a quem segura uma textura dele (o vídeo direto) a
        /// cerca que diz quando a leitura acaba.
        fn send(&mut self) {
            let held = aylis_core::gpu::take_after_flush();
            self.context.flush_and_submit();
            #[cfg(target_os = "android")]
            super::android_buffer::frame_sent();
            if held.is_empty() {
                return;
            }
            #[cfg(target_os = "android")]
            {
                if let Some(fence) = super::android_buffer::fence() {
                    use std::os::fd::AsRawFd;
                    for f in held {
                        f(aylis_core::gpu::Submitted::Fence(fence.as_raw_fd()));
                    }
                    return;
                }
            }
            // Sem a cerca: espera a placa terminar.
            self.context.flush_submit_and_sync_cpu();
            for f in held {
                f(aylis_core::gpu::Submitted::Finished);
            }
        }

        /// Pixels RGBA do último quadro pintado na janela (antes do `swap_buffers`). Serve
        /// para testes: é exatamente o que vai para a tela.
        pub fn read_frame(&mut self) -> Option<Vec<u8>> {
            let (surface, (width, height)) = self.target.as_mut()?;
            let (width, height) = (*width as u32, *height as u32);
            crate::read_rgba(surface, width, height)
        }

        /// Pinta numa textura fora da tela e devolve os pixels RGBA (para comparar com a CPU).
        pub fn render_rgba(
            &mut self,
            renderer: &SkiaRenderer,
            width: u32,
            height: u32,
            scale: f32,
            background: Color,
            paint: impl FnOnce(&mut SkiaCanvas<'_>),
        ) -> Option<Vec<u8>> {
            let info = crate::rgba_info(width, height);
            let mut surface = gpu::surfaces::render_target(
                &mut self.context,
                gpu::Budgeted::Yes,
                &info,
                None,
                gpu::SurfaceOrigin::TopLeft,
                crate::surface_props(background).as_ref(),
                false,
                None,
            )?;
            if self.loader != 0 {
                super::GL_FRAME.with(|g| g.set(Some((self.loader, &self.context as *const _ as usize))));
            }
            renderer.draw(surface.canvas(), scale, background, paint);
            super::GL_FRAME.with(|g| g.set(None));
            if aylis_core::gpu::run_before_flush() {
                self.context.reset(None);
            }
            self.send();
            crate::read_rgba(&mut surface, width, height)
        }

        /// Solta tudo o que o Skia tem na placa por este contexto, que precisa ser o atual (a
        /// janela foi fechada, o app foi para segundo plano). O que ainda guardar uma imagem dele
        /// (as camadas do [`SkiaRenderer`]) pode soltá-la depois, com outro contexto ativo: antes,
        /// o Skia apagava as texturas pelo número, e acertava as do contexto novo (a tela preta do
        /// Android ao voltar do segundo plano; 24/12).
        pub fn release(&mut self) {
            self.target = None;
            self.layer = None;
            self.context.release_resources_and_abandon();
            super::RELEASED_CONTEXTS.set(super::RELEASED_CONTEXTS.get() + 1);
        }

        /// Como [`release`](Self::release) quando o contexto não pode mais ser ativado: nenhuma
        /// chamada ao OpenGL (os objetos caem com ele).
        pub fn abandon(&mut self) {
            self.context.abandon();
            self.target = None;
            self.layer = None;
            super::RELEASED_CONTEXTS.set(super::RELEASED_CONTEXTS.get() + 1);
        }
    }
}

/// Desenho na GPU via Metal (iOS): o Skia pinta na textura do `CAMetalLayer` da janela.
#[cfg(feature = "metal")]
pub mod metal {
    use std::ffi::c_void;

    use aylis_core::Color;
    use skia_safe as sk;
    use skia_safe::gpu;

    use crate::{SkiaCanvas, SkiaRenderer};

    /// Contexto do Skia sobre um `MTLDevice` e uma `MTLCommandQueue` criados pela plataforma.
    ///
    /// Como o [`GlBackend`](crate::gl::GlBackend), guarda a imagem da janela entre os quadros
    /// (uma textura): o quadro repinta só a área que mudou, faz as cópias da rolagem nela e a
    /// copia inteira para a textura do quadro (a do `CAMetalLayer` muda a cada quadro).
    pub struct MetalBackend {
        context: gpu::DirectContext,
        layer: Option<(sk::Surface, (i32, i32))>,
        /// O `MTLDevice` (o endereço), para o vídeo entregar texturas dele.
        device: usize,
        /// O que segura as texturas dos quadros enviados ([`take_held`](Self::take_held)).
        held: Vec<aylis_core::gpu::AfterFlush>,
    }

    impl MetalBackend {
        /// `device` é um `id<MTLDevice>` e `queue`, um `id<MTLCommandQueue>` do mesmo
        /// aparelho; o Skia guarda as suas referências.
        ///
        /// # Safety
        /// Os dois ponteiros precisam ser objetos Metal válidos.
        pub unsafe fn new(device: *const c_void, queue: *const c_void) -> Option<Self> {
            // SAFETY: quem chama garante que `device` e `queue` são objetos Metal válidos (veja
            // `# Safety`); o `BackendContext` toma as próprias referências.
            let backend = unsafe { gpu::mtl::BackendContext::new(device as gpu::mtl::Handle, queue as gpu::mtl::Handle) };
            let context = gpu::direct_contexts::make_metal(&backend, None)?;
            Some(Self { context, layer: None, device: device as usize, held: Vec::new() })
        }

        /// A imagem do quadro anterior está guardada, neste tamanho: o próximo quadro pode
        /// repintar só uma área.
        pub fn keeps_image(&self, width: u32, height: u32) -> bool {
            self.layer.as_ref().is_some_and(|(_, s)| *s == (width as i32, height as i32))
        }

        /// Pinta na textura `texture` (um `id<MTLTexture>` BGRA8, a do `nextDrawable`), com as
        /// cópias da rolagem e as áreas de `parts` (`None`: a janela inteira), e entrega os
        /// comandos à fila. Quem chama apresenta o quadro depois (na mesma fila).
        /// Devolve se as áreas foram respeitadas (`Some(true)`) ou se a janela foi repintada
        /// inteira (`Some(false)`); `None` se falhou.
        ///
        /// # Safety
        /// `texture` precisa ser uma textura Metal válida, do aparelho deste contexto.
        #[allow(clippy::too_many_arguments, clippy::type_complexity)]
        pub unsafe fn render_parts(
            &mut self,
            renderer: &SkiaRenderer,
            texture: *const c_void,
            width: u32,
            height: u32,
            scale: f32,
            background: Color,
            parts: Option<(&[aylis_core::ScrollMove], &[aylis_core::RectF])>,
            paint: impl FnOnce(&mut SkiaCanvas<'_>, Option<&[aylis_core::RectF]>),
        ) -> Option<bool> {
            let size = (width as i32, height as i32);
            // SAFETY: quem chama garante que `texture` é uma textura Metal válida deste aparelho
            // (veja `# Safety`); ela vive até o fim do quadro, depois do `flush_and_submit`.
            let info = unsafe { gpu::mtl::TextureInfo::new(texture as gpu::mtl::Handle) };
            let target = gpu::backend_render_targets::make_mtl(size, &info);
            let mut surface = gpu::surfaces::wrap_backend_render_target(
                &mut self.context,
                &target,
                gpu::SurfaceOrigin::TopLeft,
                sk::ColorType::BGRA8888,
                None,
                None,
            )?;
            let mut parts = parts;
            let props = crate::surface_props(background).unwrap_or_default();
            if self.layer.as_ref().is_none_or(|(l, s)| *s != size || *l.props() != props) {
                let info = sk::ImageInfo::new(size, sk::ColorType::BGRA8888, sk::AlphaType::Premul, None);
                self.layer = gpu::surfaces::render_target(&mut self.context, gpu::Budgeted::Yes, &info, None, gpu::SurfaceOrigin::TopLeft, Some(&props), false, None)
                    .map(|surface| (surface, size));
                parts = None;
            }
            super::METAL_FRAME.with(|m| m.set(self.device));
            let partial = match self.layer.as_mut() {
                Some((layer, _)) => {
                    match parts {
                        Some((moves, areas)) => {
                            crate::apply_moves(layer, scale, moves);
                            renderer.draw_areas(layer.canvas(), scale, background, areas, |c, a| paint(c, Some(a)));
                        }
                        None => renderer.draw_area(layer.canvas(), scale, background, None, |c| paint(c, None)),
                    }
                    let mut copy = sk::Paint::default();
                    copy.set_blend_mode(sk::BlendMode::Src);
                    layer.draw(surface.canvas(), (0, 0), sk::SamplingOptions::default(), Some(&copy));
                    parts.is_some()
                }
                None => {
                    renderer.draw(surface.canvas(), scale, background, |c| paint(c, None));
                    false
                }
            };
            super::METAL_FRAME.with(|m| m.set(0));
            self.context.flush_and_submit();
            self.held.extend(aylis_core::gpu::take_after_flush());
            drop(surface);
            Some(partial)
        }

        /// O que segura as texturas dos quadros já enviados: quem chama roda cada um quando a placa
        /// terminar (um buffer de comandos posterior, na mesma fila, concluído).
        pub fn take_held(&mut self) -> Vec<aylis_core::gpu::AfterFlush> {
            std::mem::take(&mut self.held)
        }

        /// Solta a imagem guardada (a janela foi para o fundo: o iOS pede menos memória).
        pub fn release_image(&mut self) {
            self.layer = None;
            self.context.free_gpu_resources();
        }

        /// Libera os recursos da GPU (a janela foi fechada).
        pub fn abandon(&mut self) {
            self.layer = None;
            self.context.abandon();
            super::RELEASED_CONTEXTS.set(super::RELEASED_CONTEXTS.get() + 1);
        }
    }
}

// ---------------------------------------------------------------------------
// conversões
// ---------------------------------------------------------------------------

fn to_sk(c: Color) -> sk::Color {
    sk::Color::from_argb(c.a, c.r, c.g, c.b)
}

fn to_rect(r: RectF) -> sk::Rect {
    sk::Rect::from_xywh(r.x, r.y, r.width, r.height)
}

fn fill_paint(brush: &Brush) -> sk::Paint {
    let mut paint = sk::Paint::default();
    paint.set_anti_alias(true);
    paint.set_style(sk::PaintStyle::Fill);
    apply_brush(&mut paint, brush);
    paint
}

fn stroke_paint(stroke: &Stroke) -> sk::Paint {
    let mut paint = sk::Paint::default();
    paint.set_anti_alias(true);
    paint.set_style(sk::PaintStyle::Stroke);
    paint.set_stroke_width(stroke.width);
    apply_brush(&mut paint, &stroke.brush);
    if let Some(dash) = &stroke.dash {
        paint.set_path_effect(sk::PathEffect::dash(dash, 0.0));
    }
    paint.set_stroke_cap(match stroke.cap {
        LineCap::Butt => sk::paint::Cap::Butt,
        LineCap::Round => sk::paint::Cap::Round,
        LineCap::Square => sk::paint::Cap::Square,
    });
    paint.set_stroke_join(match stroke.join {
        LineJoin::Miter => sk::paint::Join::Miter,
        LineJoin::Round => sk::paint::Join::Round,
        LineJoin::Bevel => sk::paint::Join::Bevel,
    });
    paint
}

fn to_path(path: &aylis_core::Path) -> sk::Path {
    use aylis_core::PathCmd;
    let mut b = sk::PathBuilder::new();
    for c in &path.cmds {
        match *c {
            PathCmd::MoveTo(p) => {
                b.move_to((p.x, p.y));
            }
            PathCmd::LineTo(p) => {
                b.line_to((p.x, p.y));
            }
            PathCmd::QuadTo(c, p) => {
                b.quad_to((c.x, c.y), (p.x, p.y));
            }
            PathCmd::CubicTo(c1, c2, p) => {
                b.cubic_to((c1.x, c1.y), (c2.x, c2.y), (p.x, p.y));
            }
            PathCmd::Close => {
                b.close();
            }
        }
    }
    let mut p = b.detach();
    if path.even_odd {
        p.set_fill_type(sk::PathFillType::EvenOdd);
    }
    p
}

fn apply_brush(paint: &mut sk::Paint, brush: &Brush) {
    use sk::gradient::{Colors, Gradient, Interpolation, shaders};

    let stops = match brush {
        Brush::Solid(c) => {
            paint.set_color(to_sk(*c));
            return;
        }
        Brush::Linear { stops, .. } | Brush::Radial { stops, .. } | Brush::Sweep { stops, .. } => stops,
    };
    let colors: Vec<sk::Color4f> = stops.iter().map(|s| sk::Color4f::from(to_sk(s.color))).collect();
    let pos: Vec<f32> = stops.iter().map(|s| s.offset).collect();
    let gradient = Gradient::new(
        Colors::new(&colors, Some(&pos), sk::TileMode::Clamp, None),
        Interpolation::default(),
    );
    let shader = match brush {
        Brush::Linear { start, end, .. } => {
            shaders::linear_gradient(((start.x, start.y), (end.x, end.y)), &gradient, None)
        }
        Brush::Radial { center, radius, .. } => {
            shaders::radial_gradient(((center.x, center.y), *radius), &gradient, None)
        }
        Brush::Sweep { center, start_angle, .. } => {
            // Gira o gradiente em volta do centro para começar em `start_angle`.
            let matrix = sk::Matrix::rotate_deg_pivot(*start_angle, (center.x, center.y));
            shaders::sweep_gradient((center.x, center.y), (0.0, 360.0), &gradient, &matrix)
        }
        Brush::Solid(_) => unreachable!("tratado acima"),
    };
    paint.set_shader(shader);
}

fn build_paragraph(fonts: &FontCollection, text: &str, style: &TextStyle) -> Paragraph {
    let mut paragraph_style = ParagraphStyle::new();
    paragraph_style.set_text_align(match style.h_align {
        TextAlign::Leading => sk::textlayout::TextAlign::Left,
        TextAlign::Justify => sk::textlayout::TextAlign::Justify,
        TextAlign::Center => sk::textlayout::TextAlign::Center,
        TextAlign::Trailing => sk::textlayout::TextAlign::Right,
    });
    if !style.wrap {
        paragraph_style.set_max_lines(1);
        paragraph_style.set_ellipsis("…");
    }

    let mut text_style = sk::textlayout::TextStyle::new();
    // O ClearType do projeto: o subpixel, que só aparece na superfície opaca com a geometria
    // do monitor (`surface_props`); nas outras o Skia desenha em cinza.
    forget_shaping_on_mode_change(fonts);
    if lcd_text() {
        text_style.set_font_edging(sk::font::Edging::SubpixelAntiAlias);
    }
    text_style.set_color(to_sk(style.color));
    text_style.set_font_size(style.font.size);
    text_style.set_font_families(&font_families(&style.font));
    text_style.set_font_style(font_style(&style.font));
    // Sublinhado e tachado.
    let mut decoration = sk::textlayout::TextDecoration::NO_DECORATION;
    if style.font.underline {
        decoration |= sk::textlayout::TextDecoration::UNDERLINE;
    }
    if style.font.strikeout {
        decoration |= sk::textlayout::TextDecoration::LINE_THROUGH;
    }
    if decoration != sk::textlayout::TextDecoration::NO_DECORATION {
        text_style.set_decoration_type(decoration);
        text_style.set_decoration_color(to_sk(style.color));
    }
    if style.letter_spacing != 0.0 {
        text_style.set_letter_spacing(style.letter_spacing);
    }

    let mut builder = ParagraphBuilder::new(&paragraph_style, fonts);
    builder.push_style(&text_style);
    // `color_glyphs: false`: os emoji na Noto Emoji sem cor (registrada pelo app), depois nas
    // fontes de símbolos sem cor do sistema; a fonte pedida fica por último.
    if !style.color_glyphs {
        let mut at = 0;
        for (start, end) in aylis_core::canvas::mono_emoji_ranges(text) {
            builder.add_text(&text[at..start]);
            let mut mono = text_style.clone();
            let mut families = vec![aylis_core::canvas::MONO_EMOJI_FAMILY];
            families.extend_from_slice(SYMBOL_FONTS);
            families.extend(font_families(&style.font));
            mono.set_font_families(&families);
            builder.push_style(&mono);
            builder.add_text(&text[start..end]);
            builder.pop();
            at = end;
        }
        builder.add_text(&text[at..]);
        return builder.build();
    }
    // Os símbolos de apresentação de texto (`⚠`, `ℹ`, ou qualquer um com U+FE0E) procuram
    // primeiro numa fonte de símbolos monocromática, depois da fonte pedida: sem isso, a
    // fonte de emoji do sistema os pintava coloridos. E o emoji pedido com U+FE0F (`❤️`)
    // procura primeiro nas fontes de emoji coloridas: a pedida, quando tinha o caractere, o
    // desenhava sem cor. Os outros emoji procuram na fonte pedida e depois nas de emoji, sem
    // esperar a fonte de reserva do sistema: no Windows ela demora a conhecer os emoji novos
    // (os do Unicode 16 e 17 saíam como quadradinho, com a Segoe UI Emoji já tendo os dois).
    // No mesmo começo, vale a primeira regra (texto, U+FE0F, os outros).
    let mut ranges: Vec<(usize, u8, usize)> = text_presentation_ranges(text).into_iter().map(|(a, b)| (a, 0, b)).collect();
    ranges.extend(emoji_presentation_ranges(text).into_iter().map(|(a, b)| (a, 1, b)));
    ranges.extend(emoji_sequences(text).into_iter().map(|(a, b)| (a, 2, b)));
    // As bandeiras de países vão para a fonte que o app escolheu (`aylis_core::emoji_flags`).
    let mut flags: HashMap<usize, String> = HashMap::new();
    for (start, end) in aylis_core::emoji_flags::flag_sequences(text) {
        if let Some(family) = aylis_core::emoji_flags::flag_family(&text[start..end], ENGINE, &mut |t, f| flag_width(fonts, t, f)) {
            flags.insert(start, family);
            ranges.retain(|&(a, _, _)| a < start || a >= end);
            ranges.push((start, 3, end));
        }
    }
    ranges.sort_unstable();
    let mut at = 0;
    for (start, kind, end) in ranges {
        if start < at {
            continue;
        }
        builder.add_text(&text[at..start]);
        let mut mono = text_style.clone();
        let families = match kind {
            0 => {
                let mut families = font_families(&style.font);
                families.extend_from_slice(SYMBOL_FONTS);
                families
            }
            1 => {
                let mut families = EMOJI_FONTS.to_vec();
                families.extend(font_families(&style.font));
                families
            }
            3 => flags.get(&start).map(String::as_str).into_iter().chain(EMOJI_FONTS.iter().copied()).collect(),
            _ => {
                let mut families = font_families(&style.font);
                families.extend_from_slice(EMOJI_FONTS);
                families
            }
        };
        mono.set_font_families(&families);
        builder.push_style(&mono);
        builder.add_text(&text[start..end]);
        builder.pop();
        at = end;
    }
    builder.add_text(&text[at..]);
    builder.build()
}

/// O nome deste renderizador nas respostas do `aylis_core::emoji_flags`.
const ENGINE: &str = "skia";

/// A largura de `text` na família, sem as regras de emoji (`None`: a fonte de emoji do sistema).
fn flag_width(fonts: &FontCollection, text: &str, family: Option<&str>) -> f32 {
    // Uma família que não existe: o Skia trocaria por qualquer fonte que tivesse as letras.
    if let Some(family) = family
        && !aylis_core::fonts::registered().iter().any(|f| f.family.eq_ignore_ascii_case(family))
        && sk::FontMgr::new().match_family(family).count() == 0
    {
        return 0.0;
    }
    let mut style = sk::textlayout::TextStyle::new();
    style.set_font_size(32.0);
    match family {
        Some(family) => style.set_font_families(&[family]),
        None => style.set_font_families(EMOJI_FONTS),
    };
    let mut builder = ParagraphBuilder::new(&ParagraphStyle::new(), fonts);
    builder.push_style(&style);
    builder.add_text(text);
    let mut paragraph = builder.build();
    paragraph.layout(1.0e6);
    paragraph.max_intrinsic_width()
}

/// As fontes de símbolos sem cor de cada sistema (Windows, macOS, Linux e Android).
const SYMBOL_FONTS: &[&str] = &["Segoe UI Symbol", "Apple Symbols", "Noto Sans Symbols 2", "Noto Sans Symbols", "DejaVu Sans", "Symbola"];

/// Os trechos (em bytes) que o Unicode manda mostrar como texto, e não como emoji: os
/// caracteres emoji cuja apresentação padrão é de texto (`Emoji_Presentation=No`: `⚠`, `ℹ`,
/// `☎`), a não ser seguidos de U+FE0F, e qualquer emoji seguido de U+FE0E (que entra no
/// trecho). As sequências (ZWJ, tom de pele, tecla) ficam como estão. O navegador já faz
/// assim, e o Direct2D tem a mesma regra (`aylis-d2d`).
fn text_presentation_ranges(text: &str) -> Vec<(usize, usize)> {
    use unicode_properties::{EmojiStatus, UnicodeEmoji};
    let mut out = Vec::new();
    let mut prev = '\0';
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let next = chars.peek().map(|&(_, n)| n);
        let joined = prev == '\u{200D}' || matches!(next, Some('\u{200D}' | '\u{20E3}' | '\u{1F3FB}'..='\u{1F3FF}'));
        prev = c;
        if c.is_ascii() || joined || next == Some('\u{FE0F}') {
            continue;
        }
        if next == Some('\u{FE0E}') && c.is_emoji_char() {
            let (j, v) = chars.next().unwrap_or((i, c));
            prev = v;
            out.push((i, j + v.len_utf8()));
        } else if matches!(c.emoji_status(), EmojiStatus::EmojiOther | EmojiStatus::EmojiModifierBase) {
            out.push((i, i + c.len_utf8()));
        }
    }
    out
}

/// As fontes de emoji coloridas de cada sistema (Windows, macOS, Linux e Android).
const EMOJI_FONTS: &[&str] = &["Segoe UI Emoji", "Apple Color Emoji", "Noto Color Emoji"];

/// Os trechos (em bytes) que pedem emoji colorido com U+FE0F depois de um caractere que a
/// fonte do texto também pode ter (`❤️`, `☺️`, a tecla `#️⃣`): o caractere, o U+FE0F e o resto
/// da sequência (ZWJ, tom de pele, tecla). A mesma regra do Direct2D (`aylis-d2d`); o navegador
/// já faz assim.
fn emoji_presentation_ranges(text: &str) -> Vec<(usize, usize)> {
    use unicode_properties::UnicodeEmoji;
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut out = Vec::new();
    let mut k = 0;
    while k < chars.len() {
        let (i, c) = chars[k];
        let after = |n: usize| chars.get(k + n).map(|&(_, c)| c);
        let joined = k > 0 && chars[k - 1].1 == '\u{200D}';
        if after(1) != Some('\u{FE0F}') || joined || !c.is_emoji_char() || (c.is_ascii() && after(2) != Some('\u{20E3}')) {
            k += 1;
            continue;
        }
        let mut e = k + 2;
        loop {
            match chars.get(e).map(|&(_, c)| c) {
                Some('\u{FE0F}' | '\u{20E3}' | '\u{1F3FB}'..='\u{1F3FF}' | '\u{E0020}'..='\u{E007F}') => e += 1,
                Some('\u{200D}') if e + 1 < chars.len() => e += 2,
                _ => break,
            }
        }
        out.push((i, chars.get(e).map_or(text.len(), |&(j, _)| j)));
        k = e;
    }
    out
}

/// Os emoji de `text` (em bytes): o caractere e o resto da sequência (U+FE0F, tom de pele,
/// tecla, marcas de bandeira, ZWJ e o que vem depois dele). O que tem U+FE0E fica de fora (é
/// texto). Além da tabela de emoji do crate (Unicode 15), todo o plano dos emoji (U+1F000 a
/// U+1FAFF): os do Unicode mais novo que ela também entram. A mesma regra do Direct2D
/// (`aylis-d2d`).
fn emoji_sequences(text: &str) -> Vec<(usize, usize)> {
    use unicode_properties::UnicodeEmoji;
    let is_part = |c: char| matches!(c, '\u{FE0E}' | '\u{FE0F}' | '\u{200D}' | '\u{20E3}' | '\u{1F3FB}'..='\u{1F3FF}' | '\u{E0020}'..='\u{E007F}');
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut out = Vec::new();
    let mut k = 0;
    while k < chars.len() {
        let (i, c) = chars[k];
        if c.is_ascii() || is_part(c) || !(c.is_emoji_char() || ('\u{1F000}'..='\u{1FAFF}').contains(&c)) {
            k += 1;
            continue;
        }
        let mut e = k + 1;
        let mut text_style = false;
        loop {
            match chars.get(e).map(|&(_, c)| c) {
                Some('\u{FE0E}') => {
                    text_style = true;
                    e += 1;
                }
                Some('\u{FE0F}' | '\u{20E3}' | '\u{1F3FB}'..='\u{1F3FF}' | '\u{E0020}'..='\u{E007F}') => e += 1,
                Some('\u{200D}') if e + 1 < chars.len() => e += 2,
                _ => break,
            }
        }
        if !text_style {
            out.push((i, chars.get(e).map_or(text.len(), |&(j, _)| j)));
        }
        k = e;
    }
    out
}

/// Família pedida, ou uma lista de fontes comuns em cada sistema para os nomes genéricos.
fn font_families(font: &FontSpec) -> Vec<&str> {
    match font.family.as_str() {
        "" | "sans-serif" => vec!["Segoe UI", "SF Pro Text", "Helvetica Neue", "Roboto", "Noto Sans", "DejaVu Sans", "Arial"],
        "monospace" => vec!["Cascadia Mono", "Consolas", "Menlo", "DejaVu Sans Mono", "Courier New"],
        family => vec![family],
    }
}

fn font_style(font: &FontSpec) -> sk::FontStyle {
    let weight = match font.weight {
        FontWeight::Thin => 100,
        FontWeight::Light => 300,
        FontWeight::Normal => 400,
        FontWeight::Medium => 500,
        FontWeight::SemiBold => 600,
        FontWeight::Bold => 700,
        FontWeight::Black => 900,
    };
    let slant = if font.italic { sk::font_style::Slant::Italic } else { sk::font_style::Slant::Upright };
    sk::FontStyle::new(weight.into(), sk::font_style::Width::NORMAL, slant)
}

/// As famílias de fonte instaladas no sistema, em ordem alfabética (o editor de fonte da IDE).
pub fn system_font_families() -> Vec<String> {
    let mut families: Vec<String> = sk::FontMgr::new().family_names().filter(|f| !f.starts_with('@')).collect();
    families.sort_by_key(|f| f.to_lowercase());
    families.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    families
}

/// Desenha `image` com o canto em `at`, em pixels da tela (sem a transformação atual; o
/// recorte vale).
fn draw_at_device(canvas: &sk::Canvas, image: &sk::Image, at: (f32, f32)) {
    canvas.save();
    canvas.reset_matrix();
    canvas.draw_image(image, at, None);
    canvas.restore();
}

/// Copia, na própria superfície, os pixels que andaram (`moves`, em unidades lógicas; a
/// região e o deslocamento caem em pixels inteiros, veja `FrameDamage::snapped`): a rolagem
/// sem repintar o que já estava na tela. Vale na CPU e na GPU.
pub fn apply_moves(surface: &mut sk::Surface, scale: f32, moves: &[aylis_core::ScrollMove]) {
    for m in moves {
        let r = m.rect;
        let px = |v: f32| (v * scale).round() as i32;
        let src = sk::IRect::from_ltrb(px(r.x), px(r.y), px(r.right()), px(r.bottom()));
        let Some(image) = surface.image_snapshot_with_bounds(src) else { continue };
        let at = ((src.left + px(m.delta.x)) as f32, (src.top + px(m.delta.y)) as f32);
        let canvas = surface.canvas();
        canvas.save();
        canvas.reset_matrix();
        let mut paint = sk::Paint::default();
        paint.set_blend_mode(sk::BlendMode::Src);
        canvas.draw_image(&image, at, Some(&paint));
        canvas.restore();
    }
}

/// As cópias da rolagem na CPU vão no próprio buffer ([`move_pixels`]); com
/// `AYLIS_SCROLL_COPY=image`, pela imagem intermediária do Skia ([`apply_moves`]), o caminho de
/// antes (para medir a diferença no exemplo `scroll_copy`). Lido uma vez.
fn scroll_copy_in_buffer() -> bool {
    static IN_BUFFER: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *IN_BUFFER.get_or_init(|| !matches!(std::env::var("AYLIS_SCROLL_COPY").as_deref().map(str::trim), Ok("image")))
}

/// Copia, no próprio buffer (`0x00RRGGBB`, `width` por linha), os pixels que andaram (`moves`,
/// em unidades lógicas, arredondados como em [`apply_moves`]): uma `copy_within` por linha, na
/// ordem que não pisa na origem antes de lê-la (descendo, de baixo para cima; subindo ou de
/// lado, de cima para baixo). Sem imagem intermediária: uma passada só pelos pixels copiados.
/// A origem e o destino ficam dentro do buffer (o que sairia dele não é copiado).
fn move_pixels(pixels: &mut [u32], width: u32, height: u32, scale: f32, moves: &[aylis_core::ScrollMove]) {
    let (w, h) = (i64::from(width), i64::from(height));
    if pixels.len() as i64 != w * h {
        return;
    }
    let px = |v: f32| (v * scale).round() as i64;
    for m in moves {
        let r = m.rect;
        let (dx, dy) = (px(m.delta.x), px(m.delta.y));
        // A origem recortada no buffer e de modo que o destino também caia nele.
        let left = px(r.x).max(0).max(-dx);
        let right = px(r.right()).min(w).min(w - dx);
        let top = px(r.y).max(0).max(-dy);
        let bottom = px(r.bottom()).min(h).min(h - dy);
        if left >= right || top >= bottom || (dx == 0 && dy == 0) {
            continue;
        }
        let len = (right - left) as usize;
        let mut row = |y: i64| {
            let from = (y * w + left) as usize;
            let to = ((y + dy) * w + left + dx) as usize;
            pixels.copy_within(from..from + len, to);
        };
        if dy > 0 {
            (top..bottom).rev().for_each(&mut row);
        } else {
            (top..bottom).for_each(&mut row);
        }
    }
}

#[cfg(test)]
mod move_pixels_tests {
    use super::move_pixels;
    use aylis_core::{PointF, RectF, ScrollMove};

    /// Um buffer 6 × 6 com o número de cada pixel (linha × 10 + coluna).
    fn grid() -> Vec<u32> {
        (0..6u32).flat_map(|y| (0..6u32).map(move |x| y * 10 + x)).collect()
    }

    fn mv(rect: RectF, dx: f32, dy: f32) -> ScrollMove {
        ScrollMove { rect, delta: PointF::new(dx, dy) }
    }

    /// Igual a desenhar a região copiada por cima (a referência, pixel a pixel, por uma cópia à
    /// parte): para cima, para baixo, de lado, com escala e passando da borda.
    fn reference(pixels: &[u32], w: i64, h: i64, scale: f32, m: &ScrollMove) -> Vec<u32> {
        let px = |v: f32| (v * scale).round() as i64;
        let (l, t, r, b) = (px(m.rect.x), px(m.rect.y), px(m.rect.right()), px(m.rect.bottom()));
        let (dx, dy) = (px(m.delta.x), px(m.delta.y));
        let source = pixels.to_vec();
        let mut out = pixels.to_vec();
        for y in t.max(0)..b.min(h) {
            for x in l.max(0)..r.min(w) {
                let (tx, ty) = (x + dx, y + dy);
                if (0..w).contains(&tx) && (0..h).contains(&ty) {
                    out[(ty * w + tx) as usize] = source[(y * w + x) as usize];
                }
            }
        }
        out
    }

    #[test]
    fn the_copy_in_the_buffer_matches_a_copy_through_another_image() {
        let cases = [
            (1.0, mv(RectF::new(1.0, 2.0, 4.0, 4.0), 0.0, -2.0)), // sobe (o conteúdo da rolagem para baixo)
            (1.0, mv(RectF::new(1.0, 0.0, 4.0, 4.0), 0.0, 2.0)),  // desce, sobrepondo
            (1.0, mv(RectF::new(0.0, 1.0, 5.0, 3.0), 1.0, 0.0)),  // para a direita, sobrepondo
            (1.0, mv(RectF::new(1.0, 1.0, 5.0, 3.0), -1.0, 1.0)), // na diagonal
            (2.0, mv(RectF::new(0.5, 0.5, 2.0, 2.0), 0.0, 0.5)),  // com escala 2
            (1.0, mv(RectF::new(-2.0, 3.0, 10.0, 5.0), 0.0, 2.0)), // passando da borda
        ];
        for (scale, m) in cases {
            let mut pixels = grid();
            let expected = reference(&pixels, 6, 6, scale, &m);
            move_pixels(&mut pixels, 6, 6, scale, std::slice::from_ref(&m));
            assert_eq!(pixels, expected, "escala {scale}, {m:?}");
        }
    }

    /// Fora do buffer, ou parada, a cópia não mexe em nada.
    #[test]
    fn a_copy_outside_the_buffer_changes_nothing() {
        let mut pixels = grid();
        move_pixels(&mut pixels, 6, 6, 1.0, &[mv(RectF::new(0.0, 0.0, 6.0, 6.0), 0.0, 6.0), mv(RectF::new(1.0, 1.0, 2.0, 2.0), 0.0, 0.0)]);
        assert_eq!(pixels, grid());
    }
}

/// Zera o byte alto dos pixels (alguns backends do softbuffer exigem) só em `areas` (unidades
/// lógicas); sem áreas, em todos.
fn clear_alpha(pixels: &mut [u32], width: u32, height: u32, scale: f32, areas: &[aylis_core::RectF]) {
    if areas.is_empty() {
        for p in pixels.iter_mut() {
            *p &= 0x00FF_FFFF;
        }
        return;
    }
    let (w, h) = (width as usize, height as usize);
    for a in areas {
        let l = ((a.x * scale).floor().max(0.0) as usize).min(w);
        let r = ((a.right() * scale).ceil().max(0.0) as usize).min(w);
        let t = ((a.y * scale).floor().max(0.0) as usize).min(h);
        let b = ((a.bottom() * scale).ceil().max(0.0) as usize).min(h);
        for y in t..b {
            for p in &mut pixels[y * w + l..y * w + r] {
                *p &= 0x00FF_FFFF;
            }
        }
    }
}

#[cfg(test)]
mod emoji_presentation_tests {
    use super::emoji_presentation_ranges;

    /// O U+FE0F pede a fonte de emoji: o caractere e a sequência inteira; sem ele, nada muda.
    #[test]
    fn the_variation_selector_marks_the_whole_sequence() {
        let heart = "\u{2764}\u{FE0F}";
        assert_eq!(emoji_presentation_ranges(heart), vec![(0, heart.len())]);
        assert_eq!(emoji_presentation_ranges("a \u{2764}\u{FE0F} b"), vec![(2, 2 + heart.len())]);
        assert!(emoji_presentation_ranges("\u{2764} a1\u{FE0F}").is_empty(), "sem U+FE0F, ou letra comum");
        // A tecla (`#️⃣`) e o coração em chamas (ZWJ) entram inteiros.
        let key = "#\u{FE0F}\u{20E3}";
        assert_eq!(emoji_presentation_ranges(key), vec![(0, key.len())]);
        let fire = "\u{2764}\u{FE0F}\u{200D}\u{1F525}";
        assert_eq!(emoji_presentation_ranges(fire), vec![(0, fire.len())]);
    }
}
