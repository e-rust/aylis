//! Botões e escolhas (a auditoria de 10/12, lote botoes-escolhas): os grupos de opções pelo
//! código e pelo teclado, o foco visível dos grupos de chips e de botões, as estrelas, o
//! intervalo, os passos fracionários, a dica do ícone, o progresso em anel e o painel clicável.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

/// Canvas que grava o que foi pintado, para comparar pinturas.
#[derive(Default)]
struct Probe {
    ops: Vec<String>,
}

impl Canvas for Probe {
    fn save(&mut self) {}
    fn restore(&mut self) {}
    fn translate(&mut self, x: f32, y: f32) {
        self.ops.push(format!("translate {x} {y}"));
    }
    fn scale(&mut self, _: f32, _: f32) {}
    fn rotate(&mut self, _: f32) {}
    fn clip_rect(&mut self, _: RectF) {}
    fn save_layer(&mut self, o: f32) {
        self.ops.push(format!("layer {o}"));
    }
    fn fill_rect(&mut self, r: RectF, rad: f32, b: &Brush) {
        self.ops.push(format!("fill_rect {r:?} {rad} {b:?}"));
    }
    fn stroke_rect(&mut self, r: RectF, rad: f32, s: &Stroke) {
        self.ops.push(format!("stroke_rect {r:?} {rad} {s:?}"));
    }
    fn fill_ellipse(&mut self, r: RectF, b: &Brush) {
        self.ops.push(format!("fill_ellipse {r:?} {b:?}"));
    }
    fn stroke_ellipse(&mut self, r: RectF, s: &Stroke) {
        self.ops.push(format!("stroke_ellipse {r:?} {s:?}"));
    }
    fn fill_path(&mut self, _p: &Path, b: &Brush) {
        self.ops.push(format!("fill_path {b:?}"));
    }
    fn stroke_path(&mut self, _p: &Path, s: &Stroke) {
        self.ops.push(format!("stroke_path {s:?}"));
    }
    fn draw_line(&mut self, a: PointF, b: PointF, s: &Stroke) {
        self.ops.push(format!("line {a:?} {b:?} {s:?}"));
    }
    fn draw_text(&mut self, text: &str, r: RectF, st: &TextStyle) {
        self.ops.push(format!("text {text:?} {r:?} {:?}", st.color));
    }
    fn measure_text(&mut self, text: &str, _: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * 8.0, 16.0)
    }
    fn draw_image(&mut self, _i: &Image, src: RectF, dest: RectF, o: f32) {
        self.ops.push(format!("image src={src:?} dest={dest:?} {o}"));
    }
}

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let f = ui.add_root(Form::new("teste", 800.0, 600.0));
    let _ = ui.show(f);
    (ui, f)
}

fn make(ui: &mut Ui, f: ComponentId, class: &str, r: (f32, f32, f32, f32)) -> ComponentId {
    let id = ui.create(class, Some(f)).unwrap_or_else(|e| panic!("{class}: {e:?}"));
    ui.control_mut(id).unwrap().set_rect(r.0, r.1, r.2, r.3);
    ui.layout();
    id
}

fn paint(ui: &mut Ui, f: ComponentId) -> Vec<String> {
    let mut p = Probe::default();
    ui.layout();
    ui.paint(f, &mut p);
    p.ops
}

/// Pinta depois das transições do tema terminarem.
fn settled(ui: &mut Ui, f: ComponentId) -> Vec<String> {
    paint(ui, f);
    ui.advance(2.0);
    paint(ui, f);
    ui.advance(2.0);
    paint(ui, f)
}

fn pe(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), ..Default::default() }
}

fn click(ui: &mut Ui, f: ComponentId, x: f32, y: f32) {
    ui.pointer_move(f, pe(x, y));
    ui.pointer_down(f, pe(x, y));
    ui.pointer_up(f, pe(x, y));
    ui.process_events();
}

fn key(ui: &mut Ui, f: ComponentId, k: Key) {
    key_m(ui, f, k, Modifiers::default());
}

