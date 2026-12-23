//! Os efeitos (`effect_*`) sobre um controle com os filhos, e o fundo de várias cores com ruído:
//! iguais no Skia e no Direct2D, e a pintura por parte igual à inteira.

use aylis::headless::Headless;
use aylis::platform::Renderer;

/// Um painel com um filho que passa da borda dele, sobre um fundo claro.
const FORM: &str = r##"{"aylis": 1, "root": {"class": "Form", "name": "frmEfeitos", "width": 240, "height": 160, "fill": "#F0F0F0", "children": [
    {"class": "Layout", "name": "layFoto", "left": 60, "top": 40, "width": 100, "height": 80, EFFECTS "children": [
        {"class": "Rectangle", "name": "recFundo", "left": 0, "top": 0, "width": 100, "height": 80, "fill": "#C86428", "stroke_width": 0, "radius": 0},
        {"class": "Rectangle", "name": "recFilho", "left": 60, "top": 20, "width": 80, "height": 40, "fill": "#2040C080", "stroke_width": 0, "radius": 6}
    ]}
]}}"##;

fn open(renderer: Renderer, form: &str) -> Headless {
    let mut ui = aylis::core::Ui::new();
    aylis::register_all(&mut ui);
    let mut h = Headless::from_ui(ui, renderer);
    h.load_form(form).expect("o form carrega");
    h
}

fn render(renderer: Renderer, effects: &str) -> (Vec<u8>, u32) {
    let (pixels, w, _) = open(renderer, &FORM.replace("EFFECTS", effects)).render_rgba().expect("o renderizador fora da tela");
    (pixels, w)
}

