//! Interface de desenho (o "TCanvas"). O core só conhece este trait; a implementação
//! real (Skia na CPU ou na GPU) fica no crate de renderização.

use crate::color::Color;
use crate::geometry::{PointF, RectF, SizeF};
use crate::image::Image;
use crate::path::Path;

/// Uma parada de cor num gradiente (`offset` de 0 a 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    pub offset: f32,
    pub color: Color,
}

impl GradientStop {
    pub const fn new(offset: f32, color: Color) -> Self {
        Self { offset, color }
    }
}

/// Como preencher uma forma.
#[derive(Clone, Debug, PartialEq)]
pub enum Brush {
    Solid(Color),
    Linear { start: PointF, end: PointF, stops: Vec<GradientStop> },
    Radial { center: PointF, radius: f32, stops: Vec<GradientStop> },
    /// Gradiente cônico (ótimo para bordas animadas girando).
    Sweep { center: PointF, start_angle: f32, stops: Vec<GradientStop> },
}

impl From<Color> for Brush {
    fn from(c: Color) -> Self {
        Brush::Solid(c)
    }
}

/// Como uma camada se junta ao que está por baixo dela (o `mix-blend-mode` do CSS e do
/// Photoshop). Só os modos que o Skia, o Direct2D e o Canvas 2D do navegador desenham igual.
/// `Difference` e `Exclusion` com branco são o negativo (a marca d'água que inverte o vídeo por
/// baixo); prefira a `Exclusion`, mais barata no Direct2D ([`Canvas::save_layer_blend`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BlendMode {
    /// Por cima, sem mistura.
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    /// A diferença entre as cores: o branco inverte, o preto não muda.
    Difference,
    /// Como a diferença, com menos contraste; com o branco, o mesmo negativo. No Direct2D, a
    /// placa mistura sem copiar o fundo.
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

impl BlendMode {
    pub const ALL: [BlendMode; 16] = [
        BlendMode::Normal,
        BlendMode::Multiply,
        BlendMode::Screen,
        BlendMode::Overlay,
        BlendMode::Darken,
        BlendMode::Lighten,
        BlendMode::ColorDodge,
        BlendMode::ColorBurn,
        BlendMode::HardLight,
        BlendMode::SoftLight,
        BlendMode::Difference,
        BlendMode::Exclusion,
        BlendMode::Hue,
        BlendMode::Saturation,
        BlendMode::Color,
        BlendMode::Luminosity,
    ];

    /// O nome no CSS (`globalCompositeOperation` do Canvas 2D): `color-dodge`...
    pub fn css(self) -> &'static str {
        match self {
            BlendMode::Normal => "source-over",
            BlendMode::Multiply => "multiply",
            BlendMode::Screen => "screen",
            BlendMode::Overlay => "overlay",
            BlendMode::Darken => "darken",
            BlendMode::Lighten => "lighten",
            BlendMode::ColorDodge => "color-dodge",
            BlendMode::ColorBurn => "color-burn",
            BlendMode::HardLight => "hard-light",
            BlendMode::SoftLight => "soft-light",
            BlendMode::Difference => "difference",
            BlendMode::Exclusion => "exclusion",
            BlendMode::Hue => "hue",
            BlendMode::Saturation => "saturation",
            BlendMode::Color => "color",
            BlendMode::Luminosity => "luminosity",
        }
    }
}

impl crate::prop::PropEnum for BlendMode {
    const NAMES: &'static [&'static str] = &[
        "normal",
        "multiply",
        "screen",
        "overlay",
        "darken",
        "lighten",
        "color_dodge",
        "color_burn",
        "hard_light",
        "soft_light",
        "difference",
        "exclusion",
        "hue",
        "saturation",
        "color",
        "luminosity",
    ];
    fn from_index(i: usize) -> Option<Self> {
        BlendMode::ALL.get(i).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Ponta das linhas.
/// Como as imagens reduzidas saem (a propriedade `image_quality` do `Form`, do `Image` e do
/// `Avatar`). `auto`: reduzida a menos da metade, a média da área (o cúbico de alta qualidade
/// no Direct2D, os mipmaps no Skia), lisa e sem serrilhado, e no resto o linear. `fast`: sempre o
/// linear, que lê só 2 × 2 pixels do original por pixel e serrilha na redução forte, mas custa
/// menos (sem placa de vídeo, numa VM ou na Área de Trabalho Remota, a metade). No navegador,
/// quem escolhe é o navegador, e a propriedade não muda nada.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ImageQuality {
    #[default]
    Auto,
    Fast,
}

impl ImageQuality {
    pub const ALL: [ImageQuality; 2] = [ImageQuality::Auto, ImageQuality::Fast];
}

/// O [`Canvas::draw_image`] com a `quality` do controle: `fast` vale só neste desenho, e
/// `auto` deixa a do form (o `fast` do form ou do controle manda).
pub fn draw_image_with(canvas: &mut dyn Canvas, quality: ImageQuality, image: &Image, src: RectF, dest: RectF, opacity: f32) {
    if quality == ImageQuality::Auto {
        return canvas.draw_image(image, src, dest, opacity);
    }
    let before = canvas.image_quality();
    canvas.set_image_quality(quality);
    canvas.draw_image(image, src, dest, opacity);
    canvas.set_image_quality(before);
}

impl crate::prop::PropEnum for ImageQuality {
    const NAMES: &'static [&'static str] = &["auto", "fast"];

    fn from_index(index: usize) -> Option<Self> {
        ImageQuality::ALL.get(index).copied()
    }

    fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineCap {
    #[default]
    Butt,
    Round,
    Square,
}

/// Junção entre segmentos.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineJoin {
    #[default]
    Miter,
    Round,
    Bevel,
}

/// Como contornar uma forma.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub brush: Brush,
    pub width: f32,
    /// Traço e espaço alternados (`[4.0, 2.0]`); `None` = linha contínua.
    pub dash: Option<Vec<f32>>,
    pub cap: LineCap,
    pub join: LineJoin,
}

