//! Os avisos (Snackbar, ToastStack, Banner, EmptyState), os indicadores (Badge, Avatar, Gauge,
//! Timeline) e a navegação (Breadcrumb, Stepper, PageControl, DirectionPad, Joystick): o prazo que
//! vence pelo Rust, o clique que só vale apertado e solto no mesmo lugar, o teclado e o que cabe
//! no controle. Os casos vêm da auditoria do lote visuais-feedback (10/12).

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

/// Guarda os textos desenhados (no sistema do controle: a tela de teste não translada).
#[derive(Default)]
struct Probe {
    texts: Vec<(String, RectF)>,
    /// Os textos desenhados com quebra de linha.
    wrapped: Vec<String>,
}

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
    fn draw_text(&mut self, text: &str, r: RectF, style: &TextStyle) {
        self.texts.push((text.to_string(), r));
        if style.wrap {
            self.wrapped.push(text.to_string());
        }
    }
    fn measure_text(&mut self, text: &str, _: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * 8.0, 16.0)
    }
}

impl Probe {
    fn text(&self, s: &str) -> Option<RectF> {
        self.texts.iter().find(|(t, _)| t == s).map(|(_, r)| *r)
    }
}

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let f = ui.add_root(Form::new("teste", 800.0, 600.0));
    (ui, f)
}

fn place(ui: &mut Ui, id: ComponentId, x: f32, y: f32, w: f32, h: f32) {
    ui.control_mut(id).unwrap().set_rect(x, y, w, h);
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
}

/// Aperta em `from` e solta em `to`.
fn press_and_release(ui: &mut Ui, f: ComponentId, from: (f32, f32), to: (f32, f32)) {
    ui.pointer_move(f, pe(from.0, from.1));
    ui.pointer_down(f, pe(from.0, from.1));
    ui.pointer_move(f, pe(to.0, to.1));
    ui.pointer_up(f, pe(to.0, to.1));
}

fn key(ui: &mut Ui, f: ComponentId, key: Key) {
    ui.key_down(f, KeyEvent { key, ..Default::default() });
    ui.key_up(f, KeyEvent { key, ..Default::default() });
}

fn key_down(ui: &mut Ui, f: ComponentId, key: Key) {
    ui.key_down(f, KeyEvent { key, ..Default::default() });
}

fn key_up(ui: &mut Ui, f: ComponentId, key: Key) {
    ui.key_up(f, KeyEvent { key, ..Default::default() });
}

fn log(ui: &mut Ui, id: ComponentId, event: &str) -> Rc<RefCell<Vec<String>>> {
    let l = Rc::new(RefCell::new(Vec::new()));
    let c = l.clone();
    ui.on(id, event, move |_, _, args| {
        c.borrow_mut().push(match args {
            EventArgs::Text(t) => t.clone(),
            EventArgs::Value(PropValue::String(s)) => s.clone(),
            EventArgs::Value(PropValue::Int(i)) => i.to_string(),
            EventArgs::Value(v) => format!("{v:?}"),
            other => format!("{other:?}"),
        })
    });
    l
}

/// Pinta a cada 1/60 s por `seconds`: o relógio anda e os timers rodam.
fn run(ui: &mut Ui, f: ComponentId, seconds: f64) {
    for _ in 0..(seconds * 60.0).ceil() as usize {
        ui.advance(1.0 / 60.0);
        paint(ui, f);
    }
}

fn active(ui: &Ui, id: ComponentId) -> bool {
    matches!(ui.get_prop(id, "active"), Ok(PropValue::Bool(true)))
}

fn can_focus(ui: &Ui, id: ComponentId) -> bool {
    ui.control(id).unwrap().can_focus()
}

// ===========================================================================
// Snackbar
// ===========================================================================

