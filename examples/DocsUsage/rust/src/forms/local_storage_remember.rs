//! # LocalStorage: Lembrar o último usuário
//!
//! O `LocalStorage` guarda textos por chave no aparelho (com o `prefix` na frente de cada uma).
//! Ao abrir, o form lê o usuário guardado; ao entrar, grava ou apaga, conforme a caixa.

use aylis::prelude::*;

use crate::generated::FrmLocalStorageRemember;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmLocalStorageRemember {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) -> Result<(), String> {
        let usuario = self.lsPreferencias.read(ui, "usuario", "")?;
        self.chkLembrar.set_checked(ui, !usuario.is_empty());
        self.edtUsuario.set_text(ui, usuario);
        Ok(())
    }

    pub fn btn_entrar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) -> Result<(), String> {
        if self.chkLembrar.checked(ui) {
            let usuario = self.edtUsuario.text(ui);
            self.lsPreferencias.write(ui, "usuario", usuario.trim())
        } else {
            self.lsPreferencias.remove(ui, "usuario")
        }
    }
}
