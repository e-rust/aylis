//! As âncoras do controle que nasce escondido: o ✕ de uma célula (preso em cima e à direita),
//! escondido até o mouse passar, vai para o canto da célula do tamanho que ela tiver, como o
//! irmão visível com as mesmas âncoras. Relatado por um app em 18/12 (visto na 0.5.2 e na 0.10.0).

use aylis_controls::*;
use aylis_core::*;

/// Um frame desenhado com 320 × 180 (o `json`), com dois botões presos em cima e à direita no
/// mesmo lugar (x = 298): um visível e um escondido.
const FRAME: &str = r#"{"aylis": 1, "root": {"class": "Panel", "name": "fraCelula", "width": 320, "height": 180, "children": [
  {"class": "Button", "name": "btnVisivel", "left": 298, "top": 4, "width": 18, "height": 18, "anchors": "top,right"},
  {"class": "Button", "name": "btnRemover", "left": 298, "top": 4, "width": 18, "height": 18, "anchors": "top,right", "visible": false},
  {"class": "Panel", "name": "pnlRodape", "align": "bottom", "height": 30, "children": [
    {"class": "Button", "name": "btnZoom", "left": 290, "top": 6, "width": 26, "height": 18, "anchors": "top,right", "visible": false}
  ]}
]}}"#;

fn right_of(ui: &mut Ui, id: ComponentId) -> f32 {
    ui.bounds(id).map_or(f32::NAN, |b| b.right())
}

/// O frame criado do tamanho do desenho e a célula que cresce depois (a janela maximizada).
#[test]
fn hidden_controls_follow_their_anchors_when_the_cell_grows() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("grade", 800.0, 600.0));
    ui.show(form).unwrap();
    let cell = ui.add(Panel::new(320.0, 180.0), form);
    ui.control_mut(cell).unwrap().set_rect(0.0, 0.0, 320.0, 180.0);
    let frame = aylis_json::load(&mut ui, FRAME, Some(cell)).expect("frame");
    ui.control_mut(frame).unwrap().set_align(Align::Client);
    ui.update_layout();
    let (visible, hidden) = (ui.find_in(frame, "btnVisivel").unwrap(), ui.find_in(frame, "btnRemover").unwrap());
    ui.control_mut(cell).unwrap().set_rect(0.0, 0.0, 640.0, 360.0);
    ui.update_layout();
    assert_eq!(right_of(&mut ui, visible), 640.0 - 4.0, "o visível no canto da célula");
    ui.set_prop(hidden, "visible", true).unwrap();
    ui.update_layout();
    assert_eq!(right_of(&mut ui, hidden), 640.0 - 4.0, "o escondido aparece no mesmo canto");
}

/// O frame posto numa célula já de outro tamanho.
#[test]
fn hidden_controls_follow_their_anchors() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("grade", 800.0, 600.0));
    ui.show(form).unwrap();
    ui.update_layout();
    // A célula da grade, de outro tamanho, recebe o frame (como o app monta pelo código).
    let cell = ui.add(Panel::new(640.0, 360.0), form);
    ui.control_mut(cell).unwrap().set_rect(0.0, 0.0, 640.0, 360.0);
    let frame = aylis_json::load(&mut ui, FRAME, Some(cell)).expect("frame");
    ui.control_mut(frame).unwrap().set_align(Align::Client);
    ui.update_layout();
    let (visible, hidden) = (ui.find_in(frame, "btnVisivel").unwrap(), ui.find_in(frame, "btnRemover").unwrap());
    assert_eq!(right_of(&mut ui, visible), 640.0 - 4.0, "o visível no canto da célula");
    ui.set_prop(hidden, "visible", true).unwrap();
    ui.update_layout();
    let (h, v) = (right_of(&mut ui, hidden), right_of(&mut ui, visible));
    assert_eq!(h, v, "o escondido aparece no mesmo canto");
    // Dentro de um painel encaixado embaixo: também do desenho (o painel tinha 320 de largura).
    let zoom = ui.find_in(frame, "btnZoom").unwrap();
    ui.set_prop(zoom, "visible", true).unwrap();
    ui.update_layout();
    assert_eq!(right_of(&mut ui, zoom), 640.0 - 4.0, "o aninhado no canto do painel");

    // A célula muda de tamanho com ele escondido de novo.
    ui.set_prop(hidden, "visible", false).unwrap();
    ui.control_mut(cell).unwrap().set_rect(0.0, 0.0, 400.0, 300.0);
    ui.update_layout();
    ui.set_prop(hidden, "visible", true).unwrap();
    ui.update_layout();
    assert_eq!(right_of(&mut ui, hidden), 400.0 - 4.0);

    // Criado pelo código, escondido, com o frame já de outro tamanho: a referência é o tamanho de
    // agora (o lugar pedido é o desta hora).
    let made = ui.add(Button::new("x"), frame);
    ui.control_mut(made).unwrap().set_rect(378.0, 4.0, 18.0, 18.0).set_anchors(Anchors::TOP | Anchors::RIGHT).set_visible(false);
    ui.update_layout();
    ui.control_mut(cell).unwrap().set_rect(0.0, 0.0, 500.0, 300.0);
    ui.update_layout();
    ui.set_prop(made, "visible", true).unwrap();
    ui.update_layout();
    assert_eq!(right_of(&mut ui, made), 500.0 - 4.0);
}
