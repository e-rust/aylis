//! # RadioButton, Panel: Mostrar os campos da opção escolhida
//!
//! Os botões com o mesmo `group` se excluem. Os dois chamam o mesmo handler, e o `Panel` com os
//! dados do cartão só aparece com o cartão escolhido.

use aylis::prelude::*;

use crate::generated::FrmRadioButtonPayment;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmRadioButtonPayment {
    pub fn forma_change(&mut self, ui: &mut Ui, _sender: crate::generated::RadioButton, _marcado: bool) {
        let cartao = self.rbCartao.checked(ui);
        self.pnlCartao.set_visible(ui, cartao);
        if cartao {
            self.edtNumeroCartao.set_focus(ui);
        }
    }
}
