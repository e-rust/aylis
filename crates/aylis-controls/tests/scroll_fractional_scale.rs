//! A rolagem por cópia do `ScrollBox` com escala quebrada (22/11): com 2,625 pixels por ponto
//! (muitos Android), um passo de pontos inteiros não caía em pixels inteiros, a cópia era
//! descartada (`FrameDamage::snapped`) e cada passo repintava a caixa. Os filhos andam agora em
//! pixels inteiros do aparelho (`Ui::snap_scroll`), e a região copiada fica dentro da grade dos
//! pixels: o dano é só a faixa nova (e a beirada de menos de um pixel), e a imagem sai igual à
//! pintura inteira.

use aylis_core::*;

const SCALE: f32 = 2.625;
/// O form em pontos e a imagem em pixels do aparelho.
const FORM: (f32, f32) = (480.0, 720.0);
const W: u32 = 1260; // 480 × 2,625
const H: u32 = 1890; // 720 × 2,625
/// Quanto um pixel pode mudar sem contar como resto (como no `partial_paint`).
const TOLERANCE: u32 = 96;

/// Um `ScrollBox` transparente num ponto que não cai em pixel (41 × 2,625 = 107,625), com 40
/// linhas dentro, e o form na escala 2,625.
fn screen(renderer: &aylis_skia::SkiaRenderer) -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    ui.services_mut().text = Some(Box::new(renderer.text_service()));
    let form = ui.create("Form", None).unwrap();
    ui.set_prop(form, "width", f64::from(FORM.0)).unwrap();
    ui.set_prop(form, "height", f64::from(FORM.1)).unwrap();
    ui.show(form).unwrap();
    ui.set_form_scale(form, SCALE);
    let scroll = ui.create("ScrollBox", Some(form)).unwrap();
    for (prop, value) in [("align", PropValue::from("none")), ("left", 41.0.into()), ("top", 43.0.into()), ("width", 397.0.into()), ("height", 601.0.into())] {
        ui.set_prop(scroll, prop, value).unwrap();
    }
    for i in 0..40 {
        let class = if i % 3 == 0 { "Panel" } else { "Button" };
        let child = ui.create(class, Some(scroll)).unwrap();
        for (prop, value) in [("align", PropValue::from("top")), ("height", 44.0.into()), ("text", format!("Linha {i}").into()), ("margins", "8,6,8,6".into())] {
            let _ = ui.set_prop(child, prop, value);
        }
    }
    ui.set_time(1000.0);
    ui.layout();
    (ui, form, scroll)
}

fn differences(a: &[u32], b: &[u32]) -> (usize, Option<(u32, u32)>) {
    let channel = |p: u32, s: u32| (p >> s) & 0xFF;
    let mut first = None;
    let mut count = 0;
    for (i, (&x, &y)) in a.iter().zip(b).enumerate() {
        if [16, 8, 0].into_iter().any(|s| channel(x, s).abs_diff(channel(y, s)) > TOLERANCE) {
            count += 1;
            first.get_or_insert((i as u32 % W, i as u32 / W));
        }
    }
    (count, first)
}

#[test]
fn scrolling_with_a_fractional_scale_still_copies_the_pixels() {
    let renderer = aylis_skia::SkiaRenderer::new();
    let (mut ui, form, scroll) = screen(&renderer);
    let mut pixels = vec![0u32; (W * H) as usize];
    let full = |ui: &mut Ui, pixels: &mut Vec<u32>| {
        let _ = ui.take_frame(form);
        renderer.render_area_to_pixels(pixels, W, H, SCALE, Color::WHITE, None, |c| ui.paint_region(form, c, None));
    };
    full(&mut ui, &mut pixels);
    let at = PointF::new(240.0, 340.0);
    let box_area = 397.0 * 601.0;
    let mut copied = 0;
    for step in 0..8 {
        // Passos de pontos inteiros (37 × 2,625 = 97,125 pixels), para baixo e de volta.
        let delta = if step < 6 { -37.0 } else { 52.0 };
        ui.wheel(form, WheelEvent { position: at, delta: PointF::new(0.0, delta), ..Default::default() });
        // Os filhos ficam no pixel do aparelho (a rolagem guardada continua a pedida).
        let shown = ui.control(scroll).unwrap().laid_out_scroll().y * SCALE;
        assert!((shown - shown.round()).abs() < 0.01, "passo {step}: os filhos fora do pixel ({shown} pixels)");
        let frame = ui.take_frame(form).snapped(SCALE);
        let FrameDamage::Parts { moves, areas } = frame else { panic!("passo {step}: rolar não pode repintar a janela inteira") };
        copied += moves.len();
        let painted: f32 = areas.iter().map(|a| a.width * a.height).sum();
        assert!(painted < box_area * 0.4, "passo {step}: pintou demais ao rolar ({painted} de {box_area}): {areas:?}");
        let mut partial = pixels.clone();
        renderer.render_parts_to_pixels(&mut partial, W, H, SCALE, Color::WHITE, &moves, &areas, |c, a| ui.paint_regions(form, c, a));
        full(&mut ui, &mut pixels);
        let (count, first) = differences(&partial, &pixels);
        assert_eq!(count, 0, "passo {step}: a cópia deixou resto ({count} pixels), o primeiro em {first:?}");
    }
    assert!(copied >= 7, "as rolagens não viraram cópia ({copied})");
}

/// A rolagem guardada continua a pedida (o app lê o que pôs), só os filhos ficam no pixel.
#[test]
fn the_requested_scroll_is_kept() {
    let renderer = aylis_skia::SkiaRenderer::new();
    let (mut ui, form, scroll) = screen(&renderer);
    let _ = ui.take_frame(form);
    ui.wheel(form, WheelEvent { position: PointF::new(240.0, 340.0), delta: PointF::new(0.0, -37.0), ..Default::default() });
    let cb = ui.control(scroll).unwrap();
    assert_eq!(cb.scroll_offset().y, 37.0);
    assert!((cb.laid_out_scroll().y - 37.0).abs() < 1.0 / SCALE, "{}", cb.laid_out_scroll().y);
    // Num layout refeito, o mesmo lugar (o layout e a rolagem por cópia concordam).
    let before = ui.laid_out_bounds(ui.children(scroll)[0]).unwrap();
    ui.invalidate();
    ui.layout();
    let after = ui.laid_out_bounds(ui.children(scroll)[0]).unwrap();
    assert!((before.y - after.y).abs() < 0.001, "o layout pôs o filho em outro lugar: {before:?} → {after:?}");
}
