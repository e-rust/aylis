
/// O form frmSnackbarUndo: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmSnackbarUndo {
    pub form: Form,
    pub sbDesfazer: Snackbar,
    pub btnArquivar: Button,
    pub lstMensagens: ListBox,
    pub data: super::snackbar_undo::Data,
}

/// Os componentes do frmSnackbarUndo sem o estado, para o código fora dos handlers
/// (`FrmSnackbarUndo::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmSnackbarUndoComponents {
    pub form: Form,
    pub sbDesfazer: Snackbar,
    pub btnArquivar: Button,
    pub lstMensagens: ListBox,
}

impl std::ops::Deref for FrmSnackbarUndo {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmSnackbarUndo {
    /// Monta a instância de um frmSnackbarUndo recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            sbDesfazer: Snackbar { id: handles::resolve(ui, root, "sbDesfazer", "Snackbar", &mut problems) },
            btnArquivar: Button { id: handles::resolve(ui, root, "btnArquivar", "Button", &mut problems) },
            lstMensagens: ListBox { id: handles::resolve(ui, root, "lstMensagens", "ListBox", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmSnackbarUndo não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmSnackbarUndoComponents {
            form: instance.form,
            sbDesfazer: instance.sbDesfazer,
            btnArquivar: instance.btnArquivar,
            lstMensagens: instance.lstMensagens,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmSnackbarUndo aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmSnackbarUndo chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmSnackbarUndoComponents> {
        ui.form_components(ui.find_path("frmSnackbarUndo")?)
    }

    /// Cria o frmSnackbarUndo (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmSnackbarUndo")
    }

    /// Cria mais um frmSnackbarUndo dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmSnackbarUndo`, `frmSnackbarUndo2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmSnackbarUndoComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmSnackbarUndo")?;
        let name = ui.free_name_in(parent, "frmSnackbarUndo");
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

    /// Os componentes de uma instância do frmSnackbarUndo (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmSnackbarUndoComponents> {
        ui.form_components(root)
    }

    /// O frmSnackbarUndo aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmSnackbarUndo, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmSnackbarUndo> {
        ui.form_instance(ui.find_path("frmSnackbarUndo")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmSnackbarUndo> {
        let form = ui.find_path("frmSnackbarUndo")?;
        ui.form_instance_mut(form)
    }

    /// O Button deste form com o nome (`None` se não há um Button com ele).
    pub fn find_button(&self, name: &str) -> Option<Button> {
        match name {
            "btnArquivar" => Some(self.btnArquivar),
            _ => None,
        }
    }

    /// O Button que disparou o evento (`None` se o `sender` não é um Button deste form).
    pub fn sender_as_button(&self, ui: &Ui, sender: ComponentId) -> Option<Button> {
        self.find_button(ui.name(sender)?)
    }

    /// O ListBox deste form com o nome (`None` se não há um ListBox com ele).
    pub fn find_list_box(&self, name: &str) -> Option<ListBox> {
        match name {
            "lstMensagens" => Some(self.lstMensagens),
            _ => None,
        }
    }

    /// O ListBox que disparou o evento (`None` se o `sender` não é um ListBox deste form).
    pub fn sender_as_list_box(&self, ui: &Ui, sender: ComponentId) -> Option<ListBox> {
        self.find_list_box(ui.name(sender)?)
    }

    /// O Snackbar deste form com o nome (`None` se não há um Snackbar com ele).
    pub fn find_snackbar(&self, name: &str) -> Option<Snackbar> {
        match name {
            "sbDesfazer" => Some(self.sbDesfazer),
            _ => None,
        }
    }

    /// O Snackbar que disparou o evento (`None` se o `sender` não é um Snackbar deste form).
    pub fn sender_as_snackbar(&self, ui: &Ui, sender: ComponentId) -> Option<Snackbar> {
        self.find_snackbar(ui.name(sender)?)
    }
}
