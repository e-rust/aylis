//! TabStrip, TabControl e os controles de navegação (NavigationDrawer, BottomNavigation,
//! NavigationRail, AppBar, BottomSheet, SideSheet, Carousel): teclado, leitor de tela e os
//! achados B6, B7, B9, B12, B13, B15 a B18, B20 a B28 e as decisões D1, D2 e D3 da auditoria
//! de 10/12.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

#[derive(Default)]
struct Probe;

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
    fn measure_text(&mut self, text: &str, _: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * 8.0, 16.0)
    }
}

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let f = ui.add_root(Form::new("teste", 800.0, 600.0));
    (ui, f)
}

fn paint(ui: &mut Ui, f: ComponentId) {
    ui.layout();
    ui.paint(f, &mut Probe);
}

fn pe(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), ..Default::default() }
}

fn click(ui: &mut Ui, f: ComponentId, x: f32, y: f32) {
    ui.pointer_move(f, pe(x, y));
    ui.pointer_down(f, pe(x, y));
    ui.pointer_up(f, pe(x, y));
}

fn key(ui: &mut Ui, f: ComponentId, key: Key) {
    ui.key_down(f, KeyEvent { key, ..Default::default() });
}

fn key_mod(ui: &mut Ui, f: ComponentId, key: Key, modifiers: Modifiers) {
    ui.key_down(f, KeyEvent { key, modifiers, ..Default::default() });
}

fn ctrl() -> Modifiers {
    Modifiers { ctrl: true, ..Default::default() }
}

fn int(ui: &Ui, id: ComponentId, prop: &str) -> i64 {
    ui.get_prop(id, prop).unwrap().to_i64().unwrap()
}

fn visible(ui: &Ui, id: ComponentId) -> bool {
    ui.control(id).is_some_and(|c| c.visible())
}

fn count(ui: &mut Ui, id: ComponentId, event: &str) -> Rc<RefCell<Vec<String>>> {
    let log = Rc::new(RefCell::new(Vec::new()));
    let c = log.clone();
    ui.on(id, event, move |_, _, args| c.borrow_mut().push(format!("{args:?}")));
    log
}

// ---------------------------------------------------------------------------
// TabStrip
// ---------------------------------------------------------------------------

fn tab_strip(ui: &mut Ui, f: ComponentId, n: usize) -> ComponentId {
    let ts = ui.add(TabStrip::default(), f);
    ui.control_mut(ts).unwrap().set_rect(0.0, 0.0, 480.0, 40.0);
    let text: Vec<String> = (0..n).map(|i| format!("{{\"title\": \"Aba {i}\"}}")).collect();
    ui.set_prop(ts, "tabs", format!("[{}]", text.join(","))).unwrap();
    ui.layout();
    ts
}

fn titles(ui: &Ui, ts: ComponentId) -> Vec<String> {
    ui.get::<TabStrip>(ts).unwrap().tabs().iter().map(|t| t.title.clone()).collect()
}

#[test]
fn tab_strip_keyboard_with_the_focus_on_the_strip() {
    let (mut ui, f) = setup();
    let ts = tab_strip(&mut ui, f, 3);
    // Fora do Tab por padrão; o app liga.
    assert!(!ui.set_focus(ts));
    ui.set_prop(ts, "can_focus", true).unwrap();
    assert!(ui.set_focus(ts));
    key(&mut ui, f, Key::Right);
    assert_eq!(int(&ui, ts, "tab_index"), 1);
    key(&mut ui, f, Key::End);
    assert_eq!(int(&ui, ts, "tab_index"), 2);
    key_mod(&mut ui, f, Key::Tab, ctrl());
    assert_eq!(int(&ui, ts, "tab_index"), 0, "Ctrl+Tab dá a volta");
    key(&mut ui, f, Key::Left);
    assert_eq!(int(&ui, ts, "tab_index"), 0, "← para na primeira");
    let closes = count(&mut ui, ts, "on_close");
    key_mod(&mut ui, f, Key::Char('w'), ctrl());
    assert_eq!(closes.borrow().len(), 1, "Ctrl+W pede para fechar a ativa");
}