#[test]
fn snackbar_shown_from_rust_closes_on_time_and_the_queue_moves() {
    let (mut ui, f) = setup();
    let s = ui.add(Snackbar::default(), f);
    place(&mut ui, s, 200.0, 520.0, 360.0, 48.0);
    let closes = log(&mut ui, s, "on_close");
    paint(&mut ui, f);
    // O caminho que a doc ensina: `show` pelo Rust (antes, o timer nunca era agendado).
    ui.get_mut::<Snackbar>(s).unwrap().show("Salvo");
    run(&mut ui, f, 4.2);
    assert!(!active(&ui, s), "o show pelo Rust some no timeout");
    assert_eq!(closes.borrow().len(), 1);
    {
        let bar = ui.get_mut::<Snackbar>(s).unwrap();
        bar.enqueue("Um", "", None);
        bar.enqueue("Dois", "", None);
        bar.enqueue("Três", "", None);
    }
    run(&mut ui, f, 12.6);
    assert_eq!(closes.borrow().len(), 4, "as 3 da fila passam e somem");
    assert!(!active(&ui, s));
    assert!(ui.next_wake().is_none(), "sem nada na tela, nenhum relógio");
}

#[test]
fn snackbar_show_again_restarts_the_time() {
    let (mut ui, f) = setup();
    let s = ui.add(Snackbar::default(), f);
    place(&mut ui, s, 200.0, 520.0, 360.0, 48.0);
    ui.set_prop(s, "active", true).unwrap();
    run(&mut ui, f, 3.0);
    // Pelo nome (o `show` do registro) e pelo Rust: os dois recomeçam os 4 s.
    ui.invoke(s, "show", &["Outro".into()]).unwrap();
    run(&mut ui, f, 1.5);
    assert!(active(&ui, s), "mostrar de novo recomeça o prazo (pelo invoke)");
    run(&mut ui, f, 2.0);
    ui.get_mut::<Snackbar>(s).unwrap().show("Mais um");
    run(&mut ui, f, 3.0);
    assert!(active(&ui, s), "mostrar de novo recomeça o prazo (pelo Rust)");
    run(&mut ui, f, 1.2);
    assert!(!active(&ui, s));
}

#[test]
fn snackbar_helper_follows_the_form_and_long_text_wraps() {
    let (mut ui, f) = setup();
    ui.show(f).unwrap();
    let id = aylis_controls::snackbar(&mut ui, "Salvo", "Desfazer", |_| {}).unwrap();
    ui.layout();
    place(&mut ui, f, 0.0, 0.0, 1200.0, 900.0);
    ui.layout();
    let after = ui.bounds(id).unwrap();
    assert!(after.bottom() > 800.0, "acompanha o rodapé ({after:?})");
    assert!((after.center().x - 600.0).abs() < 2.0, "continua centralizado ({after:?})");
    let long = "uma mensagem comprida ".repeat(20);
    ui.get_mut::<Snackbar>(id).unwrap().show(long.clone());
    assert!(paint(&mut ui, f).wrapped.contains(&long), "o texto longo quebra");
}

#[test]
fn snackbar_action_by_keyboard_and_press_release() {
    let (mut ui, f) = setup();
    let s = ui.add(Snackbar::default(), f);
    place(&mut ui, s, 200.0, 520.0, 360.0, 48.0);
    let actions = log(&mut ui, s, "on_action");
    ui.set_prop(s, "action", "Desfazer").unwrap();
    assert!(!can_focus(&ui, s), "inativo, fora do Tab");
    ui.set_prop(s, "active", true).unwrap();
    assert!(can_focus(&ui, s), "ativo e com ação, no Tab");
    assert!(ui.set_focus(s));
    key(&mut ui, f, Key::Enter);
    assert_eq!(actions.borrow().len(), 1, "Enter aciona a ação");
    assert!(!active(&ui, s), "a ação fecha");

    // Apertar na ação e soltar fora não aciona.
    ui.set_prop(s, "active", true).unwrap();
    let p = paint(&mut ui, f);
    let r = p.text("DESFAZER").expect("o rótulo da ação");
    let at = (200.0 + r.center().x, 520.0 + r.center().y);
    press_and_release(&mut ui, f, at, (100.0, 100.0));
    assert_eq!(actions.borrow().len(), 1, "soltar fora da ação não aciona");
    assert!(active(&ui, s));
    click(&mut ui, f, at.0, at.1);
    assert_eq!(actions.borrow().len(), 2);

    // Esc fecha.
    ui.set_prop(s, "active", true).unwrap();
    ui.set_focus(s);
    key(&mut ui, f, Key::Escape);
    assert!(!active(&ui, s), "Esc fecha");
}

