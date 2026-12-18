
/// Um ChartSync de um form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChartSync {
    pub id: ComponentId,
}

impl Handle for ChartSync {
    fn id(&self) -> ComponentId {
        self.id
    }
}

/// Quem disparou um handler tipado (`sender: ChartSync`): só um ChartSync.
impl aylis::prelude::FromSender for ChartSync {
    fn from_sender(ui: &Ui, id: ComponentId) -> Option<Self> {
        (ui.class_name(id) == Some("ChartSync")).then_some(Self { id })
    }
}

impl ChartSync {
    pub fn on_sync(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_sync"))
    }
    pub fn set_on_sync(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_sync", Into::<String>::into(value))
    }
    pub fn cursor(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "cursor"))
    }
    pub fn set_cursor(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "cursor", Into::<String>::into(value))
    }
    pub fn range(self, ui: &Ui) -> Option<SyncRange> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(&handles::text(ui, handles::read(ui, self.id, "range"))).ok().filter(|j| j.is_object()).map(|j| SyncRange::from_json(&j))
    }
    pub fn set_range(self, ui: &mut Ui, value: Option<SyncRange>) {
        handles::write(ui, self.id, "range", PropValue::String(value.map(|r| r.to_json().to_string()).unwrap_or_default()))
    }
}
