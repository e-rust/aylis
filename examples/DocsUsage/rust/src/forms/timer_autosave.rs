//! # Timer: Salvar o rascunho quando o usuário para de digitar
//!
//! Cada tecla reinicia um `Timer` de uma vez só (`one_shot`): o `on_timer` só chega dois segundos
//! depois da última, e aí o rascunho é guardado.

use aylis::prelude::*;

use crate::generated::FrmTimerAutosave;

/// O estado do form: o último rascunho guardado.
#[derive(Default)]
pub struct Data {
    pub rascunho: String,
}

impl FrmTimerAutosave {
    pub fn mmo_texto_change(&mut self, ui: &mut Ui, _sender: crate::generated::Memo, _texto: String) -> Result<(), String> {
        self.lblRascunho.set_text(ui, "Editando…");
        self.tmrSalvar.set_enabled(ui, true);
        // Conta de novo a partir desta tecla.
        self.tmrSalvar.restart(ui)
    }

    pub fn tmr_salvar_timer(&mut self, ui: &mut Ui, _sender: crate::generated::Timer) {
        self.data.rascunho = self.mmoTexto.text(ui);
        self.lblRascunho.set_text(ui, format!("Rascunho salvo ({} caracteres)", self.data.rascunho.chars().count()));
    }
}
