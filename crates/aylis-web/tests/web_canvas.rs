//! O Canvas 2D no navegador: o recorte, a máscara e o padrão do SVG, o espaço entre letras, a
//! medida com quebra e os emoji sem cor, com as mesmas contas dos testes do Direct2D e do Skia.
//!
//! Rodar: o `aylis-tool test-all` roda estes no Edge ou no Chrome instalado, sem janela
//! (`aylis_tools::browser_tests`, alvo `aylis-web/browser:web_canvas`). À mão, com o `aylis-tool`
//! como runner do cargo: `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER="aylis-tool browser-test"
//! cargo test -p aylis-web --target wasm32-unknown-unknown`; ou, para ver a página,
//! `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner NO_HEADLESS=1 cargo test
//! -p aylis-web --target wasm32-unknown-unknown` e abrir o endereço que ele mostra.
#![cfg(target_arch = "wasm32")]

use aylis_core::{Canvas, Color, RectF, TextAlign, TextStyle};
use aylis_web::Canvas2d;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

wasm_bindgen_test_configure!(run_in_browser);

static NOTO_EMOJI: &[u8] = include_bytes!("../../../resources/fonts/notoemoji/NotoEmoji[wght].ttf");

fn context(w: u32, h: u32) -> CanvasRenderingContext2d {
    let document = web_sys::window().unwrap().document().unwrap();
    let canvas: HtmlCanvasElement = document.create_element("canvas").unwrap().dyn_into().unwrap();
    canvas.set_width(w);
    canvas.set_height(h);
    let ctx: CanvasRenderingContext2d = canvas.get_context("2d").unwrap().unwrap().dyn_into().unwrap();
    ctx.set_fill_style_str("#fff");
    ctx.fill_rect(0.0, 0.0, w as f64, h as f64);
    ctx
}

fn pixels(ctx: &CanvasRenderingContext2d, w: u32, h: u32) -> Vec<u8> {
    ctx.get_image_data(0.0, 0.0, w as f64, h as f64).unwrap().data().0
}

fn draw(w: u32, h: u32, paint: impl FnOnce(&mut dyn Canvas)) -> Vec<u8> {
    let ctx = context(w, h);
    let mut canvas = Canvas2d::new(&ctx);
    paint(&mut canvas);
    drop(canvas);
    pixels(&ctx, w, h)
}

const EFFECTS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
  <defs>
    <clipPath id="c"><circle cx="25" cy="25" r="20"/></clipPath>
    <clipPath id="two"><rect x="55" y="5" width="15" height="40"/><rect x="80" y="5" width="15" height="40"/></clipPath>
    <mask id="k"><rect x="0" y="50" width="50" height="50" fill="white"/><circle cx="25" cy="75" r="10" fill="black"/></mask>
    <mask id="a" mask-type="alpha"><rect x="50" y="50" width="25" height="50" fill="#000"/></mask>
    <pattern id="p" width="10" height="10" patternUnits="userSpaceOnUse"><rect width="5" height="10" fill="#0000ff"/></pattern>
  </defs>
  <rect width="50" height="50" fill="#ff0000" clip-path="url(#c)"/>
  <rect x="50" width="50" height="50" fill="#00a000" clip-path="url(#two)"/>
  <rect y="50" width="50" height="50" fill="url(#p)" mask="url(#k)"/>
  <rect x="50" y="50" width="50" height="50" fill="#ff00ff" mask="url(#a)"/>
</svg>"##;

