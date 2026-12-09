//! # TimeEdit: Aceitar só o horário de atendimento
//!
//! O `on_change` chega com a hora (`Option<Time>`); fora do horário de atendimento, o campo
//! mostra o erro (`error`).

use aylis::prelude::*;

use crate::generated::FrmTimeEditHours;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmTimeEditHours {
    pub fn tm_horario_change(&mut self, ui: &mut Ui, _sender: crate::generated::TimeEdit, horario: Option<Time>) {
        let erro = match horario {
            Some(h) if !(8..18).contains(&h.hour()) => "Atendemos das 8h às 18h.",
            _ => "",
        };
        self.tmHorario.set_error(ui, erro);
    }
}
