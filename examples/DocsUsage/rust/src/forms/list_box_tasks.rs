//! # ListBox: Acrescentar e remover itens
//!
//! Os itens são uma lista de textos (`items`): acrescentar é ler, juntar e gravar de volta. O
//! `item_index` diz qual está escolhido (-1: nenhum), e o "Remover" só liga com um escolhido.

use aylis::prelude::*;

use crate::generated::FrmListBoxTasks;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmListBoxTasks {
    pub fn btn_adicionar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let tarefa = self.edtTarefa.text(ui).trim().to_string();
        if tarefa.is_empty() {
            self.edtTarefa.set_focus(ui);
            return;
        }
        let mut tarefas = self.lstTarefas.items(ui);
        tarefas.push(tarefa);
        self.lstTarefas.set_items(ui, &tarefas);
        self.edtTarefa.set_text(ui, "");
    }

    pub fn btn_remover_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let mut tarefas = self.lstTarefas.items(ui);
        let Ok(escolhida) = usize::try_from(self.lstTarefas.item_index(ui)) else { return };
        if escolhida < tarefas.len() {
            tarefas.remove(escolhida);
            self.lstTarefas.set_items(ui, &tarefas);
            self.lstTarefas.set_item_index(ui, -1);
            self.btnRemover.set_enabled(ui, false);
        }
    }

    pub fn lst_tarefas_change(&mut self, ui: &mut Ui, _sender: crate::generated::ListBox, _tarefa: String) {
        let escolhida = self.lstTarefas.item_index(ui) >= 0;
        self.btnRemover.set_enabled(ui, escolhida);
    }
}