/// Os mesmos pontos do teste do Skia e do Direct2D (`aylis-vector`, `svg_effects`).
#[wasm_bindgen_test]
fn clip_mask_and_pattern_like_skia() {
    let svg = aylis_vector::SvgImage::parse(EFFECTS).unwrap();
    let px = draw(200, 200, |c| svg.render(c, RectF::new(0.0, 0.0, 200.0, 200.0), Color::BLACK));
    let at = |x: f32, y: f32| {
        let k = ((y * 2.0) as usize * 200 + (x * 2.0) as usize) * 4;
        [px[k], px[k + 1], px[k + 2]]
    };
    let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 12);
    let (white, red, green, blue, magenta) = ([255, 255, 255], [255, 0, 0], [0, 160, 0], [0, 0, 255], [255, 0, 255]);
    for ((x, y), color, what) in [
        ((25.0, 25.0), red, "dentro do círculo do recorte"),
        ((7.0, 7.0), white, "fora do círculo"),
        ((62.0, 25.0), green, "no primeiro retângulo do recorte"),
        ((75.0, 25.0), white, "entre os dois retângulos"),
        ((87.0, 25.0), green, "no segundo retângulo (a união)"),
        ((12.0, 57.0), blue, "listra do padrão"),
        ((17.0, 57.0), white, "entre as listras"),
        ((22.0, 75.0), white, "o furo preto da máscara de luminância"),
        ((60.0, 75.0), magenta, "máscara de alfa opaca"),
        ((90.0, 75.0), white, "fora da máscara de alfa"),
    ] {
        let got = at(x, y);
        assert!(near(got, color), "({x}, {y}) {what}: {got:?}, esperado {color:?}");
    }
    // A máscara cinza (`#808080`): metade.
    let gray = aylis_vector::SvgImage::parse(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><mask id="m"><rect width="10" height="10" fill="#808080"/></mask><rect width="10" height="10" fill="#000" mask="url(#m)"/></svg>"##,
    )
    .unwrap();
    let px = draw(20, 20, |c| gray.render(c, RectF::new(0.0, 0.0, 20.0, 20.0), Color::BLACK));
    assert!(px[440].abs_diff(127) <= 4, "máscara cinza = metade: {}", px[440]);
}

fn style(spacing: f32) -> TextStyle {
    let mut s = TextStyle::default();
    s.font.size = 20.0;
    s.letter_spacing = spacing;
    s.color = Color::BLACK;
    s
}

/// A primeira e a última coluna com tinta.
fn ink_columns(px: &[u8], w: usize) -> (usize, usize) {
    let dark = |x: usize| px.chunks(4).skip(x).step_by(w).any(|p| p[0] < 100);
    ((0..w).find(|&x| dark(x)).unwrap_or(0), (0..w).rev().find(|&x| dark(x)).unwrap_or(0))
}

/// O `letter_spacing`: `espaço × (letras - 1)` na medida e no desenho, também centrado.
#[wasm_bindgen_test]
fn letter_spacing_like_the_other_renderers() {
    let ctx = context(4, 4);
    let mut c = Canvas2d::new(&ctx);
    let (w0, w4) = (c.measure_text("HELLO", &style(0.0)).width, c.measure_text("HELLO", &style(4.0)).width);
    assert!((w4 - w0 - 16.0).abs() < 0.6, "{w0} → {w4}");
    drop(c);
    for align in [TextAlign::Leading, TextAlign::Center, TextAlign::Trailing] {
        let paint = |spacing: f32| {
            move |c: &mut dyn Canvas| {
                let mut s = style(spacing);
                s.h_align = align;
                c.draw_text("HELLO", RectF::new(10.0, 0.0, 220.0, 80.0), &s);
            }
        };
        let (a, b) = (ink_columns(&draw(240, 80, paint(0.0)), 240), ink_columns(&draw(240, 80, paint(6.0)), 240));
        let grown = (b.1 - b.0) as f32 - (a.1 - a.0) as f32;
        assert!((grown - 24.0).abs() <= 2.0, "{align:?}: {a:?} → {b:?}");
        match align {
            TextAlign::Leading => assert!(a.0.abs_diff(b.0) <= 1, "à esquerda, a primeira letra no lugar: {a:?} → {b:?}"),
            TextAlign::Center => assert!(((a.0 + a.1) as f32 / 2.0 - (b.0 + b.1) as f32 / 2.0).abs() <= 1.5, "no meio: {a:?} → {b:?}"),
            _ => assert!(a.1.abs_diff(b.1) <= 1, "à direita, a última letra no lugar: {a:?} → {b:?}"),
        }
    }
}

/// O `measure_text_wrapped` dá o tamanho que o `draw_text` com quebra ocupa.
#[wasm_bindgen_test]
fn measure_text_wrapped_is_the_size_draw_text_takes() {
    const LONG: &str = "Um texto comprido que quebra em várias linhas, medido antes de desenhar";
    for spacing in [0.0, 1.5] {
        let mut s = style(spacing);
        s.wrap = true;
        s.v_align = TextAlign::Leading;
        let (mut size, mut line) = (Default::default(), 0.0);
        let px = draw(240, 200, |c| {
            size = c.measure_text_wrapped(LONG, &s, 150.0);
            assert_eq!(c.measure_text_wrapped(LONG, &s, 150.0), size, "o guardado é o mesmo");
            line = c.measure_text("Ag", &s).height;
            c.draw_text(LONG, RectF::new(0.0, 0.0, 150.0, size.height), &s);
        });
        let lines = (size.height / line).round();
        assert!(lines >= 3.0, "{size:?} em linhas de {line}");
        let (_, right) = ink_columns(&px, 240);
        assert!(right as f32 <= size.width + 1.0, "a tinta vai até {right}, medido {}", size.width);
        let bottom = px.chunks(4 * 240).rposition(|row| row.chunks(4).any(|p| p[0] < 100)).unwrap_or(0) as f32;
        assert!(bottom < size.height && bottom > size.height - line, "a tinta acaba em {bottom}, medido {}", size.height);
    }
}

