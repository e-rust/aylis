
/// O form frmTimeEditHours: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmTimeEditHours {
    pub form: Form,
    pub tmHorario: TimeEdit,
    pub data: super::time_edit_hours::Data,
}

/// Os componentes do frmTimeEditHours sem o estado, para o código fora dos handlers
/// (`FrmTimeEditHours::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmTimeEditHoursComponents {
    pub form: Form,
    pub tmHorario: TimeEdit,
}

impl std::ops::Deref for FrmTimeEditHours {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmTimeEditHours {
    /// Monta a instância de um frmTimeEditHours recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            tmHorario: TimeEdit { id: handles::resolve(ui, root, "tmHorario", "TimeEdit", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmTimeEditHours não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmTimeEditHoursComponents {
            form: instance.form,
            tmHorario: instance.tmHorario,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmTimeEditHours aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmTimeEditHours chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmTimeEditHoursComponents> {
        ui.form_components(ui.find_path("frmTimeEditHours")?)
    }

    /// Cria o frmTimeEditHours (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmTimeEditHours")
    }

    /// Cria mais um frmTimeEditHours dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmTimeEditHours`, `frmTimeEditHours2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmTimeEditHoursComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmTimeEditHours")?;
        let name = ui.free_name_in(parent, "frmTimeEditHours");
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

    /// Os componentes de uma instância do frmTimeEditHours (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmTimeEditHoursComponents> {
        ui.form_components(root)
    }

    /// O frmTimeEditHours aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmTimeEditHours, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmTimeEditHours> {
        ui.form_instance(ui.find_path("frmTimeEditHours")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmTimeEditHours> {
        let form = ui.find_path("frmTimeEditHours")?;
        ui.form_instance_mut(form)
    }

    /// O TimeEdit deste form com o nome (`None` se não há um TimeEdit com ele).
    pub fn find_time_edit(&self, name: &str) -> Option<TimeEdit> {
        match name {
            "tmHorario" => Some(self.tmHorario),
            _ => None,
        }
    }

    /// O TimeEdit que disparou o evento (`None` se o `sender` não é um TimeEdit deste form).
    pub fn sender_as_time_edit(&self, ui: &Ui, sender: ComponentId) -> Option<TimeEdit> {
        self.find_time_edit(ui.name(sender)?)
    }
}
