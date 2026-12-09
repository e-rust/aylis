//! # PageControl: Um assistente de passos com "Voltar" e "Próximo"
//!
//! Cada filho do `PageControl` é uma página, e `index` diz qual aparece. O "Próximo" confere a
//! página atual antes de avançar: sem o nome, recusa com a mensagem pelo `MessageDialog`.

use aylis::prelude::*;

use crate::generated::FrmPageControlWizard;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmPageControlWizard {
    pub fn btn_proximo_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let nome = self.edtNome.text(ui).trim().to_string();
        if self.pgPassos.index(ui) == 0 {
            if nome.is_empty() {
                message_dlg(ui, "Informe o seu nome para continuar.", DlgKind::Warning, &[ModalResult::Ok], |_, _| {});
                return;
            }
            self.lblConfirmacao.set_text(ui, format!("Tudo certo, {nome}!"));
        }
        let ultima = self.pgPassos.count(ui) - 1;
        self.ir_para(ui, (self.pgPassos.index(ui) + 1).min(ultima));
    }

    pub fn btn_voltar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        self.ir_para(ui, (self.pgPassos.index(ui) - 1).max(0));
    }

    /// Mostra a página e acerta os botões.
    fn ir_para(&mut self, ui: &mut Ui, pagina: i64) {
        self.pgPassos.set_index(ui, pagina);
        self.btnVoltar.set_enabled(ui, pagina > 0);
        let ultima = pagina == self.pgPassos.count(ui) - 1;
        self.btnProximo.set_text(ui, if ultima { "Concluir" } else { "Próximo" });
    }
}