impl Stroke {
    pub fn new(brush: impl Into<Brush>, width: f32) -> Self {
        Self { brush: brush.into(), width, dash: None, cap: LineCap::Butt, join: LineJoin::Miter }
    }

    pub fn dashed(mut self, pattern: Vec<f32>) -> Self {
        self.dash = Some(pattern);
        self
    }

    /// Pontas e junções arredondadas (o traço dos ícones).
    pub fn round(mut self) -> Self {
        self.cap = LineCap::Round;
        self.join = LineJoin::Round;
        self
    }
}

/// Sombra projetada.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub color: Color,
    /// Desfoque (raio, em unidades lógicas).
    pub blur: f32,
    pub offset: PointF,
    /// Quanto a sombra cresce além da forma (negativo encolhe).
    pub spread: f32,
}

impl Shadow {
    /// Nenhuma sombra: num controle, tira a do tema (o `"none"` da propriedade `shadow`; sem
    /// valor, vale a do tema).
    pub const NONE: Shadow = Shadow { color: Color::TRANSPARENT, blur: 0.0, offset: PointF::ZERO, spread: 0.0 };

    pub fn new(color: Color, blur: f32, dx: f32, dy: f32) -> Self {
        Self { color, blur, offset: PointF::new(dx, dy), spread: 0.0 }
    }

    /// Até onde a sombra passa da forma: o desfoque (os renderizadores usam sigma = metade
    /// do raio, e o desfoque some em 3 sigmas), o espalhamento e o deslocamento.
    pub fn reach(&self) -> f32 {
        self.blur * 1.5 + self.spread.max(0.0) + self.offset.x.abs().max(self.offset.y.abs())
    }

    /// Lê `"dx dy desfoque [espalhamento] [#cor]"`, como o `box-shadow` do CSS (aceita `px`).
    /// Sem cor, fica preto a 25%. `"none"` é [`Shadow::NONE`].
    pub fn parse(spec: &str) -> Option<Shadow> {
        if spec.trim().eq_ignore_ascii_case("none") {
            return Some(Self::NONE);
        }
        let mut numbers = Vec::new();
        let mut color = None;
        for token in spec.split(|c: char| c.is_whitespace() || c == ',').filter(|t| !t.is_empty()) {
            let number = token.strip_suffix("px").unwrap_or(token);
            if let Ok(v) = number.parse::<f32>() {
                numbers.push(v);
            } else if color.is_none() {
                color = Some(token.parse::<Color>().ok()?);
            } else {
                return None;
            }
        }
        if !(2..=4).contains(&numbers.len()) {
            return None;
        }
        Some(Shadow {
            color: color.unwrap_or(Color::BLACK.with_opacity(0.25)),
            blur: numbers.get(2).copied().unwrap_or(0.0).max(0.0),
            offset: PointF::new(numbers[0], numbers[1]),
            spread: numbers.get(3).copied().unwrap_or(0.0),
        })
    }

    /// O texto que [`Shadow::parse`] lê (o espalhamento só aparece quando não é zero).
    pub fn to_spec(&self) -> String {
        if *self == Self::NONE {
            return "none".into();
        }
        let n = |v: f32| format!("{}", (v * 100.0).round() / 100.0);
        let mut s = format!("{} {} {}", n(self.offset.x), n(self.offset.y), n(self.blur));
        if self.spread != 0.0 {
            s += &format!(" {}", n(self.spread));
        }
        s + " " + &self.color.to_hex()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FontWeight {
    Thin,
    Light,
    #[default]
    Normal,
    Medium,
    SemiBold,
    Bold,
    Black,
}

/// Fonte. `family` vazio = fonte padrão do sistema.
#[derive(Clone, Debug, PartialEq)]
pub struct FontSpec {
    pub family: String,
    pub size: f32,
    pub weight: FontWeight,
    pub italic: bool,
    pub underline: bool,
    /// Riscado no meio.
    pub strikeout: bool,
}

impl Default for FontSpec {
    fn default() -> Self {
        Self { family: String::new(), size: 14.0, weight: FontWeight::Normal, italic: false, underline: false, strikeout: false }
    }
}

impl FontSpec {
    pub fn new(family: impl Into<String>, size: f32) -> Self {
        Self { family: family.into(), size, ..Default::default() }
    }

    pub fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = weight;
        self
    }
}

/// Alinhamento do texto dentro do retângulo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextAlign {
    /// Esquerda (ou topo).
    #[default]
    Leading,
    Center,
    /// Direita (ou base).
    Trailing,
    /// Justificado: as linhas quebradas ocupam a largura
    /// toda, com o espaço que sobra dividido entre as palavras; a última linha de cada
    /// parágrafo (e o texto de uma linha só) fica à esquerda. Na vertical, vale o topo.
    Justify,
}

impl crate::prop::PropEnum for TextAlign {
    const NAMES: &'static [&'static str] = &["leading", "center", "trailing", "justify"];

    fn from_index(index: usize) -> Option<Self> {
        [TextAlign::Leading, TextAlign::Center, TextAlign::Trailing, TextAlign::Justify].get(index).copied()
    }

    fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    pub font: FontSpec,
    pub color: Color,
    pub h_align: TextAlign,
    pub v_align: TextAlign,
    /// Quebra automática de linha (nas palavras; palavra maior que a largura, no caractere).
    pub wrap: bool,
    /// Reticências quando não couber (por caractere, por palavra ou nenhuma).
    pub trimming: crate::text::Trimming,
    /// Espaço a mais entre as letras, em unidades lógicas (como o `letter_spacing` do
    /// `Label`; negativo aperta). Vale no desenho e nas medidas (`measure_text`,
    /// `measure_text_wrapped`): a largura de um texto ganha `letter_spacing` por letra, menos
    /// a última.
    pub letter_spacing: f32,
    /// Emoji coloridos (o padrão). Desligado, os emoji saem na cor do texto, com a fonte
    /// [`MONO_EMOJI_FAMILY`] (Noto Emoji) quando o app a registrou (o projeto com ela em
    /// `assets/fonts/`): assim o desenho é igual nos três renderizadores. Sem a fonte, cada
    /// renderizador faz o que pode (o Direct2D tira a cor da fonte de emoji do sistema; o
    /// navegador continua colorido).
    pub color_glyphs: bool,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            font: FontSpec::default(),
            color: Color::BLACK,
            h_align: TextAlign::Leading,
            v_align: TextAlign::Center,
            wrap: false,
            trimming: crate::text::Trimming::Character,
            letter_spacing: 0.0,
            color_glyphs: true,
        }
    }
}

