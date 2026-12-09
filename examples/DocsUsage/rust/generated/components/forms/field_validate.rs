
/// O form frmFieldValidate: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmFieldValidate {
    pub form: Form,
    pub cdsProdutos: ClientDataSet,
    pub cdsProdutosCodigo: Field,
    pub cdsProdutosEan: Field,
    pub cdsProdutosPreco: Field,
    pub dsProdutos: DataSource,
    pub grdProdutos: DataGrid,
    pub data: super::field_validate::Data,
}

/// Os componentes do frmFieldValidate sem o estado, para o código fora dos handlers
/// (`FrmFieldValidate::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmFieldValidateComponents {
    pub form: Form,
    pub cdsProdutos: ClientDataSet,
    pub cdsProdutosCodigo: Field,
    pub cdsProdutosEan: Field,
    pub cdsProdutosPreco: Field,
    pub dsProdutos: DataSource,
    pub grdProdutos: DataGrid,
}

impl std::ops::Deref for FrmFieldValidate {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmFieldValidate {
    /// Monta a instância de um frmFieldValidate recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            cdsProdutos: ClientDataSet { id: handles::resolve(ui, root, "cdsProdutos", "ClientDataSet", &mut problems) },
            cdsProdutosCodigo: Field { id: handles::resolve(ui, root, "cdsProdutosCodigo", "Field", &mut problems) },
            cdsProdutosEan: Field { id: handles::resolve(ui, root, "cdsProdutosEan", "Field", &mut problems) },
            cdsProdutosPreco: Field { id: handles::resolve(ui, root, "cdsProdutosPreco", "Field", &mut problems) },
            dsProdutos: DataSource { id: handles::resolve(ui, root, "dsProdutos", "DataSource", &mut problems) },
            grdProdutos: DataGrid { id: handles::resolve(ui, root, "grdProdutos", "DataGrid", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmFieldValidate não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmFieldValidateComponents {
            form: instance.form,
            cdsProdutos: instance.cdsProdutos,
            cdsProdutosCodigo: instance.cdsProdutosCodigo,
            cdsProdutosEan: instance.cdsProdutosEan,
            cdsProdutosPreco: instance.cdsProdutosPreco,
            dsProdutos: instance.dsProdutos,
            grdProdutos: instance.grdProdutos,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmFieldValidate aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmFieldValidate chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmFieldValidateComponents> {
        ui.form_components(ui.find_path("frmFieldValidate")?)
    }

    /// Cria o frmFieldValidate (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmFieldValidate")
    }

    /// Cria mais um frmFieldValidate dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmFieldValidate`, `frmFieldValidate2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmFieldValidateComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmFieldValidate")?;
        let name = ui.free_name_in(parent, "frmFieldValidate");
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

    /// Os componentes de uma instância do frmFieldValidate (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmFieldValidateComponents> {
        ui.form_components(root)
    }

    /// O frmFieldValidate aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmFieldValidate, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmFieldValidate> {
        ui.form_instance(ui.find_path("frmFieldValidate")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmFieldValidate> {
        let form = ui.find_path("frmFieldValidate")?;
        ui.form_instance_mut(form)
    }

    /// O ClientDataSet deste form com o nome (`None` se não há um ClientDataSet com ele).
    pub fn find_client_data_set(&self, name: &str) -> Option<ClientDataSet> {
        match name {
            "cdsProdutos" => Some(self.cdsProdutos),
            _ => None,
        }
    }

    /// O ClientDataSet que disparou o evento (`None` se o `sender` não é um ClientDataSet deste form).
    pub fn sender_as_client_data_set(&self, ui: &Ui, sender: ComponentId) -> Option<ClientDataSet> {
        self.find_client_data_set(ui.name(sender)?)
    }

    /// O DataGrid deste form com o nome (`None` se não há um DataGrid com ele).
    pub fn find_data_grid(&self, name: &str) -> Option<DataGrid> {
        match name {
            "grdProdutos" => Some(self.grdProdutos),
            _ => None,
        }
    }

    /// O DataGrid que disparou o evento (`None` se o `sender` não é um DataGrid deste form).
    pub fn sender_as_data_grid(&self, ui: &Ui, sender: ComponentId) -> Option<DataGrid> {
        self.find_data_grid(ui.name(sender)?)
    }

    /// O DataSource deste form com o nome (`None` se não há um DataSource com ele).
    pub fn find_data_source(&self, name: &str) -> Option<DataSource> {
        match name {
            "dsProdutos" => Some(self.dsProdutos),
            _ => None,
        }
    }

    /// O DataSource que disparou o evento (`None` se o `sender` não é um DataSource deste form).
    pub fn sender_as_data_source(&self, ui: &Ui, sender: ComponentId) -> Option<DataSource> {
        self.find_data_source(ui.name(sender)?)
    }

    /// O Field deste form com o nome (`None` se não há um Field com ele).
    pub fn find_field(&self, name: &str) -> Option<Field> {
        match name {
            "cdsProdutosCodigo" => Some(self.cdsProdutosCodigo),
            "cdsProdutosEan" => Some(self.cdsProdutosEan),
            "cdsProdutosPreco" => Some(self.cdsProdutosPreco),
            _ => None,
        }
    }

    /// O Field que disparou o evento (`None` se o `sender` não é um Field deste form).
    pub fn sender_as_field(&self, ui: &Ui, sender: ComponentId) -> Option<Field> {
        self.find_field(ui.name(sender)?)
    }
}
