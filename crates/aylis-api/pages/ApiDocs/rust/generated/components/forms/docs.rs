
/// O form frmDocs: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmDocs {
    pub form: Form,
    pub httpApi: HttpClient,
    pub wsTest: WebSocketClient,
    pub evtTest: EventStreamClient,
    pub dlgFile: OpenDialog,
    pub pnlTop: Panel,
    pub btnMenu: Button,
    pub btnSignIn: Button,
    pub btnOpenApi: Button,
    pub lblTitle: Label,
    pub pnlSignIn: Panel,
    pub lblSignIn: Label,
    pub layCredentials: FlowLayout,
    pub pnlSide: Panel,
    pub edtSearch: Edit,
    pub lblNothing: Label,
    pub tvRoutes: TreeView,
    pub sbRoute: ScrollBox,
    pub mdAbout: Markdown,
    pub layRoute: Layout,
    pub layHead: Layout,
    pub chpMethod: Chip,
    pub chpDeprecated: Chip,
    pub chpAccess: Chip,
    pub lblPath: Label,
    pub lblSummary: Label,
    pub mdDescription: Markdown,
    pub lblParameters: Label,
    pub layParameters: Layout,
    pub lblBody: Label,
    pub layFields: Layout,
    pub memBody: Memo,
    pub layActions: Layout,
    pub btnSend: Button,
    pub btnConnect: Button,
    pub btnCode: Button,
    pub lblState: Label,
    pub layLive: Layout,
    pub laySay: Layout,
    pub btnSay: Button,
    pub edtMessage: Edit,
    pub memMessages: Memo,
    pub layResult: Layout,
    pub layResultHead: Layout,
    pub btnDownload: Button,
    pub btnCopy: Button,
    pub lblStatus: Label,
    pub memHeaders: Memo,
    pub memResult: Memo,
    pub lblReplies: Label,
    pub layReplies: Layout,
    pub data: super::docs::Data,
}

/// Os componentes do frmDocs sem o estado, para o código fora dos handlers
/// (`FrmDocs::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmDocsComponents {
    pub form: Form,
    pub httpApi: HttpClient,
    pub wsTest: WebSocketClient,
    pub evtTest: EventStreamClient,
    pub dlgFile: OpenDialog,
    pub pnlTop: Panel,
    pub btnMenu: Button,
    pub btnSignIn: Button,
    pub btnOpenApi: Button,
    pub lblTitle: Label,
    pub pnlSignIn: Panel,
    pub lblSignIn: Label,
    pub layCredentials: FlowLayout,
    pub pnlSide: Panel,
    pub edtSearch: Edit,
    pub lblNothing: Label,
    pub tvRoutes: TreeView,
    pub sbRoute: ScrollBox,
    pub mdAbout: Markdown,
    pub layRoute: Layout,
    pub layHead: Layout,
    pub chpMethod: Chip,
    pub chpDeprecated: Chip,
    pub chpAccess: Chip,
    pub lblPath: Label,
    pub lblSummary: Label,
    pub mdDescription: Markdown,
    pub lblParameters: Label,
    pub layParameters: Layout,
    pub lblBody: Label,
    pub layFields: Layout,
    pub memBody: Memo,
    pub layActions: Layout,
    pub btnSend: Button,
    pub btnConnect: Button,
    pub btnCode: Button,
    pub lblState: Label,
    pub layLive: Layout,
    pub laySay: Layout,
    pub btnSay: Button,
    pub edtMessage: Edit,
    pub memMessages: Memo,
    pub layResult: Layout,
    pub layResultHead: Layout,
    pub btnDownload: Button,
    pub btnCopy: Button,
    pub lblStatus: Label,
    pub memHeaders: Memo,
    pub memResult: Memo,
    pub lblReplies: Label,
    pub layReplies: Layout,
}