fn shift(ui: &mut Ui, f: ComponentId, k: Key) {
    key_m(ui, f, k, Modifiers { shift: true, ..Default::default() });
}

fn key_m(ui: &mut Ui, f: ComponentId, k: Key, m: Modifiers) {
    ui.key_down(f, KeyEvent { key: k, modifiers: m, ..Default::default() });
    ui.key_up(f, KeyEvent { key: k, modifiers: m, ..Default::default() });
    ui.process_events();
}

fn log(ui: &mut Ui, id: ComponentId, event: &str) -> Rc<RefCell<Vec<String>>> {
    let l = Rc::new(RefCell::new(Vec::new()));
    let c = l.clone();
    ui.on(id, event, move |_, _, args| {
        c.borrow_mut().push(match args {
            EventArgs::Text(t) => t.clone(),
            EventArgs::List(items) => items.join(";"),
            EventArgs::Value(v) => format!("{v:?}"),
            other => format!("{other:?}"),
        })
    });
    l
}

fn set(ui: &mut Ui, id: ComponentId, name: &str, v: impl Into<PropValue>) {
    ui.set_prop(id, name, v).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    ui.process_events();
}

fn flag(ui: &Ui, id: ComponentId, name: &str) -> bool {
    matches!(ui.get_prop(id, name), Ok(PropValue::Bool(true)))
}

fn num(ui: &Ui, id: ComponentId, name: &str) -> f64 {
    match ui.get_prop(id, name) {
        Ok(PropValue::Float(v)) => v,
        Ok(PropValue::Int(v)) => v as f64,
        other => panic!("{name}: {other:?}"),
    }
}

fn text(ui: &Ui, id: ComponentId, name: &str) -> String {
    match ui.get_prop(id, name) {
        Ok(PropValue::String(s)) => s,
        Ok(PropValue::List(items)) => items.join(";"),
        other => panic!("{name}: {other:?}"),
    }
}

/// A pintura muda com o foco no modo do teclado (o anel)?
fn focus_changes_paint(ui: &mut Ui, f: ComponentId, id: ComponentId) -> bool {
    key(ui, f, Key::Tab);
    ui.clear_focus(f);
    let a = settled(ui, f);
    ui.set_focus(id);
    assert_eq!(ui.focused(f), Some(id), "o controle aceita o foco");
    assert!(ui.focus_visible(f), "o foco no modo do teclado");
    let b = settled(ui, f);
    ui.clear_focus(f);
    a != b
}

// ============================================================= RadioButton e Button em grupo

#[test]
fn radio_checked_by_code_unchecks_the_others() {
    let (mut ui, f) = setup();
    let a = make(&mut ui, f, "RadioButton", (10.0, 10.0, 160.0, 24.0));
    let b = make(&mut ui, f, "RadioButton", (10.0, 40.0, 160.0, 24.0));
    let other = make(&mut ui, f, "RadioButton", (10.0, 70.0, 160.0, 24.0));
    set(&mut ui, other, "group", "outro");
    set(&mut ui, other, "checked", true);
    set(&mut ui, a, "checked", true);
    let changes = log(&mut ui, a, "on_change");
    set(&mut ui, b, "checked", true);
    assert!(!flag(&ui, a, "checked"), "marcar b pelo código desmarca a, como o clique");
    assert_eq!(*changes.borrow(), ["Bool(false)"], "o a avisa que desmarcou");
    assert!(flag(&ui, other, "checked"), "o outro grupo não muda");
}

