
/// O form frmOpenDialogImage: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmOpenDialogImage {
    pub form: Form,
    pub dlgFoto: OpenDialog,
    pub btnEscolher: Button,
    pub lblArquivo: Label,
    pub imgFoto: Image,
    pub data: super::open_dialog_image::Data,
}

/// Os componentes do frmOpenDialogImage sem o estado, para o código fora dos handlers
/// (`FrmOpenDialogImage::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmOpenDialogImageComponents {
    pub form: Form,
    pub dlgFoto: OpenDialog,
    pub btnEscolher: Button,
    pub lblArquivo: Label,
    pub imgFoto: Image,
}

impl std::ops::Deref for FrmOpenDialogImage {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmOpenDialogImage {
    /// Monta a instância de um frmOpenDialogImage recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            dlgFoto: OpenDialog { id: handles::resolve(ui, root, "dlgFoto", "OpenDialog", &mut problems) },
            btnEscolher: Button { id: handles::resolve(ui, root, "btnEscolher", "Button", &mut problems) },
            lblArquivo: Label { id: handles::resolve(ui, root, "lblArquivo", "Label", &mut problems) },
            imgFoto: Image { id: handles::resolve(ui, root, "imgFoto", "Image", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmOpenDialogImage não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmOpenDialogImageComponents {
            form: instance.form,
            dlgFoto: instance.dlgFoto,
            btnEscolher: instance.btnEscolher,
            lblArquivo: instance.lblArquivo,
            imgFoto: instance.imgFoto,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmOpenDialogImage aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmOpenDialogImage chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmOpenDialogImageComponents> {
        ui.form_components(ui.find_path("frmOpenDialogImage")?)
    }

    /// Cria o frmOpenDialogImage (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmOpenDialogImage")
    }

    /// Cria mais um frmOpenDialogImage dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmOpenDialogImage`, `frmOpenDialogImage2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmOpenDialogImageComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmOpenDialogImage")?;
        let name = ui.free_name_in(parent, "frmOpenDialogImage");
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

    /// Os componentes de uma instância do frmOpenDialogImage (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmOpenDialogImageComponents> {
        ui.form_components(root)
    }

    /// O frmOpenDialogImage aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmOpenDialogImage, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmOpenDialogImage> {
        ui.form_instance(ui.find_path("frmOpenDialogImage")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmOpenDialogImage> {
        let form = ui.find_path("frmOpenDialogImage")?;
        ui.form_instance_mut(form)
    }

    /// O Button deste form com o nome (`None` se não há um Button com ele).
    pub fn find_button(&self, name: &str) -> Option<Button> {
        match name {
            "btnEscolher" => Some(self.btnEscolher),
            _ => None,
        }
    }

    /// O Button que disparou o evento (`None` se o `sender` não é um Button deste form).
    pub fn sender_as_button(&self, ui: &Ui, sender: ComponentId) -> Option<Button> {
        self.find_button(ui.name(sender)?)
    }

    /// O Image deste form com o nome (`None` se não há um Image com ele).
    pub fn find_image(&self, name: &str) -> Option<Image> {
        match name {
            "imgFoto" => Some(self.imgFoto),
            _ => None,
        }
    }

    /// O Image que disparou o evento (`None` se o `sender` não é um Image deste form).
    pub fn sender_as_image(&self, ui: &Ui, sender: ComponentId) -> Option<Image> {
        self.find_image(ui.name(sender)?)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblArquivo" => Some(self.lblArquivo),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }

    /// O OpenDialog deste form com o nome (`None` se não há um OpenDialog com ele).
    pub fn find_open_dialog(&self, name: &str) -> Option<OpenDialog> {
        match name {
            "dlgFoto" => Some(self.dlgFoto),
            _ => None,
        }
    }

    /// O OpenDialog que disparou o evento (`None` se o `sender` não é um OpenDialog deste form).
    pub fn sender_as_open_dialog(&self, ui: &Ui, sender: ComponentId) -> Option<OpenDialog> {
        self.find_open_dialog(ui.name(sender)?)
    }
}
