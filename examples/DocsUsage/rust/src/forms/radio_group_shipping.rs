//! # RadioGroup: Recalcular o total pela opção escolhida
//!
//! O grupo mostra as opções de `items` e guarda a escolhida em `item_index`; o `on_change` chega
//! com o texto dela, e o total muda com o preço de cada frete.

use aylis::prelude::*;

use crate::generated::FrmRadioGroupShipping;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

/// O valor dos produtos, em reais.
const PRODUTOS: f64 = 100.0;
/// O preço de cada frete, na ordem dos itens do grupo.
const FRETES: [f64; 3] = [0.0, 15.0, 32.5];

impl FrmRadioGroupShipping {
    pub fn rg_frete_change(&mut self, ui: &mut Ui, _sender: crate::generated::RadioGroup, _opcao: String) -> Result<(), String> {
        let escolhido = usize::try_from(self.rgFrete.item_index(ui)).map_err(|_| "Escolha um frete.".to_string())?;
        let frete = FRETES.get(escolhido).ok_or("Frete sem preço.")?;
        self.lblTotal.set_text(ui, format!("Total: R$ {:.2}", PRODUTOS + frete).replace('.', ","));
        Ok(())
    }
}
