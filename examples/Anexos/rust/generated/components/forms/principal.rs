
/// O form dmPrincipal: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct DmPrincipal {
    pub form: Form,
    pub svcEvents: ServiceEvents,
    pub apiServer: ApiServer,
    pub siteApp: ApiFiles,
    pub data: super::principal::Data,
}

/// Os componentes do dmPrincipal sem o estado, para o código fora dos handlers
/// (`DmPrincipal::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct DmPrincipalComponents {
    pub form: Form,
    pub svcEvents: ServiceEvents,
    pub apiServer: ApiServer,
    pub siteApp: ApiFiles,
}

impl std::ops::Deref for DmPrincipal {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl DmPrincipal {
    /// Monta a instância de um dmPrincipal recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            svcEvents: ServiceEvents { id: handles::resolve(ui, root, "svcEvents", "ServiceEvents", &mut problems) },
            apiServer: ApiServer { id: handles::resolve(ui, root, "apiServer", "ApiServer", &mut problems) },
            siteApp: ApiFiles { id: handles::resolve(ui, root, "siteApp", "ApiFiles", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form dmPrincipal não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(DmPrincipalComponents {
            form: instance.form,
            svcEvents: instance.svcEvents,
            apiServer: instance.apiServer,
            siteApp: instance.siteApp,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do dmPrincipal aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio dmPrincipal chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<DmPrincipalComponents> {
        ui.form_components(ui.find_path("dmPrincipal")?)
    }

    /// Cria o dmPrincipal (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("dmPrincipal")
    }

    /// Cria mais um dmPrincipal dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`dmPrincipal`, `dmPrincipal2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<DmPrincipalComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("dmPrincipal")?;
        let name = ui.free_name_in(parent, "dmPrincipal");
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

    /// Os componentes de uma instância do dmPrincipal (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<DmPrincipalComponents> {
        ui.form_components(root)
    }

    /// O dmPrincipal aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio dmPrincipal, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&DmPrincipal> {
        ui.form_instance(ui.find_path("dmPrincipal")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut DmPrincipal> {
        let form = ui.find_path("dmPrincipal")?;
        ui.form_instance_mut(form)
    }

    /// O ApiFiles deste form com o nome (`None` se não há um ApiFiles com ele).
    pub fn find_api_files(&self, name: &str) -> Option<ApiFiles> {
        match name {
            "siteApp" => Some(self.siteApp),
            _ => None,
        }
    }

    /// O ApiFiles que disparou o evento (`None` se o `sender` não é um ApiFiles deste form).
    pub fn sender_as_api_files(&self, ui: &Ui, sender: ComponentId) -> Option<ApiFiles> {
        self.find_api_files(ui.name(sender)?)
    }

    /// O ApiServer deste form com o nome (`None` se não há um ApiServer com ele).
    pub fn find_api_server(&self, name: &str) -> Option<ApiServer> {
        match name {
            "apiServer" => Some(self.apiServer),
            _ => None,
        }
    }

    /// O ApiServer que disparou o evento (`None` se o `sender` não é um ApiServer deste form).
    pub fn sender_as_api_server(&self, ui: &Ui, sender: ComponentId) -> Option<ApiServer> {
        self.find_api_server(ui.name(sender)?)
    }

    /// O ServiceEvents deste form com o nome (`None` se não há um ServiceEvents com ele).
    pub fn find_service_events(&self, name: &str) -> Option<ServiceEvents> {
        match name {
            "svcEvents" => Some(self.svcEvents),
            _ => None,
        }
    }

    /// O ServiceEvents que disparou o evento (`None` se o `sender` não é um ServiceEvents deste form).
    pub fn sender_as_service_events(&self, ui: &Ui, sender: ComponentId) -> Option<ServiceEvents> {
        self.find_service_events(ui.name(sender)?)
    }
}
