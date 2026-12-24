
/// Um ApiFiles de um form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApiFiles {
    pub id: ComponentId,
}

impl Handle for ApiFiles {
    fn id(&self) -> ComponentId {
        self.id
    }
}

/// Quem disparou um handler tipado (`sender: ApiFiles`): só um ApiFiles.
impl aylis::prelude::FromSender for ApiFiles {
    fn from_sender(ui: &Ui, id: ComponentId) -> Option<Self> {
        (ui.class_name(id) == Some("ApiFiles")).then_some(Self { id })
    }
}

impl ApiFiles {
    pub fn path(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "path"))
    }
    pub fn set_path(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "path", Into::<String>::into(value))
    }
    pub fn source(self, ui: &Ui) -> aylis::prelude::ApiFilesSource {
        handles::read_enum::<aylis::prelude::ApiFilesSource>(ui, self.id, "source")
    }
    pub fn set_source(self, ui: &mut Ui, value: aylis::prelude::ApiFilesSource) {
        handles::write(ui, self.id, "source", PropValue::enum_value(value))
    }
    pub fn folder(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "folder"))
    }
    pub fn set_folder(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "folder", Into::<String>::into(value))
    }
    pub fn index_page(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "index_page"))
    }
    pub fn set_index_page(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "index_page", Into::<String>::into(value))
    }
    pub fn single_page(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "single_page").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_single_page(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "single_page", value)
    }
    pub fn cache_browser(self, ui: &Ui) -> f64 {
        handles::read(ui, self.id, "cache_browser").and_then(|v| v.to_f64().ok()).unwrap_or_default()
    }
    pub fn set_cache_browser(self, ui: &mut Ui, value: f64) {
        handles::write(ui, self.id, "cache_browser", value)
    }
    pub fn content_security_policy(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "content_security_policy"))
    }
    pub fn set_content_security_policy(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "content_security_policy", Into::<String>::into(value))
    }
    pub fn enabled(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "enabled").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_enabled(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "enabled", value)
    }
    pub fn put_text(self, ui: &mut Ui, path: &str, content: &str) -> Result<(), String> {
        handles::try_call(ui, self.id, "put_text", &[PropValue::String(path.to_string()), PropValue::String(content.to_string())]).map(|_| ())
    }
    pub fn remove_file(self, ui: &mut Ui, path: &str) -> Result<bool, String> {
        let v = handles::try_call(ui, self.id, "remove_file", &[PropValue::String(path.to_string())])?;
        Ok(v.to_bool().unwrap_or_default())
    }
    pub fn clear_files(self, ui: &mut Ui) -> Result<(), String> {
        handles::try_call(ui, self.id, "clear_files", &[]).map(|_| ())
    }
}
