//! A tela do servidor de anexos. Tudo passa pelo cliente gerado da API (`generated/clients`): uma
//! função por rota, com o pedido e a resposta tipados. Uma rota que mudar no `Anexos` vira erro de
//! compilação aqui.

#[allow(unused_imports)]
use aylis::prelude::*;

use crate::generated::FrmPrincipal;
use crate::generated::clients::Anexos;
use crate::generated::clients::anexos::anexos::{BaixarRequest, ConversarRequest, EnviarRequest, ExcluirRequest, ListarReplyItems, ListarRequest};
use crate::generated::clients::anexos::conta::EntrarRequest;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {
    /// Os anexos da lista, na ordem dela.
    items: Vec<ListarReplyItems>,
}

// Os handlers têm o nome do componente (`btnSalvar_click`).
#[allow(non_snake_case)]
impl FrmPrincipal {
    fn api(&self) -> Anexos {
        Anexos::new(self.httpApi.id)
    }

    fn selected(&self, ui: &Ui) -> Result<ListarReplyItems, String> {
        usize::try_from(self.lstAnexos.item_index(ui)).ok().and_then(|i| self.data.items.get(i)).cloned().ok_or_else(|| "Escolha um anexo".to_string())
    }

    pub fn btn_entrar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let request = EntrarRequest { user: self.edtUsuario.text(ui), password: self.edtSenha.text(ui) };
        say(ui, "Entrando…");
        let (api, events) = (self.api(), self.evtAvisos.id);
        api.conta().entrar(ui, request).then(ui, self.form.id, move |ui, reply| match reply {
            Ok(session) => {
                // Daqui em diante, todo pedido deste HttpClient leva o token.
                api.sign_in(ui, &session.token);
                if let Some(c) = FrmPrincipal::components(ui) {
                    c.edtSenha.set_text(ui, "");
                    c.layBotoes.set_enabled(ui, true);
                }
                refresh(ui, api);
                // Daqui em diante, a lista acompanha o que os outros enviam e apagam.
                if let Err(fault) = api.anexos().acompanhar(ui, events) {
                    say(ui, &fault.message);
                }
            }
            Err(fault) => say(ui, &fault.message),
        });
    }

    /// Alguém enviou ou apagou um anexo.
    pub fn evt_avisos_event(&mut self, ui: &mut Ui, _sender: crate::generated::EventStreamClient, _event: ServerEvent) {
        refresh(ui, self.api());
    }

    /// A conexão dos avisos caiu (ela volta sozinha) ou foi recusada.
    pub fn evt_avisos_error(&mut self, ui: &mut Ui, _sender: crate::generated::EventStreamClient, error: String) {
        say(ui, &format!("Sem os avisos da lista: {error}"));
    }

    pub fn btn_enviar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        self.dlgEnviar.execute(ui);
    }

    pub fn dlg_enviar_select(&mut self, ui: &mut Ui, _sender: crate::generated::OpenDialog, files: Vec<String>) -> Result<(), String> {
        let Some(file) = files.first().map(std::path::PathBuf::from) else { return Ok(()) };
        let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let body = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        say(ui, &format!("Enviando {name}…"));
        let api = self.api();
        api.anexos().enviar(ui, EnviarRequest { name }, body).then(ui, self.form.id, move |ui, reply| match reply {
            Ok(_) => refresh(ui, api),
            Err(fault) => say(ui, &fault.message),
        });
        Ok(())
    }

    pub fn btn_baixar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) -> Result<(), String> {
        let item = self.selected(ui)?;
        self.dlgBaixar.set_file_name(ui, &item.name);
        self.dlgBaixar.execute(ui);
        Ok(())
    }

    pub fn dlg_baixar_select(&mut self, ui: &mut Ui, _sender: crate::generated::SaveDialog, files: Vec<String>) -> Result<(), String> {
        let Some(file) = files.first() else { return Ok(()) };
        let item = self.selected(ui)?;
        // Aos pedaços, direto para o disco.
        self.api().anexos().baixar_to(ui, BaixarRequest { id: item.id }, file).then(ui, self.form.id, |ui, reply| match reply {
            Ok(file) => say(ui, &format!("Gravado em {}", file.display())),
            Err(fault) => say(ui, &fault.message),
        });
        Ok(())
    }

    pub fn btn_excluir_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) -> Result<(), String> {
        let item = self.selected(ui)?;
        let api = self.api();
        api.anexos().excluir(ui, ExcluirRequest { id: item.id }).then(ui, self.form.id, move |ui, reply| match reply {
            Ok(()) => refresh(ui, api),
            Err(fault) => say(ui, &fault.message),
        });
        Ok(())
    }

    pub fn edt_busca_change(&mut self, ui: &mut Ui, _sender: crate::generated::Edit, _text: String) {
        refresh(ui, self.api());
    }

    /// Abre a conversa do anexo escolhido.
    pub fn lst_anexos_change(&mut self, ui: &mut Ui, _sender: crate::generated::ListBox, _text: String) -> Result<(), String> {
        let item = self.selected(ui)?;
        self.lblConversa.set_text(ui, &format!("A conversa sobre {}", item.name));
        self.lstConversa.set_items(ui, &[] as &[&str]);
        self.api().anexos().conversar(ui, self.wsConversa.id, ConversarRequest { id: item.id })?;
        Ok(())
    }

    pub fn edt_mensagem_key_down(&mut self, ui: &mut Ui, _sender: crate::generated::Edit, key: aylis::prelude::KeyEvent) -> Result<(), String> {
        if key.key == Key::Enter {
            let text = self.edtMensagem.text(ui);
            self.wsConversa.send(ui, &text)?;
            self.edtMensagem.set_text(ui, "");
        }
        Ok(())
    }

    /// Chegou uma mensagem da conversa (a de quem escreveu também volta) ou uma recusa.
    pub fn ws_conversa_message(&mut self, ui: &mut Ui, _sender: crate::generated::WebSocketClient, text: String) {
        use aylis::json::serde_json::{Value, from_str};
        let message: Value = from_str(&text).unwrap_or_default();
        match message["data"]["text"].as_str() {
            Some(said) => {
                let mut lines = self.lstConversa.items(ui);
                lines.push(format!("{}: {said}", message["data"]["user"].as_str().unwrap_or_default()));
                self.lstConversa.set_items(ui, &lines);
            }
            None => say(ui, message["title"].as_str().unwrap_or_default()),
        }
    }
}

fn say(ui: &mut Ui, text: &str) {
    if let Some(c) = FrmPrincipal::components(ui) {
        c.lblSituacao.set_text(ui, text);
    }
}

/// Busca a lista de novo.
fn refresh(ui: &mut Ui, api: Anexos) {
    let Some(c) = FrmPrincipal::components(ui) else { return };
    let search = Some(c.edtBusca.text(ui)).filter(|t| !t.trim().is_empty());
    api.anexos().listar(ui, ListarRequest { search, ..Default::default() }).then(ui, c.form.id, |ui, reply| match reply {
        Ok(page) => {
            let Some(form) = FrmPrincipal::get_mut(ui) else { return };
            form.data.items = page.items;
            let lines: Vec<String> = form.data.items.iter().map(|i| format!("{}   ({} bytes, de {})", i.name, i.size, i.owner)).collect();
            let list = form.lstAnexos;
            list.set_items(ui, &lines);
            say(ui, &format!("{} anexos", lines.len()));
        }
        Err(fault) => say(ui, &fault.message),
    });
}