/// Pixels com cor de verdade.
fn colored(px: &[u8]) -> usize {
    px.chunks(4)
        .filter(|p| {
            let (r, g, b) = (p[0] as i32, p[1] as i32, p[2] as i32);
            (r - g).abs() + (g - b).abs() + (r - b).abs() > 60
        })
        .count()
}

/// `color_glyphs: false`: os emoji na cor do texto, pela Noto Emoji (registrada pelo app, só
/// nos trechos de emoji); com a cor (o padrão), coloridos.
#[wasm_bindgen_test]
async fn emoji_without_color() {
    assert!(aylis_core::fonts::register(NOTO_EMOJI.to_vec()).is_some());
    let mut mono = style(0.0);
    mono.font.size = 32.0;
    mono.color_glyphs = false;
    // A fonte entra no documento no primeiro desenho e carrega depois.
    let _ = draw(4, 4, |c| c.draw_text("\u{1F600}", RectF::new(0.0, 0.0, 4.0, 4.0), &mono));
    let fonts = js_sys::Reflect::get(&web_sys::window().unwrap().document().unwrap(), &"fonts".into()).unwrap();
    let ready: js_sys::Promise = js_sys::Reflect::get(&fonts, &"ready".into()).unwrap().dyn_into().unwrap();
    wasm_bindgen_futures::JsFuture::from(ready).await.unwrap();
    for text in ["\u{1F600}", "\u{2705} ok", "A \u{1F44D}\u{1F3FD} 1", "\u{2764}\u{FE0F}"] {
        let px = draw(240, 60, |c| c.draw_text(text, RectF::new(4.0, 0.0, 232.0, 60.0), &mono));
        assert_eq!(colored(&px), 0, "{text:?} sem cor");
        assert!(px.chunks(4).filter(|p| p[0] < 128).count() > 40, "{text:?} aparece");
    }
    let mut color = mono.clone();
    color.color_glyphs = true;
    let px = draw(240, 60, |c| c.draw_text("\u{1F600}", RectF::new(4.0, 0.0, 232.0, 60.0), &color));
    assert!(colored(&px) > 100, "o emoji colorido");
}

/// Item 23: o texto do `PaintCanvas` vira pixel também no navegador, pelo desenho fora da tela
/// do Canvas 2D (`WebOffscreen`: um `<canvas>` solto e o `getImageData`).
#[wasm_bindgen_test]
fn the_paint_canvas_text_turns_into_pixels() {
    use aylis_core::{PropValue, Ui};
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    ui.services_mut().text = Some(Box::new(aylis_web::WebTextService::new().unwrap()));
    ui.services_mut().offscreen = Some(Box::new(aylis_web::WebOffscreen));
    let f = ui.add_root(aylis_controls::Form::new("teste", 400.0, 300.0));
    let p = ui.create("PaintCanvas", Some(f)).unwrap();
    ui.invoke(p, "new", &[PropValue::Int(200), PropValue::Int(120)]).unwrap();
    ui.set_prop(p, "color", Color::rgb(0, 0, 255)).unwrap();
    let before = ui.invoke(p, "checksum", &[]).unwrap();
    assert_eq!(ui.invoke(p, "draw_text", &[PropValue::Int(10), PropValue::Int(10), PropValue::String("Câmera 3".into())]).unwrap(), PropValue::Bool(true));
    assert_ne!(ui.invoke(p, "checksum", &[]).unwrap(), before);
    let bitmap = ui.get::<aylis_controls::PaintCanvas>(p).unwrap().bitmap().clone();
    let blue = (8..40).flat_map(|y| (8..120).map(move |x| (x, y))).filter(|&(x, y)| bitmap.get(x, y).is_some_and(|c| c.b > 200 && c.r < 80)).count();
    assert!(blue > 20, "pixels do texto na imagem: {blue}");
    // O `render_png` também: um PNG de verdade.
    let png = aylis_core::platform::OffscreenService::render_png(&aylis_web::WebOffscreen, 10, 10, 1.0, Color::WHITE, &mut |_| {}).unwrap();
    assert_eq!(&png[1..4], b"PNG");
}

