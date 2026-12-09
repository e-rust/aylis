//! # TabControl, TabItem: Carregar a aba só quando ela abre
//!
//! O `on_change` do `TabControl` chega com o índice da aba; o `on_show` de cada `TabItem` chega
//! quando ela aparece. O histórico só é lido na primeira vez em que a aba abre.

use aylis::prelude::*;

use crate::generated::FrmTabControlLazy;

/// O estado do form: o histórico já foi carregado.
#[derive(Default)]
pub struct Data {
    historico_lido: bool,
}

impl FrmTabControlLazy {
    pub fn tc_cliente_change(&mut self, ui: &mut Ui, _sender: crate::generated::TabControl, aba: i64) {
        self.lblAba.set_text(ui, format!("Aba {} de 2", aba + 1));
    }

    pub fn tab_historico_show(&mut self, ui: &mut Ui, _sender: crate::generated::TabItem) {
        if self.data.historico_lido {
            return;
        }
        // Num app, o histórico viria do backend aqui.
        self.lstHistorico.set_items(ui, &["10/11: pedido 1041", "02/12: pedido 1042"]);
        self.data.historico_lido = true;
    }
}
