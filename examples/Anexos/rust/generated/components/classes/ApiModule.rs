
/// Um ApiModule de um form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApiModule {
    pub id: ComponentId,
}

impl Handle for ApiModule {
    fn id(&self) -> ComponentId {
        self.id
    }
}

/// Quem disparou um handler tipado (`sender: ApiModule`): só um ApiModule.
impl aylis::prelude::FromSender for ApiModule {
    fn from_sender(ui: &Ui, id: ComponentId) -> Option<Self> {
        (ui.class_name(id) == Some("ApiModule")).then_some(Self { id })
    }
}

impl ApiModule {
    pub fn title(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "title"))
    }
    pub fn set_title(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "title", Into::<String>::into(value))
    }
    pub fn path(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "path"))
    }
    pub fn set_path(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "path", Into::<String>::into(value))
    }
    pub fn description(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "description"))
    }
    pub fn set_description(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "description", Into::<String>::into(value))
    }
    pub fn enabled(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "enabled").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_enabled(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "enabled", value)
    }
    pub fn case_insensitive_paths(self, ui: &Ui) -> aylis::prelude::ApiInherit {
        handles::read_enum::<aylis::prelude::ApiInherit>(ui, self.id, "case_insensitive_paths")
    }
    pub fn set_case_insensitive_paths(self, ui: &mut Ui, value: aylis::prelude::ApiInherit) {
        handles::write(ui, self.id, "case_insensitive_paths", PropValue::enum_value(value))
    }
    pub fn case_insensitive_params(self, ui: &Ui) -> aylis::prelude::ApiInherit {
        handles::read_enum::<aylis::prelude::ApiInherit>(ui, self.id, "case_insensitive_params")
    }
    pub fn set_case_insensitive_params(self, ui: &mut Ui, value: aylis::prelude::ApiInherit) {
        handles::write(ui, self.id, "case_insensitive_params", PropValue::enum_value(value))
    }
    pub fn compression(self, ui: &Ui) -> aylis::prelude::ApiCompressionChoice {
        handles::read_enum::<aylis::prelude::ApiCompressionChoice>(ui, self.id, "compression")
    }
    pub fn set_compression(self, ui: &mut Ui, value: aylis::prelude::ApiCompressionChoice) {
        handles::write(ui, self.id, "compression", PropValue::enum_value(value))
    }
    pub fn compress_responses(self, ui: &Ui) -> aylis::prelude::ApiInherit {
        handles::read_enum::<aylis::prelude::ApiInherit>(ui, self.id, "compress_responses")
    }
    pub fn set_compress_responses(self, ui: &mut Ui, value: aylis::prelude::ApiInherit) {
        handles::write(ui, self.id, "compress_responses", PropValue::enum_value(value))
    }
}
