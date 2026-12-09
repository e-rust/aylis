//! # DBChart: Um gráfico ligado ao dataset e o valor sob o mouse
//!
//! O `DBChart` lê as barras do dataset pelo `DataSource` (`label_field` e `value_fields`): basta
//! carregar os dados. O `on_hover` chega com o índice do ponto sob o mouse (-1: nenhum).

use aylis::json::serde_json::json;
use aylis::prelude::*;

use crate::generated::FrmDBChartSales;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmDBChartSales {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) -> Result<(), String> {
        let vendas = json!([
            { "mes": "Jan", "total": 12300.0 },
            { "mes": "Fev", "total": 9800.0 },
            { "mes": "Mar", "total": 15100.0 },
        ]);
        data_set(ui, self.cdsVendas.id).load_json(&vendas).map_err(|e| e.message)
    }

    pub fn ch_vendas_hover(&mut self, ui: &mut Ui, _sender: crate::generated::DBChart, ponto: i64) -> Result<(), String> {
        let Ok(linha) = usize::try_from(ponto) else {
            self.lblDestaque.set_text(ui, "");
            return Ok(());
        };
        let vendas = view(ui, self.cdsVendas.id);
        let mes = vendas.text_at(linha, "mes").map_err(|e| e.message)?;
        let total = vendas.value_at(linha, "total").map_err(|e| e.message)?.as_f64().unwrap_or_default();
        self.lblDestaque.set_text(ui, format!("{mes}: R$ {total:.2}").replace('.', ","));
        Ok(())
    }
}
