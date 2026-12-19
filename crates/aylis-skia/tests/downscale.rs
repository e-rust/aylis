//! A imagem bem reduzida: um xadrez de 1 px reduzido a 24 px vira um cinza liso, e não manchas
//! (o linear lia só 2 × 2 pixels do original por pixel da tela).


use aylis_core::canvas::Canvas;
use aylis_core::image::Image;
use aylis_core::{Color, RectF};
use aylis_skia::SkiaRenderer;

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
    let renderer = SkiaRenderer::new();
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
/// (`frame`) vão pelo linear, o filtro de antes dos mipmaps (item 155); sem a marca, pelos
/// mipmaps. A mesma cena nos dois, só o filtro muda.
fn thumbnails(frame: bool) -> Vec<Image> {
    (0..400).map(|_| if frame { checker(256).as_frame() } else { checker(256) }).collect()
}

/// O custo da redução forte, antes (linear) e depois (mipmaps), na mesma cena: 400 miniaturas de
/// 256 → 40 na CPU, o melhor de 8 pinturas depois de uma que monta o cache das imagens (e os
/// mipmaps). Na placa, o `skia_downscale_cost` do `aylis-platform-winit` (precisa do OpenGL).
/// `cargo test --release -p aylis-skia --test downscale -- --ignored --nocapture`.
#[test]
#[ignore]
fn cost_of_the_strong_reduction() {
    let renderer = SkiaRenderer::new();
    let run = |imgs: &[Image]| {
        let paint = || {
            renderer.render_rgba(800, 800, 1.0, Color::rgb(0, 0, 0), |c| {
                for (i, img) in imgs.iter().enumerate() {
                    let (x, y) = ((i % 20) as f32 * 40.0, (i / 20) as f32 * 40.0);
                    c.draw_image(img, RectF::new(0.0, 0.0, 256.0, 256.0), RectF::new(x, y, 40.0, 40.0), 1.0);
                }
            });
        };
        paint();
        let mut best = f64::MAX;
        for _ in 0..8 {
            let t = std::time::Instant::now();
            paint();
            best = best.min(t.elapsed().as_secs_f64() * 1000.0);
        }
        best
    };
    let (before, after) = (thumbnails(true), thumbnails(false));
    println!("Skia, 400 miniaturas de 256 → 40, na CPU: antes (linear) {:.2} ms, depois (mipmaps) {:.2} ms", run(&before), run(&after));
}

/// O quadro de um vídeo vai pelo linear: ele dura uma entrega, e a redução de alta qualidade
/// custava mais que a pintura (81 câmeras numa grade caíam de 17 para 10 quadros por segundo).
/// A imagem estática do mesmo tamanho continua lisa (o teste acima).
#[test]
fn a_video_frame_is_reduced_by_the_linear_filter() {
    let (lo, hi) = tones_of(24, 1.0, true);
    assert!(hi - lo > 24, "o quadro saiu pela redução cara: tons de {lo} a {hi}");
}
