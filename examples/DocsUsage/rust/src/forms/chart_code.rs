//! # Chart: Montar as séries por código e responder ao clique num ponto
//!
//! Os rótulos e as séries são registros tipados (`ChartSeries`): o app monta com os números que
//! tem. O `on_click` chega com o ponto clicado (a série, o rótulo e o valor).

use aylis::prelude::*;

use crate::generated::{ChartSeries, FrmChartCode};

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmChartCode {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) {
        self.chAcessos.set_labels(ui, &["Seg", "Ter", "Qua", "Qui", "Sex"]);
        let series = [
            ChartSeries { name: "Site".into(), values: vec![120.0, 180.0, 150.0, 210.0, 190.0], ..Default::default() },
            ChartSeries { name: "Aplicativo".into(), values: vec![80.0, 95.0, 130.0, 160.0, 175.0], ..Default::default() },
        ];
        self.chAcessos.set_series(ui, &series);
    }

    pub fn ch_acessos_click(&mut self, ui: &mut Ui, _sender: crate::generated::Chart, ponto: aylis::controls::ChartClick) {
        self.lblDia.set_text(ui, format!("{} na {}: {:.0} acessos", ponto.series_name, ponto.label, ponto.value));
    }
}
