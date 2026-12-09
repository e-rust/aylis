
/// O form frmPageControlWizard: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmPageControlWizard {
    pub form: Form,
    pub layBotoes: Layout,
    pub btnProximo: Button,
    pub btnVoltar: Button,
    pub pgPassos: PageControl,
    pub edtNome: Edit,
    pub lblConfirmacao: Label,
    pub data: super::page_control_wizard::Data,
}

/// Os componentes do frmPageControlWizard sem o estado, para o código fora dos handlers
/// (`FrmPageControlWizard::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmPageControlWizardComponents {
    pub form: Form,
    pub layBotoes: Layout,
    pub btnProximo: Button,
    pub btnVoltar: Button,
    pub pgPassos: PageControl,
    pub edtNome: Edit,
    pub lblConfirmacao: Label,
}

impl std::ops::Deref for FrmPageControlWizard {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmPageControlWizard {
    /// Monta a instância de um frmPageControlWizard recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            layBotoes: Layout { id: handles::resolve(ui, root, "layBotoes", "Layout", &mut problems) },
            btnProximo: Button { id: handles::resolve(ui, root, "btnProximo", "Button", &mut problems) },
            btnVoltar: Button { id: handles::resolve(ui, root, "btnVoltar", "Button", &mut problems) },
            pgPassos: PageControl { id: handles::resolve(ui, root, "pgPassos", "PageControl", &mut problems) },
            edtNome: Edit { id: handles::resolve(ui, root, "edtNome", "Edit", &mut problems) },
            lblConfirmacao: Label { id: handles::resolve(ui, root, "lblConfirmacao", "Label", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmPageControlWizard não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmPageControlWizardComponents {
            form: instance.form,
            layBotoes: instance.layBotoes,
            btnProximo: instance.btnProximo,
            btnVoltar: instance.btnVoltar,
            pgPassos: instance.pgPassos,
            edtNome: instance.edtNome,
            lblConfirmacao: instance.lblConfirmacao,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmPageControlWizard aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmPageControlWizard chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmPageControlWizardComponents> {
        ui.form_components(ui.find_path("frmPageControlWizard")?)
    }

    /// Cria o frmPageControlWizard (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmPageControlWizard")
    }

    /// Cria mais um frmPageControlWizard dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmPageControlWizard`, `frmPageControlWizard2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmPageControlWizardComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmPageControlWizard")?;
        let name = ui.free_name_in(parent, "frmPageControlWizard");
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

    /// Os componentes de uma instância do frmPageControlWizard (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmPageControlWizardComponents> {
        ui.form_components(root)
    }

    /// O frmPageControlWizard aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmPageControlWizard, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmPageControlWizard> {
        ui.form_instance(ui.find_path("frmPageControlWizard")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmPageControlWizard> {
        let form = ui.find_path("frmPageControlWizard")?;
        ui.form_instance_mut(form)
    }

    /// O Button deste form com o nome (`None` se não há um Button com ele).
    pub fn find_button(&self, name: &str) -> Option<Button> {
        match name {
            "btnProximo" => Some(self.btnProximo),
            "btnVoltar" => Some(self.btnVoltar),
            _ => None,
        }
    }

    /// O Button que disparou o evento (`None` se o `sender` não é um Button deste form).
    pub fn sender_as_button(&self, ui: &Ui, sender: ComponentId) -> Option<Button> {
        self.find_button(ui.name(sender)?)
    }

    /// O Edit deste form com o nome (`None` se não há um Edit com ele).
    pub fn find_edit(&self, name: &str) -> Option<Edit> {
        match name {
            "edtNome" => Some(self.edtNome),
            _ => None,
        }
    }

    /// O Edit que disparou o evento (`None` se o `sender` não é um Edit deste form).
    pub fn sender_as_edit(&self, ui: &Ui, sender: ComponentId) -> Option<Edit> {
        self.find_edit(ui.name(sender)?)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblConfirmacao" => Some(self.lblConfirmacao),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }

    /// O Layout deste form com o nome (`None` se não há um Layout com ele).
    pub fn find_layout(&self, name: &str) -> Option<Layout> {
        match name {
            "layBotoes" => Some(self.layBotoes),
            _ => None,
        }
    }

    /// O Layout que disparou o evento (`None` se o `sender` não é um Layout deste form).
    pub fn sender_as_layout(&self, ui: &Ui, sender: ComponentId) -> Option<Layout> {
        self.find_layout(ui.name(sender)?)
    }

    /// O PageControl deste form com o nome (`None` se não há um PageControl com ele).
    pub fn find_page_control(&self, name: &str) -> Option<PageControl> {
        match name {
            "pgPassos" => Some(self.pgPassos),
            _ => None,
        }
    }

    /// O PageControl que disparou o evento (`None` se o `sender` não é um PageControl deste form).
    pub fn sender_as_page_control(&self, ui: &Ui, sender: ComponentId) -> Option<PageControl> {
        self.find_page_control(ui.name(sender)?)
    }
}