#[test]
fn tab_strip_ctrl_tab_with_the_focus_inside_a_page() {
    let (mut ui, f) = setup();
    let host = ui.add(Panel::default(), f);
    ui.control_mut(host).unwrap().set_align(Align::Client);
    let ts = ui.add(TabStrip::default(), f);
    ui.control_mut(ts).unwrap().set_rect(0.0, 0.0, 480.0, 40.0);
    ui.set_prop(ts, "page_host", PropValue::Component(Some(host))).unwrap();
    let mut edits = Vec::new();
    for i in 0..3 {
        let page = ui.add(Panel::default(), host);
        let edit = ui.add(Edit::new(format!("campo {i}")), page);
        TabStrip::add_page(&mut ui, ts, &format!("Aba {i}"), "", page);
        edits.push(edit);
    }
    TabStrip::sync_pages(&mut ui, ts);
    let _ = ui.set_prop(ts, "tab_index", 0i64);
    TabStrip::sync_pages(&mut ui, ts);
    ui.layout();
    assert!(ui.set_focus(edits[0]));
    key_mod(&mut ui, f, Key::Tab, ctrl());
    assert_eq!(int(&ui, ts, "tab_index"), 1, "Ctrl+Tab com o foco na página troca a aba");
}

#[test]
fn tab_strip_tabs_for_the_screen_reader() {
    let (mut ui, f) = setup();
    let ts = tab_strip(&mut ui, f, 3);
    paint(&mut ui, f);
    let items = ui.access_items(ts);
    assert_eq!(items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Aba 0", "Aba 1", "Aba 2"]);
    assert!(items[0].selected && !items[1].selected);
    assert!(items.iter().all(|i| i.role == automation::ItemRole::Tab && i.rect.is_some()));
}

#[test]
fn tab_strip_escape_puts_the_dragged_tab_back() {
    let (mut ui, f) = setup();
    let ts = tab_strip(&mut ui, f, 3);
    let moves = count(&mut ui, ts, "on_reorder");
    paint(&mut ui, f);
    ui.pointer_move(f, pe(30.0, 20.0));
    ui.pointer_down(f, pe(30.0, 20.0));
    for x in [60.0, 120.0, 200.0, 300.0] {
        ui.pointer_move(f, pe(x, 20.0));
    }
    assert_ne!(titles(&ui, ts)[0], "Aba 0", "o arrasto mudou a ordem");
    key(&mut ui, f, Key::Escape);
    ui.pointer_up(f, pe(300.0, 20.0));
    assert_eq!(titles(&ui, ts), ["Aba 0", "Aba 1", "Aba 2"], "o Esc devolve a aba ao lugar");
    assert!(moves.borrow().len() >= 2, "o app fica sabendo da volta pelo on_reorder: {:?}", moves.borrow());
}

#[test]
fn tab_strip_on_close_can_refuse_with_auto_close() {
    let (mut ui, f) = setup();
    let ts = tab_strip(&mut ui, f, 3);
    ui.set_prop(ts, "auto_close", true).unwrap();
    ui.on(ts, "on_close", |ui, _, args| {
        // Só a primeira recusa ("não salvou").
        if matches!(args, EventArgs::Value(PropValue::Int(0))) {
            ui.refuse("");
        }
    });
    ui.set_prop(ts, "can_focus", true).unwrap();
    ui.set_focus(ts);
    key_mod(&mut ui, f, Key::Char('w'), ctrl());
    assert_eq!(titles(&ui, ts).len(), 3, "o on_close recusou: a aba fica");
    key(&mut ui, f, Key::Right);
    key_mod(&mut ui, f, Key::Char('w'), ctrl());
    assert_eq!(titles(&ui, ts), ["Aba 0", "Aba 2"], "sem recusa, a aba sai");
}

// ---------------------------------------------------------------------------
// TabControl
// ---------------------------------------------------------------------------

fn tab_control(ui: &mut Ui, f: ComponentId, n: usize) -> (ComponentId, Vec<ComponentId>) {
    let tc = ui.add(TabControl::default(), f);
    ui.control_mut(tc).unwrap().set_rect(0.0, 0.0, 400.0, 300.0);
    let tabs: Vec<ComponentId> = (0..n).map(|i| TabControl::add_tab(ui, tc, &format!("Aba {i}"))).collect();
    ui.layout();
    (tc, tabs)
}

#[test]
fn tab_control_freeing_the_current_last_tab_shows_the_neighbour() {
    let (mut ui, f) = setup();
    let (tc, tabs) = tab_control(&mut ui, f, 3);
    TabControl::select(&mut ui, tc, 2);
    ui.layout();
    let changes = count(&mut ui, tc, "on_change");
    ui.free(tabs[2]);
    ui.layout();
    assert_eq!(int(&ui, tc, "tab_index"), 1);
    assert!(visible(&ui, tabs[1]) && !visible(&ui, tabs[0]), "a vizinha aparece");
    assert_eq!(changes.borrow().len(), 1, "o app fica sabendo da aba nova");
}

/// Trocar a página pelo código com o foco num campo dela: o foco sai da página escondida (a
/// tecla seguinte vai para um controle à vista, não se perde).
#[test]
fn tab_control_changed_by_code_takes_the_focus_out_of_the_hidden_page() {
    let (mut ui, f) = setup();
    let (tc, tabs) = tab_control(&mut ui, f, 2);
    let e0 = ui.add(Edit::default(), tabs[0]);
    ui.control_mut(e0).unwrap().set_rect(10.0, 10.0, 200.0, 30.0);
    let e1 = ui.add(Edit::default(), tabs[1]);
    ui.control_mut(e1).unwrap().set_rect(10.0, 10.0, 200.0, 30.0);
    ui.layout();
    assert!(ui.set_focus(e0));
    TabControl::select(&mut ui, tc, 1);
    ui.process_posted();
    ui.layout();
    let focused = ui.focused(f);
    assert_ne!(focused, Some(e0), "o foco ficou na página escondida");
    let shown = focused.is_some_and(|c| ui.control(c).is_some_and(|cb| cb.visible()) && ui.is_ancestor(tc, c));
    assert!(shown, "o foco foi para um controle à vista: {focused:?}");
}

#[test]
fn tab_control_arrows_stop_at_the_ends_and_ctrl_tab_wraps() {
    let (mut ui, f) = setup();
    let (tc, _) = tab_control(&mut ui, f, 3);
    ui.set_focus(tc);
    key(&mut ui, f, Key::Left);
    assert_eq!(int(&ui, tc, "tab_index"), 0, "← na primeira para");
    key(&mut ui, f, Key::End);
    assert_eq!(int(&ui, tc, "tab_index"), 2, "End vai à última");
    key(&mut ui, f, Key::Right);
    assert_eq!(int(&ui, tc, "tab_index"), 2, "→ na última para");
    key_mod(&mut ui, f, Key::Tab, ctrl());
    assert_eq!(int(&ui, tc, "tab_index"), 0, "Ctrl+Tab dá a volta");
    key(&mut ui, f, Key::End);
    key(&mut ui, f, Key::Home);
    assert_eq!(int(&ui, tc, "tab_index"), 0, "Home vai à primeira");
}

// ---------------------------------------------------------------------------
// NavigationDrawer, BottomNavigation, NavigationRail, AppBar
// ---------------------------------------------------------------------------

#[test]
fn navigation_drawer_keyboard() {
    let (mut ui, f) = setup();
    let nd = ui.add(NavigationDrawer::default(), f);
    let changes = count(&mut ui, nd, "on_change");
    paint(&mut ui, f);
    assert!(ui.set_focus(nd));
    key(&mut ui, f, Key::Down);
    assert_eq!(int(&ui, nd, "item_index"), 1);
    key(&mut ui, f, Key::End);
    assert_eq!(int(&ui, nd, "item_index"), 4);
    key(&mut ui, f, Key::Down);
    assert_eq!(int(&ui, nd, "item_index"), 4, "↓ no último para");
    assert_eq!(changes.borrow().len(), 2);
}

#[test]
fn navigation_drawer_escape_and_outside_click_with_light_dismiss_tell_the_app() {
    let (mut ui, f) = setup();
    let nd = ui.add(NavigationDrawer::default(), f);
    let content = ui.add(Panel::default(), f);
    ui.control_mut(content).unwrap().set_align(Align::Client);
    ui.set_prop(nd, "light_dismiss", true).unwrap();
    let closes = count(&mut ui, nd, "on_close");
    paint(&mut ui, f);
    ui.set_focus(nd);
    key(&mut ui, f, Key::Escape);
    assert_eq!(ui.get_prop(nd, "open").unwrap(), PropValue::Bool(false), "o Esc fecha");
    assert_eq!(closes.borrow().len(), 1, "o on_close avisa");
    ui.set_prop(nd, "open", true).unwrap();
    paint(&mut ui, f);
    click(&mut ui, f, 600.0, 300.0);
    assert_eq!(ui.get_prop(nd, "open").unwrap(), PropValue::Bool(false), "o clique fora fecha");
    assert_eq!(closes.borrow().len(), 2);
}

#[test]
fn navigation_drawer_swipe_tells_the_app() {
    let (mut ui, f) = setup();
    let nd = ui.add(NavigationDrawer::default(), f);
    let opens = count(&mut ui, nd, "on_open");
    let closes = count(&mut ui, nd, "on_close");
    ui.layout();
    ui.with_component(nd, |c, ctx| c.swipe(ctx, &SwipeEvent { direction: SwipeDirection::Left, ..Default::default() }));
    assert_eq!(ui.get_prop(nd, "open").unwrap(), PropValue::Bool(false));
    assert_eq!(closes.borrow().len(), 1, "fechar pelo dedo avisa");
    ui.with_component(nd, |c, ctx| c.edge_swipe(ctx, &SwipeEvent { direction: SwipeDirection::Right, ..Default::default() }));
    assert_eq!(opens.borrow().len(), 1, "abrir pela borda avisa");
    // Pelo código, não (como os outros eventos de usuário).
    ui.set_prop(nd, "open", false).unwrap();
    assert_eq!(closes.borrow().len(), 1);
}

#[test]
fn navigation_drawer_many_items_scroll() {
    let (mut ui, f) = setup();
    let nd = ui.add(NavigationDrawer::default(), f);
    let items: Vec<String> = (0..30).map(|i| format!("Destino {i}")).collect();
    ui.set_prop(nd, "items", items.join(";")).unwrap();
    paint(&mut ui, f);
    ui.wheel(f, WheelEvent { position: PointF::new(100.0, 300.0), delta: PointF::new(0.0, -5000.0), ..Default::default() });
    paint(&mut ui, f);
    click(&mut ui, f, 100.0, 580.0);
    assert!(int(&ui, nd, "item_index") >= 25, "a lista rolou até o fim: {}", int(&ui, nd, "item_index"));
    // O teclado rola até o escolhido.
    ui.set_focus(nd);
    key(&mut ui, f, Key::Home);
    paint(&mut ui, f);
    click(&mut ui, f, 100.0, 80.0);
    assert_eq!(int(&ui, nd, "item_index"), 0, "Home rolou de volta ao começo");
}

#[test]
fn bottom_navigation_home_and_end() {
    let (mut ui, f) = setup();
    let bn = ui.add(BottomNavigation::default(), f);
    ui.layout();
    assert!(ui.set_focus(bn));
    key(&mut ui, f, Key::End);
    assert_eq!(int(&ui, bn, "item_index"), 3);
    key(&mut ui, f, Key::Home);
    assert_eq!(int(&ui, bn, "item_index"), 0);
}

#[test]
fn navigation_rail_keyboard() {
    let (mut ui, f) = setup();
    let nr = ui.add(NavigationRail::default(), f);
    ui.layout();
    assert!(ui.set_focus(nr));
    key(&mut ui, f, Key::Down);
    assert_eq!(int(&ui, nr, "item_index"), 1);
    key(&mut ui, f, Key::End);
    assert_eq!(int(&ui, nr, "item_index"), 3);
}

#[test]
fn navigation_controls_for_the_screen_reader() {
    let (mut ui, f) = setup();
    let nd = ui.add(NavigationDrawer::default(), f);
    let bn = ui.add(BottomNavigation::default(), f);
    let nr = ui.add(NavigationRail::default(), f);
    let (c, _) = carousel(&mut ui, f, 3);
    paint(&mut ui, f);
    let names = |ui: &Ui, id| ui.access_items(id).iter().map(|i| i.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&ui, nd), ["Início", "Clientes", "Pedidos", "Relatórios", "Configurações"]);
    assert_eq!(names(&ui, bn), ["Início", "Buscar", "Favoritos", "Perfil"]);
    assert_eq!(names(&ui, nr)[..4], ["Início", "Buscar", "Salvos", "Perfil"]);
    assert_eq!(ui.access_items(c).len(), 3);
    assert!(ui.access_items(c)[0].selected);
    // O leitor escolhe pelo item.
    assert!(ui.access_action(bn, 2, automation::ItemAction::Click));
    assert_eq!(int(&ui, bn, "item_index"), 2);
}

