//! O item de menu com submenu também recebe o clique, e o `content` põe um controle do form
//! (botões, um frame) dentro do item enquanto o menu está aberto (pedido do autor em 17/11).

use std::cell::Cell;
use std::rc::Rc;

use aylis_controls::{Button, Form, MenuItem, PopupMenu};
use aylis_core::{ComponentId, PointF, PointerEvent, PropValue, Ui};

fn form(ui: &mut Ui) -> ComponentId {
    aylis_controls::register(ui);
    ui.add_root(Form::new("teste", 600.0, 400.0))
}

fn overlay(ui: &Ui, f: ComponentId) -> Option<ComponentId> {
    ui.children(f).iter().copied().find(|&c| ui.class_name(c) == Some("MenuOverlay"))
}

fn press(ui: &mut Ui, f: ComponentId, p: PointF) {
    let e = PointerEvent { position: p, ..Default::default() };
    ui.pointer_down(f, e);
    ui.pointer_up(f, e);
}

fn counter(ui: &mut Ui, id: ComponentId) -> Rc<Cell<u32>> {
    let n = Rc::new(Cell::new(0));
    let c = n.clone();
    ui.on(id, "on_click", move |_, _, _| c.set(c.get() + 1));
    n
}

#[test]
fn the_parent_of_a_submenu_receives_the_click_and_the_menu_stays_open() {
    let mut ui = Ui::new();
    let f = form(&mut ui);
    let menu = ui.add(PopupMenu::default(), f);
    let parent = ui.add(MenuItem::new("Exportar"), menu);
    ui.add(MenuItem::new("PDF"), parent);
    let clicks = counter(&mut ui, parent);
    PopupMenu::popup(&mut ui, menu, PointF::new(20.0, 20.0));
    let o = overlay(&ui, f).expect("o menu abriu");
    let row = ui.access_items(o)[0].rect.unwrap();
    press(&mut ui, f, PointF::new(row.x + 10.0, row.y + row.height / 2.0));
    assert_eq!(clicks.get(), 1, "o clique no item pai chega ao app");
    assert!(overlay(&ui, f).is_some(), "o menu continua aberto, com o submenu");
    assert_eq!(ui.access_items(o).len(), 2, "o submenu está à vista");

    // close() fecha pelo código.
    ui.invoke(menu, "close", &[]).unwrap();
    ui.process_posted();
    assert!(overlay(&ui, f).is_none());
}

#[test]
fn the_item_content_is_shown_in_the_item_and_given_back_on_close() {
    let mut ui = Ui::new();
    let f = form(&mut ui);
    let menu = ui.add(PopupMenu::default(), f);
    let item = ui.add(MenuItem::new("Microfone"), menu);
    // Um botão do form, invisível, mostrado no item.
    let toggle = ui.add(Button::new("Ativar"), f);
    ui.control_mut(toggle).unwrap().set_rect(5.0, 300.0, 70.0, 40.0).set_visible(false);
    ui.set_prop(item, "content", PropValue::Component(Some(toggle))).unwrap();
    let toggled = counter(&mut ui, toggle);
    let item_clicks = counter(&mut ui, item);

    PopupMenu::popup(&mut ui, menu, PointF::new(20.0, 20.0));
    let o = overlay(&ui, f).unwrap();
    assert_eq!(ui.parent(toggle), Some(o), "emprestado ao menu aberto");
    let row = ui.access_items(o)[0].rect.unwrap();
    assert!(row.height >= 46.0, "a linha cresce até a altura do conteúdo: {row:?}");
    ui.update_layout();
    let cb = ui.control(toggle).unwrap();
    let r = cb.bounds();
    assert!(cb.visible() && r.right() <= row.right() && r.x > row.x + 60.0, "à direita, à frente do texto: {r:?} em {row:?}");

    // Clicar no botão é do botão: o item não dispara e o menu fica aberto.
    press(&mut ui, f, PointF::new(r.x + r.width / 2.0, r.y + r.height / 2.0));
    assert_eq!((toggled.get(), item_clicks.get()), (1, 0));
    assert!(overlay(&ui, f).is_some(), "o menu fica aberto");

    // Fechou: o botão volta como estava.
    ui.invoke(menu, "close", &[]).unwrap();
    ui.process_posted();
    assert_eq!(ui.parent(toggle), Some(f));
    ui.update_layout();
    let cb = ui.control(toggle).unwrap();
    assert!(!cb.visible());
    assert_eq!((cb.left(), cb.top(), cb.width(), cb.height()), (5.0, 300.0, 70.0, 40.0), "a posição de antes");
}

