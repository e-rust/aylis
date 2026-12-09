
/// O form frmChartCode: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmChartCode {
    pub form: Form,
    pub lblDia: Label,
    pub chAcessos: Chart,
    pub data: super::chart_code::Data,
}

/// Os componentes do frmChartCode sem o estado, para o código fora dos handlers
/// (`FrmChartCode::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmChartCodeComponents {
    pub form: Form,
    pub lblDia: Label,
    pub chAcessos: Chart,
}

impl std::ops::Deref for FrmChartCode {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmChartCode {
    /// Monta a instância de um frmChartCode recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            lblDia: Label { id: handles::resolve(ui, root, "lblDia", "Label", &mut problems) },
            chAcessos: Chart { id: handles::resolve(ui, root, "chAcessos", "Chart", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmChartCode não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmChartCodeComponents {
            form: instance.form,
            lblDia: instance.lblDia,
            chAcessos: instance.chAcessos,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmChartCode aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmChartCode chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmChartCodeComponents> {
        ui.form_components(ui.find_path("frmChartCode")?)
    }

    /// Cria o frmChartCode (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmChartCode")
    }

    /// Cria mais um frmChartCode dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmChartCode`, `frmChartCode2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmChartCodeComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmChartCode")?;
        let name = ui.free_name_in(parent, "frmChartCode");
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

    /// Os componentes de uma instância do frmChartCode (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmChartCodeComponents> {
        ui.form_components(root)
    }

    /// O frmChartCode aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmChartCode, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmChartCode> {
        ui.form_instance(ui.find_path("frmChartCode")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmChartCode> {
        let form = ui.find_path("frmChartCode")?;
        ui.form_instance_mut(form)
    }

    /// O Chart deste form com o nome (`None` se não há um Chart com ele).
    pub fn find_chart(&self, name: &str) -> Option<Chart> {
        match name {
            "chAcessos" => Some(self.chAcessos),
            _ => None,
        }
    }

    /// O Chart que disparou o evento (`None` se o `sender` não é um Chart deste form).
    pub fn sender_as_chart(&self, ui: &Ui, sender: ComponentId) -> Option<Chart> {
        self.find_chart(ui.name(sender)?)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblDia" => Some(self.lblDia),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }
}