// ===========================================================================
// ToastStack
// ===========================================================================

fn toast_count(ui: &mut Ui, t: ComponentId) -> i64 {
    match ui.invoke(t, "count", &[]).unwrap() {
        PropValue::Int(n) => n,
        v => panic!("{v:?}"),
    }
}

fn show_toast(ui: &mut Ui, t: ComponentId, title: &str, kind: &str, ttl: i64) -> Result<PropValue, String> {
    ui.invoke(t, "show", &[title.into(), "mensagem".into(), PropValue::Enum(kind.into()), ttl.into()])
}

#[test]
fn toast_stack_dismiss_once_and_only_on_release() {
    let (mut ui, f) = setup();
    let t = ui.add(ToastStack::default(), f);
    place(&mut ui, t, 400.0, 16.0, 380.0, 560.0);
    let dismissed = log(&mut ui, t, "on_dismiss");
    show_toast(&mut ui, t, "Salvo", "success", 0).unwrap();
    let p = paint(&mut ui, f);
    let r = p.text("Salvo").unwrap();
    let at = (400.0 + r.center().x, 16.0 + r.center().y);
    // Apertar e arrastar para fora não fecha.
    press_and_release(&mut ui, f, at, (50.0, 50.0));
    assert!(dismissed.borrow().is_empty());
    // O clique duplo fecha uma vez só (o segundo clique cai no cartão que está saindo).
    click(&mut ui, f, at.0, at.1);
    click(&mut ui, f, at.0, at.1);
    assert_eq!(dismissed.borrow().len(), 1, "on_dismiss uma vez: {:?}", dismissed.borrow());
}

#[test]
fn toast_stack_times_out_without_painting_and_zero_stays() {
    let (mut ui, f) = setup();
    let t = ui.add(ToastStack::default(), f);
    place(&mut ui, t, 400.0, 16.0, 380.0, 560.0);
    show_toast(&mut ui, t, "Rápido", "info", 1000).unwrap();
    show_toast(&mut ui, t, "Fica", "info", 0).unwrap();
    assert!(show_toast(&mut ui, t, "Negativo", "info", -5).is_err(), "prazo negativo recusado");
    ui.set_prop(t, "visible", false).unwrap();
    // Sem pintura (a pilha escondida): o prazo vence igual.
    ui.advance(1.5);
    assert_eq!(toast_count(&mut ui, t), 1, "o de 1 s venceu; o de prazo 0 fica");
    ui.set_prop(t, "visible", true).unwrap();
    let p = paint(&mut ui, f);
    assert!(p.text("Rápido").is_none(), "o vencido não volta ao reaparecer");
    run(&mut ui, f, 10.0);
    assert_eq!(toast_count(&mut ui, t), 1, "prazo 0: fica até o clique");
}

