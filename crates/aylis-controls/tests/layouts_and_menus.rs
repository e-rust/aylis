//! Os contêineres, as abas, os menus e a navegação: o que a auditoria pediu e nasceu desligado (a
//! divisória que recolhe, as abas que fecham e mudam de lugar, o "»" da barra de ferramentas, as
//! folhas modais, o sentido por form) e o teclado novo (o Alt sozinho na barra de menu).

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::automation::ItemAction;
use aylis_core::pages::{Op, RecordingCanvas};
use aylis_core::*;

fn setup(w: f32, h: f32) -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let f = ui.add_root(Form::new("teste", w, h));
    (ui, f)
}

fn at(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), click_count: 1, ..Default::default() }
}

fn down(ui: &mut Ui, f: ComponentId, x: f32, y: f32) {
    ui.pointer_down(f, at(x, y));
    ui.process_posted();
}

fn move_to(ui: &mut Ui, f: ComponentId, x: f32, y: f32) {
    ui.pointer_move(f, at(x, y));
    ui.process_posted();
}

fn up(ui: &mut Ui, f: ComponentId, x: f32, y: f32) {
    ui.pointer_up(f, at(x, y));
    ui.process_posted();
    ui.update_layout();
}

fn click(ui: &mut Ui, f: ComponentId, x: f32, y: f32) {
    down(ui, f, x, y);
    up(ui, f, x, y);
}

fn click_in(ui: &mut Ui, f: ComponentId, r: RectF) {
    click(ui, f, r.center().x, r.center().y);
}

fn key(ui: &mut Ui, f: ComponentId, key: Key, modifiers: Modifiers) {
    ui.key_down(f, KeyEvent { key, modifiers, ..Default::default() });
    ui.process_posted();
    ui.update_layout();
}

/// Pinta o form e devolve o que saiu.
fn paint(ui: &mut Ui, f: ComponentId) -> Vec<Op> {
    ui.update_layout();
    let mut canvas = RecordingCanvas::new(None);
    ui.paint(f, &mut canvas);
    ui.process_posted();
    ui.update_layout();
    canvas.ops
}

fn texts(ops: &[Op]) -> Vec<String> {
    ops.iter().filter_map(|op| if let Op::Text { text, .. } = op { Some(text.to_string()) } else { None }).collect()
}

/// O que cada disparo de `event` levou, em texto.
fn log(ui: &mut Ui, id: ComponentId, event: &str) -> Rc<RefCell<Vec<String>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let out = seen.clone();
    ui.on(id, event, move |_, _, args| {
        out.borrow_mut().push(match args {
            EventArgs::Value(PropValue::Int(v)) => v.to_string(),
            EventArgs::Value(PropValue::Float(v)) => v.to_string(),
            EventArgs::Value(PropValue::Bool(v)) => v.to_string(),
            EventArgs::Value(PropValue::String(v)) => v.clone(),
            EventArgs::Value(v) => format!("{v:?}"),
            EventArgs::Text(t) => t.clone(),
            _ => String::new(),
        });
    });
    seen
}

fn set(ui: &mut Ui, id: ComponentId, name: &str, value: impl Into<PropValue>) {
    ui.set_prop(id, name, value).unwrap();
    ui.process_posted();
    ui.update_layout();
}

fn bool_of(ui: &Ui, id: ComponentId, name: &str) -> bool {
    ui.get_prop(id, name).unwrap().to_bool().unwrap()
}

fn open_menu(ui: &Ui, f: ComponentId) -> Option<ComponentId> {
    ui.children(f).iter().copied().find(|&c| ui.class_name(c) == Some("MenuOverlay"))
}

/// Os nomes do menu aberto.
fn menu_names(ui: &Ui, f: ComponentId) -> Vec<String> {
    open_menu(ui, f).map(|m| ui.access_items(m).into_iter().map(|i| i.name).collect()).unwrap_or_default()
}

// ---------------------------------------------------------------------------
// F2: Splitter

fn splitter() -> (Ui, ComponentId, ComponentId, ComponentId) {
    let (mut ui, f) = setup(600.0, 300.0);
    let side = ui.add(Panel::new(200.0, 300.0), f);
    ui.control_mut(side).unwrap().set_align(Align::Left);
    let sp = ui.add(Splitter::new(Align::Left), f);
    let rest = ui.add(Panel::new(100.0, 100.0), f);
    ui.control_mut(rest).unwrap().set_align(Align::Client);
    ui.layout();
    (ui, f, side, sp)
}

