
/// Um ApiRoute de um form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApiRoute {
    pub id: ComponentId,
}

impl Handle for ApiRoute {
    fn id(&self) -> ComponentId {
        self.id
    }
}

/// Quem disparou um handler tipado (`sender: ApiRoute`): só um ApiRoute.
impl aylis::prelude::FromSender for ApiRoute {
    fn from_sender(ui: &Ui, id: ComponentId) -> Option<Self> {
        (ui.class_name(id) == Some("ApiRoute")).then_some(Self { id })
    }
}

impl ApiRoute {
    pub fn kind(self, ui: &Ui) -> aylis::prelude::ApiRouteKind {
        handles::read_enum::<aylis::prelude::ApiRouteKind>(ui, self.id, "kind")
    }
    pub fn set_kind(self, ui: &mut Ui, value: aylis::prelude::ApiRouteKind) {
        handles::write(ui, self.id, "kind", PropValue::enum_value(value))
    }
    pub fn methods(self, ui: &Ui) -> aylis::prelude::ApiMethods {
        handles::read(ui, self.id, "methods").and_then(|v| <aylis::prelude::ApiMethods as aylis::core::prop::PropType>::from_value(v).ok()).unwrap_or_default()
    }
    pub fn set_methods(self, ui: &mut Ui, value: aylis::prelude::ApiMethods) {
        handles::write(ui, self.id, "methods", PropValue::from(value))
    }
    pub fn path(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "path"))
    }
    pub fn set_path(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "path", Into::<String>::into(value))
    }
    pub fn access(self, ui: &Ui) -> aylis::prelude::ApiAccess {
        handles::read_enum::<aylis::prelude::ApiAccess>(ui, self.id, "access")
    }
    pub fn set_access(self, ui: &mut Ui, value: aylis::prelude::ApiAccess) {
        handles::write(ui, self.id, "access", PropValue::enum_value(value))
    }
    pub fn permission(self, ui: &Ui) -> Vec<String> {
        handles::read_list(ui, self.id, "permission")
    }
    pub fn set_permission(self, ui: &mut Ui, value: &[impl AsRef<str>]) {
        handles::write(ui, self.id, "permission", handles::list_value(value))
    }
    pub fn handler(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "handler"))
    }
    pub fn set_handler(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "handler", Into::<String>::into(value))
    }
    pub fn summary(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "summary"))
    }
    pub fn set_summary(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "summary", Into::<String>::into(value))
    }
    pub fn description(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "description"))
    }
    pub fn set_description(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "description", Into::<String>::into(value))
    }
    pub fn replies(self, ui: &Ui) -> Vec<ApiReply> {
        ApiReply::list_from_text(&handles::text(ui, handles::read(ui, self.id, "replies")))
    }
    pub fn set_replies(self, ui: &mut Ui, value: &[ApiReply]) {
        handles::write(ui, self.id, "replies", PropValue::String(ApiReply::list_text(value)))
    }
    pub fn deprecated(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "deprecated").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_deprecated(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "deprecated", value)
    }
    pub fn params(self, ui: &Ui) -> Vec<ApiParam> {
        ApiParam::list_from_text(&handles::text(ui, handles::read(ui, self.id, "params")))
    }
    pub fn set_params(self, ui: &mut Ui, value: &[ApiParam]) {
        handles::write(ui, self.id, "params", PropValue::String(ApiParam::list_text(value)))
    }
    pub fn rules(self, ui: &Ui) -> Vec<ApiRule> {
        ApiRule::list_from_text(&handles::text(ui, handles::read(ui, self.id, "rules")))
    }
    pub fn set_rules(self, ui: &mut Ui, value: &[ApiRule]) {
        handles::write(ui, self.id, "rules", PropValue::String(ApiRule::list_text(value)))
    }
    pub fn stream_body(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "stream_body").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_stream_body(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "stream_body", value)
    }
    pub fn max_body(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "max_body").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_max_body(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "max_body", value)
    }
    pub fn max_concurrent(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "max_concurrent").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_max_concurrent(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "max_concurrent", value)
    }
    pub fn lock_by(self, ui: &Ui) -> Vec<String> {
        handles::read_list(ui, self.id, "lock_by")
    }
    pub fn set_lock_by(self, ui: &mut Ui, value: &[impl AsRef<str>]) {
        handles::write(ui, self.id, "lock_by", handles::list_value(value))
    }
    pub fn lock_name(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "lock_name"))
    }
    pub fn set_lock_name(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "lock_name", Into::<String>::into(value))
    }
    pub fn when_busy(self, ui: &Ui) -> aylis::prelude::ApiBusy {
        handles::read_enum::<aylis::prelude::ApiBusy>(ui, self.id, "when_busy")
    }
    pub fn set_when_busy(self, ui: &mut Ui, value: aylis::prelude::ApiBusy) {
        handles::write(ui, self.id, "when_busy", PropValue::enum_value(value))
    }
    pub fn rate_limit(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "rate_limit").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_rate_limit(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "rate_limit", value)
    }
    pub fn rate_by(self, ui: &Ui) -> aylis::prelude::ApiRateBy {
        handles::read_enum::<aylis::prelude::ApiRateBy>(ui, self.id, "rate_by")
    }
    pub fn set_rate_by(self, ui: &mut Ui, value: aylis::prelude::ApiRateBy) {
        handles::write(ui, self.id, "rate_by", PropValue::enum_value(value))
    }
    pub fn repeat(self, ui: &Ui) -> aylis::prelude::ApiRepeat {
        handles::read_enum::<aylis::prelude::ApiRepeat>(ui, self.id, "repeat")
    }
    pub fn set_repeat(self, ui: &mut Ui, value: aylis::prelude::ApiRepeat) {
        handles::write(ui, self.id, "repeat", PropValue::enum_value(value))
    }
    pub fn repeat_window(self, ui: &Ui) -> f64 {
        handles::read(ui, self.id, "repeat_window").and_then(|v| v.to_f64().ok()).unwrap_or_default()
    }
    pub fn set_repeat_window(self, ui: &mut Ui, value: f64) {
        handles::write(ui, self.id, "repeat_window", value)
    }
    pub fn cache_time(self, ui: &Ui) -> f64 {
        handles::read(ui, self.id, "cache_time").and_then(|v| v.to_f64().ok()).unwrap_or_default()
    }
    pub fn set_cache_time(self, ui: &mut Ui, value: f64) {
        handles::write(ui, self.id, "cache_time", value)
    }
    pub fn cache_by(self, ui: &Ui) -> aylis::prelude::ApiCacheBy {
        handles::read_enum::<aylis::prelude::ApiCacheBy>(ui, self.id, "cache_by")
    }
    pub fn set_cache_by(self, ui: &mut Ui, value: aylis::prelude::ApiCacheBy) {
        handles::write(ui, self.id, "cache_by", PropValue::enum_value(value))
    }
    pub fn cache_names(self, ui: &Ui) -> Vec<String> {
        handles::read_list(ui, self.id, "cache_names")
    }
    pub fn set_cache_names(self, ui: &mut Ui, value: &[impl AsRef<str>]) {
        handles::write(ui, self.id, "cache_names", handles::list_value(value))
    }
    pub fn cache_browser(self, ui: &Ui) -> f64 {
        handles::read(ui, self.id, "cache_browser").and_then(|v| v.to_f64().ok()).unwrap_or_default()
    }
    pub fn set_cache_browser(self, ui: &mut Ui, value: f64) {
        handles::write(ui, self.id, "cache_browser", value)
    }
    pub fn cache_clear(self, ui: &Ui) -> Vec<String> {
        handles::read_list(ui, self.id, "cache_clear")
    }
    pub fn set_cache_clear(self, ui: &mut Ui, value: &[impl AsRef<str>]) {
        handles::write(ui, self.id, "cache_clear", handles::list_value(value))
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
    pub fn enabled(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "enabled").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_enabled(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "enabled", value)
    }
}
