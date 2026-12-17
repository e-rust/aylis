
/// O form dmStatus: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct DmStatus {
    pub form: Form,
    pub modStatus: ApiModule,
    pub rotConsultar: ApiRoute,
    pub data: super::status::Data,
}

/// Os componentes do dmStatus sem o estado, para o código fora dos handlers
/// (`DmStatus::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct DmStatusComponents {
    pub form: Form,
    pub modStatus: ApiModule,
    pub rotConsultar: ApiRoute,
}

impl std::ops::Deref for DmStatus {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl DmStatus {
    /// Monta a instância de um dmStatus recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            modStatus: ApiModule { id: handles::resolve(ui, root, "modStatus", "ApiModule", &mut problems) },
            rotConsultar: ApiRoute { id: handles::resolve(ui, root, "rotConsultar", "ApiRoute", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form dmStatus não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(DmStatusComponents {
            form: instance.form,
            modStatus: instance.modStatus,
            rotConsultar: instance.rotConsultar,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do dmStatus aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio dmStatus chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<DmStatusComponents> {
        ui.form_components(ui.find_path("dmStatus")?)
    }

    /// Cria o dmStatus (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("dmStatus")
    }

    /// Cria mais um dmStatus dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`dmStatus`, `dmStatus2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<DmStatusComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("dmStatus")?;
        let name = ui.free_name_in(parent, "dmStatus");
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

    /// Os componentes de uma instância do dmStatus (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<DmStatusComponents> {
        ui.form_components(root)
    }

    /// O dmStatus aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio dmStatus, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&DmStatus> {
        ui.form_instance(ui.find_path("dmStatus")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut DmStatus> {
        let form = ui.find_path("dmStatus")?;
        ui.form_instance_mut(form)
    }

    /// O ApiModule deste form com o nome (`None` se não há um ApiModule com ele).
    pub fn find_api_module(&self, name: &str) -> Option<ApiModule> {
        match name {
            "modStatus" => Some(self.modStatus),
            _ => None,
        }
    }

    /// O ApiModule que disparou o evento (`None` se o `sender` não é um ApiModule deste form).
    pub fn sender_as_api_module(&self, ui: &Ui, sender: ComponentId) -> Option<ApiModule> {
        self.find_api_module(ui.name(sender)?)
    }

    /// O ApiRoute deste form com o nome (`None` se não há um ApiRoute com ele).
    pub fn find_api_route(&self, name: &str) -> Option<ApiRoute> {
        match name {
            "rotConsultar" => Some(self.rotConsultar),
            _ => None,
        }
    }

    /// O ApiRoute que disparou o evento (`None` se o `sender` não é um ApiRoute deste form).
    pub fn sender_as_api_route(&self, ui: &Ui, sender: ComponentId) -> Option<ApiRoute> {
        self.find_api_route(ui.name(sender)?)
    }
}
