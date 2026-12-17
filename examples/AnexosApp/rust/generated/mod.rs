//! O que a IDE do Aylis refaz a cada "Gerar código" (não edite): o acesso tipado aos
//! componentes, a struct de cada form e o registro. O código dos forms é seu, em
//! `src/forms/`.

use aylis::prelude::Ui;

pub mod components;
pub use components::*;
pub mod clients;

#[path = "../src/forms/principal.rs"]
pub mod principal;

/// Registra as classes dos forms (cada form aberto ganha a instância dele), os handlers e
/// as classes dos pacotes de código.
pub fn register(ui: &mut Ui) {
    ui.register_form_class("frmPrincipal", FrmPrincipal::bind);
    ui.register_handler("frmPrincipal.ws_conversa_message", aylis::prelude::instances::form_handler(FrmPrincipal::ws_conversa_message));
    ui.register_handler("frmPrincipal.evt_avisos_event", aylis::prelude::instances::form_handler(FrmPrincipal::evt_avisos_event));
    ui.register_handler("frmPrincipal.evt_avisos_error", aylis::prelude::instances::form_handler(FrmPrincipal::evt_avisos_error));
    ui.register_handler("frmPrincipal.dlg_enviar_select", aylis::prelude::instances::form_handler(FrmPrincipal::dlg_enviar_select));
    ui.register_handler("frmPrincipal.dlg_baixar_select", aylis::prelude::instances::form_handler(FrmPrincipal::dlg_baixar_select));
    ui.register_handler("frmPrincipal.btn_entrar_click", aylis::prelude::instances::form_handler(FrmPrincipal::btn_entrar_click));
    ui.register_handler("frmPrincipal.btn_enviar_click", aylis::prelude::instances::form_handler(FrmPrincipal::btn_enviar_click));
    ui.register_handler("frmPrincipal.btn_baixar_click", aylis::prelude::instances::form_handler(FrmPrincipal::btn_baixar_click));
    ui.register_handler("frmPrincipal.btn_excluir_click", aylis::prelude::instances::form_handler(FrmPrincipal::btn_excluir_click));
    ui.register_handler("frmPrincipal.edt_busca_change", aylis::prelude::instances::form_handler(FrmPrincipal::edt_busca_change));
    ui.register_handler("frmPrincipal.edt_mensagem_key_down", aylis::prelude::instances::form_handler(FrmPrincipal::edt_mensagem_key_down));
    ui.register_handler("frmPrincipal.lst_anexos_change", aylis::prelude::instances::form_handler(FrmPrincipal::lst_anexos_change));
}
