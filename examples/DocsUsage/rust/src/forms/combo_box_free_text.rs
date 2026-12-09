//! # ComboBox: Aceitar um valor digitado fora da lista
//!
//! Com `free_text`, o campo aceita o que o usuário digitar, e a pesquisa (`search`) ajuda a achar
//! as opções que já existem. O `on_change` diz se o valor é uma opção ou uma categoria nova.

use aylis::prelude::*;

use crate::generated::FrmComboBoxFreeText;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmComboBoxFreeText {
    pub fn cmb_categoria_change(&mut self, ui: &mut Ui, _sender: crate::generated::ComboBox, categoria: String) {
        let categoria = categoria.trim().to_string();
        let texto = if categoria.is_empty() {
            String::new()
        } else if self.cmbCategoria.items(ui).iter().any(|c| c.eq_ignore_ascii_case(&categoria)) {
            format!("Categoria: {categoria}")
        } else {
            format!("Categoria nova: {categoria} (será criada ao salvar)")
        };
        self.lblCategoria.set_text(ui, texto);
    }
}
