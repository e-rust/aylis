
/// O form frmSwitchNotifications: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmSwitchNotifications {
    pub form: Form,
    pub swNotificar: Switch,
    pub gbCanais: GroupBox,
    pub chkEmail: CheckBox,
    pub chkCelular: CheckBox,
    pub data: super::switch_notifications::Data,
}

/// Os componentes do frmSwitchNotifications sem o estado, para o código fora dos handlers
/// (`FrmSwitchNotifications::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmSwitchNotificationsComponents {
    pub form: Form,
    pub swNotificar: Switch,
    pub gbCanais: GroupBox,
    pub chkEmail: CheckBox,
    pub chkCelular: CheckBox,
}

impl std::ops::Deref for FrmSwitchNotifications {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmSwitchNotifications {
    /// Monta a instância de um frmSwitchNotifications recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            swNotificar: Switch { id: handles::resolve(ui, root, "swNotificar", "Switch", &mut problems) },
            gbCanais: GroupBox { id: handles::resolve(ui, root, "gbCanais", "GroupBox", &mut problems) },
            chkEmail: CheckBox { id: handles::resolve(ui, root, "chkEmail", "CheckBox", &mut problems) },
            chkCelular: CheckBox { id: handles::resolve(ui, root, "chkCelular", "CheckBox", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmSwitchNotifications não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmSwitchNotificationsComponents {
            form: instance.form,
            swNotificar: instance.swNotificar,
            gbCanais: instance.gbCanais,
            chkEmail: instance.chkEmail,
            chkCelular: instance.chkCelular,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmSwitchNotifications aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmSwitchNotifications chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmSwitchNotificationsComponents> {
        ui.form_components(ui.find_path("frmSwitchNotifications")?)
    }

    /// Cria o frmSwitchNotifications (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmSwitchNotifications")
    }

    /// Cria mais um frmSwitchNotifications dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmSwitchNotifications`, `frmSwitchNotifications2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmSwitchNotificationsComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmSwitchNotifications")?;
        let name = ui.free_name_in(parent, "frmSwitchNotifications");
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

    /// Os componentes de uma instância do frmSwitchNotifications (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmSwitchNotificationsComponents> {
        ui.form_components(root)
    }

    /// O frmSwitchNotifications aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmSwitchNotifications, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmSwitchNotifications> {
        ui.form_instance(ui.find_path("frmSwitchNotifications")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmSwitchNotifications> {
        let form = ui.find_path("frmSwitchNotifications")?;
        ui.form_instance_mut(form)
    }

    /// O CheckBox deste form com o nome (`None` se não há um CheckBox com ele).
    pub fn find_check_box(&self, name: &str) -> Option<CheckBox> {
        match name {
            "chkEmail" => Some(self.chkEmail),
            "chkCelular" => Some(self.chkCelular),
            _ => None,
        }
    }

    /// O CheckBox que disparou o evento (`None` se o `sender` não é um CheckBox deste form).
    pub fn sender_as_check_box(&self, ui: &Ui, sender: ComponentId) -> Option<CheckBox> {
        self.find_check_box(ui.name(sender)?)
    }

    /// O GroupBox deste form com o nome (`None` se não há um GroupBox com ele).
    pub fn find_group_box(&self, name: &str) -> Option<GroupBox> {
        match name {
            "gbCanais" => Some(self.gbCanais),
            _ => None,
        }
    }

    /// O GroupBox que disparou o evento (`None` se o `sender` não é um GroupBox deste form).
    pub fn sender_as_group_box(&self, ui: &Ui, sender: ComponentId) -> Option<GroupBox> {
        self.find_group_box(ui.name(sender)?)
    }

    /// O Switch deste form com o nome (`None` se não há um Switch com ele).
    pub fn find_switch(&self, name: &str) -> Option<Switch> {
        match name {
            "swNotificar" => Some(self.swNotificar),
            _ => None,
        }
    }

    /// O Switch que disparou o evento (`None` se o `sender` não é um Switch deste form).
    pub fn sender_as_switch(&self, ui: &Ui, sender: ComponentId) -> Option<Switch> {
        self.find_switch(ui.name(sender)?)
    }
}
