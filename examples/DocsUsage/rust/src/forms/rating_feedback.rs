//! # Rating: Pedir o motivo de uma nota baixa
//!
//! O `on_change` chega com a nota; abaixo de 3 estrelas, aparece o campo para o cliente dizer o
//! que melhorar.

use aylis::prelude::*;

use crate::generated::FrmRatingFeedback;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmRatingFeedback {
    pub fn rt_nota_change(&mut self, ui: &mut Ui, _sender: crate::generated::Rating, nota: f64) {
        let texto = match nota as i64 {
            5 => "Excelente!",
            4 => "Muito bom",
            3 => "Bom",
            1 | 2 => "Poxa, conte o que houve",
            _ => "Toque nas estrelas",
        };
        self.lblNota.set_text(ui, texto);
        let baixa = nota > 0.0 && nota < 3.0;
        self.edtMotivo.set_visible(ui, baixa);
    }
}
