//! # Markdown: Mostrar a prévia enquanto se escreve
//!
//! O texto do `Memo` vai para o `text` do `Markdown` a cada mudança: títulos, listas e código
//! aparecem formatados ao lado.

use aylis::prelude::*;

use crate::generated::FrmMarkdownPreview;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmMarkdownPreview {
    pub fn mmo_fonte_change(&mut self, ui: &mut Ui, _sender: crate::generated::Memo, texto: String) {
        self.mdPrevia.set_text(ui, texto);
    }
}