/// A família da fonte de emoji sem cor do Aylis (Noto Emoji, SIL OFL 1.1, nos recursos da IDE:
/// `resources/fonts/notoemoji`). Veja [`TextStyle::color_glyphs`].
pub const MONO_EMOJI_FAMILY: &str = "Noto Emoji";

/// Os trechos do Unicode que o `color_glyphs: false` manda para a [`MONO_EMOJI_FAMILY`]: os
/// blocos de emoji e os símbolos que viram emoji (sem o ASCII: `#`, `*` e os dígitos ficam na
/// fonte pedida), com o seletor de variação, o ZWJ, a tecla e as marcas de bandeira. Os três
/// renderizadores usam a mesma lista (o navegador, como `unicode-range` da fonte).
pub const MONO_EMOJI_RANGES: &[(u32, u32)] = &[
    (0x00A9, 0x00A9),
    (0x00AE, 0x00AE),
    (0x200D, 0x200D),
    (0x203C, 0x203C),
    (0x2049, 0x2049),
    (0x20E3, 0x20E3),
    (0x2122, 0x2122),
    (0x2139, 0x2139),
    (0x2194, 0x2199),
    (0x21A9, 0x21AA),
    (0x231A, 0x231B),
    (0x2328, 0x2328),
    (0x23CF, 0x23CF),
    (0x23E9, 0x23F3),
    (0x23F8, 0x23FA),
    (0x24C2, 0x24C2),
    (0x25AA, 0x25AB),
    (0x25B6, 0x25B6),
    (0x25C0, 0x25C0),
    (0x25FB, 0x25FE),
    (0x2600, 0x27BF),
    (0x2934, 0x2935),
    (0x2B05, 0x2B07),
    (0x2B1B, 0x2B1C),
    (0x2B50, 0x2B50),
    (0x2B55, 0x2B55),
    (0x3030, 0x3030),
    (0x303D, 0x303D),
    (0x3297, 0x3297),
    (0x3299, 0x3299),
    (0xFE0E, 0xFE0F),
    (0x1F000, 0x1FAFF),
    (0xE0020, 0xE007F),
];

/// O caractere vai para a fonte de emoji sem cor? (Veja [`MONO_EMOJI_RANGES`].)
pub fn is_mono_emoji(c: char) -> bool {
    let c = c as u32;
    MONO_EMOJI_RANGES.iter().any(|&(a, b)| c >= a && c <= b)
}

/// Os trechos (em bytes) de `text` que vão para a fonte de emoji sem cor.
pub fn mono_emoji_ranges(text: &str) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (i, c) in text.char_indices() {
        if !is_mono_emoji(c) {
            continue;
        }
        let end = i + c.len_utf8();
        match out.last_mut() {
            Some(last) if last.1 == i => last.1 = end,
            _ => out.push((i, end)),
        }
    }
    out
}

/// A fonte de emoji sem cor está registrada (`aylis_core::fonts`)?
pub fn mono_emoji_available() -> bool {
    crate::fonts::registered().iter().any(|f| f.family == MONO_EMOJI_FAMILY)
}

/// O tamanho de `text` quebrado em `max_width` pela regra do `draw_text` (palavras; palavra
/// maior que a largura, no caractere), com a altura de linha `line_height`: a largura da linha
/// mais larga e a altura de todas. É o [`Canvas::measure_text_wrapped`] de cada renderizador,
/// com `measure` a largura de uma linha.
pub fn wrapped_size(text: &str, max_width: f32, line_height: f32, measure: &mut dyn FnMut(&str) -> f32) -> SizeF {
    if text.is_empty() {
        return SizeF::new(0.0, 0.0);
    }
    let lines = crate::text::layout_lines(text, max_width.max(1.0), usize::MAX, true, crate::text::Trimming::None, measure);
    let widest = lines.iter().map(|l| measure(l)).fold(0.0f32, f32::max);
    SizeF::new(widest, line_height * lines.len().max(1) as f32)
}

/// Guarda o resultado de [`Canvas::measure_text_wrapped`] por texto, estilo e largura: o
/// layout de uma tela mede os mesmos textos a cada quadro. Cada renderizador tem o seu (as
/// fontes são dele); recomeça quando as fontes do app mudam.
///
/// Em duas gerações: cheia, a atual vira a anterior e a mais velha sai; o que é achado na
/// anterior volta para a atual. Antes o cache se esvaziava inteiro ao chegar a 4096, e uma tela
/// com mais textos que isso (a grade de 10 mil células) media tudo de novo a cada quadro; agora
/// o que a tela usa a cada quadro fica, e só o que parou de aparecer sai. A consulta não aloca:
/// a chave é um hash de 64 bits do texto e do estilo, e o texto guardado confere a colisão
/// (antes, o texto e a família eram copiados em toda consulta).
#[derive(Default)]
pub struct WrapCache {
    generation: u64,
    current: std::collections::HashMap<u64, WrapEntry, std::hash::BuildHasherDefault<PassHasher>>,
    previous: std::collections::HashMap<u64, WrapEntry, std::hash::BuildHasherDefault<PassHasher>>,
    /// Os bytes de texto da geração atual (um texto enorme não enche a memória).
    bytes: usize,
}

/// Um tamanho guardado e o que o mediu: o texto, a fonte, o espaço entre letras, as cores dos
/// emoji e a largura (para conferir a colisão do hash).
struct WrapEntry {
    text: Box<str>,
    family: Box<str>,
    size: u32,
    weight: u8,
    italic: bool,
    letter_spacing: u32,
    color_glyphs: bool,
    width: u32,
    measured: SizeF,
}

