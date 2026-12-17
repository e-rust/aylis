
/// Um DataModule de um form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DataModule {
    pub id: ComponentId,
}

impl Handle for DataModule {
    fn id(&self) -> ComponentId {
        self.id
    }
}

/// Quem disparou um handler tipado (`sender: DataModule`): só um DataModule.
impl aylis::prelude::FromSender for DataModule {
    fn from_sender(ui: &Ui, id: ComponentId) -> Option<Self> {
        (ui.class_name(id) == Some("DataModule")).then_some(Self { id })
    }
}

impl DataModule {
    pub fn tag(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "tag").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_tag(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "tag", value)
    }
    pub fn on_create(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_create"))
    }
    pub fn set_on_create(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_create", Into::<String>::into(value))
    }
}
