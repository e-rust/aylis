//! # NumberBox, Label: Recalcular o total ao mudar a quantidade
//!
//! O `on_change` do `NumberBox` já chega com o número (`f64`), dentro do `min` e do `max`; o
//! `Label` mostra o total em reais.

use aylis::prelude::*;

use crate::generated::FrmNumberBoxTotal;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

/// O preço do item, em reais.
const PRECO: f64 = 19.90;

/// `1234.5` → `R$ 1234,50`.
fn reais(valor: f64) -> String {
    format!("R$ {:.2}", valor).replace('.', ",")
}

impl FrmNumberBoxTotal {
    pub fn nb_quantidade_change(&mut self, ui: &mut Ui, _sender: crate::generated::NumberBox, quantidade: f64) {
        self.lblTotal.set_text(ui, format!("Total: {}", reais(quantidade * PRECO)));
    }
}