impl WrapEntry {
    fn new(text: &str, style: &TextStyle, width: f32, measured: SizeF) -> Self {
        let font = &style.font;
        Self {
            text: text.into(),
            family: font.family.as_str().into(),
            size: font.size.to_bits(),
            weight: font.weight as u8,
            italic: font.italic,
            letter_spacing: style.letter_spacing.to_bits(),
            color_glyphs: style.color_glyphs,
            width: width.to_bits(),
            measured,
        }
    }

    fn matches(&self, text: &str, style: &TextStyle, width: f32) -> bool {
        let font = &style.font;
        *self.text == *text
            && *self.family == *font.family
            && self.size == font.size.to_bits()
            && self.weight == font.weight as u8
            && self.italic == font.italic
            && self.letter_spacing == style.letter_spacing.to_bits()
            && self.color_glyphs == style.color_glyphs
            && self.width == width.to_bits()
    }

    fn bytes(&self) -> usize {
        self.text.len() + self.family.len()
    }
}

/// O hasher das chaves já calculadas (`u64`): passa o número adiante, sem misturar de novo.
#[derive(Default)]
struct PassHasher(u64);

impl std::hash::Hasher for PassHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = self.0.rotate_left(8) ^ u64::from(b);
        }
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = value;
    }
}

/// O hash de 64 bits do texto, do estilo que muda a quebra e da largura (sem alocar).
fn wrap_key(text: &str, style: &TextStyle, width: f32) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    text.hash(&mut h);
    style.font.family.hash(&mut h);
    style.font.size.to_bits().hash(&mut h);
    (style.font.weight as u8).hash(&mut h);
    style.font.italic.hash(&mut h);
    style.letter_spacing.to_bits().hash(&mut h);
    style.color_glyphs.hash(&mut h);
    width.to_bits().hash(&mut h);
    h.finish()
}

/// `AYLIS_WRAP_CACHE=single` volta ao cache de antes (uma geração de 4096, que se esvazia
/// inteira ao encher), para medir o antes no `text_grid`; lido uma vez.
fn single_generation() -> bool {
    static SINGLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SINGLE.get_or_init(|| std::env::var("AYLIS_WRAP_CACHE").is_ok_and(|v| v.trim() == "single"))
}

impl WrapCache {
    /// Quantos tamanhos cada geração guarda (as duas juntas, o dobro).
    const MAX: usize = 16_384;

    /// Quantos bytes de texto cada geração guarda.
    const MAX_BYTES: usize = 8 << 20;

    /// O tamanho guardado, ou o calculado por `compute` (e guardado).
    pub fn get_or(&mut self, text: &str, style: &TextStyle, max_width: f32, compute: impl FnOnce() -> SizeF) -> SizeF {
        self.get_or_keyed(wrap_key(text, style, max_width), text, style, max_width, compute)
    }

    /// Como [`get_or`](Self::get_or), com a chave já calculada (os testes forçam a colisão).
    fn get_or_keyed(&mut self, key: u64, text: &str, style: &TextStyle, max_width: f32, compute: impl FnOnce() -> SizeF) -> SizeF {
        let generation = crate::fonts::generation();
        if generation != self.generation {
            self.clear();
            self.generation = generation;
        }
        if let Some(entry) = self.current.get(&key).filter(|e| e.matches(text, style, max_width)) {
            return entry.measured;
        }
        // Achado na anterior: volta para a atual (o que a tela ainda usa não sai na próxima).
        if let Some(entry) = self.previous.remove(&key) {
            if entry.matches(text, style, max_width) {
                let measured = entry.measured;
                self.store(key, entry);
                return measured;
            }
        }
        let measured = compute();
        self.store(key, WrapEntry::new(text, style, max_width, measured));
        measured
    }

    /// Guarda na geração atual; cheia, ela vira a anterior (a mais velha sai).
    fn store(&mut self, key: u64, entry: WrapEntry) {
        if single_generation() {
            // O "antes", para medir: uma geração de 4096 que se esvazia inteira.
            if self.current.len() >= 4096 {
                self.clear();
            }
        } else if self.current.len() >= Self::MAX || self.bytes >= Self::MAX_BYTES {
            std::mem::swap(&mut self.current, &mut self.previous);
            self.current.clear();
            self.bytes = 0;
        }
        self.bytes += entry.bytes();
        if let Some(old) = self.current.insert(key, entry) {
            self.bytes = self.bytes.saturating_sub(old.bytes());
        }
    }

    fn clear(&mut self) {
        self.current.clear();
        self.previous.clear();
        self.bytes = 0;
    }

