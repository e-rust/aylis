//! O desenho do app por cima da imagem, em pixels dela (`ImageView::set_overlay`), as contas de
//! um lado para o outro (`to_image`, `to_view`, `image_rect`) e o PNG comprimido.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use aylis_controls::{Form, ImageSpace, ImageView};
use aylis_core::{Brush, Color, ComponentId, EventArgs, Image, Modifiers, PointF, PropValue, RectF, Ui, WheelEvent};

const RED: [u8; 3] = [255, 0, 0];

/// Um form branco de 200 x 100 com uma imagem azul de `w` x `h` ocupando tudo.
fn scene(w: u32, h: u32, fit: &str) -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("f", 200.0, 100.0));
    let view = ui.add(ImageView::default(), form);
    ui.control_mut(view).unwrap().set_rect(0.0, 0.0, 200.0, 100.0);
    let blue: Vec<u8> = (0..w * h).flat_map(|_| [0, 0, 255, 255]).collect();
    ui.get_mut::<ImageView>(view).unwrap().set_picture(Some(Image::rgba(w, h, blue)));
    ui.set_prop(view, "fit", fit).unwrap();
    ui.layout();
    (ui, form, view)
}

fn paint(ui: &mut Ui, form: ComponentId) -> Vec<u8> {
    aylis_skia::SkiaRenderer::new().render_rgba(200, 100, 1.0, Color::WHITE, |c| ui.paint(form, c)).unwrap()
}

fn pixel(rgba: &[u8], x: usize, y: usize) -> [u8; 3] {
    let i = (y * 200 + x) * 4;
    [rgba[i], rgba[i + 1], rgba[i + 2]]
}

/// Pinta de vermelho o pixel (10..20, 5..10) da imagem.
fn mark(ui: &mut Ui, view: ComponentId) -> Rc<Cell<Option<ImageSpace>>> {
    let space: Rc<Cell<Option<ImageSpace>>> = Rc::default();
    let seen = space.clone();
    ImageView::set_overlay(ui, view, move |canvas, _, space| {
        seen.set(Some(*space));
        canvas.fill_rect(RectF::new(10.0, 5.0, 10.0, 5.0), 0.0, &Brush::Solid(Color::from_hex("#FF0000").unwrap()));
    });
    space
}

/// O centro da marca (o pixel 15 x 7,5 da imagem) está pintado onde o `to_view` diz.
fn check_mark(ui: &mut Ui, form: ComponentId, view: ComponentId, what: &str) -> PointF {
    let at = ImageView::to_view(ui, view, PointF::new(15.0, 7.5)).unwrap();
    let rgba = paint(ui, form);
    assert_eq!(pixel(&rgba, at.x as usize, at.y as usize), RED, "{what}: {at:?}");
    let back = ImageView::to_image(ui, view, at).unwrap();
    assert!((back.x - 15.0).abs() < 0.01 && (back.y - 7.5).abs() < 0.01, "{what}: {back:?}");
    at
}

#[test]
fn the_overlay_follows_every_fit() {
    // 40 x 40 em 200 x 100: `contain` x2,5 no meio; `cover` x5 cortando em cima e embaixo;
    // `stretch` x5 por x2,5; `center` x1 no meio; `original` x1 no canto.
    for (fit, rect) in [
        ("contain", RectF::new(50.0, 0.0, 100.0, 100.0)),
        ("cover", RectF::new(0.0, -50.0, 200.0, 200.0)),
        ("stretch", RectF::new(0.0, 0.0, 200.0, 100.0)),
        ("center", RectF::new(80.0, 30.0, 40.0, 40.0)),
        ("original", RectF::new(0.0, 0.0, 40.0, 40.0)),
    ] {
        let (mut ui, form, view) = scene(40, 40, fit);
        assert_eq!(ImageView::image_rect(&ui, view), Some(rect), "{fit}");
        let space = mark(&mut ui, view);
        if fit == "cover" {
            // A marca fica na parte cortada: não vaza para fora do controle.
            paint(&mut ui, form);
            assert_eq!(space.get().unwrap().visible, RectF::new(0.0, 10.0, 40.0, 20.0));
            continue;
        }
        check_mark(&mut ui, form, view, fit);
        let s = space.get().unwrap();
        assert_eq!((s.size.width, s.scale.x, s.scale.y), (40.0, rect.width / 40.0, rect.height / 40.0), "{fit}");
        assert_eq!(s.visible, RectF::new(0.0, 0.0, 40.0, 40.0), "{fit}");
        assert_eq!(s.points(2.0), 2.0 / s.scale.x.min(s.scale.y));
    }
}

