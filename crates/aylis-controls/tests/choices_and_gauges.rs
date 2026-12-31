//! O que faltava nas escolhas, nos instrumentos e nos contêineres: o terceiro estado do CheckBox,
//! a opção desligada do RadioGroup, a busca e o arrasto do ListBox, a imagem que não abre, as
//! casas e os alarmes dos mostradores, as colunas da grade, o frame que toma a altura do form.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::automation::{ItemAction, ItemRole};
use aylis_core::*;

/// Canvas que guarda o que foi pintado.
#[derive(Default)]
struct Probe {
    texts: Vec<(String, RectF)>,
    fills: Vec<(RectF, Brush)>,
    dots: Vec<(RectF, Brush)>,
    lines: Vec<(PointF, PointF, Stroke)>,
    images: usize,
    paths: usize,
}

impl Probe {
    fn has(&self, text: &str) -> bool {
        self.texts.iter().any(|(t, _)| t == text)
    }

    fn filled_with(&self, color: Color) -> bool {
        self.fills.iter().chain(&self.dots).any(|(_, b)| *b == Brush::Solid(color))
    }
}

impl Canvas for Probe {
    fn save(&mut self) {}
    fn restore(&mut self) {}
    fn translate(&mut self, _: f32, _: f32) {}
    fn scale(&mut self, _: f32, _: f32) {}
    fn rotate(&mut self, _: f32) {}
    fn clip_rect(&mut self, _: RectF) {}
    fn save_layer(&mut self, _: f32) {}
    fn fill_rect(&mut self, r: RectF, _: f32, b: &Brush) {
        self.fills.push((r, b.clone()));
    }
    fn stroke_rect(&mut self, _: RectF, _: f32, _: &Stroke) {}
    fn fill_ellipse(&mut self, r: RectF, b: &Brush) {
        self.dots.push((r, b.clone()));
    }
    fn stroke_ellipse(&mut self, _: RectF, _: &Stroke) {}
    fn fill_path(&mut self, _: &Path, _: &Brush) {
        self.paths += 1;
    }
    fn stroke_path(&mut self, _: &Path, _: &Stroke) {
        self.paths += 1;
    }
    fn draw_line(&mut self, a: PointF, b: PointF, s: &Stroke) {
        self.lines.push((a, b, s.clone()));
    }
    fn draw_text(&mut self, text: &str, r: RectF, _: &TextStyle) {
        self.texts.push((text.to_string(), r));
    }
    fn measure_text(&mut self, text: &str, _: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * 8.0, 16.0)
    }
    fn image_size(&mut self, image: &Image) -> Option<SizeF> {
        matches!(image.source(), ImageSource::Encoded(b) if b.starts_with(b"\x89PNG")).then(|| SizeF::new(10.0, 10.0))
    }
    fn draw_image(&mut self, _: &Image, _: RectF, _: RectF, _: f32) {
        self.images += 1;
    }
}

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let f = ui.add_root(Form::new("teste", 800.0, 600.0));
    let _ = ui.set_prop(f, "padding", 0i64);
    let _ = ui.show(f);
    (ui, f)
}

fn make(ui: &mut Ui, f: ComponentId, class: &str, r: (f32, f32, f32, f32)) -> ComponentId {
    let id = ui.create(class, Some(f)).unwrap_or_else(|e| panic!("{class}: {e:?}"));
    ui.control_mut(id).unwrap().set_rect(r.0, r.1, r.2, r.3);
    ui.layout();
    id
}

fn paint(ui: &mut Ui, f: ComponentId) -> Probe {
    let mut p = Probe::default();
    ui.layout();
    ui.paint(f, &mut p);
    p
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
    ui.key_down(f, KeyEvent { key: k, ..Default::default() });
    ui.key_up(f, KeyEvent { key: k, ..Default::default() });
    ui.process_events();
}

fn wheel(ui: &mut Ui, f: ComponentId, x: f32, y: f32, dy: f32) {
    ui.wheel(f, WheelEvent { position: PointF::new(x, y), delta: PointF::new(0.0, dy), ..Default::default() });
    ui.process_events();
}

fn log(ui: &mut Ui, id: ComponentId, event: &str) -> Rc<RefCell<Vec<String>>> {
    let l = Rc::new(RefCell::new(Vec::new()));
    let c = l.clone();
    ui.on(id, event, move |_, _, args| {
        c.borrow_mut().push(match args {
            EventArgs::Text(t) => t.clone(),
            EventArgs::List(items) => items.join(";"),
            EventArgs::Value(PropValue::Float(v)) => v.to_string(),
            EventArgs::Value(PropValue::Int(v)) => v.to_string(),
            EventArgs::Value(PropValue::Bool(v)) => v.to_string(),
            other => format!("{other:?}"),
        })
    });
    l
}

fn set(ui: &mut Ui, id: ComponentId, name: &str, v: impl Into<PropValue>) {
    ui.set_prop(id, name, v).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    ui.process_events();
}