fn at((pixels, w): &(Vec<u8>, u32), x: u32, y: u32) -> [u8; 3] {
    let i = ((y * w + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

fn near(a: [u8; 3], b: [u8; 3], slack: u8) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= slack)
}

/// Os efeitos de cor e o desfoque num renderizador; o `Layout` leva os filhos junto.
fn check(renderer: Renderer) {
    let plain = render(renderer, "");
    let (solid, over, outside) = ((80, 60), (180, 80), (20, 20));
    assert!(near(at(&plain, solid.0, solid.1), [200, 100, 40], 1));
    let expect = |json: &str, effects: aylis::core::Effects| {
        let got = render(renderer, json);
        let mut px = [200, 100, 40, 255];
        effects.apply_to_pixels(&mut px, 1, 1, 1.0);
        let color = at(&got, solid.0, solid.1);
        assert!(near(color, [px[0], px[1], px[2]], 2), "{renderer}: {json} deu {color:?}, esperado {px:?}");
        assert!(near(at(&got, outside.0, outside.1), at(&plain, outside.0, outside.1), 0), "{renderer}: {json} mudou o que está fora");
        got
    };
    let none = aylis::core::Effects::default();
    let inverted = expect(r#""effect_invert": 1,"#, aylis::core::Effects { invert: 1.0, ..none });
    // O filho que passa da borda, meio transparente, vai junto (invertido e depois misturado ao fundo).
    let child = at(&inverted, over.0, over.1);
    assert!(near(child, [231, 215, 151], 4), "{renderer}: o filho fora da borda {child:?}");
    expect(r#""effect_grayscale": 1,"#, aylis::core::Effects { grayscale: 1.0, ..none });
    expect(r#""effect_sepia": 0.7,"#, aylis::core::Effects { sepia: 0.7, ..none });
    expect(r#""effect_brightness": 1.2, "effect_contrast": 0.6,"#, aylis::core::Effects { brightness: 1.2, contrast: 0.6, ..none });
    expect(r#""effect_saturation": 1.8, "effect_hue": 90,"#, aylis::core::Effects { saturation: 1.8, hue: 90.0, ..none });
    // O desfoque: a borda pela metade, e o desenho passa dela.
    let blurred = render(renderer, r#""effect_blur": 5,"#);
    let edge = at(&blurred, 60, 80);
    assert!(near(edge, [220, 170, 140], 10), "{renderer}: a borda desfocada {edge:?}");
    assert_ne!(at(&blurred, 54, 80), at(&plain, 54, 80), "{renderer}: passa da borda");
}

#[test]
fn the_effects_change_the_control_with_its_children_in_skia() {
    check(Renderer::Cpu);
}

#[test]
#[cfg(all(windows, feature = "d2d"))]
fn the_effects_change_the_control_with_its_children_in_direct2d() {
    check(Renderer::D2d);
}

#[test]
#[cfg(all(windows, feature = "d2d"))]
fn skia_and_direct2d_agree_on_the_effects() {
    for effects in [r#""effect_invert": 1,"#, r#""effect_hue": 200, "effect_contrast": 1.5,"#, r#""effect_blur": 4,"#, r#""effect_blur": 12, "effect_sepia": 1, "opacity": 0.6,"#, r#""effect_blur": 6, "rotation": 20,"#, r#""effect_blur": 6, "left": -40,"#] {
        let form = effects.contains("left").then(|| FORM.replace("\"left\": 60, \"top\": 40,", "\"top\": 40,")).unwrap_or(FORM.to_string()).replace("EFFECTS", effects);
        let (skia, w, h) = open(Renderer::Cpu, &form).render_rgba().unwrap();
        let (d2d, ..) = open(Renderer::D2d, &form).render_rgba().unwrap();
        // Um giro suaviza a borda de um jeito em cada um: conta a média e os pontos bem fora.
        let far = skia.iter().zip(&d2d).filter(|(a, b)| a.abs_diff(**b) > 12).count();
        assert!(far * 200 < (w * h * 4) as usize, "{effects}: {far} valores diferentes de {}", w * h * 4);
    }
}

/// Um filho mudando dentro do desfocado, o próprio efeito mudando, e o vizinho por baixo da borda
/// espalhada: repintar só a parte dá o mesmo que a tela inteira.
#[test]
fn the_effects_pass_the_partial_paint_check() {
    for renderer in [Renderer::Cpu, #[cfg(all(windows, feature = "d2d"))] Renderer::D2d] {
        for effects in [r#""effect_blur": 8,"#, r#""effect_blur": 8, "effect_invert": 1, "scale": 1.2,"#, r#""effect_invert": 1,"#] {
            let mut h = open(renderer, &FORM.replace("EFFECTS", effects));
            h.check_partial_paint("recFilho", |ui, id| {
                let _ = ui.set_prop(id, "fill", "#00FF00");
            })
            .unwrap_or_else(|e| panic!("{renderer}, {effects}, o filho: {e}"));
            h.check_partial_paint("recFilho", |ui, id| {
                let _ = ui.set_prop(id, "left", 30.0);
            })
            .unwrap_or_else(|e| panic!("{renderer}, {effects}, o filho andando: {e}"));
            for (name, value) in [("effect_blur", 2.0), ("effect_blur", 14.0), ("effect_sepia", 1.0), ("effect_blur", 0.0)] {
                h.check_partial_paint("layFoto", |ui, id| {
                    let _ = ui.set_prop(id, name, value);
                })
                .unwrap_or_else(|e| panic!("{renderer}, {effects}, {name} = {value}: {e}"));
            }
        }
    }
}

/// O fundo de várias cores: as faixas, as manchas e o ruído, dentro dos cantos arredondados.
#[test]
fn the_many_colors_and_the_noise_fill_the_rectangle() {
    let form = |props: &str| {
        format!(r##"{{"aylis": 1, "root": {{"class": "Form", "name": "frmFundo", "width": 200, "height": 100, "fill": "#FFFFFF", "children": [
            {{"class": "Rectangle", "name": "recFundo", "left": 0, "top": 0, "width": 200, "height": 100, "stroke_width": 0, {props}}}]}}}}"##)
    };
    for renderer in [Renderer::Cpu, #[cfg(all(windows, feature = "d2d"))] Renderer::D2d] {
        let paint = |props: &str| {
            let (pixels, w, _) = open(renderer, &form(props)).render_rgba().unwrap();
            (pixels, w)
        };
        let bands = paint(r##""gradient_colors": "#FF0000;#00FF00;#0000FF", "gradient_angle": 90, "radius": 0"##);
        assert!(near(at(&bands, 1, 50), [255, 0, 0], 6) && near(at(&bands, 100, 50), [0, 255, 0], 6) && near(at(&bands, 198, 50), [0, 0, 255], 6), "{renderer}: faixas");
        let spots = paint(r##""gradient_colors": "#FF0000;#0000FF", "gradient_points": "0,0 1,1", "radius": 30"##);
        assert!(near(at(&spots, 0, 0), [255, 255, 255], 2), "{renderer}: o canto fica de fora");
        assert!(at(&spots, 20, 20)[0] > 220 && at(&spots, 180, 80)[2] > 220, "{renderer}: manchas");
        let noisy = paint(r##""gradient_colors": "#808080", "noise": 0.4, "radius": [0, 30, 0, 0]"##);
        let tones: std::collections::HashSet<_> = (0..90).map(|x| at(&noisy, x, 50)).collect();
        assert!(tones.len() > 30, "{renderer}: o grão varia ({} tons)", tones.len());
        let mean: u32 = (0..200).flat_map(|x| (40..90).map(move |y| (x, y))).map(|(x, y)| at(&noisy, x, y)[0] as u32).sum::<u32>() / (200 * 50);
        assert!(mean.abs_diff(128) <= 3, "{renderer}: sem mudar o tom médio ({mean})");
        assert!(near(at(&noisy, 199, 0), [255, 255, 255], 2), "{renderer}: o ruído fica dentro do contorno");
    }
}
