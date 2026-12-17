
/// Um Form de um form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Form {
    pub id: ComponentId,
}

impl Handle for Form {
    fn id(&self) -> ComponentId {
        self.id
    }
}

/// Quem disparou um handler tipado (`sender: Form`): só um Form.
impl aylis::prelude::FromSender for Form {
    fn from_sender(ui: &Ui, id: ComponentId) -> Option<Self> {
        (ui.class_name(id) == Some("Form")).then_some(Self { id })
    }
}

impl Form {
}
