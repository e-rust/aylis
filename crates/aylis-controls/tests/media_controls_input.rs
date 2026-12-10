//! Os controles de mídia da base pelo teclado, pelo mouse e pelos dados com nome (JSON e
//! protocolo): CropBox, SeekBar, Waveform, RecordButton, MediaCard, ScreenLayout e FrameView.
//! Os casos da auditoria do lote mídia (10/12).

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

struct NullCanvas;

impl Canvas for NullCanvas {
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
    fn measure_text(&mut self, text: &str, style: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * style.font.size * 0.55, style.font.size * 1.3)
    }
}

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let f = ui.add_root(Form::new("mídia", 800.0, 600.0));
    (ui, f)
}

fn place(ui: &mut Ui, f: ComponentId, id: ComponentId, x: f32, y: f32, w: f32, h: f32) {
    ui.control_mut(id).unwrap().set_rect(x, y, w, h);
    ui.layout();
    ui.paint(f, &mut NullCanvas);
}

fn at(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), click_count: 1, ..Default::default() }
}

fn key(ui: &mut Ui, f: ComponentId, key: Key) {
    ui.key_down(f, KeyEvent { key, ..Default::default() });
}

fn key_with(ui: &mut Ui, f: ComponentId, key: Key, modifiers: Modifiers) {
    ui.key_down(f, KeyEvent { key, modifiers, ..Default::default() });
}

fn events(ui: &mut Ui, id: ComponentId, event: &str) -> Rc<RefCell<Vec<String>>> {
    let log = Rc::new(RefCell::new(Vec::new()));
    let l = log.clone();
    ui.on(id, event, move |_, _, args| {
        l.borrow_mut().push(format!("{args:?}"));
    });
    log
}

fn float(ui: &Ui, id: ComponentId, name: &str) -> f64 {
    match ui.get_prop(id, name).unwrap() {
        PropValue::Float(v) => v,
        PropValue::Int(v) => v as f64,
        other => panic!("{name}: {other:?}"),
    }
}

/// 1920x1080 em 320x180: um ponto da tela são 6 pixels da origem.
fn crop(ui: &mut Ui, f: ComponentId) -> ComponentId {
    let c = ui.add(CropBox::default(), f);
    ui.set_prop(c, "source_width", 1920.0f32).unwrap();
    ui.set_prop(c, "source_height", 1080.0f32).unwrap();
    place(ui, f, c, 0.0, 0.0, 320.0, 180.0);
    ui.get_mut::<CropBox>(c).unwrap().set_selection(480.0, 270.0, 960.0, 540.0);
    c
}

#[test]
fn crop_box_fits_the_selection_set_by_code() {
    let (mut ui, f) = setup();
    let c = crop(&mut ui, f);
    ui.set_prop(c, "sel_x", 1800.0f32).unwrap();
    let (x, _, w, _) = ui.get::<CropBox>(c).unwrap().selection();
    assert!(x + w <= 1920.0, "a seleção passou da imagem: x {x} largura {w}");
    assert_eq!(w, 960.0, "perto da borda a seleção se afasta, não encolhe");
}

#[test]
fn crop_box_tap_does_not_change() {
    let (mut ui, f) = setup();
    let c = crop(&mut ui, f);
    let change = events(&mut ui, c, "on_change");
    let before = ui.get::<CropBox>(c).unwrap().selection();
    ui.pointer_move(f, at(160.0, 90.0));
    ui.pointer_down(f, at(160.0, 90.0));
    ui.pointer_move(f, at(161.0, 91.0));
    ui.pointer_up(f, at(161.0, 91.0));
    assert_eq!(ui.get::<CropBox>(c).unwrap().selection(), before);
    assert!(change.borrow().is_empty(), "on_change sem mudança: {:?}", change.borrow());
}

