//! O contexto OpenGL trocado com desenhos guardados no antigo (24/12): no Android, ir para
//! segundo plano solta a janela e o contexto, mas o `SkiaRenderer` continua, com as camadas do
//! `begin_cached`. Descartá-las depois, com o contexto novo ativo, apagava as texturas dele pelo
//! número, e a tela ficava preta.

use aylis_core::{Brush, Canvas, Color, RectF};
use aylis_skia::{SkiaCanvas, SkiaRenderer};

const SIDE: u32 = 256;
const LAYERS: u64 = 24;

fn cell(n: u64) -> RectF {
    RectF::new((n % 6) as f32 * 40.0, (n / 6) as f32 * 40.0, 36.0, 36.0)
}

/// `LAYERS` quadrados guardados, com as chaves a partir de `first`.
fn layers(canvas: &mut SkiaCanvas<'_>, first: u64, color: Color) {
    for n in 0..LAYERS {
        if !canvas.begin_cached(first + n, cell(n)) {
            canvas.fill_rect(cell(n), 0.0, &Brush::Solid(color));
            canvas.end_cached();
        }
    }
}

fn main() {
    let renderer = SkiaRenderer::new();
    let (old, new) = (renderer.clone(), renderer);
    let red = Color::rgb(220, 30, 30);
    let green = Color::rgb(20, 160, 60);
    let result = aylis_platform_winit::with_replaced_gl(
        move |gl| {
            gl.render(&old, SIDE, SIDE, 1.0, Color::WHITE, |c| layers(c, 1000, red));
        },
        move |gl| {
            // A tela nova, com as camadas dela e a imagem da janela guardada entre os quadros.
            gl.render(&new, SIDE, SIDE, 1.0, Color::WHITE, |c| layers(c, 2000, green));
            let before = gl.read_frame().expect("o quadro da janela nova");
            // As camadas da janela antiga saem agora (no app: passam do limite do cache).
            let corner = RectF::new(250.0, 250.0, 4.0, 4.0);
            gl.render_area(&new, SIDE, SIDE, 1.0, Color::WHITE, Some(corner), |c| {
                for n in 0..LAYERS {
                    c.forget_cached(1000 + n);
                }
            });
            // Um quadro parcial (o resto vem da imagem guardada) e um inteiro (das camadas).
            gl.render_area(&new, SIDE, SIDE, 1.0, Color::WHITE, Some(corner), |_| {});
            let partial = gl.read_frame().expect("o quadro parcial");
            gl.render(&new, SIDE, SIDE, 1.0, Color::WHITE, |c| layers(c, 2000, green));
            let whole = gl.read_frame().expect("o quadro inteiro");
            (before, partial, whole)
        },
    );
    let (before, partial, whole) = match result {
        Ok(r) => r,
        Err(e) => {
            // Sem OpenGL (uma sessão sem placa): nada a conferir.
            println!("gpu_context_replaced: pulou ({e})");
            return;
        }
    };
    let different = |a: &[u8]| a.chunks(4).zip(before.chunks(4)).filter(|(a, b)| a != b).count();
    let greens = before.chunks(4).filter(|p| p[1] > 120 && p[0] < 60).count();
    assert!(greens as u64 >= LAYERS * 36 * 35, "a janela nova desenhou as camadas dela: {greens}");
    assert_eq!((different(&partial), different(&whole)), (0, 0), "pixels trocados no quadro parcial e no inteiro, de {}", SIDE * SIDE);
    println!("gpu_context_replaced: ok");
}
