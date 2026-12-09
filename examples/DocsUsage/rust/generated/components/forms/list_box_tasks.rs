
/// O form frmListBoxTasks: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmListBoxTasks {
    pub form: Form,
    pub layNova: Layout,
    pub btnAdicionar: Button,
    pub edtTarefa: Edit,
    pub btnRemover: Button,
    pub lstTarefas: ListBox,
    pub data: super::list_box_tasks::Data,
}

/// Os componentes do frmListBoxTasks sem o estado, para o código fora dos handlers
/// (`FrmListBoxTasks::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmListBoxTasksComponents {
    pub form: Form,
    pub layNova: Layout,
    pub btnAdicionar: Button,
    pub edtTarefa: Edit,
    pub btnRemover: Button,
    pub lstTarefas: ListBox,
}

impl std::ops::Deref for FrmListBoxTasks {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmListBoxTasks {
    /// Monta a instância de um frmListBoxTasks recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            layNova: Layout { id: handles::resolve(ui, root, "layNova", "Layout", &mut problems) },
            btnAdicionar: Button { id: handles::resolve(ui, root, "btnAdicionar", "Button", &mut problems) },
            edtTarefa: Edit { id: handles::resolve(ui, root, "edtTarefa", "Edit", &mut problems) },
            btnRemover: Button { id: handles::resolve(ui, root, "btnRemover", "Button", &mut problems) },
            lstTarefas: ListBox { id: handles::resolve(ui, root, "lstTarefas", "ListBox", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmListBoxTasks não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmListBoxTasksComponents {
            form: instance.form,
            layNova: instance.layNova,
            btnAdicionar: instance.btnAdicionar,
            edtTarefa: instance.edtTarefa,
            btnRemover: instance.btnRemover,
            lstTarefas: instance.lstTarefas,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmListBoxTasks aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmListBoxTasks chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmListBoxTasksComponents> {
        ui.form_components(ui.find_path("frmListBoxTasks")?)
    }

    /// Cria o frmListBoxTasks (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmListBoxTasks")
    }

    /// Cria mais um frmListBoxTasks dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmListBoxTasks`, `frmListBoxTasks2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmListBoxTasksComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmListBoxTasks")?;
        let name = ui.free_name_in(parent, "frmListBoxTasks");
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

    /// Os componentes de uma instância do frmListBoxTasks (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmListBoxTasksComponents> {
        ui.form_components(root)
    }

    /// O frmListBoxTasks aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmListBoxTasks, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmListBoxTasks> {
        ui.form_instance(ui.find_path("frmListBoxTasks")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmListBoxTasks> {
        let form = ui.find_path("frmListBoxTasks")?;
        ui.form_instance_mut(form)
    }

    /// O Button deste form com o nome (`None` se não há um Button com ele).
    pub fn find_button(&self, name: &str) -> Option<Button> {
        match name {
            "btnAdicionar" => Some(self.btnAdicionar),
            "btnRemover" => Some(self.btnRemover),
            _ => None,
        }
    }

    /// O Button que disparou o evento (`None` se o `sender` não é um Button deste form).
    pub fn sender_as_button(&self, ui: &Ui, sender: ComponentId) -> Option<Button> {
        self.find_button(ui.name(sender)?)
    }

    /// O Edit deste form com o nome (`None` se não há um Edit com ele).
    pub fn find_edit(&self, name: &str) -> Option<Edit> {
        match name {
            "edtTarefa" => Some(self.edtTarefa),
            _ => None,
        }
    }

    /// O Edit que disparou o evento (`None` se o `sender` não é um Edit deste form).
    pub fn sender_as_edit(&self, ui: &Ui, sender: ComponentId) -> Option<Edit> {
        self.find_edit(ui.name(sender)?)
    }

    /// O Layout deste form com o nome (`None` se não há um Layout com ele).
    pub fn find_layout(&self, name: &str) -> Option<Layout> {
        match name {
            "layNova" => Some(self.layNova),
            _ => None,
        }
    }

    /// O Layout que disparou o evento (`None` se o `sender` não é um Layout deste form).
    pub fn sender_as_layout(&self, ui: &Ui, sender: ComponentId) -> Option<Layout> {
        self.find_layout(ui.name(sender)?)
    }

    /// O ListBox deste form com o nome (`None` se não há um ListBox com ele).
    pub fn find_list_box(&self, name: &str) -> Option<ListBox> {
        match name {
            "lstTarefas" => Some(self.lstTarefas),
            _ => None,
        }
    }

    /// O ListBox que disparou o evento (`None` se o `sender` não é um ListBox deste form).
    pub fn sender_as_list_box(&self, ui: &Ui, sender: ComponentId) -> Option<ListBox> {
        self.find_list_box(ui.name(sender)?)
    }
}
