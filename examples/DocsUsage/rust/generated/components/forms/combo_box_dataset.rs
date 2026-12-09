
/// O form frmComboBoxDataset: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmComboBoxDataset {
    pub form: Form,
    pub cdsCidades: ClientDataSet,
    pub cdsCidadesCodigo: Field,
    pub cdsCidadesNome: Field,
    pub cdsCidadesUf: Field,
    pub cmbCidade: ComboBox,
    pub lblEscolha: Label,
    pub data: super::combo_box_dataset::Data,
}

/// Os componentes do frmComboBoxDataset sem o estado, para o código fora dos handlers
/// (`FrmComboBoxDataset::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmComboBoxDatasetComponents {
    pub form: Form,
    pub cdsCidades: ClientDataSet,
    pub cdsCidadesCodigo: Field,
    pub cdsCidadesNome: Field,
    pub cdsCidadesUf: Field,
    pub cmbCidade: ComboBox,
    pub lblEscolha: Label,
}

impl std::ops::Deref for FrmComboBoxDataset {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmComboBoxDataset {
    /// Monta a instância de um frmComboBoxDataset recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            cdsCidades: ClientDataSet { id: handles::resolve(ui, root, "cdsCidades", "ClientDataSet", &mut problems) },
            cdsCidadesCodigo: Field { id: handles::resolve(ui, root, "cdsCidadesCodigo", "Field", &mut problems) },
            cdsCidadesNome: Field { id: handles::resolve(ui, root, "cdsCidadesNome", "Field", &mut problems) },
            cdsCidadesUf: Field { id: handles::resolve(ui, root, "cdsCidadesUf", "Field", &mut problems) },
            cmbCidade: ComboBox { id: handles::resolve(ui, root, "cmbCidade", "ComboBox", &mut problems) },
            lblEscolha: Label { id: handles::resolve(ui, root, "lblEscolha", "Label", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmComboBoxDataset não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmComboBoxDatasetComponents {
            form: instance.form,
            cdsCidades: instance.cdsCidades,
            cdsCidadesCodigo: instance.cdsCidadesCodigo,
            cdsCidadesNome: instance.cdsCidadesNome,
            cdsCidadesUf: instance.cdsCidadesUf,
            cmbCidade: instance.cmbCidade,
            lblEscolha: instance.lblEscolha,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmComboBoxDataset aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmComboBoxDataset chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmComboBoxDatasetComponents> {
        ui.form_components(ui.find_path("frmComboBoxDataset")?)
    }

    /// Cria o frmComboBoxDataset (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmComboBoxDataset")
    }

    /// Cria mais um frmComboBoxDataset dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmComboBoxDataset`, `frmComboBoxDataset2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmComboBoxDatasetComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmComboBoxDataset")?;
        let name = ui.free_name_in(parent, "frmComboBoxDataset");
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

    /// Os componentes de uma instância do frmComboBoxDataset (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmComboBoxDatasetComponents> {
        ui.form_components(root)
    }

    /// O frmComboBoxDataset aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmComboBoxDataset, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmComboBoxDataset> {
        ui.form_instance(ui.find_path("frmComboBoxDataset")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmComboBoxDataset> {
        let form = ui.find_path("frmComboBoxDataset")?;
        ui.form_instance_mut(form)
    }

    /// O ClientDataSet deste form com o nome (`None` se não há um ClientDataSet com ele).
    pub fn find_client_data_set(&self, name: &str) -> Option<ClientDataSet> {
        match name {
            "cdsCidades" => Some(self.cdsCidades),
            _ => None,
        }
    }

    /// O ClientDataSet que disparou o evento (`None` se o `sender` não é um ClientDataSet deste form).
    pub fn sender_as_client_data_set(&self, ui: &Ui, sender: ComponentId) -> Option<ClientDataSet> {
        self.find_client_data_set(ui.name(sender)?)
    }

    /// O ComboBox deste form com o nome (`None` se não há um ComboBox com ele).
    pub fn find_combo_box(&self, name: &str) -> Option<ComboBox> {
        match name {
            "cmbCidade" => Some(self.cmbCidade),
            _ => None,
        }
    }

    /// O ComboBox que disparou o evento (`None` se o `sender` não é um ComboBox deste form).
    pub fn sender_as_combo_box(&self, ui: &Ui, sender: ComponentId) -> Option<ComboBox> {
        self.find_combo_box(ui.name(sender)?)
    }

    /// O Field deste form com o nome (`None` se não há um Field com ele).
    pub fn find_field(&self, name: &str) -> Option<Field> {
        match name {
            "cdsCidadesCodigo" => Some(self.cdsCidadesCodigo),
            "cdsCidadesNome" => Some(self.cdsCidadesNome),
            "cdsCidadesUf" => Some(self.cdsCidadesUf),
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
            "lblEscolha" => Some(self.lblEscolha),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }
}
