//! O fim da rolagem só no eixo em que o contêiner rola (relatado pelo RTSPlayer em 15/11): na
//! grade de câmeras, que só rola na vertical, o arrasto de lado esticava o conteúdo na
//! horizontal. Como no Android, a lista vertical estica só em cima e embaixo.

use aylis_controls::*;
use aylis_core::*;

fn touch(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), kind: PointerKind::Touch, pointer_id: 7, ..Default::default() }
}

/// Arrasta de `from` a `to` em 4 passos devagar e diz se abriu um puxão (pede quadros com o
/// dedo parado); solta e deixa voltar.
fn pulls(ui: &mut Ui, form: ComponentId, from: (f32, f32), to: (f32, f32)) -> bool {
    ui.pointer_down(form, touch(from.0, from.1));
    for i in 1..=4 {
        let t = ui.time() + 0.1;
        ui.set_time(t);
        let k = i as f32 / 4.0;
        ui.pointer_move(form, touch(from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k));
    }
    let pulled = ui.is_animating();
    ui.pointer_up(form, touch(to.0, to.1));
    for _ in 0..200 {
        if !ui.is_animating() {
            break;
        }
        let t = ui.time() + 1.0 / 60.0;
        ui.set_time(t);
        ui.tick();
    }
    pulled
}

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    ui.set_overscroll_style(Overscroll::Stretch);
    ui.set_time(100.0);
    let form = ui.add_root(Form::new("frmCameras", 400.0, 600.0));
    ui.show(form).unwrap();
    (ui, form)
}

#[test]
fn a_vertical_grid_stretches_only_up_and_down() {
    let (mut ui, form) = setup();
    let grid = ui.create("VirtualList", Some(form)).unwrap();
    ui.set_prop(grid, "align", "client").unwrap();
    ui.set_prop(grid, "columns", 2i64).unwrap();
    ui.set_prop(grid, "item_height", 120.0).unwrap();
    ui.set_prop(grid, "item_count", 20i64).unwrap();
    ui.layout();
    assert!(!pulls(&mut ui, form, (300.0, 300.0), (100.0, 305.0)), "de lado não estica");
    assert!(!pulls(&mut ui, form, (100.0, 300.0), (300.0, 295.0)), "de lado não estica");
    assert!(pulls(&mut ui, form, (200.0, 100.0), (205.0, 300.0)), "para baixo, no topo, estica");
}

#[test]
fn a_horizontal_scroll_box_stretches_only_sideways() {
    let (mut ui, form) = setup();
    let scroll = ui.create("ScrollBox", Some(form)).unwrap();
    ui.set_prop(scroll, "align", "client").unwrap();
    ui.set_prop(scroll, "horizontal", true).unwrap();
    for i in 0..20 {
        let b = ui.create("Button", Some(scroll)).unwrap();
        ui.set_prop(b, "align", "left").unwrap();
        ui.set_prop(b, "width", 120.0).unwrap();
        ui.set_prop(b, "text", format!("Coluna {i}")).unwrap();
    }
    ui.layout();
    assert!(!pulls(&mut ui, form, (200.0, 100.0), (205.0, 300.0)), "na vertical não estica");
    assert!(pulls(&mut ui, form, (100.0, 300.0), (300.0, 305.0)), "para a direita, no começo, estica");
}

/// Puxar além do começo com a mola mostra o que está atrás da caixa; com a cor da ponta, a faixa
/// é dela (a do cabeçalho escuro, pedido em 25/12). A outra ponta tem a sua.
#[test]
fn the_bounce_shows_the_color_of_that_end() {
    let (mut ui, form) = setup();
    ui.set_overscroll_style(Overscroll::Bounce);
    let scroll = ui.create("ScrollBox", Some(form)).unwrap();
    ui.set_prop(scroll, "align", "client").unwrap();
    for i in 0..20 {
        let b = ui.create("Rectangle", Some(scroll)).unwrap();
        ui.set_prop(b, "align", "top").unwrap();
        ui.set_prop(b, "height", 80.0).unwrap();
        ui.set_prop(b, "top", 80.0 * i as f64).unwrap();
        ui.set_prop(b, "fill", "#3366ff").unwrap();
    }
    ui.layout();
    let renderer = aylis_skia::SkiaRenderer::new();
    // O pixel do meio da linha `y` com o dedo puxando de `from` a `to`.
    let pixel = |ui: &mut Ui, from: f32, to: f32, y: usize| {
        ui.pointer_down(form, touch(200.0, from));
        for i in 1..=4 {
            let t = ui.time() + 0.1;
            ui.set_time(t);
            ui.pointer_move(form, touch(200.0, from + (to - from) * i as f32 / 4.0));
        }
        let rgba = renderer.render_rgba(400, 600, 1.0, Color::WHITE, |c| ui.paint(form, c)).unwrap();
        ui.pointer_up(form, touch(200.0, to));
        for _ in 0..200 {
            let t = ui.time() + 1.0 / 60.0;
            ui.set_time(t);
            ui.tick();
        }
        let i = (y * 400 + 200) * 4;
        Color::rgb(rgba[i], rgba[i + 1], rgba[i + 2])
    };
    let (dark, green) = (Color::rgb(13, 22, 19), Color::rgb(20, 160, 60));
    let behind = pixel(&mut ui, 100.0, 300.0, 5);
    assert!(behind != dark && behind != Color::rgb(0x33, 0x66, 0xff), "sem a cor, o que está atrás: {behind:?}");
    ui.set_prop(scroll, "overscroll_start_color", dark).unwrap();
    ui.set_prop(scroll, "overscroll_end_color", green).unwrap();
    assert_eq!(pixel(&mut ui, 100.0, 300.0, 5), dark);
    ui.set_prop(scroll, "scroll_position", 5000.0).unwrap();
    ui.layout();
    assert_eq!(pixel(&mut ui, 400.0, 200.0, 595), green);
}
