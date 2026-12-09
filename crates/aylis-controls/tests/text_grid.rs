//! A grade de 1000 células com textos diferentes (26/11): 1000 rótulos girados, com quebra, cada
//! um com o seu número (a marca d'água do `examples/MarcaDagua`, sem os vídeos), pintados
//! inteiros quadro a quadro. A quebra mede muitos trechos por rótulo (cada começo de linha até a
//! próxima palavra); com eles no cache dos parágrafos do Skia (8192), a grade passava do limite a
//! cada quadro, o cache se esvaziava e tudo era montado de novo: de 256 para 1000 células o tempo
//! crescia muito mais que 4×. No Direct2D, a mesma correção das larguras guardadas à parte (de 526
//! para 94 ms por quadro, no `MarcaDagua`).
//!
//! `cargo test --release -p aylis-controls --test text_grid -- --ignored --nocapture`; o "antes"
//! no Skia é o mesmo comando com `AYLIS_TEXT_WIDTH_CACHE=0` (a medida pelo cache dos parágrafos,
//! como era). A grade de 10 mil células (08/12) passa do limite do `WrapCache` do núcleo; o
//! "antes" dela é o mesmo comando com `AYLIS_WRAP_CACHE=single` (o cache de uma geração de 4096
//! que se esvaziava inteiro).

use aylis_core::*;
use std::time::Instant;

const W: u32 = 1440;
const H: u32 = 748;

/// O texto da marca d'água: `text` repetido em linhas, deslocadas meia repetição uma sim, outra
/// não (o `watermark_text` do `examples/MarcaDagua`).
fn watermark_text(text: &str, lines: usize, per_line: usize) -> String {
    const GAP: &str = "      ";
    let line = vec![text; per_line].join(GAP);
    let half = " ".repeat(text.chars().count() / 2 + GAP.len() / 2);
    (0..lines).map(|i| if i % 2 == 0 { line.clone() } else { format!("{half}{line}") }).collect::<Vec<_>>().join("\n")
}

/// O form com a grade: `cells` células pretas, cada uma com o rótulo branco, girado, com quebra e
/// o número da célula (as contas do `fit` do `MarcaDagua`).
fn grid(text: Box<dyn TextService>, cells: usize) -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    ui.services_mut().text = Some(text);
    let form = ui.create("Form", None).unwrap();
    ui.set_prop(form, "width", W as f64).unwrap();
    ui.set_prop(form, "height", H as f64).unwrap();
    ui.show(form).unwrap();
    let (w, h) = (W as f32, H as f32);
    let columns = (cells as f32).sqrt().ceil();
    let rows = (cells as f32 / columns).ceil();
    let (col, row) = ((w - 2.0 * (columns - 1.0)) / columns, (h - 2.0 * (rows - 1.0)) / rows);
    let slide = (col.min(row) * 0.3).min(60.0).round();
    let diagonal = ((col * col + row * row).sqrt() * 1.4 + 2.0 * slide).ceil();
    let font = (col.min(row) / 12.0).clamp(6.0, 24.0);
    let longest = "CÂMERA 1000".chars().count() + 6;
    let lines = (diagonal / (font * 3.0)).ceil() as usize + 1;
    let per_line = (diagonal / (font * 0.7 * longest as f32)).ceil() as usize + 1;
    for i in 0..cells {
        let (x, y) = ((i % columns as usize) as f32 * (col + 2.0), (i / columns as usize) as f32 * (row + 2.0));
        let cell = ui.create("Panel", Some(form)).unwrap();
        let values: [(&str, PropValue); 9] = [
            ("align", "none".into()),
            ("left", (x as f64).into()),
            ("top", (y as f64).into()),
            ("width", (col as f64).into()),
            ("height", (row as f64).into()),
            ("clip_children", true.into()),
            ("fill", "#000000".into()),
            ("stroke_width", 0.0.into()),
            ("radius", 0.0.into()),
        ];
        for (prop, value) in values {
            ui.set_prop(cell, prop, value).unwrap();
        }
        let label = ui.create("Label", Some(cell)).unwrap();
        let values: [(&str, PropValue); 13] = [
            ("align", "none".into()),
            ("left", (((col - diagonal) / 2.0) as f64).into()),
            ("top", (((row - diagonal) / 2.0) as f64).into()),
            ("width", (diagonal as f64).into()),
            ("height", (diagonal as f64).into()),
            ("h_align", "center".into()),
            ("wrap", true.into()),
            ("bold", true.into()),
            ("color", "#FFFFFF".into()),
            ("line_height", 3.0.into()),
            ("rotation", (-30.0).into()),
            ("font_size", (font as f64).into()),
            ("text", watermark_text(&format!("CÂMERA {:02}", i + 1), lines, per_line).into()),
        ];
        for (prop, value) in values {
            ui.set_prop(label, prop, value).unwrap();
        }
    }
    ui.layout();
    (ui, form)
}

