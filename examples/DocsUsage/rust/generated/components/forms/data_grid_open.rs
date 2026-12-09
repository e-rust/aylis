
/// O form frmDataGridOpen: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmDataGridOpen {
    pub form: Form,
    pub cdsPedidos: ClientDataSet,
    pub cdsPedidosNumero: Field,
    pub cdsPedidosCliente: Field,
    pub cdsPedidosTotal: Field,
    pub dsPedidos: DataSource,
    pub lblAberto: Label,
    pub grdPedidos: DataGrid,
    pub colNumero: Column,
    pub colCliente: Column,
    pub colTotal: Column,
    pub data: super::data_grid_open::Data,
}

/// Os componentes do frmDataGridOpen sem o estado, para o código fora dos handlers
/// (`FrmDataGridOpen::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmDataGridOpenComponents {
    pub form: Form,
    pub cdsPedidos: ClientDataSet,
    pub cdsPedidosNumero: Field,
    pub cdsPedidosCliente: Field,
    pub cdsPedidosTotal: Field,
    pub dsPedidos: DataSource,
    pub lblAberto: Label,
    pub grdPedidos: DataGrid,
    pub colNumero: Column,
    pub colCliente: Column,
    pub colTotal: Column,
}

impl std::ops::Deref for FrmDataGridOpen {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmDataGridOpen {
    /// Monta a instância de um frmDataGridOpen recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            cdsPedidos: ClientDataSet { id: handles::resolve(ui, root, "cdsPedidos", "ClientDataSet", &mut problems) },
            cdsPedidosNumero: Field { id: handles::resolve(ui, root, "cdsPedidosNumero", "Field", &mut problems) },
            cdsPedidosCliente: Field { id: handles::resolve(ui, root, "cdsPedidosCliente", "Field", &mut problems) },
            cdsPedidosTotal: Field { id: handles::resolve(ui, root, "cdsPedidosTotal", "Field", &mut problems) },
            dsPedidos: DataSource { id: handles::resolve(ui, root, "dsPedidos", "DataSource", &mut problems) },
            lblAberto: Label { id: handles::resolve(ui, root, "lblAberto", "Label", &mut problems) },
            grdPedidos: DataGrid { id: handles::resolve(ui, root, "grdPedidos", "DataGrid", &mut problems) },
            colNumero: Column { id: handles::resolve(ui, root, "colNumero", "Column", &mut problems) },
            colCliente: Column { id: handles::resolve(ui, root, "colCliente", "Column", &mut problems) },
            colTotal: Column { id: handles::resolve(ui, root, "colTotal", "Column", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmDataGridOpen não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmDataGridOpenComponents {
            form: instance.form,
            cdsPedidos: instance.cdsPedidos,
            cdsPedidosNumero: instance.cdsPedidosNumero,
            cdsPedidosCliente: instance.cdsPedidosCliente,
            cdsPedidosTotal: instance.cdsPedidosTotal,
            dsPedidos: instance.dsPedidos,
            lblAberto: instance.lblAberto,
            grdPedidos: instance.grdPedidos,
            colNumero: instance.colNumero,
            colCliente: instance.colCliente,
            colTotal: instance.colTotal,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmDataGridOpen aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmDataGridOpen chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmDataGridOpenComponents> {
        ui.form_components(ui.find_path("frmDataGridOpen")?)
    }

    /// Cria o frmDataGridOpen (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmDataGridOpen")
    }

    /// Cria mais um frmDataGridOpen dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmDataGridOpen`, `frmDataGridOpen2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmDataGridOpenComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmDataGridOpen")?;
        let name = ui.free_name_in(parent, "frmDataGridOpen");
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

    /// Os componentes de uma instância do frmDataGridOpen (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmDataGridOpenComponents> {
        ui.form_components(root)
    }

    /// O frmDataGridOpen aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmDataGridOpen, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmDataGridOpen> {
        ui.form_instance(ui.find_path("frmDataGridOpen")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmDataGridOpen> {
        let form = ui.find_path("frmDataGridOpen")?;
        ui.form_instance_mut(form)
    }

    /// O ClientDataSet deste form com o nome (`None` se não há um ClientDataSet com ele).
    pub fn find_client_data_set(&self, name: &str) -> Option<ClientDataSet> {
        match name {
            "cdsPedidos" => Some(self.cdsPedidos),
            _ => None,
        }
    }

    /// O ClientDataSet que disparou o evento (`None` se o `sender` não é um ClientDataSet deste form).
    pub fn sender_as_client_data_set(&self, ui: &Ui, sender: ComponentId) -> Option<ClientDataSet> {
        self.find_client_data_set(ui.name(sender)?)
    }

    /// O Column deste form com o nome (`None` se não há um Column com ele).
    pub fn find_column(&self, name: &str) -> Option<Column> {
        match name {
            "colNumero" => Some(self.colNumero),
            "colCliente" => Some(self.colCliente),
            "colTotal" => Some(self.colTotal),
            _ => None,
        }
    }

    /// O Column que disparou o evento (`None` se o `sender` não é um Column deste form).
    pub fn sender_as_column(&self, ui: &Ui, sender: ComponentId) -> Option<Column> {
        self.find_column(ui.name(sender)?)
    }

    /// O DataGrid deste form com o nome (`None` se não há um DataGrid com ele).
    pub fn find_data_grid(&self, name: &str) -> Option<DataGrid> {
        match name {
            "grdPedidos" => Some(self.grdPedidos),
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
            "dsPedidos" => Some(self.dsPedidos),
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
            "cdsPedidosNumero" => Some(self.cdsPedidosNumero),
            "cdsPedidosCliente" => Some(self.cdsPedidosCliente),
            "cdsPedidosTotal" => Some(self.cdsPedidosTotal),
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
            "lblAberto" => Some(self.lblAberto),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }
}
