
/// O form dmDados: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct DmDados {
    pub form: Form,
    pub cdsEstoque: ClientDataSet,
    pub cdsEstoqueCodigo: Field,
    pub cdsEstoqueNome: Field,
    pub cdsEstoqueQuantidade: Field,
    pub data: super::data_module_data::Data,
}

/// Os componentes do dmDados sem o estado, para o código fora dos handlers
/// (`DmDados::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct DmDadosComponents {
    pub form: Form,
    pub cdsEstoque: ClientDataSet,
    pub cdsEstoqueCodigo: Field,
    pub cdsEstoqueNome: Field,
    pub cdsEstoqueQuantidade: Field,
}

impl std::ops::Deref for DmDados {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl DmDados {
    /// Monta a instância de um dmDados recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            cdsEstoque: ClientDataSet { id: handles::resolve(ui, root, "cdsEstoque", "ClientDataSet", &mut problems) },
            cdsEstoqueCodigo: Field { id: handles::resolve(ui, root, "cdsEstoqueCodigo", "Field", &mut problems) },
            cdsEstoqueNome: Field { id: handles::resolve(ui, root, "cdsEstoqueNome", "Field", &mut problems) },
            cdsEstoqueQuantidade: Field { id: handles::resolve(ui, root, "cdsEstoqueQuantidade", "Field", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form dmDados não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(DmDadosComponents {
            form: instance.form,
            cdsEstoque: instance.cdsEstoque,
            cdsEstoqueCodigo: instance.cdsEstoqueCodigo,
            cdsEstoqueNome: instance.cdsEstoqueNome,
            cdsEstoqueQuantidade: instance.cdsEstoqueQuantidade,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do dmDados aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio dmDados chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<DmDadosComponents> {
        ui.form_components(ui.find_path("dmDados")?)
    }

    /// Cria o dmDados (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("dmDados")
    }

    /// Cria mais um dmDados dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`dmDados`, `dmDados2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<DmDadosComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("dmDados")?;
        let name = ui.free_name_in(parent, "dmDados");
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

    /// Os componentes de uma instância do dmDados (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<DmDadosComponents> {
        ui.form_components(root)
    }

    /// O dmDados aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio dmDados, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&DmDados> {
        ui.form_instance(ui.find_path("dmDados")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut DmDados> {
        let form = ui.find_path("dmDados")?;
        ui.form_instance_mut(form)
    }

    /// O ClientDataSet deste form com o nome (`None` se não há um ClientDataSet com ele).
    pub fn find_client_data_set(&self, name: &str) -> Option<ClientDataSet> {
        match name {
            "cdsEstoque" => Some(self.cdsEstoque),
            _ => None,
        }
    }

    /// O ClientDataSet que disparou o evento (`None` se o `sender` não é um ClientDataSet deste form).
    pub fn sender_as_client_data_set(&self, ui: &Ui, sender: ComponentId) -> Option<ClientDataSet> {
        self.find_client_data_set(ui.name(sender)?)
    }

    /// O Field deste form com o nome (`None` se não há um Field com ele).
    pub fn find_field(&self, name: &str) -> Option<Field> {
        match name {
            "cdsEstoqueCodigo" => Some(self.cdsEstoqueCodigo),
            "cdsEstoqueNome" => Some(self.cdsEstoqueNome),
            "cdsEstoqueQuantidade" => Some(self.cdsEstoqueQuantidade),
            _ => None,
        }
    }

    /// O Field que disparou o evento (`None` se o `sender` não é um Field deste form).
    pub fn sender_as_field(&self, ui: &Ui, sender: ComponentId) -> Option<Field> {
        self.find_field(ui.name(sender)?)
    }
}
