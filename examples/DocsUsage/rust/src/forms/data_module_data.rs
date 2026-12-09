//! # DataModule: Os dados que vários forms usam, num lugar só
//!
//! O `DataModule` não tem tela: guarda os datasets que mais de um form lê. Criado no início
//! (`auto_create`), carrega os dados no `on_create`; os forms chegam a ele pelo acesso tipado
//! (`DmDados::components(ui)`), sem procurar pelo nome.

use aylis::json::serde_json::json;
use aylis::prelude::*;

use crate::generated::DmDados;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl DmDados {
    pub fn dm_dados_create(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) -> Result<(), String> {
        let estoque = json!([
            { "codigo": 1, "nome": "Caderno", "quantidade": 40 },
            { "codigo": 2, "nome": "Caneta", "quantidade": 0 },
            { "codigo": 3, "nome": "Lápis", "quantidade": 12 },
        ]);
        data_set(ui, self.cdsEstoque.id).load_json(&estoque).map_err(|e| e.message)
    }
}
