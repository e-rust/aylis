//! # ToolBar, StatusBar: Os botões de cima e o resumo de baixo
//!
//! A `ToolBar` e a `StatusBar` são contêineres: os botões e os rótulos dentro delas são
//! componentes como os outros, com os próprios eventos. Aqui os botões mexem no texto, e a barra
//! de status conta as linhas.

use aylis::prelude::*;

use crate::generated::FrmToolBarStatus;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmToolBarStatus {
    pub fn btn_novo_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        self.mmoEditor.set_text(ui, "");
        self.mmoEditor.set_focus(ui);
    }

    pub fn btn_maiusculas_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let texto = self.mmoEditor.text(ui).to_uppercase();
        self.mmoEditor.set_text(ui, texto);
    }

    pub fn mmo_editor_change(&mut self, ui: &mut Ui, _sender: crate::generated::Memo, texto: String) {
        let linhas = if texto.is_empty() { 0 } else { texto.lines().count() };
        self.lblLinhas.set_text(ui, format!("{linhas} linha(s)"));
    }
}
