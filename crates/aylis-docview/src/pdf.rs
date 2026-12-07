//! PDF pelo `hayro` (Rust puro): os tamanhos das páginas e cada página em RGBA, na escala
//! pedida. Fora do navegador, uma thread por documento rasteriza as páginas (é a parte
//! demorada); no navegador, sem threads, rasteriza na hora.

use std::sync::Arc;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};

/// Tamanho de cada página, em pontos (1/72 de polegada).
pub fn page_sizes(bytes: &[u8]) -> Result<Vec<(f32, f32)>, String> {
    let pdf = Pdf::new(bytes.to_vec()).map_err(|e| format!("PDF: {e:?}"))?;
    Ok(pdf.pages().iter().map(|p| p.render_dimensions()).collect())
}

/// O padrão da maior página rasterizada (64 megapixels).
pub const MAX_PIXELS: f32 = 64_000_000.0;

/// Rasteriza a página `index` com `scale` pixels por ponto: (largura, altura, RGBA).
pub fn render_page(pdf: &Pdf, index: usize, scale: f32) -> Option<(u32, u32, Vec<u8>)> {
    render_page_with(pdf, index, scale, MAX_PIXELS)
}

/// Como [`render_page`], com no máximo `max_pixels`: o tamanho da página vem do arquivo
/// (até 14.400 × 14.400 pontos), e uma página enorme com zoom viraria bilhões de pixels.
/// Acima do limite a escala diminui (a página aparece menos nítida).
pub fn render_page_with(pdf: &Pdf, index: usize, scale: f32, max_pixels: f32) -> Option<(u32, u32, Vec<u8>)> {
    let page = pdf.pages().get(index)?;
    let (w, h) = page.render_dimensions();
    let side = aylis_core::image::MAX_IMAGE_SIDE as f32;
    let fit_area = (max_pixels / (w * h * scale * scale).max(1.0)).sqrt();
    let fit_side = side / (w.max(h) * scale).max(1.0);
    let scale = scale * fit_area.min(fit_side).min(1.0);
    let cache = RenderCache::new();
    let settings = PixmapSettings { x_scale: scale, y_scale: scale, bg_color: WHITE };
    let pixmap = hayro::render(page, &cache, &InterpreterSettings::default(), &RenderSettings::default(), &settings);
    let (w, h) = (pixmap.width() as u32, pixmap.height() as u32);
    // Fundo branco opaco: o RGBA pré-multiplicado é o mesmo que o comum.
    Some((w, h, pixmap.data_as_u8_slice().to_vec()))
}

/// Uma página pronta: (página, escala em centésimos, largura, altura, RGBA).
pub type Rendered = (usize, u32, u32, u32, Vec<u8>);

/// Quem rasteriza as páginas de um documento.
pub struct Renderer {
    #[cfg(not(target_arch = "wasm32"))]
    jobs: std::sync::mpsc::Sender<(usize, u32)>,
    #[cfg(target_arch = "wasm32")]
    pdf: Pdf,
    #[cfg(target_arch = "wasm32")]
    max_pixels: f32,
}

impl Renderer {
    /// `done` recebe cada página pronta (de outra thread, fora do navegador). Cada página tem
    /// no máximo `max_pixels`.
    pub fn new(bytes: Arc<Vec<u8>>, max_pixels: f32, done: impl Fn(Rendered) + Send + 'static) -> Result<Self, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (tx, rx) = std::sync::mpsc::channel::<(usize, u32)>();
            std::thread::Builder::new()
                .name("aylis-pdf".into())
                .spawn(move || {
                    let Ok(pdf) = Pdf::new(bytes.as_ref().clone()) else { return };
                    // O canal fecha quando o visualizador some: a thread sai.
                    while let Ok((page, scale)) = rx.recv() {
                        if let Some((w, h, rgba)) = render_page_with(&pdf, page, scale as f32 / 100.0, max_pixels) {
                            done((page, scale, w, h, rgba));
                        }
                    }
                })
                .map_err(|e| e.to_string())?;
            Ok(Self { jobs: tx })
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = done;
            Ok(Self { pdf: Pdf::new(bytes.as_ref().clone()).map_err(|e| format!("PDF: {e:?}"))?, max_pixels })
        }
    }

    /// Pede a página `page` na escala `scale` (centésimos de pixel por ponto).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn request(&self, page: usize, scale: u32) -> Option<Rendered> {
        let _ = self.jobs.send((page, scale));
        None
    }

    /// No navegador a página sai na hora.
    #[cfg(target_arch = "wasm32")]
    pub fn request(&self, page: usize, scale: u32) -> Option<Rendered> {
        render_page_with(&self.pdf, page, scale as f32 / 100.0, self.max_pixels).map(|(w, h, rgba)| (page, scale, w, h, rgba))
    }
}

/// Um caractere do texto da página: o texto (um glifo pode valer mais de uma letra, como a
/// ligadura "fi") e a caixa dele, em pontos, com a origem no canto de cima à esquerda.
#[derive(Clone, Debug, PartialEq)]
pub struct PageChar {
    pub text: String,
    pub rect: aylis_core::RectF,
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

/// Junta os caracteres `chars` num texto: quebra de linha quando a linha muda, espaço quando
/// há um vão entre as letras sem um espaço no PDF.
pub fn join_text(chars: &[PageChar]) -> String {
    let mut out = String::new();
    let mut last: Option<&PageChar> = None;
    for c in chars {
        if let Some(p) = last {
            let height = p.rect.height.max(c.rect.height).max(0.1);
            let same_line = (p.rect.y + p.rect.height / 2.0 - (c.rect.y + c.rect.height / 2.0)).abs() < height * 0.5;
            let spaced = out.ends_with(char::is_whitespace) || c.text.starts_with(char::is_whitespace);
            if !same_line {
                while out.ends_with(' ') {
                    out.pop();
                }
                out.push('\n');
            } else if !spaced && c.rect.x - p.rect.right() > height * 0.15 {
                out.push(' ');
            }
        }
        out.push_str(&c.text);
        last = Some(c);
    }
    out
}
