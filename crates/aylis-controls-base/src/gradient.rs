//! O fundo com várias cores e o ruído do `Rectangle` (e do `Panel`): as manchas de cor que se
//! fundem (`gradient_points`) e o grão por cima (`noise`). As duas são imagens feitas uma vez e
//! guardadas, então saem iguais em todos os renderizadores e a pintura só as desenha.

use std::cell::RefCell;

use aylis_core::{Canvas, Color, Image, PointF, RectF};

/// O lado da imagem das manchas: elas são suaves, e esticada ela não perde nada.
const MESH: u32 = 96;
/// O lado do ladrilho do ruído, em pixels da tela.
const GRAIN: u32 = 256;
/// Quantos fundos de manchas ficam guardados.
const KEEP: usize = 32;

/// As cores de `#RRGGBB;#RRGGBB` (as que não se leem ficam de fora).
pub(crate) fn colors(text: &str) -> Vec<Color> {
    text.split([';', ',', ' ']).filter_map(|c| Color::from_hex(c.trim())).collect()
}

/// Os pontos de `x,y x,y` (de 0 a 1, do canto de cima à esquerda ao de baixo à direita).
pub(crate) fn points(text: &str) -> Vec<PointF> {
    text.split_whitespace()
        .filter_map(|p| {
            let (x, y) = p.split_once(',')?;
            let (x, y) = (x.trim().parse::<f32>().ok()?, y.trim().parse::<f32>().ok()?);
            (x.is_finite() && y.is_finite()).then_some(PointF::new(x, y))
        })
        .collect()
}

/// A imagem das manchas: em cada ponto, a média das cores pela distância até o lugar de cada uma.
/// Uma cor sem lugar fica de fora.
pub(crate) fn mesh(colors_text: &str, points_text: &str) -> Option<Image> {
    thread_local! {
        static MESHES: RefCell<Vec<(String, Image)>> = const { RefCell::new(Vec::new()) };
    }
    let key = format!("{colors_text}|{points_text}");
    if let Some(found) = MESHES.with(|m| m.borrow().iter().find(|(k, _)| *k == key).map(|(_, i)| i.clone())) {
        return Some(found);
    }
    let spots: Vec<(Color, PointF)> = colors(colors_text).into_iter().zip(points(points_text)).collect();
    if spots.is_empty() {
        return None;
    }
    let mut pixels = Vec::with_capacity((MESH * MESH * 4) as usize);
    for y in 0..MESH {
        for x in 0..MESH {
            let at = PointF::new((x as f32 + 0.5) / MESH as f32, (y as f32 + 0.5) / MESH as f32);
            let near = |p: PointF| (p.x - at.x).powi(2) + (p.y - at.y).powi(2);
            // Pela distância além da mais próxima: longe de todas, a mais perto ainda conta.
            let least = spots.iter().map(|(_, p)| near(*p)).fold(f32::MAX, f32::min);
            let mut sum = [0.0f32; 5];
            for (color, p) in &spots {
                let weight = (-(near(*p) - least) / (2.0 * 0.28 * 0.28)).exp();
                let a = color.a as f32 / 255.0 * weight;
                for (total, v) in sum.iter_mut().zip([color.r as f32 * a, color.g as f32 * a, color.b as f32 * a, a, weight]) {
                    *total += v;
                }
            }
            let a = sum[3].max(1.0e-6);
            pixels.extend([sum[0] / a, sum[1] / a, sum[2] / a, sum[3] / sum[4] * 255.0].map(|v| v.round().clamp(0.0, 255.0) as u8));
        }
    }
    let image = Image::rgba(MESH, MESH, pixels);
    MESHES.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() >= KEEP {
            m.remove(0);
        }
        m.push((key, image.clone()));
    });
    Some(image)
}

/// O ladrilho do ruído: cada pixel clareia ou escurece um tanto ao acaso (com `colored`, para uma
/// cor ao acaso). Sempre o mesmo, para a pintura por parte e as capturas não mudarem.
fn grain(colored: bool) -> Image {
    thread_local! {
        static GRAINS: RefCell<[Option<Image>; 2]> = const { RefCell::new([None, None]) };
    }
    GRAINS.with(|g| {
        g.borrow_mut()[colored as usize]
            .get_or_insert_with(|| {
                // xorshift: não precisa ser bom, só não repetir à vista.
                let mut seed = 0x2545_F491u32;
                let mut next = move || {
                    seed ^= seed << 13;
                    seed ^= seed >> 17;
                    seed ^= seed << 5;
                    (seed >> 8) as u8
                };
                let mut pixels = Vec::with_capacity((GRAIN * GRAIN * 4) as usize);
                for _ in 0..GRAIN * GRAIN {
                    if colored {
                        pixels.extend([next(), next(), next(), next()]);
                    } else {
                        let tone = if next() & 1 == 0 { 0 } else { 255 };
                        pixels.extend([tone, tone, tone, next()]);
                    }
                }
                Image::rgba(GRAIN, GRAIN, pixels)
            })
            .clone()
    })
}

/// O ruído sobre `rect`, um grão por pixel da tela; `amount` de 0 a 1.
pub(crate) fn paint_noise(canvas: &mut dyn Canvas, rect: RectF, amount: f32, colored: bool) {
    let scale = canvas.device_scale();
    if scale <= 0.0 || amount <= 0.0 {
        return;
    }
    let image = grain(colored);
    let side = GRAIN as f32 / scale;
    let (columns, rows) = ((rect.width / side).ceil() as u32, (rect.height / side).ceil() as u32);
    // Muito reduzido (a miniatura de um form enorme), o grão nem aparece.
    if columns.saturating_mul(rows) > 4096 {
        return;
    }
    let src = RectF::new(0.0, 0.0, GRAIN as f32, GRAIN as f32);
    for row in 0..rows {
        for column in 0..columns {
            let dest = RectF::new(rect.x + column as f32 * side, rect.y + row as f32 * side, side, side);
            canvas.draw_image(&image, src, dest, amount.min(1.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aylis_core::ImageSource;

    #[test]
    fn each_spot_has_its_color_and_they_melt_in_between() {
        assert_eq!(points("0,0 1,0.5 x 2").len(), 2);
        assert_eq!(colors("#FF0000; #00FF00;nada").len(), 2);
        let image = mesh("#FF0000;#0000FF", "0,0 1,1").unwrap();
        let ImageSource::Rgba { width, pixels, .. } = image.source() else { panic!("pixels") };
        let at = |x: u32, y: u32| &pixels[((y * width + x) * 4) as usize..][..4];
        assert!(at(0, 0)[0] > 250 && at(0, 0)[2] < 5, "{:?}", at(0, 0));
        assert!(at(95, 95)[2] > 250 && at(95, 95)[0] < 5, "{:?}", at(95, 95));
        assert!(at(48, 47)[0].abs_diff(at(48, 47)[2]) < 12, "no meio, as duas: {:?}", at(48, 47));
        assert!(mesh("#FF0000", "").is_none() && mesh("", "0,0").is_none());
    }
}