#[test]
fn toast_stack_overflow_waits_and_renew_changes_kind() {
    let (mut ui, f) = setup();
    let t = ui.add(ToastStack::default(), f);
    place(&mut ui, t, 400.0, 16.0, 380.0, 200.0);
    for i in 0..8 {
        show_toast(&mut ui, t, &format!("Aviso {i}"), "info", 3000).unwrap();
    }
    let p = paint(&mut ui, f);
    let bottom = p.texts.iter().map(|(_, r)| r.bottom()).fold(0.0, f32::max);
    assert!(bottom <= 200.0, "nada passa da pilha (texto até {bottom})");
    assert!(p.text("Aviso 7").is_none(), "o último espera a vez");
    // Os de cima vencem; os que esperavam entram e ainda têm o prazo inteiro.
    run(&mut ui, f, 3.3);
    let p = paint(&mut ui, f);
    assert!(p.text("Aviso 0").is_none());
    assert!(p.text("Aviso 7").is_some() || p.texts.iter().any(|(s, _)| s.starts_with("Aviso ")), "os que esperavam entraram");
    assert!(toast_count(&mut ui, t) > 0, "os que esperavam não venceram junto");

    // Renovar pelo título troca a mensagem e o tipo.
    let stack = ToastStack::default();
    let id = stack.show(0.0, "Rede", "conectando", ToastKind::Info, 0);
    let again = stack.show(1.0, "Rede", "falhou", ToastKind::Error, 0);
    assert_eq!(id, again);
    assert_eq!(stack.count_at(1.0), 1);
}

#[test]
fn toast_stack_keyboard_dismisses() {
    let (mut ui, f) = setup();
    let t = ui.add(ToastStack::default(), f);
    place(&mut ui, t, 400.0, 16.0, 380.0, 560.0);
    let dismissed = log(&mut ui, t, "on_dismiss");
    assert!(!can_focus(&ui, t), "vazia, fora do Tab");
    show_toast(&mut ui, t, "Um", "info", 0).unwrap();
    show_toast(&mut ui, t, "Dois", "info", 0).unwrap();
    assert!(can_focus(&ui, t), "com avisos, no Tab");
    paint(&mut ui, f);
    assert!(ui.set_focus(t));
    key(&mut ui, f, Key::Down);
    key(&mut ui, f, Key::Delete);
    assert_eq!(dismissed.borrow().as_slice(), ["2"], "↓ escolhe o segundo e Delete fecha");
    run(&mut ui, f, 0.5);
    key(&mut ui, f, Key::Escape);
    assert_eq!(dismissed.borrow().len(), 2);
    assert!(!can_focus(&ui, t), "sem avisos, sai do Tab");
}

// ===========================================================================
// Banner e EmptyState
// ===========================================================================

#[test]
fn banner_close_by_keyboard_and_press_release() {
    let (mut ui, f) = setup();
    let b = ui.add(Banner::new("Atenção", "Texto"), f);
    place(&mut ui, b, 0.0, 0.0, 360.0, 64.0);
    let closes = log(&mut ui, b, "on_close");
    assert!(!can_focus(&ui, b), "sem o ×, fora do Tab");
    ui.set_prop(b, "closable", true).unwrap();
    assert!(can_focus(&ui, b));
    paint(&mut ui, f);
    // O × fica no canto de cima à direita: apertar em cada ponto ali e soltar fora nunca
    // fecha; depois, o clique de verdade fecha.
    let corner: Vec<(f32, f32)> = (300..360).flat_map(|x| (0..30).map(move |y| (x as f32, y as f32))).collect();
    for &p in &corner {
        press_and_release(&mut ui, f, p, (p.0, 60.0));
    }
    assert!(closes.borrow().is_empty(), "soltar fora do × não fecha");
    let at = corner.iter().find(|p| {
        click(&mut ui, f, p.0, p.1);
        !closes.borrow().is_empty()
    });
    assert!(at.is_some(), "o × fecha com o clique");
    assert_eq!(closes.borrow().len(), 1);
    ui.set_prop(b, "visible", true).unwrap();
    assert!(ui.set_focus(b));
    key(&mut ui, f, Key::Escape);
    assert_eq!(closes.borrow().len(), 2, "Esc no foco fecha");
}

