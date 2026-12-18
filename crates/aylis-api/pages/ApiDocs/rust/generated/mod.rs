//! O que a IDE do Aylis refaz a cada "Gerar código" (não edite): o acesso tipado aos
//! componentes, a struct de cada form e o registro. O código dos forms é seu, em
//! `src/forms/`.

use aylis::prelude::Ui;

pub mod components;
pub use components::*;

#[path = "../src/forms/docs.rs"]
pub mod docs;

#[path = "../src/forms/field.rs"]
pub mod field;

#[path = "../src/forms/reply.rs"]
pub mod reply;

/// Registra as classes dos forms (cada form aberto ganha a instância dele), os handlers e
/// as classes dos pacotes de código.
pub fn register(ui: &mut Ui) {
    ui.register_form_class("frmDocs", FrmDocs::bind);
    ui.register_handler("frmDocs.form_show", aylis::prelude::instances::form_handler(FrmDocs::form_show));
    ui.register_handler("frmDocs.live_open", aylis::prelude::instances::form_handler(FrmDocs::live_open));
    ui.register_handler("frmDocs.ws_test_message", aylis::prelude::instances::form_handler(FrmDocs::ws_test_message));
    ui.register_handler("frmDocs.ws_test_binary", aylis::prelude::instances::form_handler(FrmDocs::ws_test_binary));
    ui.register_handler("frmDocs.ws_test_close", aylis::prelude::instances::form_handler(FrmDocs::ws_test_close));
    ui.register_handler("frmDocs.live_error", aylis::prelude::instances::form_handler(FrmDocs::live_error));
    ui.register_handler("frmDocs.evt_test_event", aylis::prelude::instances::form_handler(FrmDocs::evt_test_event));
    ui.register_handler("frmDocs.evt_test_close", aylis::prelude::instances::form_handler(FrmDocs::evt_test_close));
    ui.register_handler("frmDocs.dlg_file_select", aylis::prelude::instances::form_handler(FrmDocs::dlg_file_select));
    ui.register_handler("frmDocs.btn_menu_click", aylis::prelude::instances::form_handler(FrmDocs::btn_menu_click));
    ui.register_handler("frmDocs.btn_sign_in_click", aylis::prelude::instances::form_handler(FrmDocs::btn_sign_in_click));
    ui.register_handler("frmDocs.btn_open_api_click", aylis::prelude::instances::form_handler(FrmDocs::btn_open_api_click));
    ui.register_handler("frmDocs.edt_search_change", aylis::prelude::instances::form_handler(FrmDocs::edt_search_change));
    ui.register_handler("frmDocs.tv_routes_change", aylis::prelude::instances::form_handler(FrmDocs::tv_routes_change));
    ui.register_handler("frmDocs.btn_send_click", aylis::prelude::instances::form_handler(FrmDocs::btn_send_click));
    ui.register_handler("frmDocs.btn_connect_click", aylis::prelude::instances::form_handler(FrmDocs::btn_connect_click));
    ui.register_handler("frmDocs.btn_code_click", aylis::prelude::instances::form_handler(FrmDocs::btn_code_click));
    ui.register_handler("frmDocs.btn_say_click", aylis::prelude::instances::form_handler(FrmDocs::btn_say_click));
    ui.register_handler("frmDocs.edt_message_key_down", aylis::prelude::instances::form_handler(FrmDocs::edt_message_key_down));
    ui.register_handler("frmDocs.btn_download_click", aylis::prelude::instances::form_handler(FrmDocs::btn_download_click));
    ui.register_handler("frmDocs.btn_copy_click", aylis::prelude::instances::form_handler(FrmDocs::btn_copy_click));
    ui.register_form_class("fraField", FraField::bind);
    ui.register_form_class("fraReply", FraReply::bind);
}