    /// Quantos tamanhos guarda (as duas gerações).
    pub fn len(&self) -> usize {
        self.current.len() + self.previous.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod wrap_cache_tests {
    use super::*;

    fn style() -> TextStyle {
        TextStyle::default()
    }

    /// Mede `text` pelo cache, contando as vezes que `compute` rodou.
    fn measure(cache: &mut WrapCache, text: &str, computed: &mut usize) -> SizeF {
        cache.get_or(text, &style(), 100.0, || {
            *computed += 1;
            SizeF::new(text.len() as f32, 10.0)
        })
    }

    /// Cheia, a geração atual vira a anterior: o que estava nela ainda é achado (e volta para a
    /// atual) sem medir de novo; antes, o cache se esvaziava e media tudo.
    #[test]
    fn a_full_generation_becomes_the_previous_and_is_still_found() {
        let mut cache = WrapCache::default();
        let mut computed = 0;
        for i in 0..WrapCache::MAX {
            measure(&mut cache, &format!("t{i}"), &mut computed);
        }
        assert_eq!(computed, WrapCache::MAX);
        // Uma a mais: a atual vira a anterior.
        measure(&mut cache, "novo", &mut computed);
        assert_eq!(cache.previous.len(), WrapCache::MAX);
        assert_eq!(cache.current.len(), 1);
        // O mais antigo ainda está lá (na anterior) e volta para a atual.
        assert_eq!(measure(&mut cache, "t0", &mut computed), SizeF::new(2.0, 10.0));
        assert_eq!(computed, WrapCache::MAX + 1, "achado na anterior, sem medir");
        assert_eq!(cache.current.len(), 2);
        assert_eq!(cache.previous.len(), WrapCache::MAX - 1);
    }

    /// Uma tela do tamanho de uma geração, com a troca de geração no meio do primeiro quadro: o
    /// que ficou na anterior volta para a atual, e nada é medido de novo (com mais textos que uma
    /// geração, a anterior sai com parte da tela: o limite é por geração).
    #[test]
    fn a_screen_as_big_as_a_generation_measures_once_across_the_rotation() {
        let mut cache = WrapCache::default();
        let mut computed = 0;
        for i in 0..1000 {
            measure(&mut cache, &format!("antigo {i}"), &mut computed);
        }
        let texts: Vec<String> = (0..WrapCache::MAX).map(|i| format!("célula {i}")).collect();
        for text in &texts {
            measure(&mut cache, text, &mut computed);
        }
        let first = computed;
        for _ in 0..3 {
            for text in &texts {
                measure(&mut cache, text, &mut computed);
            }
        }
        assert_eq!(computed, first, "os quadros seguintes acharam tudo guardado");
    }

    /// A mais velha sai: duas gerações cheias depois, o primeiro texto é medido de novo.
    #[test]
    fn the_oldest_generation_goes_away() {
        let mut cache = WrapCache::default();
        let mut computed = 0;
        measure(&mut cache, "velho", &mut computed);
        for i in 0..2 * WrapCache::MAX {
            measure(&mut cache, &format!("t{i}"), &mut computed);
        }
        let before = computed;
        measure(&mut cache, "velho", &mut computed);
        assert_eq!(computed, before + 1, "o mais velho saiu e foi medido de novo");
        assert!(cache.len() <= 2 * WrapCache::MAX);
    }

    /// Dois textos com o mesmo hash (forçado): o guardado confere o texto, e o outro é medido
    /// (nunca o tamanho de um devolvido para o outro).
    #[test]
    fn a_hash_collision_is_caught_by_the_stored_text() {
        let mut cache = WrapCache::default();
        let s = style();
        let a = cache.get_or_keyed(42, "um texto", &s, 100.0, || SizeF::new(1.0, 1.0));
        let b = cache.get_or_keyed(42, "outro texto", &s, 100.0, || SizeF::new(2.0, 2.0));
        assert_eq!(a, SizeF::new(1.0, 1.0));
        assert_eq!(b, SizeF::new(2.0, 2.0), "a colisão não devolveu o tamanho do outro");
        // Outra largura, mesmo texto e mesmo hash: também medido.
        let c = cache.get_or_keyed(42, "outro texto", &s, 50.0, || SizeF::new(3.0, 3.0));
        assert_eq!(c, SizeF::new(3.0, 3.0));
        // E o último guardado é achado.
        let d = cache.get_or_keyed(42, "outro texto", &s, 50.0, || panic!("devia estar guardado"));
        assert_eq!(d, SizeF::new(3.0, 3.0));
    }
}

/// Superfície de desenho. Coordenadas em unidades lógicas, relativas à transformação
/// atual (o `Ui` já posiciona o canvas na origem de cada controle antes de pintá-lo).
pub trait Canvas {
    /// Guarda transformação, clip e camada atuais.
    fn save(&mut self);
    /// Volta ao último `save` (ou `save_layer`).
    fn restore(&mut self);
    fn translate(&mut self, dx: f32, dy: f32);
    fn scale(&mut self, sx: f32, sy: f32);
    fn rotate(&mut self, degrees: f32);
    fn clip_rect(&mut self, rect: RectF);
    /// Abre uma camada com opacidade; tudo até o `restore` correspondente é composto
    /// junto com essa opacidade.
    fn save_layer(&mut self, opacity: f32);

    /// Como [`save_layer`](Self::save_layer), e no `restore` a camada se junta ao que está
    /// por baixo pelo modo `mode`. `bounds`: até onde a camada desenha (nas coordenadas de
    /// agora), para o renderizador misturar só ali. O padrão (um canvas sem mistura) é a
    /// camada normal.
    ///
    /// **O custo no Direct2D:** cada camada (fora a `normal`) custa um `Flush` (um envio à
    /// placa no meio da pintura) e uma cópia do fundo onde ela cai, e a pintura refaz a camada
    /// sempre que algo por baixo muda (um vídeo, a cada quadro). A exceção é a `exclusion`, que
    /// a placa mistura sem copiar o fundo (fica só o `Flush`). Para texto ou marca **branca**,
    /// use a `exclusion` no lugar da `difference`: com o branco as duas dão o mesmo pixel (o
    /// negativo do fundo), nos três renderizadores. O perfil do app (`profile`) mostra, por
    /// pintura, as camadas, os `Flush` e as cópias do fundo.
    fn save_layer_blend(&mut self, opacity: f32, mode: BlendMode, bounds: RectF) {
        let _ = (mode, bounds);
        self.save_layer(opacity);
    }

    /// Abre uma camada com os efeitos (`effect_*`): no `restore`, o desenho dela sai com as cores
    /// trocadas e desfocado. `bounds`: até onde a camada desenha, sem o desfoque (nas coordenadas
    /// de agora). O padrão (um canvas sem efeitos) é a camada comum.
    fn save_layer_effects(&mut self, effects: &crate::Effects, bounds: RectF) {
        let _ = (effects, bounds);
        self.save_layer(1.0);
    }

    /// Preenche um retângulo (`radius` > 0 arredonda os cantos).
    fn fill_rect(&mut self, rect: RectF, radius: f32, brush: &Brush);
    /// Traça a borda de um retângulo **por dentro**: o traço inteiro cabe em `rect` (o
    /// `box-sizing: border-box` do CSS), nos três renderizadores. Uma moldura de 1 px fica no
    /// primeiro pixel de dentro, nítida; para traçar pelo meio da linha, aumente o retângulo
    /// em meia largura do traço (o relatório do Tabernáculo, T09).
    fn stroke_rect(&mut self, rect: RectF, radius: f32, stroke: &Stroke);
    fn fill_ellipse(&mut self, rect: RectF, brush: &Brush);
    /// Traça a elipse por dentro de `rect`, como o [`stroke_rect`](Self::stroke_rect).
    fn stroke_ellipse(&mut self, rect: RectF, stroke: &Stroke);
    fn draw_line(&mut self, from: PointF, to: PointF, stroke: &Stroke);
    fn draw_text(&mut self, text: &str, rect: RectF, style: &TextStyle);
    /// Tamanho do texto numa linha só (sem quebra), com a mesma fonte usada no desenho.
    fn measure_text(&mut self, text: &str, style: &TextStyle) -> SizeF;

    /// Tamanho do texto quebrado em `max_width`, com a mesma quebra do
    /// [`draw_text`](Self::draw_text) com `wrap` (a largura da linha mais larga e a altura de
    /// todas as linhas). Os renderizadores guardam o resultado por texto, estilo e largura
    /// ([`WrapCache`]); o padrão mede pelo [`measure_text`](Self::measure_text).
    fn measure_text_wrapped(&mut self, text: &str, style: &TextStyle, max_width: f32) -> SizeF {
        let line_height = self.measure_text("Ag", style).height;
        wrapped_size(text, max_width, line_height, &mut |s| self.measure_text(s, style).width)
    }

    /// Desenha a parte `src` da imagem (em pixels da imagem) no retângulo `dest`. O padrão
    /// não desenha nada (canvases de teste).
    fn draw_image(&mut self, image: &Image, src: RectF, dest: RectF, opacity: f32) {
        let _ = (image, src, dest, opacity);
    }

    /// Tamanho da imagem em pixels (decodifica se preciso). `None` se não der para ler.
    fn image_size(&mut self, image: &Image) -> Option<SizeF> {
        image.known_size()
    }

    /// Como o [`draw_image`](Self::draw_image) reduz as imagens daqui em diante
    /// ([`ImageQuality`]): o núcleo põe a do form no começo da pintura, e o `Image` e o
    /// `Avatar` com `fast` trocam só enquanto desenham. O padrão não guarda nada (canvases de
    /// teste).
    fn set_image_quality(&mut self, quality: ImageQuality) {
        let _ = quality;
    }

    /// Veja [`set_image_quality`](Self::set_image_quality).
    fn image_quality(&self) -> ImageQuality {
        ImageQuality::Auto
    }

    /// Recorta para um retângulo de cantos arredondados (o padrão recorta sem arredondar).
    fn clip_round_rect(&mut self, rect: RectF, radius: f32) {
        let _ = radius;
        self.clip_rect(rect);
    }

    /// Preenche um caminho (regra "não zero"). O padrão não preenche (canvases de teste).
    fn fill_path(&mut self, path: &Path, brush: &Brush) {
        let _ = (path, brush);
    }

    /// Recorta para o interior do caminho (`inverse`: para o exterior). O padrão recorta
    /// para o retângulo do caminho (e não recorta com `inverse`).
    fn clip_path(&mut self, path: &Path, inverse: bool) {
        if !inverse {
            self.clip_rect(path.bounds());
        }
    }

    /// Desfoca o que já foi desenhado embaixo de `rect` (cantos `radius`), com o desvio
    /// `blur` (o "material" do vidro: Liquid Glass, Mica, Acrylic). Devolve `false` se o
    /// canvas não sabe desfocar (quem chama usa um fundo mais opaco no lugar).
    fn backdrop_blur(&mut self, rect: RectF, radius: f32, blur: f32) -> bool {
        let _ = (rect, radius, blur);
        false
    }

    /// Máscara de alfa (o "track matte" do After Effects). `begin_masked` abre uma camada
    /// para o conteúdo; depois de desenhá-lo, `begin_mask` passa a desenhar a máscara (o
    /// alfa dela recorta o conteúdo; com `inverse`, o contrário) e `end_mask` compõe tudo.
    /// Devolve `false` se o canvas não sabe fazer (aí quem chama recorta com
    /// [`clip_path`](Canvas::clip_path)).
    fn begin_masked(&mut self, inverse: bool) -> bool {
        let _ = inverse;
        false
    }

    /// Veja [`begin_masked`](Canvas::begin_masked).
    fn begin_mask(&mut self) {}

    /// Como [`begin_mask`](Canvas::begin_mask), com a máscara de luminância (o `<mask>` do
    /// SVG): o que recorta o conteúdo é o brilho da máscara vezes o alfa dela (branco mostra,
    /// preto esconde), e não só o alfa. O padrão usa o alfa.
    fn begin_luminance_mask(&mut self) {
        self.begin_mask();
    }

    /// Veja [`begin_masked`](Canvas::begin_masked).
    fn end_mask(&mut self) {}

    /// Desenho caro e parado (um mapa com centenas de caminhos, um gráfico vetorial)
    /// guardado como imagem pela `key`: `true` quando a imagem guardada já foi desenhada em
    /// `rect` (quem chama não desenha nada). Com `false`, quem chama desenha em `rect` e
    /// chama [`end_cached`](Canvas::end_cached), que guarda o resultado e o compõe. A
    /// chave deve mudar com tudo o que muda o desenho (cores, destaque, área); o tamanho em
    /// pixels já entra nela. O padrão não guarda nada (desenha sempre).
    fn begin_cached(&mut self, key: u64, rect: RectF) -> bool {
        let _ = (key, rect);
        false
    }

    /// Veja [`begin_cached`](Canvas::begin_cached).
    fn end_cached(&mut self) {}

    /// O renderizador guarda os glifos já desenhados (o Skia): desenhar de novo um texto,
    /// mesmo um emoji colorido, custa quase o mesmo que compor uma imagem guardada. Sem isso (o
    /// Direct2D desenha o emoji colorido de novo a cada vez, perto de 0,7 ms), vale guardar o
    /// texto caro e repetido com [`begin_cached`](Canvas::begin_cached), como o `EmojiPicker`.
    fn caches_glyphs(&self) -> bool {
        false
    }

    /// Solta as imagens guardadas com a `key` de [`begin_cached`](Canvas::begin_cached): o
    /// núcleo chama quando a camada de um controle deixa de valer (a transição acabou, o
    /// desenho de dentro mudou), para ela não ocupar memória até sair pelo limite.
    fn forget_cached(&mut self, key: u64) {
        let _ = key;
    }

    /// Contorna um caminho. O padrão desenha as curvas como retas.
    fn stroke_path(&mut self, path: &Path, stroke: &Stroke) {
        for (points, closed) in path.flatten(8) {
            for w in points.windows(2) {
                self.draw_line(w[0], w[1], stroke);
            }
            if closed && points.len() > 2 {
                self.draw_line(points[points.len() - 1], points[0], stroke);
            }
        }
    }

    /// Sombra de um retângulo (de cantos arredondados). O padrão não desenha.
    fn draw_shadow(&mut self, rect: RectF, radius: f32, shadow: &Shadow) {
        let _ = (rect, radius, shadow);
    }

    /// Quantos pixels da tela há em uma unidade lógica, com a transformação atual (para
    /// quem desenha por fora, como o 3D, criar a imagem já no tamanho certo).
    fn device_scale(&self) -> f32 {
        1.0
    }

    /// A GPU em que este canvas desenha, para quem desenha por fora (o 3D) usar a mesma e
    /// entregar o resultado sem passar pela CPU. `None`: canvas na CPU.
    fn gpu_device(&self) -> Option<GpuDevice> {
        None
    }

    /// Quantas vezes o monitor passa do branco do SDR nesta janela (`color_output = hdr`, com
    /// o HDR ligado no sistema): 1,0 sem HDR. O vídeo pede os quadros em HDR só quando passa
    /// de 1 ([`SurfaceColor::LinearScrgb`]).
    ///
    /// O número é o que o sistema informa do monitor, sem teto: em alguns modos de HDR o
    /// monitor anuncia um pico exagerado (já se viu folga de 35). Quem ajusta o próprio
    /// conteúdo por ele limita do seu lado.
    fn hdr_headroom(&self) -> f32 {
        1.0
    }

    /// Compõe no retângulo `dest` uma imagem que já está na GPU (veja [`GpuSurface`]), sem
    /// copiar para a CPU. Devolve `false` se o canvas não sabe (quem chama copia os pixels
    /// e usa [`draw_image`](Canvas::draw_image)).
    fn draw_gpu_surface(&mut self, dest: RectF, surface: &GpuSurface) -> bool {
        let _ = (dest, surface);
        false
    }

    /// Quem desenha por fora (o 3D) mexeu no estado da GPU deste canvas (no OpenGL, o mesmo
    /// contexto): o canvas não pode confiar no que guardou. Vale também quando o resultado
    /// volta pela CPU, com [`draw_image`](Canvas::draw_image).
    fn gpu_state_changed(&mut self) {}
}

/// A GPU de um canvas (veja [`Canvas::gpu_device`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuDevice {
    /// Direct3D 11 (o Direct2D), no adaptador com este LUID.
    Direct3D11 { adapter_luid: i64 },
    /// OpenGL (o Skia na GPU). `loader` é o endereço de uma
    /// `unsafe extern "C" fn(*const c_char) -> *const c_void` que acha as funções do OpenGL
    /// pelo nome; `context` identifica o contexto (quem desenha por fora cria os recursos
    /// nele, e por isso precisa de um por contexto).
    OpenGl { loader: usize, context: usize },
    /// Metal (o Skia no iOS): o `id<MTLDevice>` em que o canvas desenha.
    Metal { device: usize },
    /// Navegador (Canvas 2D): quem desenha por fora usa um `<canvas>` próprio (WebGPU ou
    /// WebGL), que o canvas copia na GPU com `drawImage`.
    Web,
}

/// Imagem na GPU desenhada por fora do aylis (o 3D), para o renderizador compor com os
/// controles sem passar pela CPU (veja [`Canvas::draw_gpu_surface`]).
///
/// Os números são handles do sistema; o núcleo não os interpreta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuSurface {
    /// Textura BGRA (alfa pré-multiplicado) compartilhada do Direct3D 12, com duas cercas
    /// compartilhadas: o renderizador espera `ready` chegar a `ready_value` antes de ler,
    /// e marca `release` com `release_value` quando o quadro que a leu terminar (aí quem
    /// desenha pode reescrever a textura).
    ///
    /// Vale também para uma textura do Direct3D 11 com handle NT e cercas `ID3D11Fence`
    /// compartilhadas (os quadros de vídeo do `aylis-media`): o renderizador abre as duas do
    /// mesmo jeito.
    D3D12 {
        /// Identifica a textura (o handle pode ser reaproveitado pelo sistema depois de fechado).
        id: u64,
        texture: isize,
        width: u32,
        height: u32,
        ready: isize,
        ready_value: u64,
        release: isize,
        release_value: u64,
        /// Em que cor vêm os pixels: BGRA de 8 bits (`Srgb`, o de sempre) ou meia precisão
        /// linear em scRGB (`LinearScrgb`, o vídeo HDR; 1,0 é o branco de 80 nits).
        color: SurfaceColor,
    },
    /// Textura do OpenGL (RGBA, alfa pré-multiplicado), no mesmo contexto do canvas: os
    /// comandos já estão em ordem, sem cercas.
    GlTexture { id: u64, texture: u32, width: u32, height: u32 },
    /// Um `AHardwareBuffer` do Android (o quadro do decodificador de vídeo, em YUV ou RGB), que o
    /// canvas no OpenGL lê como textura externa. Só a parte visível aparece: `width` × `height` a
    /// partir de `left` e `top`, num buffer de `buffer_width` × `buffer_height`. Quem entrega
    /// segura o buffer até a placa terminar de ler ([`gpu::after_flush`](crate::gpu::after_flush)).
    AndroidBuffer { id: u64, buffer: usize, width: u32, height: u32, left: u32, top: u32, buffer_width: u32, buffer_height: u32 },
    /// Um `id<MTLTexture>` BGRA (alfa pré-multiplicado) do mesmo aparelho do canvas. Quem entrega
    /// segura a textura até a placa terminar de ler, como no `AndroidBuffer`.
    MetalTexture { id: u64, texture: usize, width: u32, height: u32 },
    /// Um `<canvas>` da página com `id="aylis-3d-<element>"`, já desenhado neste quadro.
    WebCanvas { element: u32, width: u32, height: u32 },
}

