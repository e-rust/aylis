//! # Form: Não fechar com alterações sem salvar
//!
//! O `on_close_query` é uma pergunta: o `Err` recusa o fechamento, e a mensagem vai para a tela.
//! O estado do form (`self.data`) lembra se há alteração pendente.

use aylis::prelude::*;

use crate::generated::FrmFormCloseQuery;

/// O estado do form: há alteração que não foi salva.
#[derive(Default)]
pub struct Data {
    alterado: bool,
}

impl FrmFormCloseQuery {
    pub fn form_close_query(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) -> Result<(), String> {
        if self.data.alterado {
            return Err("Há alterações sem salvar. Salve antes de fechar.".into());
        }
        Ok(())
    }

    pub fn edt_nome_change(&mut self, _ui: &mut Ui, _sender: crate::generated::Edit, _nome: String) {
        self.data.alterado = true;
    }

    pub fn btn_salvar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        // Num app, aqui o nome iria para o backend.
        self.data.alterado = false;
        self.form.set_caption(ui, format!("Editar cliente: {}", self.edtNome.text(ui)));
    }
}
