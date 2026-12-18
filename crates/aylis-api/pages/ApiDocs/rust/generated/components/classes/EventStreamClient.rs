
/// Um EventStreamClient de um form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventStreamClient {
    pub id: ComponentId,
}

impl Handle for EventStreamClient {
    fn id(&self) -> ComponentId {
        self.id
    }
}

/// Quem disparou um handler tipado (`sender: EventStreamClient`): só um EventStreamClient.
impl aylis::prelude::FromSender for EventStreamClient {
    fn from_sender(ui: &Ui, id: ComponentId) -> Option<Self> {
        (ui.class_name(id) == Some("EventStreamClient")).then_some(Self { id })
    }
}

impl EventStreamClient {
    pub fn url(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "url"))
    }
    pub fn set_url(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "url", Into::<String>::into(value))
    }
    pub fn http_client(self, ui: &Ui) -> Option<ComponentId> {
        handles::read_ref(ui, self.id, "http_client")
    }
    pub fn set_http_client(self, ui: &mut Ui, value: impl Into<handles::Ref>) {
        handles::write(ui, self.id, "http_client", Into::<handles::Ref>::into(value))
    }
    pub fn headers(self, ui: &Ui) -> Vec<HttpHeader> {
        HttpHeader::list_from_text(&handles::text(ui, handles::read(ui, self.id, "headers")))
    }
    pub fn set_headers(self, ui: &mut Ui, value: &[HttpHeader]) {
        handles::write(ui, self.id, "headers", PropValue::String(HttpHeader::list_text(value)))
    }
    pub fn active(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "active").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_active(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "active", value)
    }
    pub fn auto_reconnect(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "auto_reconnect").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_auto_reconnect(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "auto_reconnect", value)
    }
    pub fn reconnect_delay(self, ui: &Ui) -> f64 {
        handles::read(ui, self.id, "reconnect_delay").and_then(|v| v.to_f64().ok()).unwrap_or_default()
    }
    pub fn set_reconnect_delay(self, ui: &mut Ui, value: f64) {
        handles::write(ui, self.id, "reconnect_delay", value)
    }
    pub fn reconnect_max_delay(self, ui: &Ui) -> f64 {
        handles::read(ui, self.id, "reconnect_max_delay").and_then(|v| v.to_f64().ok()).unwrap_or_default()
    }
    pub fn set_reconnect_max_delay(self, ui: &mut Ui, value: f64) {
        handles::write(ui, self.id, "reconnect_max_delay", value)
    }
    pub fn connect_timeout(self, ui: &Ui) -> f64 {
        handles::read(ui, self.id, "connect_timeout").and_then(|v| v.to_f64().ok()).unwrap_or_default()
    }
    pub fn set_connect_timeout(self, ui: &mut Ui, value: f64) {
        handles::write(ui, self.id, "connect_timeout", value)
    }
    pub fn idle_timeout(self, ui: &Ui) -> f64 {
        handles::read(ui, self.id, "idle_timeout").and_then(|v| v.to_f64().ok()).unwrap_or_default()
    }
    pub fn set_idle_timeout(self, ui: &mut Ui, value: f64) {
        handles::write(ui, self.id, "idle_timeout", value)
    }
    pub fn max_message_size(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "max_message_size").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_max_message_size(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "max_message_size", value)
    }
    pub fn allow_http(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "allow_http").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_allow_http(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "allow_http", value)
    }
    pub fn last_event_id(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "last_event_id"))
    }
    pub fn set_last_event_id(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "last_event_id", Into::<String>::into(value))
    }
    pub fn on_open(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_open"))
    }
    pub fn set_on_open(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_open", Into::<String>::into(value))
    }
    pub fn on_event(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_event"))
    }
    pub fn set_on_event(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_event", Into::<String>::into(value))
    }
    pub fn on_close(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_close"))
    }
    pub fn set_on_close(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_close", Into::<String>::into(value))
    }
    pub fn on_error(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_error"))
    }
    pub fn set_on_error(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_error", Into::<String>::into(value))
    }
    pub fn connected(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "connected").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_connected(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "connected", value)
    }
    pub fn connect(self, ui: &mut Ui) -> Result<(), String> {
        handles::try_call(ui, self.id, "connect", &[]).map(|_| ())
    }
    pub fn disconnect(self, ui: &mut Ui) -> Result<(), String> {
        handles::try_call(ui, self.id, "disconnect", &[]).map(|_| ())
    }
}
