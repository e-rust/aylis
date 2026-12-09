//! # Stepper: Mostrar a etapa de um pedido
//!
//! O `step` é a etapa atual (0 é a primeira de `items`); o botão avança e se desliga na última.

use aylis::prelude::*;

use crate::generated::FrmStepperOrder;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmStepperOrder {
    pub fn btn_avancar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let ultima = self.stpPedido.items(ui).len() as i64 - 1;
        let etapa = (self.stpPedido.step(ui) + 1).min(ultima);
        self.stpPedido.set_step(ui, etapa);
        self.btnAvancar.set_enabled(ui, etapa < ultima);
    }
}
