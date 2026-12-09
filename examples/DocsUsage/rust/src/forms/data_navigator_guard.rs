//! # DataNavigator: Impedir a exclusão de um registro fechado
//!
//! O `before_action` pergunta antes de cada botão do navegador agir e chega com o nome dele
//! (`first`, `insert`, `delete`, `post`...). O `Err` recusa, e a mensagem chega no `on_error`:
//! aqui, a nota já emitida não pode ser apagada.

use aylis::json::serde_json::json;
use aylis::prelude::*;

use crate::generated::FrmDataNavigatorGuard;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmDataNavigatorGuard {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) -> Result<(), String> {
        let notas = json!([
            { "numero": 501, "situacao": "Rascunho" },
            { "numero": 502, "situacao": "Emitida" },
        ]);
        data_set(ui, self.cdsNotas.id).load_json(&notas).map_err(|e| e.message)
    }

    pub fn nav_notas_before_action(&mut self, ui: &mut Ui, _sender: ComponentId, args: &EventArgs) -> Result<(), String> {
        if args.text() == Some(NavButton::Delete.name()) {
            let notas = view(ui, self.cdsNotas.id);
            if notas.text("situacao").map_err(|e| e.message)? == "Emitida" {
                return Err(format!("A nota {} já foi emitida e não pode ser excluída.", notas.text("numero").map_err(|e| e.message)?));
            }
        }
        Ok(())
    }

    /// A recusa (e qualquer falha de um botão) chega aqui: a mensagem vai para a tela.
    pub fn nav_notas_error(&mut self, ui: &mut Ui, _sender: crate::generated::DataNavigator, mensagem: String) {
        message_dlg(ui, &mensagem, DlgKind::Warning, &[ModalResult::Ok], |_, _| {});
    }
}
