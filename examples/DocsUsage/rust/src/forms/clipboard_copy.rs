//! # Clipboard: Copiar um código com um clique
//!
//! O `Clipboard` é o componente da área de transferência: `copy_text` copia e diz se deu certo
//! (num navegador sem permissão, por exemplo, não dá).

use aylis::prelude::*;

use crate::generated::FrmClipboardCopy;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmClipboardCopy {
    pub fn btn_copiar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) -> Result<(), String> {
        let cupom = self.edtCupom.text(ui);
        let copiou = self.clpArea.copy_text(ui, &cupom)?;
        self.lblCopiado.set_text(ui, if copiou { "Cupom copiado" } else { "Não deu para copiar: selecione e copie à mão" });
        Ok(())
    }
}