#[test]
fn an_item_without_text_gives_the_whole_row_to_the_content() {
    let mut ui = Ui::new();
    let f = form(&mut ui);
    let menu = ui.add(PopupMenu::default(), f);
    let item = ui.add(MenuItem::new(""), menu);
    let panel = ui.add(Button::new("x"), f);
    ui.control_mut(panel).unwrap().set_rect(0.0, 0.0, 120.0, 50.0).set_visible(false);
    ui.set_prop(item, "content", PropValue::Component(Some(panel))).unwrap();
    PopupMenu::popup(&mut ui, menu, PointF::new(20.0, 20.0));
    let o = overlay(&ui, f).unwrap();
    let row = ui.access_items(o)[0].rect.unwrap();
    ui.update_layout();
    let r = ui.control(panel).unwrap().bounds();
    assert!((r.width - (row.width - 8.0)).abs() < 0.5 && r.height == 50.0, "{r:?} em {row:?}");
}

/// O `item_height` e o `separator_height` do estilo `PopupMenu` valem também no menu do form.
#[test]
fn the_popup_menu_rows_follow_the_theme_sizes() {
    let mut ui = Ui::new();
    let f = form(&mut ui);
    let mut theme = ui.theme().clone();
    let props = aylis_core::StyleProps { item_height: Some(40.0), separator_height: Some(15.0), ..Default::default() };
    theme.styles.insert("PopupMenu".into(), aylis_core::Style::new(props));
    ui.set_theme(theme);
    let menu = ui.add(PopupMenu::default(), f);
    ui.add(MenuItem::new("Abrir"), menu);
    ui.add(MenuItem::new("-"), menu);
    ui.add(MenuItem::new("Sair"), menu);
    PopupMenu::popup(&mut ui, menu, PointF::new(20.0, 20.0));
    let o = overlay(&ui, f).expect("o menu abriu");
    let rows: Vec<_> = ui.access_items(o).iter().filter_map(|i| i.rect).collect();
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[0].height, 40.0);
    assert_eq!(rows[1].y - rows[0].bottom(), 15.0, "a divisória do tema");
}

