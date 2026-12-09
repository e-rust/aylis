//! # DateEdit: Conferir que o fim do período não vem antes do início
//!
//! Os dois campos chamam o mesmo handler, que chega com a data (`Option<Date>`: vazio é `None`).
//! O erro aparece embaixo do campo "Até" (`error`) enquanto o período estiver ao contrário.

use aylis::prelude::*;

use crate::generated::FrmDateEditRange;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmDateEditRange {
    pub fn periodo_change(&mut self, ui: &mut Ui, _sender: crate::generated::DateEdit, _data: Option<Date>) {
        let erro = match (self.dtInicio.date(ui), self.dtFim.date(ui)) {
            (Some(inicio), Some(fim)) if fim < inicio => format!("O fim vem antes do início ({inicio})."),
            _ => String::new(),
        };
        self.dtFim.set_error(ui, erro);
    }
}
