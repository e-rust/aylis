//! ScrollBox, Splitter, Expander e Frame: o teclado, o clique no trilho, o limite do outro lado
//! da divisória, o filho que o app escondeu e o `form` do Frame em execução (achados B2, B3,
//! B4, B5, B14 e a decisão D7 da auditoria de 10/12).

use aylis_controls::*;
use aylis_core::*;

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let f = ui.add_root(Form::new("teste", 800.0, 600.0));
    (ui, f)
}

fn pe(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), ..Default::default() }
}

fn key(ui: &mut Ui, f: ComponentId, key: Key) {
    ui.key_down(f, KeyEvent { key, ..Default::default() });
}

fn scroll_position(ui: &Ui, sb: ComponentId) -> f64 {
    ui.get_prop(sb, "scroll_position").unwrap().to_f64().unwrap()
}

/// Uma caixa 200 × 100 com um botão e dez rótulos de 30 empilhados (330 de conteúdo).
fn scroll_box(ui: &mut Ui, f: ComponentId) -> (ComponentId, ComponentId) {
    let sb = ui.add(ScrollBox::default(), f);
    ui.control_mut(sb).unwrap().set_rect(0.0, 0.0, 200.0, 100.0);
    let button = ui.add(Button::new("primeiro"), sb);
    ui.control_mut(button).unwrap().set_align(Align::Top).set_height(30.0);
    for i in 0..10 {
        let l = ui.add(Label::new(format!("linha {i}")), sb);
        ui.control_mut(l).unwrap().set_align(Align::Top).set_height(30.0);
    }
    ui.layout();
    (sb, button)
}

#[test]
fn scroll_box_keys_that_the_focused_control_does_not_use_scroll() {
    let (mut ui, f) = setup();
    let (sb, button) = scroll_box(&mut ui, f);
    let max = 330.0 - 100.0;
    ui.set_focus(button);
    key(&mut ui, f, Key::PageDown);
    assert_eq!(scroll_position(&ui, sb), 100.0, "PageDown anda uma página");
    key(&mut ui, f, Key::End);
    assert_eq!(scroll_position(&ui, sb), max, "End vai ao fim");
    key(&mut ui, f, Key::Up);
    assert!(scroll_position(&ui, sb) < max, "↑ anda um passo");
    key(&mut ui, f, Key::Home);
    assert_eq!(scroll_position(&ui, sb), 0.0, "Home volta ao começo");
}

#[test]
fn scroll_box_click_on_the_track_pages() {
    let (mut ui, f) = setup();
    let (sb, _) = scroll_box(&mut ui, f);
    // O polegar está em cima; o clique perto do fim do trilho anda uma página.
    ui.pointer_move(f, pe(195.0, 95.0));
    ui.pointer_down(f, pe(195.0, 95.0));
    ui.pointer_up(f, pe(195.0, 95.0));
    assert_eq!(scroll_position(&ui, sb), 100.0, "o clique no trilho anda uma página");
    // Acima do polegar, volta.
    ui.pointer_down(f, pe(195.0, 2.0));
    ui.pointer_up(f, pe(195.0, 2.0));
    assert_eq!(scroll_position(&ui, sb), 0.0);
}

/// Painel `left` de 150, a divisória e o `client`, num form de 800.
fn splitter(ui: &mut Ui, f: ComponentId) -> (ComponentId, ComponentId, ComponentId) {
    let left = ui.add(Panel::default(), f);
    ui.control_mut(left).unwrap().set_align(Align::Left).set_width(150.0);
    let sp = ui.add(Splitter::new(Align::Left), f);
    let client = ui.add(Panel::default(), f);
    ui.control_mut(client).unwrap().set_align(Align::Client);
    ui.layout();
    (left, sp, client)
}

#[test]
fn splitter_keeps_the_other_side_in_the_form() {
    let (mut ui, f) = setup();
    let (left, sp, client) = splitter(&mut ui, f);
    ui.pointer_move(f, pe(153.0, 300.0));
    ui.pointer_down(f, pe(153.0, 300.0));
    for x in [400.0, 900.0, 2000.0] {
        ui.pointer_move(f, pe(x, 300.0));
        ui.layout();
    }
    ui.pointer_up(f, pe(2000.0, 300.0));
    ui.layout();
    let (s, c) = (ui.absolute_rect(sp).unwrap(), ui.absolute_rect(client).unwrap());
    assert!(s.right() <= 800.0, "a divisória ficou no form: {s:?}");
    assert_eq!(c.width, 60.0, "o outro lado guarda o `min_size`");
    assert_eq!(ui.absolute_rect(left).unwrap().width, 800.0 - 6.0 - 60.0);
}

#[test]
fn splitter_arrows_move_it_when_it_takes_focus() {
    let (mut ui, f) = setup();
    let (left, sp, _) = splitter(&mut ui, f);
    // Por padrão fica fora do Tab (forms que já existem não mudam).
    assert!(!ui.set_focus(sp));
    ui.set_prop(sp, "can_focus", true).unwrap();
    assert!(ui.set_focus(sp));
    key(&mut ui, f, Key::Right);
    ui.layout();
    assert_eq!(ui.absolute_rect(left).unwrap().width, 160.0, "→ anda 10");
    ui.key_down(f, KeyEvent { key: Key::Left, modifiers: Modifiers { ctrl: true, ..Default::default() }, ..Default::default() });
    ui.layout();
    assert_eq!(ui.absolute_rect(left).unwrap().width, 159.0, "Ctrl+← anda 1");
}

#[test]
fn expander_keeps_a_child_the_app_hid() {
    let (mut ui, f) = setup();
    let ex = ui.add(Expander::new("Detalhes"), f);
    ui.control_mut(ex).unwrap().set_rect(0.0, 0.0, 300.0, 200.0);
    let shown = ui.add(Label::new("a"), ex);
    let hidden = ui.add(Label::new("escondido"), ex);
    ui.control_mut(hidden).unwrap().set_visible(false);
    ui.layout();
    ui.set_prop(ex, "expanded", false).unwrap();
    ui.layout();
    assert!(!ui.control(shown).unwrap().visible(), "fechado, os filhos somem");
    ui.set_prop(ex, "expanded", true).unwrap();
    ui.layout();
    assert!(ui.control(shown).unwrap().visible());
    assert!(!ui.control(hidden).unwrap().visible(), "o filho que o app escondeu continua escondido");
}

#[test]
fn frame_refuses_another_form_once_the_content_is_in() {
    let (mut ui, f) = setup();
    let frame = ui.add(Frame::new("Cabecalho"), f);
    // Antes do conteúdo (o form carregando), o `form` muda à vontade.
    ui.set_prop(frame, "form", "Rodape").unwrap();
    ui.add(Label::new("conteúdo"), frame);
    ui.set_prop(frame, "form", "Rodape").expect("o mesmo valor passa (o recarregar do JSON)");
    let err = ui.set_prop(frame, "form", "Outro").expect_err("trocar o form em execução é recusado");
    assert!(err.to_string().contains("create_in"), "o erro diz o caminho: {err}");
    assert_eq!(ui.get_prop(frame, "form").unwrap(), PropValue::String("Rodape".into()));
}

#[test]
fn frame_form_changes_freely_in_the_designer() {
    let (mut ui, f) = setup();
    ui.set_design_mode(true);
    let frame = ui.add(Frame::new("Cabecalho"), f);
    ui.add(Label::new("conteúdo"), frame);
    ui.set_prop(frame, "form", "Outro").expect("no designer o form muda");
}
