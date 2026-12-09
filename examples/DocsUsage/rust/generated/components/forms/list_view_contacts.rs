
/// O form frmListViewContacts: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmListViewContacts {
    pub form: Form,
    pub lblContato: Label,
    pub lvContatos: ListView,
    pub data: super::list_view_contacts::Data,
}

/// Os componentes do frmListViewContacts sem o estado, para o código fora dos handlers
/// (`FrmListViewContacts::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmListViewContactsComponents {
    pub form: Form,
    pub lblContato: Label,
    pub lvContatos: ListView,
}

impl std::ops::Deref for FrmListViewContacts {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmListViewContacts {
    /// Monta a instância de um frmListViewContacts recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            lblContato: Label { id: handles::resolve(ui, root, "lblContato", "Label", &mut problems) },
            lvContatos: ListView { id: handles::resolve(ui, root, "lvContatos", "ListView", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmListViewContacts não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmListViewContactsComponents {
            form: instance.form,
            lblContato: instance.lblContato,
            lvContatos: instance.lvContatos,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmListViewContacts aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmListViewContacts chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmListViewContactsComponents> {
        ui.form_components(ui.find_path("frmListViewContacts")?)
    }

    /// Cria o frmListViewContacts (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmListViewContacts")
    }

    /// Cria mais um frmListViewContacts dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmListViewContacts`, `frmListViewContacts2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmListViewContactsComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmListViewContacts")?;
        let name = ui.free_name_in(parent, "frmListViewContacts");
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

    /// Os componentes de uma instância do frmListViewContacts (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmListViewContactsComponents> {
        ui.form_components(root)
    }

    /// O frmListViewContacts aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmListViewContacts, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmListViewContacts> {
        ui.form_instance(ui.find_path("frmListViewContacts")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmListViewContacts> {
        let form = ui.find_path("frmListViewContacts")?;
        ui.form_instance_mut(form)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblContato" => Some(self.lblContato),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }

    /// O ListView deste form com o nome (`None` se não há um ListView com ele).
    pub fn find_list_view(&self, name: &str) -> Option<ListView> {
        match name {
            "lvContatos" => Some(self.lvContatos),
            _ => None,
        }
    }

    /// O ListView que disparou o evento (`None` se o `sender` não é um ListView deste form).
    pub fn sender_as_list_view(&self, ui: &Ui, sender: ComponentId) -> Option<ListView> {
        self.find_list_view(ui.name(sender)?)
    }
}
