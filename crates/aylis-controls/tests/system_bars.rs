//! O `SystemBars` (decidido em 14/11): o pedido das barras do sistema chega ao `Ui` depois de o
//! form carregar, com as cores, os ícones e o que aparece; onde a barra de status não tem cor
//! própria (o iOS), o núcleo pinta a faixa dela por cima do form principal.

use aylis_core::*;

fn setup() -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.create("Form", None).unwrap();
    ui.set_prop(form, "width", 360.0).unwrap();
    ui.set_prop(form, "height", 640.0).unwrap();
    ui.show(form).unwrap();
    let bars = ui.create("SystemBars", Some(form)).unwrap();
    (ui, form, bars)
}

#[test]
fn the_request_reaches_the_ui_after_the_form_loads() {
    let (mut ui, _, bars) = setup();
    assert!(ui.system_bars().is_none(), "sem propriedade mudada, nada pedido");
    ui.set_prop(bars, "status_bar_color", "#123456").unwrap();
    ui.set_prop(bars, "icons", "light").unwrap();
    ui.set_prop(bars, "navigation_bar_visible", false).unwrap();
    // Ainda não: vai inteiro, depois das propriedades.
    assert!(ui.system_bars().is_none());
    ui.advance(0.01);
    let style = ui.system_bars().cloned().expect("pedido");
    assert_eq!(style.status_color, Some(Color::rgba(0x12, 0x34, 0x56, 255)));
    assert_eq!(style.navigation_color, None, "a de navegação segue a de status");
    assert_eq!(style.icons, BarIcons::Light);
    assert!(style.status_visible && !style.navigation_visible);
    // Auto: os ícones pela claridade da barra.
    let auto = SystemBarsStyle { icons: BarIcons::Auto, ..style.clone() };
    assert!(!auto.dark_icons(Color::rgba(0x12, 0x34, 0x56, 255)) && auto.dark_icons(Color::rgba(250, 250, 250, 255)));
    let version = ui.system_bars_version();
    ui.set_prop(bars, "status_bar_visible", false).unwrap();
    ui.advance(0.01);
    assert!(ui.system_bars_version() > version && !ui.system_bars().unwrap().status_visible);
}

#[test]
fn the_status_strip_is_painted_only_where_the_platform_asks() {
    let (mut ui, form, bars) = setup();
    let renderer = aylis_skia::SkiaRenderer::new();
    ui.services_mut().text = Some(Box::new(renderer.text_service()));
    ui.set_prop(form, "fill", "#FFFFFF").unwrap();
    ui.set_prop(bars, "status_bar_color", "#FF0000").unwrap();
    ui.advance(0.01);
    ui.set_safe_area(form, Bounds::new(0.0, 40.0, 0.0, 0.0));
    ui.layout();
    let pixel = |ui: &mut Ui, x: usize, y: usize| {
        let mut pixels = vec![0u32; 360 * 640];
        renderer.render_area_to_pixels(&mut pixels, 360, 640, 1.0, Color::WHITE, None, |c| ui.paint_region(form, c, None));
        pixels[y * 360 + x] & 0x00FF_FFFF
    };
    assert_eq!(pixel(&mut ui, 180, 20), 0x00FF_FFFF, "sem a plataforma pedir, nada de faixa");
    ui.set_paints_status_strip(true);
    assert_eq!(pixel(&mut ui, 180, 20), 0x00FF_0000, "a faixa vermelha na área de cima");
    assert_eq!(pixel(&mut ui, 180, 60), 0x00FF_FFFF, "abaixo da área segura, o form");
}

