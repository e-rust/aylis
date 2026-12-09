//! # MainMenu, MenuItem: Os comandos do menu da janela
//!
//! Cada `MenuItem` tem o seu `on_click` (e o atalho de `shortcut` dispara o mesmo). Com
//! `auto_check`, o item marca e desmarca sozinho, e o handler só lê `checked`.

use aylis::prelude::*;

use crate::generated::FrmMainMenuEditor;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmMainMenuEditor {
    pub fn mnu_novo_click(&mut self, ui: &mut Ui, _sender: crate::generated::MenuItem) {
        self.mmoTexto.set_text(ui, "");
    }

    pub fn mnu_quebrar_click(&mut self, ui: &mut Ui, _sender: crate::generated::MenuItem) {
        let quebrar = self.mnuQuebrar.checked(ui);
        self.mmoTexto.set_wrap(ui, quebrar);
    }
}
