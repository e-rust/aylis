//! # Expander: Mostrar no título quantos filtros estão ligados
//!
//! O `on_change` chega com `expanded`. Fechado, o título conta os filtros marcados lá dentro,
//! para o usuário saber que eles continuam valendo.

use aylis::prelude::*;

use crate::generated::FrmExpanderFilters;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmExpanderFilters {
    pub fn exp_filtros_change(&mut self, ui: &mut Ui, _sender: crate::generated::Expander, aberto: bool) {
        let ligados = [self.chkEmEstoque.checked(ui), self.chkPromocao.checked(ui)].iter().filter(|&&l| l).count();
        let titulo = if aberto || ligados == 0 { "Filtros".to_string() } else { format!("Filtros ({ligados})") };
        self.expFiltros.set_caption(ui, titulo);
    }
}
