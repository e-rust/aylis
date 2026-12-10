//! O foco, o teclado e o desligado, no núcleo (tema N2 da auditoria de 10/12):
//! - desligar ou esconder o controle com o foco (ele ou um pai) leva o foco ao próximo, e o
//!   controle desligado nunca recebe tecla;
//! - o Tab e o `set_focus` rolam o `ScrollBox` até o campo, e o `Ui::scroll_into_view` faz o
//!   mesmo pelo código;
//! - o `pointer_cancel` termina o arraste do dono da captura;
//! - o desligado aparece atenuado (pelo tema), sem atenuar duas vezes dentro de um pai desligado.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let f = ui.add_root(Form::new("teste", 800.0, 600.0));
    let _ = ui.show(f);
    (ui, f)
}

fn make(ui: &mut Ui, parent: ComponentId, class: &str, r: (f32, f32, f32, f32)) -> ComponentId {
    let id = ui.create(class, Some(parent)).unwrap_or_else(|e| panic!("{class}: {e:?}"));
    ui.control_mut(id).unwrap().set_rect(r.0, r.1, r.2, r.3);
    ui.layout();
    id
}

fn pe(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), ..Default::default() }
}

fn key(ui: &mut Ui, f: ComponentId, k: Key) {
    ui.key_down(f, KeyEvent { key: k.clone(), ..Default::default() });
    ui.key_up(f, KeyEvent { key: k, ..Default::default() });
    ui.process_events();
}

fn count(ui: &mut Ui, id: ComponentId, event: &str) -> Rc<RefCell<usize>> {
    let n = Rc::new(RefCell::new(0));
    let c = n.clone();
    ui.on(id, event, move |_, _, _| *c.borrow_mut() += 1);
    n
}

fn float(ui: &Ui, id: ComponentId, name: &str) -> f64 {
    ui.get_prop(id, name).unwrap().to_f64().unwrap()
}

// ------------------------------------------------------------------ foco e teclado

#[test]
fn disabling_the_focused_edit_moves_the_focus_and_the_keys_do_not_edit_it() {
    let (mut ui, f) = setup();
    let a = make(&mut ui, f, "Edit", (10.0, 10.0, 200.0, 30.0));
    let b = make(&mut ui, f, "Edit", (10.0, 50.0, 200.0, 30.0));
    ui.set_prop(a, "text", "a").unwrap();
    ui.set_focus(a);
    ui.set_prop(a, "enabled", false).unwrap();
    assert_eq!(ui.focused(f), Some(b), "o foco vai para o próximo focável");
    ui.text_input(f, "x");
    assert_eq!(ui.get_prop(a, "text").unwrap(), PropValue::String("a".into()), "o desligado não recebe texto");
}

#[test]
fn disabling_the_focused_button_stops_space_and_enter() {
    let (mut ui, f) = setup();
    let save = make(&mut ui, f, "Button", (10.0, 10.0, 100.0, 30.0));
    let clicks = count(&mut ui, save, "on_click");
    ui.set_focus(save);
    ui.set_prop(save, "enabled", false).unwrap();
    assert_ne!(ui.focused(f), Some(save), "desligado, o botão perde o foco");
    key(&mut ui, f, Key::Space);
    key(&mut ui, f, Key::Enter);
    assert_eq!(*clicks.borrow(), 0, "o Espaço e o Enter não clicam o botão desligado");
}

#[test]
fn disabling_the_parent_moves_the_focus_out_of_it() {
    let (mut ui, f) = setup();
    let group = make(&mut ui, f, "Panel", (0.0, 0.0, 300.0, 100.0));
    let inside = make(&mut ui, group, "Edit", (10.0, 10.0, 200.0, 30.0));
    let outside = make(&mut ui, f, "Edit", (10.0, 150.0, 200.0, 30.0));
    ui.set_focus(inside);
    ui.set_prop(group, "enabled", false).unwrap();
    assert_eq!(ui.focused(f), Some(outside));
}

#[test]
fn hiding_the_focused_control_moves_the_focus_to_the_next() {
    let (mut ui, f) = setup();
    let a = make(&mut ui, f, "Edit", (10.0, 10.0, 200.0, 30.0));
    let b = make(&mut ui, f, "Edit", (10.0, 50.0, 200.0, 30.0));
    let c = make(&mut ui, f, "Edit", (10.0, 90.0, 200.0, 30.0));
    ui.set_focus(b);
    ui.set_prop(b, "visible", false).unwrap();
    assert_eq!(ui.focused(f), Some(c), "o próximo na ordem do Tab, não o primeiro");
    ui.set_prop(c, "enabled", false).unwrap();
    assert_eq!(ui.focused(f), Some(a), "do último, dá a volta");
}