/// O RGB de `(x, y)` numa imagem RGBA de largura `w`.
fn rgb_at(px: &[u8], w: u32, x: u32, y: u32) -> [u8; 3] {
    let k = ((y * w + x) * 4) as usize;
    [px[k], px[k + 1], px[k + 2]]
}

fn near_rgb(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 12)
}

/// O `scale` de um painel girado (13/11): o núcleo faz `translate`, `rotate` e depois `scale`, e
/// o Canvas 2D compõe na mesma ordem do Skia e do Direct2D (cada uma vale no espaço da
/// anterior). Girado 90° e ampliado 2×, o retângulo 10 × 5 vira 10 × 20 à esquerda e abaixo do
/// centro; o `device_scale` é 2 (antes, `√|a·d|` dava 0 com o giro de 90°).
#[wasm_bindgen_test]
fn scale_after_rotation_like_skia_and_direct2d() {
    let red = Color::rgb(255, 0, 0);
    let mut scale = 0.0;
    let px = draw(100, 100, |c| {
        c.translate(50.0, 50.0);
        c.rotate(90.0);
        c.scale(2.0, 2.0);
        scale = c.device_scale();
        c.fill_rect(RectF::new(0.0, 0.0, 10.0, 5.0), 0.0, &aylis_core::Brush::Solid(red));
    });
    assert!((scale - 2.0).abs() < 1e-3, "device_scale girado: {scale}");
    for ((x, y), color, what) in [
        ((45, 60), [255, 0, 0], "dentro (x de 40 a 50, y de 50 a 70)"),
        ((45, 68), [255, 0, 0], "a ponta de baixo (o lado de 10 ampliado e girado)"),
        ((55, 60), [255, 255, 255], "à direita do centro: o giro é no sentido do relógio"),
        ((45, 45), [255, 255, 255], "acima do centro"),
        ((45, 75), [255, 255, 255], "abaixo dos 20 de altura"),
    ] {
        let got = rgb_at(&px, 100, x, y);
        assert!(near_rgb(got, color), "({x}, {y}) {what}: {got:?}");
    }
}

/// A sombra num controle girado e ampliado (o caminho do `shadowBlur`, que a sombra pronta em
/// nove pedaços não cobre): o deslocamento gira junto, como no Skia e no Direct2D. Antes, o
/// deslocamento ia pelo `a` e pelo `d` da matriz (zero a 90°) e a sombra ficava a 100 mil pixels.
#[wasm_bindgen_test]
fn the_shadow_of_a_rotated_and_scaled_control_follows_the_transform() {
    let px = draw(200, 200, |c| {
        c.translate(100.0, 100.0);
        c.rotate(90.0);
        c.scale(2.0, 2.0);
        c.draw_shadow(RectF::new(-5.0, -5.0, 10.0, 10.0), 0.0, &aylis_core::Shadow::new(Color::BLACK, 0.0, 0.0, 10.0));
    });
    // A forma ocupa 90..110 nos dois eixos; o deslocamento (0, 10), girado 90° e ampliado, é
    // (-20, 0) na tela.
    assert!(near_rgb(rgb_at(&px, 200, 80, 100), [0, 0, 0]), "a sombra à esquerda: {:?}", rgb_at(&px, 200, 80, 100));
    assert!(near_rgb(rgb_at(&px, 200, 100, 100), [255, 255, 255]), "a forma não é desenhada: {:?}", rgb_at(&px, 200, 100, 100));
    assert!(near_rgb(rgb_at(&px, 200, 100, 120), [255, 255, 255]), "nem a sombra sem o giro: {:?}", rgb_at(&px, 200, 100, 120));
}

/// Um `Ui` pintado no Canvas 2D por [`aylis_web::paint_areas`] (o caminho da janela): inteiro
/// ou só `area` por cima de `previous`.
fn paint_ui(ui: &mut aylis_core::Ui, form: aylis_core::ComponentId, w: u32, h: u32, over: Option<(&[u8], RectF)>) -> Vec<u8> {
    let ctx = context(w, h);
    match over {
        None => aylis_web::paint_areas(&ctx, 1.0, Color::WHITE, &[RectF::new(0.0, 0.0, w as f32, h as f32)], |c| ui.paint(form, c)),
        Some((previous, area)) => {
            let image = web_sys::ImageData::new_with_u8_clamped_array_and_sh(wasm_bindgen::Clamped(previous), w, h).unwrap();
            ctx.put_image_data(&image, 0.0, 0.0).unwrap();
            aylis_web::paint_areas(&ctx, 1.0, Color::WHITE, &[area], |c| ui.paint_region(form, c, Some(area)));
        }
    }
    pixels(&ctx, w, h)
}

