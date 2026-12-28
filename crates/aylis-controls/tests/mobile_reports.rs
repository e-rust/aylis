//! O relatório de um app de celular (as issues 7 a 11 do GitHub, 15/12): a sombra do `flat`, a
//! `AppBar` e o vidro do iOS 26 e a faixa da barra de status.

use aylis_core::system_state::GlassEffect;
use aylis_core::*;

const W: usize = 320;
const H: usize = 240;

fn setup(theme: &str) -> (Ui, ComponentId, aylis_skia::SkiaRenderer) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let renderer = aylis_skia::SkiaRenderer::new();
    ui.services_mut().text = Some(Box::new(renderer.text_service()));
    ui.set_theme(themes::builtin(theme).unwrap().clone());
    let form = ui.create("Form", None).unwrap();
    for (name, value) in [("width", W as f64), ("height", H as f64)] {
        ui.set_prop(form, name, value).unwrap();
    }
    ui.set_prop(form, "fill", "#FFFFFF").unwrap();
    ui.show(form).unwrap();
    (ui, form, renderer)
}

fn add(ui: &mut Ui, form: ComponentId, class: &str, props: &[(&str, PropValue)]) -> ComponentId {
    let id = ui.create(class, Some(form)).unwrap();
    for (name, value) in props {
        ui.set_prop(id, name, value.clone()).unwrap();
    }
    id
}

fn text(v: &str) -> PropValue {
    PropValue::String(v.into())
}

fn paint(ui: &mut Ui, form: ComponentId, r: &aylis_skia::SkiaRenderer) -> Vec<u32> {
    ui.layout();
    let mut pixels = vec![0u32; W * H];
    r.render_area_to_pixels(&mut pixels, W as u32, H as u32, 1.0, Color::WHITE, None, |c| ui.paint_region(form, c, None));
    pixels.iter().map(|p| p & 0x00FF_FFFF).collect()
}

fn at(pixels: &[u32], x: usize, y: usize) -> u32 {
    pixels[y * W + x]
}

/// Issue 7: o `flat` não herda a sombra do `Panel` do tema, e o `none` da propriedade tira a de
/// qualquer estilo.
#[test]
fn the_flat_panel_and_the_none_shadow_have_no_shadow() {
    for theme in ["iOS 26 Light", "Material 2 Light"] {
        let Some(_) = themes::builtin(theme) else { continue };
        let shadowed = |style: &str, shadow: Option<&str>| {
            let (mut ui, form, r) = setup(theme);
            let panel = add(&mut ui, form, "Panel", &[("left", 60.0.into()), ("top", 60.0.into()), ("width", 120.0.into()), ("height", 60.0.into()), ("style", text(style))]);
            if let Some(s) = shadow {
                ui.set_prop(panel, "shadow", s).unwrap();
            }
            let pixels = paint(&mut ui, form, &r);
            // Logo abaixo do painel.
            (121..130).any(|y| at(&pixels, 120, y) != 0x00FF_FFFF)
        };
        assert!(shadowed("", None), "{theme}: o Panel do tema tem sombra");
        assert!(!shadowed("flat", None), "{theme}: o flat não tem");
        assert!(!shadowed("", Some("none")), "{theme}: o none tira a do tema");
        assert!(shadowed("flat", Some("0 4 8 #00000080")), "{theme}: a sombra própria continua valendo");
    }
    // O `none` volta igual, e vazio é a do tema.
    let (mut ui, form, _) = setup("iOS 26 Light");
    let panel = add(&mut ui, form, "Panel", &[("shadow", text("none"))]);
    assert_eq!(ui.get_prop(panel, "shadow").unwrap(), text("none"));
    ui.set_prop(panel, "shadow", "").unwrap();
    assert_eq!(ui.get_prop(panel, "shadow").unwrap(), PropValue::Null);
}

/// Issue 9: o `fill` da `AppBar` vale em todos os temas (no iOS 26 a barra era sempre
/// transparente, e o título da cor pedida sumia).
#[test]
fn the_app_bar_paints_the_fill_it_was_given_in_every_theme() {
    for theme in ["iOS 26 Light", "iOS 13 Light", "Material 3 Light", "Aylis Light"] {
        let (mut ui, form, r) = setup(theme);
        add(&mut ui, form, "AppBar", &[("fill", text("#102040")), ("text_color", text("#FFFFFF")), ("title", text("Gastos")), ("actions", text(""))]);
        let pixels = paint(&mut ui, form, &r);
        assert_eq!(at(&pixels, 250, 8), 0x0010_2040, "{theme}");
    }
}