#[test]
fn disabling_the_only_focusable_clears_the_focus() {
    let (mut ui, f) = setup();
    let a = make(&mut ui, f, "Edit", (10.0, 10.0, 200.0, 30.0));
    let exits = count(&mut ui, a, "on_exit");
    ui.set_focus(a);
    ui.set_prop(a, "enabled", false).unwrap();
    assert_eq!(ui.focused(f), None);
    assert_eq!(*exits.borrow(), 1, "o on_exit sai uma vez");
}

#[test]
fn a_control_disabled_without_set_prop_does_not_get_keys() {
    // Desligado direto no `ControlBase` (sem passar pelo `set_prop`): a tecla confere na hora.
    let (mut ui, f) = setup();
    let bar = make(&mut ui, f, "TrackBar", (10.0, 10.0, 200.0, 30.0));
    let other = make(&mut ui, f, "Edit", (10.0, 50.0, 200.0, 30.0));
    ui.set_focus(bar);
    let before = float(&ui, bar, "value");
    ui.control_mut(bar).unwrap().set_enabled(false);
    key(&mut ui, f, Key::Right);
    assert_eq!(float(&ui, bar, "value"), before, "a seta não muda o desligado");
    assert_eq!(ui.focused(f), Some(other), "e o foco sai dele");
    assert_eq!(ui.get_prop(other, "text").unwrap(), PropValue::String(String::new()), "a tecla que achou o desligado é engolida, sem cair no próximo");
}

// ------------------------------------------------------------------ rolar até o foco

fn scroll_box_with_edits(ui: &mut Ui, f: ComponentId) -> (ComponentId, Vec<ComponentId>) {
    let sb = make(ui, f, "ScrollBox", (0.0, 0.0, 200.0, 100.0));
    let edits: Vec<ComponentId> = (0..10)
        .map(|_| {
            let e = ui.create("Edit", Some(sb)).unwrap();
            ui.control_mut(e).unwrap().set_align(Align::Top).set_height(30.0);
            e
        })
        .collect();
    ui.layout();
    (sb, edits)
}

fn scroll(ui: &Ui, sb: ComponentId) -> f64 {
    float(ui, sb, "scroll_position")
}

/// O campo está inteiro na área da caixa.
fn shown(ui: &Ui, sb: ComponentId, id: ComponentId) -> bool {
    let (b, r) = (ui.absolute_rect(sb).unwrap(), ui.absolute_rect(id).unwrap());
    r.y >= b.y - 0.5 && r.bottom() <= b.bottom() + 0.5
}

#[test]
fn tab_to_a_field_out_of_view_scrolls_the_box() {
    let (mut ui, f) = setup();
    let (sb, edits) = scroll_box_with_edits(&mut ui, f);
    ui.set_focus(edits[0]);
    for _ in 0..5 {
        key(&mut ui, f, Key::Tab);
    }
    ui.layout();
    assert_eq!(ui.focused(f), Some(edits[5]));
    assert!(scroll(&ui, sb) > 0.0 && shown(&ui, sb, edits[5]), "a caixa rola até o campo 5; posição {}", scroll(&ui, sb));
    // Shift+Tab de volta ao primeiro: rola para cima.
    ui.set_focus(edits[0]);
    ui.layout();
    assert!(shown(&ui, sb, edits[0]), "volta ao começo; posição {}", scroll(&ui, sb));
}

#[test]
fn set_focus_by_code_scrolls_nested_boxes() {
    let (mut ui, f) = setup();
    let outer = make(&mut ui, f, "ScrollBox", (0.0, 0.0, 300.0, 150.0));
    let spacer = ui.create("Panel", Some(outer)).unwrap();
    ui.control_mut(spacer).unwrap().set_align(Align::Top).set_height(400.0);
    let inner = ui.create("ScrollBox", Some(outer)).unwrap();
    ui.control_mut(inner).unwrap().set_align(Align::Top).set_height(100.0);
    let edits: Vec<ComponentId> = (0..10)
        .map(|_| {
            let e = ui.create("Edit", Some(inner)).unwrap();
            ui.control_mut(e).unwrap().set_align(Align::Top).set_height(30.0);
            e
        })
        .collect();
    ui.layout();
    assert!(ui.set_focus(edits[8]));
    ui.layout();
    assert!(shown(&ui, inner, edits[8]), "a caixa de dentro rola até o campo");
    assert!(shown(&ui, outer, edits[8]), "e a de fora até a de dentro");
}