/// Um form `w` × `h` com os serviços do navegador.
fn web_form(w: u32, h: u32) -> (aylis_core::Ui, aylis_core::ComponentId) {
    let mut ui = aylis_core::Ui::new();
    aylis_controls::register(&mut ui);
    ui.services_mut().text = Some(Box::new(aylis_web::WebTextService::new().unwrap()));
    ui.services_mut().offscreen = Some(Box::new(aylis_web::WebOffscreen));
    let form = ui.create("Form", None).unwrap();
    ui.set_prop(form, "width", w as f64).unwrap();
    ui.set_prop(form, "height", h as f64).unwrap();
    ui.show(form).unwrap();
    (ui, form)
}

/// Um `Panel` (o `Layout` não pinta o `fill`) com `scale` 2 pelo `Ui` inteiro (o layout, a pintura e a pintura por parte): o
/// filho em (10, 10) do espaço de dentro cai em (40, 40) na tela, com o dobro do tamanho, e a
/// pintura só da área do painel dá a mesma imagem que a inteira.
#[wasm_bindgen_test]
fn a_scaled_panel_paints_like_skia() {
    let (mut ui, form) = web_form(200, 160);
    let panel = ui.create("Panel", Some(form)).unwrap();
    let values: [(&str, aylis_core::PropValue); 7] =
        [("align", "none".into()), ("left", 20.0.into()), ("top", 20.0.into()), ("width", 100.0.into()), ("height", 60.0.into()), ("fill", "#FF0000".into()), ("scale", 2.0.into())];
    for (prop, value) in values {
        ui.set_prop(panel, prop, value).unwrap();
    }
    let child = ui.create("Panel", Some(panel)).unwrap();
    let values: [(&str, aylis_core::PropValue); 6] = [("align", "none".into()), ("left", 10.0.into()), ("top", 10.0.into()), ("width", 20.0.into()), ("height", 10.0.into()), ("fill", "#0000FF".into())];
    for (prop, value) in values {
        ui.set_prop(child, prop, value).unwrap();
    }
    ui.layout();
    let full = paint_ui(&mut ui, form, 200, 160, None);
    for ((x, y), color, what) in [
        ((60, 50), [0, 0, 255], "o filho: (10, 10)–(30, 20) de dentro, (40, 40)–(80, 60) na tela"),
        ((30, 30), [255, 0, 0], "o painel, fora do filho"),
        ((110, 70), [255, 0, 0], "o painel perto do canto de baixo (o espaço de dentro é 50 × 30)"),
        // O fundo do form (o do tema, não o branco da imagem): o mesmo do canto de baixo.
        ((130, 50), rgb_at(&full, 200, 190, 150), "fora do painel"),
    ] {
        let got = rgb_at(&full, 200, x, y);
        assert!(near_rgb(got, color), "({x}, {y}) {what}: {got:?}");
    }
    // A área do painel repintada sobre uma imagem em branco: igual à inteira dentro dela.
    let blank = vec![255u8; 200 * 160 * 4];
    let area = RectF::new(20.0, 20.0, 100.0, 60.0);
    let partial = paint_ui(&mut ui, form, 200, 160, Some((&blank, area)));
    for (x, y) in [(60, 50), (30, 30), (110, 70), (21, 21), (119, 79)] {
        assert_eq!(rgb_at(&partial, 200, x, y), rgb_at(&full, 200, x, y), "({x}, {y}) por parte");
    }
    // O filho muda de cor: o dano (o controle inteiro, com a escala do pai) repintado sobre o
    // quadro anterior dá a imagem inteira nova.
    let _ = ui.take_damage(form);
    ui.set_prop(child, "fill", "#00FF00").unwrap();
    let area = ui.take_damage(form).expect("o filho pede repintura");
    let partial = paint_ui(&mut ui, form, 200, 160, Some((&full, area)));
    let new_full = paint_ui(&mut ui, form, 200, 160, None);
    assert!(near_rgb(rgb_at(&new_full, 200, 60, 50), [0, 255, 0]), "o filho verde: {:?}", rgb_at(&new_full, 200, 60, 50));
    assert!(worst_tones(&partial, &new_full) <= 16, "o dano do filho de um painel com escala: {area:?}, {} tons", worst_tones(&partial, &new_full));
}

