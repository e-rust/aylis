//! # SaveDialog: Exportar o texto para um arquivo
//!
//! O `execute` abre a caixa com o nome sugerido (`file_name`); o caminho escolhido chega no
//! `on_select`. Uma falha ao gravar volta como `Err`, e a caixa de erro mostra o motivo.

use aylis::prelude::*;

use crate::generated::FrmSaveDialogExport;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmSaveDialogExport {
    pub fn btn_exportar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        self.dlgExportar.execute(ui);
    }

    pub fn dlg_exportar_select(&mut self, ui: &mut Ui, _sender: crate::generated::SaveDialog, arquivos: Vec<String>) -> Result<(), String> {
        let Some(arquivo) = arquivos.first() else { return Ok(()) };
        std::fs::write(arquivo, self.mmoAnotacoes.text(ui)).map_err(|e| format!("Não foi possível gravar {arquivo}: {e}"))?;
        self.lblExportado.set_text(ui, format!("Exportado para {arquivo}"));
        Ok(())
    }
}