#[test]
fn radio_tab_stops_once_per_group_on_the_checked_one() {
    let (mut ui, f) = setup();
    let e1 = make(&mut ui, f, "Edit", (10.0, 10.0, 160.0, 24.0));
    let _a = make(&mut ui, f, "RadioButton", (10.0, 40.0, 160.0, 24.0));
    let b = make(&mut ui, f, "RadioButton", (10.0, 70.0, 160.0, 24.0));
    let e2 = make(&mut ui, f, "Edit", (10.0, 100.0, 160.0, 24.0));
    set(&mut ui, b, "checked", true);
    ui.set_focus(e1);
    key(&mut ui, f, Key::Tab);
    assert_eq!(ui.focused(f), Some(b), "o Tab entra no grupo pelo marcado");
    key(&mut ui, f, Key::Tab);
    assert_eq!(ui.focused(f), Some(e2), "e sai do grupo no Tab seguinte");
    shift(&mut ui, f, Key::Tab);
    assert_eq!(ui.focused(f), Some(b), "o Shift+Tab volta ao marcado");
}

#[test]
fn button_group_index_checked_by_code_unchecks_the_other() {
    let (mut ui, f) = setup();
    let a = make(&mut ui, f, "Button", (10.0, 10.0, 100.0, 32.0));
    let b = make(&mut ui, f, "Button", (120.0, 10.0, 100.0, 32.0));
    for id in [a, b] {
        set(&mut ui, id, "checkable", true);
        set(&mut ui, id, "group_index", 1i64);
    }
    set(&mut ui, a, "checked", true);
    set(&mut ui, b, "checked", true);
    assert!(!flag(&ui, a, "checked"), "marcar b pelo código desmarca a");
}

// ============================================================= RadioGroup

#[test]
fn radio_group_columns_fill_down_and_arrows_follow_the_screen() {
    let (mut ui, f) = setup();
    let g = make(&mut ui, f, "RadioGroup", (10.0, 10.0, 300.0, 140.0));
    set(&mut ui, g, "items", ["A", "B", "C", "D"]);
    set(&mut ui, g, "columns", 2i64);
    let rects: Vec<RectF> = ui.access_items(g).iter().filter_map(|i| i.rect).collect();
    // A C / B D.
    assert!(rects[1].y > rects[0].y && rects[1].x == rects[0].x, "o B fica embaixo do A: {rects:?}");
    assert!(rects[2].x > rects[0].x && rects[2].y == rects[0].y, "o C fica ao lado do A: {rects:?}");
    ui.set_focus(g);
    key(&mut ui, f, Key::Down);
    assert_eq!(num(&ui, g, "item_index"), 0.0, "sem marcada, a seta marca a primeira");
    key(&mut ui, f, Key::Right);
    assert_eq!(num(&ui, g, "item_index"), 2.0, "→ vai à coluna do lado");
    key(&mut ui, f, Key::Down);
    assert_eq!(num(&ui, g, "item_index"), 3.0, "↓ desce na coluna");
    key(&mut ui, f, Key::Home);
    assert_eq!(num(&ui, g, "item_index"), 0.0, "Home vai à primeira");
    key(&mut ui, f, Key::End);
    assert_eq!(num(&ui, g, "item_index"), 3.0, "End vai à última");
}

#[test]
fn radio_group_auto_size_fits_every_option_and_index_is_cut() {
    let (mut ui, f) = setup();
    let g = make(&mut ui, f, "RadioGroup", (10.0, 10.0, 200.0, 80.0));
    set(&mut ui, g, "items", ["A", "B", "C", "D", "E", "F"]);
    set(&mut ui, g, "auto_size", true);
    ui.layout();
    let height = ui.control(g).unwrap().bounds().height;
    let bottom = ui.access_items(g).iter().filter_map(|i| i.rect).map(|r| r.bottom()).fold(0.0, f32::max);
    assert!(bottom <= height, "com auto_size, a última opção cabe: {bottom} em {height}");
    // Fora da faixa pelo código: corta na última.
    set(&mut ui, g, "item_index", 7i64);
    assert_eq!(num(&ui, g, "item_index"), 5.0);
}

// ============================================================= ListBox

