
/// O form frmPrincipal: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmPrincipal {
    pub form: Form,
    pub httpApi: HttpClient,
    pub wsConversa: WebSocketClient,
    pub evtAvisos: EventStreamClient,
    pub dlgEnviar: OpenDialog,
    pub dlgBaixar: SaveDialog,
    pub layEntrar: Layout,
    pub edtUsuario: Edit,
    pub edtSenha: Edit,
    pub btnEntrar: Button,
    pub layBotoes: Layout,
    pub btnEnviar: Button,
    pub btnBaixar: Button,
    pub btnExcluir: Button,
    pub edtBusca: Edit,
    pub lblSituacao: Label,
    pub layConversa: Layout,
    pub lblConversa: Label,
    pub edtMensagem: Edit,
    pub lstConversa: ListBox,
    pub lstAnexos: ListBox,
    pub data: super::principal::Data,
}

/// Os componentes do frmPrincipal sem o estado, para o código fora dos handlers
/// (`FrmPrincipal::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmPrincipalComponents {
    pub form: Form,
    pub httpApi: HttpClient,
    pub wsConversa: WebSocketClient,
    pub evtAvisos: EventStreamClient,
    pub dlgEnviar: OpenDialog,
    pub dlgBaixar: SaveDialog,
    pub layEntrar: Layout,
    pub edtUsuario: Edit,
    pub edtSenha: Edit,
    pub btnEntrar: Button,
    pub layBotoes: Layout,
    pub btnEnviar: Button,
    pub btnBaixar: Button,
    pub btnExcluir: Button,
    pub edtBusca: Edit,
    pub lblSituacao: Label,
    pub layConversa: Layout,
    pub lblConversa: Label,
    pub edtMensagem: Edit,
    pub lstConversa: ListBox,
    pub lstAnexos: ListBox,
}

