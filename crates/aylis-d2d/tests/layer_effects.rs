//! Os efeitos de camada (`effect_*`) na placa de vídeo, o caminho da janela: muitas camadas do
//! mesmo tamanho seguidas, em vários quadros, cada uma com a cor dela. Os alvos fora da tela são
//! reaproveitados, e um devolvido cedo demais mostraria a cor da camada seguinte.
#![cfg(windows)]

use aylis_core::{Brush, Canvas, Color, Effects, RectF};

const CELL: f32 = 30.0;
const COLUMNS: usize = 12;
const ROWS: usize = 6;

fn color(i: usize, frame: usize) -> Color {
    Color::rgb((i * 53 + frame * 31) as u8, (i * 97) as u8, (255 - i * 3) as u8)
}

fn effects(i: usize) -> Effects {
    let none = Effects::default();
    match i % 4 {
        0 => Effects { invert: 1.0, ..none },
        1 => Effects { hue: 90.0, contrast: 0.8, ..none },
        2 => Effects { blur: 1.5, ..none },
        _ => Effects { sepia: 1.0, blur: 1.0, ..none },
    }
}

#[test]
fn many_layers_with_effects_keep_each_its_own_color_on_the_gpu() {
    let d2d = aylis_d2d::D2dRenderer::new().unwrap();
    let skia = aylis_skia::SkiaRenderer::new();
    let (w, h) = ((COLUMNS as f32 * CELL) as u32, (ROWS as f32 * CELL) as u32);
    for frame in 0..4 {
        fn paint(c: &mut dyn Canvas, frame: usize) {
            for i in 0..COLUMNS * ROWS {
                let cell = RectF::new((i % COLUMNS) as f32 * CELL, (i / COLUMNS) as f32 * CELL, CELL, CELL);
                c.save_layer_effects(&effects(i), cell);
                c.fill_rect(cell, 0.0, &Brush::Solid(color(i, frame)));
                c.restore();
            }
        }
        let Some(got) = d2d.render_rgba_on_gpu(w, h, 1.0, Color::WHITE, |c| paint(c, frame)) else {
            eprintln!("[aylis-skip] sem placa de vídeo: pulado");
            return;
        };
        let reference = skia.render_rgba(w, h, 1.0, Color::WHITE, |c| paint(c, frame)).unwrap();
        for i in 0..COLUMNS * ROWS {
            let (x, y) = ((i % COLUMNS * 30 + 15) as u32, (i / COLUMNS * 30 + 15) as u32);
            let at = ((y * w + x) * 4) as usize;
            let (a, b) = (&got[at..at + 3], &reference[at..at + 3]);
            assert!(a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= 4), "quadro {frame}, camada {i} ({:?}): {a:?} × Skia {b:?}", effects(i));
        }
    }
}