#[test]
fn app_bar_buttons_by_keyboard_and_screen_reader() {
    let (mut ui, f) = setup();
    let ab = ui.add(AppBar::default(), f);
    let navs = count(&mut ui, ab, "on_nav");
    let actions = count(&mut ui, ab, "on_action");
    paint(&mut ui, f);
    let items = ui.access_items(ab);
    assert_eq!(items.len(), 3, "o voltar e as duas ações");
    assert!(items.iter().all(|i| i.role == automation::ItemRole::Button && !i.name.is_empty()));
    assert!(ui.set_focus(ab));
    key(&mut ui, f, Key::Enter);
    assert_eq!(navs.borrow().len(), 1, "Enter aperta o voltar");
    key(&mut ui, f, Key::End);
    key(&mut ui, f, Key::Space);
    assert_eq!(actions.borrow().as_slice(), ["Value(Int(1))"], "End vai à última ação");
}

// ---------------------------------------------------------------------------
// BottomSheet, SideSheet
// ---------------------------------------------------------------------------

#[test]
fn bottom_sheet_is_never_taller_than_the_form() {
    let (mut ui, f) = setup();
    let bs = ui.add(BottomSheet::default(), f);
    ui.set_prop(bs, "sheet_height", 5000.0).unwrap();
    ui.layout();
    let r = ui.absolute_rect(bs).unwrap();
    assert!(r.y >= 0.0 && r.height <= 600.0, "a folha fica no form: {r:?}");
}

