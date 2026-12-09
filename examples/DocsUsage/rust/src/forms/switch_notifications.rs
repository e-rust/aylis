//! # Switch, GroupBox: Ligar e desligar um grupo de opções
//!
//! O `Switch` liga as notificações; desligado, o `GroupBox` com os canais fica desligado também
//! (`enabled` vale para tudo o que está dentro dele).

use aylis::prelude::*;

use crate::generated::FrmSwitchNotifications;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmSwitchNotifications {
    pub fn sw_notificar_change(&mut self, ui: &mut Ui, _sender: crate::generated::Switch, ligado: bool) {
        self.gbCanais.set_enabled(ui, ligado);
    }
}