/// Issue 8: o vidro sem o desfoque, pela escolha do app ou pela transparência do sistema.
#[test]
fn the_glass_stops_blurring_when_the_system_or_the_app_says_so() {
    let (mut ui, form, r) = setup("iOS 26 Light");
    // Listras finas atrás do vidro: desfocadas, viram um cinza; sem o desfoque, uma cor quase lisa.
    for i in 0..20 {
        add(&mut ui, form, "Rectangle", &[("left", 0.0.into()), ("top", (i as f64 * 12.0).into()), ("width", (W as f64).into()), ("height", 6.0.into()), ("fill", text("#000000")), ("stroke_width", 0.0.into())]);
    }
    add(&mut ui, form, "Panel", &[("left", 40.0.into()), ("top", 40.0.into()), ("width", 200.0.into()), ("height", 120.0.into()), ("style", text("glass"))]);
    let app = add(&mut ui, form, "ApplicationEvents", &[]);
    assert!(ui.glass_blurs());
    let blurred = at(&paint(&mut ui, form, &r), 140, 100);
    ui.set_system_transparency(false);
    assert!(!ui.glass_blurs(), "o sistema pediu menos transparência");
    let plain = at(&paint(&mut ui, form, &r), 140, 100);
    let light = |p: u32| p & 0xFF;
    assert!(light(plain) > light(blurred) + 20, "quase opaco: {blurred:06x} → {plain:06x}");
    ui.set_prop(app, "glass_effect", "blur").unwrap();
    assert!(ui.glass_blurs() && ui.glass_effect() == GlassEffect::Blur);
    assert_eq!(at(&paint(&mut ui, form, &r), 140, 100), blurred, "o app manda desfocar");
    ui.set_system_transparency(true);
    ui.set_prop(app, "glass_effect", "translucent").unwrap();
    assert_eq!(at(&paint(&mut ui, form, &r), 140, 100), plain);
}

/// Issues 10 e 11: a faixa da barra de status em todos os forms da pilha, com uma cor da paleta
/// que muda com o tema.
#[test]
fn the_status_strip_covers_every_stacked_form_and_follows_the_palette() {
    let (mut ui, form, r) = setup("iOS 26 Light");
    ui.set_palette([("brand_ink".to_string(), palette::PaletteColor::by_mode("#80A0C0", "#102040"))].into_iter().collect());
    ui.set_stacked_forms(true);
    ui.set_paints_status_strip(true);
    let bars = add(&mut ui, form, "SystemBars", &[("status_bar_color", text("brand_ink"))]);
    ui.advance(0.01);
    assert_eq!(ui.color_name(bars, "status_bar_color"), Some("brand_ink"));
    let detail = ui.create("Form", None).unwrap();
    for (name, value) in [("width", W as f64), ("height", H as f64)] {
        ui.set_prop(detail, name, value).unwrap();
    }
    ui.show(detail).unwrap();
    ui.advance(1.0);
    for f in [form, detail] {
        ui.set_safe_area(f, Bounds::new(0.0, 40.0, 0.0, 0.0));
        assert_eq!(at(&paint(&mut ui, f, &r), 160, 10), 0x0010_2040);
    }
    ui.set_theme(themes::builtin("iOS 26 Dark").unwrap().clone());
    ui.advance(0.01);
    assert_eq!(at(&paint(&mut ui, detail, &r), 160, 10), 0x0080_A0C0, "a cor escura da paleta");
    // Um diálogo que não chega à barra (sem área segura) fica sem faixa.
    ui.set_safe_area(detail, Bounds::ZERO);
    assert_ne!(at(&paint(&mut ui, detail, &r), 160, 10), 0x0080_A0C0);
}

