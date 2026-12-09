
/// O form frmRadioButtonPayment: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmRadioButtonPayment {
    pub form: Form,
    pub rbPix: RadioButton,
    pub rbCartao: RadioButton,
    pub pnlCartao: Panel,
    pub edtNumeroCartao: Edit,
    pub data: super::radio_button_payment::Data,
}

/// Os componentes do frmRadioButtonPayment sem o estado, para o código fora dos handlers
/// (`FrmRadioButtonPayment::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmRadioButtonPaymentComponents {
    pub form: Form,
    pub rbPix: RadioButton,
    pub rbCartao: RadioButton,
    pub pnlCartao: Panel,
    pub edtNumeroCartao: Edit,
}

impl std::ops::Deref for FrmRadioButtonPayment {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmRadioButtonPayment {
    /// Monta a instância de um frmRadioButtonPayment recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            rbPix: RadioButton { id: handles::resolve(ui, root, "rbPix", "RadioButton", &mut problems) },
            rbCartao: RadioButton { id: handles::resolve(ui, root, "rbCartao", "RadioButton", &mut problems) },
            pnlCartao: Panel { id: handles::resolve(ui, root, "pnlCartao", "Panel", &mut problems) },
            edtNumeroCartao: Edit { id: handles::resolve(ui, root, "edtNumeroCartao", "Edit", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmRadioButtonPayment não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmRadioButtonPaymentComponents {
            form: instance.form,
            rbPix: instance.rbPix,
            rbCartao: instance.rbCartao,
            pnlCartao: instance.pnlCartao,
            edtNumeroCartao: instance.edtNumeroCartao,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmRadioButtonPayment aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmRadioButtonPayment chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmRadioButtonPaymentComponents> {
        ui.form_components(ui.find_path("frmRadioButtonPayment")?)
    }

    /// Cria o frmRadioButtonPayment (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmRadioButtonPayment")
    }

    /// Cria mais um frmRadioButtonPayment dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmRadioButtonPayment`, `frmRadioButtonPayment2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmRadioButtonPaymentComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmRadioButtonPayment")?;
        let name = ui.free_name_in(parent, "frmRadioButtonPayment");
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

    /// Os componentes de uma instância do frmRadioButtonPayment (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmRadioButtonPaymentComponents> {
        ui.form_components(root)
    }

    /// O frmRadioButtonPayment aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmRadioButtonPayment, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmRadioButtonPayment> {
        ui.form_instance(ui.find_path("frmRadioButtonPayment")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmRadioButtonPayment> {
        let form = ui.find_path("frmRadioButtonPayment")?;
        ui.form_instance_mut(form)
    }

    /// O Edit deste form com o nome (`None` se não há um Edit com ele).
    pub fn find_edit(&self, name: &str) -> Option<Edit> {
        match name {
            "edtNumeroCartao" => Some(self.edtNumeroCartao),
            _ => None,
        }
    }

    /// O Edit que disparou o evento (`None` se o `sender` não é um Edit deste form).
    pub fn sender_as_edit(&self, ui: &Ui, sender: ComponentId) -> Option<Edit> {
        self.find_edit(ui.name(sender)?)
    }

    /// O Panel deste form com o nome (`None` se não há um Panel com ele).
    pub fn find_panel(&self, name: &str) -> Option<Panel> {
        match name {
            "pnlCartao" => Some(self.pnlCartao),
            _ => None,
        }
    }

    /// O Panel que disparou o evento (`None` se o `sender` não é um Panel deste form).
    pub fn sender_as_panel(&self, ui: &Ui, sender: ComponentId) -> Option<Panel> {
        self.find_panel(ui.name(sender)?)
    }

    /// O RadioButton deste form com o nome (`None` se não há um RadioButton com ele).
    pub fn find_radio_button(&self, name: &str) -> Option<RadioButton> {
        match name {
            "rbPix" => Some(self.rbPix),
            "rbCartao" => Some(self.rbCartao),
            _ => None,
        }
    }

    /// O RadioButton que disparou o evento (`None` se o `sender` não é um RadioButton deste form).
    pub fn sender_as_radio_button(&self, ui: &Ui, sender: ComponentId) -> Option<RadioButton> {
        self.find_radio_button(ui.name(sender)?)
    }
}
