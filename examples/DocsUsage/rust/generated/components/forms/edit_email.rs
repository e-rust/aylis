
/// O form frmEditEmail: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmEditEmail {
    pub form: Form,
    pub edtEmail: Edit,
    pub btnEnviar: Button,
    pub data: super::edit_email::Data,
}

/// Os componentes do frmEditEmail sem o estado, para o código fora dos handlers
/// (`FrmEditEmail::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmEditEmailComponents {
    pub form: Form,
    pub edtEmail: Edit,
    pub btnEnviar: Button,
}

impl std::ops::Deref for FrmEditEmail {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmEditEmail {
    /// Monta a instância de um frmEditEmail recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            edtEmail: Edit { id: handles::resolve(ui, root, "edtEmail", "Edit", &mut problems) },
            btnEnviar: Button { id: handles::resolve(ui, root, "btnEnviar", "Button", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmEditEmail não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmEditEmailComponents {
            form: instance.form,
            edtEmail: instance.edtEmail,
            btnEnviar: instance.btnEnviar,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmEditEmail aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmEditEmail chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmEditEmailComponents> {
        ui.form_components(ui.find_path("frmEditEmail")?)
    }

    /// Cria o frmEditEmail (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmEditEmail")
    }

    /// Cria mais um frmEditEmail dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmEditEmail`, `frmEditEmail2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmEditEmailComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmEditEmail")?;
        let name = ui.free_name_in(parent, "frmEditEmail");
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

    /// Os componentes de uma instância do frmEditEmail (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmEditEmailComponents> {
        ui.form_components(root)
    }

    /// O frmEditEmail aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmEditEmail, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmEditEmail> {
        ui.form_instance(ui.find_path("frmEditEmail")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmEditEmail> {
        let form = ui.find_path("frmEditEmail")?;
        ui.form_instance_mut(form)
    }

    /// O Button deste form com o nome (`None` se não há um Button com ele).
    pub fn find_button(&self, name: &str) -> Option<Button> {
        match name {
            "btnEnviar" => Some(self.btnEnviar),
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
            "edtEmail" => Some(self.edtEmail),
            _ => None,
        }
    }

    /// O Edit que disparou o evento (`None` se o `sender` não é um Edit deste form).
    pub fn sender_as_edit(&self, ui: &Ui, sender: ComponentId) -> Option<Edit> {
        self.find_edit(ui.name(sender)?)
    }
}
