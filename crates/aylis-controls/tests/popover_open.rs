//! O `Popover` aberto por um botão: o mesmo botão fecha, o `on_open` escolhe o lugar e as
//! animações `trigger: open` fazem a entrada e a saída.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

fn setup() -> (Ui, ComponentId, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("x", 600.0, 400.0));
    ui.show(form).unwrap();
    let button = ui.add(Button::new("Esforço"), form);
    ui.control_mut(button).unwrap().set_rect(40.0, 300.0, 80.0, 30.0);
    let pop = ui.add(Popover::default(), form);
    ui.control_mut(pop).unwrap().set_rect(0.0, 0.0, 200.0, 120.0);
    ui.add(Label::new("opções"), pop);
    ui.layout();
    (ui, form, button, pop)
}

fn press(ui: &mut Ui, form: ComponentId, at: PointF) {
    let e = PointerEvent { position: at, button: PointerButton::Primary, ..Default::default() };
    ui.pointer_down(form, e);
    ui.pointer_up(form, e);
    ui.process_events();
    ui.layout();
}

/// Avança o relógio do `Ui` (animações e timers).
fn advance(ui: &mut Ui, to: f64) {
    ui.set_time(to);
    ui.process_posted();
    ui.tick();
    ui.run_timers();
    ui.process_events();
    ui.layout();
}

/// O botão que abre também fecha: o clique nele não conta como fora do popover (que fecharia e
/// o `on_click` abriria de novo).
#[test]
fn the_button_that_opens_the_popover_also_closes_it() {
    let (mut ui, form, button, pop) = setup();
    let opened = Rc::new(RefCell::new(0));
    let o = opened.clone();
    ui.on(button, "on_click", move |ui, _, _| {
        if Popover::is_open(ui, pop) {
            Popover::close(ui, pop);
        } else {
            *o.borrow_mut() += 1;
            Popover::popup(ui, pop, button).unwrap();
        }
    });
    let on_button = PointF::new(80.0, 315.0);
    press(&mut ui, form, on_button);
    assert!(Popover::is_open(&ui, pop), "o primeiro clique abre");
    press(&mut ui, form, on_button);
    assert!(!Popover::is_open(&ui, pop), "o segundo clique no mesmo botão fecha");
    assert_eq!(*opened.borrow(), 1, "e não reabre");
    press(&mut ui, form, on_button);
    assert!(Popover::is_open(&ui, pop));
    press(&mut ui, form, PointF::new(550.0, 20.0));
    assert!(!Popover::is_open(&ui, pop), "o clique fora continua fechando");
}

/// O `on_open` vem com o popover já no lugar padrão e pode mudar o lugar; ele acompanha o botão
/// com a distância escolhida.
#[test]
fn on_open_places_the_popover_and_the_offset_follows_the_anchor() {
    let (mut ui, form, button, pop) = setup();
    ui.on(pop, "on_open", move |ui, sender, _| {
        // Centralizado sobre o botão, 10 pontos acima.
        let b = ui.control(button).unwrap().bounds();
        let (w, h) = (ui.control(sender).unwrap().width(), ui.control(sender).unwrap().height());
        ui.set_prop(sender, "left", b.x + (b.width - w) / 2.0).unwrap();
        ui.set_prop(sender, "top", b.y - h - 10.0).unwrap();
    });
    Popover::popup(&mut ui, pop, button).unwrap();
    ui.layout();
    let r = ui.absolute_rect(pop).unwrap();
    assert_eq!((r.x, r.y), (40.0 + (80.0 - 200.0) / 2.0, 300.0 - 120.0 - 10.0), "o lugar do on_open");
    // O botão anda (a janela mudou): o popover vai junto, com a mesma distância.
    ui.control_mut(button).unwrap().set_rect(140.0, 250.0, 80.0, 30.0);
    ui.invalidate();
    ui.layout();
    let r = ui.absolute_rect(pop).unwrap();
    assert_eq!((r.x, r.y), (140.0 - 60.0, 250.0 - 130.0), "acompanha com a distância do on_open");
    let _ = form;
}

