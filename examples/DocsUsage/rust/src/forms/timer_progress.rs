//! # Timer, ProgressBar: Andar uma barra de progresso e parar no fim
//!
//! O botão liga o `Timer`; cada `on_timer` avança a barra e, no fim, desliga o timer (parado, ele
//! não gasta nada) e devolve o botão.

use aylis::prelude::*;

use crate::generated::FrmTimerProgress;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmTimerProgress {
    pub fn btn_copiar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        self.pbCopia.set_value(ui, 0.0);
        self.lblCopia.set_text(ui, "Copiando…");
        self.btnCopiar.set_enabled(ui, false);
        self.tmrCopia.set_enabled(ui, true);
    }

    pub fn tmr_copia_timer(&mut self, ui: &mut Ui, _sender: crate::generated::Timer) {
        let feito = (self.pbCopia.value(ui) + 10.0).min(100.0);
        self.pbCopia.set_value(ui, feito);
        if feito >= 100.0 {
            self.tmrCopia.set_enabled(ui, false);
            self.lblCopia.set_text(ui, "Cópia concluída");
            self.btnCopiar.set_enabled(ui, true);
        }
    }
}
