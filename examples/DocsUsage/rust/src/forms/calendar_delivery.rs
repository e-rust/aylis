//! # Calendar: Escolher o dia da entrega, sem fim de semana
//!
//! O `on_change` chega com o período escolhido (`DateRange`; sem `range`, o fim é vazio). O fim
//! de semana não tem entrega: o aviso diz isso e a data não é aceita.

use aylis::prelude::*;

use crate::generated::FrmCalendarDelivery;

/// O estado do form: o dia de entrega aceito.
#[derive(Default)]
pub struct Data {
    pub entrega: Option<Date>,
}

/// O dia da semana (0 = domingo): 1970-01-01, o dia 0, foi uma quinta.
fn dia_da_semana(data: Date) -> i64 {
    (data.to_days() + 4).rem_euclid(7)
}

impl FrmCalendarDelivery {
    pub fn cal_entrega_change(&mut self, ui: &mut Ui, _sender: crate::generated::Calendar, escolha: DateRange) {
        let Some(dia) = escolha.start else { return };
        const DIAS: [&str; 7] = ["domingo", "segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado"];
        let semana = dia_da_semana(dia);
        if semana == 0 || semana == 6 {
            self.data.entrega = None;
            self.lblEntrega.set_text(ui, "Não entregamos aos sábados e domingos.");
            return;
        }
        self.data.entrega = Some(dia);
        self.lblEntrega.set_text(ui, format!("Entrega na {}, {:02}/{:02}", DIAS[semana as usize], dia.day(), dia.month()));
    }
}
