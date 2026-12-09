
/// O form frmToolBarStatus: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmToolBarStatus {
    pub form: Form,
    pub tbEditor: ToolBar,
    pub btnNovo: Button,
    pub btnMaiusculas: Button,
    pub sbEditor: StatusBar,
    pub lblLinhas: Label,
    pub mmoEditor: Memo,
    pub data: super::tool_bar_status::Data,
}

/// Os componentes do frmToolBarStatus sem o estado, para o código fora dos handlers
/// (`FrmToolBarStatus::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmToolBarStatusComponents {
    pub form: Form,
    pub tbEditor: ToolBar,
    pub btnNovo: Button,
    pub btnMaiusculas: Button,
    pub sbEditor: StatusBar,
    pub lblLinhas: Label,
    pub mmoEditor: Memo,
}

impl std::ops::Deref for FrmToolBarStatus {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmToolBarStatus {
    /// Monta a instância de um frmToolBarStatus recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            tbEditor: ToolBar { id: handles::resolve(ui, root, "tbEditor", "ToolBar", &mut problems) },
            btnNovo: Button { id: handles::resolve(ui, root, "btnNovo", "Button", &mut problems) },
            btnMaiusculas: Button { id: handles::resolve(ui, root, "btnMaiusculas", "Button", &mut problems) },
            sbEditor: StatusBar { id: handles::resolve(ui, root, "sbEditor", "StatusBar", &mut problems) },
            lblLinhas: Label { id: handles::resolve(ui, root, "lblLinhas", "Label", &mut problems) },
            mmoEditor: Memo { id: handles::resolve(ui, root, "mmoEditor", "Memo", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmToolBarStatus não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmToolBarStatusComponents {
            form: instance.form,
            tbEditor: instance.tbEditor,
            btnNovo: instance.btnNovo,
            btnMaiusculas: instance.btnMaiusculas,
            sbEditor: instance.sbEditor,
            lblLinhas: instance.lblLinhas,
            mmoEditor: instance.mmoEditor,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmToolBarStatus aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmToolBarStatus chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmToolBarStatusComponents> {
        ui.form_components(ui.find_path("frmToolBarStatus")?)
    }

    /// Cria o frmToolBarStatus (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmToolBarStatus")
    }

    /// Cria mais um frmToolBarStatus dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmToolBarStatus`, `frmToolBarStatus2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmToolBarStatusComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmToolBarStatus")?;
        let name = ui.free_name_in(parent, "frmToolBarStatus");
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

    /// Os componentes de uma instância do frmToolBarStatus (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmToolBarStatusComponents> {
        ui.form_components(root)
    }

    /// O frmToolBarStatus aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmToolBarStatus, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmToolBarStatus> {
        ui.form_instance(ui.find_path("frmToolBarStatus")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmToolBarStatus> {
        let form = ui.find_path("frmToolBarStatus")?;
        ui.form_instance_mut(form)
    }

    /// O Button deste form com o nome (`None` se não há um Button com ele).
    pub fn find_button(&self, name: &str) -> Option<Button> {
        match name {
            "btnNovo" => Some(self.btnNovo),
            "btnMaiusculas" => Some(self.btnMaiusculas),
            _ => None,
        }
    }

    /// O Button que disparou o evento (`None` se o `sender` não é um Button deste form).
    pub fn sender_as_button(&self, ui: &Ui, sender: ComponentId) -> Option<Button> {
        self.find_button(ui.name(sender)?)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblLinhas" => Some(self.lblLinhas),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }

    /// O Memo deste form com o nome (`None` se não há um Memo com ele).
    pub fn find_memo(&self, name: &str) -> Option<Memo> {
        match name {
            "mmoEditor" => Some(self.mmoEditor),
            _ => None,
        }
    }

    /// O Memo que disparou o evento (`None` se o `sender` não é um Memo deste form).
    pub fn sender_as_memo(&self, ui: &Ui, sender: ComponentId) -> Option<Memo> {
        self.find_memo(ui.name(sender)?)
    }

    /// O StatusBar deste form com o nome (`None` se não há um StatusBar com ele).
    pub fn find_status_bar(&self, name: &str) -> Option<StatusBar> {
        match name {
            "sbEditor" => Some(self.sbEditor),
            _ => None,
        }
    }

    /// O StatusBar que disparou o evento (`None` se o `sender` não é um StatusBar deste form).
    pub fn sender_as_status_bar(&self, ui: &Ui, sender: ComponentId) -> Option<StatusBar> {
        self.find_status_bar(ui.name(sender)?)
    }

    /// O ToolBar deste form com o nome (`None` se não há um ToolBar com ele).
    pub fn find_tool_bar(&self, name: &str) -> Option<ToolBar> {
        match name {
            "tbEditor" => Some(self.tbEditor),
            _ => None,
        }
    }

    /// O ToolBar que disparou o evento (`None` se o `sender` não é um ToolBar deste form).
    pub fn sender_as_tool_bar(&self, ui: &Ui, sender: ComponentId) -> Option<ToolBar> {
        self.find_tool_bar(ui.name(sender)?)
    }
}