#[test]
fn the_splitter_warns_when_released_and_respects_the_maximum() {
    let (mut ui, f, side, sp) = splitter();
    set(&mut ui, sp, "max_size", 260.0f32);
    let moved = log(&mut ui, sp, "on_moved");
    let c = ui.absolute_rect(sp).unwrap().center();
    down(&mut ui, f, c.x, c.y);
    move_to(&mut ui, f, c.x + 30.0, c.y);
    assert!(moved.borrow().is_empty(), "só ao soltar");
    move_to(&mut ui, f, c.x + 200.0, c.y);
    up(&mut ui, f, c.x + 200.0, c.y);
    assert_eq!(ui.bounds(side).unwrap().width, 260.0, "o max_size segura");
    assert_eq!(*moved.borrow(), ["260"]);
    // Um clique sem arrastar não avisa.
    let c = ui.absolute_rect(sp).unwrap().center();
    click(&mut ui, f, c.x, c.y);
    assert_eq!(moved.borrow().len(), 1);
}

#[test]
fn double_click_collapses_the_splitter_and_brings_it_back() {
    let (mut ui, f, side, sp) = splitter();
    let collapsed = log(&mut ui, sp, "on_collapse");
    let c = ui.absolute_rect(sp).unwrap().center();
    let double = |ui: &mut Ui, x: f32| {
        click(ui, f, x, c.y);
        let e = PointerEvent { click_count: 2, ..at(x, c.y) };
        ui.pointer_down(f, e);
        ui.pointer_up(f, e);
        ui.process_posted();
        ui.update_layout();
    };
    double(&mut ui, c.x);
    assert!(ui.control(side).unwrap().visible(), "desligado por padrão");
    set(&mut ui, sp, "collapsible", true);
    ui.set_time(10.0);
    double(&mut ui, c.x);
    assert!(!ui.control(side).unwrap().visible());
    assert_eq!(ui.bounds(sp).unwrap().x, 0.0, "a divisória encosta na borda");
    assert_eq!(*collapsed.borrow(), ["true"]);
    set(&mut ui, sp, "collapsed", false);
    assert!(ui.control(side).unwrap().visible());
    assert_eq!(ui.bounds(side).unwrap().width, 200.0, "volta com o tamanho de antes");
    assert_eq!(collapsed.borrow().len(), 1, "pelo código não avisa");
}

// ---------------------------------------------------------------------------
// F3, F4: TabControl e TabItem

fn tabs() -> (Ui, ComponentId, ComponentId, Vec<ComponentId>) {
    let (mut ui, f) = setup(500.0, 300.0);
    let t = ui.add(TabControl::default(), f);
    ui.control_mut(t).unwrap().set_align(Align::Client);
    let pages = ["Um", "Dois", "Três"].map(|c| TabControl::add_tab(&mut ui, t, c)).to_vec();
    ui.layout();
    paint(&mut ui, f);
    (ui, f, t, pages)
}

fn tab_rects(ui: &Ui, t: ComponentId) -> Vec<RectF> {
    ui.access_items(t).into_iter().map(|i| i.rect.unwrap()).collect()
}

#[test]
fn the_tab_close_button_asks_or_only_warns() {
    let (mut ui, f, t, pages) = tabs();
    let before = tab_rects(&ui, t)[0].width;
    set(&mut ui, t, "closable", true);
    paint(&mut ui, f);
    let r = tab_rects(&ui, t);
    assert_eq!(r[0].width, before + 22.0, "o lugar do ×");
    let closed = log(&mut ui, t, "on_close");
    let x_of = |r: RectF| (r.right() - 16.0, r.center().y);
    let (x, y) = x_of(r[1]);
    click(&mut ui, f, x, y);
    assert_eq!(*closed.borrow(), ["1"]);
    assert_eq!(ui.get_prop(t, "tab_index").unwrap(), PropValue::Int(0), "o × não escolhe a aba");
    assert!(ui.contains(pages[1]), "só avisa: quem fecha é o app");
    // Com o auto_close, a recusa no handler deixa a aba.
    set(&mut ui, t, "auto_close", true);
    ui.on(t, "on_close", |ui, _, args| {
        if matches!(args, EventArgs::Value(PropValue::Int(0))) {
            ui.refuse("ainda não");
        }
    });
    paint(&mut ui, f);
    let r = tab_rects(&ui, t);
    let (x, y) = x_of(r[0]);
    click(&mut ui, f, x, y);
    assert!(ui.contains(pages[0]));
    let (x, y) = x_of(r[1]);
    click(&mut ui, f, x, y);
    assert!(!ui.contains(pages[1]), "aceito: a página sai");
    assert_eq!(TabControl::tabs(&ui, t).len(), 2);
}

