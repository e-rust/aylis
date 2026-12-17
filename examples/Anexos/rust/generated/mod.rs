//! O que a IDE do Aylis refaz a cada "Gerar código" (não edite): o acesso tipado aos
//! componentes, a struct de cada form e o registro. O código dos forms é seu, em
//! `src/forms/`.

use aylis::prelude::Ui;

pub mod components;
pub use components::*;
pub mod api;

#[path = "../src/forms/principal.rs"]
pub mod principal;

#[path = "../src/forms/status.rs"]
pub mod status;

#[path = "../src/forms/conta.rs"]
pub mod conta;

#[path = "../src/forms/usuarios.rs"]
pub mod usuarios;

#[path = "../src/forms/anexos.rs"]
pub mod anexos;

/// Registra as classes dos forms (cada form aberto ganha a instância dele), os handlers e
/// as classes dos pacotes de código.
pub fn register(ui: &mut Ui) {
    ui.register_form_class("dmPrincipal", DmPrincipal::bind);
    ui.register_handler("dmPrincipal.svc_events_start", aylis::prelude::instances::form_handler(DmPrincipal::svc_events_start));
    ui.register_handler("dmPrincipal.svc_events_stop", aylis::prelude::instances::form_handler(DmPrincipal::svc_events_stop));
    ui.register_form_class("dmStatus", DmStatus::bind);
    ui.register_form_class("dmConta", DmConta::bind);
    ui.register_form_class("dmUsuarios", DmUsuarios::bind);
    ui.register_form_class("dmAnexos", DmAnexos::bind);
    api::register(ui);
}
