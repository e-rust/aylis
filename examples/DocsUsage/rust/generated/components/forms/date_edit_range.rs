
/// O form frmDateEditRange: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmDateEditRange {
    pub form: Form,
    pub dtInicio: DateEdit,
    pub dtFim: DateEdit,
    pub data: super::date_edit_range::Data,
}

/// Os componentes do frmDateEditRange sem o estado, para o código fora dos handlers
/// (`FrmDateEditRange::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmDateEditRangeComponents {
    pub form: Form,
    pub dtInicio: DateEdit,
    pub dtFim: DateEdit,
}

impl std::ops::Deref for FrmDateEditRange {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmDateEditRange {
    /// Monta a instância de um frmDateEditRange recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            dtInicio: DateEdit { id: handles::resolve(ui, root, "dtInicio", "DateEdit", &mut problems) },
            dtFim: DateEdit { id: handles::resolve(ui, root, "dtFim", "DateEdit", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmDateEditRange não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmDateEditRangeComponents {
            form: instance.form,
            dtInicio: instance.dtInicio,
            dtFim: instance.dtFim,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmDateEditRange aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmDateEditRange chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmDateEditRangeComponents> {
        ui.form_components(ui.find_path("frmDateEditRange")?)
    }

    /// Cria o frmDateEditRange (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmDateEditRange")
    }

    /// Cria mais um frmDateEditRange dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmDateEditRange`, `frmDateEditRange2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmDateEditRangeComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmDateEditRange")?;
        let name = ui.free_name_in(parent, "frmDateEditRange");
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

    /// Os componentes de uma instância do frmDateEditRange (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmDateEditRangeComponents> {
        ui.form_components(root)
    }

    /// O frmDateEditRange aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmDateEditRange, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmDateEditRange> {
        ui.form_instance(ui.find_path("frmDateEditRange")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmDateEditRange> {
        let form = ui.find_path("frmDateEditRange")?;
        ui.form_instance_mut(form)
    }

    /// O DateEdit deste form com o nome (`None` se não há um DateEdit com ele).
    pub fn find_date_edit(&self, name: &str) -> Option<DateEdit> {
        match name {
            "dtInicio" => Some(self.dtInicio),
            "dtFim" => Some(self.dtFim),
            _ => None,
        }
    }

    /// O DateEdit que disparou o evento (`None` se o `sender` não é um DateEdit deste form).
    pub fn sender_as_date_edit(&self, ui: &Ui, sender: ComponentId) -> Option<DateEdit> {
        self.find_date_edit(ui.name(sender)?)
    }
}