/// Issue 15: no celular, a caixa de mensagem é um alerta no meio da tela, com o form de baixo à
/// vista; os botões cabem lado a lado ou vão um embaixo do outro.
#[test]
fn the_message_box_is_a_compact_alert_where_the_forms_fill_the_screen() {
    let (mut ui, form, r) = setup("iOS 26 Light");
    let open = |ui: &mut Ui, yes: &str, text: &str| aylis_controls::confirm_with(ui, "Excluir", text, &[yes, "Manter"], false, |_, _| {});
    let inner = |ui: &Ui, class: &str, root: ComponentId| {
        let mut found: Vec<RectF> = ui.components().filter(|&c| ui.class_name(c) == Some(class) && ui.root_of(c) == root).filter_map(|c| ui.absolute_rect(c)).collect();
        found.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap());
        found
    };
    // No desktop, e no navegador numa tela larga, continua uma janela do tamanho do texto.
    ui.set_stacked_forms(true);
    ui.set_floating_forms_from(Some(300.0));
    let dialog = open(&mut ui, "Excluir", "Excluir o cliente?");
    assert!(!ui.is_overlay_form(dialog) && ui.forms_under_the_top().is_empty());
    ui.close(dialog);
    ui.set_floating_forms_from(None);

    let dialog = open(&mut ui, "Excluir", "Excluir o cliente?");
    assert!(ui.is_overlay_form(dialog) && ui.is_modal(dialog));
    assert_eq!(ui.forms_under_the_top(), [form]);
    let pixels = paint(&mut ui, dialog, &r);
    let card = inner(&ui, "Panel", dialog)[0];
    assert!(card.width <= W as f32 - 40.0 && card.height < 180.0, "{card:?}");
    assert!((card.center().x - W as f32 / 2.0).abs() < 1.0 && (card.center().y - H as f32 / 2.0).abs() < 1.0, "{card:?}");
    assert_eq!(at(&pixels, 5, 5), 0x0099_9999, "o véu por cima do form de baixo (branco)");
    let buttons = inner(&ui, "Button", dialog);
    assert!(buttons.len() == 2 && buttons[0].y == buttons[1].y && buttons[1].x > buttons[0].right(), "{buttons:?}");
    assert!(buttons.iter().all(|b| b.x >= card.x && b.right() <= card.right() && b.bottom() <= card.bottom()), "{buttons:?} {card:?}");
    ui.close(dialog);
    ui.advance(0.1);
    assert_eq!(ui.open_forms(), [form]);

    let dialog = open(&mut ui, "Excluir o cliente e os pedidos dele", "Excluir?");
    ui.layout();
    let buttons = inner(&ui, "Button", dialog);
    assert!(buttons[1].y >= buttons[0].bottom() && buttons[0].width == buttons[1].width, "{buttons:?}");
}

/// O vidro segue os cantos do controle (28/12): só o raio do estilo valia, e as pontas do vidro
/// apareciam fora do painel arredondado.
#[test]
fn the_glass_follows_the_corners_of_the_control() {
    let corner = |props: &[(&str, PropValue)]| {
        let (mut ui, form, r) = setup("iOS 26 Light");
        // Listras atrás: o desfoque as apaga, então o que ainda tem listra está fora do vidro.
        for i in 0..40 {
            add(&mut ui, form, "Rectangle", &[("left", 0.0.into()), ("top", (i as f64 * 6.0).into()), ("width", (W as f64).into()), ("height", 3.0.into()), ("fill", text("#000000")), ("stroke_width", 0.0.into())]);
        }
        let bare = paint(&mut ui, form, &r);
        let panel = add(&mut ui, form, "Panel", &[("left", 40.0.into()), ("top", 40.0.into()), ("width", 200.0.into()), ("height", 120.0.into()), ("style", text("glass")), ("shadow", text("none"))]);
        for (name, value) in props {
            ui.set_prop(panel, name, value.clone()).unwrap();
        }
        let glass = paint(&mut ui, form, &r);
        // Quanto muda nos quadrados de 8 x 8 dos dois cantos de cima.
        let changed = |x0: usize| (0..64).filter(|i| at(&bare, x0 + i % 8, 40 + i / 8) != at(&glass, x0 + i % 8, 40 + i / 8)).count();
        (changed(40), changed(232))
    };
    let (left, right) = corner(&[("radius", 60.0.into())]);
    assert!(left <= 2 && right <= 2, "raio 60: nada nos cantos ({left}, {right})");
    let (left, right) = corner(&[("radius", 0.0.into())]);
    assert!(left > 40 && right > 40, "raio 0: o vidro vai até o canto ({left}, {right})");
    let (left, right) = corner(&[("radius", PropValue::Bounds(Bounds::new(60.0, 0.0, 0.0, 0.0)))]);
    assert!(left <= 2 && right > 40, "um raio por canto ({left}, {right})");
}
