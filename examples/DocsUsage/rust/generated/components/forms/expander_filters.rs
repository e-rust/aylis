
/// O form frmExpanderFilters: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmExpanderFilters {
    pub form: Form,
    pub expFiltros: Expander,
    pub chkEmEstoque: CheckBox,
    pub chkPromocao: CheckBox,
    pub data: super::expander_filters::Data,
}

/// Os componentes do frmExpanderFilters sem o estado, para o código fora dos handlers
/// (`FrmExpanderFilters::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmExpanderFiltersComponents {
    pub form: Form,
    pub expFiltros: Expander,
    pub chkEmEstoque: CheckBox,
    pub chkPromocao: CheckBox,
}

impl std::ops::Deref for FrmExpanderFilters {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmExpanderFilters {
    /// Monta a instância de um frmExpanderFilters recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            expFiltros: Expander { id: handles::resolve(ui, root, "expFiltros", "Expander", &mut problems) },
            chkEmEstoque: CheckBox { id: handles::resolve(ui, root, "chkEmEstoque", "CheckBox", &mut problems) },
            chkPromocao: CheckBox { id: handles::resolve(ui, root, "chkPromocao", "CheckBox", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmExpanderFilters não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmExpanderFiltersComponents {
            form: instance.form,
            expFiltros: instance.expFiltros,
            chkEmEstoque: instance.chkEmEstoque,
            chkPromocao: instance.chkPromocao,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmExpanderFilters aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmExpanderFilters chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmExpanderFiltersComponents> {
        ui.form_components(ui.find_path("frmExpanderFilters")?)
    }

    /// Cria o frmExpanderFilters (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmExpanderFilters")
    }

    /// Cria mais um frmExpanderFilters dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmExpanderFilters`, `frmExpanderFilters2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmExpanderFiltersComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmExpanderFilters")?;
        let name = ui.free_name_in(parent, "frmExpanderFilters");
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

    /// Os componentes de uma instância do frmExpanderFilters (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmExpanderFiltersComponents> {
        ui.form_components(root)
    }

    /// O frmExpanderFilters aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmExpanderFilters, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmExpanderFilters> {
        ui.form_instance(ui.find_path("frmExpanderFilters")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmExpanderFilters> {
        let form = ui.find_path("frmExpanderFilters")?;
        ui.form_instance_mut(form)
    }

    /// O CheckBox deste form com o nome (`None` se não há um CheckBox com ele).
    pub fn find_check_box(&self, name: &str) -> Option<CheckBox> {
        match name {
            "chkEmEstoque" => Some(self.chkEmEstoque),
            "chkPromocao" => Some(self.chkPromocao),
            _ => None,
        }
    }

    /// O CheckBox que disparou o evento (`None` se o `sender` não é um CheckBox deste form).
    pub fn sender_as_check_box(&self, ui: &Ui, sender: ComponentId) -> Option<CheckBox> {
        self.find_check_box(ui.name(sender)?)
    }

    /// O Expander deste form com o nome (`None` se não há um Expander com ele).
    pub fn find_expander(&self, name: &str) -> Option<Expander> {
        match name {
            "expFiltros" => Some(self.expFiltros),
            _ => None,
        }
    }

    /// O Expander que disparou o evento (`None` se o `sender` não é um Expander deste form).
    pub fn sender_as_expander(&self, ui: &Ui, sender: ComponentId) -> Option<Expander> {
        self.find_expander(ui.name(sender)?)
    }
}
