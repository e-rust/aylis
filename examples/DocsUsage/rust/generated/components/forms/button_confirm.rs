
/// O form frmButtonConfirm: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmButtonConfirm {
    pub form: Form,
    pub btnCancelarPedido: Button,
    pub lblSituacao: Label,
    pub data: super::button_confirm::Data,
}

/// Os componentes do frmButtonConfirm sem o estado, para o código fora dos handlers
/// (`FrmButtonConfirm::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmButtonConfirmComponents {
    pub form: Form,
    pub btnCancelarPedido: Button,
    pub lblSituacao: Label,
}

impl std::ops::Deref for FrmButtonConfirm {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmButtonConfirm {
    /// Monta a instância de um frmButtonConfirm recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            btnCancelarPedido: Button { id: handles::resolve(ui, root, "btnCancelarPedido", "Button", &mut problems) },
            lblSituacao: Label { id: handles::resolve(ui, root, "lblSituacao", "Label", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmButtonConfirm não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmButtonConfirmComponents {
            form: instance.form,
            btnCancelarPedido: instance.btnCancelarPedido,
            lblSituacao: instance.lblSituacao,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmButtonConfirm aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmButtonConfirm chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmButtonConfirmComponents> {
        ui.form_components(ui.find_path("frmButtonConfirm")?)
    }

    /// Cria o frmButtonConfirm (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmButtonConfirm")
    }

    /// Cria mais um frmButtonConfirm dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmButtonConfirm`, `frmButtonConfirm2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmButtonConfirmComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmButtonConfirm")?;
        let name = ui.free_name_in(parent, "frmButtonConfirm");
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

    /// Os componentes de uma instância do frmButtonConfirm (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmButtonConfirmComponents> {
        ui.form_components(root)
    }

    /// O frmButtonConfirm aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmButtonConfirm, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmButtonConfirm> {
        ui.form_instance(ui.find_path("frmButtonConfirm")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmButtonConfirm> {
        let form = ui.find_path("frmButtonConfirm")?;
        ui.form_instance_mut(form)
    }

    /// O Button deste form com o nome (`None` se não há um Button com ele).
    pub fn find_button(&self, name: &str) -> Option<Button> {
        match name {
            "btnCancelarPedido" => Some(self.btnCancelarPedido),
            _ => None,
        }
    }

    /// O Button que disparou o evento (`None` se o `sender` não é um Button deste form).
    pub fn sender_as_button(&self, ui: &Ui, sender: ComponentId) -> Option<Button> {
        self.find_button(ui.name(sender)?)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblSituacao" => Some(self.lblSituacao),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }
}
