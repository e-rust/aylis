
/// O form frmLocalStorageRemember: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmLocalStorageRemember {
    pub form: Form,
    pub lsPreferencias: LocalStorage,
    pub edtUsuario: Edit,
    pub chkLembrar: CheckBox,
    pub btnEntrar: Button,
    pub data: super::local_storage_remember::Data,
}

/// Os componentes do frmLocalStorageRemember sem o estado, para o código fora dos handlers
/// (`FrmLocalStorageRemember::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmLocalStorageRememberComponents {
    pub form: Form,
    pub lsPreferencias: LocalStorage,
    pub edtUsuario: Edit,
    pub chkLembrar: CheckBox,
    pub btnEntrar: Button,
}

impl std::ops::Deref for FrmLocalStorageRemember {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmLocalStorageRemember {
    /// Monta a instância de um frmLocalStorageRemember recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            lsPreferencias: LocalStorage { id: handles::resolve(ui, root, "lsPreferencias", "LocalStorage", &mut problems) },
            edtUsuario: Edit { id: handles::resolve(ui, root, "edtUsuario", "Edit", &mut problems) },
            chkLembrar: CheckBox { id: handles::resolve(ui, root, "chkLembrar", "CheckBox", &mut problems) },
            btnEntrar: Button { id: handles::resolve(ui, root, "btnEntrar", "Button", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmLocalStorageRemember não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmLocalStorageRememberComponents {
            form: instance.form,
            lsPreferencias: instance.lsPreferencias,
            edtUsuario: instance.edtUsuario,
            chkLembrar: instance.chkLembrar,
            btnEntrar: instance.btnEntrar,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmLocalStorageRemember aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmLocalStorageRemember chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmLocalStorageRememberComponents> {
        ui.form_components(ui.find_path("frmLocalStorageRemember")?)
    }

    /// Cria o frmLocalStorageRemember (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmLocalStorageRemember")
    }

    /// Cria mais um frmLocalStorageRemember dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmLocalStorageRemember`, `frmLocalStorageRemember2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmLocalStorageRememberComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmLocalStorageRemember")?;
        let name = ui.free_name_in(parent, "frmLocalStorageRemember");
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

    /// Os componentes de uma instância do frmLocalStorageRemember (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmLocalStorageRememberComponents> {
        ui.form_components(root)
    }

    /// O frmLocalStorageRemember aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmLocalStorageRemember, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmLocalStorageRemember> {
        ui.form_instance(ui.find_path("frmLocalStorageRemember")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmLocalStorageRemember> {
        let form = ui.find_path("frmLocalStorageRemember")?;
        ui.form_instance_mut(form)
    }

    /// O Button deste form com o nome (`None` se não há um Button com ele).
    pub fn find_button(&self, name: &str) -> Option<Button> {
        match name {
            "btnEntrar" => Some(self.btnEntrar),
            _ => None,
        }
    }

    /// O Button que disparou o evento (`None` se o `sender` não é um Button deste form).
    pub fn sender_as_button(&self, ui: &Ui, sender: ComponentId) -> Option<Button> {
        self.find_button(ui.name(sender)?)
    }

    /// O CheckBox deste form com o nome (`None` se não há um CheckBox com ele).
    pub fn find_check_box(&self, name: &str) -> Option<CheckBox> {
        match name {
            "chkLembrar" => Some(self.chkLembrar),
            _ => None,
        }
    }

    /// O CheckBox que disparou o evento (`None` se o `sender` não é um CheckBox deste form).
    pub fn sender_as_check_box(&self, ui: &Ui, sender: ComponentId) -> Option<CheckBox> {
        self.find_check_box(ui.name(sender)?)
    }

    /// O Edit deste form com o nome (`None` se não há um Edit com ele).
    pub fn find_edit(&self, name: &str) -> Option<Edit> {
        match name {
            "edtUsuario" => Some(self.edtUsuario),
            _ => None,
        }
    }

    /// O Edit que disparou o evento (`None` se o `sender` não é um Edit deste form).
    pub fn sender_as_edit(&self, ui: &Ui, sender: ComponentId) -> Option<Edit> {
        self.find_edit(ui.name(sender)?)
    }

    /// O LocalStorage deste form com o nome (`None` se não há um LocalStorage com ele).
    pub fn find_local_storage(&self, name: &str) -> Option<LocalStorage> {
        match name {
            "lsPreferencias" => Some(self.lsPreferencias),
            _ => None,
        }
    }

    /// O LocalStorage que disparou o evento (`None` se o `sender` não é um LocalStorage deste form).
    pub fn sender_as_local_storage(&self, ui: &Ui, sender: ComponentId) -> Option<LocalStorage> {
        self.find_local_storage(ui.name(sender)?)
    }
}