#[test]
fn side_sheet_keeps_the_width_set_in_width() {
    let (mut ui, f) = setup();
    let ss = ui.add(SideSheet::default(), f);
    ui.set_prop(ss, "sheet_width", 200.0).unwrap();
    ui.layout();
    assert_eq!(ui.absolute_rect(ss).unwrap().width, 200.0);
    ui.set_prop(ss, "width", 300.0).unwrap();
    ui.set_prop(ss, "open", false).unwrap();
    ui.set_prop(ss, "open", true).unwrap();
    ui.layout();
    assert_eq!(ui.absolute_rect(ss).unwrap().width, 300.0, "abrir de novo não desfaz a largura");
    assert_eq!(ui.get_prop(ss, "sheet_width").unwrap().to_f64().unwrap(), 300.0);
}

#[test]
fn side_sheet_close_button_for_the_screen_reader_and_escape_inside() {
    let (mut ui, f) = setup();
    let ss = ui.add(SideSheet::default(), f);
    let edit = ui.add(Edit::new(""), ss);
    let closes = count(&mut ui, ss, "on_close");
    paint(&mut ui, f);
    let items = ui.access_items(ss);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].role, automation::ItemRole::Button);
    ui.set_focus(edit);
    key(&mut ui, f, Key::Escape);
    assert_eq!(ui.get_prop(ss, "open").unwrap(), PropValue::Bool(false), "o Esc dentro da folha fecha");
    assert_eq!(closes.borrow().len(), 1);
}

