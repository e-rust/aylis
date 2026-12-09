
/// O form frmDBChartSales: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmDBChartSales {
    pub form: Form,
    pub cdsVendas: ClientDataSet,
    pub cdsVendasMes: Field,
    pub cdsVendasTotal: Field,
    pub dsVendas: DataSource,
    pub lblDestaque: Label,
    pub chVendas: DBChart,
    pub data: super::db_chart_sales::Data,
}

/// Os componentes do frmDBChartSales sem o estado, para o código fora dos handlers
/// (`FrmDBChartSales::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmDBChartSalesComponents {
    pub form: Form,
    pub cdsVendas: ClientDataSet,
    pub cdsVendasMes: Field,
    pub cdsVendasTotal: Field,
    pub dsVendas: DataSource,
    pub lblDestaque: Label,
    pub chVendas: DBChart,
}

impl std::ops::Deref for FrmDBChartSales {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmDBChartSales {
    /// Monta a instância de um frmDBChartSales recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            cdsVendas: ClientDataSet { id: handles::resolve(ui, root, "cdsVendas", "ClientDataSet", &mut problems) },
            cdsVendasMes: Field { id: handles::resolve(ui, root, "cdsVendasMes", "Field", &mut problems) },
            cdsVendasTotal: Field { id: handles::resolve(ui, root, "cdsVendasTotal", "Field", &mut problems) },
            dsVendas: DataSource { id: handles::resolve(ui, root, "dsVendas", "DataSource", &mut problems) },
            lblDestaque: Label { id: handles::resolve(ui, root, "lblDestaque", "Label", &mut problems) },
            chVendas: DBChart { id: handles::resolve(ui, root, "chVendas", "DBChart", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmDBChartSales não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmDBChartSalesComponents {
            form: instance.form,
            cdsVendas: instance.cdsVendas,
            cdsVendasMes: instance.cdsVendasMes,
            cdsVendasTotal: instance.cdsVendasTotal,
            dsVendas: instance.dsVendas,
            lblDestaque: instance.lblDestaque,
            chVendas: instance.chVendas,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmDBChartSales aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmDBChartSales chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmDBChartSalesComponents> {
        ui.form_components(ui.find_path("frmDBChartSales")?)
    }

    /// Cria o frmDBChartSales (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmDBChartSales")
    }

    /// Cria mais um frmDBChartSales dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmDBChartSales`, `frmDBChartSales2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmDBChartSalesComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmDBChartSales")?;
        let name = ui.free_name_in(parent, "frmDBChartSales");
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

    /// Os componentes de uma instância do frmDBChartSales (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmDBChartSalesComponents> {
        ui.form_components(root)
    }

    /// O frmDBChartSales aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmDBChartSales, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmDBChartSales> {
        ui.form_instance(ui.find_path("frmDBChartSales")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmDBChartSales> {
        let form = ui.find_path("frmDBChartSales")?;
        ui.form_instance_mut(form)
    }

    /// O ClientDataSet deste form com o nome (`None` se não há um ClientDataSet com ele).
    pub fn find_client_data_set(&self, name: &str) -> Option<ClientDataSet> {
        match name {
            "cdsVendas" => Some(self.cdsVendas),
            _ => None,
        }
    }

    /// O ClientDataSet que disparou o evento (`None` se o `sender` não é um ClientDataSet deste form).
    pub fn sender_as_client_data_set(&self, ui: &Ui, sender: ComponentId) -> Option<ClientDataSet> {
        self.find_client_data_set(ui.name(sender)?)
    }

    /// O DBChart deste form com o nome (`None` se não há um DBChart com ele).
    pub fn find_d_b_chart(&self, name: &str) -> Option<DBChart> {
        match name {
            "chVendas" => Some(self.chVendas),
            _ => None,
        }
    }

    /// O DBChart que disparou o evento (`None` se o `sender` não é um DBChart deste form).
    pub fn sender_as_d_b_chart(&self, ui: &Ui, sender: ComponentId) -> Option<DBChart> {
        self.find_d_b_chart(ui.name(sender)?)
    }

    /// O DataSource deste form com o nome (`None` se não há um DataSource com ele).
    pub fn find_data_source(&self, name: &str) -> Option<DataSource> {
        match name {
            "dsVendas" => Some(self.dsVendas),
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
            "cdsVendasMes" => Some(self.cdsVendasMes),
            "cdsVendasTotal" => Some(self.cdsVendasTotal),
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
            "lblDestaque" => Some(self.lblDestaque),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }
}
