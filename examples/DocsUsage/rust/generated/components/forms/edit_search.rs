
/// O form frmEditSearch: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmEditSearch {
    pub form: Form,
    pub edtBusca: Edit,
    pub lstProdutos: ListBox,
    pub data: super::edit_search::Data,
}

/// Os componentes do frmEditSearch sem o estado, para o código fora dos handlers
/// (`FrmEditSearch::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmEditSearchComponents {
    pub form: Form,
    pub edtBusca: Edit,
    pub lstProdutos: ListBox,
}

impl std::ops::Deref for FrmEditSearch {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmEditSearch {
    /// Monta a instância de um frmEditSearch recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            edtBusca: Edit { id: handles::resolve(ui, root, "edtBusca", "Edit", &mut problems) },
            lstProdutos: ListBox { id: handles::resolve(ui, root, "lstProdutos", "ListBox", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmEditSearch não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmEditSearchComponents {
            form: instance.form,
            edtBusca: instance.edtBusca,
            lstProdutos: instance.lstProdutos,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmEditSearch aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmEditSearch chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmEditSearchComponents> {
        ui.form_components(ui.find_path("frmEditSearch")?)
    }

    /// Cria o frmEditSearch (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmEditSearch")
    }

    /// Cria mais um frmEditSearch dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmEditSearch`, `frmEditSearch2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmEditSearchComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmEditSearch")?;
        let name = ui.free_name_in(parent, "frmEditSearch");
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

    /// Os componentes de uma instância do frmEditSearch (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmEditSearchComponents> {
        ui.form_components(root)
    }

    /// O frmEditSearch aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmEditSearch, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmEditSearch> {
        ui.form_instance(ui.find_path("frmEditSearch")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmEditSearch> {
        let form = ui.find_path("frmEditSearch")?;
        ui.form_instance_mut(form)
    }

    /// O Edit deste form com o nome (`None` se não há um Edit com ele).
    pub fn find_edit(&self, name: &str) -> Option<Edit> {
        match name {
            "edtBusca" => Some(self.edtBusca),
            _ => None,
        }
    }

    /// O Edit que disparou o evento (`None` se o `sender` não é um Edit deste form).
    pub fn sender_as_edit(&self, ui: &Ui, sender: ComponentId) -> Option<Edit> {
        self.find_edit(ui.name(sender)?)
    }

    /// O ListBox deste form com o nome (`None` se não há um ListBox com ele).
    pub fn find_list_box(&self, name: &str) -> Option<ListBox> {
        match name {
            "lstProdutos" => Some(self.lstProdutos),
            _ => None,
        }
    }

    /// O ListBox que disparou o evento (`None` se o `sender` não é um ListBox deste form).
    pub fn sender_as_list_box(&self, ui: &Ui, sender: ComponentId) -> Option<ListBox> {
        self.find_list_box(ui.name(sender)?)
    }
}
