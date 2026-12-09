//! O PDF pelo `hayro` (Rust puro): o provedor paginado padrão do `DocViewer`. O documento é
//! lido uma vez (as medidas, o texto e a rasterização usam o mesmo); fora do navegador, uma
//! thread por documento rasteriza as páginas (é a parte demorada); no navegador, sem threads,
//! rasteriza na hora.

use std::sync::Arc;

use aylis_core::Component;
use aylis_core::providers::{DocumentError, PageChar, PagedDocument, PagedDocumentProvider, PagedEvents, PagedOpener, PagedOptions, Provided, RasterPage};
#[cfg(not(target_arch = "wasm32"))]
use aylis_core::providers::PagedEvent;
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::{LoadPdfError, Pdf};
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};

/// O PDF pelo `hayro`, como componente: o provedor paginado padrão do `DocViewer` (sem
/// provedor ligado, o visualizador já usa este).
#[derive(Default)]
pub struct HayroPdf;

impl Component for HayroPdf {
    fn class_name(&self) -> &'static str {
        "HayroPdf"
    }

    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::PagedDocument(self))
    }
}

impl PagedDocumentProvider for HayroPdf {
    fn extensions(&self) -> Vec<String> {
        vec!["pdf".into()]
    }

    fn opener(&self) -> PagedOpener {
        Arc::new(open)
    }
}

fn load(bytes: Arc<Vec<u8>>) -> Result<Pdf, DocumentError> {
    Pdf::new(bytes).map_err(|e| match e {
        LoadPdfError::Decryption(d) => DocumentError::password(format!("PDF: {d:?}")),
        LoadPdfError::Invalid => DocumentError::corrupt("PDF inválido"),
    })
}

/// Tamanho de cada página, em pontos (1/72 de polegada).
pub fn page_sizes(bytes: &[u8]) -> Result<Vec<(f32, f32)>, DocumentError> {
    let pdf = load(Arc::new(bytes.to_vec()))?;
    Ok(pdf.pages().iter().map(|p| p.render_dimensions()).collect())
}

/// O padrão da maior página rasterizada (64 megapixels).
pub const MAX_PIXELS: f32 = 64_000_000.0;

/// Rasteriza a página `index` com `scale` pixels por ponto, com no máximo `max_pixels`: o
/// tamanho da página vem do arquivo (até 14.400 × 14.400 pontos), e uma página enorme com zoom
/// viraria bilhões de pixels. Acima do limite a escala diminui (a página sai menos nítida).
pub fn render_page(pdf: &Pdf, index: usize, scale: f32, max_pixels: f32) -> Option<RasterPage> {
    let page = pdf.pages().get(index)?;
    let (w, h) = page.render_dimensions();
    let side = aylis_core::image::MAX_IMAGE_SIDE as f32;
    let fit_area = (max_pixels / (w * h * scale * scale).max(1.0)).sqrt();
    let fit_side = side / (w.max(h) * scale).max(1.0);
    let fitted = scale * fit_area.min(fit_side).min(1.0);
    let cache = RenderCache::new();
    let settings = PixmapSettings { x_scale: fitted, y_scale: fitted, bg_color: WHITE };
    let pixmap = hayro::render(page, &cache, &InterpreterSettings::default(), &RenderSettings::default(), &settings);
    // Fundo branco opaco: o RGBA pré-multiplicado é o mesmo que o comum.
    Some(RasterPage { page: index, scale, width: pixmap.width() as u32, height: pixmap.height() as u32, rgba: pixmap.data_as_u8_slice().to_vec() })
}

/// Abre o PDF: lido e medido aqui (fora da thread da tela, quando o componente lê em segundo
/// plano); a thread de rasterização usa o mesmo documento.
fn open(bytes: Arc<Vec<u8>>, options: &PagedOptions, events: PagedEvents) -> Result<Box<dyn PagedDocument>, DocumentError> {
    let pdf = Arc::new(load(bytes)?);
    let sizes = pdf.pages().iter().map(|p| p.render_dimensions()).collect();
    let max_pixels = options.max_pixels;
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (tx, rx) = std::sync::mpsc::channel::<(usize, f32)>();
        let shared = pdf.clone();
        std::thread::Builder::new()
            .name("aylis-pdf".into())
            .spawn(move || {
                // O canal fecha quando o documento some: a thread sai.
                while let Ok((page, scale)) = rx.recv() {
                    if let Some(raster) = render_page(&shared, page, scale, max_pixels) {
                        events(PagedEvent::Page(raster));
                    }
                }
            })
            .map_err(|e| DocumentError::corrupt(e.to_string()))?;
        Ok(Box::new(HayroDocument { pdf, sizes, jobs: tx }))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = events;
        Ok(Box::new(HayroDocument { pdf, sizes, max_pixels }))
    }
}

