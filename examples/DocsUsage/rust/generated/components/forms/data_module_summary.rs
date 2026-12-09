
/// O form frmDataModuleSummary: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmDataModuleSummary {
    pub form: Form,
    pub lblResumo: Label,
    pub data: super::data_module_summary::Data,
}

/// Os componentes do frmDataModuleSummary sem o estado, para o código fora dos handlers
/// (`FrmDataModuleSummary::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmDataModuleSummaryComponents {
    pub form: Form,
    pub lblResumo: Label,
}

impl std::ops::Deref for FrmDataModuleSummary {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmDataModuleSummary {
    /// Monta a instância de um frmDataModuleSummary recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            lblResumo: Label { id: handles::resolve(ui, root, "lblResumo", "Label", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmDataModuleSummary não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmDataModuleSummaryComponents {
            form: instance.form,
            lblResumo: instance.lblResumo,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmDataModuleSummary aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmDataModuleSummary chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmDataModuleSummaryComponents> {
        ui.form_components(ui.find_path("frmDataModuleSummary")?)
    }

    /// Cria o frmDataModuleSummary (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmDataModuleSummary")
    }

    /// Cria mais um frmDataModuleSummary dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmDataModuleSummary`, `frmDataModuleSummary2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmDataModuleSummaryComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmDataModuleSummary")?;
        let name = ui.free_name_in(parent, "frmDataModuleSummary");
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

    /// Os componentes de uma instância do frmDataModuleSummary (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmDataModuleSummaryComponents> {
        ui.form_components(root)
    }

    /// O frmDataModuleSummary aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmDataModuleSummary, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmDataModuleSummary> {
        ui.form_instance(ui.find_path("frmDataModuleSummary")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmDataModuleSummary> {
        let form = ui.find_path("frmDataModuleSummary")?;
        ui.form_instance_mut(form)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblResumo" => Some(self.lblResumo),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }
}
