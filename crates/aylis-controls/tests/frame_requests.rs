//! Quem pede quadro: só a janela do form que mudou ou que anima. Com um form animando, as
//! outras janelas repintavam inteiras a cada quadro (01/12), e o mouse andando no fundo de um
//! form pedia quadros sem nada marcado, cada um a janela inteira (08/11).

use aylis_controls::{Form, Label};
use aylis_core::*;

/// Dois forms abertos (duas janelas), cada um com um rótulo, já pintados uma vez.
fn two_windows() -> (Ui, ComponentId, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    let a = ui.add_root(Form::new("Anima", 400.0, 300.0));
    let moving = ui.add(Label::new("andando"), a);
    ui.control_mut(moving).unwrap().set_rect(20.0, 20.0, 120.0, 24.0);
    let b = ui.add_root(Form::new("Parada", 400.0, 300.0));
    let still = ui.add(Label::new("parado"), b);
    ui.control_mut(still).unwrap().set_rect(20.0, 20.0, 120.0, 24.0);
    ui.show(a).unwrap();
    ui.show(b).unwrap();
    ui.update_layout();
    let _ = ui.take_frame(a);
    let _ = ui.take_frame(b);
    assert!(ui.forms_to_paint(&[a, b]).is_empty(), "nada pendente");
    (ui, a, b, moving)
}

#[test]
fn an_animation_asks_frames_only_for_its_own_window() {
    let (mut ui, a, b, moving) = two_windows();
    ui.animate(moving, "opacity", 0.2, AnimationOptions::new(1000.0, Easing::Linear)).unwrap();
    // O começo pede a janela inteira das duas (o `request_repaint` do `animate`): atendido.
    let _ = ui.take_frame(a);
    let _ = ui.take_frame(b);
    for step in 1..=5 {
        ui.set_time(f64::from(step) * 0.1);
        assert!(ui.is_animating());
        assert_eq!(ui.forms_to_paint(&[a, b]), vec![a], "passo {step}: só a janela do form que anima");
        ui.tick();
        assert_eq!(ui.forms_to_paint(&[a, b]), vec![a], "passo {step}: depois do tick, ainda só ela");
        let frame = ui.take_frame(a);
        assert!(!frame.is_empty() && frame != FrameDamage::Whole, "passo {step}: só a área do rótulo: {frame:?}");
        // A outra, se o sistema pedir o quadro dela, não tem nada a pintar.
        assert!(ui.take_frame(b).is_empty(), "passo {step}: a janela parada não repinta");
    }
}

#[test]
fn moving_the_mouse_over_the_background_marks_nothing() {
    let mut ui = Ui::new();
    let form = ui.add_root(Form::new("Fundo", 400.0, 300.0));
    let label = ui.add(Label::new("no canto"), form);
    ui.control_mut(label).unwrap().set_rect(10.0, 10.0, 80.0, 20.0);
    ui.show(form).unwrap();
    ui.update_layout();
    let mouse = |ui: &mut Ui, x: f32, y: f32| ui.pointer_move(form, PointerEvent { position: PointF::new(x, y), ..Default::default() });
    // O mouse entra no form (o hover passa a ser dele): o quadro disso é atendido.
    mouse(&mut ui, 300.0, 200.0);
    let _ = ui.take_frame(form);
    assert!(ui.forms_to_paint(&[form]).is_empty(), "nada pendente");
    // Andando no fundo, longe do rótulo: nada muda na tela.
    for i in 0..200 {
        let t = i as f32;
        mouse(&mut ui, 150.0 + t, 100.0 + t * 0.5);
        assert!(ui.forms_to_paint(&[form]).is_empty(), "o movimento {i} no fundo pediu quadro");
    }
    let frame = ui.take_frame(form);
    assert!(frame.is_empty(), "o mouse no fundo marcou algo: {frame:?}");
}

