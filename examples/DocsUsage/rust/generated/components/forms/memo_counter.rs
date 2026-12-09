
/// O form frmMemoCounter: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmMemoCounter {
    pub form: Form,
    pub btnConferido: Button,
    pub lblContagem: Label,
    pub mmoObservacoes: Memo,
    pub data: super::memo_counter::Data,
}

/// Os componentes do frmMemoCounter sem o estado, para o código fora dos handlers
/// (`FrmMemoCounter::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmMemoCounterComponents {
    pub form: Form,
    pub btnConferido: Button,
    pub lblContagem: Label,
    pub mmoObservacoes: Memo,
}

impl std::ops::Deref for FrmMemoCounter {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmMemoCounter {
    /// Monta a instância de um frmMemoCounter recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            btnConferido: Button { id: handles::resolve(ui, root, "btnConferido", "Button", &mut problems) },
            lblContagem: Label { id: handles::resolve(ui, root, "lblContagem", "Label", &mut problems) },
            mmoObservacoes: Memo { id: handles::resolve(ui, root, "mmoObservacoes", "Memo", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmMemoCounter não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmMemoCounterComponents {
            form: instance.form,
            btnConferido: instance.btnConferido,
            lblContagem: instance.lblContagem,
            mmoObservacoes: instance.mmoObservacoes,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmMemoCounter aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmMemoCounter chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmMemoCounterComponents> {
        ui.form_components(ui.find_path("frmMemoCounter")?)
    }

    /// Cria o frmMemoCounter (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmMemoCounter")
    }

    /// Cria mais um frmMemoCounter dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmMemoCounter`, `frmMemoCounter2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmMemoCounterComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmMemoCounter")?;
        let name = ui.free_name_in(parent, "frmMemoCounter");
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

    /// Os componentes de uma instância do frmMemoCounter (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmMemoCounterComponents> {
        ui.form_components(root)
    }

    /// O frmMemoCounter aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmMemoCounter, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmMemoCounter> {
        ui.form_instance(ui.find_path("frmMemoCounter")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmMemoCounter> {
        let form = ui.find_path("frmMemoCounter")?;
        ui.form_instance_mut(form)
    }

    /// O Button deste form com o nome (`None` se não há um Button com ele).
    pub fn find_button(&self, name: &str) -> Option<Button> {
        match name {
            "btnConferido" => Some(self.btnConferido),
            _ => None,
        }
    }

    /// O Button que disparou o evento (`None` se o `sender` não é um Button deste form).
    pub fn sender_as_button(&self, ui: &Ui, sender: ComponentId) -> Option<Button> {
        self.find_button(ui.name(sender)?)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblContagem" => Some(self.lblContagem),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }

    /// O Memo deste form com o nome (`None` se não há um Memo com ele).
    pub fn find_memo(&self, name: &str) -> Option<Memo> {
        match name {
            "mmoObservacoes" => Some(self.mmoObservacoes),
            _ => None,
        }
    }

    /// O Memo que disparou o evento (`None` se o `sender` não é um Memo deste form).
    pub fn sender_as_memo(&self, ui: &Ui, sender: ComponentId) -> Option<Memo> {
        self.find_memo(ui.name(sender)?)
    }
}
