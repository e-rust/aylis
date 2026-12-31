//! # ListView: Mostrar uma lista de registros e abrir o tocado
//!
//! Cada item tem título e detalhe (`ListViewItem`). O `on_item_click` chega com o índice, que
//! aponta para a lista que o form guarda (`self.data`).

use aylis::prelude::*;

use crate::generated::{FrmListViewContacts, ListViewItem};

/// Um contato da agenda.
pub struct Contato {
    nome: &'static str,
    setor: &'static str,
    ramal: u32,
}

/// O estado do form: os contatos mostrados, na ordem da lista.
#[derive(Default)]
pub struct Data {
    contatos: Vec<Contato>,
}

impl FrmListViewContacts {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) {
        self.data.contatos = vec![
            Contato { nome: "Ana Souza", setor: "Vendas", ramal: 201 },
            Contato { nome: "Bruno Lima", setor: "Financeiro", ramal: 305 },
            Contato { nome: "Carla Dias", setor: "Suporte", ramal: 410 },
        ];
        let itens: Vec<ListViewItem> = self.data.contatos.iter().map(|c| ListViewItem { title: c.nome.into(), detail: c.setor.into(), ..Default::default() }).collect();
        self.lvContatos.set_items(ui, &itens);
    }

    pub fn lv_contatos_item_click(&mut self, ui: &mut Ui, _sender: crate::generated::ListView, indice: i64) {
        if let Some(c) = usize::try_from(indice).ok().and_then(|i| self.data.contatos.get(i)) {
            self.lblContato.set_text(ui, format!("{} ({}): ramal {}", c.nome, c.setor, c.ramal));
        }
    }
}