// ---------------------------------------------------------------------------
// Carousel
// ---------------------------------------------------------------------------

fn carousel(ui: &mut Ui, f: ComponentId, n: usize) -> (ComponentId, Vec<ComponentId>) {
    let c = ui.add(Carousel::default(), f);
    ui.control_mut(c).unwrap().set_rect(0.0, 0.0, 480.0, 260.0);
    let slides: Vec<ComponentId> = (0..n)
        .map(|_| {
            let p = ui.add(Panel::default(), c);
            ui.control_mut(p).unwrap().set_align(Align::Client);
            p
        })
        .collect();
    ui.layout();
    (c, slides)
}

#[test]
fn carousel_keyboard() {
    let (mut ui, f) = setup();
    let (c, _) = carousel(&mut ui, f, 3);
    assert!(ui.set_focus(c));
    key(&mut ui, f, Key::Right);
    assert_eq!(int(&ui, c, "index"), 1);
    key(&mut ui, f, Key::End);
    assert_eq!(int(&ui, c, "index"), 2);
    key(&mut ui, f, Key::Home);
    assert_eq!(int(&ui, c, "index"), 0);
}

#[test]
fn carousel_mouse_drag_over_a_slide() {
    let (mut ui, f) = setup();
    let (c, _) = carousel(&mut ui, f, 3);
    ui.pointer_move(f, pe(300.0, 100.0));
    ui.pointer_down(f, pe(300.0, 100.0));
    for x in [260.0, 200.0, 150.0] {
        ui.pointer_move(f, pe(x, 100.0));
    }
    ui.pointer_up(f, pe(150.0, 100.0));
    assert_eq!(int(&ui, c, "index"), 1, "arrastar para a esquerda por cima do slide passa para o próximo");
    // Um clique parado no slide não troca.
    click(&mut ui, f, 200.0, 100.0);
    assert_eq!(int(&ui, c, "index"), 1);
}