/// Em que cor vêm os pixels de uma [`GpuSurface`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SurfaceColor {
    /// BGRA de 8 bits no espaço sRGB (alfa pré-multiplicado).
    #[default]
    Srgb,
    /// RGBA de meia precisão, linear, em scRGB: 1,0 é o branco de 80 nits, e o que passa de
    /// 1,0 é mais claro que ele (o vídeo HDR convertido pelo processador de vídeo).
    LinearScrgb,
}

/// Medição de texto, usada fora da pintura (layout, auto-size).
pub trait TextService {
    /// Tamanho do texto; com `max_width`, considera a quebra de linha.
    fn measure(&self, text: &str, style: &TextStyle, max_width: Option<f32>) -> SizeF;

    /// A fonte do estilo, ou a que o sistema põe no lugar dela, desenha `text` (um caractere,
    /// um emoji com a sequência dele) sem o quadradinho do caractere que falta e, na sequência
    /// com ZWJ, numa figura só? `None`: não dá para saber, e quem pergunta mostra. O padrão
    /// responde `None`, para não quebrar quem implementa. Quem pergunta guarda a resposta (é
    /// lenta: consulta as fontes do sistema).
    fn has_glyphs(&self, _text: &str, _style: &TextStyle) -> Option<bool> {
        None
    }

