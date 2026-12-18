
/// O form fraReply: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FraReply {
    pub form: Form,
    pub layLine: Layout,
    pub lblStatus: Label,
    pub lblText: Label,
    pub memExample: Memo,
    pub data: super::reply::Data,
}

/// Os componentes do fraReply sem o estado, para o código fora dos handlers
/// (`FraReply::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FraReplyComponents {
    pub form: Form,
    pub layLine: Layout,
    pub lblStatus: Label,
    pub lblText: Label,
    pub memExample: Memo,
}

impl std::ops::Deref for FraReply {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FraReply {
    /// Monta a instância de um fraReply recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            layLine: Layout { id: handles::resolve(ui, root, "layLine", "Layout", &mut problems) },
            lblStatus: Label { id: handles::resolve(ui, root, "lblStatus", "Label", &mut problems) },
            lblText: Label { id: handles::resolve(ui, root, "lblText", "Label", &mut problems) },
            memExample: Memo { id: handles::resolve(ui, root, "memExample", "Memo", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form fraReply não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FraReplyComponents {
            form: instance.form,
            layLine: instance.layLine,
            lblStatus: instance.lblStatus,
            lblText: instance.lblText,
            memExample: instance.memExample,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do fraReply aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio fraReply chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FraReplyComponents> {
        ui.form_components(ui.find_path("fraReply")?)
    }

    /// Cria o fraReply (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("fraReply")
    }

    /// Cria mais um fraReply dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`fraReply`, `fraReply2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FraReplyComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("fraReply")?;
        let name = ui.free_name_in(parent, "fraReply");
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

    /// Os componentes de uma instância do fraReply (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FraReplyComponents> {
        ui.form_components(root)
    }

    /// O fraReply aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio fraReply, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FraReply> {
        ui.form_instance(ui.find_path("fraReply")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FraReply> {
        let form = ui.find_path("fraReply")?;
        ui.form_instance_mut(form)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblStatus" => Some(self.lblStatus),
            "lblText" => Some(self.lblText),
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
            "layLine" => Some(self.layLine),
            _ => None,
        }
    }

    /// O Layout que disparou o evento (`None` se o `sender` não é um Layout deste form).
    pub fn sender_as_layout(&self, ui: &Ui, sender: ComponentId) -> Option<Layout> {
        self.find_layout(ui.name(sender)?)
    }

    /// O Memo deste form com o nome (`None` se não há um Memo com ele).
    pub fn find_memo(&self, name: &str) -> Option<Memo> {
        match name {
            "memExample" => Some(self.memExample),
            _ => None,
        }
    }

    /// O Memo que disparou o evento (`None` se o `sender` não é um Memo deste form).
    pub fn sender_as_memo(&self, ui: &Ui, sender: ComponentId) -> Option<Memo> {
        self.find_memo(ui.name(sender)?)
    }
}
