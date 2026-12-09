//! # Edit: Conferir o e-mail ao sair do campo
//!
//! Ao sair do campo (`on_exit`), o e-mail é conferido e o erro aparece embaixo dele (`error`);
//! digitar de novo apaga o aviso. O "Enviar" recusa enquanto houver erro, com a mensagem pelo
//! `MessageDialog`, e devolve o foco ao campo.

use aylis::prelude::*;

use crate::generated::FrmEditEmail;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

/// O que há de errado com o e-mail (`None`: está bom).
fn problema(email: &str) -> Option<&'static str> {
    let email = email.trim();
    match email.split_once('@') {
        _ if email.is_empty() => Some("Informe o e-mail."),
        Some((nome, dominio)) if !nome.is_empty() && dominio.contains('.') && !dominio.ends_with('.') => None,
        _ => Some("O e-mail não parece válido (exemplo: ana@empresa.com)."),
    }
}

impl FrmEditEmail {
    /// Digitou: o aviso de antes não vale mais.
    pub fn edt_email_change(&mut self, ui: &mut Ui, _sender: crate::generated::Edit, _value: String) {
        self.edtEmail.set_error(ui, "");
    }

    pub fn edt_email_exit(&mut self, ui: &mut Ui, _sender: crate::generated::Edit) {
        let email = self.edtEmail.text(ui);
        self.edtEmail.set_error(ui, problema(&email).unwrap_or_default());
    }

    pub fn btn_enviar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        if let Some(erro) = problema(&self.edtEmail.text(ui)) {
            self.edtEmail.set_error(ui, erro);
            message_dlg(ui, erro, DlgKind::Warning, &[ModalResult::Ok], |_, _| {});
            self.edtEmail.set_focus(ui);
            return;
        }
        self.edtEmail.set_text(ui, "");
    }
}
