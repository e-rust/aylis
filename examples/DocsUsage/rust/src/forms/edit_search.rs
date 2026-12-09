//! # Edit, ListBox: Filtrar uma lista enquanto se digita
//!
//! A lista completa fica no estado do form (`self.data`); cada tecla no campo de busca refaz os
//! itens do `ListBox` com os que contêm o texto, sem diferença de maiúsculas.

use aylis::prelude::*;

use crate::generated::FrmEditSearch;

/// O estado do form: a lista completa, guardada ao filtrar pela primeira vez.
#[derive(Default)]
pub struct Data {
    todos: Vec<String>,
}

impl FrmEditSearch {
    pub fn edt_busca_change(&mut self, ui: &mut Ui, _sender: crate::generated::Edit, busca: String) {
        if self.data.todos.is_empty() {
            self.data.todos = self.lstProdutos.items(ui);
        }
        let busca = busca.trim().to_lowercase();
        let achados: Vec<&String> = self.data.todos.iter().filter(|p| p.to_lowercase().contains(&busca)).collect();
        self.lstProdutos.set_items(ui, &achados);
    }
}