/// A maior diferença de canal entre duas imagens RGBA.
fn worst_tones(a: &[u8], b: &[u8]) -> u8 {
    a.chunks(4).zip(b.chunks(4)).map(|(p, q)| (0..3).map(|i| p[i].abs_diff(q[i])).max().unwrap_or(0)).max().unwrap_or(0)
}

/// A pintura por parte no navegador (12/11), o `a_circle_cut_by_the_area_edge_paints_like_the_full_frame`
/// do `partial_paint`: o polegar de um TrackBar cortado pela borda da área sai como na pintura
/// inteira, porque o `paint_areas` pinta num canvas à parte com margem. Também mostra (sem
/// cobrar) quanto o recorte direto, o caminho de antes, mudava a beirada neste navegador.
#[wasm_bindgen_test]
fn a_circle_cut_by_the_area_edge_paints_like_the_full_frame() {
    let (w, h) = (480, 600);
    let (mut ui, form) = web_form(w, h);
    let track = ui.create("TrackBar", Some(form)).unwrap();
    let values: [(&str, aylis_core::PropValue); 5] = [("align", "none".into()), ("left", 154.0.into()), ("top", 494.0.into()), ("width", 138.0.into()), ("height", 58.0.into())];
    for (prop, value) in values {
        ui.set_prop(track, prop, value).unwrap();
    }
    ui.set_time(1000.0);
    ui.layout();
    let full = paint_ui(&mut ui, form, w, h, None);
    let (mut worst, mut worst_direct) = (0, 0);
    for cut in 0..24 {
        for area in [RectF::new(0.0, 349.0, 154.0 + cut as f32, 209.25), RectF::new(100.0, 300.0, 300.0, 210.0 + cut as f32)] {
            worst = worst.max(worst_tones(&paint_ui(&mut ui, form, w, h, Some((&full, area))), &full));
            // O caminho de antes: o recorte direto no canvas da tela.
            let ctx = context(w, h);
            let image = web_sys::ImageData::new_with_u8_clamped_array_and_sh(wasm_bindgen::Clamped(&full), w, h).unwrap();
            ctx.put_image_data(&image, 0.0, 0.0).unwrap();
            let (l, t) = (area.x.floor() as f64, area.y.floor() as f64);
            let (r, b) = (area.right().ceil() as f64, area.bottom().ceil() as f64);
            ctx.save();
            ctx.begin_path();
            ctx.rect(l, t, r - l, b - t);
            ctx.clip();
            ctx.set_fill_style_str("#fff");
            ctx.fill_rect(l, t, r - l, b - t);
            ui.paint_region(form, &mut Canvas2d::new(&ctx), Some(area));
            ctx.restore();
            worst_direct = worst_direct.max(worst_tones(&pixels(&ctx, w, h), &full));
        }
    }
    console_log!("pintura por parte no Canvas 2D: {worst} tons com a margem, {worst_direct} com o recorte direto");
    assert!(worst <= 16, "a beirada do polegar mudou {worst} tons na pintura por parte");
}

