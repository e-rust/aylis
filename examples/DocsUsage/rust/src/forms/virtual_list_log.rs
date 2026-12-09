//! # VirtualList: Cem mil linhas sem travar
//!
//! A lista só cria as linhas que aparecem: o `item_count` diz quantos itens há, e o `on_bind`
//! chega com o índice de cada um que entra na tela, para o app preencher a linha (uma cópia do
//! modelo, os componentes de dentro da lista). O clique chega com o índice.

use aylis::prelude::*;

use crate::generated::FrmVirtualListLog;

/// Quantas linhas o registro tem.
const LINHAS: i64 = 100_000;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

/// O texto da linha `i` (num app, viria dos dados).
fn linha(i: i64) -> String {
    format!("{:06} · evento {}", i + 1, if i % 10 == 0 { "de aviso" } else { "normal" })
}

impl FrmVirtualListLog {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) {
        self.vlRegistro.set_item_count(ui, LINHAS);
    }

    pub fn vl_registro_bind(&mut self, ui: &mut Ui, _sender: crate::generated::VirtualList, indice: i64) {
        if let Some(row) = self.vlRegistro_row(ui, indice as usize) {
            row.lblTexto.set_text(ui, linha(indice));
        }
    }

    pub fn vl_registro_item_click(&mut self, ui: &mut Ui, _sender: crate::generated::VirtualList, indice: i64) {
        self.lblLinha.set_text(ui, format!("Escolhida: {}", linha(indice)));
    }
}
