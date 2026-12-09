//! # TreeView: Montar a árvore por código e mostrar o caminho escolhido
//!
//! Os nós são registros tipados (`TreeNode`, com os filhos dentro); o `data` de cada um guarda o
//! que o app precisa (aqui, o código da categoria). O `on_change` chega com o caminho dos textos
//! (`Eletrônicos/Celulares`).

use aylis::prelude::*;

use crate::generated::{FrmTreeViewCategories, TreeNode};

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

/// Um nó com o texto e o código.
fn no(texto: &str, codigo: &str, filhos: Vec<TreeNode>) -> TreeNode {
    TreeNode { text: texto.into(), data: codigo.into(), expanded: !filhos.is_empty(), children: filhos, ..Default::default() }
}

impl FrmTreeViewCategories {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) {
        let categorias = [
            no("Eletrônicos", "10", vec![no("Celulares", "11", vec![]), no("Notebooks", "12", vec![])]),
            no("Casa", "20", vec![no("Cozinha", "21", vec![])]),
        ];
        self.tvCategorias.set_items(ui, &categorias);
    }

    pub fn tv_categorias_change(&mut self, ui: &mut Ui, _sender: crate::generated::TreeView, caminho: String) {
        self.lblCaminho.set_text(ui, caminho.replace('/', " › "));
    }
}
