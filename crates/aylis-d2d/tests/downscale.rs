//! A imagem bem reduzida: um xadrez de 1 px reduzido a 24 px vira um cinza liso, e não manchas
//! (o linear lia só 2 × 2 pixels do original por pixel da tela).
#![cfg(windows)]

use aylis_core::canvas::Canvas;
use aylis_core::image::Image;
use aylis_core::{Color, RectF};
use aylis_d2d::D2dRenderer;

fn checker(side: u32) -> Image {
    let mut px = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let v = if (x + y) % 2 == 0 { 0 } else { 255 };
            px.extend_from_slice(&[v, v, v, 255]);
        }
    }
    Image::rgba(side, side, px)
}

/// O menor e o maior tom do miolo (sem a borda de 2 px) do desenho reduzido.
fn tones(side: u32, scale: f32) -> (u8, u8) {
    tones_of(side, scale, false)
}

/// Como [`tones`], com a imagem marcada como quadro de vídeo (`frame`) ou não.
fn tones_of(side: u32, scale: f32, frame: bool) -> (u8, u8) {
    let renderer = D2dRenderer::new().expect("Direct2D");
    let img = if frame { checker(256).as_frame() } else { checker(256) };
    let out = (side as f32 * scale).round() as u32;
    let px = renderer
        .render_rgba(out, out, scale, Color::rgb(128, 128, 128), |c| {
            c.draw_image(&img, RectF::new(0.0, 0.0, 256.0, 256.0), RectF::new(0.0, 0.0, side as f32, side as f32), 1.0);
        })
        .expect("pixels");
    let (mut lo, mut hi) = (255u8, 0u8);
    for y in 2..out - 2 {
        for x in 2..out - 2 {
            let v = px[((y * out + x) * 4) as usize];
            lo = lo.min(v);
            hi = hi.max(v);
        }
    }
    (lo, hi)
}

#[test]
fn a_strongly_reduced_image_averages_the_pixels() {
    for (side, scale) in [(24, 1.0), (40, 1.0), (40, 1.5)] {
        let (lo, hi) = tones(side, scale);
        assert!(hi - lo <= 24, "{side} px a {scale}x: tons de {lo} a {hi}");
    }
}

/// As 400 miniaturas de 256 → 40 da medição: as mesmas imagens marcadas como quadro de vídeo
/// (`frame`) vão pelo linear, o filtro de antes da redução de alta qualidade (item 155); sem a
/// marca, pelo cúbico de alta qualidade. A mesma cena nos dois, só o filtro muda.
fn thumbnails(frame: bool) -> Vec<Image> {
    (0..400).map(|_| if frame { checker(256).as_frame() } else { checker(256) }).collect()
}

/// Desenha as 400 miniaturas numa grade de 20 × 20 de 40 px.
fn draw_thumbnails(c: &mut aylis_d2d::D2dCanvas<'_>, imgs: &[Image]) {
    for (i, img) in imgs.iter().enumerate() {
        let (x, y) = ((i % 20) as f32 * 40.0, (i / 20) as f32 * 40.0);
        c.draw_image(img, RectF::new(0.0, 0.0, 256.0, 256.0), RectF::new(x, y, 40.0, 40.0), 1.0);
    }
}

/// O melhor de 8 pinturas (ms), depois de uma que aquece o cache dos bitmaps.
fn best_of(mut paint: impl FnMut()) -> f64 {
    paint();
    let mut best = f64::MAX;
    for _ in 0..8 {
        let t = std::time::Instant::now();
        paint();
        best = best.min(t.elapsed().as_secs_f64() * 1000.0);
    }
    best
}

/// O custo da redução forte, antes (linear) e depois (cúbico de alta qualidade), na mesma cena:
/// 400 miniaturas de 256 → 40, na placa e na CPU (o bitmap do WIC).
/// `cargo test --release -p aylis-d2d --test downscale -- --ignored --nocapture`.
#[test]
#[ignore]
fn cost_of_the_strong_reduction() {
    let renderer = D2dRenderer::new().expect("Direct2D");
    let (before, after) = (thumbnails(true), thumbnails(false));
    let gpu = |imgs: &[Image]| {
        best_of(|| {
            renderer.render_rgba_on_gpu(800, 800, 1.0, Color::rgb(0, 0, 0), |c| draw_thumbnails(c, imgs));
        })
    };
    let cpu = |imgs: &[Image]| {
        best_of(|| {
            renderer.render_rgba(800, 800, 1.0, Color::rgb(0, 0, 0), |c| draw_thumbnails(c, imgs));
        })
    };
    println!("Direct2D, 400 miniaturas de 256 → 40, na placa: antes (linear) {:.2} ms, depois (alta qualidade) {:.2} ms", gpu(&before), gpu(&after));
    println!("Direct2D, 400 miniaturas de 256 → 40, na CPU: antes (linear) {:.2} ms, depois (alta qualidade) {:.2} ms", cpu(&before), cpu(&after));
}

/// O quadro de um vídeo vai pelo linear: ele dura uma entrega, e a redução de alta qualidade
/// custava mais que a pintura (81 câmeras numa grade caíam de 17 para 10 quadros por segundo).
/// A imagem estática do mesmo tamanho continua lisa (o teste acima).
#[test]
fn a_video_frame_is_reduced_by_the_linear_filter() {
    let (lo, hi) = tones_of(24, 1.0, true);
    assert!(hi - lo > 24, "o quadro saiu pela redução cara: tons de {lo} a {hi}");
}