/// Com o foco num botão do `content`: o Enter é do botão, as setas andam pelos itens (e o
/// teclado volta ao menu) e o Esc fecha, devolvendo o foco a quem o tinha antes do menu (antes
/// ele ficava no botão devolvido e escondido, que levava as teclas seguintes).
#[test]
fn arrows_and_escape_go_to_the_menu_with_the_focus_in_the_content() {
    use aylis_controls::Edit;
    use aylis_core::{Key, KeyEvent};
    let key = |ui: &mut Ui, f: ComponentId, key: Key| {
        ui.key_down(f, KeyEvent { key, ..Default::default() });
        ui.key_up(f, KeyEvent { key, ..Default::default() });
        ui.process_events();
    };
    let mut ui = Ui::new();
    let f = form(&mut ui);
    ui.show(f).unwrap();
    let edit = ui.add(Edit::new("antes"), f);
    ui.control_mut(edit).unwrap().set_rect(5.0, 360.0, 100.0, 30.0);
    let menu = ui.add(PopupMenu::default(), f);
    let first = ui.add(MenuItem::new("Microfone"), menu);
    ui.add(MenuItem::new("Câmera"), menu);
    let third = ui.add(MenuItem::new("Tela"), menu);
    let toggle = ui.add(Button::new("Ativar"), f);
    ui.control_mut(toggle).unwrap().set_rect(5.0, 300.0, 70.0, 40.0).set_visible(false);
    ui.set_prop(first, "content", PropValue::Component(Some(toggle))).unwrap();
    let toggled = counter(&mut ui, toggle);
    let chosen = counter(&mut ui, third);
    ui.update_layout();
    ui.set_focus(edit);
    assert_eq!(ui.focused(f), Some(edit));

    let open = |ui: &mut Ui| -> ComponentId {
        PopupMenu::popup(ui, menu, PointF::new(20.0, 20.0));
        ui.update_layout();
        overlay(ui, f).expect("o menu abriu")
    };
    // Clica o botão do conteúdo e deixa o foco nele (o clique ou o Tab o levariam até ali).
    let click_toggle = |ui: &mut Ui| {
        let r = ui.control(toggle).unwrap().bounds();
        press(ui, f, PointF::new(r.x + r.width / 2.0, r.y + r.height / 2.0));
        ui.set_focus(toggle);
    };
    let marked = |ui: &Ui, o: ComponentId| -> Vec<bool> { ui.access_items(o).iter().map(|i| i.selected).collect() };

    // O clique no botão do conteúdo leva o foco a ele; o Enter é do botão.
    let o = open(&mut ui);
    click_toggle(&mut ui);
    assert_eq!(toggled.get(), 1);
    assert_eq!(ui.focused(f), Some(toggle), "o foco no botão do conteúdo");
    key(&mut ui, f, Key::Enter);
    assert_eq!(toggled.get(), 2, "o Enter clica o botão");
    assert!(overlay(&ui, f).is_some(), "o menu fica aberto");

    // As setas andam entre os itens e levam o teclado de volta ao menu.
    key(&mut ui, f, Key::Down);
    assert_eq!(marked(&ui, o), [true, false, false]);
    assert_eq!(ui.focused(f), Some(o), "o teclado voltou ao menu");
    key(&mut ui, f, Key::Up);
    assert_eq!(marked(&ui, o), [false, false, true], "a seta para cima dá a volta");
    // O Enter agora escolhe o item marcado (o menu fecha e o foco volta ao campo).
    key(&mut ui, f, Key::Enter);
    assert_eq!((chosen.get(), toggled.get()), (1, 2));
    assert!(overlay(&ui, f).is_none());
    assert_eq!(ui.focused(f), Some(edit));

    // O Esc com o foco no botão fecha o menu e devolve o foco ao campo, não ao botão.
    open(&mut ui);
    click_toggle(&mut ui);
    assert_eq!(toggled.get(), 3);
    assert_eq!(ui.focused(f), Some(toggle));
    key(&mut ui, f, Key::Escape);
    assert!(overlay(&ui, f).is_none(), "o Esc fechou o menu");
    assert_eq!(ui.parent(toggle), Some(f), "o botão voltou ao lugar");
    assert_eq!(ui.focused(f), Some(edit), "o foco voltou a quem o tinha antes do menu");
    key(&mut ui, f, Key::Enter);
    assert_eq!(toggled.get(), 3, "o botão escondido não leva mais as teclas");
}

