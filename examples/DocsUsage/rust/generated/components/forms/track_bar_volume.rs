
/// O form frmTrackBarVolume: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmTrackBarVolume {
    pub form: Form,
    pub tbVolume: TrackBar,
    pub lblVolume: Label,
    pub data: super::track_bar_volume::Data,
}

/// Os componentes do frmTrackBarVolume sem o estado, para o código fora dos handlers
/// (`FrmTrackBarVolume::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmTrackBarVolumeComponents {
    pub form: Form,
    pub tbVolume: TrackBar,
    pub lblVolume: Label,
}

impl std::ops::Deref for FrmTrackBarVolume {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmTrackBarVolume {
    /// Monta a instância de um frmTrackBarVolume recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            tbVolume: TrackBar { id: handles::resolve(ui, root, "tbVolume", "TrackBar", &mut problems) },
            lblVolume: Label { id: handles::resolve(ui, root, "lblVolume", "Label", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmTrackBarVolume não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmTrackBarVolumeComponents {
            form: instance.form,
            tbVolume: instance.tbVolume,
            lblVolume: instance.lblVolume,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmTrackBarVolume aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmTrackBarVolume chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmTrackBarVolumeComponents> {
        ui.form_components(ui.find_path("frmTrackBarVolume")?)
    }

    /// Cria o frmTrackBarVolume (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmTrackBarVolume")
    }

    /// Cria mais um frmTrackBarVolume dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmTrackBarVolume`, `frmTrackBarVolume2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmTrackBarVolumeComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmTrackBarVolume")?;
        let name = ui.free_name_in(parent, "frmTrackBarVolume");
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

    /// Os componentes de uma instância do frmTrackBarVolume (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmTrackBarVolumeComponents> {
        ui.form_components(root)
    }

    /// O frmTrackBarVolume aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmTrackBarVolume, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmTrackBarVolume> {
        ui.form_instance(ui.find_path("frmTrackBarVolume")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmTrackBarVolume> {
        let form = ui.find_path("frmTrackBarVolume")?;
        ui.form_instance_mut(form)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblVolume" => Some(self.lblVolume),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }

    /// O TrackBar deste form com o nome (`None` se não há um TrackBar com ele).
    pub fn find_track_bar(&self, name: &str) -> Option<TrackBar> {
        match name {
            "tbVolume" => Some(self.tbVolume),
            _ => None,
        }
    }

    /// O TrackBar que disparou o evento (`None` se o `sender` não é um TrackBar deste form).
    pub fn sender_as_track_bar(&self, ui: &Ui, sender: ComponentId) -> Option<TrackBar> {
        self.find_track_bar(ui.name(sender)?)
    }
}