#[test]
fn the_overlay_follows_the_zoom_and_the_pan() {
    let (mut ui, form, view) = scene(40, 40, "contain");
    ui.set_prop(view, "zoomable", true).unwrap();
    let space = mark(&mut ui, view);
    let changes = Rc::new(RefCell::new(0));
    let n = changes.clone();
    ui.on(view, "on_transform", move |_, _, args| {
        assert_eq!(*args, EventArgs::None);
        *n.borrow_mut() += 1;
    });
    let start = check_mark(&mut ui, form, view, "sem zoom");
    // Ctrl+roda no centro da marca: ela fica no lugar, maior.
    let zoom = WheelEvent { position: start, delta: PointF::new(0.0, 40.0), modifiers: Modifiers { ctrl: true, ..Default::default() }, ..Default::default() };
    for _ in 0..6 {
        ui.zoom_wheel(form, zoom);
    }
    let zoomed = check_mark(&mut ui, form, view, "ampliada");
    assert!((zoomed.x - start.x).abs() < 0.5 && (zoomed.y - start.y).abs() < 0.5, "{start:?} -> {zoomed:?}");
    assert_eq!(*changes.borrow(), 6);
    assert!((space.get().unwrap().scale.x - 2.5 * 1.1f32.powi(6)).abs() < 0.01);
    // O dedo arrasta: a marca anda junto.
    ui.wheel(form, WheelEvent { position: start, delta: PointF::new(-10.0, 0.0), touch: true, ..Default::default() });
    let moved = check_mark(&mut ui, form, view, "arrastada");
    assert!((moved.x - (zoomed.x - 10.0)).abs() < 0.01, "{zoomed:?} -> {moved:?}");
    assert_eq!(*changes.borrow(), 7);
    // Desligado o zoom, volta ao lugar de antes, com o aviso.
    ui.set_prop(view, "zoomable", false).unwrap();
    assert_eq!(check_mark(&mut ui, form, view, "de volta"), start);
    assert_eq!(*changes.borrow(), 8);
    ImageView::clear_overlay(&mut ui, view);
    assert_eq!(pixel(&paint(&mut ui, form), start.x as usize, start.y as usize), [0, 0, 255]);
}

#[test]
fn the_space_by_name_and_without_an_image() {
    let (mut ui, _, view) = scene(40, 40, "contain");
    let json = |v: PropValue| serde_json::from_str::<serde_json::Value>(v.to_str().unwrap()).unwrap();
    assert_eq!(json(ui.invoke(view, "image_rect", &[]).unwrap()), serde_json::json!({"x": 50.0, "y": 0.0, "width": 100.0, "height": 100.0}));
    assert_eq!(json(ui.invoke(view, "to_image", &[100.0.into(), 50.0.into()]).unwrap()), serde_json::json!({"x": 20.0, "y": 20.0}));
    assert_eq!(json(ui.invoke(view, "to_view", &[0.0.into(), 40.0.into()]).unwrap()), serde_json::json!({"x": 50.0, "y": 100.0}));
    assert!(ui.invoke(view, "to_view", &[0.0.into()]).is_err());
    // Um arquivo ainda não pintado: o tamanho vem do cabeçalho.
    let png = aylis_controls::png::encode_png(20, 10, &[9; 800]).unwrap();
    ImageView::set_image_bytes(&mut ui, view, png);
    assert_eq!(ImageView::image_rect(&ui, view), Some(RectF::new(0.0, 0.0, 200.0, 100.0)));
    ImageView::set_image_bytes(&mut ui, view, Vec::new());
    assert_eq!(ImageView::image_rect(&ui, view), None);
    assert_eq!(ui.invoke(view, "to_image", &[1.0.into(), 1.0.into()]), Ok(PropValue::from("")));
}

#[test]
fn the_png_is_compressed_and_reads_back_the_same() {
    // Uma "captura de tela": faixas de cor, com transparência.
    let (w, h) = (640u32, 360u32);
    let rgba: Vec<u8> = (0..w * h).flat_map(|i| [(i / w / 8) as u8, 40, 200, if i % w < 100 { 128 } else { 255 }]).collect();
    let png = aylis_controls::png::encode_png(w, h, &rgba).unwrap();
    let stored = aylis_core::image::encode_png(w, h, &rgba).unwrap();
    assert!(png.len() * 20 < stored.len(), "{} contra {} sem compressão", png.len(), stored.len());
    assert_eq!(image::load_from_memory(&png).unwrap().to_rgba8().into_raw(), rgba);
    assert!(aylis_controls::png::encode_png(w, h, &rgba[4..]).is_none(), "o tamanho não bate");
    assert!(aylis_controls::png::encode_png(0, 0, &[]).is_none());
    // De uma `Image`: a de pixels BGRA sai com as cores certas; o PNG volta como está.
    let bgra = aylis_controls::png::to_png(&Image::bgra(1, 1, vec![1, 2, 3, 255])).unwrap();
    assert_eq!(image::load_from_memory(&bgra).unwrap().to_rgba8().into_raw(), [3, 2, 1, 255]);
    assert_eq!(aylis_controls::png::to_png(&Image::encoded(png.clone())), Some(png));
    assert!(aylis_controls::png::to_png(&Image::encoded(vec![1, 2, 3])).is_none());
    // Pelo nome, no componente.
    let (mut ui, _, view) = scene(4, 4, "contain");
    let text = ui.invoke(view, "png", &[]).unwrap();
    let bytes = aylis_core::image::decode_base64(text.to_str().unwrap()).unwrap();
    assert_eq!(image::load_from_memory(&bytes).unwrap().to_rgba8().get_pixel(3, 3).0, [0, 0, 255, 255]);
}
