
/// O form frmTreeViewCategories: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmTreeViewCategories {
    pub form: Form,
    pub lblCaminho: Label,
    pub tvCategorias: TreeView,
    pub data: super::tree_view_categories::Data,
}

/// Os componentes do frmTreeViewCategories sem o estado, para o código fora dos handlers
/// (`FrmTreeViewCategories::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmTreeViewCategoriesComponents {
    pub form: Form,
    pub lblCaminho: Label,
    pub tvCategorias: TreeView,
}

impl std::ops::Deref for FrmTreeViewCategories {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmTreeViewCategories {
    /// Monta a instância de um frmTreeViewCategories recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            lblCaminho: Label { id: handles::resolve(ui, root, "lblCaminho", "Label", &mut problems) },
            tvCategorias: TreeView { id: handles::resolve(ui, root, "tvCategorias", "TreeView", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmTreeViewCategories não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmTreeViewCategoriesComponents {
            form: instance.form,
            lblCaminho: instance.lblCaminho,
            tvCategorias: instance.tvCategorias,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmTreeViewCategories aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmTreeViewCategories chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmTreeViewCategoriesComponents> {
        ui.form_components(ui.find_path("frmTreeViewCategories")?)
    }

    /// Cria o frmTreeViewCategories (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmTreeViewCategories")
    }

    /// Cria mais um frmTreeViewCategories dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmTreeViewCategories`, `frmTreeViewCategories2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmTreeViewCategoriesComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmTreeViewCategories")?;
        let name = ui.free_name_in(parent, "frmTreeViewCategories");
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

    /// Os componentes de uma instância do frmTreeViewCategories (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmTreeViewCategoriesComponents> {
        ui.form_components(root)
    }

    /// O frmTreeViewCategories aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmTreeViewCategories, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmTreeViewCategories> {
        ui.form_instance(ui.find_path("frmTreeViewCategories")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmTreeViewCategories> {
        let form = ui.find_path("frmTreeViewCategories")?;
        ui.form_instance_mut(form)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblCaminho" => Some(self.lblCaminho),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }

    /// O TreeView deste form com o nome (`None` se não há um TreeView com ele).
    pub fn find_tree_view(&self, name: &str) -> Option<TreeView> {
        match name {
            "tvCategorias" => Some(self.tvCategorias),
            _ => None,
        }
    }

    /// O TreeView que disparou o evento (`None` se o `sender` não é um TreeView deste form).
    pub fn sender_as_tree_view(&self, ui: &Ui, sender: ComponentId) -> Option<TreeView> {
        self.find_tree_view(ui.name(sender)?)
    }
}