/// O primeiro quadro e o melhor de 5 seguintes, em ms.
fn frames(mut frame: impl FnMut()) -> (f64, f64) {
    let t = Instant::now();
    frame();
    let first = t.elapsed().as_secs_f64() * 1000.0;
    let best = (0..5)
        .map(|_| {
            let t = Instant::now();
            frame();
            t.elapsed().as_secs_f64() * 1000.0
        })
        .fold(f64::MAX, f64::min);
    (first, best)
}

/// Mostra os tempos e cobra que o custo por célula não cresça muito de 256 para 1000 e para
/// 10 mil (o que cresce é o que passa do limite de algum cache: com 10 mil, o `WrapCache` do
/// núcleo, que até 08/12 se esvaziava ao chegar a 4096).
fn report(name: &str, results: &[(usize, f64, f64)]) {
    for (cells, first, best) in results {
        println!("{name}, {cells} células {W} × {H}: o primeiro quadro {first:.1} ms, os seguintes {best:.1} ms (o melhor de 5), {:.3} ms por célula", best / *cells as f64);
    }
    let per_cell: Vec<f64> = results.iter().map(|(cells, _, best)| best / *cells as f64).collect();
    for (i, (cells, ..)) in results.iter().enumerate().skip(1) {
        assert!(per_cell[i] < per_cell[0] * 2.0 + 0.02, "{name}: o custo por célula cresceu de 256 para {cells}: {per_cell:?} ms");
    }
}

#[test]
#[ignore]
fn a_grid_of_a_thousand_different_texts_in_skia() {
    let renderer = aylis_skia::SkiaRenderer::new();
    let mut results = Vec::new();
    for cells in [256, 1000, 10_000] {
        let (mut ui, form) = grid(Box::new(renderer.text_service()), cells);
        let mut pixels = vec![0u32; (W * H) as usize];
        let (first, best) = frames(|| {
            renderer.render_to_pixels(&mut pixels, W, H, 1.0, Color::BLACK, |c| ui.paint(form, c));
        });
        results.push((cells, first, best));
    }
    let cache = if std::env::var("AYLIS_TEXT_WIDTH_CACHE").is_ok_and(|v| v == "0") { " (sem o cache de medidas)" } else { "" };
    report(&format!("Skia{cache}"), &results);
}

#[cfg(windows)]
#[test]
#[ignore]
fn a_grid_of_a_thousand_different_texts_in_direct2d() {
    let renderer = aylis_d2d::D2dRenderer::new().expect("Direct2D");
    let mut results = Vec::new();
    for cells in [256, 1000, 10_000] {
        let (mut ui, form) = grid(Box::new(renderer.text_service()), cells);
        let (first, best) = frames(|| {
            let _ = renderer.render_rgba(W, H, 1.0, Color::BLACK, |c| ui.paint(form, c));
        });
        results.push((cells, first, best));
    }
    report("Direct2D (com a cópia da GPU para a CPU)", &results);
}
