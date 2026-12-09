
/// O form frmCheckBoxTerms: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmCheckBoxTerms {
    pub form: Form,
    pub chkAceito: CheckBox,
    pub btnContinuar: Button,
    pub data: super::check_box_terms::Data,
}

/// Os componentes do frmCheckBoxTerms sem o estado, para o código fora dos handlers
/// (`FrmCheckBoxTerms::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmCheckBoxTermsComponents {
    pub form: Form,
    pub chkAceito: CheckBox,
    pub btnContinuar: Button,
}

impl std::ops::Deref for FrmCheckBoxTerms {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmCheckBoxTerms {
    /// Monta a instância de um frmCheckBoxTerms recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            chkAceito: CheckBox { id: handles::resolve(ui, root, "chkAceito", "CheckBox", &mut problems) },
            btnContinuar: Button { id: handles::resolve(ui, root, "btnContinuar", "Button", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmCheckBoxTerms não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmCheckBoxTermsComponents {
            form: instance.form,
            chkAceito: instance.chkAceito,
            btnContinuar: instance.btnContinuar,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmCheckBoxTerms aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmCheckBoxTerms chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmCheckBoxTermsComponents> {
        ui.form_components(ui.find_path("frmCheckBoxTerms")?)
    }

    /// Cria o frmCheckBoxTerms (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmCheckBoxTerms")
    }

    /// Cria mais um frmCheckBoxTerms dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmCheckBoxTerms`, `frmCheckBoxTerms2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmCheckBoxTermsComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmCheckBoxTerms")?;
        let name = ui.free_name_in(parent, "frmCheckBoxTerms");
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

    /// Os componentes de uma instância do frmCheckBoxTerms (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmCheckBoxTermsComponents> {
        ui.form_components(root)
    }

    /// O frmCheckBoxTerms aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmCheckBoxTerms, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmCheckBoxTerms> {
        ui.form_instance(ui.find_path("frmCheckBoxTerms")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmCheckBoxTerms> {
        let form = ui.find_path("frmCheckBoxTerms")?;
        ui.form_instance_mut(form)
    }

    /// O Button deste form com o nome (`None` se não há um Button com ele).
    pub fn find_button(&self, name: &str) -> Option<Button> {
        match name {
            "btnContinuar" => Some(self.btnContinuar),
            _ => None,
        }
    }

    /// O Button que disparou o evento (`None` se o `sender` não é um Button deste form).
    pub fn sender_as_button(&self, ui: &Ui, sender: ComponentId) -> Option<Button> {
        self.find_button(ui.name(sender)?)
    }

    /// O CheckBox deste form com o nome (`None` se não há um CheckBox com ele).
    pub fn find_check_box(&self, name: &str) -> Option<CheckBox> {
        match name {
            "chkAceito" => Some(self.chkAceito),
            _ => None,
        }
    }

    /// O CheckBox que disparou o evento (`None` se o `sender` não é um CheckBox deste form).
    pub fn sender_as_check_box(&self, ui: &Ui, sender: ComponentId) -> Option<CheckBox> {
        self.find_check_box(ui.name(sender)?)
    }
}
