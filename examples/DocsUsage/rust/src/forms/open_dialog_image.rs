//! # OpenDialog, Image: Escolher uma foto e mostrar
//!
//! O `execute` abre a caixa do sistema e volta na hora; o arquivo escolhido chega depois, no
//! `on_select` (uma lista: com `multiple`, vários). A imagem mostra o arquivo pelo
//! `set_image_file`.

use aylis::prelude::*;

use crate::generated::FrmOpenDialogImage;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

impl FrmOpenDialogImage {
    pub fn btn_escolher_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        self.dlgFoto.execute(ui);
    }

    pub fn dlg_foto_select(&mut self, ui: &mut Ui, _sender: crate::generated::OpenDialog, arquivos: Vec<String>) -> Result<(), String> {
        let Some(arquivo) = arquivos.first() else { return Ok(()) };
        self.imgFoto.set_image_file(ui, arquivo)?;
        let nome = std::path::Path::new(arquivo).file_name().map_or(arquivo.clone(), |n| n.to_string_lossy().to_string());
        self.lblArquivo.set_text(ui, nome);
        Ok(())
    }
}