#[test]
fn list_box_item_index_by_code_scrolls_to_the_item() {
    let (mut ui, f) = setup();
    let l = make(&mut ui, f, "ListBox", (10.0, 10.0, 200.0, 150.0));
    let items: Vec<String> = (0..100).map(|i| format!("Item {i}")).collect();
    set(&mut ui, l, "items", PropValue::List(items));
    paint(&mut ui, f);
    set(&mut ui, l, "item_index", 80i64);
    let ops = paint(&mut ui, f);
    assert!(ops.iter().any(|o| o.contains("\"Item 80\"")), "o item escolhido pelo código aparece");
}

// ============================================================= Chip

#[test]
fn chip_keyboard_clicks_and_closes_and_the_mouse_clicks_once() {
    let (mut ui, f) = setup();
    let c = make(&mut ui, f, "Chip", (10.0, 10.0, 120.0, 32.0));
    set(&mut ui, c, "checkable", true);
    let clicks = log(&mut ui, c, "on_click");
    let closes = log(&mut ui, c, "on_close");
    // O mouse: um clique, um `on_click` (antes eram dois: o do controle e o do núcleo).
    click(&mut ui, f, 40.0, 26.0);
    assert_eq!(clicks.borrow().len(), 1, "um clique, um on_click");
    assert!(flag(&ui, c, "checked"));
    ui.set_focus(c);
    key(&mut ui, f, Key::Space);
    key(&mut ui, f, Key::Enter);
    assert_eq!(clicks.borrow().len(), 3, "Espaço e Enter clicam");
    assert!(flag(&ui, c, "checked"), "e alternam a marca duas vezes");
    assert!(ui.click(c), "a acessibilidade clica");
    ui.process_events();
    assert_eq!(clicks.borrow().len(), 4);
    key(&mut ui, f, Key::Delete);
    assert!(closes.borrow().is_empty(), "sem closable, o Delete não fecha");
    set(&mut ui, c, "closable", true);
    key(&mut ui, f, Key::Delete);
    key(&mut ui, f, Key::Backspace);
    assert_eq!(closes.borrow().len(), 2, "Delete e Backspace fecham o chip com closable");
    // O "×" fecha sem clicar.
    paint(&mut ui, f);
    let before = clicks.borrow().len();
    click(&mut ui, f, 120.0, 26.0);
    assert_eq!((closes.borrow().len(), clicks.borrow().len()), (3, before), "o × fecha e não clica");
}

// ============================================================= ChipGroup

#[test]
fn chip_group_keyboard_and_focus_ring() {
    let (mut ui, f) = setup();
    let g = make(&mut ui, f, "ChipGroup", (10.0, 10.0, 400.0, 40.0));
    paint(&mut ui, f);
    assert!(focus_changes_paint(&mut ui, f, g), "o anel no chip do teclado");
    let changes = log(&mut ui, g, "on_change");
    ui.set_focus(g);
    key(&mut ui, f, Key::Right);
    assert_eq!(text(&ui, g, "selected"), "Abertos", "com uma escolha só, a seta escolhe");
    key(&mut ui, f, Key::End);
    assert_eq!(text(&ui, g, "selected"), "Fechados");
    assert_eq!(*changes.borrow(), ["Abertos", "Fechados"]);
    // Vários: a seta só anda, e o Espaço alterna.
    set(&mut ui, g, "multiple", true);
    key(&mut ui, f, Key::Home);
    assert_eq!(text(&ui, g, "selected"), "Fechados", "com multiple, a seta não escolhe");
    key(&mut ui, f, Key::Space);
    assert_eq!(text(&ui, g, "selected"), "Todos;Fechados");
    key(&mut ui, f, Key::Enter);
    assert_eq!(text(&ui, g, "selected"), "Fechados");
}

