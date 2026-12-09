
/// O form frmTimerAutosave: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmTimerAutosave {
    pub form: Form,
    pub tmrSalvar: Timer,
    pub lblRascunho: Label,
    pub mmoTexto: Memo,
    pub data: super::timer_autosave::Data,
}

/// Os componentes do frmTimerAutosave sem o estado, para o código fora dos handlers
/// (`FrmTimerAutosave::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmTimerAutosaveComponents {
    pub form: Form,
    pub tmrSalvar: Timer,
    pub lblRascunho: Label,
    pub mmoTexto: Memo,
}

impl std::ops::Deref for FrmTimerAutosave {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmTimerAutosave {
    /// Monta a instância de um frmTimerAutosave recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            tmrSalvar: Timer { id: handles::resolve(ui, root, "tmrSalvar", "Timer", &mut problems) },
            lblRascunho: Label { id: handles::resolve(ui, root, "lblRascunho", "Label", &mut problems) },
            mmoTexto: Memo { id: handles::resolve(ui, root, "mmoTexto", "Memo", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmTimerAutosave não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmTimerAutosaveComponents {
            form: instance.form,
            tmrSalvar: instance.tmrSalvar,
            lblRascunho: instance.lblRascunho,
            mmoTexto: instance.mmoTexto,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmTimerAutosave aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmTimerAutosave chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmTimerAutosaveComponents> {
        ui.form_components(ui.find_path("frmTimerAutosave")?)
    }

    /// Cria o frmTimerAutosave (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmTimerAutosave")
    }

    /// Cria mais um frmTimerAutosave dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmTimerAutosave`, `frmTimerAutosave2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmTimerAutosaveComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmTimerAutosave")?;
        let name = ui.free_name_in(parent, "frmTimerAutosave");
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

    /// Os componentes de uma instância do frmTimerAutosave (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmTimerAutosaveComponents> {
        ui.form_components(root)
    }

    /// O frmTimerAutosave aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmTimerAutosave, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmTimerAutosave> {
        ui.form_instance(ui.find_path("frmTimerAutosave")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmTimerAutosave> {
        let form = ui.find_path("frmTimerAutosave")?;
        ui.form_instance_mut(form)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblRascunho" => Some(self.lblRascunho),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }

    /// O Memo deste form com o nome (`None` se não há um Memo com ele).
    pub fn find_memo(&self, name: &str) -> Option<Memo> {
        match name {
            "mmoTexto" => Some(self.mmoTexto),
            _ => None,
        }
    }

    /// O Memo que disparou o evento (`None` se o `sender` não é um Memo deste form).
    pub fn sender_as_memo(&self, ui: &Ui, sender: ComponentId) -> Option<Memo> {
        self.find_memo(ui.name(sender)?)
    }

    /// O Timer deste form com o nome (`None` se não há um Timer com ele).
    pub fn find_timer(&self, name: &str) -> Option<Timer> {
        match name {
            "tmrSalvar" => Some(self.tmrSalvar),
            _ => None,
        }
    }

    /// O Timer que disparou o evento (`None` se o `sender` não é um Timer deste form).
    pub fn sender_as_timer(&self, ui: &Ui, sender: ComponentId) -> Option<Timer> {
        self.find_timer(ui.name(sender)?)
    }
}
