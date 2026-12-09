//! # TabStrip: Abrir e fechar abas de documentos
//!
//! As abas são registros (`TabStripItem`). O "+" chega no `on_add`, o "×" no `on_close` com o
//! índice da aba, e a troca no `on_change`; o app mexe na lista e grava de volta.

use aylis::prelude::*;

use crate::generated::{FrmTabStripDocuments, TabStripItem};

/// O estado do form: quantos documentos já foram criados (o número do próximo).
#[derive(Default)]
pub struct Data {
    criados: u32,
}

impl FrmTabStripDocuments {
    pub fn ts_documentos_add(&mut self, ui: &mut Ui, _sender: crate::generated::TabStrip) {
        self.data.criados += 1;
        let mut abas = self.tsDocumentos.tabs(ui);
        abas.push(TabStripItem { title: format!("Sem título {}", self.data.criados), ..Default::default() });
        let nova = abas.len() as i64 - 1;
        self.tsDocumentos.set_tabs(ui, &abas);
        self.tsDocumentos.set_tab_index(ui, nova);
        self.mostrar(ui);
    }

    pub fn ts_documentos_close(&mut self, ui: &mut Ui, _sender: crate::generated::TabStrip, indice: i64) {
        let mut abas = self.tsDocumentos.tabs(ui);
        if let Ok(i) = usize::try_from(indice)
            && i < abas.len()
        {
            abas.remove(i);
            self.tsDocumentos.set_tabs(ui, &abas);
            self.tsDocumentos.set_tab_index(ui, (indice.min(abas.len() as i64 - 1)).max(-1));
        }
        self.mostrar(ui);
    }

    pub fn ts_documentos_change(&mut self, ui: &mut Ui, _sender: crate::generated::TabStrip, _indice: i64) {
        self.mostrar(ui);
    }

    /// O documento da aba escolhida.
    fn mostrar(&mut self, ui: &mut Ui) {
        let abas = self.tsDocumentos.tabs(ui);
        let texto = usize::try_from(self.tsDocumentos.tab_index(ui)).ok().and_then(|i| abas.get(i)).map_or("Nenhum documento aberto".to_string(), |a| format!("Editando: {}", a.title));
        self.lblAberto.set_text(ui, texto);
    }
}
