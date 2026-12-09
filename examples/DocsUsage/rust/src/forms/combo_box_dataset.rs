//! # ComboBox, ClientDataSet: Encher com os dados de um dataset e reagir à escolha
//!
//! As cidades chegam num `ClientDataSet` (aqui, de um JSON; num app, do backend). O combo mostra
//! o nome e guarda o código de cada uma em `values`; ao escolher, o `on_change` acha a cidade no
//! dataset pelo código e mostra a UF.

use aylis::json::serde_json::json;
use aylis::prelude::*;

use crate::generated::FrmComboBoxDataset;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmComboBoxDataset {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) -> Result<(), String> {
        let cidades = json!([
            { "codigo": 3550308, "nome": "São Paulo", "uf": "SP" },
            { "codigo": 3304557, "nome": "Rio de Janeiro", "uf": "RJ" },
            { "codigo": 3106200, "nome": "Belo Horizonte", "uf": "MG" },
        ]);
        data_set(ui, self.cdsCidades.id).load_json(&cidades).map_err(|e| e.message)?;
        // Os nomes na lista e os códigos em `values`, na mesma ordem.
        let cidades = view(ui, self.cdsCidades.id);
        let mut nomes = Vec::new();
        let mut codigos = Vec::new();
        for linha in 0..cidades.record_count() {
            nomes.push(cidades.text_at(linha, "nome").map_err(|e| e.message)?);
            codigos.push(cidades.text_at(linha, "codigo").map_err(|e| e.message)?);
        }
        self.cmbCidade.set_items(ui, &nomes);
        self.cmbCidade.set_values(ui, codigos.join(";"));
        Ok(())
    }

    /// Outra cidade escolhida: o `value` do combo é o código dela.
    pub fn cmb_cidade_change(&mut self, ui: &mut Ui, _sender: crate::generated::ComboBox, _value: String) -> Result<(), String> {
        let codigo: i64 = self.cmbCidade.value(ui).parse().map_err(|_| "Escolha uma cidade da lista.".to_string())?;
        let mut cidades = data_set(ui, self.cdsCidades.id);
        if !cidades.locate("codigo", codigo).map_err(|e| e.message)? {
            return Err(format!("A cidade {codigo} não está no cadastro."));
        }
        let texto = format!("{} — {}", cidades.text("nome").map_err(|e| e.message)?, cidades.text("uf").map_err(|e| e.message)?);
        self.lblEscolha.set_text(ui, texto);
        Ok(())
    }
}
