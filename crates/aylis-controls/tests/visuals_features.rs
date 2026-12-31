//! Os visuais: o teclado do `SpeedDial` e da `TitleBar`, o menu da janela, a `Timeline` que rola, o
//! limite do `ToastStack`, o `on_move` do `Joystick`, o que o leitor de tela lê nos que são
//! pintados inteiros e o segundo dedo.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::automation::{ItemAction, ItemRole};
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

fn key(ui: &mut Ui, f: ComponentId, key: Key) {
    ui.key_down(f, KeyEvent { key, ..Default::default() });
    ui.process_posted();
    ui.update_layout();
}

fn paint(ui: &mut Ui, f: ComponentId) -> Vec<Op> {
    ui.update_layout();
    let mut canvas = RecordingCanvas::new(None);
    ui.paint(f, &mut canvas);
    ui.process_posted();
    canvas.ops
}

fn texts(ops: &[Op]) -> Vec<String> {
    ops.iter().filter_map(|op| if let Op::Text { text, .. } = op { Some(text.to_string()) } else { None }).collect()
}

fn log(ui: &mut Ui, id: ComponentId, event: &str) -> Rc<RefCell<Vec<String>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let out = seen.clone();
    ui.on(id, event, move |_, _, args| {
        out.borrow_mut().push(match args {
            EventArgs::Value(PropValue::Int(v)) => v.to_string(),
            EventArgs::Text(t) => t.clone(),
            _ => String::new(),
        });
    });
    seen
}

fn list(items: &[&str]) -> PropValue {
    PropValue::List(items.iter().map(|s| s.to_string()).collect())
}

fn is_open(ui: &Ui, id: ComponentId) -> bool {
    ui.get_prop(id, "open").unwrap().to_bool().unwrap()
}

#[test]
fn the_speed_dial_works_with_the_keyboard_and_says_when_it_opens() {
    let (mut ui, f) = setup(500.0, 500.0);
    let s = ui.add(SpeedDial::default(), f);
    ui.control_mut(s).unwrap().set_rect(220.0, 220.0, 56.0, 56.0);
    let count = ui.get_prop(s, "icons").unwrap();
    assert!(matches!(count, PropValue::List(ref l) if l.len() >= 2));
    let (opened, closed, actions) = (log(&mut ui, s, "on_open"), log(&mut ui, s, "on_close"), log(&mut ui, s, "on_item"));
    paint(&mut ui, f);
    assert!(ui.tab_order(f).contains(&s), "entra no Tab");
    ui.set_focus(s);
    key(&mut ui, f, Key::Enter);
    assert!(is_open(&ui, s));
    assert_eq!(opened.borrow().len(), 1);
    key(&mut ui, f, Key::Up);
    key(&mut ui, f, Key::Space);
    assert_eq!(*actions.borrow(), ["1"], "a seta anda e o Espaço escolhe");
    assert!(!is_open(&ui, s));
    assert_eq!(closed.borrow().len(), 1);
    key(&mut ui, f, Key::Enter);
    key(&mut ui, f, Key::Escape);
    assert!(!is_open(&ui, s));
    assert_eq!((opened.borrow().len(), closed.borrow().len(), actions.borrow().len()), (2, 2, 1));
    // Pelo código, sem aviso.
    ui.set_prop(s, "open", true).unwrap();
    ui.process_posted();
    assert_eq!(opened.borrow().len(), 2);
}