    /// Onde cada caractere de `text` (uma linha) fica no desenho: uma caixa por faixa de
    /// `ranges` (em bytes, um caractere visto cada, na ordem do texto), a partir da esquerda do
    /// texto. Só é perguntado para o texto com hebraico ou árabe ([`Ui::bidi_line`](crate::Ui::bidi_line)),
    /// em que a largura do começo da linha não diz o lugar do cursor. Os caracteres de uma
    /// ligadura podem dar todos a caixa dela. `None` (o padrão): não dá para saber, e o cursor
    /// conta da esquerda.
    fn grapheme_boxes(&self, _text: &str, _style: &TextStyle, _ranges: &[std::ops::Range<usize>]) -> Option<Vec<crate::bidi::CharBox>> {
        None
    }
}

/// O texto sem o que não é desenhado sozinho numa sequência de emoji (ZWJ, seletores de
/// variação, a tecla U+20E3 e as etiquetas das bandeiras de região): os caracteres que a fonte
/// tem de ter. Para as implementações de [`TextService::has_glyphs`].
pub fn emoji_base_chars(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars().filter(|c| !matches!(c, '\u{200D}' | '\u{FE0E}' | '\u{FE0F}' | '\u{20E3}' | '\u{E0020}'..='\u{E007F}'))
}

