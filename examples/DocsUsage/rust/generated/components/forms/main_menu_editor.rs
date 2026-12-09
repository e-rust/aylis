
/// O form frmMainMenuEditor: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmMainMenuEditor {
    pub form: Form,
    pub mnuPrincipal: MainMenu,
    pub mnuArquivo: MenuItem,
    pub mnuNovo: MenuItem,
    pub mnuExibir: MenuItem,
    pub mnuQuebrar: MenuItem,
    pub mmoTexto: Memo,
    pub data: super::main_menu_editor::Data,
}

/// Os componentes do frmMainMenuEditor sem o estado, para o código fora dos handlers
/// (`FrmMainMenuEditor::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmMainMenuEditorComponents {
    pub form: Form,
    pub mnuPrincipal: MainMenu,
    pub mnuArquivo: MenuItem,
    pub mnuNovo: MenuItem,
    pub mnuExibir: MenuItem,
    pub mnuQuebrar: MenuItem,
    pub mmoTexto: Memo,
}

impl std::ops::Deref for FrmMainMenuEditor {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmMainMenuEditor {
    /// Monta a instância de um frmMainMenuEditor recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            mnuPrincipal: MainMenu { id: handles::resolve(ui, root, "mnuPrincipal", "MainMenu", &mut problems) },
            mnuArquivo: MenuItem { id: handles::resolve(ui, root, "mnuArquivo", "MenuItem", &mut problems) },
            mnuNovo: MenuItem { id: handles::resolve(ui, root, "mnuNovo", "MenuItem", &mut problems) },
            mnuExibir: MenuItem { id: handles::resolve(ui, root, "mnuExibir", "MenuItem", &mut problems) },
            mnuQuebrar: MenuItem { id: handles::resolve(ui, root, "mnuQuebrar", "MenuItem", &mut problems) },
            mmoTexto: Memo { id: handles::resolve(ui, root, "mmoTexto", "Memo", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmMainMenuEditor não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmMainMenuEditorComponents {
            form: instance.form,
            mnuPrincipal: instance.mnuPrincipal,
            mnuArquivo: instance.mnuArquivo,
            mnuNovo: instance.mnuNovo,
            mnuExibir: instance.mnuExibir,
            mnuQuebrar: instance.mnuQuebrar,
            mmoTexto: instance.mmoTexto,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmMainMenuEditor aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmMainMenuEditor chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmMainMenuEditorComponents> {
        ui.form_components(ui.find_path("frmMainMenuEditor")?)
    }

    /// Cria o frmMainMenuEditor (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmMainMenuEditor")
    }

    /// Cria mais um frmMainMenuEditor dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmMainMenuEditor`, `frmMainMenuEditor2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmMainMenuEditorComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmMainMenuEditor")?;
        let name = ui.free_name_in(parent, "frmMainMenuEditor");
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

    /// Os componentes de uma instância do frmMainMenuEditor (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmMainMenuEditorComponents> {
        ui.form_components(root)
    }

    /// O frmMainMenuEditor aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmMainMenuEditor, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmMainMenuEditor> {
        ui.form_instance(ui.find_path("frmMainMenuEditor")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmMainMenuEditor> {
        let form = ui.find_path("frmMainMenuEditor")?;
        ui.form_instance_mut(form)
    }

    /// O MainMenu deste form com o nome (`None` se não há um MainMenu com ele).
    pub fn find_main_menu(&self, name: &str) -> Option<MainMenu> {
        match name {
            "mnuPrincipal" => Some(self.mnuPrincipal),
            _ => None,
        }
    }

    /// O MainMenu que disparou o evento (`None` se o `sender` não é um MainMenu deste form).
    pub fn sender_as_main_menu(&self, ui: &Ui, sender: ComponentId) -> Option<MainMenu> {
        self.find_main_menu(ui.name(sender)?)
    }

    /// O Memo deste form com o nome (`None` se não há um Memo com ele).
    pub fn find_memo(&self, name: &str) -> Option<Memo> {
        match name {
            "mmoTexto" => Some(self.mmoTexto),
            _ => None,
        }
    }

    /// O Memo que disparou o evento (`None` se o `sender` não é um Memo deste form).
    pub fn sender_as_memo(&self, ui: &Ui, sender: ComponentId) -> Option<Memo> {
        self.find_memo(ui.name(sender)?)
    }

    /// O MenuItem deste form com o nome (`None` se não há um MenuItem com ele).
    pub fn find_menu_item(&self, name: &str) -> Option<MenuItem> {
        match name {
            "mnuArquivo" => Some(self.mnuArquivo),
            "mnuNovo" => Some(self.mnuNovo),
            "mnuExibir" => Some(self.mnuExibir),
            "mnuQuebrar" => Some(self.mnuQuebrar),
            _ => None,
        }
    }

    /// O MenuItem que disparou o evento (`None` se o `sender` não é um MenuItem deste form).
    pub fn sender_as_menu_item(&self, ui: &Ui, sender: ComponentId) -> Option<MenuItem> {
        self.find_menu_item(ui.name(sender)?)
    }
}