/// O `painting_only_the_damaged_area_gives_the_same_image` do `partial_paint` no Canvas 2D: um
/// de cada classe numa grade, o mouse em cima, o foco e um deslocamento de ida e volta; a
/// pintura por parte (sobre o quadro anterior) é comparada com a inteira, com a mesma tolerância.
#[wasm_bindgen_test]
fn painting_only_the_damaged_area_gives_the_same_image_in_the_browser() {
    const TOLERANCE: u8 = 96;
    let (w, h) = (1280u32, 960u32);
    let cell = (150.0f32, 70.0f32);
    let (mut ui, form) = web_form(w, h);
    let classes: Vec<&'static str> = ui.registry().iter().map(|c| c.name).filter(|n| *n != "Form").collect();
    let mut controls = Vec::new();
    for class in classes {
        let Ok(id) = ui.create(class, Some(form)) else { continue };
        if ui.control(id).is_none() {
            continue;
        }
        let n = controls.len();
        let (col, row) = (n % 8, n / 8);
        if row >= 13 {
            ui.free(id);
            continue;
        }
        let _ = ui.set_prop(id, "align", "none");
        let _ = ui.set_prop(id, "left", 4.0 + col as f64 * cell.0 as f64);
        let _ = ui.set_prop(id, "top", 4.0 + row as f64 * cell.1 as f64);
        let _ = ui.set_prop(id, "width", (cell.0 - 12.0) as f64);
        let _ = ui.set_prop(id, "height", (cell.1 - 12.0) as f64);
        controls.push((class, id));
    }
    ui.set_time(1000.0);
    ui.layout();
    let mut previous = paint_ui(&mut ui, form, w, h, None);
    let _ = ui.take_damage(form);
    let (mut failures, mut compared) = (Vec::new(), 0);
    for &(class, id) in &controls {
        if !ui.contains(id) {
            continue;
        }
        let Some(r) = ui.absolute_rect(id) else { continue };
        let center = aylis_core::PointF::new(r.x + r.width / 2.0, r.y + r.height / 2.0);
        for step in ["hover", "focus", "slide", "back"] {
            match step {
                "hover" => ui.pointer_move(form, aylis_core::PointerEvent { position: center, ..Default::default() }),
                "focus" => {
                    ui.set_focus(id);
                }
                _ => {
                    let shift = if step == "slide" { aylis_core::PointF::new(15.0, 10.0) } else { aylis_core::PointF::ZERO };
                    ui.control_mut(id).unwrap().set_translate(shift);
                    ui.damage(id);
                }
            }
            let partial = ui.take_damage(form).map(|area| (paint_ui(&mut ui, form, w, h, Some((&previous, area))), area));
            let full = paint_ui(&mut ui, form, w, h, None);
            let _ = ui.take_damage(form);
            if let Some((partial, area)) = partial {
                compared += 1;
                // Quase sempre iguais: a comparação inteira antes da por tom, pixel a pixel.
                if partial == full {
                    previous = full;
                    continue;
                }
                let count = partial.chunks(4).zip(full.chunks(4)).filter(|(p, q)| (0..3).any(|i| p[i].abs_diff(q[i]) > TOLERANCE)).count();
                if count > 0 {
                    failures.push(format!("{class} ({step}): {count} pixels diferentes na área {area:?}, até {} tons", worst_tones(&partial, &full)));
                }
            }
            previous = full;
        }
    }
    console_log!("Canvas 2D: {compared} quadros por parte comparados, {} controles", controls.len());
    assert!(compared > controls.len() / 2, "poucos quadros por parte ({compared})");
    assert!(failures.is_empty(), "pintar por parte deixou resto no Canvas 2D:\n{}", failures.join("\n"));
}

/// A grade de 1000 células com textos diferentes (26/11), no Canvas 2D: 1000 rótulos girados
/// com quebra, cada um com o seu número (a marca d'água do `examples/MarcaDagua`, sem os
/// vídeos). Mostra o tempo por quadro com 256 e com 1000; a conta por célula não pode crescer
/// muito de uma para a outra (com as larguras guardadas recomeçando a cada quadro, crescia).
/// O "antes": `MAX_WIDTHS = 20_000` em `aylis-web/src/lib.rs`.
#[wasm_bindgen_test]
fn a_grid_of_a_thousand_different_texts() {
    let (w, h) = (1440u32, 748u32);
    let mut per_cell = Vec::new();
    for cells in [256usize, 1000] {
        let (mut ui, form) = web_form(w, h);
        watermark_grid(&mut ui, form, w as f32, h as f32, cells);
        ui.layout();
        let ctx = context(w, h);
        let mut frame = || {
            let t = js_sys::Date::now();
            aylis_web::paint_areas(&ctx, 1.0, Color::BLACK, &[RectF::new(0.0, 0.0, w as f32, h as f32)], |c| ui.paint(form, c));
            // O `getImageData` espera o navegador terminar o desenho.
            let _ = ctx.get_image_data(0.0, 0.0, 1.0, 1.0);
            js_sys::Date::now() - t
        };
        let first = frame();
        let best = (0..5).map(|_| frame()).fold(f64::MAX, f64::min);
        console_log!("Canvas 2D, {cells} células: o primeiro quadro {first:.0} ms, os seguintes {best:.0} ms (o melhor de 5)");
        per_cell.push(best / cells as f64);
    }
    assert!(per_cell[1] < per_cell[0] * 2.0 + 0.05, "o custo por célula cresceu de 256 para 1000: {per_cell:?} ms");
}

