
/// O form frmComboBoxFreeText: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmComboBoxFreeText {
    pub form: Form,
    pub cmbCategoria: ComboBox,
    pub lblCategoria: Label,
    pub data: super::combo_box_free_text::Data,
}

/// Os componentes do frmComboBoxFreeText sem o estado, para o código fora dos handlers
/// (`FrmComboBoxFreeText::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmComboBoxFreeTextComponents {
    pub form: Form,
    pub cmbCategoria: ComboBox,
    pub lblCategoria: Label,
}

impl std::ops::Deref for FrmComboBoxFreeText {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmComboBoxFreeText {
    /// Monta a instância de um frmComboBoxFreeText recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            cmbCategoria: ComboBox { id: handles::resolve(ui, root, "cmbCategoria", "ComboBox", &mut problems) },
            lblCategoria: Label { id: handles::resolve(ui, root, "lblCategoria", "Label", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmComboBoxFreeText não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmComboBoxFreeTextComponents {
            form: instance.form,
            cmbCategoria: instance.cmbCategoria,
            lblCategoria: instance.lblCategoria,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmComboBoxFreeText aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmComboBoxFreeText chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmComboBoxFreeTextComponents> {
        ui.form_components(ui.find_path("frmComboBoxFreeText")?)
    }

    /// Cria o frmComboBoxFreeText (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmComboBoxFreeText")
    }

    /// Cria mais um frmComboBoxFreeText dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmComboBoxFreeText`, `frmComboBoxFreeText2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmComboBoxFreeTextComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmComboBoxFreeText")?;
        let name = ui.free_name_in(parent, "frmComboBoxFreeText");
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

    /// Os componentes de uma instância do frmComboBoxFreeText (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmComboBoxFreeTextComponents> {
        ui.form_components(root)
    }

    /// O frmComboBoxFreeText aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmComboBoxFreeText, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmComboBoxFreeText> {
        ui.form_instance(ui.find_path("frmComboBoxFreeText")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmComboBoxFreeText> {
        let form = ui.find_path("frmComboBoxFreeText")?;
        ui.form_instance_mut(form)
    }

    /// O ComboBox deste form com o nome (`None` se não há um ComboBox com ele).
    pub fn find_combo_box(&self, name: &str) -> Option<ComboBox> {
        match name {
            "cmbCategoria" => Some(self.cmbCategoria),
            _ => None,
        }
    }

    /// O ComboBox que disparou o evento (`None` se o `sender` não é um ComboBox deste form).
    pub fn sender_as_combo_box(&self, ui: &Ui, sender: ComponentId) -> Option<ComboBox> {
        self.find_combo_box(ui.name(sender)?)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblCategoria" => Some(self.lblCategoria),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }
}