#[test]
fn crop_box_keyboard_moves_resizes_and_escape_cancels() {
    let (mut ui, f) = setup();
    let c = crop(&mut ui, f);
    ui.set_focus(c);
    assert_eq!(ui.focused(f), Some(c), "o CropBox recebe foco");
    let start = ui.get::<CropBox>(c).unwrap().selection();
    key(&mut ui, f, Key::Right);
    let moved = ui.get::<CropBox>(c).unwrap().selection();
    assert!(moved.0 > start.0 && moved.2 == start.2, "→ move: {start:?} -> {moved:?}");
    key_with(&mut ui, f, Key::Right, Modifiers { shift: true, ..Default::default() });
    let wider = ui.get::<CropBox>(c).unwrap().selection();
    assert!(wider.2 > moved.2 && wider.0 == moved.0, "Shift+→ alarga: {moved:?} -> {wider:?}");
    // Esc no meio do arraste volta ao que era.
    ui.pointer_move(f, at(160.0, 90.0));
    ui.pointer_down(f, at(160.0, 90.0));
    ui.pointer_move(f, at(200.0, 110.0));
    key(&mut ui, f, Key::Escape);
    ui.pointer_up(f, at(200.0, 110.0));
    assert_eq!(ui.get::<CropBox>(c).unwrap().selection(), wider);
}

#[test]
fn seek_bar_keys_seek_only_when_the_position_changes() {
    let (mut ui, f) = setup();
    let s = ui.add(SeekBar::default(), f);
    place(&mut ui, f, s, 0.0, 0.0, 316.0, 28.0);
    ui.set_prop(s, "duration", 100.0).unwrap();
    ui.set_focus(s);
    let seek = events(&mut ui, s, "on_seek");
    key(&mut ui, f, Key::Left);
    key(&mut ui, f, Key::Home);
    assert!(seek.borrow().is_empty(), "← e Home no começo: {:?}", seek.borrow());
    key(&mut ui, f, Key::PageUp);
    assert_eq!(float(&ui, s, "position"), 30.0, "PgUp: o passo grande");
    key(&mut ui, f, Key::Down);
    assert_eq!(float(&ui, s, "position"), 25.0, "↓ volta");
    assert_eq!(seek.borrow().len(), 2);
}

#[test]
fn waveform_peaks_drag_cancel_and_keys() {
    let (mut ui, f) = setup();
    let w = ui.add(Waveform::default(), f);
    ui.set_prop(w, "peaks", "0.1;0.5;1;0.5").unwrap();
    assert_eq!(ui.get::<Waveform>(w).unwrap().peaks(), &[0.1, 0.5, 1.0, 0.5]);
    ui.set_prop(w, "duration", 100.0).unwrap();
    ui.set_prop(w, "position", 50.0).unwrap();
    place(&mut ui, f, w, 0.0, 0.0, 200.0, 36.0);
    let change = events(&mut ui, w, "on_change");
    let seek = events(&mut ui, w, "on_seek");
    // O arraste: on_change a cada passo, on_seek uma vez ao soltar.
    ui.pointer_move(f, at(20.0, 18.0));
    ui.pointer_down(f, at(20.0, 18.0));
    for x in [60.0, 100.0, 140.0, 180.0] {
        ui.pointer_move(f, at(x, 18.0));
    }
    ui.pointer_up(f, at(180.0, 18.0));
    assert!(change.borrow().len() >= 4, "on_change: {:?}", change.borrow());
    assert_eq!(seek.borrow().len(), 1, "on_seek: {:?}", seek.borrow());
    // O arraste cancelado volta à posição de antes.
    let before = float(&ui, w, "position");
    ui.pointer_move(f, at(40.0, 18.0));
    ui.pointer_down(f, at(40.0, 18.0));
    ui.pointer_move(f, at(120.0, 18.0));
    ui.pointer_cancel(f);
    assert_eq!(float(&ui, w, "position"), before);
    assert_eq!(seek.borrow().len(), 1);
    // Teclado.
    ui.set_focus(w);
    assert_eq!(ui.focused(f), Some(w), "o Waveform recebe foco");
    key(&mut ui, f, Key::Home);
    assert_eq!(float(&ui, w, "position"), 0.0);
    key(&mut ui, f, Key::Right);
    assert_eq!(float(&ui, w, "position"), 5.0);
}

