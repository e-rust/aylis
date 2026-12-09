
/// O form frmVirtualListLog: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmVirtualListLog {
    pub form: Form,
    pub lblLinha: Label,
    pub vlRegistro: VirtualList,
    pub lblTexto: Label,
    pub data: super::virtual_list_log::Data,
}

/// Os componentes do frmVirtualListLog sem o estado, para o código fora dos handlers
/// (`FrmVirtualListLog::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmVirtualListLogComponents {
    pub form: Form,
    pub lblLinha: Label,
    pub vlRegistro: VirtualList,
    pub lblTexto: Label,
}

/// Uma linha do `vlRegistro` (as cópias das peças do modelo na linha do item `index`).
#[derive(Clone, Copy, Debug)]
pub struct FrmVirtualListLogVlRegistroRow {
    pub index: usize,
    pub lblTexto: Label,
}

impl FrmVirtualListLogComponents {
    /// A linha do item `index` do `vlRegistro` (no `on_bind`, as peças daquele item); `None`
    /// fora da tela.
    pub fn vlRegistro_row(&self, ui: &Ui, index: usize) -> Option<FrmVirtualListLogVlRegistroRow> {
        Some(FrmVirtualListLogVlRegistroRow {
            index,
            lblTexto: Label { id: aylis::prelude::VirtualList::part(ui, self.vlRegistro.id, index, self.lblTexto.id)? },
        })
    }

    /// A linha do `vlRegistro` em que está `component` (quem disparou um clique dentro da linha).
    pub fn vlRegistro_row_of(&self, ui: &Ui, component: ComponentId) -> Option<FrmVirtualListLogVlRegistroRow> {
        let index = aylis::prelude::VirtualList::index_of(ui, self.vlRegistro.id, component)?;
        self.vlRegistro_row(ui, index)
    }

}

impl std::ops::Deref for FrmVirtualListLog {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmVirtualListLog {
    /// A linha do item `index` do `vlRegistro` (no `on_bind`, as peças daquele item); `None`
    /// fora da tela.
    pub fn vlRegistro_row(&self, ui: &Ui, index: usize) -> Option<FrmVirtualListLogVlRegistroRow> {
        Some(FrmVirtualListLogVlRegistroRow {
            index,
            lblTexto: Label { id: aylis::prelude::VirtualList::part(ui, self.vlRegistro.id, index, self.lblTexto.id)? },
        })
    }

    /// A linha do `vlRegistro` em que está `component` (quem disparou um clique dentro da linha).
    pub fn vlRegistro_row_of(&self, ui: &Ui, component: ComponentId) -> Option<FrmVirtualListLogVlRegistroRow> {
        let index = aylis::prelude::VirtualList::index_of(ui, self.vlRegistro.id, component)?;
        self.vlRegistro_row(ui, index)
    }

    /// Monta a instância de um frmVirtualListLog recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            lblLinha: Label { id: handles::resolve(ui, root, "lblLinha", "Label", &mut problems) },
            vlRegistro: VirtualList { id: handles::resolve(ui, root, "vlRegistro", "VirtualList", &mut problems) },
            lblTexto: Label { id: handles::resolve(ui, root, "lblTexto", "Label", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmVirtualListLog não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmVirtualListLogComponents {
            form: instance.form,
            lblLinha: instance.lblLinha,
            vlRegistro: instance.vlRegistro,
            lblTexto: instance.lblTexto,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmVirtualListLog aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmVirtualListLog chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmVirtualListLogComponents> {
        ui.form_components(ui.find_path("frmVirtualListLog")?)
    }

    /// Cria o frmVirtualListLog (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmVirtualListLog")
    }

    /// Cria mais um frmVirtualListLog dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmVirtualListLog`, `frmVirtualListLog2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmVirtualListLogComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmVirtualListLog")?;
        let name = ui.free_name_in(parent, "frmVirtualListLog");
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

    /// Os componentes de uma instância do frmVirtualListLog (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmVirtualListLogComponents> {
        ui.form_components(root)
    }

    /// O frmVirtualListLog aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmVirtualListLog, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmVirtualListLog> {
        ui.form_instance(ui.find_path("frmVirtualListLog")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmVirtualListLog> {
        let form = ui.find_path("frmVirtualListLog")?;
        ui.form_instance_mut(form)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblLinha" => Some(self.lblLinha),
            "lblTexto" => Some(self.lblTexto),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }

    /// O VirtualList deste form com o nome (`None` se não há um VirtualList com ele).
    pub fn find_virtual_list(&self, name: &str) -> Option<VirtualList> {
        match name {
            "vlRegistro" => Some(self.vlRegistro),
            _ => None,
        }
    }

    /// O VirtualList que disparou o evento (`None` se o `sender` não é um VirtualList deste form).
    pub fn sender_as_virtual_list(&self, ui: &Ui, sender: ComponentId) -> Option<VirtualList> {
        self.find_virtual_list(ui.name(sender)?)
    }
}
