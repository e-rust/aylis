//! # PopupMenu: Um menu de contexto numa lista
//!
//! O `ListBox` aponta para o menu (`popup_menu`): o clique com o botão direito (ou o toque longo)
//! abre o menu sobre o item escolhido, e o `on_click` do item do menu age nele.

use aylis::prelude::*;

use crate::generated::FrmPopupMenuList;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmPopupMenuList {
    pub fn mnu_remover_click(&mut self, ui: &mut Ui, _sender: crate::generated::MenuItem) {
        let mut recentes = self.lstRecentes.items(ui);
        if let Ok(i) = usize::try_from(self.lstRecentes.item_index(ui))
            && i < recentes.len()
        {
            recentes.remove(i);
            self.lstRecentes.set_items(ui, &recentes);
        }
    }
}
