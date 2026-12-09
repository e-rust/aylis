
/// O form frmToastStackSaved: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmToastStackSaved {
    pub form: Form,
    pub tsAvisos: ToastStack,
    pub edtEmpresa: Edit,
    pub btnSalvar: Button,
    pub data: super::toast_stack_saved::Data,
}

/// Os componentes do frmToastStackSaved sem o estado, para o código fora dos handlers
/// (`FrmToastStackSaved::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmToastStackSavedComponents {
    pub form: Form,
    pub tsAvisos: ToastStack,
    pub edtEmpresa: Edit,
    pub btnSalvar: Button,
}

impl std::ops::Deref for FrmToastStackSaved {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmToastStackSaved {
    /// Monta a instância de um frmToastStackSaved recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            tsAvisos: ToastStack { id: handles::resolve(ui, root, "tsAvisos", "ToastStack", &mut problems) },
            edtEmpresa: Edit { id: handles::resolve(ui, root, "edtEmpresa", "Edit", &mut problems) },
            btnSalvar: Button { id: handles::resolve(ui, root, "btnSalvar", "Button", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmToastStackSaved não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmToastStackSavedComponents {
            form: instance.form,
            tsAvisos: instance.tsAvisos,
            edtEmpresa: instance.edtEmpresa,
            btnSalvar: instance.btnSalvar,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmToastStackSaved aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmToastStackSaved chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmToastStackSavedComponents> {
        ui.form_components(ui.find_path("frmToastStackSaved")?)
    }

    /// Cria o frmToastStackSaved (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmToastStackSaved")
    }

    /// Cria mais um frmToastStackSaved dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmToastStackSaved`, `frmToastStackSaved2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmToastStackSavedComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmToastStackSaved")?;
        let name = ui.free_name_in(parent, "frmToastStackSaved");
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

    /// Os componentes de uma instância do frmToastStackSaved (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmToastStackSavedComponents> {
        ui.form_components(root)
    }

    /// O frmToastStackSaved aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmToastStackSaved, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmToastStackSaved> {
        ui.form_instance(ui.find_path("frmToastStackSaved")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmToastStackSaved> {
        let form = ui.find_path("frmToastStackSaved")?;
        ui.form_instance_mut(form)
    }

    /// O Button deste form com o nome (`None` se não há um Button com ele).
    pub fn find_button(&self, name: &str) -> Option<Button> {
        match name {
            "btnSalvar" => Some(self.btnSalvar),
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
            "edtEmpresa" => Some(self.edtEmpresa),
            _ => None,
        }
    }

    /// O Edit que disparou o evento (`None` se o `sender` não é um Edit deste form).
    pub fn sender_as_edit(&self, ui: &Ui, sender: ComponentId) -> Option<Edit> {
        self.find_edit(ui.name(sender)?)
    }

    /// O ToastStack deste form com o nome (`None` se não há um ToastStack com ele).
    pub fn find_toast_stack(&self, name: &str) -> Option<ToastStack> {
        match name {
            "tsAvisos" => Some(self.tsAvisos),
            _ => None,
        }
    }

    /// O ToastStack que disparou o evento (`None` se o `sender` não é um ToastStack deste form).
    pub fn sender_as_toast_stack(&self, ui: &Ui, sender: ComponentId) -> Option<ToastStack> {
        self.find_toast_stack(ui.name(sender)?)
    }
}
