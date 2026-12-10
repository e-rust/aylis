//! O `ColorEdit` como o usuário usa, no `Headless`: abrir o seletor (perto da borda de baixo,
//! ele abre em cima) e mudar a cor pelo seletor e pelo `#hex`, com a pintura por parte igual
//! à inteira.

use aylis::core::{Key, KeyEvent, PointF, PointerEvent, Ui};
use aylis::headless::Headless;
use aylis::prelude::ColorEdit;

const FORM: &str = r#"{"aylis": 1, "root": {"class": "Form", "name": "frmCor", "width": 420, "height": 400, "children": [
    {"class": "ColorEdit", "name": "cedCor", "left": 16, "top": 340, "width": 180, "height": 34},
    {"class": "Edit", "name": "edtOutro", "left": 220, "top": 16, "width": 160, "height": 28}
]}}"#;

fn key(ui: &mut Ui, id: aylis::core::ComponentId, key: Key) {
    let root = ui.root_of(id);
    ui.key_down(root, KeyEvent { key, ..Default::default() });
}

fn opened() -> Headless {
    let mut h = Headless::new();
    h.load_form(FORM).unwrap();
    h.focus("cedCor").unwrap();
    h.press(Key::F(4));
    assert!(h.ui.get::<ColorEdit>(h.find("cedCor").unwrap()).unwrap().is_open());
    h
}

#[test]
fn the_color_edit_passes_the_partial_paint_check() {
    // Abrindo o seletor (em cima do campo) pelo teclado.
    let mut h = Headless::new();
    h.load_form(FORM).unwrap();
    h.focus("cedCor").unwrap();
    h.check_partial_paint("cedCor", |ui, id| key(ui, id, Key::F(4))).expect("abrindo");

    // Com ele aberto, uma amostra muda a cor (o campo e o seletor).
    let mut h = opened();
    h.check_partial_paint("cedCor", |ui, id| {
        let root = ui.root_of(id);
        let picker = *ui.children(root).last().unwrap();
        let r = ui.absolute_rect(picker).unwrap();
        let at = PointerEvent { position: PointF::new(r.x + 14.0, r.y + 10.0 + 150.0 + 12.0 + 12.0 + 10.0 + 36.0 + 12.0), ..Default::default() };
        ui.pointer_down(root, at);
        ui.pointer_up(root, at);
    })
    .expect("amostra");

    // Digitando o #hex e aplicando com o Enter (fecha o seletor).
    let mut h = opened();
    h.check_partial_paint("cedCor", |ui, id| {
        let root = ui.root_of(id);
        ui.text_input(root, "#4CAF50");
        key(ui, id, Key::Enter);
    })
    .expect("digitando");
    let id = h.find("cedCor").unwrap();
    assert_eq!(h.ui.get::<ColorEdit>(id).unwrap().color, aylis::core::Color::rgb(0x4C, 0xAF, 0x50));

    // O Esc fecha e volta à cor de antes.
    let mut h = opened();
    h.check_partial_paint("cedCor", |ui, id| key(ui, id, Key::Escape)).expect("Esc");
}
