//! # DataSource: Acompanhar o registro atual e o estado do dataset
//!
//! O `DataSource` liga a grade ao dataset e avisa a tela: o `on_data_change` chega quando o
//! registro atual muda (rolou, editou) e o `on_state_change` quando o dataset entra ou sai da
//! edição.

use aylis::data::DataSetState;
use aylis::json::serde_json::json;
use aylis::prelude::*;

use crate::generated::FrmDataSourceStatus;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmDataSourceStatus {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) -> Result<(), String> {
        let produtos = json!([
            { "codigo": 1, "nome": "Teclado" },
            { "codigo": 2, "nome": "Mouse" },
            { "codigo": 3, "nome": "Monitor" },
        ]);
        data_set(ui, self.cdsProdutos.id).load_json(&produtos).map_err(|e| e.message)
    }

    pub fn ds_produtos_data_change(&mut self, ui: &mut Ui, _sender: crate::generated::DataSource) {
        let produtos = view(ui, self.cdsProdutos.id);
        let texto = match produtos.rec_no() {
            Some(linha) => format!("Produto {} de {}: {}", linha + 1, produtos.record_count(), produtos.text("nome").unwrap_or_default()),
            None => "Nenhum produto".to_string(),
        };
        self.lblPosicao.set_text(ui, texto);
    }

    pub fn ds_produtos_state_change(&mut self, ui: &mut Ui, _sender: crate::generated::DataSource) {
        let texto = match view(ui, self.cdsProdutos.id).state() {
            DataSetState::Edit => "Editando",
            DataSetState::Insert => "Incluindo",
            _ => "",
        };
        self.lblEstado.set_text(ui, texto);
    }
}
