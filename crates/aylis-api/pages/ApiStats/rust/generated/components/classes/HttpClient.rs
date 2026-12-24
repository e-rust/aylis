
/// Um HttpClient de um form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HttpClient {
    pub id: ComponentId,
}

impl Handle for HttpClient {
    fn id(&self) -> ComponentId {
        self.id
    }
}

/// Quem disparou um handler tipado (`sender: HttpClient`): só um HttpClient.
impl aylis::prelude::FromSender for HttpClient {
    fn from_sender(ui: &Ui, id: ComponentId) -> Option<Self> {
        (ui.class_name(id) == Some("HttpClient")).then_some(Self { id })
    }
}

impl HttpClient {
    pub fn base_url(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "base_url"))
    }
    pub fn set_base_url(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "base_url", Into::<String>::into(value))
    }
    pub fn headers(self, ui: &Ui) -> Vec<HttpHeader> {
        HttpHeader::list_from_text(&handles::text(ui, handles::read(ui, self.id, "headers")))
    }
    pub fn set_headers(self, ui: &mut Ui, value: &[HttpHeader]) {
        handles::write(ui, self.id, "headers", PropValue::String(HttpHeader::list_text(value)))
    }
    pub fn request_timeout(self, ui: &Ui) -> f64 {
        handles::read(ui, self.id, "request_timeout").and_then(|v| v.to_f64().ok()).unwrap_or_default()
    }
    pub fn set_request_timeout(self, ui: &mut Ui, value: f64) {
        handles::write(ui, self.id, "request_timeout", value)
    }
    pub fn connect_timeout(self, ui: &Ui) -> f64 {
        handles::read(ui, self.id, "connect_timeout").and_then(|v| v.to_f64().ok()).unwrap_or_default()
    }
    pub fn set_connect_timeout(self, ui: &mut Ui, value: f64) {
        handles::write(ui, self.id, "connect_timeout", value)
    }
    pub fn max_response_size(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "max_response_size").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_max_response_size(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "max_response_size", value)
    }
    pub fn max_redirects(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "max_redirects").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_max_redirects(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "max_redirects", value)
    }
    pub fn allow_http(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "allow_http").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_allow_http(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "allow_http", value)
    }
    pub fn cancel_on_close(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "cancel_on_close").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_cancel_on_close(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "cancel_on_close", value)
    }
    pub fn resume_downloads(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "resume_downloads").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_resume_downloads(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "resume_downloads", value)
    }
    pub fn proxy(self, ui: &Ui) -> aylis::prelude::HttpProxy {
        handles::read_enum::<aylis::prelude::HttpProxy>(ui, self.id, "proxy")
    }
    pub fn set_proxy(self, ui: &mut Ui, value: aylis::prelude::HttpProxy) {
        handles::write(ui, self.id, "proxy", PropValue::enum_value(value))
    }
    pub fn proxy_url(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "proxy_url"))
    }
    pub fn set_proxy_url(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "proxy_url", Into::<String>::into(value))
    }
    pub fn provider(self, ui: &Ui) -> Option<ComponentId> {
        handles::read_ref(ui, self.id, "provider")
    }
    pub fn set_provider(self, ui: &mut Ui, value: impl Into<handles::Ref>) {
        handles::write(ui, self.id, "provider", Into::<handles::Ref>::into(value))
    }
    pub fn on_response(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_response"))
    }
    pub fn set_on_response(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_response", Into::<String>::into(value))
    }
    pub fn on_error(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_error"))
    }
    pub fn set_on_error(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_error", Into::<String>::into(value))
    }
    pub fn on_progress(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_progress"))
    }
    pub fn set_on_progress(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_progress", Into::<String>::into(value))
    }
    pub fn busy(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "busy").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_busy(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "busy", value)
    }
    pub fn request(self, ui: &mut Ui, method: &str, url: &str, body: &str, headers: &str) -> Result<i64, String> {
        let v = handles::try_call(ui, self.id, "request", &[PropValue::String(method.to_string()), PropValue::String(url.to_string()), PropValue::String(body.to_string()), PropValue::String(headers.to_string())])?;
        Ok(v.to_i64().unwrap_or_default())
    }
    pub fn get(self, ui: &mut Ui, url: &str) -> Result<i64, String> {
        let v = handles::try_call(ui, self.id, "get", &[PropValue::String(url.to_string())])?;
        Ok(v.to_i64().unwrap_or_default())
    }
    pub fn post_json(self, ui: &mut Ui, url: &str, json: &str) -> Result<i64, String> {
        let v = handles::try_call(ui, self.id, "post_json", &[PropValue::String(url.to_string()), PropValue::String(json.to_string())])?;
        Ok(v.to_i64().unwrap_or_default())
    }
    pub fn download(self, ui: &mut Ui, url: &str, path: &str) -> Result<i64, String> {
        let v = handles::try_call(ui, self.id, "download", &[PropValue::String(url.to_string()), PropValue::String(path.to_string())])?;
        Ok(v.to_i64().unwrap_or_default())
    }
    pub fn build_url(self, ui: &mut Ui, url: &str, params: &str) -> Result<String, String> {
        let v = handles::try_call(ui, self.id, "build_url", &[PropValue::String(url.to_string()), PropValue::String(params.to_string())])?;
        Ok(handles::text(ui, Some(v)))
    }
    pub fn percent_encode(self, ui: &mut Ui, text: &str) -> Result<String, String> {
        let v = handles::try_call(ui, self.id, "percent_encode", &[PropValue::String(text.to_string())])?;
        Ok(handles::text(ui, Some(v)))
    }
    pub fn cancel(self, ui: &mut Ui, request: i64) -> Result<(), String> {
        handles::try_call(ui, self.id, "cancel", &[request.into()]).map(|_| ())
    }
    pub fn cancel_all(self, ui: &mut Ui) -> Result<(), String> {
        handles::try_call(ui, self.id, "cancel_all", &[]).map(|_| ())
    }
    pub fn set_http_user_agent(self, ui: &mut Ui, agent: &str) -> Result<(), String> {
        handles::try_call(ui, self.id, "set_http_user_agent", &[PropValue::String(agent.to_string())]).map(|_| ())
    }
    pub fn http_user_agent(self, ui: &mut Ui) -> Result<String, String> {
        let v = handles::try_call(ui, self.id, "http_user_agent", &[])?;
        Ok(handles::text(ui, Some(v)))
    }
}
