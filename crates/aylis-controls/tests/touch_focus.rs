//! O toque e o foco (23/12, relatado num iPhone): tocar onde nada recebe foco tira o foco do
//! campo, e o teclado da tela fecha; o botão que recusa o foco e os menus e listas abertos o
//! mantêm. E os dois toques do dedo, que nunca caem no mesmo ponto, selecionam a palavra.

use aylis_controls::*;
use aylis_core::*;

fn event(kind: PointerKind, x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), kind, click_count: 1, ..Default::default() }
}

fn tap(ui: &mut Ui, form: ComponentId, kind: PointerKind, x: f32, y: f32) {
    ui.pointer_down(form, event(kind, x, y));
    ui.pointer_up(form, event(kind, x, y));
}

/// Um form com o `Edit` em (10, 10), já com o foco.
fn setup() -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let f = ui.add_root(Form::new("teste", 500.0, 400.0));
    ui.show(f).unwrap();
    let e = ui.add(Edit::new("olá mundo bonito"), f);
    ui.control_mut(e).unwrap().set_rect(10.0, 10.0, 300.0, 32.0);
    ui.set_prop(e, "auto_select", false).unwrap();
    ui.layout();
    ui.set_time(1.0);
    assert!(ui.set_focus(e));
    (ui, f, e)
}

fn add(ui: &mut Ui, class: &str, parent: ComponentId, y: f32) -> ComponentId {
    let c = ui.create(class, Some(parent)).unwrap();
    ui.control_mut(c).unwrap().set_rect(10.0, y, 200.0, 40.0);
    ui.layout();
    c
}

#[test]
fn a_tap_on_the_background_takes_the_focus_from_the_field() {
    let (mut ui, f, e) = setup();
    tap(&mut ui, f, PointerKind::Touch, 400.0, 350.0);
    assert_eq!(ui.focused(f), None, "o fundo do form");
    ui.set_focus(e);
    let panel = add(&mut ui, "Panel", f, 100.0);
    add(&mut ui, "Label", panel, 0.0);
    ui.set_time(3.0);
    tap(&mut ui, f, PointerKind::Touch, 20.0, 110.0);
    assert_eq!(ui.focused(f), None, "o texto num painel");
}

/// No computador, o clique no fundo deixa o foco onde está, como sempre foi.
#[test]
fn a_mouse_click_on_the_background_keeps_the_focus() {
    let (mut ui, f, e) = setup();
    tap(&mut ui, f, PointerKind::Mouse, 400.0, 350.0);
    assert_eq!(ui.focused(f), Some(e));
}

#[test]
fn a_control_that_declines_the_focus_keeps_it_in_the_field() {
    let (mut ui, f, e) = setup();
    let b = add(&mut ui, "Button", f, 100.0);
    ui.set_prop(b, "can_focus", false).unwrap();
    tap(&mut ui, f, PointerKind::Touch, 20.0, 110.0);
    assert_eq!(ui.focused(f), Some(e));
}

#[test]
fn scrolling_with_the_finger_keeps_the_focus() {
    let (mut ui, f, e) = setup();
    ui.pointer_down(f, event(PointerKind::Touch, 400.0, 350.0));
    ui.pointer_move(f, event(PointerKind::Touch, 400.0, 250.0));
    ui.pointer_up(f, event(PointerKind::Touch, 400.0, 250.0));
    assert_eq!(ui.focused(f), Some(e));
}

/// A camada aberta pelo serviço de popup (o menu, a lista) não tira o foco do campo; mas, com o
/// campo dentro dela (uma folha com um formulário), o fundo dela é como o do form.
#[test]
fn a_tap_in_an_open_layer_keeps_the_focus_of_a_field_outside_it() {
    let (mut ui, f, e) = setup();
    let layer = ui.open_popup_at(e, Panel::new(200.0, 100.0), RectF::new(100.0, 200.0, 200.0, 100.0), PopupOptions::default());
    ui.layout();
    tap(&mut ui, f, PointerKind::Touch, 120.0, 280.0);
    assert_eq!(ui.focused(f), Some(e), "o campo de fora");
    let inner = ui.add(Edit::new("dentro"), layer);
    ui.control_mut(inner).unwrap().set_rect(10.0, 10.0, 100.0, 32.0);
    ui.layout();
    assert!(ui.set_focus(inner));
    ui.set_time(3.0);
    tap(&mut ui, f, PointerKind::Touch, 280.0, 280.0);
    assert_eq!(ui.focused(f), None, "o campo de dentro");
}

/// 7,7 por letra: "mundo" vai da 4 à 9.
#[test]
fn two_taps_apart_select_the_word_and_two_clicks_apart_do_not() {
    let select = |kind, dx: f32| {
        let (mut ui, f, e) = setup();
        let x = 60.0;
        tap(&mut ui, f, kind, x, 26.0);
        ui.set_time(1.2);
        tap(&mut ui, f, kind, x + dx, 30.0);
        ui.get::<Edit>(e).unwrap().selection()
    };
    let near = select(PointerKind::Touch, 0.0);
    assert_ne!(near.0, near.1, "dois toques quase no mesmo ponto");
    assert_eq!(select(PointerKind::Touch, 12.0), near, "a 12 pontos um do outro");
    let apart = select(PointerKind::Touch, 60.0);
    assert_ne!(apart.0, apart.1, "a 60 pontos ainda seleciona, como no campo do Android");
    let far = select(PointerKind::Touch, 110.0);
    assert_eq!(far.0, far.1, "a 110 pontos são dois toques");
    let mouse = select(PointerKind::Mouse, 12.0);
    assert_eq!(mouse.0, mouse.1, "o mouse continua com 4");
}

/// Rolar em dois empurrões rápidos que começam perto um do outro não é um duplo toque.
#[test]
fn a_swipe_does_not_count_as_the_first_tap() {
    let (mut ui, f, _) = setup();
    let count = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen = count.clone();
    ui.on(f, "on_dbl_click", move |_, _, _| seen.set(seen.get() + 1));
    ui.pointer_down(f, event(PointerKind::Touch, 400.0, 350.0));
    ui.pointer_move(f, event(PointerKind::Touch, 400.0, 250.0));
    ui.pointer_up(f, event(PointerKind::Touch, 400.0, 250.0));
    ui.set_time(1.3);
    tap(&mut ui, f, PointerKind::Touch, 405.0, 345.0);
    assert_eq!(count.get(), 0);
    ui.set_time(1.5);
    tap(&mut ui, f, PointerKind::Touch, 400.0, 350.0);
    assert_eq!(count.get(), 1, "dois toques de verdade");
    // Fora de um campo de texto, 60 pontos são dois toques (os itens vizinhos de uma lista).
    ui.set_time(3.0);
    tap(&mut ui, f, PointerKind::Touch, 400.0, 350.0);
    ui.set_time(3.2);
    tap(&mut ui, f, PointerKind::Touch, 460.0, 350.0);
    assert_eq!(count.get(), 1);
}