/// O PDF aberto.
struct HayroDocument {
    pdf: Arc<Pdf>,
    sizes: Vec<(f32, f32)>,
    #[cfg(not(target_arch = "wasm32"))]
    jobs: std::sync::mpsc::Sender<(usize, f32)>,
    #[cfg(target_arch = "wasm32")]
    max_pixels: f32,
}

impl PagedDocument for HayroDocument {
    fn page_sizes(&self) -> Option<&[(f32, f32)]> {
        Some(&self.sizes)
    }

    /// Fora do navegador a página vai para a thread (chega no `PagedEvent::Page`).
    #[cfg(not(target_arch = "wasm32"))]
    fn request_page(&self, page: usize, scale: f32) -> Option<RasterPage> {
        let _ = self.jobs.send((page, scale));
        None
    }

    /// No navegador a página sai na hora.
    #[cfg(target_arch = "wasm32")]
    fn request_page(&self, page: usize, scale: f32) -> Option<RasterPage> {
        render_page(&self.pdf, page, scale, self.max_pixels)
    }

    fn page_text(&self, page: usize) -> Option<Vec<PageChar>> {
        Some(page_text(&self.pdf, page))
    }
}

/// O texto da página `index`, na ordem em que o PDF o desenha (a ordem de leitura da maioria
/// dos documentos). Glifo sem Unicode conhecido fica de fora; a seleção e a cópia usam isto.
pub fn page_text(pdf: &Pdf, index: usize) -> Vec<PageChar> {
    use hayro::hayro_interpret::util::TransformExt;
    use hayro::hayro_interpret::{Context, InterpreterCache, interpret_page};
    use hayro::kurbo::{Affine, Rect};
    let Some(page) = pdf.pages().get(index) else { return Vec::new() };
    let (w, h) = page.render_dimensions();
    let transform: Affine = page.initial_transform(true).to_kurbo();
    let cache = InterpreterCache::new();
    let mut ctx = Context::new(transform, Rect::new(0.0, 0.0, f64::from(w), f64::from(h)), &cache, page.xref(), InterpreterSettings::default());
    let mut device = TextDevice::default();
    interpret_page(page, &mut ctx, &mut device);
    device.chars
}

/// O "dispositivo" que só anota os glifos (o resto do desenho é ignorado).
#[derive(Default)]
struct TextDevice {
    chars: Vec<PageChar>,
}

impl<'a> hayro::hayro_interpret::Device<'a> for TextDevice {
    fn draw_path(&mut self, _: &hayro::kurbo::BezPath, _: hayro::hayro_interpret::DrawProps<'a>, _: &hayro::hayro_interpret::DrawMode) {}
    fn push_clip_path(&mut self, _: &hayro::hayro_interpret::ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<hayro::hayro_interpret::SoftMask<'a>>, _: hayro::hayro_interpret::BlendMode) {}
    fn draw_image(&mut self, _: hayro::hayro_interpret::Image<'a, '_>, _: hayro::hayro_interpret::ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}

    fn draw_glyph_run(&mut self, run: &hayro::hayro_interpret::font::GlyphRun<'_, 'a>, props: hayro::hayro_interpret::DrawProps<'a>, _: &hayro::hayro_interpret::DrawMode) {
        use hayro::hayro_interpret::font::Glyph;
        use hayro::kurbo::{Point, Shape};
        for glyph in run.glyphs() {
            let Some(unicode) = glyph.as_unicode() else { continue };
            let text = match unicode {
                hayro::hayro_interpret::hayro_cmap::BfString::Char(c) => c.to_string(),
                hayro::hayro_interpret::hayro_cmap::BfString::String(s) => s,
            };
            if text.is_empty() || text.chars().all(char::is_control) {
                continue;
            }
            // A caixa no espaço do glifo (1000 unidades por em): a largura do desenho (o espaço,
            // sem desenho, fica com um quarto do em) e a altura de uma linha inteira, igual para
            // todas as letras, para a seleção sair como uma faixa.
            let width = match &**glyph {
                Glyph::Outline(g) => {
                    let b = g.outline().bounding_box();
                    if b.width() > 0.0 { b.x1.max(250.0) } else { 250.0 }
                }
                Glyph::Type3(_) => 500.0,
            };
            let t = props.transform * glyph.transform();
            let corners = [Point::new(0.0, -220.0), Point::new(width, -220.0), Point::new(0.0, 800.0), Point::new(width, 800.0)].map(|p| t * p);
            let (x0, x1) = corners.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
            let (y0, y1) = corners.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
            if !(x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite()) {
                continue;
            }
            let rect = aylis_core::RectF::new(x0 as f32, y0 as f32, (x1 - x0) as f32, (y1 - y0) as f32);
            self.chars.push(PageChar { text, rect });
        }
    }
}
