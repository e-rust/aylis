//! A propriedade `image_quality` (19/12): `auto` (o padrão) reduz a imagem pela média da área,
//! lisa; `fast`, no form ou no próprio `Image`/`Avatar`, volta ao filtro linear, mais barato e
//! serrilhado na redução forte. Um xadrez de 1 px de 256 px mostrado em 24 px: liso, um cinza
//! de poucos tons; pelo linear, manchas claras e escuras. No Skia e, no Windows, no Direct2D.

use aylis_controls::{Avatar, ImageView};
use aylis_core::*;

const SIDE: u32 = 64;

fn checker(side: u32) -> Image {
    let mut px = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let v = if (x + y) % 2 == 0 { 0 } else { 255 };
            px.extend_from_slice(&[v, v, v, 255]);
        }
    }
    Image::rgba(side, side, px)
}

/// Pinta o form `SIDE` × `SIDE` e devolve os pixels `0x00RRGGBB`.
trait Painter {
    fn text(&self) -> Box<dyn TextService>;
    fn paint(&self, ui: &mut Ui, form: ComponentId) -> Vec<u32>;
}

impl Painter for aylis_skia::SkiaRenderer {
    fn text(&self) -> Box<dyn TextService> {
        Box::new(self.text_service())
    }
    fn paint(&self, ui: &mut Ui, form: ComponentId) -> Vec<u32> {
        let mut pixels = vec![0u32; (SIDE * SIDE) as usize];
        assert!(self.render_to_pixels(&mut pixels, SIDE, SIDE, 1.0, Color::WHITE, |c| ui.paint(form, c)));
        pixels
    }
}

#[cfg(windows)]
impl Painter for aylis_d2d::D2dRenderer {
    fn text(&self) -> Box<dyn TextService> {
        Box::new(self.text_service())
    }
    fn paint(&self, ui: &mut Ui, form: ComponentId) -> Vec<u32> {
        let mut pixels = vec![0u32; (SIDE * SIDE) as usize];
        assert!(self.render_area_to_pixels(&mut pixels, SIDE, SIDE, 1.0, Color::WHITE, None, |c| ui.paint(form, c)));
        pixels
    }
}

/// O menor e o maior tom (o verde) no quadrado de 12 px do centro do controle de 24 px.
fn tones(painter: &dyn Painter, class: &str, form_quality: &str, control_quality: &str) -> (u32, u32) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    ui.services_mut().text = Some(painter.text());
    let form = ui.create("Form", None).unwrap();
    ui.set_prop(form, "width", SIDE as f64).unwrap();
    ui.set_prop(form, "height", SIDE as f64).unwrap();
    ui.set_prop(form, "image_quality", form_quality).unwrap();
    ui.show(form).unwrap();
    let id = ui.create(class, Some(form)).unwrap();
    for (prop, value) in [("align", PropValue::from("none")), ("left", 20.0.into()), ("top", 20.0.into()), ("width", 24.0.into()), ("height", 24.0.into())] {
        ui.set_prop(id, prop, value).unwrap();
    }
    ui.set_prop(id, "image_quality", control_quality).unwrap();
    match class {
        "Image" => {
            ui.set_prop(id, "fit", "stretch").unwrap();
            ui.get_mut::<ImageView>(id).unwrap().set_picture(Some(checker(256)));
        }
        _ => ui.get_mut::<Avatar>(id).unwrap().set_picture(Some(checker(256))),
    }
    ui.layout();
    let px = painter.paint(&mut ui, form);
    let (mut lo, mut hi) = (255, 0);
    for y in 26..38 {
        for x in 26..38 {
            let g = (px[(y * SIDE + x) as usize] >> 8) & 0xFF;
            lo = lo.min(g);
            hi = hi.max(g);
        }
    }
    (lo, hi)
}

fn check(painter: &dyn Painter, name: &str) {
    for class in ["Image", "Avatar"] {
        let (lo, hi) = tones(painter, class, "auto", "auto");
        assert!(hi - lo <= 24, "{name}, {class} com auto: devia sair liso, tons de {lo} a {hi}");
        for (form, control) in [("fast", "auto"), ("auto", "fast")] {
            let (lo, hi) = tones(painter, class, form, control);
            assert!(hi - lo > 24, "{name}, {class} com o form {form} e o controle {control}: devia sair pelo linear, tons de {lo} a {hi}");
        }
    }
}

#[test]
fn fast_reduces_by_the_linear_filter_in_skia() {
    check(&aylis_skia::SkiaRenderer::new(), "Skia");
}

#[cfg(windows)]
#[test]
fn fast_reduces_by_the_linear_filter_in_direct2d() {
    check(&aylis_d2d::D2dRenderer::new().expect("Direct2D"), "Direct2D");
}

/// A troca do `Image` com `fast` vale só no desenho dele: o form continua `auto` depois.
#[test]
fn the_control_quality_does_not_leak_to_the_next_drawing() {
    let mut canvas = Probe(ImageQuality::Auto, Vec::new());
    let image = checker(4);
    canvas::draw_image_with(&mut canvas, ImageQuality::Fast, &image, RectF::new(0.0, 0.0, 4.0, 4.0), RectF::new(0.0, 0.0, 1.0, 1.0), 1.0);
    canvas.draw_image(&image, RectF::new(0.0, 0.0, 4.0, 4.0), RectF::new(0.0, 0.0, 1.0, 1.0), 1.0);
    assert_eq!(canvas.1, [ImageQuality::Fast, ImageQuality::Auto]);
}

/// Anota a qualidade de cada `draw_image`.
struct Probe(ImageQuality, Vec<ImageQuality>);

impl Canvas for Probe {
    fn save(&mut self) {}
    fn restore(&mut self) {}
    fn translate(&mut self, _: f32, _: f32) {}
    fn scale(&mut self, _: f32, _: f32) {}
    fn rotate(&mut self, _: f32) {}
    fn clip_rect(&mut self, _: RectF) {}
    fn save_layer(&mut self, _: f32) {}
    fn fill_rect(&mut self, _: RectF, _: f32, _: &Brush) {}
    fn stroke_rect(&mut self, _: RectF, _: f32, _: &Stroke) {}
    fn fill_ellipse(&mut self, _: RectF, _: &Brush) {}
    fn stroke_ellipse(&mut self, _: RectF, _: &Stroke) {}
    fn draw_line(&mut self, _: PointF, _: PointF, _: &Stroke) {}
    fn draw_text(&mut self, _: &str, _: RectF, _: &TextStyle) {}
    fn measure_text(&mut self, _: &str, _: &TextStyle) -> SizeF {
        SizeF::new(0.0, 0.0)
    }
    fn draw_image(&mut self, _: &Image, _: RectF, _: RectF, _: f32) {
        self.1.push(self.0);
    }
    fn set_image_quality(&mut self, quality: ImageQuality) {
        self.0 = quality;
    }
    fn image_quality(&self) -> ImageQuality {
        self.0
    }
}