#[test]
fn scroll_into_view_by_name() {
    let (mut ui, f) = setup();
    let (sb, edits) = scroll_box_with_edits(&mut ui, f);
    ui.scroll_into_view(edits[7]);
    ui.layout();
    assert!(shown(&ui, sb, edits[7]));
    assert_eq!(ui.focused(f), None, "só rola, sem dar o foco");
}

// ------------------------------------------------------------------ pointer_cancel

#[test]
fn pointer_cancel_ends_the_knob_drag() {
    let (mut ui, f) = setup();
    let k = make(&mut ui, f, "Knob", (0.0, 0.0, 100.0, 100.0));
    ui.pointer_move(f, pe(95.0, 50.0));
    ui.pointer_down(f, pe(95.0, 50.0));
    ui.pointer_cancel(f);
    let after_cancel = float(&ui, k, "value");
    ui.pointer_move(f, pe(50.0, 95.0));
    assert_eq!(float(&ui, k, "value"), after_cancel, "mover sem botão depois do cancelamento não gira");
}

#[test]
fn pointer_cancel_returns_the_slide_item() {
    let (mut ui, f) = setup();
    let s = make(&mut ui, f, "SlideItem", (0.0, 0.0, 300.0, 56.0));
    ui.pointer_move(f, pe(20.0, 28.0));
    ui.pointer_down(f, pe(20.0, 28.0));
    ui.pointer_move(f, pe(120.0, 28.0));
    ui.pointer_cancel(f);
    ui.pointer_move(f, pe(250.0, 28.0));
    for _ in 0..20 {
        ui.advance(0.05);
        ui.paint(f, &mut Alphas::default());
    }
    let mut canvas = Alphas::default();
    ui.paint(s, &mut canvas);
    let x = canvas.texts.iter().find(|(t, _)| t == "Mensagem").map(|(_, r)| r.x).unwrap();
    assert!(x < 30.0, "a linha volta ao lugar, sem seguir o mouse (x = {x})");
}

#[test]
fn pointer_cancel_ends_the_crop_box_drag() {
    let (mut ui, f) = setup();
    let c = make(&mut ui, f, "CropBox", (0.0, 0.0, 320.0, 180.0));
    ui.get_mut::<CropBox>(c).unwrap().set_selection(480.0, 270.0, 960.0, 540.0);
    ui.layout();
    ui.pointer_move(f, pe(150.0, 90.0));
    ui.pointer_down(f, pe(150.0, 90.0));
    ui.pointer_cancel(f);
    let a = ui.get::<CropBox>(c).unwrap().selection();
    ui.pointer_move(f, pe(200.0, 120.0));
    assert_eq!(ui.get::<CropBox>(c).unwrap().selection(), a);
}

#[test]
fn pointer_cancel_ends_the_seek_bar_drag() {
    let (mut ui, f) = setup();
    let s = make(&mut ui, f, "SeekBar", (0.0, 100.0, 316.0, 28.0));
    let seeks = count(&mut ui, s, "on_seek");
    ui.pointer_move(f, pe(38.0, 114.0));
    ui.pointer_down(f, pe(38.0, 114.0));
    ui.pointer_cancel(f);
    ui.set_prop(s, "position", 70.0).unwrap();
    assert_eq!(float(&ui, s, "position"), 70.0, "cancelado, a posição do player volta a valer");
    ui.pointer_move(f, pe(258.0, 114.0));
    assert_eq!(float(&ui, s, "position"), 70.0, "mover sem botão não busca");
    assert_eq!(*seeks.borrow(), 0, "o cancelamento não busca");
}

#[test]
fn pointer_cancel_ends_the_waveform_drag() {
    let (mut ui, f) = setup();
    let w = make(&mut ui, f, "Waveform", (0.0, 0.0, 200.0, 36.0));
    let seeks = count(&mut ui, w, "on_seek");
    ui.pointer_move(f, pe(50.0, 18.0));
    ui.pointer_down(f, pe(50.0, 18.0));
    let at_down = *seeks.borrow();
    ui.pointer_cancel(f);
    ui.pointer_move(f, pe(150.0, 18.0));
    assert_eq!(*seeks.borrow(), at_down, "mover sem botão depois do cancelamento não busca");
}

// ------------------------------------------------------------------ desligado atenuado

