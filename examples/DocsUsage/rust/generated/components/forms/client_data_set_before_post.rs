
/// O form frmClientDataSetBeforePost: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmClientDataSetBeforePost {
    pub form: Form,
    pub cdsClientes: ClientDataSet,
    pub cdsClientesCodigo: Field,
    pub cdsClientesNome: Field,
    pub cdsClientesEmail: Field,
    pub dsClientes: DataSource,
    pub grdClientes: DataGrid,
    pub data: super::client_data_set_before_post::Data,
}

/// Os componentes do frmClientDataSetBeforePost sem o estado, para o código fora dos handlers
/// (`FrmClientDataSetBeforePost::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmClientDataSetBeforePostComponents {
    pub form: Form,
    pub cdsClientes: ClientDataSet,
    pub cdsClientesCodigo: Field,
    pub cdsClientesNome: Field,
    pub cdsClientesEmail: Field,
    pub dsClientes: DataSource,
    pub grdClientes: DataGrid,
}

impl std::ops::Deref for FrmClientDataSetBeforePost {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmClientDataSetBeforePost {
    /// Monta a instância de um frmClientDataSetBeforePost recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            cdsClientes: ClientDataSet { id: handles::resolve(ui, root, "cdsClientes", "ClientDataSet", &mut problems) },
            cdsClientesCodigo: Field { id: handles::resolve(ui, root, "cdsClientesCodigo", "Field", &mut problems) },
            cdsClientesNome: Field { id: handles::resolve(ui, root, "cdsClientesNome", "Field", &mut problems) },
            cdsClientesEmail: Field { id: handles::resolve(ui, root, "cdsClientesEmail", "Field", &mut problems) },
            dsClientes: DataSource { id: handles::resolve(ui, root, "dsClientes", "DataSource", &mut problems) },
            grdClientes: DataGrid { id: handles::resolve(ui, root, "grdClientes", "DataGrid", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmClientDataSetBeforePost não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmClientDataSetBeforePostComponents {
            form: instance.form,
            cdsClientes: instance.cdsClientes,
            cdsClientesCodigo: instance.cdsClientesCodigo,
            cdsClientesNome: instance.cdsClientesNome,
            cdsClientesEmail: instance.cdsClientesEmail,
            dsClientes: instance.dsClientes,
            grdClientes: instance.grdClientes,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmClientDataSetBeforePost aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmClientDataSetBeforePost chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmClientDataSetBeforePostComponents> {
        ui.form_components(ui.find_path("frmClientDataSetBeforePost")?)
    }

    /// Cria o frmClientDataSetBeforePost (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmClientDataSetBeforePost")
    }

    /// Cria mais um frmClientDataSetBeforePost dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmClientDataSetBeforePost`, `frmClientDataSetBeforePost2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmClientDataSetBeforePostComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmClientDataSetBeforePost")?;
        let name = ui.free_name_in(parent, "frmClientDataSetBeforePost");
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

    /// Os componentes de uma instância do frmClientDataSetBeforePost (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmClientDataSetBeforePostComponents> {
        ui.form_components(root)
    }

    /// O frmClientDataSetBeforePost aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmClientDataSetBeforePost, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmClientDataSetBeforePost> {
        ui.form_instance(ui.find_path("frmClientDataSetBeforePost")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmClientDataSetBeforePost> {
        let form = ui.find_path("frmClientDataSetBeforePost")?;
        ui.form_instance_mut(form)
    }

    /// O ClientDataSet deste form com o nome (`None` se não há um ClientDataSet com ele).
    pub fn find_client_data_set(&self, name: &str) -> Option<ClientDataSet> {
        match name {
            "cdsClientes" => Some(self.cdsClientes),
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
            "grdClientes" => Some(self.grdClientes),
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
            "dsClientes" => Some(self.dsClientes),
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
            "cdsClientesCodigo" => Some(self.cdsClientesCodigo),
            "cdsClientesNome" => Some(self.cdsClientesNome),
            "cdsClientesEmail" => Some(self.cdsClientesEmail),
            _ => None,
        }
    }

    /// O Field que disparou o evento (`None` se o `sender` não é um Field deste form).
    pub fn sender_as_field(&self, ui: &Ui, sender: ComponentId) -> Option<Field> {
        self.find_field(ui.name(sender)?)
    }
}