impl std::ops::Deref for FrmPrincipal {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmPrincipal {
    /// Monta a instância de um frmPrincipal recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            httpApi: HttpClient { id: handles::resolve(ui, root, "httpApi", "HttpClient", &mut problems) },
            wsConversa: WebSocketClient { id: handles::resolve(ui, root, "wsConversa", "WebSocketClient", &mut problems) },
            evtAvisos: EventStreamClient { id: handles::resolve(ui, root, "evtAvisos", "EventStreamClient", &mut problems) },
            dlgEnviar: OpenDialog { id: handles::resolve(ui, root, "dlgEnviar", "OpenDialog", &mut problems) },
            dlgBaixar: SaveDialog { id: handles::resolve(ui, root, "dlgBaixar", "SaveDialog", &mut problems) },
            layEntrar: Layout { id: handles::resolve(ui, root, "layEntrar", "Layout", &mut problems) },
            edtUsuario: Edit { id: handles::resolve(ui, root, "edtUsuario", "Edit", &mut problems) },
            edtSenha: Edit { id: handles::resolve(ui, root, "edtSenha", "Edit", &mut problems) },
            btnEntrar: Button { id: handles::resolve(ui, root, "btnEntrar", "Button", &mut problems) },
            layBotoes: Layout { id: handles::resolve(ui, root, "layBotoes", "Layout", &mut problems) },
            btnEnviar: Button { id: handles::resolve(ui, root, "btnEnviar", "Button", &mut problems) },
            btnBaixar: Button { id: handles::resolve(ui, root, "btnBaixar", "Button", &mut problems) },
            btnExcluir: Button { id: handles::resolve(ui, root, "btnExcluir", "Button", &mut problems) },
            edtBusca: Edit { id: handles::resolve(ui, root, "edtBusca", "Edit", &mut problems) },
            lblSituacao: Label { id: handles::resolve(ui, root, "lblSituacao", "Label", &mut problems) },
            layConversa: Layout { id: handles::resolve(ui, root, "layConversa", "Layout", &mut problems) },
            lblConversa: Label { id: handles::resolve(ui, root, "lblConversa", "Label", &mut problems) },
            edtMensagem: Edit { id: handles::resolve(ui, root, "edtMensagem", "Edit", &mut problems) },
            lstConversa: ListBox { id: handles::resolve(ui, root, "lstConversa", "ListBox", &mut problems) },
            lstAnexos: ListBox { id: handles::resolve(ui, root, "lstAnexos", "ListBox", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmPrincipal não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmPrincipalComponents {
            form: instance.form,
            httpApi: instance.httpApi,
            wsConversa: instance.wsConversa,
            evtAvisos: instance.evtAvisos,
            dlgEnviar: instance.dlgEnviar,
            dlgBaixar: instance.dlgBaixar,
            layEntrar: instance.layEntrar,
            edtUsuario: instance.edtUsuario,
            edtSenha: instance.edtSenha,
            btnEntrar: instance.btnEntrar,
            layBotoes: instance.layBotoes,
            btnEnviar: instance.btnEnviar,
            btnBaixar: instance.btnBaixar,
            btnExcluir: instance.btnExcluir,
            edtBusca: instance.edtBusca,
            lblSituacao: instance.lblSituacao,
            layConversa: instance.layConversa,
            lblConversa: instance.lblConversa,
            edtMensagem: instance.edtMensagem,
            lstConversa: instance.lstConversa,
            lstAnexos: instance.lstAnexos,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmPrincipal aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmPrincipal chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmPrincipalComponents> {
        ui.form_components(ui.find_path("frmPrincipal")?)
    }

    /// Cria o frmPrincipal (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmPrincipal")
    }

    /// Cria mais um frmPrincipal dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmPrincipal`, `frmPrincipal2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmPrincipalComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmPrincipal")?;
        let name = ui.free_name_in(parent, "frmPrincipal");
        if let Err(e) = ui.set_name(root, &name).and_then(|_| ui.set_parent(root, Some(parent))) {
            ui.free(root);
            return Err(e);
        }
        // Como o componente Frame: sem `fill` próprio, transparente (G05).
        if matches!(ui.get_prop(root, "fill"), Ok(aylis::prelude::PropValue::Null)) {
            let _ = ui.set_prop(root, "fill", aylis::prelude::Color::TRANSPARENT);
        }
        ui.form_components(root).ok_or(aylis::prelude::Error::InvalidId)
    }

    /// Os componentes de uma instância do frmPrincipal (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmPrincipalComponents> {
        ui.form_components(root)
    }

