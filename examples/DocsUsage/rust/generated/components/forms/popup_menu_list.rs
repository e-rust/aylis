
/// O form frmPopupMenuList: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmPopupMenuList {
    pub form: Form,
    pub pmRecentes: PopupMenu,
    pub mnuRemover: MenuItem,
    pub lstRecentes: ListBox,
    pub data: super::popup_menu_list::Data,
}

/// Os componentes do frmPopupMenuList sem o estado, para o código fora dos handlers
/// (`FrmPopupMenuList::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmPopupMenuListComponents {
    pub form: Form,
    pub pmRecentes: PopupMenu,
    pub mnuRemover: MenuItem,
    pub lstRecentes: ListBox,
}

impl std::ops::Deref for FrmPopupMenuList {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmPopupMenuList {
    /// Monta a instância de um frmPopupMenuList recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            pmRecentes: PopupMenu { id: handles::resolve(ui, root, "pmRecentes", "PopupMenu", &mut problems) },
            mnuRemover: MenuItem { id: handles::resolve(ui, root, "mnuRemover", "MenuItem", &mut problems) },
            lstRecentes: ListBox { id: handles::resolve(ui, root, "lstRecentes", "ListBox", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmPopupMenuList não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmPopupMenuListComponents {
            form: instance.form,
            pmRecentes: instance.pmRecentes,
            mnuRemover: instance.mnuRemover,
            lstRecentes: instance.lstRecentes,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmPopupMenuList aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmPopupMenuList chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmPopupMenuListComponents> {
        ui.form_components(ui.find_path("frmPopupMenuList")?)
    }

    /// Cria o frmPopupMenuList (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmPopupMenuList")
    }

    /// Cria mais um frmPopupMenuList dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmPopupMenuList`, `frmPopupMenuList2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmPopupMenuListComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmPopupMenuList")?;
        let name = ui.free_name_in(parent, "frmPopupMenuList");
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

    /// Os componentes de uma instância do frmPopupMenuList (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmPopupMenuListComponents> {
        ui.form_components(root)
    }

    /// O frmPopupMenuList aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmPopupMenuList, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmPopupMenuList> {
        ui.form_instance(ui.find_path("frmPopupMenuList")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmPopupMenuList> {
        let form = ui.find_path("frmPopupMenuList")?;
        ui.form_instance_mut(form)
    }

    /// O ListBox deste form com o nome (`None` se não há um ListBox com ele).
    pub fn find_list_box(&self, name: &str) -> Option<ListBox> {
        match name {
            "lstRecentes" => Some(self.lstRecentes),
            _ => None,
        }
    }

    /// O ListBox que disparou o evento (`None` se o `sender` não é um ListBox deste form).
    pub fn sender_as_list_box(&self, ui: &Ui, sender: ComponentId) -> Option<ListBox> {
        self.find_list_box(ui.name(sender)?)
    }

    /// O MenuItem deste form com o nome (`None` se não há um MenuItem com ele).
    pub fn find_menu_item(&self, name: &str) -> Option<MenuItem> {
        match name {
            "mnuRemover" => Some(self.mnuRemover),
            _ => None,
        }
    }

    /// O MenuItem que disparou o evento (`None` se o `sender` não é um MenuItem deste form).
    pub fn sender_as_menu_item(&self, ui: &Ui, sender: ComponentId) -> Option<MenuItem> {
        self.find_menu_item(ui.name(sender)?)
    }

    /// O PopupMenu deste form com o nome (`None` se não há um PopupMenu com ele).
    pub fn find_popup_menu(&self, name: &str) -> Option<PopupMenu> {
        match name {
            "pmRecentes" => Some(self.pmRecentes),
            _ => None,
        }
    }

    /// O PopupMenu que disparou o evento (`None` se o `sender` não é um PopupMenu deste form).
    pub fn sender_as_popup_menu(&self, ui: &Ui, sender: ComponentId) -> Option<PopupMenu> {
        self.find_popup_menu(ui.name(sender)?)
    }
}
