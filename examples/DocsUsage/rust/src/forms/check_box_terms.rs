//! # CheckBox: Liberar o botão só com a caixa marcada
//!
//! O `on_change` chega com a marcação (`bool`): o "Continuar" começa desligado no form e liga
//! quando os termos são aceitos.

use aylis::prelude::*;

use crate::generated::FrmCheckBoxTerms;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmCheckBoxTerms {
    pub fn chk_aceito_change(&mut self, ui: &mut Ui, _sender: crate::generated::CheckBox, aceito: bool) {
        self.btnContinuar.set_enabled(ui, aceito);
    }
}
