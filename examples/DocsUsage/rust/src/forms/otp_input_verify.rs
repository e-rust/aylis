//! # OtpInput: Conferir o código quando o último dígito entra
//!
//! O `on_complete` chega com o código inteiro assim que as casas (`length`) se completam. Errado,
//! o campo é limpo para tentar de novo.

use aylis::prelude::*;

use crate::generated::FrmOtpInputVerify;

/// O estado do form: o código enviado ao usuário (num app, o backend confere).
pub struct Data {
    pub enviado: String,
}

impl Default for Data {
    fn default() -> Self {
        Self { enviado: "246810".into() }
    }
}

impl FrmOtpInputVerify {
    pub fn otp_codigo_complete(&mut self, ui: &mut Ui, _sender: crate::generated::OtpInput, codigo: String) {
        if codigo == self.data.enviado {
            self.lblResultado.set_text(ui, "Telefone confirmado");
        } else {
            self.lblResultado.set_text(ui, "Código errado, tente de novo");
            self.otpCodigo.set_text(ui, "");
        }
    }
}