#[test]
fn carousel_slide_added_or_freed_at_run_time() {
    let (mut ui, f) = setup();
    let (c, slides) = carousel(&mut ui, f, 2);
    let extra = ui.add(Panel::default(), c);
    ui.control_mut(extra).unwrap().set_align(Align::Client);
    ui.layout();
    assert!(visible(&ui, slides[0]) && !visible(&ui, extra), "o slide novo entra escondido");
    ui.set_prop(c, "index", 2i64).unwrap();
    ui.free(extra);
    ui.layout();
    assert_eq!(int(&ui, c, "index"), 1, "liberado o atual (o último), o anterior aparece");
    assert!(visible(&ui, slides[1]));
}

#[test]
fn carousel_without_arrows_uses_the_whole_width() {
    let (mut ui, f) = setup();
    let (c, slides) = carousel(&mut ui, f, 2);
    ui.set_prop(c, "show_arrows", false).unwrap();
    ui.layout();
    assert_eq!(ui.absolute_rect(slides[0]).unwrap().x, 0.0);
    ui.set_prop(c, "show_arrows", true).unwrap();
    ui.layout();
    assert_eq!(ui.absolute_rect(slides[0]).unwrap().x, 44.0);
}

#[test]
fn carousel_interval_waits_while_the_mouse_is_over_it() {
    let (mut ui, f) = setup();
    let (c, _) = carousel(&mut ui, f, 3);
    ui.set_prop(c, "interval", 1000u32).unwrap();
    ui.pointer_move(f, pe(700.0, 500.0));
    ui.advance(1.1);
    assert_eq!(int(&ui, c, "index"), 1, "com o mouse fora, passa sozinho");
    ui.pointer_move(f, pe(200.0, 100.0));
    ui.advance(1.1);
    ui.advance(1.1);
    assert_eq!(int(&ui, c, "index"), 1, "com o mouse em cima, espera");
    ui.pointer_move(f, pe(700.0, 500.0));
    ui.advance(1.1);
    assert_eq!(int(&ui, c, "index"), 2, "o mouse saiu: volta a passar");
}
