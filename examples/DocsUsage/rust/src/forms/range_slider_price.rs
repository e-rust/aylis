//! # RangeSlider: Mostrar a faixa de preço escolhida
//!
//! O `on_change` não traz valor: as duas pontas estão em `low` e `high`.

use aylis::prelude::*;

use crate::generated::FrmRangeSliderPrice;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmRangeSliderPrice {
    pub fn rs_preco_change(&mut self, ui: &mut Ui, _sender: crate::generated::RangeSlider) {
        let (de, ate) = (self.rsPreco.low(ui), self.rsPreco.high(ui));
        let texto = if ate >= self.rsPreco.max(ui) { format!("A partir de R$ {de:.0}") } else { format!("De R$ {de:.0} a R$ {ate:.0}") };
        self.lblFaixa.set_text(ui, texto);
    }
}
