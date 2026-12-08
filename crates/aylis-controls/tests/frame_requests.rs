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
