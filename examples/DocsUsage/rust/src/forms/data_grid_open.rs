//! # DataGrid, Column: Abrir o registro com um duplo clique na linha
//!
//! A grade mostra o dataset pelas colunas declaradas (`Column`: o campo, o título, o
//! alinhamento). O duplo clique já deixou a linha clicada como registro atual: o handler lê os
//! campos dela no dataset e abre o pedido.

use aylis::json::serde_json::json;
use aylis::prelude::*;

use crate::generated::FrmDataGridOpen;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmDataGridOpen {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) -> Result<(), String> {
        let pedidos = json!([
            { "numero": 1041, "cliente": "Ana Souza", "total": 129.9 },
            { "numero": 1042, "cliente": "Bruno Lima", "total": 89.5 },
            { "numero": 1043, "cliente": "Carla Dias", "total": 302.0 },
        ]);
        data_set(ui, self.cdsPedidos.id).load_json(&pedidos).map_err(|e| e.message)
    }

    pub fn grd_pedidos_dbl_click(&mut self, ui: &mut Ui, _sender: crate::generated::DataGrid, _ponto: PointerEvent) -> Result<(), String> {
        let pedidos = view(ui, self.cdsPedidos.id);
        if pedidos.rec_no().is_none() {
            return Ok(());
        }
        let texto = format!(
            "Pedido {} de {}: {}",
            pedidos.text("numero").map_err(|e| e.message)?,
            pedidos.text("cliente").map_err(|e| e.message)?,
            pedidos.text("total").map_err(|e| e.message)?
        );
        // Num app, aqui abriria o form do pedido (`FrmPedido::create`).
        self.lblAberto.set_text(ui, texto);
        Ok(())
    }
}
