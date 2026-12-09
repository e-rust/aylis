
/// O form frmTimerProgress: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmTimerProgress {
    pub form: Form,
    pub tmrCopia: Timer,
    pub btnCopiar: Button,
    pub pbCopia: ProgressBar,
    pub lblCopia: Label,
    pub data: super::timer_progress::Data,
}

/// Os componentes do frmTimerProgress sem o estado, para o código fora dos handlers
/// (`FrmTimerProgress::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmTimerProgressComponents {
    pub form: Form,
    pub tmrCopia: Timer,
    pub btnCopiar: Button,
    pub pbCopia: ProgressBar,
    pub lblCopia: Label,
}

impl std::ops::Deref for FrmTimerProgress {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmTimerProgress {
    /// Monta a instância de um frmTimerProgress recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            tmrCopia: Timer { id: handles::resolve(ui, root, "tmrCopia", "Timer", &mut problems) },
            btnCopiar: Button { id: handles::resolve(ui, root, "btnCopiar", "Button", &mut problems) },
            pbCopia: ProgressBar { id: handles::resolve(ui, root, "pbCopia", "ProgressBar", &mut problems) },
            lblCopia: Label { id: handles::resolve(ui, root, "lblCopia", "Label", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmTimerProgress não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmTimerProgressComponents {
            form: instance.form,
            tmrCopia: instance.tmrCopia,
            btnCopiar: instance.btnCopiar,
            pbCopia: instance.pbCopia,
            lblCopia: instance.lblCopia,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmTimerProgress aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmTimerProgress chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmTimerProgressComponents> {
        ui.form_components(ui.find_path("frmTimerProgress")?)
    }

    /// Cria o frmTimerProgress (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmTimerProgress")
    }

    /// Cria mais um frmTimerProgress dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmTimerProgress`, `frmTimerProgress2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmTimerProgressComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmTimerProgress")?;
        let name = ui.free_name_in(parent, "frmTimerProgress");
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

    /// Os componentes de uma instância do frmTimerProgress (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmTimerProgressComponents> {
        ui.form_components(root)
    }

    /// O frmTimerProgress aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmTimerProgress, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmTimerProgress> {
        ui.form_instance(ui.find_path("frmTimerProgress")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmTimerProgress> {
        let form = ui.find_path("frmTimerProgress")?;
        ui.form_instance_mut(form)
    }

    /// O Button deste form com o nome (`None` se não há um Button com ele).
    pub fn find_button(&self, name: &str) -> Option<Button> {
        match name {
            "btnCopiar" => Some(self.btnCopiar),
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
            "lblCopia" => Some(self.lblCopia),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }

    /// O ProgressBar deste form com o nome (`None` se não há um ProgressBar com ele).
    pub fn find_progress_bar(&self, name: &str) -> Option<ProgressBar> {
        match name {
            "pbCopia" => Some(self.pbCopia),
            _ => None,
        }
    }

    /// O ProgressBar que disparou o evento (`None` se o `sender` não é um ProgressBar deste form).
    pub fn sender_as_progress_bar(&self, ui: &Ui, sender: ComponentId) -> Option<ProgressBar> {
        self.find_progress_bar(ui.name(sender)?)
    }

    /// O Timer deste form com o nome (`None` se não há um Timer com ele).
    pub fn find_timer(&self, name: &str) -> Option<Timer> {
        match name {
            "tmrCopia" => Some(self.tmrCopia),
            _ => None,
        }
    }

    /// O Timer que disparou o evento (`None` se o `sender` não é um Timer deste form).
    pub fn sender_as_timer(&self, ui: &Ui, sender: ComponentId) -> Option<Timer> {
        self.find_timer(ui.name(sender)?)
    }
}
