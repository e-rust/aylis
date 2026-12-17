
/// O form dmAnexos: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct DmAnexos {
    pub form: Form,
    pub modAnexos: ApiModule,
    pub rotEnviar: ApiRoute,
    pub rotListar: ApiRoute,
    pub rotConsultar: ApiRoute,
    pub rotBaixar: ApiRoute,
    pub rotExcluir: ApiRoute,
    pub rotAvisos: ApiRoute,
    pub rotConversar: ApiRoute,
    pub data: super::anexos::Data,
}

/// Os componentes do dmAnexos sem o estado, para o código fora dos handlers
/// (`DmAnexos::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct DmAnexosComponents {
    pub form: Form,
    pub modAnexos: ApiModule,
    pub rotEnviar: ApiRoute,
    pub rotListar: ApiRoute,
    pub rotConsultar: ApiRoute,
    pub rotBaixar: ApiRoute,
    pub rotExcluir: ApiRoute,
    pub rotAvisos: ApiRoute,
    pub rotConversar: ApiRoute,
}

impl std::ops::Deref for DmAnexos {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl DmAnexos {
    /// Monta a instância de um dmAnexos recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            modAnexos: ApiModule { id: handles::resolve(ui, root, "modAnexos", "ApiModule", &mut problems) },
            rotEnviar: ApiRoute { id: handles::resolve(ui, root, "rotEnviar", "ApiRoute", &mut problems) },
            rotListar: ApiRoute { id: handles::resolve(ui, root, "rotListar", "ApiRoute", &mut problems) },
            rotConsultar: ApiRoute { id: handles::resolve(ui, root, "rotConsultar", "ApiRoute", &mut problems) },
            rotBaixar: ApiRoute { id: handles::resolve(ui, root, "rotBaixar", "ApiRoute", &mut problems) },
            rotExcluir: ApiRoute { id: handles::resolve(ui, root, "rotExcluir", "ApiRoute", &mut problems) },
            rotAvisos: ApiRoute { id: handles::resolve(ui, root, "rotAvisos", "ApiRoute", &mut problems) },
            rotConversar: ApiRoute { id: handles::resolve(ui, root, "rotConversar", "ApiRoute", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form dmAnexos não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(DmAnexosComponents {
            form: instance.form,
            modAnexos: instance.modAnexos,
            rotEnviar: instance.rotEnviar,
            rotListar: instance.rotListar,
            rotConsultar: instance.rotConsultar,
            rotBaixar: instance.rotBaixar,
            rotExcluir: instance.rotExcluir,
            rotAvisos: instance.rotAvisos,
            rotConversar: instance.rotConversar,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do dmAnexos aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio dmAnexos chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<DmAnexosComponents> {
        ui.form_components(ui.find_path("dmAnexos")?)
    }

    /// Cria o dmAnexos (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("dmAnexos")
    }

    /// Cria mais um dmAnexos dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`dmAnexos`, `dmAnexos2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<DmAnexosComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("dmAnexos")?;
        let name = ui.free_name_in(parent, "dmAnexos");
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

    /// Os componentes de uma instância do dmAnexos (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<DmAnexosComponents> {
        ui.form_components(root)
    }

    /// O dmAnexos aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio dmAnexos, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&DmAnexos> {
        ui.form_instance(ui.find_path("dmAnexos")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut DmAnexos> {
        let form = ui.find_path("dmAnexos")?;
        ui.form_instance_mut(form)
    }

    /// O ApiModule deste form com o nome (`None` se não há um ApiModule com ele).
    pub fn find_api_module(&self, name: &str) -> Option<ApiModule> {
        match name {
            "modAnexos" => Some(self.modAnexos),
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
            "rotEnviar" => Some(self.rotEnviar),
            "rotListar" => Some(self.rotListar),
            "rotConsultar" => Some(self.rotConsultar),
            "rotBaixar" => Some(self.rotBaixar),
            "rotExcluir" => Some(self.rotExcluir),
            "rotAvisos" => Some(self.rotAvisos),
            "rotConversar" => Some(self.rotConversar),
            _ => None,
        }
    }

    /// O ApiRoute que disparou o evento (`None` se o `sender` não é um ApiRoute deste form).
    pub fn sender_as_api_route(&self, ui: &Ui, sender: ComponentId) -> Option<ApiRoute> {
        self.find_api_route(ui.name(sender)?)
    }
}
