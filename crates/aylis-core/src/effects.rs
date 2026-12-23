//! Os efeitos de um controle (as propriedades `effect_*`): inverter, tons de cinza, sépia,
//! brilho, contraste, saturação, matiz e desfoque, sobre o desenho dele com os filhos (o
//! `filter` do CSS). As cores viram uma matriz só, calculada aqui, e cada renderizador apenas a
//! aplica: o resultado é o mesmo em todos.

/// Os efeitos, na ordem em que valem: brilho, contraste, saturação, matiz, cinza, sépia,
/// inverter e, por fim, o desfoque.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effects {
    /// Quanto inverte as cores (0 a 1).
    pub invert: f32,
    /// Quanto vai para tons de cinza (0 a 1).
    pub grayscale: f32,
    /// Quanto vai para sépia (0 a 1).
    pub sepia: f32,
    /// O brilho (1 = como é, 0 = preto).
    pub brightness: f32,
    /// O contraste (1 = como é, 0 = cinza).
    pub contrast: f32,
    /// A saturação (1 = como é, 0 = sem cor).
    pub saturation: f32,
    /// O giro das cores, em graus.
    pub hue: f32,
    /// O desfoque, em pontos (o desvio padrão, como o `blur()` do CSS).
    pub blur: f32,
}

impl Default for Effects {
    fn default() -> Self {
        Self { invert: 0.0, grayscale: 0.0, sepia: 0.0, brightness: 1.0, contrast: 1.0, saturation: 1.0, hue: 0.0, blur: 0.0 }
    }
}

/// Uma matriz de cor: quatro linhas (R, G, B, A) com o peso de R, G, B, A e a soma, nas cores de
/// 0 a 1 sem pré-multiplicar.
pub type ColorMatrix = [f32; 20];

const IDENTITY: ColorMatrix = [
    1.0, 0.0, 0.0, 0.0, 0.0, //
    0.0, 1.0, 0.0, 0.0, 0.0, //
    0.0, 0.0, 1.0, 0.0, 0.0, //
    0.0, 0.0, 0.0, 1.0, 0.0,
];

/// Os nomes das propriedades, na ordem do inspetor.
pub(crate) const NAMES: [&str; 8] =
    ["effect_invert", "effect_grayscale", "effect_sepia", "effect_brightness", "effect_contrast", "effect_saturation", "effect_hue", "effect_blur"];

/// Uma matriz só com as cores (o alfa como é).
fn rgb(m: [[f32; 3]; 3], add: f32) -> ColorMatrix {
    let mut out = IDENTITY;
    for (row, weights) in m.iter().enumerate() {
        out[row * 5..row * 5 + 3].copy_from_slice(weights);
        out[row * 5 + 4] = add;
    }
    out
}

/// `next` depois de `first`.
fn then(first: &ColorMatrix, next: &ColorMatrix) -> ColorMatrix {
    let mut out = [0.0; 20];
    for row in 0..4 {
        for col in 0..5 {
            let sum: f32 = (0..4).map(|k| next[row * 5 + k] * first[k * 5 + col]).sum();
            out[row * 5 + col] = sum + if col == 4 { next[row * 5 + 4] } else { 0.0 };
        }
    }
    out
}

/// Entre "como é" (0) e `m` (1).
fn toward(m: [[f32; 3]; 3], amount: f32) -> ColorMatrix {
    let mut out = m;
    for (r, row) in out.iter_mut().enumerate() {
        for (c, v) in row.iter_mut().enumerate() {
            let same = if r == c { 1.0 } else { 0.0 };
            *v = same + (*v - same) * amount;
        }
    }
    rgb(out, 0.0)
}

/// O brilho de cada cor (os pesos do CSS e do SVG).
const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];

