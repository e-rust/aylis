//! # Field: Recusar um valor inválido no campo
//!
//! O `on_validate` do `Field` pergunta antes de o valor entrar: o `Err` recusa, o campo fica com
//! o valor de antes e a mensagem aparece. Aqui, o código de barras tem de ter 13 dígitos.

use aylis::json::serde_json::{self, Value};
use aylis::prelude::*;

use crate::generated::FrmFieldValidate;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmFieldValidate {
    /// Chega com `{"field", "value", "text"}`: o campo, o valor novo e o texto dele.
    pub fn cds_produtos_ean_validate(&mut self, _ui: &mut Ui, _sender: ComponentId, args: &EventArgs) -> Result<(), String> {
        let pedido: Value = serde_json::from_str(args.text().unwrap_or("{}")).map_err(|e| e.to_string())?;
        let ean = pedido["text"].as_str().unwrap_or_default();
        if ean.len() != 13 || !ean.chars().all(|c| c.is_ascii_digit()) {
            return Err(format!("O código de barras tem 13 dígitos (veio \"{ean}\")."));
        }
        Ok(())
    }
}