#[test]
fn the_speed_dial_opens_to_the_chosen_side() {
    for (direction, dx, dy) in [("up", 0.0, -1.0), ("down", 0.0, 1.0), ("left", -1.0, 0.0), ("right", 1.0, 0.0)] {
        let (mut ui, f) = setup(900.0, 500.0);
        let s = ui.add(SpeedDial::default(), f);
        // O botão fica à direita do controle; abrindo para a direita, à esquerda.
        let x = if direction == "right" { 420.0 } else { 296.0 };
        ui.control_mut(s).unwrap().set_anchors(Anchors::LEFT.union(Anchors::TOP)).set_rect(x, 220.0, 180.0, 56.0);
        if direction != "up" {
            ui.set_prop(s, "direction", PropValue::Enum(direction.into())).unwrap();
        }
        ui.layout();
        ui.set_prop(s, "open", true).unwrap();
        paint(&mut ui, f);
        ui.process_posted();
        paint(&mut ui, f);
        let actions = log(&mut ui, s, "on_item");
        let layer = ui.children(f).iter().copied().find(|&c| ui.class_name(c) == Some("SpeedDialActions")).unwrap();
        let origin = ui.absolute_rect(layer).unwrap();
        let places: Vec<PointF> = ui.access_items(layer).iter().map(|i| i.rect.unwrap().offset(origin.x, origin.y).center()).collect();
        // Cada uma mais longe do botão, para o lado pedido.
        let mut last = 28.0;
        for p in &places {
            let along = (p.x - 448.0) * dx + (p.y - 248.0) * dy;
            assert!(along > last, "{direction}: {places:?}");
            last = along;
        }
        ui.pointer_down(f, at(places[0].x, places[0].y));
        ui.pointer_up(f, at(places[0].x, places[0].y));
        ui.process_posted();
        assert_eq!(*actions.borrow(), ["0"], "{direction}");
    }
}

/// O controle da largura do botão: o nome da ação, à esquerda dele, também pega o clique.
#[test]
fn a_narrow_speed_dial_takes_the_click_on_the_name() {
    let (mut ui, f) = setup(900.0, 500.0);
    let s = ui.add(SpeedDial::default(), f);
    ui.control_mut(s).unwrap().set_anchors(Anchors::LEFT.union(Anchors::TOP)).set_rect(420.0, 400.0, 56.0, 56.0);
    ui.layout();
    ui.set_prop(s, "open", true).unwrap();
    paint(&mut ui, f);
    ui.process_posted();
    paint(&mut ui, f);
    let actions = log(&mut ui, s, "on_item");
    let layer = ui.children(f).iter().copied().find(|&c| ui.class_name(c) == Some("SpeedDialActions")).unwrap();
    let origin = ui.absolute_rect(layer).unwrap();
    let first = ui.access_items(layer)[0].rect.unwrap().offset(origin.x, origin.y);
    assert!((first.right() - 468.0).abs() < 1.0 && first.x < 415.0, "na linha do botão, com o nome para fora: {first:?}");
    ui.pointer_down(f, at(first.x + 4.0, first.center().y));
    ui.pointer_up(f, at(first.x + 4.0, first.center().y));
    ui.process_posted();
    assert_eq!(*actions.borrow(), ["0"]);
}

#[test]
fn the_title_bar_buttons_work_with_the_keyboard_when_asked() {
    let (mut ui, f) = setup(600.0, 400.0);
    let bar = ui.add(TitleBar::default(), f);
    ui.layout();
    assert!(!ui.tab_order(f).contains(&bar), "fora do Tab por padrão, como na barra do Windows");
    ui.set_prop(bar, "can_focus", true).unwrap();
    ui.set_focus(bar);
    let _ = ui.take_window_commands();
    key(&mut ui, f, Key::Enter);
    key(&mut ui, f, Key::Right);
    key(&mut ui, f, Key::Space);
    let commands: Vec<_> = ui.take_window_commands().into_iter().map(|(_, c)| c).collect();
    assert_eq!(commands, [WindowCommand::Minimize, WindowCommand::ToggleMaximize]);
    let ring = ui.theme().color("focus_ring");
    let ops = paint(&mut ui, f);
    let r = ops.iter().find_map(|op| if let Op::StrokeRect { rect, color, .. } = op { (*color == ring).then_some(*rect) } else { None });
    assert!(r.is_some_and(|r| r.x > 600.0 - 92.0 && r.right() < 600.0 - 46.0), "o anel no maximizar: {r:?}");
}