/// O texto da marca d'água: `text` repetido em linhas, deslocadas meia repetição uma sim, outra
/// não (o `watermark_text` do `examples/MarcaDagua`).
fn watermark_text(text: &str, lines: usize, per_line: usize) -> String {
    const GAP: &str = "      ";
    let line = vec![text; per_line].join(GAP);
    let half = " ".repeat(text.chars().count() / 2 + GAP.len() / 2);
    (0..lines).map(|i| if i % 2 == 0 { line.clone() } else { format!("{half}{line}") }).collect::<Vec<_>>().join("\n")
}

/// A grade do `examples/MarcaDagua` sem os vídeos: `cells` células pretas, cada uma com o rótulo
/// branco, girado, com quebra e o número da célula (as contas do `fit` de lá).
fn watermark_grid(ui: &mut aylis_core::Ui, form: aylis_core::ComponentId, w: f32, h: f32, cells: usize) {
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
        let values: [(&str, aylis_core::PropValue); 9] = [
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
        let values: [(&str, aylis_core::PropValue); 13] = [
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
}

/// Os efeitos (`effect_*`) no navegador: as cores são as da conta do núcleo (a do Skia e do Direct2D),
/// o desfoque passa da borda, e a pintura por parte dá o mesmo que a inteira.
#[wasm_bindgen_test]
fn the_effects_paint_like_the_other_renderers() {
    let (w, h) = (200, 140);
    let (mut ui, form) = web_form(w, h);
    let panel = ui.create("Rectangle", Some(form)).unwrap();
    let values: [(&str, aylis_core::PropValue); 7] =
        [("left", 50.0.into()), ("top", 30.0.into()), ("width", 100.0.into()), ("height", 80.0.into()), ("fill", "#C86428".into()), ("stroke_width", 0.0.into()), ("radius", 0.0.into())];
    for (prop, value) in values {
        ui.set_prop(panel, prop, value).unwrap();
    }
    let child = ui.create("Rectangle", Some(panel)).unwrap();
    for (prop, value) in [("left", 70.0), ("top", 30.0), ("width", 20.0), ("height", 20.0)] {
        ui.set_prop(child, prop, value).unwrap();
    }
    ui.layout();
    let plain = paint_ui(&mut ui, form, w, h, None);
    let cases: [&[(&str, f32)]; 6] = [
        &[("effect_invert", 1.0)],
        &[("effect_grayscale", 1.0)],
        &[("effect_sepia", 0.7)],
        &[("effect_brightness", 2.0), ("effect_contrast", 0.5)],
        &[("effect_saturation", 1.8), ("effect_hue", 90.0)],
        &[("effect_invert", 1.0), ("effect_blur", 2.0)],
    ];
    for case in cases {
        for (name, value) in case {
            ui.set_prop(panel, name, *value).unwrap();
        }
        let effects = *ui.control(panel).unwrap().effects().unwrap();
        let mut px = [200, 100, 40, 255];
        aylis_core::Effects { blur: 0.0, ..effects }.apply_to_pixels(&mut px, 1, 1, 1.0);
        let full = paint_ui(&mut ui, form, w, h, None);
        let got = rgb_at(&full, w, 80, 70);
        assert!((0..3).all(|i| got[i].abs_diff(px[i]) <= 3), "{case:?}: {got:?}, esperado {px:?}");
        assert_eq!(rgb_at(&full, w, 10, 10), rgb_at(&plain, w, 10, 10), "{case:?} mudou o que está fora");
        for (name, _) in case {
            let same = if matches!(*name, "effect_brightness" | "effect_contrast" | "effect_saturation") { 1.0 } else { 0.0 };
            ui.set_prop(panel, name, same).unwrap();
        }
        assert!(ui.control(panel).unwrap().effects().is_none(), "{case:?} volta ao começo");
    }
    ui.set_prop(panel, "effect_blur", 6.0).unwrap();
    let full = paint_ui(&mut ui, form, w, h, None);
    assert_ne!(rgb_at(&full, w, 44, 70), rgb_at(&plain, w, 44, 70), "o desfoque passa da borda");
    let _ = ui.take_damage(form);
    ui.set_prop(child, "fill", "#00FF00").unwrap();
    let area = ui.take_damage(form).expect("o filho pede repintura");
    let partial = paint_ui(&mut ui, form, w, h, Some((&full, area)));
    let new_full = paint_ui(&mut ui, form, w, h, None);
    assert_ne!(new_full, full, "o filho mudou");
    assert!(worst_tones(&partial, &new_full) <= 6, "por parte, {area:?}: {} tons", worst_tones(&partial, &new_full));
}