#[test]
fn chip_group_repeated_items_and_auto_size() {
    let (mut ui, f) = setup();
    let g = make(&mut ui, f, "ChipGroup", (10.0, 10.0, 200.0, 40.0));
    set(&mut ui, g, "items", ["A", "B", "A"]);
    set(&mut ui, g, "selected", "");
    paint(&mut ui, f);
    let items = ui.access_items(g);
    assert_eq!(items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["A", "B"], "o repetido sai");
    // Com auto_size, as linhas quebradas cabem.
    set(&mut ui, g, "items", ["Vegano", "Sem glúten", "Doce", "Salgado", "Picante", "Frio"]);
    set(&mut ui, g, "auto_size", true);
    paint(&mut ui, f);
    let height = ui.control(g).unwrap().bounds().height;
    let bottom = ui.access_items(g).iter().filter_map(|i| i.rect).map(|r| r.bottom()).fold(0.0, f32::max);
    assert!(height > 40.0 && bottom <= height, "o último chip cabe: {bottom} em {height}");
}

// ============================================================= ButtonGroup

#[test]
fn button_group_keyboard_focus_ring_and_repeated_items() {
    let (mut ui, f) = setup();
    let g = make(&mut ui, f, "ButtonGroup", (10.0, 10.0, 320.0, 40.0));
    paint(&mut ui, f);
    assert!(focus_changes_paint(&mut ui, f, g), "o anel no botão do teclado");
    let changes = log(&mut ui, g, "on_change");
    ui.set_focus(g);
    key(&mut ui, f, Key::Right);
    assert_eq!(text(&ui, g, "selected"), "Mês", "a seta escolhe o próximo");
    key(&mut ui, f, Key::Right);
    assert_eq!(changes.borrow().len(), 1, "no fim, a seta não dispara de novo");
    key(&mut ui, f, Key::Home);
    assert_eq!(text(&ui, g, "selected"), "Dia");
    set(&mut ui, g, "multiple", true);
    key(&mut ui, f, Key::Right);
    key(&mut ui, f, Key::Space);
    assert_eq!(text(&ui, g, "selected"), "Dia;Semana", "com multiple, o Espaço alterna");
    set(&mut ui, g, "items", ["A", "B", "A"]);
    paint(&mut ui, f);
    assert_eq!(ui.access_items(g).len(), 2, "o repetido sai");
}

// ============================================================= Rating

#[test]
fn rating_keys_at_the_limit_home_end_and_theme_color() {
    let (mut ui, f) = setup();
    let r = make(&mut ui, f, "Rating", (10.0, 10.0, 150.0, 30.0));
    set(&mut ui, r, "value", 5.0);
    let changes = log(&mut ui, r, "on_change");
    ui.set_focus(r);
    key(&mut ui, f, Key::Right);
    assert!(changes.borrow().is_empty(), "a seta no limite não dispara");
    key(&mut ui, f, Key::Home);
    assert_eq!(num(&ui, r, "value"), 0.0);
    key(&mut ui, f, Key::End);
    assert_eq!(num(&ui, r, "value"), 5.0);
    assert_eq!(changes.borrow().len(), 2);
    // A estrela acesa vem do tema (a `warning`, sem a `rating`), não de um dourado fixo.
    let warning = format!("fill_path {:?}", Brush::Solid(ui.theme().color("warning")));
    assert!(paint(&mut ui, f).contains(&warning), "a cor da estrela pelo tema");
}

// ============================================================= RangeSlider e TrackBar

#[test]
fn range_slider_tab_moves_between_the_thumbs() {
    let (mut ui, f) = setup();
    let r = make(&mut ui, f, "RangeSlider", (10.0, 10.0, 240.0, 32.0));
    let next = make(&mut ui, f, "Edit", (10.0, 60.0, 160.0, 24.0));
    ui.set_focus(r);
    key(&mut ui, f, Key::Right);
    assert_eq!((num(&ui, r, "low"), num(&ui, r, "high")), (21.0, 80.0), "a seta mexe na ponta de baixo");
    key(&mut ui, f, Key::Tab);
    assert_eq!(ui.focused(f), Some(r), "o Tab passa à ponta de cima sem sair");
    key(&mut ui, f, Key::Right);
    key(&mut ui, f, Key::PageDown);
    assert_eq!((num(&ui, r, "low"), num(&ui, r, "high")), (21.0, 71.0), "a seta e o PgDn mexem na de cima");
    key(&mut ui, f, Key::End);
    assert_eq!(num(&ui, r, "high"), 100.0);
    shift(&mut ui, f, Key::Tab);
    key(&mut ui, f, Key::Home);
    assert_eq!((num(&ui, r, "low"), num(&ui, r, "high")), (0.0, 100.0), "o Shift+Tab volta à de baixo");
    key(&mut ui, f, Key::Tab);
    key(&mut ui, f, Key::Tab);
    assert_eq!(ui.focused(f), Some(next), "da ponta de cima, o Tab sai");
}

