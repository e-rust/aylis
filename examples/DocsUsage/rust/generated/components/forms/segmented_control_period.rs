
/// O form frmSegmentedControlPeriod: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmSegmentedControlPeriod {
    pub form: Form,
    pub sgPeriodo: SegmentedControl,
    pub lblResumo: Label,
    pub data: super::segmented_control_period::Data,
}

/// Os componentes do frmSegmentedControlPeriod sem o estado, para o código fora dos handlers
/// (`FrmSegmentedControlPeriod::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmSegmentedControlPeriodComponents {
    pub form: Form,
    pub sgPeriodo: SegmentedControl,
    pub lblResumo: Label,
}

impl std::ops::Deref for FrmSegmentedControlPeriod {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmSegmentedControlPeriod {
    /// Monta a instância de um frmSegmentedControlPeriod recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            sgPeriodo: SegmentedControl { id: handles::resolve(ui, root, "sgPeriodo", "SegmentedControl", &mut problems) },
            lblResumo: Label { id: handles::resolve(ui, root, "lblResumo", "Label", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmSegmentedControlPeriod não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmSegmentedControlPeriodComponents {
            form: instance.form,
            sgPeriodo: instance.sgPeriodo,
            lblResumo: instance.lblResumo,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmSegmentedControlPeriod aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmSegmentedControlPeriod chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmSegmentedControlPeriodComponents> {
        ui.form_components(ui.find_path("frmSegmentedControlPeriod")?)
    }

    /// Cria o frmSegmentedControlPeriod (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmSegmentedControlPeriod")
    }

    /// Cria mais um frmSegmentedControlPeriod dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmSegmentedControlPeriod`, `frmSegmentedControlPeriod2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmSegmentedControlPeriodComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmSegmentedControlPeriod")?;
        let name = ui.free_name_in(parent, "frmSegmentedControlPeriod");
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

    /// Os componentes de uma instância do frmSegmentedControlPeriod (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmSegmentedControlPeriodComponents> {
        ui.form_components(root)
    }

    /// O frmSegmentedControlPeriod aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmSegmentedControlPeriod, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmSegmentedControlPeriod> {
        ui.form_instance(ui.find_path("frmSegmentedControlPeriod")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmSegmentedControlPeriod> {
        let form = ui.find_path("frmSegmentedControlPeriod")?;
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

    /// O SegmentedControl deste form com o nome (`None` se não há um SegmentedControl com ele).
    pub fn find_segmented_control(&self, name: &str) -> Option<SegmentedControl> {
        match name {
            "sgPeriodo" => Some(self.sgPeriodo),
            _ => None,
        }
    }

    /// O SegmentedControl que disparou o evento (`None` se o `sender` não é um SegmentedControl deste form).
    pub fn sender_as_segmented_control(&self, ui: &Ui, sender: ComponentId) -> Option<SegmentedControl> {
        self.find_segmented_control(ui.name(sender)?)
    }
}