#[test]
fn banner_auto_size_grows_with_text() {
    let (mut ui, f) = setup();
    let b = ui.add(Banner::new("Atenção", "palavra ".repeat(60)), f);
    place(&mut ui, b, 0.0, 0.0, 300.0, 64.0);
    ui.set_prop(b, "auto_size", true).unwrap();
    ui.layout();
    assert!(ui.bounds(b).unwrap().height > 64.0, "a faixa cresce com o texto ({:?})", ui.bounds(b));
}

#[test]
fn empty_state_button_stays_inside_and_needs_press_and_release() {
    let (mut ui, f) = setup();
    let e = ui.add(EmptyState::default(), f);
    place(&mut ui, e, 0.0, 0.0, 200.0, 120.0);
    ui.set_prop(e, "action", "Criar item").unwrap();
    let actions = log(&mut ui, e, "on_action");
    let p = paint(&mut ui, f);
    let r = p.text("Criar item").expect("o botão");
    assert!(r.bottom() <= 120.0 && r.y >= 0.0, "o botão dentro do controle ({r:?})");
    press_and_release(&mut ui, f, (5.0, 5.0), (r.center().x, r.center().y));
    assert!(actions.borrow().is_empty(), "apertar fora e soltar no botão não aciona");
    click(&mut ui, f, r.center().x, r.center().y);
    assert_eq!(actions.borrow().len(), 1);
    assert!(can_focus(&ui, e));
    ui.set_focus(e);
    key(&mut ui, f, Key::Enter);
    assert_eq!(actions.borrow().len(), 2, "Enter aciona");
}

// ===========================================================================
// Badge, Avatar e AvatarGroup
// ===========================================================================

#[test]
fn badge_hides_with_target_and_grows_with_font() {
    let (mut ui, f) = setup();
    let bell = ui.add(Button::new("Sino"), f);
    place(&mut ui, bell, 100.0, 100.0, 40.0, 40.0);
    let badge = ui.add(Badge::new("99+"), f);
    ui.set_prop(badge, "target", PropValue::Component(Some(bell))).unwrap();
    assert!(paint(&mut ui, f).text("99+").is_some());
    let small = ui.bounds(badge).unwrap();
    ui.set_prop(badge, "font_size", 28.0).unwrap();
    ui.layout();
    let big = ui.bounds(badge).unwrap();
    assert!(big.height > small.height + 10.0 && big.width > small.width + 20.0, "cresce com a fonte: {small:?} → {big:?}");
    ui.set_prop(bell, "visible", false).unwrap();
    assert!(paint(&mut ui, f).text("99+").is_none(), "com o alvo escondido, o selo some junto");
}

#[test]
fn avatar_group_initials_match_avatar() {
    for name in ["Ana Maria Souza", "e\u{301}va lima", "\u{1F469}\u{200D}\u{1F4BB} Dev", "\u{1F1E7}\u{1F1F7} Brasil"] {
        let (mut ui, f) = setup();
        let a = ui.add(Avatar::new(name), f);
        place(&mut ui, a, 0.0, 0.0, 40.0, 40.0);
        let g = ui.add(AvatarGroup::default(), f);
        place(&mut ui, g, 0.0, 100.0, 200.0, 40.0);
        ui.set_prop(g, "names", vec![name.to_string()]).unwrap();
        let expected = ui.get::<Avatar>(a).unwrap().initials();
        let p = paint(&mut ui, f);
        assert!(p.text(&expected).map(|r| r.y).is_some(), "{name}: o Avatar mostra {expected}");
        assert_eq!(p.texts.iter().filter(|(t, _)| *t == expected).count(), 2, "{name}: o grupo mostra as mesmas iniciais ({expected}); textos {:?}", p.texts);
    }
}

