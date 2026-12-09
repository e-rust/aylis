
/// O form frmColorPickerTag: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmColorPickerTag {
    pub form: Form,
    pub pnlEtiqueta: Panel,
    pub lblEtiqueta: Label,
    pub cpCor: ColorPicker,
    pub data: super::color_picker_tag::Data,
}

/// Os componentes do frmColorPickerTag sem o estado, para o código fora dos handlers
/// (`FrmColorPickerTag::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmColorPickerTagComponents {
    pub form: Form,
    pub pnlEtiqueta: Panel,
    pub lblEtiqueta: Label,
    pub cpCor: ColorPicker,
}

impl std::ops::Deref for FrmColorPickerTag {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmColorPickerTag {
    /// Monta a instância de um frmColorPickerTag recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            pnlEtiqueta: Panel { id: handles::resolve(ui, root, "pnlEtiqueta", "Panel", &mut problems) },
            lblEtiqueta: Label { id: handles::resolve(ui, root, "lblEtiqueta", "Label", &mut problems) },
            cpCor: ColorPicker { id: handles::resolve(ui, root, "cpCor", "ColorPicker", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmColorPickerTag não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmColorPickerTagComponents {
            form: instance.form,
            pnlEtiqueta: instance.pnlEtiqueta,
            lblEtiqueta: instance.lblEtiqueta,
            cpCor: instance.cpCor,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmColorPickerTag aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmColorPickerTag chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmColorPickerTagComponents> {
        ui.form_components(ui.find_path("frmColorPickerTag")?)
    }

    /// Cria o frmColorPickerTag (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmColorPickerTag")
    }

    /// Cria mais um frmColorPickerTag dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmColorPickerTag`, `frmColorPickerTag2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmColorPickerTagComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmColorPickerTag")?;
        let name = ui.free_name_in(parent, "frmColorPickerTag");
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

    /// Os componentes de uma instância do frmColorPickerTag (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmColorPickerTagComponents> {
        ui.form_components(root)
    }

    /// O frmColorPickerTag aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmColorPickerTag, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmColorPickerTag> {
        ui.form_instance(ui.find_path("frmColorPickerTag")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmColorPickerTag> {
        let form = ui.find_path("frmColorPickerTag")?;
        ui.form_instance_mut(form)
    }

    /// O ColorPicker deste form com o nome (`None` se não há um ColorPicker com ele).
    pub fn find_color_picker(&self, name: &str) -> Option<ColorPicker> {
        match name {
            "cpCor" => Some(self.cpCor),
            _ => None,
        }
    }

    /// O ColorPicker que disparou o evento (`None` se o `sender` não é um ColorPicker deste form).
    pub fn sender_as_color_picker(&self, ui: &Ui, sender: ComponentId) -> Option<ColorPicker> {
        self.find_color_picker(ui.name(sender)?)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblEtiqueta" => Some(self.lblEtiqueta),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }

    /// O Panel deste form com o nome (`None` se não há um Panel com ele).
    pub fn find_panel(&self, name: &str) -> Option<Panel> {
        match name {
            "pnlEtiqueta" => Some(self.pnlEtiqueta),
            _ => None,
        }
    }

    /// O Panel que disparou o evento (`None` se o `sender` não é um Panel deste form).
    pub fn sender_as_panel(&self, ui: &Ui, sender: ComponentId) -> Option<Panel> {
        self.find_panel(ui.name(sender)?)
    }
}
