//! # Button: Pedir confirmação antes de uma ação que não se desfaz
//!
//! O clique pergunta antes de cancelar o pedido; a resposta chega depois, no fechamento da
//! caixa (a tela não fica parada esperando). Só o "Cancelar o pedido" da caixa muda a situação
//! e desliga o botão.

use aylis::prelude::*;

use crate::generated::FrmButtonConfirm;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmButtonConfirm {
    pub fn btn_cancelar_pedido_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        // Os componentes são cópias (`Copy`): vão para dentro da resposta.
        let (botao, situacao) = (self.btnCancelarPedido, self.lblSituacao);
        confirm_with(ui, "Cancelar o pedido?", "O cliente recebe o aviso do cancelamento.", &["Cancelar o pedido", "Voltar"], true, move |ui, sim| {
            if sim {
                situacao.set_text(ui, "Pedido cancelado");
                botao.set_enabled(ui, false);
            }
        });
    }
}