/// Os `items` do grupo: as iniciais e a cor de cada pessoa, valendo no lugar do `names`, e a
/// dica do avatar sob o mouse (o "+N" lista quem ficou de fora).
#[test]
fn avatar_group_items_bring_initials_colors_and_hints() {
    let (mut ui, f) = setup();
    let g = ui.add(AvatarGroup::default(), f);
    place(&mut ui, g, 0.0, 0.0, 200.0, 40.0);
    let items = r##"[{"name":"Ana Lima","initials":"AL","color":"#FF0000","hint":"Ana (dona)"},{"name":"Bruno Reis"},{"name":"Carla"},{"name":"Davi"},{"name":"Eva"}]"##;
    ui.set_prop(g, "items", items).unwrap();
    ui.set_prop(g, "max", 3i64).unwrap();
    let p = paint(&mut ui, f);
    assert!(p.text("AL").is_some() && p.text("BR").is_some(), "textos {:?}", p.texts);
    assert!(p.text("+3").is_some(), "o último vira +3: {:?}", p.texts);
    // As dicas: o primeiro (o centro a 18 px) e o "+N" (o terceiro, a 2 × 25,2 + 18).
    let hint_at = |ui: &mut Ui, x: f32| {
        ui.pointer_move(f, PointerEvent { position: PointF::new(x, 20.0), ..Default::default() });
        ui.control(g).unwrap().hint().to_string()
    };
    assert_eq!(hint_at(&mut ui, 8.0), "Ana (dona)");
    assert_eq!(hint_at(&mut ui, 30.0), "Bruno Reis", "a sobreposição: o da frente");
    assert_eq!(hint_at(&mut ui, 2.0 * 25.2 + 18.0), "Carla, Davi, Eva");
    // Pedido de um app: com `show_hints` desligado, a dica é a do próprio controle (quem abre um
    // `Popover` no `on_pointer_enter` não quer a dica por cima dele).
    ui.pointer_move(f, PointerEvent { position: PointF::new(190.0, 39.0), ..Default::default() });
    ui.set_prop(g, "show_hints", false).unwrap();
    ui.set_prop(g, "hint", "").unwrap();
    assert_eq!(hint_at(&mut ui, 8.0), "");
    assert_eq!(hint_at(&mut ui, 30.0), "");
    ui.set_prop(g, "show_hints", true).unwrap();
    // Sem itens, o `names` volta, e o grupo não pede o mouse.
    ui.set_prop(g, "names", r#"["Xu Yi"]"#).unwrap();
    assert!(paint(&mut ui, f).text("XY").is_none(), "com itens, o `names` não vale");
    ui.set_prop(g, "items", "").unwrap();
    assert!(paint(&mut ui, f).text("XY").is_some());
}

#[test]
fn avatar_has_picture_answers_before_paint() {
    let (mut ui, f) = setup();
    let a = ui.add(Avatar::new("Ana"), f);
    ui.set_prop(a, "image", "nao-existe.png").unwrap();
    assert_eq!(ui.get_prop(a, "has_picture"), Ok(PropValue::Bool(false)), "a imagem que não existe não conta antes da pintura");
}

// ===========================================================================
// Breadcrumb, Stepper e PageControl
// ===========================================================================

#[test]
fn breadcrumb_keeps_current_visible_and_navigates_on_release() {
    let (mut ui, f) = setup();
    let b = ui.add(Breadcrumb::default(), f);
    place(&mut ui, b, 0.0, 0.0, 200.0, 28.0);
    ui.set_prop(b, "items", ["Início", "Documentos", "Projetos de 2026", "Relatórios trimestrais", "Dezembro"]).unwrap();
    let changes = log(&mut ui, b, "on_change");
    let p = paint(&mut ui, f);
    let current = p.text("Dezembro").expect("a parte atual à vista");
    assert!(current.right() <= 200.0);
    assert!(p.text("…").is_some(), "o começo vira …");

    ui.set_prop(b, "items", ["Início", "Pasta", "Atual"]).unwrap();
    place(&mut ui, b, 0.0, 0.0, 400.0, 28.0);
    let p = paint(&mut ui, f);
    let home = p.text("Início").unwrap().center();
    let last = p.text("Atual").unwrap().center();
    press_and_release(&mut ui, f, (home.x, home.y), (500.0, 400.0));
    assert!(changes.borrow().is_empty(), "apertar e soltar fora não navega");
    click(&mut ui, f, last.x, last.y);
    assert!(changes.borrow().is_empty(), "a parte atual não navega");
    click(&mut ui, f, home.x, home.y);
    assert_eq!(changes.borrow().as_slice(), ["0"]);

    assert!(can_focus(&ui, b));
    ui.set_focus(b);
    key(&mut ui, f, Key::End);
    key(&mut ui, f, Key::Enter);
    assert_eq!(changes.borrow().as_slice(), ["0", "1"], "End vai à última navegável (a Pasta)");
}

#[test]
fn stepper_keyboard_and_non_linear() {
    let (mut ui, f) = setup();
    let s = ui.add(Stepper::default(), f);
    place(&mut ui, s, 0.0, 0.0, 480.0, 64.0);
    ui.set_prop(s, "step", 2i64).unwrap();
    let changes = log(&mut ui, s, "on_change");
    paint(&mut ui, f);
    assert!(can_focus(&ui, s));
    ui.set_focus(s);
    key(&mut ui, f, Key::Left);
    key(&mut ui, f, Key::Enter);
    assert_eq!(changes.borrow().as_slice(), ["1"], "← e Enter voltam uma etapa");
    // Linear (o padrão): a etapa futura não vai.
    key(&mut ui, f, Key::End);
    key(&mut ui, f, Key::Enter);
    assert_eq!(changes.borrow().len(), 1);
    ui.set_prop(s, "linear", false).unwrap();
    key(&mut ui, f, Key::Enter);
    assert_eq!(changes.borrow().as_slice(), ["1", "3"], "sem linear, qualquer etapa");
    // Apertar numa etapa e soltar noutra não muda.
    paint(&mut ui, f);
    press_and_release(&mut ui, f, (60.0, 20.0), (420.0, 20.0));
    assert_eq!(changes.borrow().len(), 2);
}

#[test]
fn page_control_keyboard_and_release_outside() {
    let (mut ui, f) = setup();
    let p = ui.add(PageControl::default(), f);
    place(&mut ui, p, 0.0, 0.0, 140.0, 28.0);
    let changes = log(&mut ui, p, "on_change");
    assert!(can_focus(&ui, p));
    ui.set_focus(p);
    key(&mut ui, f, Key::Right);
    key(&mut ui, f, Key::End);
    key(&mut ui, f, Key::Home);
    assert_eq!(changes.borrow().as_slice(), ["1", "4", "0"]);
    press_and_release(&mut ui, f, (120.0, 14.0), (500.0, 400.0));
    assert_eq!(changes.borrow().len(), 3, "soltar fora não troca de página");
}

// ===========================================================================
// Timeline e Gauge
// ===========================================================================

#[test]
fn timeline_title_stops_before_date_and_rejects_bad_json() {
    let (mut ui, f) = setup();
    let t = ui.add(Timeline::default(), f);
    place(&mut ui, t, 0.0, 0.0, 320.0, 120.0);
    assert!(ui.set_prop(t, "items", "isto não é json").is_err(), "items que não é JSON é recusado");
    ui.set_prop(t, "items", r#"[{"title":"Um título comprido que não cabe na linha","when":"hoje, 14:20"}]"#).unwrap();
    let p = paint(&mut ui, f);
    let title = p.text("Um título comprido que não cabe na linha").unwrap();
    let when = p.text("hoje, 14:20").unwrap();
    assert!(title.right() <= when.x, "o título termina antes da data: {title:?} {when:?}");
}

#[test]
fn gauge_shows_decimals_from_range() {
    let (mut ui, f) = setup();
    let g = ui.add(Gauge::default(), f);
    place(&mut ui, g, 0.0, 0.0, 120.0, 120.0);
    ui.set_prop(g, "max", 1.0).unwrap();
    ui.set_prop(g, "value", 0.456).unwrap();
    let sep = ui.locale().decimal_separator;
    assert!(paint(&mut ui, f).text(&format!("0{sep}46")).is_some(), "0 a 1 mostra duas casas");
    ui.set_prop(g, "max", 100.0).unwrap();
    ui.set_prop(g, "value", 72.4).unwrap();
    assert!(paint(&mut ui, f).text("72").is_some(), "0 a 100, sem casas");
    ui.set_prop(g, "decimals", 1i64).unwrap();
    assert!(paint(&mut ui, f).text(&format!("72{sep}4")).is_some(), "decimals manda");
}

// ===========================================================================
// DirectionPad e Joystick
// ===========================================================================

#[test]
fn direction_pad_slide_switches_and_keyboard() {
    let (mut ui, f) = setup();
    let d = ui.add(DirectionPad::default(), f);
    place(&mut ui, d, 100.0, 100.0, 140.0, 140.0);
    let presses = log(&mut ui, d, "on_press");
    let releases = log(&mut ui, d, "on_release");
    paint(&mut ui, f);
    ui.pointer_move(f, pe(170.0, 110.0));
    ui.pointer_down(f, pe(170.0, 110.0));
    ui.pointer_move(f, pe(230.0, 170.0));
    ui.pointer_up(f, pe(230.0, 170.0));
    assert_eq!(presses.borrow().as_slice(), ["up", "right"], "escorregar troca a direção");
    assert_eq!(releases.borrow().as_slice(), ["up", "right"]);

    assert!(can_focus(&ui, d));
    ui.set_focus(d);
    key_down(&mut ui, f, Key::Up);
    key_down(&mut ui, f, Key::Left);
    key_up(&mut ui, f, Key::Up);
    key_up(&mut ui, f, Key::Left);
    assert_eq!(&presses.borrow()[2..], ["up", "up_left", "left"], "as setas, e duas dão a diagonal");
    assert_eq!(releases.borrow().len(), 5);
}

#[test]
fn joystick_xy_read_only_and_keyboard() {
    let (mut ui, f) = setup();
    let j = ui.add(Joystick::default(), f);
    place(&mut ui, j, 100.0, 100.0, 140.0, 140.0);
    assert!(ui.set_prop(j, "x", 0.5).is_err(), "x é só de leitura");
    assert!(ui.prop_infos(j).iter().any(|p| p.name == "y" && p.read_only));
    let releases = log(&mut ui, j, "on_release");
    assert!(can_focus(&ui, j));
    ui.set_focus(j);
    key_down(&mut ui, f, Key::Right);
    assert_eq!(ui.get_prop(j, "x"), Ok(PropValue::Float(1.0)));
    key_up(&mut ui, f, Key::Right);
    assert_eq!(ui.get_prop(j, "x"), Ok(PropValue::Float(0.0)), "soltar volta ao centro");
    assert_eq!(releases.borrow().len(), 1);
}

// ===========================================================================
// Teclado
// ===========================================================================

#[test]
fn notices_and_navigation_reach_the_tab_order() {
    let (mut ui, f) = setup();
    let ids = [
        ui.add(Breadcrumb::default(), f),
        ui.add(Stepper::default(), f),
        ui.add(PageControl::default(), f),
        ui.add(DirectionPad::default(), f),
        ui.add(Joystick::default(), f),
        ui.add(ShadowEditor::default(), f),
        ui.add(EasingEditor::default(), f),
        ui.add(TimingEditor::default(), f),
    ];
    for id in ids {
        assert!(can_focus(&ui, id), "{} entra no Tab", ui.component(id).unwrap().class_name());
    }
}
