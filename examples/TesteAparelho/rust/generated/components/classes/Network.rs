
/// Um Network de um form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Network {
    pub id: ComponentId,
}

impl Handle for Network {
    fn id(&self) -> ComponentId {
        self.id
    }
}

/// Quem disparou um handler tipado (`sender: Network`): só um Network.
impl aylis::prelude::FromSender for Network {
    fn from_sender(ui: &Ui, id: ComponentId) -> Option<Self> {
        (ui.class_name(id) == Some("Network")).then_some(Self { id })
    }
}

impl Network {
    pub fn interval(self, ui: &Ui) -> f64 {
        handles::read(ui, self.id, "interval").and_then(|v| v.to_f64().ok()).unwrap_or_default()
    }
    pub fn set_interval(self, ui: &mut Ui, value: f64) {
        handles::write(ui, self.id, "interval", value)
    }
    pub fn on_change(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_change"))
    }
    pub fn set_on_change(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_change", Into::<String>::into(value))
    }
    pub fn connected(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "connected").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_connected(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "connected", value)
    }
    pub fn kind(self, ui: &Ui) -> aylis::prelude::NetworkKind {
        handles::read_enum::<aylis::prelude::NetworkKind>(ui, self.id, "kind")
    }
    pub fn set_kind(self, ui: &mut Ui, value: aylis::prelude::NetworkKind) {
        handles::write(ui, self.id, "kind", PropValue::enum_value(value))
    }
    pub fn state(self, ui: &Ui) -> aylis::prelude::NetworkState {
        handles::read_enum::<aylis::prelude::NetworkState>(ui, self.id, "state")
    }
    pub fn set_state(self, ui: &mut Ui, value: aylis::prelude::NetworkState) {
        handles::write(ui, self.id, "state", PropValue::enum_value(value))
    }
    pub fn available(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "available").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_available(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "available", value)
    }
}
