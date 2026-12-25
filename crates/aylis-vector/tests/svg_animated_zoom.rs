//! Um `Svg` com o zoom animado não enche o cache de camadas: cada quadro tem a sua escala, e a
//! imagem dela não serve para o seguinte (o relato do Android, 24/12: 600 MB na placa com três
//! ondas de fundo). Parado, volta a ser guardado. Num processo à parte: conta o cache pelo nome.

use aylis_controls::Form;
use aylis_core::{Color, ComponentId, Ui, image_cache};
use aylis_vector::Svg;

const WAVE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 260"><path fill="#2060d0" d="M0 60 C 80 0 140 120 220 60 S 340 10 400 70 V260 H0 Z"/></svg>"##;

fn cached() -> usize {
    image_cache::stats().iter().filter(|s| s.name.contains("camadas")).map(|s| s.images).sum()
}

#[test]
fn an_animated_zoom_does_not_fill_the_layer_cache() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("frm", 400.0, 400.0));
    let mut wave = Svg::default();
    wave.set_svg(WAVE).unwrap();
    let svg = ui.add(wave, form);
    ui.control_mut(svg).unwrap().set_rect(0.0, 100.0, 400.0, 260.0);
    ui.layout();
    let renderer = aylis_skia::SkiaRenderer::new();
    let paint = |ui: &mut Ui, form: ComponentId| renderer.render_rgba(400, 400, 1.0, Color::WHITE, |c| ui.paint(form, c)).unwrap();
    paint(&mut ui, form);
    assert_eq!(cached(), 1, "parado: guardado");
    for step in 1..=60 {
        ui.set_prop(svg, "zoom_x", 1.0 + step as f64 * 0.01).unwrap();
        ui.set_prop(svg, "zoom_y", 1.0 + step as f64 * 0.007).unwrap();
        paint(&mut ui, form);
        assert_eq!(cached(), 1, "quadro {step} do zoom");
    }
    // Parou: a pintura direta, a que guarda e a que vem do cache são a mesma imagem.
    let direct = paint(&mut ui, form);
    assert_eq!(cached(), 2, "na segunda vez no mesmo zoom");
    assert!(paint(&mut ui, form) == direct);
    assert_eq!(cached(), 2);
}
