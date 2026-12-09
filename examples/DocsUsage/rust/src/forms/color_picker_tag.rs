//! # ColorPicker: Escolher a cor de uma etiqueta
//!
//! O `on_change` chega com a cor (`Color`); o painel da etiqueta muda de fundo na hora, e o
//! código da cor vai para o rótulo.

use aylis::prelude::*;

use crate::generated::FrmColorPickerTag;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmColorPickerTag {
    pub fn cp_cor_change(&mut self, ui: &mut Ui, _sender: crate::generated::ColorPicker, cor: Color) {
        self.pnlEtiqueta.set_fill(ui, cor);
        self.lblEtiqueta.set_text(ui, format!("Urgente ({})", cor.to_hex()));
    }
}
