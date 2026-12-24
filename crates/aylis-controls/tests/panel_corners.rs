//! O `Panel` arredondado: os filhos cortados pelos cantos (com `clip_children`) e as cores
//! próprias dele no estilo que o `on_paint` recebe.

use std::cell::Cell;
use std::rc::Rc;

use aylis_controls::{Form, Panel, Rectangle};
use aylis_core::platform::OffscreenService;
use aylis_core::*;

const W: u32 = 200;
const H: u32 = 100;

/// O desenho fora da tela do Skia (o mesmo que a plataforma põe).
struct SkiaOffscreen;

impl OffscreenService for SkiaOffscreen {
    fn render_png(&self, _: u32, _: u32, _: f32, _: Color, _: &mut dyn FnMut(&mut dyn Canvas)) -> Option<Vec<u8>> {
        None
    }

    fn render_rgba(&self, width: u32, height: u32, scale: f32, background: Color, paint: &mut dyn FnMut(&mut dyn Canvas)) -> Option<Vec<u8>> {
        aylis_skia::SkiaRenderer::new().render_rgba(width, height, scale, background, |c| paint(c))
    }
}

/// Um form verde com um painel que o cobre, e um retângulo vermelho cobrindo o painel.
fn scene(clip: bool, radius: Bounds) -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    ui.services_mut().offscreen = Some(Box::new(SkiaOffscreen));
    let form = ui.add_root(Form::new("cantos", W as f32, H as f32));
    ui.show(form).unwrap();
    ui.set_prop(form, "fill", Color::rgb(0, 255, 0)).unwrap();
    let panel = ui.add(Panel::new(W as f32, H as f32), form);
    ui.set_prop(panel, "clip_children", clip).unwrap();
    ui.set_prop(panel, "radius", radius).unwrap();
    ui.set_prop(panel, "stroke_width", 0.0f32).unwrap();
    let child = ui.add(Rectangle::new(W as f32, H as f32), panel);
    ui.set_prop(child, "fill", Color::rgb(255, 0, 0)).unwrap();
    ui.set_prop(child, "radius", 0.0f32).unwrap();
    ui.set_prop(child, "stroke_width", 0.0f32).unwrap();
    (ui, form, panel)
}

/// Se cada canto (na ordem do `radius`) mostra o filho.
fn corners_covered(clip: bool, radius: Bounds) -> [bool; 4] {
    let (mut ui, form, _) = scene(clip, radius);
    let (_, _, pixels) = ui.render_rgba(form, RectF::new(0.0, 0.0, W as f32, H as f32), 1.0).expect("a imagem");
    let red = |x: u32, y: u32| {
        let at = ((y * W + x) * 4) as usize;
        pixels[at] > 200 && pixels[at + 1] < 60
    };
    assert!(red(W / 2, H / 2), "o filho aparece no meio");
    [red(1, 1), red(W - 2, 1), red(W - 2, H - 2), red(1, H - 2)]
}

#[test]
fn children_follow_the_corners_only_with_clip_children() {
    let bottom = Bounds::new(0.0, 0.0, 28.0, 28.0);
    assert_eq!(corners_covered(true, bottom), [true, true, false, false], "só os cantos de baixo");
    assert_eq!(corners_covered(true, Bounds::all(28.0)), [false; 4], "os quatro");
    assert_eq!(corners_covered(true, Bounds::ZERO), [true; 4], "sem raio, o retângulo");
    assert_eq!(corners_covered(false, Bounds::all(28.0)), [true; 4], "sem clip_children, como sempre");
}

#[test]
fn on_paint_gets_the_own_colors_of_the_panel() {
    let (mut ui, form, panel) = scene(false, Bounds::ZERO);
    let (fill, stroke) = (Color::rgb(0xF2, 0xF5, 0xF3), Color::rgb(0x11, 0x22, 0x33));
    ui.set_prop(panel, "fill", fill).unwrap();
    ui.set_prop(panel, "stroke", stroke).unwrap();
    let seen = Rc::new(Cell::new(None));
    let out = seen.clone();
    ui.on_paint(panel, move |_, ctx, _| out.set(Some((ctx.style.fill, ctx.style.border_color))));
    ui.paint(form, &mut aylis_core::pages::RecordingCanvas::new(None));
    assert_eq!(seen.get(), Some((fill, stroke)));
}
