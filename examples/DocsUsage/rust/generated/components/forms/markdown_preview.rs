
/// O form frmMarkdownPreview: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmMarkdownPreview {
    pub form: Form,
    pub mmoFonte: Memo,
    pub mdPrevia: Markdown,
    pub data: super::markdown_preview::Data,
}

/// Os componentes do frmMarkdownPreview sem o estado, para o código fora dos handlers
/// (`FrmMarkdownPreview::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmMarkdownPreviewComponents {
    pub form: Form,
    pub mmoFonte: Memo,
    pub mdPrevia: Markdown,
}

impl std::ops::Deref for FrmMarkdownPreview {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmMarkdownPreview {
    /// Monta a instância de um frmMarkdownPreview recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            mmoFonte: Memo { id: handles::resolve(ui, root, "mmoFonte", "Memo", &mut problems) },
            mdPrevia: Markdown { id: handles::resolve(ui, root, "mdPrevia", "Markdown", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmMarkdownPreview não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmMarkdownPreviewComponents {
            form: instance.form,
            mmoFonte: instance.mmoFonte,
            mdPrevia: instance.mdPrevia,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmMarkdownPreview aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmMarkdownPreview chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmMarkdownPreviewComponents> {
        ui.form_components(ui.find_path("frmMarkdownPreview")?)
    }

    /// Cria o frmMarkdownPreview (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmMarkdownPreview")
    }

    /// Cria mais um frmMarkdownPreview dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmMarkdownPreview`, `frmMarkdownPreview2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmMarkdownPreviewComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmMarkdownPreview")?;
        let name = ui.free_name_in(parent, "frmMarkdownPreview");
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

    /// Os componentes de uma instância do frmMarkdownPreview (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmMarkdownPreviewComponents> {
        ui.form_components(root)
    }

    /// O frmMarkdownPreview aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmMarkdownPreview, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmMarkdownPreview> {
        ui.form_instance(ui.find_path("frmMarkdownPreview")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmMarkdownPreview> {
        let form = ui.find_path("frmMarkdownPreview")?;
        ui.form_instance_mut(form)
    }

    /// O Markdown deste form com o nome (`None` se não há um Markdown com ele).
    pub fn find_markdown(&self, name: &str) -> Option<Markdown> {
        match name {
            "mdPrevia" => Some(self.mdPrevia),
            _ => None,
        }
    }

    /// O Markdown que disparou o evento (`None` se o `sender` não é um Markdown deste form).
    pub fn sender_as_markdown(&self, ui: &Ui, sender: ComponentId) -> Option<Markdown> {
        self.find_markdown(ui.name(sender)?)
    }

    /// O Memo deste form com o nome (`None` se não há um Memo com ele).
    pub fn find_memo(&self, name: &str) -> Option<Memo> {
        match name {
            "mmoFonte" => Some(self.mmoFonte),
            _ => None,
        }
    }

    /// O Memo que disparou o evento (`None` se o `sender` não é um Memo deste form).
    pub fn sender_as_memo(&self, ui: &Ui, sender: ComponentId) -> Option<Memo> {
        self.find_memo(ui.name(sender)?)
    }
}