/// `trigger: open`: a entrada anima ao abrir; ao fechar, a saída volta ao valor inicial e o
/// popover só some (e avisa em `on_close`) quando ela termina; abrir no meio da saída volta dali.
#[test]
fn open_animations_play_in_and_out() {
    let (mut ui, _form, button, pop) = setup();
    let fade = PropertyAnimation::float("opacity", 1.0).with_trigger(Trigger::Open).with_duration(200.0).with_easing(Easing::Linear);
    let fade = ui.add(FloatAnimation(fade), pop);
    ui.set_prop(fade, "start_value", 0.0).unwrap();
    let closed = Rc::new(RefCell::new(0));
    let c = closed.clone();
    ui.on(pop, "on_close", move |_, _, _| *c.borrow_mut() += 1);
    let opacity = |ui: &Ui| ui.get_prop(pop, "opacity").unwrap().to_f64().unwrap();

    advance(&mut ui, 1.0);
    Popover::popup(&mut ui, pop, button).unwrap();
    advance(&mut ui, 1.0);
    assert!(opacity(&ui) < 0.01, "começa transparente: {}", opacity(&ui));
    advance(&mut ui, 1.1);
    assert!((opacity(&ui) - 0.5).abs() < 0.05, "no meio da entrada: {}", opacity(&ui));
    advance(&mut ui, 1.3);
    assert!((opacity(&ui) - 1.0).abs() < 0.01);

    Popover::close(&mut ui, pop);
    advance(&mut ui, 1.3);
    assert!(!Popover::is_open(&ui, pop), "fechando já não conta como aberto");
    assert!(ui.control(pop).unwrap().visible(), "mas continua na tela durante a saída");
    advance(&mut ui, 1.4);
    assert!((opacity(&ui) - 0.5).abs() < 0.05, "no meio da saída: {}", opacity(&ui));
    assert_eq!(*closed.borrow(), 0, "o on_close só no fim");

    // Abre de novo no meio da saída: volta do ponto em que estava, sem pulo.
    Popover::popup(&mut ui, pop, button).unwrap();
    advance(&mut ui, 1.4);
    assert!((opacity(&ui) - 0.5).abs() < 0.05, "sem pulo: {}", opacity(&ui));
    advance(&mut ui, 1.8);
    assert!(Popover::is_open(&ui, pop));
    assert_eq!(*closed.borrow(), 0, "a saída cancelada não fecha");

    // Pelo clique fora também anima.
    let e = PointerEvent { position: PointF::new(550.0, 20.0), button: PointerButton::Primary, ..Default::default() };
    ui.pointer_down(_form, e);
    ui.pointer_up(_form, e);
    advance(&mut ui, 1.9);
    assert!(ui.control(pop).unwrap().visible());
    advance(&mut ui, 2.2);
    assert!(!ui.control(pop).unwrap().visible(), "some quando a saída termina");
    assert_eq!(*closed.borrow(), 1);
    let _ = fade;
}

/// Os arquivos guardados na memória valem como recurso para os controles (o `Image`), por cima
/// do serviço do app, até serem tirados.
#[test]
fn memory_resources_are_read_before_the_app_files() {
    let (mut ui, form, _, _) = setup();
    // O controle guarda os bytes como estão (quem decodifica é o renderizador).
    let png = vec![0x89, b'P', b'N', b'G', 1, 2, 3];
    ui.put_resource("anexos/1.png", png.clone());
    assert_eq!(ui.services().resources.as_ref().unwrap().read("anexos/1.png"), Some(png.clone()));
    assert_eq!(ui.services().resources.as_ref().unwrap().list("anexos/"), vec!["anexos/1.png".to_string()]);
    let image = ui.add(ImageView::default(), form);
    ui.set_prop(image, "image", "anexos/1.png").unwrap();
    assert!(ui.get::<ImageView>(image).unwrap().current_image(&ui).is_some(), "o Image mostra a da memória");
    assert!(ui.remove_resource("anexos/1.png"));
    assert!(!ui.remove_resource("anexos/1.png"), "já tirado");
    assert_eq!(ui.services().resources.as_ref().unwrap().read("anexos/1.png"), None);
}

