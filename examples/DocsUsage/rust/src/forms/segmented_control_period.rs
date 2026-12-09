//! # SegmentedControl: Trocar o período de um resumo
//!
//! O `on_change` chega com o índice do segmento escolhido (0, 1, 2...), na ordem de `items`.

use aylis::prelude::*;

use crate::generated::FrmSegmentedControlPeriod;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmSegmentedControlPeriod {
    pub fn sg_periodo_change(&mut self, ui: &mut Ui, _sender: crate::generated::SegmentedControl, periodo: i64) -> Result<(), String> {
        // Num app, a contagem viria do backend; aqui, fixa.
        let resumo = match periodo {
            0 => "3 pedidos hoje",
            1 => "21 pedidos nesta semana",
            2 => "87 pedidos neste mês",
            outro => return Err(format!("Período desconhecido: {outro}")),
        };
        self.lblResumo.set_text(ui, resumo);
        Ok(())
    }
}