#[test]
fn the_title_bar_buttons_are_read_and_pressed_by_the_screen_reader() {
    let (mut ui, f) = setup(600.0, 400.0);
    let bar = ui.add(TitleBar::default(), f);
    ui.layout();
    let items = ui.access_items(bar);
    assert_eq!(items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Minimizar", "Maximizar", "Fechar"]);
    assert!(items.iter().all(|i| i.role == ItemRole::Button && i.rect.is_some()));
    let _ = ui.take_window_commands();
    assert!(ui.access_action(bar, 0, ItemAction::Click));
    assert_eq!(ui.take_window_commands(), vec![(f, WindowCommand::Minimize)]);
}

#[test]
fn the_window_menu_opens_with_the_right_button_and_alt_space() {
    let (mut ui, f) = setup(600.0, 400.0);
    let bar = ui.add(TitleBar::default(), f);
    ui.layout();
    let _ = ui.take_window_commands();
    let right = |ui: &mut Ui, x: f32| {
        let e = PointerEvent { button: PointerButton::Secondary, ..at(x, 12.0) };
        ui.pointer_down(f, e);
        ui.pointer_up(f, e);
        ui.process_posted();
        ui.take_window_commands()
    };
    let alt_space = |ui: &mut Ui| {
        ui.key_down(f, KeyEvent { key: Key::Space, modifiers: Modifiers { alt: true, ..Default::default() }, ..Default::default() });
        ui.process_posted();
        ui.take_window_commands()
    };
    assert!(right(&mut ui, 200.0).is_empty() && alt_space(&mut ui).is_empty(), "desligado por padrão");
    ui.set_prop(bar, "window_menu", true).unwrap();
    assert_eq!(right(&mut ui, 200.0), vec![(f, WindowCommand::ShowMenu(200, 12))]);
    assert!(right(&mut ui, 590.0).is_empty(), "nos botões, não");
    assert_eq!(alt_space(&mut ui), vec![(f, WindowCommand::ShowMenu(0, 36))]);
}

#[test]
fn a_long_timeline_scrolls_when_asked() {
    let (mut ui, f) = setup(300.0, 200.0);
    let t = ui.add(Timeline::default(), f);
    ui.control_mut(t).unwrap().set_rect(0.0, 0.0, 300.0, 200.0);
    let items: Vec<_> = (0..20).map(|i| serde_json::json!({ "title": format!("Evento {i}") })).collect();
    ui.set_prop(t, "items", serde_json::Value::from(items).to_string()).unwrap();
    ui.layout();
    let wheel = |ui: &mut Ui, y: f32, touch: bool| {
        ui.wheel(f, WheelEvent { position: PointF::new(100.0, 100.0), delta: PointF::new(0.0, y), touch, ..Default::default() });
    };
    let first_y = |ui: &mut Ui| {
        paint(ui, f).iter().find_map(|op| if let Op::Text { text, rect, .. } = op { (text.to_string() == "Evento 0").then_some(rect.y) } else { None })
    };
    let still = first_y(&mut ui);
    wheel(&mut ui, -100.0, false);
    assert_eq!(first_y(&mut ui), still, "desligado, não rola");
    assert!(!ui.tab_order(f).contains(&t));

    ui.set_prop(t, "scrollable", true).unwrap();
    let top = first_y(&mut ui).unwrap();
    wheel(&mut ui, -20.0, true);
    assert_eq!(first_y(&mut ui), Some(top - 20.0), "o dedo leva junto");
    wheel(&mut ui, -5000.0, false);
    let shown = texts(&paint(&mut ui, f));
    assert!(shown.contains(&"Evento 19".to_string()) && !shown.contains(&"Evento 5".to_string()), "só pinta o que aparece: {shown:?}");
    ui.set_focus(t);
    key(&mut ui, f, Key::Home);
    assert_eq!(first_y(&mut ui), Some(top));
    key(&mut ui, f, Key::End);
    assert!(texts(&paint(&mut ui, f)).contains(&"Evento 19".to_string()));
    // Menos eventos: não fica rolada para o vazio.
    ui.set_prop(t, "items", r#"[{"title": "Evento 0"}]"#).unwrap();
    assert_eq!(first_y(&mut ui), Some(top));
}

#[test]
fn the_toast_stack_shows_at_most_the_chosen_number() {
    let (mut ui, f) = setup(400.0, 900.0);
    let t = ui.add(ToastStack::default(), f);
    ui.control_mut(t).unwrap().set_rect(0.0, 0.0, 400.0, 900.0);
    ui.layout();
    ui.set_time(0.0);
    let show = |ui: &mut Ui, title: &str| {
        ui.invoke(t, "show", &[title.into(), "".into(), PropValue::Enum("info".into()), PropValue::Int(3000)]).unwrap();
    };
    for title in ["A", "B", "C", "D"] {
        show(&mut ui, title);
    }
    let shown = |ui: &mut Ui| -> Vec<String> { texts(&paint(ui, f)).into_iter().filter(|s| ["A", "B", "C", "D"].contains(&s.as_str())).collect() };
    assert_eq!(shown(&mut ui).len(), 4, "sem limite, quantos couberem");
    ui.set_prop(t, "max_visible", PropValue::Int(2)).unwrap();
    let (mut ui, f, t) = {
        // Do começo, com o limite: os dois últimos esperam sem perder o prazo.
        let (mut ui, f) = setup(400.0, 900.0);
        let t = ui.add(ToastStack::default(), f);
        ui.control_mut(t).unwrap().set_rect(0.0, 0.0, 400.0, 900.0);
        ui.set_prop(t, "max_visible", PropValue::Int(2)).unwrap();
        ui.set_time(0.0);
        ui.layout();
        (ui, f, t)
    };
    for title in ["A", "B", "C", "D"] {
        ui.invoke(t, "show", &[title.into(), "".into(), PropValue::Enum("info".into()), PropValue::Int(3000)]).unwrap();
    }
    let mut seen: Vec<Vec<String>> = Vec::new();
    for step in 0..200 {
        ui.set_time(f64::from(step) * 0.05);
        ui.tick();
        let now: Vec<String> = texts(&paint(&mut ui, f)).into_iter().filter(|s| ["A", "B", "C", "D"].contains(&s.as_str())).collect();
        if seen.last() != Some(&now) {
            seen.push(now);
        }
    }
    let at = |names: [&str; 2]| seen.iter().position(|s| names.iter().all(|n| s.contains(&n.to_string())));
    assert!(at(["A", "B"]).is_some() && at(["C", "D"]) > at(["A", "B"]), "{seen:?}");
    assert!(!seen.iter().any(|s| s.contains(&"A".to_string()) && s.contains(&"C".to_string()) && s.contains(&"B".to_string())), "{seen:?}");
    assert_eq!(ui.invoke(t, "count", &[]), Ok(PropValue::Int(0)), "todos passaram");
}

#[test]
fn the_painted_controls_are_read_and_clicked_by_the_screen_reader() {
    let (mut ui, f) = setup(600.0, 600.0);
    let crumb = ui.add(Breadcrumb::default(), f);
    ui.set_prop(crumb, "items", list(&["Início", "Clientes", "Ana"])).unwrap();
    let steps = ui.add(Stepper::default(), f);
    ui.control_mut(steps).unwrap().set_rect(0.0, 60.0, 600.0, 80.0);
    ui.set_prop(steps, "items", list(&["Dados", "Endereço", "Fim"])).unwrap();
    ui.set_prop(steps, "step", PropValue::Int(1)).unwrap();
    let banner = ui.add(Banner::default(), f);
    ui.control_mut(banner).unwrap().set_rect(0.0, 200.0, 600.0, 60.0);
    let snack = ui.add(Snackbar::default(), f);
    let pages = ui.create("PageControl", Some(f)).unwrap();
    ui.control_mut(pages).unwrap().set_rect(0.0, 300.0, 300.0, 100.0);
    ui.set_prop(pages, "count", PropValue::Int(3)).unwrap();
    paint(&mut ui, f);

    let changes = log(&mut ui, crumb, "on_change");
    let items = ui.access_items(crumb);
    assert_eq!(items.iter().map(|i| (i.name.as_str(), i.selected)).collect::<Vec<_>>(), [("Início", false), ("Clientes", false), ("Ana", true)]);
    assert!(ui.access_action(crumb, 1, ItemAction::Click));
    assert!(!ui.access_action(crumb, 2, ItemAction::Click), "a atual não navega");
    ui.process_posted();
    assert_eq!(*changes.borrow(), ["1"]);

    let items = ui.access_items(steps);
    assert_eq!(items.iter().map(|i| i.selected).collect::<Vec<_>>(), [false, true, false]);
    assert!(items.iter().all(|i| i.rect.is_some()));
    for i in 0..3 {
        let can = !ui.access_items(steps)[i].disabled;
        if i != 1 {
            assert_eq!(ui.access_action(steps, i, ItemAction::Click), can, "{i}");
        }
    }

    assert!(ui.access_items(banner).is_empty(), "sem ×, nada");
    ui.set_prop(banner, "closable", true).unwrap();
    paint(&mut ui, f);
    assert_eq!(ui.access_items(banner)[0].name, "Fechar");
    assert!(ui.access_action(banner, 0, ItemAction::Click));
    ui.process_posted();
    assert!(!ui.control(banner).unwrap().visible());

    let action = log(&mut ui, snack, "on_action");
    assert!(ui.access_items(snack).is_empty());
    ui.invoke(snack, "enqueue", &["Apagado".into(), "Desfazer".into()]).unwrap();
    paint(&mut ui, f);
    ui.set_time(1.0);
    ui.tick();
    paint(&mut ui, f);
    assert_eq!(ui.access_items(snack).iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Desfazer"]);
    assert!(ui.access_action(snack, 0, ItemAction::Click));
    ui.process_posted();
    assert_eq!(action.borrow().len(), 1);

    assert_eq!(ui.access_items(pages).len(), 3);
}

#[test]
fn the_joystick_says_where_it_is_in_the_event() {
    let (mut ui, f) = setup(300.0, 300.0);
    let j = ui.add(Joystick::default(), f);
    ui.layout();
    let (moves, changes) = (log(&mut ui, j, "on_move"), log(&mut ui, j, "on_change"));
    let c = ui.absolute_rect(j).unwrap().center();
    ui.pointer_down(f, at(c.x, c.y));
    ui.pointer_move(f, at(c.x + 200.0, c.y));
    ui.process_posted();
    let last: JoystickPosition = serde_json::from_str(moves.borrow().last().unwrap()).unwrap();
    assert!((last.x - 1.0).abs() < 1e-4 && last.y.abs() < 1e-4, "{last:?}");
    assert_eq!(moves.borrow().len(), changes.borrow().len(), "junto com o on_change");
    ui.pointer_up(f, at(c.x + 200.0, c.y));
    ui.process_posted();
    let last: JoystickPosition = serde_json::from_str(moves.borrow().last().unwrap()).unwrap();
    assert_eq!(last, JoystickPosition::default(), "solto, volta ao centro");
}

/// Dois dedos: um no `Joystick` e outro num botão, ao mesmo tempo, sem um derrubar o outro.
#[test]
fn a_second_finger_presses_a_button_without_letting_the_joystick_go() {
    let (mut ui, f) = setup(400.0, 300.0);
    let j = ui.add(Joystick::default(), f);
    ui.control_mut(j).unwrap().set_rect(0.0, 100.0, 150.0, 150.0);
    let b = ui.add(Button::new("Pular"), f);
    ui.control_mut(b).unwrap().set_rect(250.0, 150.0, 100.0, 40.0);
    ui.layout();
    let clicks = log(&mut ui, b, "on_click");
    let finger = |id: u64, x: f32, y: f32| PointerEvent { kind: PointerKind::Touch, pointer_id: id, ..at(x, y) };
    let x = |ui: &Ui| ui.get_prop(j, "x").unwrap().to_f64().unwrap();
    ui.pointer_down(f, finger(1, 75.0, 175.0));
    ui.pointer_move(f, finger(1, 140.0, 175.0));
    let pushed = x(&ui);
    assert!(pushed > 0.5);
    ui.pointer_down(f, finger(2, 300.0, 170.0));
    assert_eq!(x(&ui), pushed, "o joystick continua onde estava");
    ui.pointer_move(f, finger(1, 10.0, 175.0));
    assert!(x(&ui) < -0.5, "e ainda segue o dedo dele");
    ui.pointer_up(f, finger(2, 300.0, 170.0));
    ui.process_posted();
    assert_eq!(clicks.borrow().len(), 1, "o botão foi apertado");
    assert!(x(&ui) < -0.5);
    ui.pointer_up(f, finger(1, 10.0, 175.0));
    assert_eq!(x(&ui), 0.0);
}
