
/// Um Column de um form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Column {
    pub id: ComponentId,
}

impl Handle for Column {
    fn id(&self) -> ComponentId {
        self.id
    }
}

/// Quem disparou um handler tipado (`sender: Column`): só um Column.
impl aylis::prelude::FromSender for Column {
    fn from_sender(ui: &Ui, id: ComponentId) -> Option<Self> {
        (ui.class_name(id) == Some("Column")).then_some(Self { id })
    }
}

impl Column {
    pub fn field_name(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "field_name"))
    }
    pub fn set_field_name(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "field_name", Into::<String>::into(value))
    }
    pub fn title(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "title"))
    }
    pub fn set_title(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "title", Into::<String>::into(value))
    }
    pub fn hint(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "hint"))
    }
    pub fn set_hint(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "hint", Into::<String>::into(value))
    }
    pub fn width(self, ui: &Ui) -> f64 {
        handles::read(ui, self.id, "width").and_then(|v| v.to_f64().ok()).unwrap_or_default()
    }
    pub fn set_width(self, ui: &mut Ui, value: f64) {
        handles::write(ui, self.id, "width", value)
    }
    pub fn alignment(self, ui: &Ui) -> aylis::prelude::TextAlign {
        handles::read_enum::<aylis::prelude::TextAlign>(ui, self.id, "alignment")
    }
    pub fn set_alignment(self, ui: &mut Ui, value: aylis::prelude::TextAlign) {
        handles::write(ui, self.id, "alignment", PropValue::enum_value(value))
    }
    pub fn color(self, ui: &Ui) -> aylis::prelude::Color {
        handles::read(ui, self.id, "color").and_then(|v| v.to_color().ok()).unwrap_or_default()
    }
    pub fn set_color(self, ui: &mut Ui, value: impl Into<handles::ColorRef>) {
        handles::write(ui, self.id, "color", Into::<handles::ColorRef>::into(value))
    }
    pub fn text_color(self, ui: &Ui) -> aylis::prelude::Color {
        handles::read(ui, self.id, "text_color").and_then(|v| v.to_color().ok()).unwrap_or_default()
    }
    pub fn set_text_color(self, ui: &mut Ui, value: impl Into<handles::ColorRef>) {
        handles::write(ui, self.id, "text_color", Into::<handles::ColorRef>::into(value))
    }
    pub fn visible(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "visible").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_visible(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "visible", value)
    }
    pub fn read_only(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "read_only").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_read_only(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "read_only", value)
    }
    pub fn kind(self, ui: &Ui) -> aylis::prelude::ColumnKind {
        handles::read_enum::<aylis::prelude::ColumnKind>(ui, self.id, "kind")
    }
    pub fn set_kind(self, ui: &mut Ui, value: aylis::prelude::ColumnKind) {
        handles::write(ui, self.id, "kind", PropValue::enum_value(value))
    }
}