impl Effects {
    /// Sem efeito nenhum (o padrão).
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }

    pub(crate) fn field(&self, name: &str) -> Option<f32> {
        Some(match name {
            "effect_invert" => self.invert,
            "effect_grayscale" => self.grayscale,
            "effect_sepia" => self.sepia,
            "effect_brightness" => self.brightness,
            "effect_contrast" => self.contrast,
            "effect_saturation" => self.saturation,
            "effect_hue" => self.hue,
            "effect_blur" => self.blur,
            _ => return None,
        })
    }

    pub(crate) fn set_field(&mut self, name: &str, value: f32) {
        let part = value.clamp(0.0, 1.0);
        let times = value.clamp(0.0, 10.0);
        match name {
            "effect_invert" => self.invert = part,
            "effect_grayscale" => self.grayscale = part,
            "effect_sepia" => self.sepia = part,
            "effect_brightness" => self.brightness = times,
            "effect_contrast" => self.contrast = times,
            "effect_saturation" => self.saturation = times,
            "effect_hue" => self.hue = value,
            "effect_blur" => self.blur = value.clamp(0.0, 200.0),
            _ => {}
        }
    }

    /// Até onde o desfoque espalha o desenho, em pontos.
    pub fn reach(&self) -> f32 {
        (self.blur * 3.0).ceil()
    }

    /// Os efeitos de cor numa matriz só; `None` sem nenhum (só o desfoque, ou nada).
    pub fn color_matrix(&self) -> Option<ColorMatrix> {
        if (Effects { blur: 0.0, ..*self }).is_none() {
            return None;
        }
        let [r, g, b] = LUMA;
        let gray = [[r, g, b]; 3];
        let mut m = IDENTITY;
        let mut add = |step: ColorMatrix| m = then(&m, &step);
        if self.brightness != 1.0 {
            let k = self.brightness;
            add(rgb([[k, 0.0, 0.0], [0.0, k, 0.0], [0.0, 0.0, k]], 0.0));
        }
        if self.contrast != 1.0 {
            let k = self.contrast;
            add(rgb([[k, 0.0, 0.0], [0.0, k, 0.0], [0.0, 0.0, k]], 0.5 - 0.5 * k));
        }
        if self.saturation != 1.0 {
            add(toward(gray, 1.0 - self.saturation));
        }
        if self.hue != 0.0 {
            // O `hue-rotate()` do CSS.
            let (s, c) = self.hue.to_radians().sin_cos();
            add(rgb(
                [
                    [0.213 + c * 0.787 - s * 0.213, 0.715 - c * 0.715 - s * 0.715, 0.072 - c * 0.072 + s * 0.928],
                    [0.213 - c * 0.213 + s * 0.143, 0.715 + c * 0.285 + s * 0.140, 0.072 - c * 0.072 - s * 0.283],
                    [0.213 - c * 0.213 - s * 0.787, 0.715 - c * 0.715 + s * 0.715, 0.072 + c * 0.928 + s * 0.072],
                ],
                0.0,
            ));
        }
        if self.grayscale > 0.0 {
            add(toward(gray, self.grayscale));
        }
        if self.sepia > 0.0 {
            add(toward([[0.393, 0.769, 0.189], [0.349, 0.686, 0.168], [0.272, 0.534, 0.131]], self.sepia));
        }
        if self.invert > 0.0 {
            let k = 1.0 - 2.0 * self.invert;
            add(rgb([[k, 0.0, 0.0], [0.0, k, 0.0], [0.0, 0.0, k]], self.invert));
        }
        Some(m)
    }

    /// Aplica os efeitos em pixels RGBA sem pré-multiplicar, no processador (`scale`: pixels por
    /// ponto, para o desfoque). Serve a quem quer a imagem pronta, para gravar, e ao navegador sem
    /// filtros no canvas.
    pub fn apply_to_pixels(&self, pixels: &mut [u8], width: usize, height: usize, scale: f32) {
        if let Some(m) = self.color_matrix() {
            for px in pixels.chunks_exact_mut(4).filter(|p| p[3] > 0) {
                let c = [px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0];
                for i in 0..3 {
                    let v = m[i * 5] * c[0] + m[i * 5 + 1] * c[1] + m[i * 5 + 2] * c[2] + m[i * 5 + 4];
                    px[i] = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
        }
        let sigma = self.blur * scale;
        if sigma > 0.0 && width > 0 && height > 0 && pixels.len() >= width * height * 4 {
            blur(pixels, width, height, sigma);
        }
    }
}

/// O desfoque por três médias seguidas (quase uma gaussiana, em tempo que não depende do
/// tamanho dela), com as cores pré-multiplicadas; fora da imagem, transparente.
fn blur(pixels: &mut [u8], width: usize, height: usize, sigma: f32) {
    // As larguras das três médias que dão o desvio pedido.
    let ideal = (12.0 * sigma * sigma / 3.0 + 1.0).sqrt();
    let low = ((ideal.floor() as i32 - 1) | 1).max(1);
    let k = low as f32;
    let small = ((12.0 * sigma * sigma - 3.0 * k * k - 12.0 * k - 9.0) / (-4.0 * k - 4.0)).round();
    let radii = [0, 1, 2].map(|i| if (i as f32) < small { (low - 1) / 2 } else { (low + 1) / 2 } as usize);
    let mut from: Vec<[f32; 4]> = pixels[..width * height * 4]
        .chunks_exact(4)
        .map(|p| {
            let a = p[3] as f32 / 255.0;
            [p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a, p[3] as f32]
        })
        .collect();
    let mut to = vec![[0.0f32; 4]; width * height];
    for r in radii.into_iter().filter(|r| *r > 0) {
        average(&from, &mut to, (width, 1), (height, width), r);
        average(&to, &mut from, (height, width), (width, 1), r);
    }
    for (out, p) in pixels.chunks_exact_mut(4).zip(&from) {
        let a = (p[3] / 255.0).max(1.0e-6);
        for i in 0..3 {
            out[i] = (p[i] / a).clamp(0.0, 255.0).round() as u8;
        }
        out[3] = p[3].clamp(0.0, 255.0).round() as u8;
    }
}

/// A média móvel de raio `r` ao longo de `along` (quantos, passo), em cada uma das `lines`.
fn average(from: &[[f32; 4]], to: &mut [[f32; 4]], along: (usize, usize), lines: (usize, usize), r: usize) {
    let (n, step) = along;
    let size = (2 * r + 1) as f32;
    for line in 0..lines.0 {
        let start = line * lines.1;
        let at = |i: usize| from[start + i * step];
        let mut sum = [0.0f32; 4];
        for i in 0..r.min(n) {
            let p = at(i);
            (0..4).for_each(|c| sum[c] += p[c]);
        }
        for i in 0..n {
            if i + r < n {
                let p = at(i + r);
                (0..4).for_each(|c| sum[c] += p[c]);
            }
            if i > r {
                let p = at(i - r - 1);
                (0..4).for_each(|c| sum[c] -= p[c]);
            }
            to[start + i * step] = sum.map(|v| v / size);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn color(e: Effects, c: [u8; 3]) -> [u8; 3] {
        let mut px = [c[0], c[1], c[2], 255];
        e.apply_to_pixels(&mut px, 1, 1, 1.0);
        [px[0], px[1], px[2]]
    }

    #[test]
    fn each_effect_changes_the_color_like_the_css_filter() {
        let none = Effects::default();
        assert!(none.is_none() && none.color_matrix().is_none());
        assert_eq!(color(Effects { invert: 1.0, ..none }, [255, 0, 40]), [0, 255, 215]);
        assert_eq!(color(Effects { grayscale: 1.0, ..none }, [255, 0, 0]), [54, 54, 54]);
        assert_eq!(color(Effects { saturation: 0.0, ..none }, [255, 0, 0]), [54, 54, 54]);
        assert_eq!(color(Effects { sepia: 1.0, ..none }, [255, 0, 0]), [100, 89, 69]);
        assert_eq!(color(Effects { brightness: 0.5, ..none }, [200, 100, 0]), [100, 50, 0]);
        assert_eq!(color(Effects { contrast: 0.0, ..none }, [255, 0, 40]), [128, 128, 128]);
        assert_eq!(color(Effects { contrast: 2.0, ..none }, [200, 100, 0]), [255, 73, 0]);
        // Uma volta inteira devolve a mesma cor; meia volta, não.
        assert_eq!(color(Effects { hue: 360.0, ..none }, [200, 100, 0]), [200, 100, 0]);
        assert_ne!(color(Effects { hue: 180.0, ..none }, [200, 100, 0]), [200, 100, 0]);
        // Na ordem: o brilho antes, inverter depois.
        assert_eq!(color(Effects { brightness: 0.5, invert: 1.0, ..none }, [200, 100, 0]), [155, 205, 255]);
    }

    #[test]
    fn the_blur_spreads_and_keeps_the_color() {
        let (w, h) = (41usize, 41usize);
        let mut px = vec![0u8; w * h * 4];
        for y in 10..31 {
            for x in 10..31 {
                px[(y * w + x) * 4..][..4].copy_from_slice(&[200, 40, 0, 255]);
            }
        }
        Effects { blur: 3.0, ..Default::default() }.apply_to_pixels(&mut px, w, h, 1.0);
        let at = |x: usize, y: usize| <[u8; 4]>::try_from(&px[(y * w + x) * 4..][..4]).unwrap();
        assert!(at(20, 20)[3] > 250, "o meio continua cheio: {:?}", at(20, 20));
        let edge = at(10, 20);
        assert!((110..160).contains(&edge[3]), "a borda pela metade: {edge:?}");
        assert!(edge[0].abs_diff(200) <= 2 && edge[1].abs_diff(40) <= 2, "sem escurecer: {edge:?}");
        assert!(at(6, 20)[3] > 0 && at(0, 0)[3] == 0);
        assert_eq!(at(10, 20)[3], at(30, 20)[3], "igual dos dois lados");
        assert_eq!(at(10, 20)[3], at(20, 10)[3], "e nas duas direções");
    }
}