impl std::ops::Deref for FrmDocs {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmDocs {
    /// Monta a instância de um frmDocs recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            httpApi: HttpClient { id: handles::resolve(ui, root, "httpApi", "HttpClient", &mut problems) },
            wsTest: WebSocketClient { id: handles::resolve(ui, root, "wsTest", "WebSocketClient", &mut problems) },
            evtTest: EventStreamClient { id: handles::resolve(ui, root, "evtTest", "EventStreamClient", &mut problems) },
            dlgFile: OpenDialog { id: handles::resolve(ui, root, "dlgFile", "OpenDialog", &mut problems) },
            pnlTop: Panel { id: handles::resolve(ui, root, "pnlTop", "Panel", &mut problems) },
            btnMenu: Button { id: handles::resolve(ui, root, "btnMenu", "Button", &mut problems) },
            btnSignIn: Button { id: handles::resolve(ui, root, "btnSignIn", "Button", &mut problems) },
            btnOpenApi: Button { id: handles::resolve(ui, root, "btnOpenApi", "Button", &mut problems) },
            lblTitle: Label { id: handles::resolve(ui, root, "lblTitle", "Label", &mut problems) },
            pnlSignIn: Panel { id: handles::resolve(ui, root, "pnlSignIn", "Panel", &mut problems) },
            lblSignIn: Label { id: handles::resolve(ui, root, "lblSignIn", "Label", &mut problems) },
            layCredentials: FlowLayout { id: handles::resolve(ui, root, "layCredentials", "FlowLayout", &mut problems) },
            pnlSide: Panel { id: handles::resolve(ui, root, "pnlSide", "Panel", &mut problems) },
            edtSearch: Edit { id: handles::resolve(ui, root, "edtSearch", "Edit", &mut problems) },
            lblNothing: Label { id: handles::resolve(ui, root, "lblNothing", "Label", &mut problems) },
            tvRoutes: TreeView { id: handles::resolve(ui, root, "tvRoutes", "TreeView", &mut problems) },
            sbRoute: ScrollBox { id: handles::resolve(ui, root, "sbRoute", "ScrollBox", &mut problems) },
            mdAbout: Markdown { id: handles::resolve(ui, root, "mdAbout", "Markdown", &mut problems) },
            layRoute: Layout { id: handles::resolve(ui, root, "layRoute", "Layout", &mut problems) },
            layHead: Layout { id: handles::resolve(ui, root, "layHead", "Layout", &mut problems) },
            chpMethod: Chip { id: handles::resolve(ui, root, "chpMethod", "Chip", &mut problems) },
            chpDeprecated: Chip { id: handles::resolve(ui, root, "chpDeprecated", "Chip", &mut problems) },
            chpAccess: Chip { id: handles::resolve(ui, root, "chpAccess", "Chip", &mut problems) },
            lblPath: Label { id: handles::resolve(ui, root, "lblPath", "Label", &mut problems) },
            lblSummary: Label { id: handles::resolve(ui, root, "lblSummary", "Label", &mut problems) },
            mdDescription: Markdown { id: handles::resolve(ui, root, "mdDescription", "Markdown", &mut problems) },
            lblParameters: Label { id: handles::resolve(ui, root, "lblParameters", "Label", &mut problems) },
            layParameters: Layout { id: handles::resolve(ui, root, "layParameters", "Layout", &mut problems) },
            lblBody: Label { id: handles::resolve(ui, root, "lblBody", "Label", &mut problems) },
            layFields: Layout { id: handles::resolve(ui, root, "layFields", "Layout", &mut problems) },
            memBody: Memo { id: handles::resolve(ui, root, "memBody", "Memo", &mut problems) },
            layActions: Layout { id: handles::resolve(ui, root, "layActions", "Layout", &mut problems) },
            btnSend: Button { id: handles::resolve(ui, root, "btnSend", "Button", &mut problems) },
            btnConnect: Button { id: handles::resolve(ui, root, "btnConnect", "Button", &mut problems) },
            btnCode: Button { id: handles::resolve(ui, root, "btnCode", "Button", &mut problems) },
            lblState: Label { id: handles::resolve(ui, root, "lblState", "Label", &mut problems) },
            layLive: Layout { id: handles::resolve(ui, root, "layLive", "Layout", &mut problems) },
            laySay: Layout { id: handles::resolve(ui, root, "laySay", "Layout", &mut problems) },
            btnSay: Button { id: handles::resolve(ui, root, "btnSay", "Button", &mut problems) },
            edtMessage: Edit { id: handles::resolve(ui, root, "edtMessage", "Edit", &mut problems) },
            memMessages: Memo { id: handles::resolve(ui, root, "memMessages", "Memo", &mut problems) },
            layResult: Layout { id: handles::resolve(ui, root, "layResult", "Layout", &mut problems) },
            layResultHead: Layout { id: handles::resolve(ui, root, "layResultHead", "Layout", &mut problems) },
            btnDownload: Button { id: handles::resolve(ui, root, "btnDownload", "Button", &mut problems) },
            btnCopy: Button { id: handles::resolve(ui, root, "btnCopy", "Button", &mut problems) },
            lblStatus: Label { id: handles::resolve(ui, root, "lblStatus", "Label", &mut problems) },
            memHeaders: Memo { id: handles::resolve(ui, root, "memHeaders", "Memo", &mut problems) },
            memResult: Memo { id: handles::resolve(ui, root, "memResult", "Memo", &mut problems) },
            lblReplies: Label { id: handles::resolve(ui, root, "lblReplies", "Label", &mut problems) },
            layReplies: Layout { id: handles::resolve(ui, root, "layReplies", "Layout", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmDocs não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmDocsComponents {
            form: instance.form,
            httpApi: instance.httpApi,
            wsTest: instance.wsTest,
            evtTest: instance.evtTest,
            dlgFile: instance.dlgFile,
            pnlTop: instance.pnlTop,
            btnMenu: instance.btnMenu,
            btnSignIn: instance.btnSignIn,
            btnOpenApi: instance.btnOpenApi,
            lblTitle: instance.lblTitle,
            pnlSignIn: instance.pnlSignIn,
            lblSignIn: instance.lblSignIn,
            layCredentials: instance.layCredentials,
            pnlSide: instance.pnlSide,
            edtSearch: instance.edtSearch,
            lblNothing: instance.lblNothing,
            tvRoutes: instance.tvRoutes,
            sbRoute: instance.sbRoute,
            mdAbout: instance.mdAbout,
            layRoute: instance.layRoute,
            layHead: instance.layHead,
            chpMethod: instance.chpMethod,
            chpDeprecated: instance.chpDeprecated,
            chpAccess: instance.chpAccess,
            lblPath: instance.lblPath,
            lblSummary: instance.lblSummary,
            mdDescription: instance.mdDescription,
            lblParameters: instance.lblParameters,
            layParameters: instance.layParameters,
            lblBody: instance.lblBody,
            layFields: instance.layFields,
            memBody: instance.memBody,
            layActions: instance.layActions,
            btnSend: instance.btnSend,
            btnConnect: instance.btnConnect,
            btnCode: instance.btnCode,
            lblState: instance.lblState,
            layLive: instance.layLive,
            laySay: instance.laySay,
            btnSay: instance.btnSay,
            edtMessage: instance.edtMessage,
            memMessages: instance.memMessages,
            layResult: instance.layResult,
            layResultHead: instance.layResultHead,
            btnDownload: instance.btnDownload,
            btnCopy: instance.btnCopy,
            lblStatus: instance.lblStatus,
            memHeaders: instance.memHeaders,
            memResult: instance.memResult,
            lblReplies: instance.lblReplies,
            layReplies: instance.layReplies,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmDocs aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmDocs chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmDocsComponents> {
        ui.form_components(ui.find_path("frmDocs")?)
    }

    /// Cria o frmDocs (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmDocs")
    }

    /// Cria mais um frmDocs dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmDocs`, `frmDocs2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmDocsComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmDocs")?;
        let name = ui.free_name_in(parent, "frmDocs");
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

    /// Os componentes de uma instância do frmDocs (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmDocsComponents> {
        ui.form_components(root)
    }

    /// O frmDocs aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmDocs, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmDocs> {
        ui.form_instance(ui.find_path("frmDocs")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmDocs> {
        let form = ui.find_path("frmDocs")?;
        ui.form_instance_mut(form)
    }

    /// O Button deste form com o nome (`None` se não há um Button com ele).
    pub fn find_button(&self, name: &str) -> Option<Button> {
        match name {
            "btnMenu" => Some(self.btnMenu),
            "btnSignIn" => Some(self.btnSignIn),
            "btnOpenApi" => Some(self.btnOpenApi),
            "btnSend" => Some(self.btnSend),
            "btnConnect" => Some(self.btnConnect),
            "btnCode" => Some(self.btnCode),
            "btnSay" => Some(self.btnSay),
            "btnDownload" => Some(self.btnDownload),
            "btnCopy" => Some(self.btnCopy),
            _ => None,
        }
    }

    /// O Button que disparou o evento (`None` se o `sender` não é um Button deste form).
    pub fn sender_as_button(&self, ui: &Ui, sender: ComponentId) -> Option<Button> {
        self.find_button(ui.name(sender)?)
    }

    /// O Chip deste form com o nome (`None` se não há um Chip com ele).
    pub fn find_chip(&self, name: &str) -> Option<Chip> {
        match name {
            "chpMethod" => Some(self.chpMethod),
            "chpDeprecated" => Some(self.chpDeprecated),
            "chpAccess" => Some(self.chpAccess),
            _ => None,
        }
    }

    /// O Chip que disparou o evento (`None` se o `sender` não é um Chip deste form).
    pub fn sender_as_chip(&self, ui: &Ui, sender: ComponentId) -> Option<Chip> {
        self.find_chip(ui.name(sender)?)
    }

    /// O Edit deste form com o nome (`None` se não há um Edit com ele).
    pub fn find_edit(&self, name: &str) -> Option<Edit> {
        match name {
            "edtSearch" => Some(self.edtSearch),
            "edtMessage" => Some(self.edtMessage),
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
            "evtTest" => Some(self.evtTest),
            _ => None,
        }
    }

    /// O EventStreamClient que disparou o evento (`None` se o `sender` não é um EventStreamClient deste form).
    pub fn sender_as_event_stream_client(&self, ui: &Ui, sender: ComponentId) -> Option<EventStreamClient> {
        self.find_event_stream_client(ui.name(sender)?)
    }

    /// O FlowLayout deste form com o nome (`None` se não há um FlowLayout com ele).
    pub fn find_flow_layout(&self, name: &str) -> Option<FlowLayout> {
        match name {
            "layCredentials" => Some(self.layCredentials),
            _ => None,
        }
    }

    /// O FlowLayout que disparou o evento (`None` se o `sender` não é um FlowLayout deste form).
    pub fn sender_as_flow_layout(&self, ui: &Ui, sender: ComponentId) -> Option<FlowLayout> {
        self.find_flow_layout(ui.name(sender)?)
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
            "lblTitle" => Some(self.lblTitle),
            "lblSignIn" => Some(self.lblSignIn),
            "lblNothing" => Some(self.lblNothing),
            "lblPath" => Some(self.lblPath),
            "lblSummary" => Some(self.lblSummary),
            "lblParameters" => Some(self.lblParameters),
            "lblBody" => Some(self.lblBody),
            "lblState" => Some(self.lblState),
            "lblStatus" => Some(self.lblStatus),
            "lblReplies" => Some(self.lblReplies),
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
            "layRoute" => Some(self.layRoute),
            "layHead" => Some(self.layHead),
            "layParameters" => Some(self.layParameters),
            "layFields" => Some(self.layFields),
            "layActions" => Some(self.layActions),
            "layLive" => Some(self.layLive),
            "laySay" => Some(self.laySay),
            "layResult" => Some(self.layResult),
            "layResultHead" => Some(self.layResultHead),
            "layReplies" => Some(self.layReplies),
            _ => None,
        }
    }

    /// O Layout que disparou o evento (`None` se o `sender` não é um Layout deste form).
    pub fn sender_as_layout(&self, ui: &Ui, sender: ComponentId) -> Option<Layout> {
        self.find_layout(ui.name(sender)?)
    }

    /// O Markdown deste form com o nome (`None` se não há um Markdown com ele).
    pub fn find_markdown(&self, name: &str) -> Option<Markdown> {
        match name {
            "mdAbout" => Some(self.mdAbout),
            "mdDescription" => Some(self.mdDescription),
            _ => None,
        }
    }

    /// O Markdown que disparou o evento (`None` se o `sender` não é um Markdown deste form).
    pub fn sender_as_markdown(&self, ui: &Ui, sender: ComponentId) -> Option<Markdown> {
        self.find_markdown(ui.name(sender)?)
    }

    /// O Memo deste form com o nome (`None` se não há um Memo com ele).
    pub fn find_memo(&self, name: &str) -> Option<Memo> {
        match name {
            "memBody" => Some(self.memBody),
            "memMessages" => Some(self.memMessages),
            "memHeaders" => Some(self.memHeaders),
            "memResult" => Some(self.memResult),
            _ => None,
        }
    }

    /// O Memo que disparou o evento (`None` se o `sender` não é um Memo deste form).
    pub fn sender_as_memo(&self, ui: &Ui, sender: ComponentId) -> Option<Memo> {
        self.find_memo(ui.name(sender)?)
    }

    /// O OpenDialog deste form com o nome (`None` se não há um OpenDialog com ele).
    pub fn find_open_dialog(&self, name: &str) -> Option<OpenDialog> {
        match name {
            "dlgFile" => Some(self.dlgFile),
            _ => None,
        }
    }

    /// O OpenDialog que disparou o evento (`None` se o `sender` não é um OpenDialog deste form).
    pub fn sender_as_open_dialog(&self, ui: &Ui, sender: ComponentId) -> Option<OpenDialog> {
        self.find_open_dialog(ui.name(sender)?)
    }

    /// O Panel deste form com o nome (`None` se não há um Panel com ele).
    pub fn find_panel(&self, name: &str) -> Option<Panel> {
        match name {
            "pnlTop" => Some(self.pnlTop),
            "pnlSignIn" => Some(self.pnlSignIn),
            "pnlSide" => Some(self.pnlSide),
            _ => None,
        }
    }

    /// O Panel que disparou o evento (`None` se o `sender` não é um Panel deste form).
    pub fn sender_as_panel(&self, ui: &Ui, sender: ComponentId) -> Option<Panel> {
        self.find_panel(ui.name(sender)?)
    }

    /// O ScrollBox deste form com o nome (`None` se não há um ScrollBox com ele).
    pub fn find_scroll_box(&self, name: &str) -> Option<ScrollBox> {
        match name {
            "sbRoute" => Some(self.sbRoute),
            _ => None,
        }
    }

    /// O ScrollBox que disparou o evento (`None` se o `sender` não é um ScrollBox deste form).
    pub fn sender_as_scroll_box(&self, ui: &Ui, sender: ComponentId) -> Option<ScrollBox> {
        self.find_scroll_box(ui.name(sender)?)
    }

    /// O TreeView deste form com o nome (`None` se não há um TreeView com ele).
    pub fn find_tree_view(&self, name: &str) -> Option<TreeView> {
        match name {
            "tvRoutes" => Some(self.tvRoutes),
            _ => None,
        }
    }

    /// O TreeView que disparou o evento (`None` se o `sender` não é um TreeView deste form).
    pub fn sender_as_tree_view(&self, ui: &Ui, sender: ComponentId) -> Option<TreeView> {
        self.find_tree_view(ui.name(sender)?)
    }

    /// O WebSocketClient deste form com o nome (`None` se não há um WebSocketClient com ele).
    pub fn find_web_socket_client(&self, name: &str) -> Option<WebSocketClient> {
        match name {
            "wsTest" => Some(self.wsTest),
            _ => None,
        }
    }

    /// O WebSocketClient que disparou o evento (`None` se o `sender` não é um WebSocketClient deste form).
    pub fn sender_as_web_socket_client(&self, ui: &Ui, sender: ComponentId) -> Option<WebSocketClient> {
        self.find_web_socket_client(ui.name(sender)?)
    }
}
