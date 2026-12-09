
/// O form frmSaveDialogExport: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmSaveDialogExport {
    pub form: Form,
    pub dlgExportar: SaveDialog,
    pub lblExportado: Label,
    pub btnExportar: Button,
    pub mmoAnotacoes: Memo,
    pub data: super::save_dialog_export::Data,
}

/// Os componentes do frmSaveDialogExport sem o estado, para o código fora dos handlers
/// (`FrmSaveDialogExport::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmSaveDialogExportComponents {
    pub form: Form,
    pub dlgExportar: SaveDialog,
    pub lblExportado: Label,
    pub btnExportar: Button,
    pub mmoAnotacoes: Memo,
}

impl std::ops::Deref for FrmSaveDialogExport {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmSaveDialogExport {
    /// Monta a instância de um frmSaveDialogExport recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            dlgExportar: SaveDialog { id: handles::resolve(ui, root, "dlgExportar", "SaveDialog", &mut problems) },
            lblExportado: Label { id: handles::resolve(ui, root, "lblExportado", "Label", &mut problems) },
            btnExportar: Button { id: handles::resolve(ui, root, "btnExportar", "Button", &mut problems) },
            mmoAnotacoes: Memo { id: handles::resolve(ui, root, "mmoAnotacoes", "Memo", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmSaveDialogExport não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmSaveDialogExportComponents {
            form: instance.form,
            dlgExportar: instance.dlgExportar,
            lblExportado: instance.lblExportado,
            btnExportar: instance.btnExportar,
            mmoAnotacoes: instance.mmoAnotacoes,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmSaveDialogExport aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmSaveDialogExport chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmSaveDialogExportComponents> {
        ui.form_components(ui.find_path("frmSaveDialogExport")?)
    }

    /// Cria o frmSaveDialogExport (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmSaveDialogExport")
    }

    /// Cria mais um frmSaveDialogExport dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmSaveDialogExport`, `frmSaveDialogExport2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmSaveDialogExportComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmSaveDialogExport")?;
        let name = ui.free_name_in(parent, "frmSaveDialogExport");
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

    /// Os componentes de uma instância do frmSaveDialogExport (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmSaveDialogExportComponents> {
        ui.form_components(root)
    }

    /// O frmSaveDialogExport aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmSaveDialogExport, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmSaveDialogExport> {
        ui.form_instance(ui.find_path("frmSaveDialogExport")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmSaveDialogExport> {
        let form = ui.find_path("frmSaveDialogExport")?;
        ui.form_instance_mut(form)
    }

    /// O Button deste form com o nome (`None` se não há um Button com ele).
    pub fn find_button(&self, name: &str) -> Option<Button> {
        match name {
            "btnExportar" => Some(self.btnExportar),
            _ => None,
        }
    }

    /// O Button que disparou o evento (`None` se o `sender` não é um Button deste form).
    pub fn sender_as_button(&self, ui: &Ui, sender: ComponentId) -> Option<Button> {
        self.find_button(ui.name(sender)?)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblExportado" => Some(self.lblExportado),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }

    /// O Memo deste form com o nome (`None` se não há um Memo com ele).
    pub fn find_memo(&self, name: &str) -> Option<Memo> {
        match name {
            "mmoAnotacoes" => Some(self.mmoAnotacoes),
            _ => None,
        }
    }

    /// O Memo que disparou o evento (`None` se o `sender` não é um Memo deste form).
    pub fn sender_as_memo(&self, ui: &Ui, sender: ComponentId) -> Option<Memo> {
        self.find_memo(ui.name(sender)?)
    }

    /// O SaveDialog deste form com o nome (`None` se não há um SaveDialog com ele).
    pub fn find_save_dialog(&self, name: &str) -> Option<SaveDialog> {
        match name {
            "dlgExportar" => Some(self.dlgExportar),
            _ => None,
        }
    }

    /// O SaveDialog que disparou o evento (`None` se o `sender` não é um SaveDialog deste form).
    pub fn sender_as_save_dialog(&self, ui: &Ui, sender: ComponentId) -> Option<SaveDialog> {
        self.find_save_dialog(ui.name(sender)?)
    }
}