/// Grava a opacidade com que cada coisa foi desenhada (o produto das camadas abertas).
#[derive(Default)]
struct Alphas {
    stack: Vec<f32>,
    drawn: Vec<f32>,
    texts: Vec<(String, RectF)>,
}

impl Alphas {
    fn now(&self) -> f32 {
        self.stack.iter().product()
    }
    fn mark(&mut self) {
        let a = self.now();
        self.drawn.push(a);
    }
}

impl Canvas for Alphas {
    fn save(&mut self) {
        self.stack.push(1.0);
    }
    fn restore(&mut self) {
        self.stack.pop();
    }
    fn translate(&mut self, _: f32, _: f32) {}
    fn scale(&mut self, _: f32, _: f32) {}
    fn rotate(&mut self, _: f32) {}
    fn clip_rect(&mut self, _: RectF) {}
    fn save_layer(&mut self, o: f32) {
        self.stack.push(o);
    }
    fn fill_rect(&mut self, _: RectF, _: f32, _: &Brush) {
        self.mark();
    }
    fn stroke_rect(&mut self, _: RectF, _: f32, _: &Stroke) {
        self.mark();
    }
    fn fill_ellipse(&mut self, _: RectF, _: &Brush) {
        self.mark();
    }
    fn stroke_ellipse(&mut self, _: RectF, _: &Stroke) {
        self.mark();
    }
    fn fill_path(&mut self, _: &Path, _: &Brush) {
        self.mark();
    }
    fn stroke_path(&mut self, _: &Path, _: &Stroke) {
        self.mark();
    }
    fn draw_line(&mut self, _: PointF, _: PointF, _: &Stroke) {
        self.mark();
    }
    fn draw_text(&mut self, text: &str, r: RectF, _: &TextStyle) {
        self.texts.push((text.to_string(), r));
        self.mark();
    }
    fn measure_text(&mut self, text: &str, _: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * 8.0, 16.0)
    }
    fn draw_image(&mut self, _: &Image, _: RectF, _: RectF, _: f32) {
        self.mark();
    }
}

/// As opacidades com que `id` foi desenhado (depois das transições do tema).
fn alphas(ui: &mut Ui, id: ComponentId) -> Vec<f32> {
    for _ in 0..3 {
        ui.layout();
        ui.paint(id, &mut Alphas::default());
        ui.advance(2.0);
    }
    let mut canvas = Alphas::default();
    ui.paint(id, &mut canvas);
    canvas.drawn
}

#[test]
fn a_disabled_control_without_its_own_disabled_look_is_dimmed() {
    let (mut ui, f) = setup();
    for class in ["Chip", "RadioGroup", "Rating", "Knob", "SplitButton"] {
        let id = make(&mut ui, f, class, (10.0, 10.0, 200.0, 60.0));
        let on = alphas(&mut ui, id);
        assert!(!on.is_empty() && on.iter().all(|&a| a == 1.0), "{class}: ligado, sem atenuar: {on:?}");
        ui.set_prop(id, "enabled", false).unwrap();
        let off = alphas(&mut ui, id);
        let dim = ui.theme().disabled_opacity();
        assert!(off.iter().all(|&a| (a - dim).abs() < 0.01), "{class}: desligado, atenuado pelo tema ({dim}): {off:?}");
        ui.free(id);
    }
}

#[test]
fn a_disabled_parent_dims_its_children_once() {
    let (mut ui, f) = setup();
    let panel = make(&mut ui, f, "Panel", (0.0, 0.0, 300.0, 200.0));
    let button = make(&mut ui, panel, "Button", (10.0, 10.0, 100.0, 30.0));
    let chip = make(&mut ui, panel, "Chip", (10.0, 60.0, 100.0, 30.0));
    ui.set_prop(panel, "enabled", false).unwrap();
    let drawn = alphas(&mut ui, panel);
    let dim = ui.theme().disabled_opacity();
    assert!(drawn.iter().all(|&a| (a - dim).abs() < 0.01), "o painel e os filhos atenuados uma vez só: {drawn:?}");
    // Desligado o próprio botão, ele fica com a aparência do tema (a opacidade dele).
    ui.set_prop(panel, "enabled", true).unwrap();
    ui.set_prop(button, "enabled", false).unwrap();
    let alone = alphas(&mut ui, button);
    assert!(alone.iter().all(|&a| a < 1.0 && a > dim - 0.2), "o botão desligado sozinho: {alone:?}");
    let chip_on = alphas(&mut ui, chip);
    assert!(chip_on.iter().all(|&a| a == 1.0), "o vizinho ligado não muda: {chip_on:?}");
}