fn list(items: &[&str]) -> PropValue {
    PropValue::List(items.iter().map(|s| s.to_string()).collect())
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

fn state(ui: &Ui, id: ComponentId) -> String {
    match ui.get_prop(id, "state") {
        Ok(PropValue::Enum(s)) => s.to_string(),
        other => panic!("state: {other:?}"),
    }
}

/// Avança o relógio com pinturas no meio: o controle ainda pede quadros?
fn still_animating(ui: &mut Ui, f: ComponentId) -> bool {
    for _ in 0..3 {
        paint(ui, f);
        ui.advance(2.0);
    }
    paint(ui, f);
    ui.needs_repaint() || ui.next_wake().is_some()
}

// ===========================================================================
// Escolhas
// ===========================================================================

#[test]
fn check_box_goes_through_the_three_states_only_when_allowed() {
    let (mut ui, f) = setup();
    let c = make(&mut ui, f, "CheckBox", (0.0, 0.0, 120.0, 24.0));
    let changes = log(&mut ui, c, "on_change");
    // Sem `allow_grayed`, como sempre foi: dois estados.
    click(&mut ui, f, 10.0, 12.0);
    assert_eq!(state(&ui, c), "checked");
    click(&mut ui, f, 10.0, 12.0);
    assert_eq!(state(&ui, c), "unchecked");
    // O traço posto pelo código vira marcado no clique.
    set(&mut ui, c, "state", "grayed");
    assert_eq!((state(&ui, c).as_str(), flag(&ui, c, "checked"), flag(&ui, c, "grayed")), ("grayed", false, true));
    click(&mut ui, f, 10.0, 12.0);
    assert_eq!((state(&ui, c).as_str(), flag(&ui, c, "grayed")), ("checked", false));
    // Com ele, o clique passa pelos três.
    set(&mut ui, c, "state", "unchecked");
    set(&mut ui, c, "allow_grayed", true);
    changes.borrow_mut().clear();
    let mut seen = Vec::new();
    for _ in 0..3 {
        click(&mut ui, f, 10.0, 12.0);
        seen.push(state(&ui, c));
    }
    seen.sort();
    assert_eq!(seen, ["checked", "grayed", "unchecked"]);
    assert_eq!(changes.borrow().len(), 3);
    // Marcar pelo código tira o traço.
    set(&mut ui, c, "state", "grayed");
    set(&mut ui, c, "checked", true);
    assert_eq!(state(&ui, c), "checked");
}

#[test]
fn radio_group_skips_the_disabled_option() {
    let (mut ui, f) = setup();
    let g = make(&mut ui, f, "RadioGroup", (0.0, 0.0, 200.0, 140.0));
    set(&mut ui, g, "items", list(&["A", "B", "C"]));
    set(&mut ui, g, "disabled_items", list(&["1"]));
    set(&mut ui, g, "item_index", 0i64);
    paint(&mut ui, f);
    ui.set_focus(g);
    key(&mut ui, f, Key::Down);
    assert_eq!(num(&ui, g, "item_index"), 2.0, "a seta parou na desligada");
    key(&mut ui, f, Key::Up);
    assert_eq!(num(&ui, g, "item_index"), 0.0);
    // O clique em qualquer altura do grupo nunca escolhe a desligada.
    for y in (0..140).step_by(6) {
        click(&mut ui, f, 30.0, y as f32);
        assert_ne!(num(&ui, g, "item_index"), 1.0, "o clique em {y} escolheu a desligada");
    }
    assert_eq!(num(&ui, g, "item_index"), 2.0, "as ligadas seguem escolhendo");
}

#[test]
fn rating_tells_the_note_under_the_pointer() {
    let (mut ui, f) = setup();
    let r = make(&mut ui, f, "Rating", (0.0, 0.0, 200.0, 40.0));
    paint(&mut ui, f);
    let before = num(&ui, r, "value");
    let hovers = log(&mut ui, r, "on_hover");
    for x in 1..120 {
        ui.pointer_move(f, pe(x as f32, 20.0));
    }
    ui.pointer_move(f, pe(500.0, 400.0));
    ui.process_events();
    let seen: Vec<f64> = hovers.borrow().iter().map(|v| v.parse().unwrap()).collect();
    assert!(seen.len() >= 3, "{seen:?}");
    assert!(seen.windows(2).all(|w| w[0] != w[1]), "a mesma nota saiu duas vezes: {seen:?}");
    assert_eq!(seen.last(), Some(&0.0), "ao sair, 0");
    assert_eq!(num(&ui, r, "value"), before, "passar o mouse não muda a nota");
}

#[test]
fn range_slider_wheel_needs_focus_and_shift_tab_enters_by_the_high_end() {
    let (mut ui, f) = setup();
    let s = make(&mut ui, f, "RangeSlider", (0.0, 0.0, 300.0, 40.0));
    let after = make(&mut ui, f, "Edit", (0.0, 60.0, 100.0, 30.0));
    set(&mut ui, s, "low", 20.0);
    set(&mut ui, s, "high", 80.0);
    paint(&mut ui, f);
    wheel(&mut ui, f, 150.0, 20.0, 1.0);
    assert_eq!((num(&ui, s, "low"), num(&ui, s, "high")), (20.0, 80.0), "sem foco, a roda é da página");
    ui.set_focus(after);
    ui.focus_next(f, false);
    assert_eq!(ui.focused(f), Some(s));
    key(&mut ui, f, Key::Right);
    assert_eq!(num(&ui, s, "low"), 20.0, "Shift+Tab entra pela ponta de cima");
    let high = num(&ui, s, "high");
    assert!(high > 80.0);
    wheel(&mut ui, f, 150.0, 20.0, 1.0);
    assert_ne!(num(&ui, s, "high"), high, "com foco, a roda move a ponta ativa");
    assert_eq!(num(&ui, s, "low"), 20.0);
}

#[test]
fn indeterminate_progress_bar_moves_and_stops_when_turned_off() {
    let (mut ui, f) = setup();
    let p = make(&mut ui, f, "ProgressBar", (0.0, 0.0, 200.0, 8.0));
    set(&mut ui, p, "value", 100.0);
    assert!(!still_animating(&mut ui, f), "desligada, não gasta quadro");
    set(&mut ui, p, "indeterminate", true);
    let at = |ui: &mut Ui| paint(ui, f).fills.last().map(|(r, _)| (r.x, r.width)).unwrap();
    let a = at(&mut ui);
    ui.advance(0.3);
    let b = at(&mut ui);
    assert_ne!(a.0, b.0, "o trecho não andou");
    assert!(b.1 < 200.0, "o `value` não conta");
    assert!(still_animating(&mut ui, f));
    set(&mut ui, p, "indeterminate", false);
    assert!(!still_animating(&mut ui, f));
}

#[test]
fn list_box_finds_the_item_by_typing() {
    let (mut ui, f) = setup();
    let l = make(&mut ui, f, "ListBox", (0.0, 0.0, 200.0, 200.0));
    set(&mut ui, l, "items", list(&["Ana", "Bruno", "Bárbara", "Carlos", "Ágata"]));
    set(&mut ui, l, "item_index", 0i64);
    ui.set_focus(l);
    key(&mut ui, f, Key::Char('b'));
    assert_eq!(num(&ui, l, "item_index"), 1.0);
    // Mais uma letra continua a busca (sem acento e sem caixa)...
    key(&mut ui, f, Key::Char('A'));
    assert_eq!(num(&ui, l, "item_index"), 2.0);
    // ... e, depois de uma pausa, começa outra; a mesma letra repetida anda pelos que começam por ela.
    ui.advance(3.0);
    key(&mut ui, f, Key::Char('a'));
    assert_eq!(num(&ui, l, "item_index"), 4.0);
    key(&mut ui, f, Key::Char('a'));
    assert_eq!(num(&ui, l, "item_index"), 0.0);
}

#[test]
fn list_box_drag_selects_only_when_asked() {
    let (mut ui, f) = setup();
    let l = make(&mut ui, f, "ListBox", (0.0, 0.0, 200.0, 200.0));
    set(&mut ui, l, "items", list(&["A", "B", "C", "D", "E"]));
    set(&mut ui, l, "item_height", 30.0);
    set(&mut ui, l, "multi_select", true);
    paint(&mut ui, f);
    let drag = |ui: &mut Ui| {
        ui.pointer_move(f, pe(50.0, 45.0));
        ui.pointer_down(f, pe(50.0, 45.0));
        ui.pointer_move(f, pe(50.0, 80.0));
        ui.pointer_move(f, pe(50.0, 110.0));
        ui.pointer_up(f, pe(50.0, 110.0));
        ui.process_events();
        ui.get::<ListBox>(l).unwrap().selected_texts().join(";")
    };
    assert_eq!(drag(&mut ui), "B", "desligado, como sempre foi");
    set(&mut ui, l, "drag_select", true);
    assert_eq!(drag(&mut ui), "B;C;D");
}

#[test]
fn big_lists_give_the_screen_reader_only_what_is_visible() {
    let (mut ui, f) = setup();
    for class in ["ListBox", "ListView"] {
        let l = make(&mut ui, f, class, (0.0, 0.0, 200.0, 200.0));
        let many = |n: usize| match class {
            "ListBox" => PropValue::List((0..n).map(|i| format!("Item {i}")).collect()),
            _ => PropValue::String(format!("[{}]", (0..n).map(|i| format!("{{\"title\":\"Item {i}\"}}")).collect::<Vec<_>>().join(","))),
        };
        set(&mut ui, l, "items", many(200_000));
        paint(&mut ui, f);
        let items = ui.access_items(l);
        assert!((3..200).contains(&items.len()), "{class}: {} itens", items.len());
        assert!(items[0].row.is_some(), "{class}: sem a posição na lista inteira");
        // O item da janela visível aciona a linha certa.
        assert!(ui.access_action(l, 2, ItemAction::Click), "{class}");
        assert_eq!(num(&ui, l, "item_index"), 2.0, "{class}");
        // A lista comum segue inteira (a automação acha o item pelo nome).
        set(&mut ui, l, "items", many(500));
        assert_eq!(ui.access_items(l).len(), 500, "{class}");
        let _ = ui.free(l);
    }
}

#[test]
fn long_group_title_stays_inside_the_frame() {
    let (mut ui, f) = setup();
    let g = make(&mut ui, f, "GroupBox", (0.0, 0.0, 120.0, 80.0));
    set(&mut ui, g, "caption", "Um título muito mais comprido do que o grupo");
    let p = paint(&mut ui, f);
    let (_, r) = p.texts.iter().find(|(t, _)| t.starts_with("Um título")).expect("sem título");
    assert!(r.right() <= 120.0, "o título vai até {}", r.right());
}

#[test]
fn switch_animation_ends() {
    let (mut ui, f) = setup();
    let s = make(&mut ui, f, "Switch", (0.0, 0.0, 60.0, 30.0));
    paint(&mut ui, f);
    click(&mut ui, f, 20.0, 15.0);
    assert!(flag(&ui, s, "checked"));
    paint(&mut ui, f);
    assert!(ui.needs_repaint() || ui.next_wake().is_some(), "a animação não começou");
    ui.pointer_move(f, pe(500.0, 400.0));
    assert!(!still_animating(&mut ui, f), "o Switch parado continua pedindo quadros");
}

#[test]
fn image_that_does_not_open_tells_once() {
    let (mut ui, f) = setup();
    ui.put_resource("boa.png", b"\x89PNG....".to_vec());
    ui.put_resource("estragada.png", b"nada".to_vec());
    let i = make(&mut ui, f, "Image", (0.0, 0.0, 100.0, 100.0));
    let errors = log(&mut ui, i, "on_error");
    let turn = |ui: &mut Ui| {
        let p = paint(ui, f);
        ui.process_posted();
        ui.process_events();
        p.images
    };
    // Sem imagem não é erro.
    assert_eq!(turn(&mut ui), 0);
    set(&mut ui, i, "image", "sumiu.png");
    for _ in 0..3 {
        turn(&mut ui);
    }
    assert_eq!(*errors.borrow(), ["sumiu.png"], "uma vez por imagem");
    set(&mut ui, i, "image", "estragada.png");
    turn(&mut ui);
    assert_eq!(*errors.borrow(), ["sumiu.png", "estragada.png"]);
    // A reserva entra no lugar, e a boa não avisa.
    set(&mut ui, i, "fallback_image", "boa.png");
    assert_eq!(turn(&mut ui), 1);
    set(&mut ui, i, "image", "boa.png");
    assert_eq!(turn(&mut ui), 1);
    assert_eq!(errors.borrow().len(), 2);
    // Voltar à que falhou avisa de novo.
    set(&mut ui, i, "image", "sumiu.png");
    turn(&mut ui);
    assert_eq!(errors.borrow().len(), 3);
}

// ===========================================================================
// Quasar
// ===========================================================================

#[test]
fn inner_loading_is_born_off_and_only_blocks_while_showing() {
    let (mut ui, f) = setup();
    let b = make(&mut ui, f, "Button", (0.0, 0.0, 200.0, 100.0));
    let clicks = log(&mut ui, b, "on_click");
    let l = ui.create("InnerLoading", Some(f)).unwrap();
    ui.layout();
    assert!(!flag(&ui, l, "showing"), "nasce desligado");
    click(&mut ui, f, 50.0, 50.0);
    assert_eq!(clicks.borrow().len(), 1, "desligado, o clique passa");
    set(&mut ui, l, "showing", true);
    click(&mut ui, f, 50.0, 50.0);
    assert_eq!(clicks.borrow().len(), 1, "ligado, segura o clique");
    set(&mut ui, l, "showing", false);
    click(&mut ui, f, 50.0, 50.0);
    assert_eq!(clicks.borrow().len(), 2);
}

#[test]
fn knob_and_option_group_take_the_edge_keys() {
    let (mut ui, f) = setup();
    let k = make(&mut ui, f, "Knob", (0.0, 0.0, 100.0, 100.0));
    set(&mut ui, k, "value", 50.0);
    ui.set_focus(k);
    let step = num(&ui, k, "step").max(1.0);
    key(&mut ui, f, Key::PageUp);
    assert_eq!(num(&ui, k, "value"), 50.0 + 10.0 * step);
    key(&mut ui, f, Key::PageDown);
    assert_eq!(num(&ui, k, "value"), 50.0);
    key(&mut ui, f, Key::End);
    assert_eq!(num(&ui, k, "value"), num(&ui, k, "max"));
    key(&mut ui, f, Key::Home);
    assert_eq!(num(&ui, k, "value"), num(&ui, k, "min"));

    let g = make(&mut ui, f, "OptionGroup", (0.0, 120.0, 220.0, 110.0));
    set(&mut ui, g, "item_index", 1i64);
    paint(&mut ui, f);
    ui.set_focus(g);
    key(&mut ui, f, Key::End);
    assert_eq!(num(&ui, g, "item_index"), 2.0);
    key(&mut ui, f, Key::Home);
    assert_eq!(num(&ui, g, "item_index"), 0.0);
    // O leitor de tela vê cada opção.
    let items = ui.access_items(g);
    assert_eq!(items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Pequeno", "Médio", "Grande"]);
    assert_eq!(items.iter().map(|i| i.checked).collect::<Vec<_>>(), [Some(true), Some(false), Some(false)]);
    assert!(items.iter().all(|i| i.role == ItemRole::Radio));
    assert!(ui.access_action(g, 1, ItemAction::Click));
    assert_eq!(num(&ui, g, "item_index"), 1.0);
    set(&mut ui, g, "kind", "checkbox");
    assert!(ui.access_items(g).iter().all(|i| i.role == ItemRole::CheckBox));
}

#[test]
fn slide_item_reaches_both_actions_by_the_keyboard() {
    let (mut ui, f) = setup();
    let s = make(&mut ui, f, "SlideItem", (0.0, 0.0, 300.0, 60.0));
    set(&mut ui, s, "left_text", "Arquivar");
    set(&mut ui, s, "right_text", "Excluir");
    let (left, right) = (log(&mut ui, s, "on_left"), log(&mut ui, s, "on_right"));
    paint(&mut ui, f);
    ui.set_focus(s);
    assert_eq!(ui.focused(f), Some(s), "a linha não aceita o foco");
    key(&mut ui, f, Key::Right);
    assert!(left.borrow().is_empty(), "a seta só mostra a ação");
    key(&mut ui, f, Key::Enter);
    assert_eq!((left.borrow().len(), right.borrow().len()), (1, 0));
    key(&mut ui, f, Key::Left);
    key(&mut ui, f, Key::Escape);
    key(&mut ui, f, Key::Left);
    key(&mut ui, f, Key::Enter);
    assert_eq!((left.borrow().len(), right.borrow().len()), (1, 1));
    // E pelo leitor de tela, um botão por ação.
    let names: Vec<String> = ui.access_items(s).iter().map(|i| i.name.clone()).collect();
    assert_eq!(names, ["Arquivar", "Excluir"]);
    assert!(ui.access_action(s, 1, ItemAction::Click));
    ui.process_events();
    assert_eq!(right.borrow().len(), 2);
}

#[test]
fn uploader_tells_which_file_left() {
    let (mut ui, f) = setup();
    let u = make(&mut ui, f, "Uploader", (0.0, 0.0, 300.0, 240.0));
    set(&mut ui, u, "files", list(&["a.txt", "b.txt", "c.txt"]));
    paint(&mut ui, f);
    let removed = log(&mut ui, u, "on_remove");
    // O x do primeiro arquivo está no canto direito, embaixo do cabeçalho.
    'found: for y in (60..140).step_by(4) {
        for x in (200..300).step_by(6) {
            click(&mut ui, f, x as f32, y as f32);
            if !removed.borrow().is_empty() {
                break 'found;
            }
        }
    }
    assert_eq!(*removed.borrow(), ["a.txt"]);
    assert_eq!(ui.get::<Uploader>(u).unwrap().files, ["b.txt", "c.txt"]);
}

#[test]
fn chat_bubble_initials_skip_the_emoji() {
    let (mut ui, f) = setup();
    let b = make(&mut ui, f, "ChatBubble", (0.0, 0.0, 300.0, 90.0));
    for (author, shown) in [("🎉 Ana Souza", "AS"), ("Ana", "A"), ("🎉", "🎉")] {
        set(&mut ui, b, "author", author);
        let p = paint(&mut ui, f);
        assert!(p.has(shown), "{author}: {:?}", p.texts);
    }
    let named = paint(&mut ui, f).paths;
    set(&mut ui, b, "author", "");
    assert!(paint(&mut ui, f).paths > named, "sem nome, o círculo ficou vazio");
}

#[test]
fn markup_table_warns_about_bad_rows() {
    let (mut ui, f) = setup();
    let t = make(&mut ui, f, "MarkupTable", (0.0, 0.0, 400.0, 200.0));
    // Pelo código do app o JSON estragado pode ser recusado na gravação ou guardado: nos dois casos
    // há aviso (o erro, ou o texto no designer), nunca silêncio.
    let refused = ui.set_prop(t, "rows", "[[\"a\", ").is_err();
    ui.set_design_mode(true);
    let p = paint(&mut ui, f);
    assert!(refused || p.texts.iter().any(|(t, _)| t.contains("JSON")), "{:?}", p.texts);
}

// ===========================================================================
// Instrumentos
// ===========================================================================

#[test]
fn gauges_show_the_chosen_decimals_and_unit() {
    let (mut ui, f) = setup();
    for (class, value, before, after) in [
        ("Thermometer", 36.55, None, "36,55"),
        ("TankLevel", 41.25, Some("41%"), "41,25%"),
        ("Silo", 41.25, Some("41%"), "41,25%"),
        ("FlowMeter", 12.25, None, "12,25 m³/h"),
    ] {
        let id = make(&mut ui, f, class, (0.0, 0.0, 160.0, 240.0));
        set(&mut ui, id, "value", value);
        if let Some(t) = before {
            let p = paint(&mut ui, f);
            assert!(p.has(t), "{class} mudou sem ninguém pedir: {:?}", p.texts);
        }
        set(&mut ui, id, "decimals", 2i64);
        set(&mut ui, id, "decimal_point", true);
        let p = paint(&mut ui, f);
        let wanted = after.replace(',', ".");
        assert!(p.texts.iter().any(|(t, _)| t.starts_with(&wanted)), "{class}: {:?}", p.texts);
        let _ = ui.free(id);
    }
    let silo = make(&mut ui, f, "Silo", (0.0, 0.0, 160.0, 240.0));
    for (n, v) in [("min", 10.0), ("max", 60.0), ("value", 35.0)] {
        set(&mut ui, silo, n, v);
    }
    set(&mut ui, silo, "unit", " t");
    let half = paint(&mut ui, f);
    assert!(half.has("35 t"), "{:?}", half.texts);
}

#[test]
fn thermometer_goes_red_from_the_limit_on() {
    let (mut ui, f) = setup();
    let t = make(&mut ui, f, "Thermometer", (0.0, 0.0, 80.0, 240.0));
    let danger = ui.theme().color("danger");
    set(&mut ui, t, "min", -20.0);
    set(&mut ui, t, "max", 100.0);
    set(&mut ui, t, "value", 70.0);
    assert!(!paint(&mut ui, f).filled_with(danger));
    set(&mut ui, t, "alarm_above", 60.0);
    assert!(paint(&mut ui, f).filled_with(danger));
    assert!(!flag(&ui, t, "alarm"), "piscar é do app");
    set(&mut ui, t, "value", 50.0);
    let p = paint(&mut ui, f);
    assert!(!p.filled_with(danger));
    assert!(p.lines.iter().any(|(_, _, s)| s.width == 3.0), "sem a faixa vermelha na escala");
}

#[test]
fn inverted_scale_is_read_in_order_and_shown_in_the_designer() {
    let (mut ui, f) = setup();
    for class in ["Manometer", "Thermometer", "TankLevel", "Silo", "FlowMeter"] {
        let id = make(&mut ui, f, class, (0.0, 0.0, 160.0, 240.0));
        set(&mut ui, id, "min", 50.0);
        set(&mut ui, id, "max", 10.0);
        assert!(!paint(&mut ui, f).has("min ≥ max"), "{class}: o aviso é só do designer");
        ui.set_design_mode(true);
        assert!(paint(&mut ui, f).has("min ≥ max"), "{class}: sem aviso");
        set(&mut ui, id, "min", 0.0);
        assert!(!paint(&mut ui, f).has("min ≥ max"), "{class}");
        ui.set_design_mode(false);
        let _ = ui.free(id);
    }
}

#[test]
fn seven_segment_colon_takes_no_digit_and_b_is_not_8() {
    let (mut ui, f) = setup();
    let s = make(&mut ui, f, "SevenSegment", (0.0, 0.0, 240.0, 60.0));
    set(&mut ui, s, "digits", 4i64);
    let color = ui.get::<SevenSegment>(s).unwrap().color;
    let lit = |ui: &mut Ui, text: &str| {
        set(ui, s, "text", text);
        let p = paint(ui, f);
        let on = |v: &[(RectF, Brush)]| v.iter().filter(|(_, b)| *b == Brush::Solid(color)).count();
        (on(&p.fills), on(&p.dots))
    };
    let plain = lit(&mut ui, "1230");
    let clock = lit(&mut ui, "12:30");
    assert_eq!(clock.0, plain.0, "os dois-pontos tiraram um dígito");
    assert_eq!(clock.1, plain.1 + 2, "os dois pontos não acenderam");
    assert_ne!(lit(&mut ui, "b"), lit(&mut ui, "8"));
    assert_ne!(lit(&mut ui, "d"), lit(&mut ui, "0"));
}

#[test]
fn valve_default_state_is_the_one_it_is_born_with() {
    let (mut ui, f) = setup();
    let v = make(&mut ui, f, "Valve", (0.0, 0.0, 60.0, 60.0));
    assert_eq!(state(&ui, v), "open");
    assert!(ValveState::default() == ValveState::Open);
}

#[test]
fn theme_can_change_the_colors_of_the_parts() {
    let (mut ui, f) = setup();
    make(&mut ui, f, "SevenSegment", (0.0, 0.0, 240.0, 60.0));
    make(&mut ui, f, "Conveyor", (0.0, 80.0, 240.0, 60.0));
    let mine = Color::rgb(1, 2, 3);
    assert!(!paint(&mut ui, f).filled_with(mine));
    let mut theme = ui.theme().clone();
    for name in ["display_background", "conveyor_belt"] {
        theme.colors.insert(name.into(), mine);
    }
    ui.set_theme(theme);
    let p = paint(&mut ui, f);
    assert_eq!(p.fills.iter().filter(|(_, b)| *b == Brush::Solid(mine)).count(), 2);
}

/// As cores dos controles de mídia também são do tema, com a de sempre como reserva.
#[test]
fn theme_can_change_the_colors_of_the_media_controls() {
    let (mut ui, f) = setup();
    let button = make(&mut ui, f, "RecordButton", (20.0, 20.0, 80.0, 80.0));
    set(&mut ui, button, "recording", true);
    let (record, mine) = (Color::rgb(0xEF, 0x44, 0x44), Color::rgb(1, 2, 3));
    assert!(paint(&mut ui, f).filled_with(record));
    let mut theme = ui.theme().clone();
    theme.colors.insert("record".into(), mine);
    ui.set_theme(theme);
    let p = paint(&mut ui, f);
    assert!(p.filled_with(mine) && !p.filled_with(record));
}

// ===========================================================================
// Componentes
// ===========================================================================

#[test]
fn disabled_control_shows_its_hint_and_takes_no_click() {
    let (mut ui, f) = setup();
    let b = make(&mut ui, f, "Button", (0.0, 0.0, 100.0, 40.0));
    let clicks = log(&mut ui, b, "on_click");
    set(&mut ui, b, "hint", "Escolha um cliente antes");
    set(&mut ui, b, "enabled", false);
    paint(&mut ui, f);
    ui.pointer_move(f, pe(50.0, 20.0));
    ui.advance(5.0);
    assert_eq!(ui.visible_hint(f).map(|h| h.0).as_deref(), Some("Escolha um cliente antes"));
    click(&mut ui, f, 50.0, 20.0);
    assert!(clicks.borrow().is_empty());
}

#[test]
fn grid_columns_can_have_their_own_widths() {
    let (mut ui, f) = setup();
    let g = make(&mut ui, f, "GridLayout", (0.0, 0.0, 420.0, 300.0));
    set(&mut ui, g, "padding", 0i64);
    set(&mut ui, g, "gap", 20.0);
    set(&mut ui, g, "columns", 2i64);
    let cells: Vec<ComponentId> = (0..3).map(|_| ui.create("Label", Some(g)).unwrap()).collect();
    ui.control_mut(cells[2]).unwrap().set_column_span(2);
    let place = |ui: &mut Ui| {
        ui.layout();
        cells.iter().map(|&c| ui.bounds(c).map(|r| (r.x, r.width)).unwrap()).collect::<Vec<_>>()
    };
    assert_eq!(place(&mut ui), [(0.0, 200.0), (220.0, 200.0), (0.0, 420.0)], "sem as larguras, iguais");
    set(&mut ui, g, "column_widths", "120;0");
    assert_eq!(place(&mut ui), [(0.0, 120.0), (140.0, 280.0), (0.0, 420.0)]);
    // Sem o `columns`, uma coluna por número.
    set(&mut ui, g, "columns", 0i64);
    set(&mut ui, g, "column_widths", "50;0;100");
    ui.control_mut(cells[2]).unwrap().set_column_span(1);
    assert_eq!(place(&mut ui), [(0.0, 50.0), (70.0, 230.0), (320.0, 100.0)]);
    // As fixas maiores que a grade não dão largura negativa às outras.
    set(&mut ui, g, "column_widths", "900;0");
    assert!(place(&mut ui).iter().all(|(_, w)| *w >= 0.0));
}

#[test]
fn auto_size_frame_takes_the_height_of_its_form() {
    let (mut ui, f) = setup();
    let frame = make(&mut ui, f, "Frame", (0.0, 0.0, 300.0, 40.0));
    ui.control_mut(frame).unwrap().set_align(Align::Top).set_auto_size(true).set_padding([0.0; 4]);
    // O form de dentro entra como no gerador: `client`, dentro do frame.
    let inner = ui.add(Layout::default(), frame);
    ui.control_mut(inner).unwrap().set_align(Align::Client).set_padding([0.0, 5.0, 0.0, 5.0]);
    let row = |ui: &mut Ui, h: f32| {
        let p = ui.add(Panel::default(), inner);
        ui.control_mut(p).unwrap().set_height(h).set_align(Align::Top);
        p
    };
    row(&mut ui, 30.0);
    let second = row(&mut ui, 50.0);
    let height = |ui: &mut Ui| {
        ui.update_layout();
        ui.bounds(frame).unwrap().height
    };
    assert_eq!(height(&mut ui), 90.0);
    // Uma mudança lá dentro refaz a altura do frame.
    ui.control_mut(second).unwrap().set_height(100.0);
    assert_eq!(height(&mut ui), 140.0);
    ui.set_prop(second, "visible", false).unwrap();
    assert_eq!(height(&mut ui), 40.0);
    // Um controle solto conta até a borda de baixo dele.
    let loose = make(&mut ui, inner, "Button", (10.0, 60.0, 80.0, 30.0));
    assert_eq!(height(&mut ui), 95.0);
    let _ = ui.free(loose);
    assert_eq!(height(&mut ui), 40.0);
}

/// O resto das faixas (o N7): o que o código grava fora da faixa vai para dentro dela.
#[test]
fn values_out_of_range_by_code_come_back_inside() {
    let (mut ui, f) = setup();
    let combo = make(&mut ui, f, "ComboBox", (0.0, 0.0, 200.0, 30.0));
    set(&mut ui, combo, "items", list(&["A", "B"]));
    let _ = ui.set_prop(combo, "item_index", i64::MAX);
    ui.set_focus(combo);
    for k in [Key::Down, Key::Up, Key::PageDown, Key::End] {
        key(&mut ui, f, k);
    }
    assert!((-1.0..2.0).contains(&num(&ui, combo, "item_index")));
    let _ = ui.free(combo);

    // A última aba à vista, liberada: a vizinha aparece.
    let tabs = make(&mut ui, f, "TabControl", (0.0, 0.0, 300.0, 200.0));
    let pages: Vec<ComponentId> = (0..3).map(|_| ui.create("TabItem", Some(tabs)).unwrap()).collect();
    set(&mut ui, tabs, "tab_index", 2i64);
    let _ = ui.free(pages[2]);
    ui.process_events();
    paint(&mut ui, f);
    assert_eq!(num(&ui, tabs, "tab_index"), 1.0);
    assert!(ui.control(pages[1]).unwrap().visible(), "ficou sem página à vista");
    let _ = ui.free(tabs);

    // A divisória com o mínimo negativo não passa da borda.
    let split = make(&mut ui, f, "Splitter", (0.0, 0.0, 6.0, 100.0));
    let _ = ui.set_prop(split, "min_size", -500.0);
    assert!(num(&ui, split, "min_size") >= 0.0);
    let _ = ui.free(split);

    // Os pontos de parada que não são altura ficam de fora.
    let mut sheet = BottomSheet::default();
    sheet.detents = "NaN;-3;0;0.5;200;inf".into();
    assert_eq!(sheet.detent_heights(600.0), [200.0, 300.0]);

    let ring = make(&mut ui, f, "ProgressCircle", (0.0, 0.0, 60.0, 60.0));
    for (min, max) in [(100.0, 0.0), (5.0, 5.0)] {
        set(&mut ui, ring, "min", min);
        set(&mut ui, ring, "max", max);
        let done = ui.get::<ProgressCircle>(ring).unwrap().fraction();
        assert!((0.0..=1.0).contains(&done));
        paint(&mut ui, f);
    }
    let _ = ui.free(ring);

    let otp = make(&mut ui, f, "OtpInput", (0.0, 0.0, 300.0, 50.0));
    set(&mut ui, otp, "length", 4i64);
    set(&mut ui, otp, "text", "123456789");
    assert_eq!(ui.get_prop(otp, "text"), Ok(PropValue::from("1234")));
    let _ = ui.free(otp);

    // O aviso com prazo negativo é recusado.
    let toasts = make(&mut ui, f, "ToastStack", (0.0, 0.0, 300.0, 300.0));
    assert!(ui.invoke(toasts, "show", &["Título".into(), "Texto".into(), "info".into(), (-5i64).into()]).is_err());
    let _ = ui.set_prop(toasts, "max_visible", -3i64);
    assert!(num(&ui, toasts, "max_visible") >= 0.0);
    let _ = ui.free(toasts);

    // O passo conta do `min`, e a ponta fora do passo não passa do `max`.
    let knob = make(&mut ui, f, "Knob", (0.0, 0.0, 100.0, 100.0));
    for (n, v) in [("min", 0.5), ("max", 3.0), ("step", 1.0), ("value", 0.5)] {
        set(&mut ui, knob, n, v);
    }
    ui.set_focus(knob);
    key(&mut ui, f, Key::Up);
    assert_eq!(num(&ui, knob, "value"), 1.5);
    for _ in 0..5 {
        key(&mut ui, f, Key::Up);
    }
    assert!(num(&ui, knob, "value") <= 3.0);
    let _ = ui.free(knob);

    let compass = ui.create("Compass", Some(f)).unwrap();
    let _ = ui.set_prop(compass, "heading", f64::MAX);
    paint(&mut ui, f);
    let gauge = make(&mut ui, f, "Gauge", (0.0, 0.0, 100.0, 100.0));
    let _ = ui.set_prop(gauge, "decimals", i64::MAX);
    paint(&mut ui, f);
}