/// Um dedo arrastado rápido e solto (o toque de `controls.rs`).
fn finger(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), kind: PointerKind::Touch, pointer_id: 7, ..Default::default() }
}

/// A inércia pede quadro só para a janela do form que rola (08/12): antes ela não dizia o form,
/// e cada passo dela acordava todas as janelas abertas.
#[test]
fn a_fling_asks_frames_only_for_its_own_window() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let a = ui.add_root(Form::new("Rola", 400.0, 300.0));
    let scroll = ui.add(aylis_controls::ScrollBox::default(), a);
    ui.control_mut(scroll).unwrap().set_rect(0.0, 0.0, 200.0, 100.0);
    for i in 0..10 {
        let button = ui.add(aylis_controls::Button::new(format!("botão {i}")), scroll);
        ui.control_mut(button).unwrap().set_align(Align::Top).set_height(30.0);
    }
    let b = ui.add_root(Form::new("Parada", 400.0, 300.0));
    let still = ui.add(Label::new("parado"), b);
    ui.control_mut(still).unwrap().set_rect(20.0, 20.0, 120.0, 24.0);
    ui.show(a).unwrap();
    ui.show(b).unwrap();
    ui.update_layout();
    // Um peteleco: o dedo anda rápido e solta andando.
    ui.set_time(1.0);
    ui.pointer_down(a, finger(50.0, 90.0));
    ui.set_time(1.016);
    ui.pointer_move(a, finger(50.0, 80.0));
    ui.set_time(1.032);
    ui.pointer_move(a, finger(50.0, 70.0));
    ui.pointer_up(a, finger(50.0, 70.0));
    assert!(ui.is_animating(), "inércia em andamento");
    // O que o dedo mudou é atendido (as duas janelas, se o começo pediu as duas).
    ui.update_layout();
    let _ = ui.take_frame(a);
    let _ = ui.take_frame(b);
    let mut t = 1.0322;
    let mut steps = 0;
    for _ in 0..200 {
        t += 0.016;
        ui.set_time(t);
        if !ui.is_animating() {
            break;
        }
        assert_eq!(ui.forms_to_paint(&[a, b]), vec![a], "passo {steps}: só a janela que rola");
        ui.tick();
        ui.update_layout();
        let _ = ui.take_frame(a);
        assert!(ui.take_frame(b).is_empty(), "passo {steps}: a janela parada não repinta");
        steps += 1;
    }
    assert!(steps > 3, "a inércia andou só {steps} passos");
    assert!(!ui.is_animating(), "a inércia termina");
}

