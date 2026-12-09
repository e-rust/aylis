//! # ToastStack: Avisar que salvou sem interromper
//!
//! O `show` empilha um aviso que some sozinho depois de `ttl_ms`; o tipo (`ToastKind`) dá a cor.
//! Faltando o nome, o aviso é de erro e nada é salvo.

use aylis::prelude::*;

use crate::generated::FrmToastStackSaved;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmToastStackSaved {
    pub fn btn_salvar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) -> Result<(), String> {
        let empresa = self.edtEmpresa.text(ui).trim().to_string();
        if empresa.is_empty() {
            self.tsAvisos.show(ui, "Falta o nome", "Informe o nome da empresa.", ToastKind::Error, 5000)?;
            return Ok(());
        }
        // Num app, aqui o nome iria para o backend.
        self.tsAvisos.show(ui, "Salvo", &format!("{empresa} foi salvo."), ToastKind::Success, 3000)?;
        Ok(())
    }
}
