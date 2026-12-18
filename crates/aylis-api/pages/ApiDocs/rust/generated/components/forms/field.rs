
/// O form fraField: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FraField {
    pub form: Form,
    pub layName: Layout,
    pub lblName: Label,
    pub lblKind: Label,
    pub layValue: Layout,
    pub lblNote: Label,
    pub cbxValue: ComboBox,
    pub btnFile: Button,
    pub edtValue: Edit,
    pub data: super::field::Data,
}

/// Os componentes do fraField sem o estado, para o código fora dos handlers
/// (`FraField::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FraFieldComponents {
    pub form: Form,
    pub layName: Layout,
    pub lblName: Label,
    pub lblKind: Label,
    pub layValue: Layout,
    pub lblNote: Label,
    pub cbxValue: ComboBox,
    pub btnFile: Button,
    pub edtValue: Edit,
}

impl std::ops::Deref for FraField {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FraField {
    /// Monta a instância de um fraField recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            layName: Layout { id: handles::resolve(ui, root, "layName", "Layout", &mut problems) },
            lblName: Label { id: handles::resolve(ui, root, "lblName", "Label", &mut problems) },
            lblKind: Label { id: handles::resolve(ui, root, "lblKind", "Label", &mut problems) },
            layValue: Layout { id: handles::resolve(ui, root, "layValue", "Layout", &mut problems) },
            lblNote: Label { id: handles::resolve(ui, root, "lblNote", "Label", &mut problems) },
            cbxValue: ComboBox { id: handles::resolve(ui, root, "cbxValue", "ComboBox", &mut problems) },
            btnFile: Button { id: handles::resolve(ui, root, "btnFile", "Button", &mut problems) },
            edtValue: Edit { id: handles::resolve(ui, root, "edtValue", "Edit", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form fraField não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FraFieldComponents {
            form: instance.form,
            layName: instance.layName,
            lblName: instance.lblName,
            lblKind: instance.lblKind,
            layValue: instance.layValue,
            lblNote: instance.lblNote,
            cbxValue: instance.cbxValue,
            btnFile: instance.btnFile,
            edtValue: instance.edtValue,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do fraField aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio fraField chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FraFieldComponents> {
        ui.form_components(ui.find_path("fraField")?)
    }

    /// Cria o fraField (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("fraField")
    }

    /// Cria mais um fraField dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`fraField`, `fraField2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FraFieldComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("fraField")?;
        let name = ui.free_name_in(parent, "fraField");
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

    /// Os componentes de uma instância do fraField (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FraFieldComponents> {
        ui.form_components(root)
    }

    /// O fraField aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio fraField, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FraField> {
        ui.form_instance(ui.find_path("fraField")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FraField> {
        let form = ui.find_path("fraField")?;
        ui.form_instance_mut(form)
    }

    /// O Button deste form com o nome (`None` se não há um Button com ele).
    pub fn find_button(&self, name: &str) -> Option<Button> {
        match name {
            "btnFile" => Some(self.btnFile),
            _ => None,
        }
    }

    /// O Button que disparou o evento (`None` se o `sender` não é um Button deste form).
    pub fn sender_as_button(&self, ui: &Ui, sender: ComponentId) -> Option<Button> {
        self.find_button(ui.name(sender)?)
    }

    /// O ComboBox deste form com o nome (`None` se não há um ComboBox com ele).
    pub fn find_combo_box(&self, name: &str) -> Option<ComboBox> {
        match name {
            "cbxValue" => Some(self.cbxValue),
            _ => None,
        }
    }

    /// O ComboBox que disparou o evento (`None` se o `sender` não é um ComboBox deste form).
    pub fn sender_as_combo_box(&self, ui: &Ui, sender: ComponentId) -> Option<ComboBox> {
        self.find_combo_box(ui.name(sender)?)
    }

    /// O Edit deste form com o nome (`None` se não há um Edit com ele).
    pub fn find_edit(&self, name: &str) -> Option<Edit> {
        match name {
            "edtValue" => Some(self.edtValue),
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
            "lblName" => Some(self.lblName),
            "lblKind" => Some(self.lblKind),
            "lblNote" => Some(self.lblNote),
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
            "layName" => Some(self.layName),
            "layValue" => Some(self.layValue),
            _ => None,
        }
    }

    /// O Layout que disparou o evento (`None` se o `sender` não é um Layout deste form).
    pub fn sender_as_layout(&self, ui: &Ui, sender: ComponentId) -> Option<Layout> {
        self.find_layout(ui.name(sender)?)
    }
}
