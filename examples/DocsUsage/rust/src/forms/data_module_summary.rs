//! # DataModule: Ler os dados do módulo a partir de um form
//!
//! O form pega o módulo pelo acesso tipado (`DmDados::components`) e lê o dataset dele: aqui,
//! quantos produtos estão sem estoque.

use aylis::prelude::*;

use crate::generated::{DmDados, FrmDataModuleSummary};

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmDataModuleSummary {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) -> Result<(), String> {
        let dados = DmDados::components(ui).ok_or("O módulo de dados não foi criado.")?;
        let estoque = view(ui, dados.cdsEstoque.id);
        let mut em_falta = 0;
        for linha in 0..estoque.record_count() {
            if estoque.value_at(linha, "quantidade").map_err(|e| e.message)?.as_i64() == Some(0) {
                em_falta += 1;
            }
        }
        self.lblResumo.set_text(ui, format!("{} produtos, {em_falta} sem estoque", estoque.record_count()));
        Ok(())
    }
}