/// Sublinhado e tachado de uma linha de texto já desenhada (para os renderizadores que não
/// fazem sozinhos): `x` e `width` são os da linha, `top` e `line_height` a faixa dela.
pub fn decorate_line(canvas: &mut dyn Canvas, font: &FontSpec, color: Color, x: f32, width: f32, top: f32, line_height: f32) {
    if !(font.underline || font.strikeout) || width <= 0.0 {
        return;
    }
    let stroke = Stroke::new(color, (font.size / 14.0).max(1.0));
    let middle = top + line_height / 2.0;
    if font.underline {
        let y = middle + font.size * 0.45;
        canvas.draw_line(PointF::new(x, y), PointF::new(x + width, y), &stroke);
    }
    if font.strikeout {
        let y = middle + font.size * 0.05;
        canvas.draw_line(PointF::new(x, y), PointF::new(x + width, y), &stroke);
    }
}

/// A suavização do texto no app inteiro (o `text_antialias` do `.aylisproj`, que o projeto
/// aplica ao abrir). O padrão, `Grayscale`, sai igual nos três renderizadores; `ClearType`
/// usa o subpixel onde há (Direct2D e Skia) e só onde o destino é opaco (a janela com fundo
/// sólido): nas camadas transparentes, na janela transparente e no navegador, que não faz
/// subpixel, o texto continua em cinza. É uma diferença aceita entre os renderizadores, por
/// escolha do app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextAntialias {
    #[default]
    Grayscale,
    ClearType,
}

impl TextAntialias {
    /// O nome gravado no projeto (`grayscale`, `cleartype`).
    pub fn name(self) -> &'static str {
        match self {
            TextAntialias::Grayscale => "grayscale",
            TextAntialias::ClearType => "cleartype",
        }
    }

    /// Pelo nome; outro qualquer: `None`.
    pub fn parse(name: &str) -> Option<TextAntialias> {
        match name {
            "grayscale" => Some(TextAntialias::Grayscale),
            "cleartype" => Some(TextAntialias::ClearType),
            _ => None,
        }
    }
}

static TEXT_ANTIALIAS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Troca a suavização do texto do app inteiro (vale na próxima pintura).
pub fn set_text_antialias(mode: TextAntialias) {
    TEXT_ANTIALIAS.store(mode == TextAntialias::ClearType, std::sync::atomic::Ordering::Relaxed);
}

/// A suavização do texto que vale agora ([`set_text_antialias`]).
pub fn text_antialias() -> TextAntialias {
    if TEXT_ANTIALIAS.load(std::sync::atomic::Ordering::Relaxed) { TextAntialias::ClearType } else { TextAntialias::Grayscale }
}
