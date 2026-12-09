//! # Pagination: Mostrar uma lista grande página por página
//!
//! O `length` é o número de páginas, e o `on_change` chega com a página escolhida (a partir de
//! 1); a lista mostra só os itens dela.

use aylis::prelude::*;

use crate::generated::FrmPaginationPages;

/// Quantos clientes por página.
const POR_PAGINA: usize = 10;

/// O estado do form: todos os clientes (num app, viriam do backend página por página).
#[derive(Default)]
pub struct Data {
    clientes: Vec<String>,
}

impl FrmPaginationPages {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) {
        self.data.clientes = (1..=95).map(|n| format!("Cliente {n:03}")).collect();
        self.pagClientes.set_length(ui, self.data.clientes.len().div_ceil(POR_PAGINA) as i64);
        self.mostrar(ui, 1);
    }

    pub fn pag_clientes_change(&mut self, ui: &mut Ui, _sender: crate::generated::Pagination, pagina: i64) {
        self.mostrar(ui, pagina);
    }

    fn mostrar(&mut self, ui: &mut Ui, pagina: i64) {
        let inicio = (pagina.max(1) as usize - 1) * POR_PAGINA;
        let fim = (inicio + POR_PAGINA).min(self.data.clientes.len());
        self.lstClientes.set_items(ui, &self.data.clientes[inicio.min(fim)..fim]);
    }
}