#[test]
fn a_dragged_tab_changes_places_and_the_page_stays() {
    let (mut ui, f, t, pages) = tabs();
    let moves = log(&mut ui, t, "on_reorder");
    let changes = log(&mut ui, t, "on_change");
    let r = tab_rects(&ui, t);
    // Desligado, arrastar não muda nada.
    down(&mut ui, f, r[0].center().x, 10.0);
    move_to(&mut ui, f, r[2].center().x + 5.0, 10.0);
    up(&mut ui, f, r[2].center().x + 5.0, 10.0);
    assert_eq!(TabControl::tabs(&ui, t), pages);

    set(&mut ui, t, "reorder", true);
    down(&mut ui, f, r[0].center().x, 10.0);
    move_to(&mut ui, f, r[2].center().x + 5.0, 10.0);
    paint(&mut ui, f);
    up(&mut ui, f, r[2].center().x + 5.0, 10.0);
    assert_eq!(TabControl::tabs(&ui, t), [pages[1], pages[2], pages[0]]);
    assert_eq!(*moves.borrow(), [r#"{"from":0,"to":2}"#]);
    assert_eq!(ui.get_prop(t, "tab_index").unwrap(), PropValue::Int(2), "o índice segue a página à vista");
    assert!(ui.control(pages[0]).unwrap().visible() && changes.borrow().is_empty());
    // O Esc no meio devolve.
    paint(&mut ui, f);
    let r = tab_rects(&ui, t);
    ui.set_focus(t);
    down(&mut ui, f, r[2].center().x, 10.0);
    move_to(&mut ui, f, r[0].center().x - 3.0, 10.0);
    assert_eq!(TabControl::tabs(&ui, t)[0], pages[0]);
    key(&mut ui, f, Key::Escape, Modifiers::default());
    up(&mut ui, f, r[0].center().x - 3.0, 10.0);
    assert_eq!(TabControl::tabs(&ui, t), [pages[1], pages[2], pages[0]]);
    assert_eq!(moves.borrow().len(), 1);
    // Pelo teclado.
    key(&mut ui, f, Key::PageUp, Modifiers { ctrl: true, shift: true, ..Default::default() });
    assert_eq!(TabControl::tabs(&ui, t), [pages[1], pages[0], pages[2]]);
}

#[test]
fn the_tab_list_goes_to_the_chosen_page() {
    let (mut ui, f, t, pages) = tabs();
    set(&mut ui, t, "show_list", true);
    paint(&mut ui, f);
    click(&mut ui, f, 500.0 - 15.0, 18.0);
    assert_eq!(menu_names(&ui, f), ["Um", "Dois", "Três"]);
    let menu = open_menu(&ui, f).unwrap();
    assert_eq!(ui.access_items(menu)[0].checked, Some(true));
    ui.access_action(menu, 2, ItemAction::Click);
    ui.process_posted();
    assert!(ui.control(pages[2]).unwrap().visible());
}

#[test]
fn a_page_is_told_the_first_time_it_shows() {
    let (mut ui, f) = setup(500.0, 300.0);
    let t = ui.add(TabControl::default(), f);
    let pages = ["Um", "Dois"].map(|c| TabControl::add_tab(&mut ui, t, c));
    let order = Rc::new(RefCell::new(Vec::new()));
    for (i, &p) in pages.iter().enumerate() {
        for event in ["on_first_show", "on_show"] {
            let order = order.clone();
            ui.on(p, event, move |_, _, _| order.borrow_mut().push(format!("{i} {event}")));
        }
    }
    ui.layout();
    ui.process_posted();
    ui.process_events();
    assert_eq!(*order.borrow(), ["0 on_first_show"], "a do começo também; a outra, ainda não");
    for i in [1, 0, 1] {
        TabControl::select(&mut ui, t, i);
        ui.process_posted();
        ui.update_layout();
    }
    assert_eq!(*order.borrow(), ["0 on_first_show", "1 on_first_show", "1 on_show", "0 on_show", "1 on_show"]);
}

// ---------------------------------------------------------------------------
// F5: ToolBar

#[test]
fn the_toolbar_buttons_that_do_not_fit_go_to_a_menu() {
    let (mut ui, f) = setup(300.0, 200.0);
    let bar = ui.add(ToolBar::default(), f);
    let ids: Vec<ComponentId> = (0..5)
        .map(|i| {
            let b = ui.add(Button::new(format!("Botão {i}")), bar);
            ui.control_mut(b).unwrap().set_align(Align::Left).set_width(80.0);
            b
        })
        .collect();
    let field = ui.add(Edit::default(), bar);
    ui.control_mut(field).unwrap().set_align(Align::Left).set_width(80.0);
    ui.layout();
    let shown = |ui: &Ui| ids.iter().filter(|&&b| ui.control(b).unwrap().visible()).count();
    assert_eq!(shown(&ui), 5, "desligado por padrão");
    set(&mut ui, bar, "overflow", true);
    assert_eq!(shown(&ui), 3);
    let clicks = log(&mut ui, ids[4], "on_click");
    paint(&mut ui, f);
    let more = ui.access_items(bar)[0].rect.unwrap();
    let origin = ui.absolute_rect(bar).unwrap();
    click_in(&mut ui, f, more.offset(origin.x, origin.y));
    let menu = open_menu(&ui, f).expect("o menu do »");
    assert_eq!(menu_names(&ui, f)[..2], ["Botão 3", "Botão 4"]);
    assert_eq!(ui.parent(field), Some(menu), "o campo aparece inteiro no menu");
    ui.access_action(menu, 1, ItemAction::Click);
    ui.process_posted();
    ui.process_events();
    ui.update_layout();
    assert_eq!(clicks.borrow().len(), 1);
    assert_eq!(ui.parent(field), Some(bar), "e volta para a barra");
    // Com lugar, todos voltam; um que cresce depois da última conta também conta.
    ui.control_mut(f).unwrap().set_size(700.0, 200.0);
    ui.layout();
    paint(&mut ui, f);
    assert_eq!(shown(&ui), 5);
    assert!(ui.control(field).unwrap().visible() && ui.access_items(bar).is_empty());
    ui.control_mut(ids[0]).unwrap().set_width(400.0);
    paint(&mut ui, f);
    assert!(shown(&ui) < 5);
}

// ---------------------------------------------------------------------------
// F6, F7: as folhas modais

#[test]
fn the_modal_sheets_cover_the_form_and_return_to_their_place() {
    for class in ["NavigationDrawer", "BottomSheet", "SideSheet"] {
        let (mut ui, f) = setup(400.0, 600.0);
        let home = ui.add(Panel::new(400.0, 600.0), f);
        ui.control_mut(home).unwrap().set_align(Align::Client);
        let sheet = ui.create(class, Some(home)).unwrap();
        let behind = ui.add(Button::new("Atrás"), home);
        ui.control_mut(behind).unwrap().set_align(Align::Client);
        set(&mut ui, sheet, "open", false);
        ui.layout();
        let whole = ui.absolute_rect(behind).unwrap();
        let clicks = log(&mut ui, behind, "on_click");
        ui.set_focus(behind);
        set(&mut ui, sheet, "light_dismiss", true);
        set(&mut ui, sheet, "modal", true);
        set(&mut ui, sheet, "open", true);
        assert_eq!(ui.absolute_rect(behind).unwrap(), whole, "{class}: o conteúdo não encolhe");
        let veil = ui.parent(sheet).unwrap();
        assert_eq!(ui.class_name(veil), Some("ModalVeil"), "{class}");
        for _ in 0..4 {
            key(&mut ui, f, Key::Tab, Modifiers::default());
            assert_ne!(ui.focused(f), Some(behind), "{class}: o Tab não vai para trás do véu");
        }
        // Um ponto do véu fora da folha.
        let r = ui.absolute_rect(sheet).unwrap();
        let p = [PointF::new(5.0, 5.0), PointF::new(395.0, 5.0)].into_iter().find(|p| !r.contains(*p)).unwrap();
        click(&mut ui, f, p.x, p.y);
        assert!(!bool_of(&ui, sheet, "open"), "{class}: o toque no véu fecha");
        assert!(!ui.contains(veil), "{class}");
        ui.process_posted();
        assert_eq!(ui.parent(sheet), Some(home), "{class}");
        assert_eq!(ui.children(home)[0], sheet, "{class}: na mesma posição");
        assert!(clicks.borrow().is_empty(), "{class}: o clique não passou para trás");
        assert_eq!(ui.focused(f), Some(behind), "{class}: o foco volta");
    }
}

#[test]
fn the_animated_sheet_slides_in_and_out() {
    let (mut ui, f) = setup(400.0, 600.0);
    let sheet = ui.create("BottomSheet", Some(f)).unwrap();
    set(&mut ui, sheet, "open", false);
    set(&mut ui, sheet, "modal", true);
    set(&mut ui, sheet, "animated", true);
    ui.layout();
    set(&mut ui, sheet, "open", true);
    assert!(ui.in_transition(sheet), "entra deslizando");
    for t in 1..40 {
        ui.set_time(f64::from(t) * 0.05);
        ui.tick();
        paint(&mut ui, f);
    }
    assert!(!ui.in_transition(sheet) && ui.control(sheet).unwrap().visible());
    set(&mut ui, sheet, "open", false);
    assert!(ui.in_transition(sheet), "sai deslizando");
    assert!(ui.parent(sheet) != Some(f), "ainda no véu");
    for t in 40..80 {
        ui.set_time(f64::from(t) * 0.05);
        ui.tick();
        paint(&mut ui, f);
    }
    assert_eq!(ui.parent(sheet), Some(f), "no fim, de volta ao lugar");
    assert!(!ui.children(f).iter().any(|&c| ui.class_name(c) == Some("ModalVeil")));
}

// ---------------------------------------------------------------------------
// F8, F11, B31: os menus

fn main_menu() -> (Ui, ComponentId, ComponentId, Vec<ComponentId>) {
    let (mut ui, f) = setup(800.0, 600.0);
    let bar = ui.add(MainMenu::default(), f);
    let view = ui.add(MenuItem::new("Exibir"), bar);
    let items = ["Pequeno", "Médio", "Grande"].map(|t| ui.add(MenuItem::new(t), view)).to_vec();
    let _ = ui.add(MenuItem::new("Ajuda"), bar);
    ui.layout();
    paint(&mut ui, f);
    (ui, f, bar, items)
}

#[test]
fn only_one_item_of_a_group_stays_checked() {
    let (mut ui, f, bar, items) = main_menu();
    for &i in &items {
        set(&mut ui, i, "group_index", 1);
    }
    set(&mut ui, items[0], "checked", true);
    set(&mut ui, items[2], "shortcut", "Ctrl+3");
    let marks = |ui: &Ui| items.iter().map(|&i| bool_of(ui, i, "checked")).collect::<Vec<_>>();
    ui.access_action(bar, 0, ItemAction::Click);
    let menu = open_menu(&ui, f).unwrap();
    assert!(texts(&paint(&mut ui, f)).contains(&"●".to_string()), "a marca de opção");
    assert_eq!(ui.access_items(menu).iter().map(|i| i.checked).collect::<Vec<_>>(), [Some(true), Some(false), Some(false)]);
    ui.access_action(menu, 1, ItemAction::Click);
    ui.process_posted();
    assert_eq!(marks(&ui), [false, true, false], "o clique");
    // De novo no marcado: continua marcado.
    ui.access_action(bar, 0, ItemAction::Click);
    let menu = open_menu(&ui, f).unwrap();
    ui.access_action(menu, 1, ItemAction::Click);
    ui.process_posted();
    assert_eq!(marks(&ui), [false, true, false]);
    key(&mut ui, f, Key::Char('3'), Modifiers { ctrl: true, ..Default::default() });
    assert_eq!(marks(&ui), [false, false, true], "o atalho");
    set(&mut ui, items[0], "checked", true);
    assert_eq!(marks(&ui), [true, false, false], "o código");
}

fn tap_alt(ui: &mut Ui, f: ComponentId) {
    ui.key_down(f, KeyEvent { key: Key::Alt, modifiers: Modifiers { alt: true, ..Default::default() }, ..Default::default() });
    ui.key_up(f, KeyEvent { key: Key::Alt, ..Default::default() });
    ui.process_posted();
}

#[test]
fn alt_alone_opens_and_leaves_the_main_menu() {
    let (mut ui, f, _, _) = main_menu();
    let alt = Modifiers { alt: true, ..Default::default() };
    ui.key_down(f, KeyEvent { key: Key::Alt, modifiers: alt, ..Default::default() });
    assert!(open_menu(&ui, f).is_none(), "só ao soltar");
    ui.key_up(f, KeyEvent { key: Key::Alt, ..Default::default() });
    assert_eq!(menu_names(&ui, f), ["Pequeno", "Médio", "Grande"]);
    tap_alt(&mut ui, f);
    assert!(open_menu(&ui, f).is_none(), "de novo, sai do menu");
    // Com outra tecla, um clique, a roda ou a janela perdendo o foco no meio, não é o Alt sozinho.
    type Between = fn(&mut Ui, ComponentId);
    let between: [Between; 4] = [
        |ui, f| ui.key_down(f, KeyEvent { key: Key::Char('q'), modifiers: Modifiers { alt: true, ..Default::default() }, ..Default::default() }),
        |ui, f| click(ui, f, 400.0, 400.0),
        |ui, f| ui.wheel(f, WheelEvent { position: PointF::new(400.0, 400.0), ..Default::default() }),
        |ui, f| ui.cancel_alt_tap(f),
    ];
    for (i, act) in between.into_iter().enumerate() {
        ui.key_down(f, KeyEvent { key: Key::Alt, modifiers: alt, ..Default::default() });
        act(&mut ui, f);
        ui.key_up(f, KeyEvent { key: Key::Alt, ..Default::default() });
        ui.process_posted();
        assert!(open_menu(&ui, f).is_none(), "caso {i}");
    }
}

#[test]
fn going_diagonally_to_the_submenu_keeps_it_open() {
    let (mut ui, f) = setup(800.0, 600.0);
    let menu = ui.add(PopupMenu::default(), f);
    let first = ui.add(MenuItem::new("Exportar"), menu);
    for t in ["PDF", "Planilha", "Imagem", "Texto", "Página"] {
        ui.add(MenuItem::new(t), first);
    }
    let second = ui.add(MenuItem::new("Enviar"), menu);
    ui.add(MenuItem::new("E-mail"), second);
    ui.add(MenuItem::new("Fechar"), menu);
    ui.layout();
    PopupMenu::popup(&mut ui, menu, PointF::new(50.0, 50.0));
    ui.update_layout();
    let overlay = open_menu(&ui, f).unwrap();
    let row = |ui: &Ui, name: &str| ui.access_items(overlay).into_iter().find(|i| i.name == name).and_then(|i| i.rect);
    let r = row(&ui, "Exportar").unwrap();
    let enviar = row(&ui, "Enviar").unwrap();
    // Do meio do item, na diagonal, até a "Texto" (embaixo) do submenu: passa pelo "Enviar".
    let from = r.center();
    move_to(&mut ui, f, from.x, from.y);
    let target = row(&ui, "Texto").expect("o submenu aberto").center();
    let steps = 12;
    let mut crossed = false;
    for k in 1..=steps {
        ui.set_time(f64::from(k) * 0.02);
        ui.tick();
        let t = k as f32 / steps as f32;
        let p = PointF::new(from.x + (target.x - from.x) * t, from.y + (target.y - from.y) * t);
        crossed |= enviar.contains(p);
        move_to(&mut ui, f, p.x, p.y);
        assert!(row(&ui, "Texto").is_some(), "o submenu fechou no passo {k}");
    }
    assert!(crossed, "o teste passa por cima do outro item");
    // Descendo em linha reta, troca na hora.
    move_to(&mut ui, f, from.x, from.y);
    move_to(&mut ui, f, from.x, enviar.center().y);
    assert!(row(&ui, "Texto").is_none() && row(&ui, "E-mail").is_some());
    // Na diagonal e parado no meio do caminho: depois da espera, vale o item sob o mouse.
    move_to(&mut ui, f, from.x, from.y);
    move_to(&mut ui, f, from.x + 40.0, enviar.y + 4.0);
    assert!(row(&ui, "Texto").is_some());
    ui.advance(1.0);
    ui.process_posted();
    assert!(row(&ui, "Texto").is_none() && row(&ui, "E-mail").is_some());
}

// ---------------------------------------------------------------------------
// F9: o sentido por form e por fluxo

#[test]
fn the_direction_can_be_chosen_by_form_and_by_flow() {
    let (mut ui, f) = setup(400.0, 300.0);
    let side = ui.add(Panel::new(100.0, 300.0), f);
    ui.control_mut(side).unwrap().set_align(Align::Left);
    let flow = ui.add(FlowLayout::default(), f);
    ui.control_mut(flow).unwrap().set_rect(100.0, 0.0, 300.0, 100.0);
    let chip = ui.add(Panel::new(50.0, 20.0), flow);
    let other = ui.add_root(Form::new("outro", 400.0, 300.0));
    let docked = ui.add(Panel::new(100.0, 300.0), other);
    ui.control_mut(docked).unwrap().set_align(Align::Left);
    ui.layout();
    set(&mut ui, f, "bidi_mode", PropValue::Enum("right_to_left".into()));
    assert_eq!(ui.bounds(side).unwrap().x, 300.0, "o left do form espelhado fica à direita");
    assert_eq!(ui.bounds(chip).unwrap().x, 250.0, "a fila começa pela direita (o leading)");
    assert_eq!(ui.bounds(docked).unwrap().x, 0.0, "o outro form fica como estava");
    // Só o fluxo, ao contrário do form.
    set(&mut ui, flow, "bidi_mode", PropValue::Enum("left_to_right".into()));
    assert_eq!(ui.bounds(chip).unwrap().x, 0.0);
    set(&mut ui, f, "bidi_mode", PropValue::Enum("inherit".into()));
    set(&mut ui, flow, "bidi_mode", PropValue::Enum("right_to_left".into()));
    assert_eq!(ui.bounds(side).unwrap().x, 0.0);
    assert_eq!(ui.bounds(chip).unwrap().x, 250.0);
    // Com o app em árabe, um form pode ficar da esquerda para a direita.
    ui.set_right_to_left(true);
    set(&mut ui, f, "bidi_mode", PropValue::Enum("left_to_right".into()));
    assert_eq!(ui.bounds(side).unwrap().x, 0.0);
    assert_eq!(ui.bounds(docked).unwrap().x, 300.0);
}

// ---------------------------------------------------------------------------
// F10, O7: NavigationRail, BottomNavigation e o fundo

#[test]
fn the_rail_scrolls_when_the_destinations_do_not_fit() {
    let (mut ui, f) = setup(400.0, 300.0);
    let rail = ui.add(NavigationRail::default(), f);
    set(&mut ui, rail, "items", PropValue::List((0..10).map(|i| format!("D{i}")).collect()));
    ui.layout();
    let changes = log(&mut ui, rail, "on_change");
    paint(&mut ui, f);
    ui.set_focus(rail);
    key(&mut ui, f, Key::End, Modifiers::default());
    let ops = paint(&mut ui, f);
    let last = ops.iter().find_map(|op| if let Op::Text { text, rect, .. } = op { (text.to_string() == "D9").then_some(*rect) } else { None });
    assert!(last.is_some_and(|r| r.bottom() <= 300.0), "o último à vista: {last:?}");
    ui.wheel(f, WheelEvent { position: PointF::new(40.0, 150.0), delta: PointF::new(0.0, 2000.0), ..Default::default() });
    paint(&mut ui, f);
    let first = ui.access_items(rail)[0].rect.unwrap();
    click_in(&mut ui, f, first);
    assert_eq!(changes.borrow().last().map(String::as_str), Some("0"), "rolado ao topo, o clique é no primeiro");
}

#[test]
fn the_bottom_navigation_keeps_the_rest_in_a_menu() {
    let (mut ui, f) = setup(400.0, 300.0);
    let nav = ui.add(BottomNavigation::default(), f);
    set(&mut ui, nav, "items", PropValue::List((0..7).map(|i| format!("D{i}")).collect()));
    ui.layout();
    assert!(texts(&paint(&mut ui, f)).contains(&"D6".to_string()), "sem limite, todos");
    set(&mut ui, nav, "max_items", 4);
    let shown = texts(&paint(&mut ui, f));
    assert!(shown.contains(&"D2".to_string()) && shown.contains(&"Mais".to_string()) && !shown.contains(&"D3".to_string()), "{shown:?}");
    let changes = log(&mut ui, nav, "on_change");
    let r = ui.absolute_rect(nav).unwrap();
    click(&mut ui, f, r.right() - 20.0, r.center().y);
    assert_eq!(menu_names(&ui, f), ["D3", "D4", "D5", "D6"]);
    let menu = open_menu(&ui, f).unwrap();
    ui.access_action(menu, 2, ItemAction::Click);
    ui.process_posted();
    assert_eq!(*changes.borrow(), ["5"]);
    assert_eq!(ui.get_prop(nav, "item_index").unwrap(), PropValue::Int(5));
}

#[test]
fn the_navigation_uses_the_style_background() {
    let red = Color::rgb(200, 10, 20);
    for class in ["NavigationDrawer", "NavigationRail", "MainMenu"] {
        let (mut ui, f) = setup(400.0, 300.0);
        let id = ui.create(class, Some(f)).unwrap();
        ui.layout();
        let filled = |ui: &mut Ui| {
            let mut canvas = RecordingCanvas::new(None);
            ui.paint(id, &mut canvas);
            canvas.ops.iter().any(|op| matches!(op, Op::FillRect { color, .. } if *color == red))
        };
        assert!(!filled(&mut ui), "{class}");
        ui.set_prop(id, "fill", red).unwrap();
        assert!(filled(&mut ui), "{class}: o fill próprio");
        ui.set_prop(id, "fill", PropValue::Null).unwrap();
        let mut theme = ui.theme().clone();
        theme.styles.insert(class.into(), Style::new(StyleProps { fill: Some(ColorRef::Value(red)), ..Default::default() }));
        ui.set_theme(theme);
        assert!(filled(&mut ui), "{class}: o estilo do tema");
    }
}

// ---------------------------------------------------------------------------
// B26, O6: AppBar

#[test]
fn each_app_bar_action_has_its_hint_and_its_name() {
    let (mut ui, f) = setup(400.0, 300.0);
    let bar = ui.add(AppBar::default(), f);
    set(&mut ui, bar, "action_hints", PropValue::List(vec!["Buscar".into(), "Mais opções".into()]));
    ui.layout();
    paint(&mut ui, f);
    let items = ui.access_items(bar);
    let find = |name: &str| items.iter().find(|i| i.name == name).and_then(|i| i.rect).unwrap_or_else(|| panic!("{name}: {items:?}"));
    let (a, b) = (find("Buscar").center(), find("Mais opções").center());
    let hint_at = |ui: &mut Ui, p: PointF| {
        move_to(ui, f, p.x, p.y);
        ui.advance(5.0);
        ui.visible_hint(f).map(|h| h.0)
    };
    assert_eq!(hint_at(&mut ui, a).as_deref(), Some("Buscar"));
    assert_eq!(hint_at(&mut ui, b).as_deref(), Some("Mais opções"));
    assert_eq!(hint_at(&mut ui, PointF::new(180.0, 30.0)), None, "no título, a dica da barra (nenhuma)");
    ui.pointer_leave(f);
    assert_eq!(ui.get_prop(bar, "hint").unwrap(), PropValue::String(String::new()));
}

/// O título comprido termina em "…", antes das ações, em todos os tamanhos.
#[test]
fn a_long_app_bar_title_is_cut_with_an_ellipsis() {
    let title = "Um título muito comprido, que não cabe na barra de um celular estreito de jeito nenhum";
    for look in [Look::Material3, Look::Ios7, Look::Ios26] {
        for size in ["small", "center", "medium", "large"] {
            let (mut ui, f) = setup(360.0, 600.0);
            let mut theme = ui.theme().clone();
            theme.look = look;
            ui.set_theme(theme);
            let bar = ui.add(AppBar::default(), f);
            set(&mut ui, bar, "title", title);
            set(&mut ui, bar, "size", PropValue::Enum(size.into()));
            ui.layout();
            let ops = paint(&mut ui, f);
            let (rect, style) = ops.iter().find_map(|op| if let Op::Text { text, rect, style } = op { (text.to_string() == title).then(|| (*rect, style.clone())) } else { None }).unwrap();
            assert!(style.trimming != Trimming::None, "{look:?} {size}");
            assert!(rect.x >= 0.0 && rect.right() <= 360.0, "{look:?} {size}: {rect:?}");
        }
    }
}

// ---------------------------------------------------------------------------
// D6: ScrollBox nos dois eixos

#[test]
fn the_scroll_box_rolls_on_both_axes() {
    let (mut ui, f) = setup(300.0, 200.0);
    let b = ui.add(ScrollBox::default(), f);
    ui.control_mut(b).unwrap().set_align(Align::Client);
    let big = ui.add(Panel::new(900.0, 800.0), b);
    ui.control_mut(big).unwrap().set_rect(0.0, 0.0, 900.0, 800.0);
    set(&mut ui, b, "both", true);
    ui.layout();
    let wheel = |ui: &mut Ui, x: f32, y: f32, shift: bool| {
        ui.wheel(f, WheelEvent { position: PointF::new(100.0, 100.0), delta: PointF::new(x, y), modifiers: Modifiers { shift, ..Default::default() }, ..Default::default() });
        ui.update_layout();
    };
    let place = |ui: &Ui| ui.absolute_rect(big).unwrap().origin();
    wheel(&mut ui, 0.0, -50.0, false);
    assert_eq!((place(&ui).x, place(&ui).y), (0.0, -50.0));
    wheel(&mut ui, -30.0, 0.0, false);
    assert_eq!((place(&ui).x, place(&ui).y), (-30.0, -50.0), "um eixo não desfaz o outro");
    wheel(&mut ui, 0.0, -20.0, true);
    assert_eq!((place(&ui).x, place(&ui).y), (-50.0, -50.0), "o Shift com a roda vai para o lado");
    // As duas barras: a de baixo arrasta para o lado.
    paint(&mut ui, f);
    down(&mut ui, f, 30.0, 196.0);
    move_to(&mut ui, f, 280.0, 196.0);
    up(&mut ui, f, 280.0, 196.0);
    assert!(place(&ui).x < -400.0 && place(&ui).y == -50.0, "{:?}", place(&ui));
}
