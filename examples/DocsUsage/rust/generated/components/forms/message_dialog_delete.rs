
/// O form frmMessageDialogDelete: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmMessageDialogDelete {
    pub form: Form,
    pub dlgExcluir: MessageDialog,
    pub btnExcluir: Button,
    pub lstClientes: ListBox,
    pub data: super::message_dialog_delete::Data,
}

/// Os componentes do frmMessageDialogDelete sem o estado, para o código fora dos handlers
/// (`FrmMessageDialogDelete::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmMessageDialogDeleteComponents {
    pub form: Form,
    pub dlgExcluir: MessageDialog,
    pub btnExcluir: Button,
    pub lstClientes: ListBox,
}

impl std::ops::Deref for FrmMessageDialogDelete {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmMessageDialogDelete {
    /// Monta a instância de um frmMessageDialogDelete recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            dlgExcluir: MessageDialog { id: handles::resolve(ui, root, "dlgExcluir", "MessageDialog", &mut problems) },
            btnExcluir: Button { id: handles::resolve(ui, root, "btnExcluir", "Button", &mut problems) },
            lstClientes: ListBox { id: handles::resolve(ui, root, "lstClientes", "ListBox", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmMessageDialogDelete não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmMessageDialogDeleteComponents {
            form: instance.form,
            dlgExcluir: instance.dlgExcluir,
            btnExcluir: instance.btnExcluir,
            lstClientes: instance.lstClientes,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmMessageDialogDelete aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmMessageDialogDelete chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmMessageDialogDeleteComponents> {
        ui.form_components(ui.find_path("frmMessageDialogDelete")?)
    }

    /// Cria o frmMessageDialogDelete (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmMessageDialogDelete")
    }

    /// Cria mais um frmMessageDialogDelete dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmMessageDialogDelete`, `frmMessageDialogDelete2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmMessageDialogDeleteComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmMessageDialogDelete")?;
        let name = ui.free_name_in(parent, "frmMessageDialogDelete");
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

    /// Os componentes de uma instância do frmMessageDialogDelete (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmMessageDialogDeleteComponents> {
        ui.form_components(root)
    }

    /// O frmMessageDialogDelete aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmMessageDialogDelete, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmMessageDialogDelete> {
        ui.form_instance(ui.find_path("frmMessageDialogDelete")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmMessageDialogDelete> {
        let form = ui.find_path("frmMessageDialogDelete")?;
        ui.form_instance_mut(form)
    }

    /// O Button deste form com o nome (`None` se não há um Button com ele).
    pub fn find_button(&self, name: &str) -> Option<Button> {
        match name {
            "btnExcluir" => Some(self.btnExcluir),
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
            "lstClientes" => Some(self.lstClientes),
            _ => None,
        }
    }

    /// O ListBox que disparou o evento (`None` se o `sender` não é um ListBox deste form).
    pub fn sender_as_list_box(&self, ui: &Ui, sender: ComponentId) -> Option<ListBox> {
        self.find_list_box(ui.name(sender)?)
    }

    /// O MessageDialog deste form com o nome (`None` se não há um MessageDialog com ele).
    pub fn find_message_dialog(&self, name: &str) -> Option<MessageDialog> {
        match name {
            "dlgExcluir" => Some(self.dlgExcluir),
            _ => None,
        }
    }

    /// O MessageDialog que disparou o evento (`None` se o `sender` não é um MessageDialog deste form).
    pub fn sender_as_message_dialog(&self, ui: &Ui, sender: ComponentId) -> Option<MessageDialog> {
        self.find_message_dialog(ui.name(sender)?)
    }
}