/// Aberto acima do botão, o popover que cresce (a lista que filtra enquanto se digita) fica com a
/// borda de baixo no lugar e sobe; a posição pedida no `on_open` conta dessa borda; aberto
/// embaixo, cresce para baixo como antes. À esquerda, a borda direita fica.
#[test]
fn the_popover_keeps_the_edge_of_the_side_it_opened() {
    let (mut ui, _form, button, pop) = setup();
    ui.set_prop(pop, "placement", PropValue::Enum("top".into())).unwrap();
    ui.set_prop(pop, "gap", 8.0).unwrap();
    Popover::popup(&mut ui, pop, button).unwrap();
    ui.layout();
    let opened = ui.absolute_rect(pop).unwrap();
    assert_eq!(opened.bottom(), 300.0 - 8.0, "acima do botão: {opened:?}");
    ui.control_mut(pop).unwrap().set_height(220.0);
    ui.layout();
    let grown = ui.absolute_rect(pop).unwrap();
    assert_eq!(grown.bottom(), opened.bottom(), "a borda de baixo no lugar: {grown:?}");
    assert_eq!(grown.height, 220.0);
    // O botão desce (a janela ou o conteúdo mudou): o popover vai junto, pela mesma borda.
    ui.control_mut(button).unwrap().set_rect(40.0, 340.0, 80.0, 30.0);
    ui.layout();
    assert_eq!(ui.absolute_rect(pop).unwrap().bottom(), 340.0 - 8.0);
    Popover::close(&mut ui, pop);
    ui.process_events();

    // À esquerda: a borda direita fica.
    ui.control_mut(button).unwrap().set_rect(400.0, 100.0, 80.0, 30.0);
    ui.control_mut(pop).unwrap().set_rect(0.0, 0.0, 200.0, 120.0);
    ui.set_prop(pop, "placement", PropValue::Enum("left".into())).unwrap();
    ui.layout();
    Popover::popup(&mut ui, pop, button).unwrap();
    ui.layout();
    let left = ui.absolute_rect(pop).unwrap();
    assert_eq!(left.right(), 400.0 - 8.0, "à esquerda do botão: {left:?}");
    ui.control_mut(pop).unwrap().set_width(300.0);
    ui.layout();
    let wider = ui.absolute_rect(pop).unwrap();
    assert_eq!(wider.right(), left.right(), "a borda direita no lugar: {left:?} → {wider:?}");
    Popover::close(&mut ui, pop);
    ui.process_events();

    // Embaixo: cresce para baixo, como antes.
    ui.control_mut(pop).unwrap().set_rect(0.0, 0.0, 200.0, 120.0);
    ui.set_prop(pop, "placement", PropValue::Enum("bottom".into())).unwrap();
    ui.control_mut(button).unwrap().set_rect(40.0, 40.0, 80.0, 30.0);
    ui.layout();
    Popover::popup(&mut ui, pop, button).unwrap();
    ui.layout();
    let below = ui.absolute_rect(pop).unwrap();
    ui.control_mut(pop).unwrap().set_height(200.0);
    ui.layout();
    assert_eq!(ui.absolute_rect(pop).unwrap().y, below.y);
}

/// A posição que o app ajusta no `on_open` conta da borda presa: aberto acima, 10 pontos mais
/// para cima, o popover que cresce de 100 para 220 fica com a borda de baixo onde o ajuste a
/// pôs (e não onde o serviço de popup a pôs); aberto à esquerda, 10 pontos mais para a
/// esquerda, a borda direita fica onde o ajuste a pôs ao alargar (item 12).
#[test]
fn the_edge_moved_in_on_open_stays_when_the_popover_grows() {
    // Acima: a borda de baixo.
    let (mut ui, _form, button, pop) = setup();
    ui.control_mut(pop).unwrap().set_height(100.0);
    ui.set_prop(pop, "placement", PropValue::Enum("top".into())).unwrap();
    ui.set_prop(pop, "gap", 8.0).unwrap();
    ui.on(pop, "on_open", move |ui, sender, _| {
        let top = ui.control(sender).unwrap().top();
        ui.set_prop(sender, "top", top - 10.0).unwrap();
    });
    Popover::popup(&mut ui, pop, button).unwrap();
    ui.process_events();
    ui.layout();
    let opened = ui.absolute_rect(pop).unwrap();
    assert_eq!(opened.bottom(), 300.0 - 8.0 - 10.0, "o ajuste do on_open: {opened:?}");
    ui.control_mut(pop).unwrap().set_height(220.0);
    ui.layout();
    let grown = ui.absolute_rect(pop).unwrap();
    assert_eq!(grown.height, 220.0);
    assert_eq!(grown.bottom(), 300.0 - 8.0 - 10.0, "a borda de baixo onde o on_open mandou: {opened:?} → {grown:?}");

    // À esquerda: a borda direita.
    let (mut ui, _form, button, pop) = setup();
    ui.control_mut(button).unwrap().set_rect(400.0, 100.0, 80.0, 30.0);
    ui.set_prop(pop, "placement", PropValue::Enum("left".into())).unwrap();
    ui.set_prop(pop, "gap", 8.0).unwrap();
    ui.layout();
    ui.on(pop, "on_open", move |ui, sender, _| {
        let left = ui.control(sender).unwrap().left();
        ui.set_prop(sender, "left", left - 10.0).unwrap();
    });
    Popover::popup(&mut ui, pop, button).unwrap();
    ui.process_events();
    ui.layout();
    let opened = ui.absolute_rect(pop).unwrap();
    assert_eq!(opened.right(), 400.0 - 8.0 - 10.0, "o ajuste do on_open: {opened:?}");
    ui.control_mut(pop).unwrap().set_width(300.0);
    ui.layout();
    let wider = ui.absolute_rect(pop).unwrap();
    assert_eq!(wider.width, 300.0);
    assert_eq!(wider.right(), 400.0 - 8.0 - 10.0, "a borda direita onde o on_open mandou: {opened:?} → {wider:?}");
}
