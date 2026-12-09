
/// O form frmRatingFeedback: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmRatingFeedback {
    pub form: Form,
    pub rtNota: Rating,
    pub lblNota: Label,
    pub edtMotivo: Edit,
    pub data: super::rating_feedback::Data,
}

/// Os componentes do frmRatingFeedback sem o estado, para o código fora dos handlers
/// (`FrmRatingFeedback::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmRatingFeedbackComponents {
    pub form: Form,
    pub rtNota: Rating,
    pub lblNota: Label,
    pub edtMotivo: Edit,
}

impl std::ops::Deref for FrmRatingFeedback {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmRatingFeedback {
    /// Monta a instância de um frmRatingFeedback recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            rtNota: Rating { id: handles::resolve(ui, root, "rtNota", "Rating", &mut problems) },
            lblNota: Label { id: handles::resolve(ui, root, "lblNota", "Label", &mut problems) },
            edtMotivo: Edit { id: handles::resolve(ui, root, "edtMotivo", "Edit", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmRatingFeedback não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmRatingFeedbackComponents {
            form: instance.form,
            rtNota: instance.rtNota,
            lblNota: instance.lblNota,
            edtMotivo: instance.edtMotivo,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmRatingFeedback aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmRatingFeedback chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmRatingFeedbackComponents> {
        ui.form_components(ui.find_path("frmRatingFeedback")?)
    }

    /// Cria o frmRatingFeedback (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmRatingFeedback")
    }

    /// Cria mais um frmRatingFeedback dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmRatingFeedback`, `frmRatingFeedback2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmRatingFeedbackComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmRatingFeedback")?;
        let name = ui.free_name_in(parent, "frmRatingFeedback");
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

    /// Os componentes de uma instância do frmRatingFeedback (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmRatingFeedbackComponents> {
        ui.form_components(root)
    }

    /// O frmRatingFeedback aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmRatingFeedback, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmRatingFeedback> {
        ui.form_instance(ui.find_path("frmRatingFeedback")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmRatingFeedback> {
        let form = ui.find_path("frmRatingFeedback")?;
        ui.form_instance_mut(form)
    }

    /// O Edit deste form com o nome (`None` se não há um Edit com ele).
    pub fn find_edit(&self, name: &str) -> Option<Edit> {
        match name {
            "edtMotivo" => Some(self.edtMotivo),
            _ => None,
        }
    }

    /// O Edit que disparou o evento (`None` se o `sender` não é um Edit deste form).
    pub fn sender_as_edit(&self, ui: &Ui, sender: ComponentId) -> Option<Edit> {
        self.find_edit(ui.name(sender)?)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblNota" => Some(self.lblNota),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }

    /// O Rating deste form com o nome (`None` se não há um Rating com ele).
    pub fn find_rating(&self, name: &str) -> Option<Rating> {
        match name {
            "rtNota" => Some(self.rtNota),
            _ => None,
        }
    }

    /// O Rating que disparou o evento (`None` se o `sender` não é um Rating deste form).
    pub fn sender_as_rating(&self, ui: &Ui, sender: ComponentId) -> Option<Rating> {
        self.find_rating(ui.name(sender)?)
    }
}
