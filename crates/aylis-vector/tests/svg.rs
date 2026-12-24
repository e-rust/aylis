//! SVG de verdade (arquivo): lê e desenha; com `AYLIS_SHOTS`, grava o PNG para conferir.

use aylis_core::{Color, RectF};
use aylis_vector::SvgImage;

#[test]
fn a_sample_with_gradients_use_and_evenodd() {
    let text = include_str!("data/sample.svg");
    let svg = SvgImage::parse(text).unwrap();
    assert_eq!(svg.view_box(), RectF::new(0.0, 0.0, 240.0, 120.0));
    assert_eq!(svg.shape_count(), 7, "rect, circle, 2 use, path, polyline, ellipse (o texto fica de fora)");
    let Ok(dir) = std::env::var("AYLIS_SHOTS") else { return };
    let renderer = aylis_skia::SkiaRenderer::new();
    let png = renderer
        .render_png(720, 360, 1.0, Color::WHITE, |c| svg.render(c, RectF::new(0.0, 0.0, 720.0, 360.0), Color::rgb(0x21, 0x21, 0x21)))
        .unwrap();
    std::fs::write(std::path::Path::new(&dir).join("svg-amostra.png"), png).unwrap();
}

/// O `Svg` guarda o desenho pelo conteúdo: pelo endereço do SVG, um novo que caísse no lugar do
/// antigo mostrava o desenho dele (a régua que o app troca a cada arraste).
#[test]
fn a_new_svg_never_reuses_the_drawing_of_another() {
    let svg = |x: usize| format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect x="{x}" width="1" height="10"/></svg>"#);
    let uid = |x: usize| std::rc::Rc::new(SvgImage::parse(&svg(x)).unwrap()).uid();
    let all: std::collections::HashSet<u64> = (0..50).map(uid).collect();
    assert_eq!(all.len(), 50, "cada desenho tem a sua chave");
    assert_eq!(uid(3), uid(3), "o mesmo desenho aproveita a imagem guardada");
}
