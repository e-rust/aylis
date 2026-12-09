
/// O form frmRadioGroupShipping: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmRadioGroupShipping {
    pub form: Form,
    pub rgFrete: RadioGroup,
    pub lblTotal: Label,
    pub data: super::radio_group_shipping::Data,
}

/// Os componentes do frmRadioGroupShipping sem o estado, para o código fora dos handlers
/// (`FrmRadioGroupShipping::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmRadioGroupShippingComponents {
    pub form: Form,
    pub rgFrete: RadioGroup,
    pub lblTotal: Label,
}

impl std::ops::Deref for FrmRadioGroupShipping {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmRadioGroupShipping {
    /// Monta a instância de um frmRadioGroupShipping recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            rgFrete: RadioGroup { id: handles::resolve(ui, root, "rgFrete", "RadioGroup", &mut problems) },
            lblTotal: Label { id: handles::resolve(ui, root, "lblTotal", "Label", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmRadioGroupShipping não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmRadioGroupShippingComponents {
            form: instance.form,
            rgFrete: instance.rgFrete,
            lblTotal: instance.lblTotal,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmRadioGroupShipping aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmRadioGroupShipping chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmRadioGroupShippingComponents> {
        ui.form_components(ui.find_path("frmRadioGroupShipping")?)
    }

    /// Cria o frmRadioGroupShipping (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmRadioGroupShipping")
    }

    /// Cria mais um frmRadioGroupShipping dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmRadioGroupShipping`, `frmRadioGroupShipping2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmRadioGroupShippingComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmRadioGroupShipping")?;
        let name = ui.free_name_in(parent, "frmRadioGroupShipping");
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

    /// Os componentes de uma instância do frmRadioGroupShipping (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmRadioGroupShippingComponents> {
        ui.form_components(root)
    }

    /// O frmRadioGroupShipping aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmRadioGroupShipping, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmRadioGroupShipping> {
        ui.form_instance(ui.find_path("frmRadioGroupShipping")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmRadioGroupShipping> {
        let form = ui.find_path("frmRadioGroupShipping")?;
        ui.form_instance_mut(form)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblTotal" => Some(self.lblTotal),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }

    /// O RadioGroup deste form com o nome (`None` se não há um RadioGroup com ele).
    pub fn find_radio_group(&self, name: &str) -> Option<RadioGroup> {
        match name {
            "rgFrete" => Some(self.rgFrete),
            _ => None,
        }
    }

    /// O RadioGroup que disparou o evento (`None` se o `sender` não é um RadioGroup deste form).
    pub fn sender_as_radio_group(&self, ui: &Ui, sender: ComponentId) -> Option<RadioGroup> {
        self.find_radio_group(ui.name(sender)?)
    }
}
