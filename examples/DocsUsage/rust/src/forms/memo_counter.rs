//! # Memo: Contar caracteres e linhas e acrescentar uma linha
//!
//! O `on_change` chega com o texto inteiro; o rótulo mostra quanto falta do `max_length`. O botão
//! acrescenta uma linha no fim pelo método `add_line` (os métodos devolvem `Result`, e o `?`
//! repassa a falha).

use aylis::prelude::*;

use crate::generated::FrmMemoCounter;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmMemoCounter {
    pub fn mmo_observacoes_change(&mut self, ui: &mut Ui, _sender: crate::generated::Memo, texto: String) -> Result<(), String> {
        let limite = self.mmoObservacoes.max_length(ui);
        let linhas = self.mmoObservacoes.line_count(ui)?;
        self.lblContagem.set_text(ui, format!("{}/{limite} caracteres · {linhas} linha(s)", texto.chars().count()));
        Ok(())
    }

    pub fn btn_conferido_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) -> Result<(), String> {
        self.mmoObservacoes.add_line(ui, "Conferido.")
    }
}
