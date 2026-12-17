//! Os eventos do form dmPrincipal: o código é seu. A IDE só acrescenta, no fim do `impl`,
//! os handlers novos (os componentes e o registro ficam em `generated/`).

use std::path::PathBuf;

#[allow(unused_imports)]
use aylis::prelude::*;

use crate::accounts::Accounts;
use crate::generated::DmPrincipal;
use crate::storage::Storage;

/// A pasta dos anexos: a do `ANEXOS_DATA_DIR` ou a `anexos-dados`, ao lado do executável.
fn data_dir() -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os("ANEXOS_DATA_DIR") {
        return Ok(dir.into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(exe.with_file_name("anexos-dados"))
}

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

// Os handlers têm o nome do componente (`btnSalvar_click`).
#[allow(non_snake_case)]
impl DmPrincipal {
    /// Abre a pasta dos dados antes de atender. Um erro aqui não deixa o serviço começar.
    pub fn svc_events_start(&mut self, ui: &mut Ui, _sender: crate::generated::ServiceEvents) -> Result<(), String> {
        let dir = data_dir()?;
        let failed = |e: std::io::Error| format!("{}: {e}", dir.display());
        // O Storage primeiro: é ele que recusa a pasta em uso por outra cópia.
        let storage = Storage::open(&dir).map_err(failed)?;
        let accounts = Accounts::open(&dir).map_err(failed)?;
        aylis::api::set_state(ui, storage);
        aylis::api::set_state(ui, accounts);
        println!("Dados em {}", dir.display());
        if let Ok(port) = std::env::var("ANEXOS_PORT") {
            self.apiServer.set_port(ui, port.parse().map_err(|_| "a porta do ANEXOS_PORT não é um número")?);
        }
        Ok(())
    }

    /// Os pedidos em andamento terminam sozinhos; não há nada do app a fechar.
    pub fn svc_events_stop(&mut self, _ui: &mut Ui, _sender: crate::generated::ServiceEvents) {
        println!("Parando");
    }
}