/// O submenu com um item só de `content` (sem texto) mede o conteúdo pela largura de antes do
/// empréstimo: passar de novo pelo item pai não faz o submenu crescer a cada medida.
#[test]
fn a_submenu_with_a_content_only_item_keeps_its_width() {
    let mut ui = Ui::new();
    let f = form(&mut ui);
    let menu = ui.add(PopupMenu::default(), f);
    let parent = ui.add(MenuItem::new("Mover para"), menu);
    ui.add(MenuItem::new("Excluir"), menu);
    let item = ui.add(MenuItem::new(""), parent);
    let field = ui.add(Button::new("Nova seção"), f);
    ui.control_mut(field).unwrap().set_rect(0.0, 0.0, 220.0, 32.0).set_visible(false);
    ui.set_prop(item, "content", PropValue::Component(Some(field))).unwrap();
    PopupMenu::popup(&mut ui, menu, PointF::new(20.0, 20.0));
    let o = overlay(&ui, f).unwrap();
    let rows = ui.access_items(o);
    let on_parent = rows[0].rect.unwrap();
    // Fora dos dois painéis: o submenu fica aberto, e voltar ao item pai o mede de novo.
    let outside = aylis_core::RectF::new(500.0, 300.0, 10.0, 10.0);
    let hover = |ui: &mut Ui, r: aylis_core::RectF| {
        ui.pointer_move(f, PointerEvent { position: PointF::new(r.x + 10.0, r.y + r.height / 2.0), ..Default::default() });
        for _ in 0..40 {
            ui.set_time(ui.time() + 0.05);
            ui.tick();
            ui.process_posted();
            ui.update_layout();
        }
    };
    let mut widths = Vec::new();
    for _ in 0..4 {
        hover(&mut ui, outside);
        hover(&mut ui, on_parent);
        let sub = ui.access_items(o).last().and_then(|i| i.rect).expect("o submenu abriu");
        widths.push(sub.width);
    }
    assert!(widths.iter().all(|&w| (w - widths[0]).abs() < 0.5), "o submenu não cresce: {widths:?}");
}

/// Com o foco num campo do `content`, o Espaço, as letras e o Enter que o campo não marca como
/// tratados não escolhem o item marcado nem saltam pela letra: digitar um espaço no nome abria
/// o item sob o mouse.
#[test]
fn typing_in_a_content_field_does_not_choose_the_marked_item() {
    use aylis_controls::Edit;
    use aylis_core::{Key, KeyEvent};
    let key = |ui: &mut Ui, f: ComponentId, key: Key| {
        ui.key_down(f, KeyEvent { key, ..Default::default() });
        ui.key_up(f, KeyEvent { key, ..Default::default() });
        ui.process_events();
    };
    let mut ui = Ui::new();
    let f = form(&mut ui);
    ui.show(f).unwrap();
    let menu = ui.add(PopupMenu::default(), f);
    let rename = ui.add(MenuItem::new(""), menu);
    let delete = ui.add(MenuItem::new("Excluir"), menu);
    let field = ui.add(Edit::new("nome"), f);
    ui.control_mut(field).unwrap().set_rect(5.0, 300.0, 120.0, 30.0).set_visible(false);
    ui.set_prop(rename, "content", PropValue::Component(Some(field))).unwrap();
    let deleted = counter(&mut ui, delete);
    ui.update_layout();
    PopupMenu::popup(&mut ui, menu, PointF::new(20.0, 20.0));
    ui.update_layout();
    let o = overlay(&ui, f).expect("o menu abriu");
    // Marca o "Excluir" (como o mouse em cima) e põe o foco no campo.
    key(&mut ui, f, Key::Down);
    key(&mut ui, f, Key::Down);
    let marked: Vec<bool> = ui.access_items(o).iter().map(|i| i.selected).collect();
    assert_eq!(marked, [false, true]);
    ui.set_focus(field);
    assert_eq!(ui.focused(f), Some(field));
    for k in [Key::Space, Key::Char('e'), Key::Enter, Key::Home, Key::End] {
        key(&mut ui, f, k);
        assert_eq!(deleted.get(), 0, "{k:?} no campo escolheu o item marcado");
        assert!(overlay(&ui, f).is_some(), "{k:?} no campo fechou o menu");
        assert_eq!(ui.focused(f), Some(field), "{k:?} tirou o foco do campo");
    }
    // O Esc continua fechando.
    key(&mut ui, f, Key::Escape);
    assert!(overlay(&ui, f).is_none());
}
