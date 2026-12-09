//! # ClientDataSet: Recusar a gravação de um registro inválido
//!
//! O `before_post` é uma pergunta: o `Err` recusa a gravação, com a mensagem na tela, e o
//! registro continua em edição. O campo obrigatório (`required`) o próprio dataset confere; o
//! que é regra do app (o e-mail com `@`) fica no handler.

use aylis::prelude::*;

use crate::generated::FrmClientDataSetBeforePost;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmClientDataSetBeforePost {
    pub fn cds_clientes_before_post(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) -> Result<(), String> {
        let email = view(ui, self.cdsClientes.id).text("email").map_err(|e| e.message)?;
        if !email.is_empty() && !email.contains('@') {
            return Err(format!("O e-mail \"{email}\" não tem @."));
        }
        Ok(())
    }
}
