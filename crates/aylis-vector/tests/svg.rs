//! SVG de verdade (arquivo): lê e desenha; com `AYLIS_SHOTS`, grava o PNG para conferir.

use aylis_core::{Color, RectF};
use aylis_vector::SvgImage;

#[test]
fn a_sample_with_gradients_use_and_evenodd() {
    let text = include_str!("data/sample.svg");
    let svg = SvgImage::parse(text).unwrap();
    assert_eq!(svg.view_box(), RectF::new(0.0, 0.0, 240.0, 120.0));
    assert_eq!(svg.shape_count(), 7, "rect, circle, 2 use, path, polyline, ellipse (o texto não é uma forma)");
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

/// Os textos desenhados: a letra, o retângulo e o estilo.
fn texts(svg: &str, width: f32, height: f32) -> Vec<(String, RectF, aylis_core::TextStyle)> {
    use aylis_core::pages::{Op, RecordingCanvas};
    let image = SvgImage::parse(svg).unwrap();
    let mut canvas = RecordingCanvas::new(None);
    image.render(&mut canvas, RectF::new(0.0, 0.0, width, height), Color::rgb(1, 2, 3));
    canvas.ops.into_iter().filter_map(|op| if let Op::Text { text, rect, style } = op { Some((text, rect, style)) } else { None }).collect()
}

#[test]
fn text_sits_on_the_baseline_and_follows_the_anchor() {
    // Desenhado no dobro do `viewBox`.
    let all = texts(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100" font-size="10">
            <text x="100" y="40" fill="#FF0000">
                Olá   mundo
            </text>
            <text x="100" y="40" text-anchor="middle" font-weight="bold">Olá mundo</text>
            <g fill="currentColor" transform="translate(0 10)"><text x="100" y="40" style="text-anchor:end;font-size:20px">Olá mundo</text></g>
            <text x="1" y="1" display="none">não</text><text fill="none">não</text><text> </text>
        </svg>"##,
        400.0,
        200.0,
    );
    assert_eq!(all.iter().map(|t| t.0.as_str()).collect::<Vec<_>>(), ["Olá mundo"; 3], "os espaços do arquivo viram um só");
    let (_, start, style) = &all[0];
    assert_eq!((style.font.size, style.color, start.x), (20.0, Color::rgb(255, 0, 0), 200.0));
    // A linha de base (80% da altura da linha) no `y`.
    assert!((start.y + start.height * 0.8 - 80.0).abs() < 0.01, "{start:?}");
    let width = start.width - 1.0;
    let (_, middle, bold) = &all[1];
    assert_eq!(bold.font.weight, aylis_core::FontWeight::Bold);
    assert_eq!(bold.color, Color::BLACK, "sem `fill`, preto");
    assert!((middle.x + (middle.width - 1.0) / 2.0 - 200.0).abs() < 0.01, "{middle:?}");
    let (_, end, style) = &all[2];
    assert_eq!((style.font.size, style.color), (40.0, Color::rgb(1, 2, 3)));
    assert!((end.right() - 1.0 - 200.0).abs() < 0.01 && end.width > width, "{end:?}");
    assert!((end.y + end.height * 0.8 - 100.0).abs() < 0.01, "o `transform` do grupo");
}

#[test]
fn tspans_continue_the_line_or_start_another() {
    let all = texts(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><text x="10" y="20" font-size="10">Total: <tspan font-weight="bold" fill="#00FF00">42</tspan><tspan x="10" dy="1.2em">embaixo</tspan></text></svg>"##,
        100.0,
        100.0,
    );
    assert_eq!(all.iter().map(|t| t.0.as_str()).collect::<Vec<_>>(), ["Total: ", "42", "embaixo"]);
    assert!((all[1].1.x - (all[0].1.right() - 1.0)).abs() < 0.01, "logo depois do trecho anterior");
    assert_eq!((all[1].1.y, all[1].2.color), (all[0].1.y, Color::rgb(0, 255, 0)));
    assert_eq!(all[2].1.x, 10.0);
    assert!((all[2].1.y - all[0].1.y - 12.0).abs() < 0.01, "uma linha e 0,2 abaixo");
}

/// No Skia: o texto girado 90 graus ocupa uma coluna, e o preto fica onde o SVG diz.
#[test]
fn rotated_text_is_drawn_down_the_page() {
    let draw = |transform: &str| {
        let svg = SvgImage::parse(&format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><text x="0" y="0" font-size="16" transform="{transform}">MMMM</text></svg>"##)).unwrap();
        let mut pixels = vec![0u32; 100 * 100];
        aylis_skia::SkiaRenderer::new().render_area_to_pixels(&mut pixels, 100, 100, 1.0, Color::WHITE, None, |c| svg.render(c, RectF::new(0.0, 0.0, 100.0, 100.0), Color::BLACK));
        let dark: Vec<(usize, usize)> = (0..pixels.len()).filter(|i| pixels[*i] & 0xFF < 128).map(|i| (i % 100, i / 100)).collect();
        assert!(!dark.is_empty());
        let (x, y) = (dark.iter().map(|p| p.0), dark.iter().map(|p| p.1));
        (x.clone().min().unwrap(), y.clone().min().unwrap(), x.max().unwrap(), y.max().unwrap())
    };
    let (left, top, right, bottom) = draw("translate(20 50)");
    assert!(left >= 19 && right - left > 30, "deitado: {left}..{right}");
    assert!(top > 34 && (48..=51).contains(&bottom), "as letras apoiadas no y = 50: {top}..{bottom}");
    let (left, top, right, bottom) = draw("translate(50 20) rotate(90)");
    assert!(top >= 19 && bottom - top > 30, "de pé: {top}..{bottom}");
    assert!((48..=52).contains(&left) && right < 66, "as letras à direita da linha de base: {left}..{right}");
}

/// Um SVG que não abre (o arquivo sumiu, não é SVG) dizia nada: agora avisa uma vez, com o motivo,
/// e `loaded` conta se há imagem.
#[test]
fn an_svg_that_does_not_open_says_why() {
    use aylis_core::{EventArgs, PropValue, Ui};
    let mut ui = Ui::new();
    aylis_vector::register(&mut ui);
    let f = ui.add_root(aylis_controls::Form::new("svg", 200.0, 200.0));
    let s = ui.create("Svg", Some(f)).unwrap();
    ui.control_mut(s).unwrap().set_rect(0.0, 0.0, 100.0, 100.0);
    let errors: std::rc::Rc<std::cell::RefCell<Vec<String>>> = Default::default();
    let seen = errors.clone();
    ui.on(s, "on_error", move |_, _, args| {
        if let EventArgs::Text(text) = args {
            seen.borrow_mut().push(text.clone());
        }
    });
    ui.put_resource("assets/quebrado.svg", b"<svg".to_vec());
    ui.put_resource("assets/bom.svg", br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10"/></svg>"#.to_vec());
    let paint = |ui: &mut Ui| {
        ui.update_layout();
        ui.paint(f, &mut aylis_core::pages::RecordingCanvas::new(None));
        ui.process_posted();
    };
    let loaded = |ui: &Ui| ui.get_prop(s, "loaded").unwrap() == PropValue::Bool(true);
    for (i, source) in ["assets/quebrado.svg", "assets/nao-existe.svg"].into_iter().enumerate() {
        ui.set_prop(s, "source", source).unwrap();
        paint(&mut ui);
        paint(&mut ui);
        assert_eq!(errors.borrow().len(), i + 1, "uma vez por arquivo: {:?}", errors.borrow());
        assert!(errors.borrow()[i].contains(source), "{:?}", errors.borrow());
        assert!(!loaded(&ui));
    }
    ui.set_prop(s, "source", "assets/bom.svg").unwrap();
    assert!(!loaded(&ui), "ainda não leu");
    paint(&mut ui);
    assert!(loaded(&ui));
    assert_eq!(errors.borrow().len(), 2);
    assert!(ui.set_prop(s, "loaded", true).is_err(), "só de leitura");
    // Pelo método, com a recusa na hora.
    assert!(ui.invoke(s, "set_svg", &["isto não é svg".into()]).is_err());
    ui.set_prop(s, "source", "").unwrap();
    assert!(ui.invoke(s, "set_svg", &[r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"/>"#.into()]).is_ok());
    assert!(loaded(&ui));
}
