
/// Um WebSocketClient de um form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WebSocketClient {
    pub id: ComponentId,
}

impl Handle for WebSocketClient {
    fn id(&self) -> ComponentId {
        self.id
    }
}

/// Quem disparou um handler tipado (`sender: WebSocketClient`): só um WebSocketClient.
impl aylis::prelude::FromSender for WebSocketClient {
    fn from_sender(ui: &Ui, id: ComponentId) -> Option<Self> {
        (ui.class_name(id) == Some("WebSocketClient")).then_some(Self { id })
    }
}

impl WebSocketClient {
    pub fn url(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "url"))
    }
    pub fn set_url(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "url", Into::<String>::into(value))
    }
    pub fn protocols(self, ui: &Ui) -> Vec<String> {
        handles::read_list(ui, self.id, "protocols")
    }
    pub fn set_protocols(self, ui: &mut Ui, value: &[impl AsRef<str>]) {
        handles::write(ui, self.id, "protocols", handles::list_value(value))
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
    pub fn max_message_size(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "max_message_size").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_max_message_size(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "max_message_size", value)
    }
    pub fn allow_insecure(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "allow_insecure").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_allow_insecure(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "allow_insecure", value)
    }
    pub fn provider(self, ui: &Ui) -> Option<ComponentId> {
        handles::read_ref(ui, self.id, "provider")
    }
    pub fn set_provider(self, ui: &mut Ui, value: impl Into<handles::Ref>) {
        handles::write(ui, self.id, "provider", Into::<handles::Ref>::into(value))
    }
    pub fn on_open(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_open"))
    }
    pub fn set_on_open(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_open", Into::<String>::into(value))
    }
    pub fn on_message(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_message"))
    }
    pub fn set_on_message(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_message", Into::<String>::into(value))
    }
    pub fn on_binary(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_binary"))
    }
    pub fn set_on_binary(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_binary", Into::<String>::into(value))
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
    pub fn send(self, ui: &mut Ui, text: &str) -> Result<bool, String> {
        let v = handles::try_call(ui, self.id, "send", &[PropValue::String(text.to_string())])?;
        Ok(v.to_bool().unwrap_or_default())
    }
    pub fn send_binary(self, ui: &mut Ui, base64: &str) -> Result<bool, String> {
        let v = handles::try_call(ui, self.id, "send_binary", &[PropValue::String(base64.to_string())])?;
        Ok(v.to_bool().unwrap_or_default())
    }
}