#[test]
fn record_button_takes_focus_and_enter() {
    let (mut ui, f) = setup();
    let r = ui.add(RecordButton::default(), f);
    place(&mut ui, f, r, 0.0, 0.0, 64.0, 64.0);
    let click = events(&mut ui, r, "on_click");
    ui.set_focus(r);
    assert_eq!(ui.focused(f), Some(r));
    key(&mut ui, f, Key::Enter);
    assert_eq!(click.borrow().len(), 1);
}

#[test]
fn media_card_keys_and_image_methods() {
    let (mut ui, f) = setup();
    let c = ui.add(MediaCard::default(), f);
    place(&mut ui, f, c, 0.0, 0.0, 200.0, 160.0);
    let click = events(&mut ui, c, "on_click");
    let select = events(&mut ui, c, "on_select");
    ui.set_focus(c);
    assert_eq!(ui.focused(f), Some(c));
    key(&mut ui, f, Key::Enter);
    key(&mut ui, f, Key::Space);
    assert_eq!((click.borrow().len(), select.borrow().len()), (1, 1));
    assert!(ui.invoke(c, "set_image_bytes", &[PropValue::String("isto não é base64!".into())]).is_err());
    assert!(ui.invoke(c, "set_image_file", &[PropValue::String("nao/existe.png".into())]).is_err());
    assert!(ui.invoke(c, "clear_image", &[]).is_ok());
}

#[test]
fn screen_layout_screens_by_property_and_keyboard() {
    let (mut ui, f) = setup();
    let s = ui.add(ScreenLayout::default(), f);
    ui.set_prop(s, "screens", r#"[{"id":"a","width":1920,"height":1080},{"id":"b","x":1920,"width":1920,"height":1080}]"#).unwrap();
    place(&mut ui, f, s, 0.0, 0.0, 300.0, 120.0);
    assert_eq!(ui.get::<ScreenLayout>(s).unwrap().screens().len(), 2);
    // Folha, não contêiner: com `auto_size` e sem filhos, não some.
    if ui.set_prop(s, "auto_size", true).is_ok() {
        ui.layout();
        assert!(ui.absolute_rect(s).unwrap().height > 0.0, "o ScreenLayout com auto_size sumiu");
        ui.set_prop(s, "auto_size", false).unwrap();
    }
    let change = events(&mut ui, s, "on_change");
    ui.set_focus(s);
    assert_eq!(ui.focused(f), Some(s));
    key(&mut ui, f, Key::End);
    key(&mut ui, f, Key::Space);
    assert!(ui.get::<ScreenLayout>(s).unwrap().is_enabled("b"));
    assert_eq!(change.borrow().len(), 1);
    // A marca volta para a propriedade (o JSON gravado e o protocolo veem).
    assert!(matches!(ui.get_prop(s, "screens"), Ok(PropValue::String(t)) if t.contains("\"enabled\":true")));
    assert!(ui.invoke(s, "set_image_file", &[PropValue::String("zzz".into()), PropValue::String("x.png".into())]).is_err(), "id que não existe");
}

#[test]
fn frame_view_methods_repaint() {
    let (mut ui, f) = setup();
    let v = ui.add(FrameView::default(), f);
    place(&mut ui, f, v, 0.0, 0.0, 160.0, 90.0);
    assert!(!ui.needs_repaint());
    ui.invoke(v, "set_shift", &[PropValue::Float(4.0), PropValue::Float(2.0)]).unwrap();
    assert!(ui.needs_repaint(), "o set_shift não pediu repintura");
    ui.paint(f, &mut NullCanvas);
    ui.invoke(v, "clear_frame", &[]).unwrap();
    assert!(ui.needs_repaint());
}
