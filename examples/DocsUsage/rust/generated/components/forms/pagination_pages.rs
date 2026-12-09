
/// O form frmPaginationPages: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmPaginationPages {
    pub form: Form,
    pub pagClientes: Pagination,
    pub lstClientes: ListBox,
    pub data: super::pagination_pages::Data,
}

/// Os componentes do frmPaginationPages sem o estado, para o código fora dos handlers
/// (`FrmPaginationPages::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmPaginationPagesComponents {
    pub form: Form,
    pub pagClientes: Pagination,
    pub lstClientes: ListBox,
}

impl std::ops::Deref for FrmPaginationPages {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmPaginationPages {
    /// Monta a instância de um frmPaginationPages recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            pagClientes: Pagination { id: handles::resolve(ui, root, "pagClientes", "Pagination", &mut problems) },
            lstClientes: ListBox { id: handles::resolve(ui, root, "lstClientes", "ListBox", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmPaginationPages não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmPaginationPagesComponents {
            form: instance.form,
            pagClientes: instance.pagClientes,
            lstClientes: instance.lstClientes,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmPaginationPages aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmPaginationPages chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmPaginationPagesComponents> {
        ui.form_components(ui.find_path("frmPaginationPages")?)
    }

    /// Cria o frmPaginationPages (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmPaginationPages")
    }

    /// Cria mais um frmPaginationPages dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmPaginationPages`, `frmPaginationPages2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmPaginationPagesComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmPaginationPages")?;
        let name = ui.free_name_in(parent, "frmPaginationPages");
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

    /// Os componentes de uma instância do frmPaginationPages (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmPaginationPagesComponents> {
        ui.form_components(root)
    }

    /// O frmPaginationPages aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmPaginationPages, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmPaginationPages> {
        ui.form_instance(ui.find_path("frmPaginationPages")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmPaginationPages> {
        let form = ui.find_path("frmPaginationPages")?;
        ui.form_instance_mut(form)
    }

    /// O ListBox deste form com o nome (`None` se não há um ListBox com ele).
    pub fn find_list_box(&self, name: &str) -> Option<ListBox> {
        match name {
            "lstClientes" => Some(self.lstClientes),
            _ => None,
        }
    }

    /// O ListBox que disparou o evento (`None` se o `sender` não é um ListBox deste form).
    pub fn sender_as_list_box(&self, ui: &Ui, sender: ComponentId) -> Option<ListBox> {
        self.find_list_box(ui.name(sender)?)
    }

    /// O Pagination deste form com o nome (`None` se não há um Pagination com ele).
    pub fn find_pagination(&self, name: &str) -> Option<Pagination> {
        match name {
            "pagClientes" => Some(self.pagClientes),
            _ => None,
        }
    }

    /// O Pagination que disparou o evento (`None` se o `sender` não é um Pagination deste form).
    pub fn sender_as_pagination(&self, ui: &Ui, sender: ComponentId) -> Option<Pagination> {
        self.find_pagination(ui.name(sender)?)
    }
}