    /// O frmPrincipal aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmPrincipal, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmPrincipal> {
        ui.form_instance(ui.find_path("frmPrincipal")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmPrincipal> {
        let form = ui.find_path("frmPrincipal")?;
        ui.form_instance_mut(form)
    }

    /// O Button deste form com o nome (`None` se não há um Button com ele).
    pub fn find_button(&self, name: &str) -> Option<Button> {
        match name {
            "btnEntrar" => Some(self.btnEntrar),
            "btnEnviar" => Some(self.btnEnviar),
            "btnBaixar" => Some(self.btnBaixar),
            "btnExcluir" => Some(self.btnExcluir),
            _ => None,
        }
    }

    /// O Button que disparou o evento (`None` se o `sender` não é um Button deste form).
    pub fn sender_as_button(&self, ui: &Ui, sender: ComponentId) -> Option<Button> {
        self.find_button(ui.name(sender)?)
    }

    /// O Edit deste form com o nome (`None` se não há um Edit com ele).
    pub fn find_edit(&self, name: &str) -> Option<Edit> {
        match name {
            "edtUsuario" => Some(self.edtUsuario),
            "edtSenha" => Some(self.edtSenha),
            "edtBusca" => Some(self.edtBusca),
            "edtMensagem" => Some(self.edtMensagem),
            _ => None,
        }
    }

    /// O Edit que disparou o evento (`None` se o `sender` não é um Edit deste form).
    pub fn sender_as_edit(&self, ui: &Ui, sender: ComponentId) -> Option<Edit> {
        self.find_edit(ui.name(sender)?)
    }

    /// O EventStreamClient deste form com o nome (`None` se não há um EventStreamClient com ele).
    pub fn find_event_stream_client(&self, name: &str) -> Option<EventStreamClient> {
        match name {
            "evtAvisos" => Some(self.evtAvisos),
            _ => None,
        }
    }

    /// O EventStreamClient que disparou o evento (`None` se o `sender` não é um EventStreamClient deste form).
    pub fn sender_as_event_stream_client(&self, ui: &Ui, sender: ComponentId) -> Option<EventStreamClient> {
        self.find_event_stream_client(ui.name(sender)?)
    }

    /// O HttpClient deste form com o nome (`None` se não há um HttpClient com ele).
    pub fn find_http_client(&self, name: &str) -> Option<HttpClient> {
        match name {
            "httpApi" => Some(self.httpApi),
            _ => None,
        }
    }

    /// O HttpClient que disparou o evento (`None` se o `sender` não é um HttpClient deste form).
    pub fn sender_as_http_client(&self, ui: &Ui, sender: ComponentId) -> Option<HttpClient> {
        self.find_http_client(ui.name(sender)?)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblSituacao" => Some(self.lblSituacao),
            "lblConversa" => Some(self.lblConversa),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }

    /// O Layout deste form com o nome (`None` se não há um Layout com ele).
    pub fn find_layout(&self, name: &str) -> Option<Layout> {
        match name {
            "layEntrar" => Some(self.layEntrar),
            "layBotoes" => Some(self.layBotoes),
            "layConversa" => Some(self.layConversa),
            _ => None,
        }
    }

    /// O Layout que disparou o evento (`None` se o `sender` não é um Layout deste form).
    pub fn sender_as_layout(&self, ui: &Ui, sender: ComponentId) -> Option<Layout> {
        self.find_layout(ui.name(sender)?)
    }

    /// O ListBox deste form com o nome (`None` se não há um ListBox com ele).
    pub fn find_list_box(&self, name: &str) -> Option<ListBox> {
        match name {
            "lstConversa" => Some(self.lstConversa),
            "lstAnexos" => Some(self.lstAnexos),
            _ => None,
        }
    }

    /// O ListBox que disparou o evento (`None` se o `sender` não é um ListBox deste form).
    pub fn sender_as_list_box(&self, ui: &Ui, sender: ComponentId) -> Option<ListBox> {
        self.find_list_box(ui.name(sender)?)
    }

    /// O OpenDialog deste form com o nome (`None` se não há um OpenDialog com ele).
    pub fn find_open_dialog(&self, name: &str) -> Option<OpenDialog> {
        match name {
            "dlgEnviar" => Some(self.dlgEnviar),
            _ => None,
        }
    }

    /// O OpenDialog que disparou o evento (`None` se o `sender` não é um OpenDialog deste form).
    pub fn sender_as_open_dialog(&self, ui: &Ui, sender: ComponentId) -> Option<OpenDialog> {
        self.find_open_dialog(ui.name(sender)?)
    }

    /// O SaveDialog deste form com o nome (`None` se não há um SaveDialog com ele).
    pub fn find_save_dialog(&self, name: &str) -> Option<SaveDialog> {
        match name {
            "dlgBaixar" => Some(self.dlgBaixar),
            _ => None,
        }
    }

    /// O SaveDialog que disparou o evento (`None` se o `sender` não é um SaveDialog deste form).
    pub fn sender_as_save_dialog(&self, ui: &Ui, sender: ComponentId) -> Option<SaveDialog> {
        self.find_save_dialog(ui.name(sender)?)
    }

    /// O WebSocketClient deste form com o nome (`None` se não há um WebSocketClient com ele).
    pub fn find_web_socket_client(&self, name: &str) -> Option<WebSocketClient> {
        match name {
            "wsConversa" => Some(self.wsConversa),
            _ => None,
        }
    }

    /// O WebSocketClient que disparou o evento (`None` se o `sender` não é um WebSocketClient deste form).
    pub fn sender_as_web_socket_client(&self, ui: &Ui, sender: ComponentId) -> Option<WebSocketClient> {
        self.find_web_socket_client(ui.name(sender)?)
    }
}
