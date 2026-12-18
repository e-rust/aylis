//! O que a IDE do Aylis refaz a cada "Gerar código" (não edite): o acesso tipado aos
//! componentes, a struct de cada form e o registro. O código dos forms é seu, em
//! `src/forms/`.

use aylis::prelude::Ui;

pub mod components;
pub use components::*;

#[path = "../src/forms/stats.rs"]
pub mod stats;

/// Registra as classes dos forms (cada form aberto ganha a instância dele), os handlers e
/// as classes dos pacotes de código.
pub fn register(ui: &mut Ui) {
    ui.register_form_class("frmStats", FrmStats::bind);
    ui.register_handler("frmStats.form_show", aylis::prelude::instances::form_handler(FrmStats::form_show));
    ui.register_handler("frmStats.form_key_down", aylis::prelude::instances::form_handler(FrmStats::form_key_down));
    ui.register_handler("frmStats.tmr_refresh_timer", aylis::prelude::instances::form_handler(FrmStats::tmr_refresh_timer));
    ui.register_handler("frmStats.btn_token_click", aylis::prelude::instances::form_handler(FrmStats::btn_token_click));
    ui.register_handler("frmStats.edt_token_key_down", aylis::prelude::instances::form_handler(FrmStats::edt_token_key_down));
    ui.register_handler("frmStats.btn_back_click", aylis::prelude::instances::form_handler(FrmStats::btn_back_click));
    ui.register_handler("frmStats.btn_reload_click", aylis::prelude::instances::form_handler(FrmStats::btn_reload_click));
    ui.register_handler("frmStats.btn_more_click", aylis::prelude::instances::form_handler(FrmStats::btn_more_click));
    ui.register_handler("frmStats.seg_period_change", aylis::prelude::instances::form_handler(FrmStats::seg_period_change));
    ui.register_handler("frmStats.seg_group_change", aylis::prelude::instances::form_handler(FrmStats::seg_group_change));
    ui.register_handler("frmStats.btn_calls_click", aylis::prelude::instances::form_handler(FrmStats::btn_calls_click));
    ui.register_handler("frmStats.grd_routes_dbl_click", aylis::prelude::instances::form_handler(FrmStats::grd_routes_dbl_click));
    ui.register_handler("frmStats.grd_routes_key_down", aylis::prelude::instances::form_handler(FrmStats::grd_routes_key_down));
}