/// Um form típico (painel com botões, rótulos e um `Edit`) com o mouse andando 900 vezes no
/// fundo, longe de todos: nenhum quadro pedido e nada marcado. A causa dos ~900 quadros
/// relatados (08/12) foi deduzida lendo o código; isto confirma que o núcleo não pede nenhum.
#[test]
fn nine_hundred_mouse_moves_over_the_background_ask_no_frame() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("Típico", 400.0, 300.0));
    let panel = ui.add(aylis_controls::Panel::new(380.0, 60.0), form);
    ui.control_mut(panel).unwrap().set_rect(10.0, 10.0, 380.0, 60.0);
    for (i, x) in [10.0, 130.0].into_iter().enumerate() {
        let button = ui.add(aylis_controls::Button::new(format!("Botão {i}")), panel);
        ui.control_mut(button).unwrap().set_rect(x, 15.0, 100.0, 30.0);
    }
    for (i, y) in [90.0, 120.0].into_iter().enumerate() {
        let label = ui.add(Label::new(format!("Rótulo {i}")), form);
        ui.control_mut(label).unwrap().set_rect(10.0, y, 100.0, 20.0);
    }
    let edit = ui.add(aylis_controls::Edit::new("texto"), form);
    ui.control_mut(edit).unwrap().set_rect(120.0, 90.0, 200.0, 24.0);
    ui.show(form).unwrap();
    ui.update_layout();
    let mouse = |ui: &mut Ui, x: f32, y: f32| ui.pointer_move(form, PointerEvent { position: PointF::new(x, y), ..Default::default() });
    // O mouse entra no fundo (o hover passa a ser do form): o quadro disso é atendido, e o que
    // anima por isso termina.
    let mut t = 1.0;
    ui.set_time(t);
    mouse(&mut ui, 200.0, 200.0);
    for _ in 0..100 {
        ui.update_layout();
        let _ = ui.take_frame(form);
        if !ui.is_animating() {
            break;
        }
        t += 0.016;
        ui.set_time(t);
        ui.tick();
    }
    assert!(ui.forms_to_paint(&[form]).is_empty(), "nada pendente antes de andar");
    // 900 movimentos no fundo (y de 160 a 290, abaixo de tudo), um por milissegundo.
    for i in 0..900 {
        t += 0.001;
        ui.set_time(t);
        let (x, y) = (20.0 + (i % 36) as f32 * 10.0, 160.0 + (i / 36) as f32 * 5.0);
        mouse(&mut ui, x, y);
        assert!(ui.forms_to_paint(&[form]).is_empty(), "o movimento {i} no fundo ({x}, {y}) pediu quadro");
        assert!(!ui.is_animating(), "o movimento {i} no fundo começou uma animação");
    }
    let frame = ui.take_frame(form);
    assert!(frame.is_empty(), "o mouse no fundo marcou algo: {frame:?}");
}

/// Uma janela parada não pinta pelo que acontece nas outras (11/12: com a parede de vídeo e
/// um cadastro abertos, o cadastro parado pintava inteiro a cada `set_timeout`, `get_mut` ou
/// pintura que vazava na outra janela).
#[test]
fn what_happens_in_one_window_does_not_repaint_the_others() {
    let (mut ui, a, b, moving) = two_windows();
    // Agendar não muda o desenho de ninguém.
    ui.set_timeout(1000, |_| {});
    assert!(ui.forms_to_paint(&[a, b]).is_empty(), "o set_timeout pediu quadro: {:?}", ui.forms_to_paint(&[a, b]));
    assert!(ui.take_frame(b).is_empty(), "o set_timeout repintou a janela parada");
    // Mexer num controle por fora repinta só a janela dele.
    ui.get_mut::<Label>(moving).unwrap().text = "mudou".into();
    assert_eq!(ui.forms_to_paint(&[a, b]), vec![a], "o get_mut pediu a outra janela");
    assert_eq!(ui.take_frame(a), FrameDamage::Whole);
    assert!(ui.take_frame(b).is_empty(), "o get_mut repintou a janela parada");
    let _ = ui.component_mut(moving);
    assert_eq!(ui.forms_to_paint(&[a, b]), vec![a], "o component_mut pediu a outra janela");
    let _ = ui.take_frame(a);
    assert!(ui.take_frame(b).is_empty());
    // O pedido de repintura de uma janela só.
    ui.repaint_window(moving);
    assert_eq!(ui.forms_to_paint(&[a, b]), vec![a]);
    let _ = ui.take_frame(a);
    assert!(ui.take_frame(b).is_empty());
    // O `request_repaint`, sem dizer onde, continua valendo para todas.
    ui.request_repaint();
    assert_eq!(ui.forms_to_paint(&[a, b]), vec![a, b]);
}

/// O `set_timeout` não pede quadro, mas o laço acorda na hora dele (o `next_wake`).
#[test]
fn a_timeout_wakes_the_loop_without_a_frame() {
    let (mut ui, a, b, _) = two_windows();
    ui.set_timeout(250, |_| {});
    let wake = ui.next_wake().expect("o laço acorda pelo timeout");
    assert!((wake - 0.25).abs() < 1e-6, "acorda na hora do timeout: {wake}");
    assert!(ui.forms_to_paint(&[a, b]).is_empty());
}
