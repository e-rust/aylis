
/// O form frmChipGroupFilter: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmChipGroupFilter {
    pub form: Form,
    pub chpFiltros: ChipGroup,
    pub lstPratos: ListBox,
    pub data: super::chip_group_filter::Data,
}

/// Os componentes do frmChipGroupFilter sem o estado, para o código fora dos handlers
/// (`FrmChipGroupFilter::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmChipGroupFilterComponents {
    pub form: Form,
    pub chpFiltros: ChipGroup,
    pub lstPratos: ListBox,
}

impl std::ops::Deref for FrmChipGroupFilter {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmChipGroupFilter {
    /// Monta a instância de um frmChipGroupFilter recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            chpFiltros: ChipGroup { id: handles::resolve(ui, root, "chpFiltros", "ChipGroup", &mut problems) },
            lstPratos: ListBox { id: handles::resolve(ui, root, "lstPratos", "ListBox", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmChipGroupFilter não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmChipGroupFilterComponents {
            form: instance.form,
            chpFiltros: instance.chpFiltros,
            lstPratos: instance.lstPratos,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmChipGroupFilter aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmChipGroupFilter chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmChipGroupFilterComponents> {
        ui.form_components(ui.find_path("frmChipGroupFilter")?)
    }

    /// Cria o frmChipGroupFilter (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmChipGroupFilter")
    }

    /// Cria mais um frmChipGroupFilter dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmChipGroupFilter`, `frmChipGroupFilter2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmChipGroupFilterComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmChipGroupFilter")?;
        let name = ui.free_name_in(parent, "frmChipGroupFilter");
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

    /// Os componentes de uma instância do frmChipGroupFilter (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmChipGroupFilterComponents> {
        ui.form_components(root)
    }

    /// O frmChipGroupFilter aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmChipGroupFilter, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmChipGroupFilter> {
        ui.form_instance(ui.find_path("frmChipGroupFilter")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmChipGroupFilter> {
        let form = ui.find_path("frmChipGroupFilter")?;
        ui.form_instance_mut(form)
    }

    /// O ChipGroup deste form com o nome (`None` se não há um ChipGroup com ele).
    pub fn find_chip_group(&self, name: &str) -> Option<ChipGroup> {
        match name {
            "chpFiltros" => Some(self.chpFiltros),
            _ => None,
        }
    }

    /// O ChipGroup que disparou o evento (`None` se o `sender` não é um ChipGroup deste form).
    pub fn sender_as_chip_group(&self, ui: &Ui, sender: ComponentId) -> Option<ChipGroup> {
        self.find_chip_group(ui.name(sender)?)
    }

    /// O ListBox deste form com o nome (`None` se não há um ListBox com ele).
    pub fn find_list_box(&self, name: &str) -> Option<ListBox> {
        match name {
            "lstPratos" => Some(self.lstPratos),
            _ => None,
        }
    }

    /// O ListBox que disparou o evento (`None` se o `sender` não é um ListBox deste form).
    pub fn sender_as_list_box(&self, ui: &Ui, sender: ComponentId) -> Option<ListBox> {
        self.find_list_box(ui.name(sender)?)
    }
}
