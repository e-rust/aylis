
/// O form frmTabControlLazy: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmTabControlLazy {
    pub form: Form,
    pub lblAba: Label,
    pub tcCliente: TabControl,
    pub tabDados: TabItem,
    pub edtNome: Edit,
    pub tabHistorico: TabItem,
    pub lstHistorico: ListBox,
    pub data: super::tab_control_lazy::Data,
}

/// Os componentes do frmTabControlLazy sem o estado, para o código fora dos handlers
/// (`FrmTabControlLazy::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmTabControlLazyComponents {
    pub form: Form,
    pub lblAba: Label,
    pub tcCliente: TabControl,
    pub tabDados: TabItem,
    pub edtNome: Edit,
    pub tabHistorico: TabItem,
    pub lstHistorico: ListBox,
}

impl std::ops::Deref for FrmTabControlLazy {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmTabControlLazy {
    /// Monta a instância de um frmTabControlLazy recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            lblAba: Label { id: handles::resolve(ui, root, "lblAba", "Label", &mut problems) },
            tcCliente: TabControl { id: handles::resolve(ui, root, "tcCliente", "TabControl", &mut problems) },
            tabDados: TabItem { id: handles::resolve(ui, root, "tabDados", "TabItem", &mut problems) },
            edtNome: Edit { id: handles::resolve(ui, root, "edtNome", "Edit", &mut problems) },
            tabHistorico: TabItem { id: handles::resolve(ui, root, "tabHistorico", "TabItem", &mut problems) },
            lstHistorico: ListBox { id: handles::resolve(ui, root, "lstHistorico", "ListBox", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmTabControlLazy não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmTabControlLazyComponents {
            form: instance.form,
            lblAba: instance.lblAba,
            tcCliente: instance.tcCliente,
            tabDados: instance.tabDados,
            edtNome: instance.edtNome,
            tabHistorico: instance.tabHistorico,
            lstHistorico: instance.lstHistorico,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmTabControlLazy aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmTabControlLazy chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmTabControlLazyComponents> {
        ui.form_components(ui.find_path("frmTabControlLazy")?)
    }

    /// Cria o frmTabControlLazy (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmTabControlLazy")
    }

    /// Cria mais um frmTabControlLazy dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmTabControlLazy`, `frmTabControlLazy2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmTabControlLazyComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmTabControlLazy")?;
        let name = ui.free_name_in(parent, "frmTabControlLazy");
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

    /// Os componentes de uma instância do frmTabControlLazy (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmTabControlLazyComponents> {
        ui.form_components(root)
    }

    /// O frmTabControlLazy aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmTabControlLazy, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmTabControlLazy> {
        ui.form_instance(ui.find_path("frmTabControlLazy")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmTabControlLazy> {
        let form = ui.find_path("frmTabControlLazy")?;
        ui.form_instance_mut(form)
    }

    /// O Edit deste form com o nome (`None` se não há um Edit com ele).
    pub fn find_edit(&self, name: &str) -> Option<Edit> {
        match name {
            "edtNome" => Some(self.edtNome),
            _ => None,
        }
    }

    /// O Edit que disparou o evento (`None` se o `sender` não é um Edit deste form).
    pub fn sender_as_edit(&self, ui: &Ui, sender: ComponentId) -> Option<Edit> {
        self.find_edit(ui.name(sender)?)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblAba" => Some(self.lblAba),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }

    /// O ListBox deste form com o nome (`None` se não há um ListBox com ele).
    pub fn find_list_box(&self, name: &str) -> Option<ListBox> {
        match name {
            "lstHistorico" => Some(self.lstHistorico),
            _ => None,
        }
    }

    /// O ListBox que disparou o evento (`None` se o `sender` não é um ListBox deste form).
    pub fn sender_as_list_box(&self, ui: &Ui, sender: ComponentId) -> Option<ListBox> {
        self.find_list_box(ui.name(sender)?)
    }

    /// O TabControl deste form com o nome (`None` se não há um TabControl com ele).
    pub fn find_tab_control(&self, name: &str) -> Option<TabControl> {
        match name {
            "tcCliente" => Some(self.tcCliente),
            _ => None,
        }
    }

    /// O TabControl que disparou o evento (`None` se o `sender` não é um TabControl deste form).
    pub fn sender_as_tab_control(&self, ui: &Ui, sender: ComponentId) -> Option<TabControl> {
        self.find_tab_control(ui.name(sender)?)
    }

    /// O TabItem deste form com o nome (`None` se não há um TabItem com ele).
    pub fn find_tab_item(&self, name: &str) -> Option<TabItem> {
        match name {
            "tabDados" => Some(self.tabDados),
            "tabHistorico" => Some(self.tabHistorico),
            _ => None,
        }
    }

    /// O TabItem que disparou o evento (`None` se o `sender` não é um TabItem deste form).
    pub fn sender_as_tab_item(&self, ui: &Ui, sender: ComponentId) -> Option<TabItem> {
        self.find_tab_item(ui.name(sender)?)
    }
}
