//! O custo da redução forte no Skia na placa (item 155), antes e depois, na mesma cena: 400
//! miniaturas de 256 → 40. As mesmas imagens marcadas como quadro de vídeo (`as_frame`) vão pelo
//! linear, o filtro de antes; sem a marca, pelos mipmaps. Só mede e escreve os tempos (a CPU e o
//! Direct2D estão nos `downscale.rs` do `aylis-skia` e do `aylis-d2d`).
//!
//! No OpenGL fora da tela (janela invisível): o winit precisa da thread principal, por isso sem
//! o harness de testes. Sem OpenGL, pula.
//!
//! ```text
//! cargo test --release -p aylis-platform-winit --features gpu --test skia_downscale_cost
//! ```

use aylis_core::{Canvas, Color, Image, RectF};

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

fn thumbnails(frame: bool) -> Vec<Image> {
    (0..400).map(|_| if frame { checker(256).as_frame() } else { checker(256) }).collect()
}

fn main() {
    let result = aylis_platform_winit::with_offscreen_gl(|gl| {
        let renderer = aylis_skia::SkiaRenderer::new();
        let mut run = |imgs: &[Image]| -> Result<f64, String> {
            let mut paint = || {
                gl.render_rgba(&renderer, 800, 800, 1.0, Color::BLACK, |c: &mut aylis_skia::SkiaCanvas<'_>| {
                    for (i, img) in imgs.iter().enumerate() {
                        let (x, y) = ((i % 20) as f32 * 40.0, (i / 20) as f32 * 40.0);
                        c.draw_image(img, RectF::new(0.0, 0.0, 256.0, 256.0), RectF::new(x, y, 40.0, 40.0), 1.0);
                    }
                })
                .map(|_| ())
                .ok_or_else(|| "a pintura na GPU falhou".to_string())
            };
            // A primeira sobe as texturas e monta os mipmaps (ficam no cache do Skia).
            paint()?;
            let mut best = f64::MAX;
            for _ in 0..8 {
                let t = std::time::Instant::now();
                paint()?;
                best = best.min(t.elapsed().as_secs_f64() * 1000.0);
            }
            Ok(best)
        };
        let (before, after) = (thumbnails(true), thumbnails(false));
        Ok::<_, String>((run(&before)?, run(&after)?))
    });
    match result {
        Ok(Ok((before, after))) => {
            println!("Skia, 400 miniaturas de 256 → 40, na placa: antes (linear) {before:.2} ms, depois (mipmaps) {after:.2} ms");
        }
        Ok(Err(e)) => panic!("{e}"),
        // Sem OpenGL (uma sessão sem placa): nada a medir.
        Err(e) => println!("skia_downscale_cost: pulou ({e})"),
    }
}
