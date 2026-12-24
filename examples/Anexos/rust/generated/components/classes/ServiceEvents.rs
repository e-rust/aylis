
/// Um ServiceEvents de um form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServiceEvents {
    pub id: ComponentId,
}

impl Handle for ServiceEvents {
    fn id(&self) -> ComponentId {
        self.id
    }
}

/// Quem disparou um handler tipado (`sender: ServiceEvents`): só um ServiceEvents.
impl aylis::prelude::FromSender for ServiceEvents {
    fn from_sender(ui: &Ui, id: ComponentId) -> Option<Self> {
        (ui.class_name(id) == Some("ServiceEvents")).then_some(Self { id })
    }
}

impl ServiceEvents {
    pub fn tag(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "tag").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_tag(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "tag", value)
    }
    pub fn allow_pause(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "allow_pause").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_allow_pause(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "allow_pause", value)
    }
    pub fn on_start(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_start"))
    }
    pub fn set_on_start(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_start", Into::<String>::into(value))
    }
    pub fn on_stop(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_stop"))
    }
    pub fn set_on_stop(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_stop", Into::<String>::into(value))
    }
    pub fn on_pause(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_pause"))
    }
    pub fn set_on_pause(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_pause", Into::<String>::into(value))
    }
    pub fn on_continue(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_continue"))
    }
    pub fn set_on_continue(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_continue", Into::<String>::into(value))
    }
    pub fn on_session_change(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_session_change"))
    }
    pub fn set_on_session_change(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_session_change", Into::<String>::into(value))
    }
}
