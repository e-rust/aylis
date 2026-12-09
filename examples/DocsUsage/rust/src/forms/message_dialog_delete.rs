//! # MessageDialog: Confirmar a exclusão com a caixa desenhada no form
//!
//! O `MessageDialog` fica no form com o título, o tipo e os botões; o texto muda a cada vez. O
//! `execute` abre a caixa, e a resposta chega no `on_close` com o botão escolhido.

use aylis::prelude::*;

use crate::generated::FrmMessageDialogDelete;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmMessageDialogDelete {
    pub fn btn_excluir_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let clientes = self.lstClientes.items(ui);
        let Some(nome) = usize::try_from(self.lstClientes.item_index(ui)).ok().and_then(|i| clientes.get(i)) else { return };
        self.dlgExcluir.set_text(ui, format!("Excluir {nome}? Não dá para desfazer."));
        MessageDialog::execute(ui, self.dlgExcluir.id);
    }

    /// Chega com o nome do botão (`yes`, `no`...).
    pub fn dlg_excluir_close(&mut self, ui: &mut Ui, _sender: ComponentId, args: &EventArgs) {
        if args.text() != Some(ModalResult::Yes.name()) {
            return;
        }
        let mut clientes = self.lstClientes.items(ui);
        if let Ok(i) = usize::try_from(self.lstClientes.item_index(ui))
            && i < clientes.len()
        {
            clientes.remove(i);
            self.lstClientes.set_items(ui, &clientes);
            self.lstClientes.set_item_index(ui, if clientes.is_empty() { -1 } else { 0 });
        }
    }
}
