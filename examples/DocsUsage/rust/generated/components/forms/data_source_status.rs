
/// O form frmDataSourceStatus: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmDataSourceStatus {
    pub form: Form,
    pub cdsProdutos: ClientDataSet,
    pub cdsProdutosCodigo: Field,
    pub cdsProdutosNome: Field,
    pub dsProdutos: DataSource,
    pub lblPosicao: Label,
    pub lblEstado: Label,
    pub grdProdutos: DataGrid,
    pub data: super::data_source_status::Data,
}

/// Os componentes do frmDataSourceStatus sem o estado, para o código fora dos handlers
/// (`FrmDataSourceStatus::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmDataSourceStatusComponents {
    pub form: Form,
    pub cdsProdutos: ClientDataSet,
    pub cdsProdutosCodigo: Field,
    pub cdsProdutosNome: Field,
    pub dsProdutos: DataSource,
    pub lblPosicao: Label,
    pub lblEstado: Label,
    pub grdProdutos: DataGrid,
}

impl std::ops::Deref for FrmDataSourceStatus {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmDataSourceStatus {
    /// Monta a instância de um frmDataSourceStatus recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            cdsProdutos: ClientDataSet { id: handles::resolve(ui, root, "cdsProdutos", "ClientDataSet", &mut problems) },
            cdsProdutosCodigo: Field { id: handles::resolve(ui, root, "cdsProdutosCodigo", "Field", &mut problems) },
            cdsProdutosNome: Field { id: handles::resolve(ui, root, "cdsProdutosNome", "Field", &mut problems) },
            dsProdutos: DataSource { id: handles::resolve(ui, root, "dsProdutos", "DataSource", &mut problems) },
            lblPosicao: Label { id: handles::resolve(ui, root, "lblPosicao", "Label", &mut problems) },
            lblEstado: Label { id: handles::resolve(ui, root, "lblEstado", "Label", &mut problems) },
            grdProdutos: DataGrid { id: handles::resolve(ui, root, "grdProdutos", "DataGrid", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmDataSourceStatus não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmDataSourceStatusComponents {
            form: instance.form,
            cdsProdutos: instance.cdsProdutos,
            cdsProdutosCodigo: instance.cdsProdutosCodigo,
            cdsProdutosNome: instance.cdsProdutosNome,
            dsProdutos: instance.dsProdutos,
            lblPosicao: instance.lblPosicao,
            lblEstado: instance.lblEstado,
            grdProdutos: instance.grdProdutos,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmDataSourceStatus aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmDataSourceStatus chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmDataSourceStatusComponents> {
        ui.form_components(ui.find_path("frmDataSourceStatus")?)
    }

    /// Cria o frmDataSourceStatus (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmDataSourceStatus")
    }

    /// Cria mais um frmDataSourceStatus dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmDataSourceStatus`, `frmDataSourceStatus2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmDataSourceStatusComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmDataSourceStatus")?;
        let name = ui.free_name_in(parent, "frmDataSourceStatus");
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

    /// Os componentes de uma instância do frmDataSourceStatus (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmDataSourceStatusComponents> {
        ui.form_components(root)
    }

    /// O frmDataSourceStatus aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmDataSourceStatus, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmDataSourceStatus> {
        ui.form_instance(ui.find_path("frmDataSourceStatus")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmDataSourceStatus> {
        let form = ui.find_path("frmDataSourceStatus")?;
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
            "cdsProdutosNome" => Some(self.cdsProdutosNome),
            _ => None,
        }
    }

    /// O Field que disparou o evento (`None` se o `sender` não é um Field deste form).
    pub fn sender_as_field(&self, ui: &Ui, sender: ComponentId) -> Option<Field> {
        self.find_field(ui.name(sender)?)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblPosicao" => Some(self.lblPosicao),
            "lblEstado" => Some(self.lblEstado),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }
}