#[test]
fn fractional_steps_are_exact() {
    let (mut ui, f) = setup();
    let t = make(&mut ui, f, "TrackBar", (10.0, 10.0, 200.0, 28.0));
    set(&mut ui, t, "max", 1.0);
    set(&mut ui, t, "frequency", 0.1);
    ui.set_focus(t);
    for _ in 0..3 {
        key(&mut ui, f, Key::Right);
    }
    assert_eq!(num(&ui, t, "value"), 0.3, "o TrackBar: 0,3 e não 0,30000000000000004");
    let r = make(&mut ui, f, "RangeSlider", (10.0, 60.0, 240.0, 32.0));
    set(&mut ui, r, "max", 1.0);
    set(&mut ui, r, "step", 0.1);
    set(&mut ui, r, "low", 0.0);
    set(&mut ui, r, "high", 1.0);
    ui.set_focus(r);
    for _ in 0..3 {
        key(&mut ui, f, Key::Right);
    }
    assert_eq!(num(&ui, r, "low"), 0.3, "o RangeSlider também");
}

// ============================================================= Icon, ProgressCircle e Panel

#[test]
fn icon_with_hint_receives_the_mouse() {
    let (mut ui, f) = setup();
    let i = make(&mut ui, f, "Icon", (10.0, 10.0, 24.0, 24.0));
    assert_eq!(ui.control(i).map(|c| c.hit_test()), Some(false), "de enfeite, deixa o mouse passar");
    set(&mut ui, i, "hint", "Ajuda");
    assert_eq!(ui.control(i).map(|c| c.hit_test()), Some(true), "com dica, recebe o mouse");
    set(&mut ui, i, "hint", "");
    assert_eq!(ui.control(i).map(|c| c.hit_test()), Some(false));
}

#[test]
fn progress_circle_has_min_and_max_in_any_order() {
    let (mut ui, f) = setup();
    let p = make(&mut ui, f, "ProgressCircle", (10.0, 10.0, 56.0, 56.0));
    set(&mut ui, p, "value", 250.0);
    set(&mut ui, p, "max", 500.0);
    assert_eq!(num(&ui, p, "value"), 250.0, "o valor pedido antes do max vale");
    let ops = paint(&mut ui, f);
    assert!(ops.iter().any(|o| o.starts_with("text \"50\"")), "o meio mostra a porcentagem: {ops:?}");
    set(&mut ui, p, "min", 300.0);
    assert_eq!(num(&ui, p, "value"), 300.0, "abaixo do min, lê o min");
}

#[test]
fn interactive_panel_is_a_keyboard_button() {
    let (mut ui, f) = setup();
    let p = make(&mut ui, f, "Panel", (10.0, 10.0, 200.0, 80.0));
    let inside = ui.create("Edit", Some(p)).unwrap();
    ui.control_mut(inside).unwrap().set_rect(10.0, 10.0, 120.0, 24.0);
    set(&mut ui, p, "interactive", true);
    let clicks = log(&mut ui, p, "on_click");
    assert!(focus_changes_paint(&mut ui, f, p), "o anel no painel");
    ui.set_focus(p);
    key(&mut ui, f, Key::Space);
    key(&mut ui, f, Key::Enter);
    assert_eq!(clicks.borrow().len(), 2, "Espaço e Enter clicam");
    ui.set_focus(inside);
    key(&mut ui, f, Key::Enter);
    assert_eq!(clicks.borrow().len(), 2, "o Enter num campo de dentro não clica o painel");
}
