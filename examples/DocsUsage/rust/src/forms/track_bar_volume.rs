//! # TrackBar: Mostrar o valor enquanto se arrasta
//!
//! O `on_change` chega a cada passo do arrasto, com o valor (`f64`) entre `min` e `max`.

use aylis::prelude::*;

use crate::generated::FrmTrackBarVolume;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmTrackBarVolume {
    pub fn tb_volume_change(&mut self, ui: &mut Ui, _sender: crate::generated::TrackBar, volume: f64) {
        let texto = if volume <= 0.0 { "Sem som".to_string() } else { format!("Volume: {volume:.0}%") };
        self.lblVolume.set_text(ui, texto);
    }
}
