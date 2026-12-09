//! # Snackbar: Arquivar com a opção de desfazer
//!
//! A mensagem sai da lista na hora, e o `Snackbar` aparece com o "Desfazer" (`active` mostra).
//! O toque no botão dele chega no `on_action`, que devolve a mensagem ao lugar.

use aylis::prelude::*;

use crate::generated::FrmSnackbarUndo;

/// O estado do form: a última mensagem arquivada e onde ela estava.
#[derive(Default)]
pub struct Data {
    arquivada: Option<(usize, String)>,
}

impl FrmSnackbarUndo {
    pub fn btn_arquivar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let mut mensagens = self.lstMensagens.items(ui);
        let Ok(i) = usize::try_from(self.lstMensagens.item_index(ui)) else { return };
        if i >= mensagens.len() {
            return;
        }
        let mensagem = mensagens.remove(i);
        self.lstMensagens.set_items(ui, &mensagens);
        self.sbDesfazer.set_text(ui, format!("\"{mensagem}\" arquivada"));
        self.sbDesfazer.set_active(ui, true);
        self.data.arquivada = Some((i, mensagem));
    }

    pub fn sb_desfazer_action(&mut self, ui: &mut Ui, _sender: crate::generated::Snackbar) {
        let Some((i, mensagem)) = self.data.arquivada.take() else { return };
        let mut mensagens = self.lstMensagens.items(ui);
        mensagens.insert(i.min(mensagens.len()), mensagem);
        self.lstMensagens.set_items(ui, &mensagens);
        self.lstMensagens.set_item_index(ui, i as i64);
        self.sbDesfazer.set_active(ui, false);
    }
}