/// No Android a cor das barras é do núcleo (a superfície do app cobre o fundo delas, e o 15+
/// ignora a cor): a faixa de status em cima e a de navegação onde o sistema diz (embaixo em pé,
/// de lado deitado), com a cor pedida; sem cor de navegação, a de status; cor sem alfa ou barra
/// escondida, nada.
#[test]
fn the_android_15_strips_follow_the_insets() {
    let (mut ui, form, bars) = setup();
    let renderer = aylis_skia::SkiaRenderer::new();
    ui.services_mut().text = Some(Box::new(renderer.text_service()));
    ui.set_prop(form, "fill", "#FFFFFF").unwrap();
    ui.set_prop(bars, "status_bar_color", "#FF0000").unwrap();
    ui.set_prop(bars, "navigation_bar_color", "#0000FF").unwrap();
    ui.advance(0.01);
    // Em pé: a barra de status de 32 e a de gestos de 24 (a área segura e a barra de navegação).
    ui.set_safe_area(form, Bounds::new(0.0, 32.0, 0.0, 24.0));
    ui.layout();
    let pixel = |ui: &mut Ui, x: usize, y: usize| {
        let mut pixels = vec![0u32; 360 * 640];
        renderer.render_area_to_pixels(&mut pixels, 360, 640, 1.0, Color::WHITE, None, |c| ui.paint_region(form, c, None));
        pixels[y * 360 + x] & 0x00FF_FFFF
    };
    assert_eq!(pixel(&mut ui, 180, 630), 0x00FF_FFFF, "sem a plataforma pedir, nada embaixo");
    ui.set_paints_status_strip(true);
    ui.set_navigation_strip(Some(Bounds::new(0.0, 0.0, 0.0, 24.0)));
    assert_eq!(pixel(&mut ui, 180, 16), 0x00FF_0000, "a de status em cima");
    assert_eq!(pixel(&mut ui, 180, 630), 0x0000_00FF, "a de navegação embaixo");
    assert_eq!(pixel(&mut ui, 180, 320), 0x00FF_FFFF, "no meio, o form");
    // Deitado com os três botões: a de navegação à direita, abaixo da de status.
    ui.set_safe_area(form, Bounds::new(0.0, 24.0, 48.0, 0.0));
    ui.set_navigation_strip(Some(Bounds::new(0.0, 0.0, 48.0, 0.0)));
    ui.layout();
    assert_eq!(pixel(&mut ui, 340, 320), 0x0000_00FF, "a de navegação à direita");
    assert_eq!(pixel(&mut ui, 340, 10), 0x00FF_0000, "o canto é da de status");
    assert_eq!(pixel(&mut ui, 180, 630), 0x00FF_FFFF, "embaixo, o form");
    assert_eq!(pixel(&mut ui, 10, 320), 0x00FF_FFFF, "à esquerda, o form");
    // Sem cor de navegação: a de status nas duas.
    ui.set_safe_area(form, Bounds::new(0.0, 32.0, 0.0, 24.0));
    ui.set_navigation_strip(Some(Bounds::new(0.0, 0.0, 0.0, 24.0)));
    ui.layout();
    ui.set_prop(bars, "navigation_bar_color", "").unwrap();
    ui.advance(0.01);
    assert_eq!(pixel(&mut ui, 180, 630), 0x00FF_0000, "a de status também embaixo");
    // Cor sem alfa: nada (o fundo do form, como sem pedido).
    ui.set_prop(bars, "status_bar_color", "#00FF0000").unwrap();
    ui.advance(0.01);
    assert_eq!(pixel(&mut ui, 180, 16), 0x00FF_FFFF, "transparente não pinta em cima");
    assert_eq!(pixel(&mut ui, 180, 630), 0x00FF_FFFF, "nem embaixo");
    // A de navegação escondida: o sistema zera a espessura, e o pedido também diz.
    ui.set_prop(bars, "status_bar_color", "#FF0000").unwrap();
    ui.set_prop(bars, "navigation_bar_color", "#0000FF").unwrap();
    ui.set_prop(bars, "navigation_bar_visible", false).unwrap();
    ui.advance(0.01);
    assert_eq!(pixel(&mut ui, 180, 630), 0x00FF_FFFF, "escondida, nada embaixo");
    assert_eq!(pixel(&mut ui, 180, 16), 0x00FF_0000, "a de status continua");
}

/// O aparelho simulado no desktop (`AYLIS_DEVICE`) pinta as faixas como o aparelho: o Android
/// as duas, o iPhone a de status e a área da barra de início (com a cor pedida) e a tela de computador nenhuma.
#[test]
fn the_simulated_device_paints_the_strips_of_its_system() {
    let pixel = devices::find("Pixel 9").unwrap();
    assert_eq!(pixel.bar_strips(false), (true, Some(Bounds::new(0.0, 0.0, 0.0, pixel.safe_area(false).bottom))));
    assert!(pixel.bar_strips(false).1.unwrap().bottom > 0.0);
    assert_eq!(devices::find("iPhone 16").unwrap().bar_strips(false), (true, None));
    assert_eq!(devices::find("Full HD (1920×1080)").unwrap().bar_strips(false), (false, None));
    let iphone = devices::find("iPhone 16").unwrap();
    assert_eq!((iphone.home_strip(false), iphone.home_strip(true), pixel.home_strip(false)), (34.0, 21.0, 0.0));
}

/// No iPhone, a área da barra de início só ganha cor com a de navegação pedida (relatado em
/// 23/12): a de status sozinha não a pinta. O teclado aberto não aumenta a faixa.
#[test]
fn the_iphone_home_strip_is_painted_only_with_the_navigation_color() {
    let (mut ui, form, bars) = setup();
    let renderer = aylis_skia::SkiaRenderer::new();
    ui.services_mut().text = Some(Box::new(renderer.text_service()));
    ui.set_prop(form, "fill", "#FFFFFF").unwrap();
    ui.set_prop(bars, "status_bar_color", "#FF0000").unwrap();
    ui.advance(0.01);
    ui.set_paints_status_strip(true);
    ui.set_home_strip(34.0);
    ui.set_safe_area(form, Bounds::new(0.0, 59.0, 0.0, 34.0));
    ui.layout();
    let pixel = |ui: &mut Ui, x: usize, y: usize| {
        let mut pixels = vec![0u32; 360 * 640];
        renderer.render_area_to_pixels(&mut pixels, 360, 640, 1.0, Color::WHITE, None, |c| ui.paint_region(form, c, None));
        pixels[y * 360 + x] & 0x00FF_FFFF
    };
    assert_eq!(pixel(&mut ui, 180, 630), 0x00FF_FFFF, "só a de status: embaixo, o form");
    ui.set_prop(bars, "navigation_bar_color", "#0000FF").unwrap();
    ui.advance(0.01);
    assert_eq!(pixel(&mut ui, 180, 630), 0x0000_00FF, "a cor pedida");
    assert_eq!(pixel(&mut ui, 180, 600), 0x00FF_FFFF, "acima dela, o form");
    // O teclado de 300 na área segura.
    ui.set_safe_area(form, Bounds::new(0.0, 59.0, 0.0, 300.0));
    ui.layout();
    assert_eq!(pixel(&mut ui, 180, 600), 0x00FF_FFFF, "o teclado não aumenta a faixa");
    assert_eq!(pixel(&mut ui, 180, 630), 0x0000_00FF);
}
