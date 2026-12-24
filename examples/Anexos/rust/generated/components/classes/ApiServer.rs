
/// Um ApiServer de um form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApiServer {
    pub id: ComponentId,
}

impl Handle for ApiServer {
    fn id(&self) -> ComponentId {
        self.id
    }
}

/// Quem disparou um handler tipado (`sender: ApiServer`): só um ApiServer.
impl aylis::prelude::FromSender for ApiServer {
    fn from_sender(ui: &Ui, id: ComponentId) -> Option<Self> {
        (ui.class_name(id) == Some("ApiServer")).then_some(Self { id })
    }
}

impl ApiServer {
    pub fn active(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "active").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_active(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "active", value)
    }
    pub fn port(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "port").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_port(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "port", value)
    }
    pub fn allow_network(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "allow_network").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_allow_network(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "allow_network", value)
    }
    pub fn address(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "address"))
    }
    pub fn set_address(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "address", Into::<String>::into(value))
    }
    pub fn base_path(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "base_path"))
    }
    pub fn set_base_path(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "base_path", Into::<String>::into(value))
    }
    pub fn auth(self, ui: &Ui) -> aylis::prelude::ApiAuthModes {
        handles::read(ui, self.id, "auth").and_then(|v| <aylis::prelude::ApiAuthModes as aylis::core::prop::PropType>::from_value(v).ok()).unwrap_or_default()
    }
    pub fn set_auth(self, ui: &mut Ui, value: aylis::prelude::ApiAuthModes) {
        handles::write(ui, self.id, "auth", PropValue::from(value))
    }
    pub fn auth_handler(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "auth_handler"))
    }
    pub fn set_auth_handler(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "auth_handler", Into::<String>::into(value))
    }
    pub fn api_key_header(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "api_key_header"))
    }
    pub fn set_api_key_header(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "api_key_header", Into::<String>::into(value))
    }
    pub fn secret_env(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "secret_env"))
    }
    pub fn set_secret_env(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "secret_env", Into::<String>::into(value))
    }
    pub fn token_issuer(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "token_issuer"))
    }
    pub fn set_token_issuer(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "token_issuer", Into::<String>::into(value))
    }
    pub fn token_lifetime(self, ui: &Ui) -> f64 {
        handles::read(ui, self.id, "token_lifetime").and_then(|v| v.to_f64().ok()).unwrap_or_default()
    }
    pub fn set_token_lifetime(self, ui: &mut Ui, value: f64) {
        handles::write(ui, self.id, "token_lifetime", value)
    }
    pub fn session_lifetime(self, ui: &Ui) -> f64 {
        handles::read(ui, self.id, "session_lifetime").and_then(|v| v.to_f64().ok()).unwrap_or_default()
    }
    pub fn set_session_lifetime(self, ui: &mut Ui, value: f64) {
        handles::write(ui, self.id, "session_lifetime", value)
    }
    pub fn cors_origins(self, ui: &Ui) -> Vec<String> {
        handles::read_list(ui, self.id, "cors_origins")
    }
    pub fn set_cors_origins(self, ui: &mut Ui, value: &[impl AsRef<str>]) {
        handles::write(ui, self.id, "cors_origins", handles::list_value(value))
    }
    pub fn cors_headers(self, ui: &Ui) -> Vec<String> {
        handles::read_list(ui, self.id, "cors_headers")
    }
    pub fn set_cors_headers(self, ui: &mut Ui, value: &[impl AsRef<str>]) {
        handles::write(ui, self.id, "cors_headers", handles::list_value(value))
    }
    pub fn tls_cert(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "tls_cert"))
    }
    pub fn set_tls_cert(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "tls_cert", Into::<String>::into(value))
    }
    pub fn tls_key(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "tls_key"))
    }
    pub fn set_tls_key(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "tls_key", Into::<String>::into(value))
    }
    pub fn trusted_proxies(self, ui: &Ui) -> Vec<String> {
        handles::read_list(ui, self.id, "trusted_proxies")
    }
    pub fn set_trusted_proxies(self, ui: &mut Ui, value: &[impl AsRef<str>]) {
        handles::write(ui, self.id, "trusted_proxies", handles::list_value(value))
    }
    pub fn case_insensitive_paths(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "case_insensitive_paths").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_case_insensitive_paths(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "case_insensitive_paths", value)
    }
    pub fn case_insensitive_params(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "case_insensitive_params").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_case_insensitive_params(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "case_insensitive_params", value)
    }
    pub fn decode_slashes(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "decode_slashes").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_decode_slashes(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "decode_slashes", value)
    }
    pub fn max_body(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "max_body").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_max_body(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "max_body", value)
    }
    pub fn request_timeout(self, ui: &Ui) -> f64 {
        handles::read(ui, self.id, "request_timeout").and_then(|v| v.to_f64().ok()).unwrap_or_default()
    }
    pub fn set_request_timeout(self, ui: &mut Ui, value: f64) {
        handles::write(ui, self.id, "request_timeout", value)
    }
    pub fn max_connections(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "max_connections").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_max_connections(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "max_connections", value)
    }
    pub fn max_sockets(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "max_sockets").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_max_sockets(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "max_sockets", value)
    }
    pub fn sockets_per_user(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "sockets_per_user").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_sockets_per_user(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "sockets_per_user", value)
    }
    pub fn socket_ping(self, ui: &Ui) -> f64 {
        handles::read(ui, self.id, "socket_ping").and_then(|v| v.to_f64().ok()).unwrap_or_default()
    }
    pub fn set_socket_ping(self, ui: &mut Ui, value: f64) {
        handles::write(ui, self.id, "socket_ping", value)
    }
    pub fn workers(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "workers").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_workers(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "workers", value)
    }
    pub fn rate_limit(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "rate_limit").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_rate_limit(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "rate_limit", value)
    }
    pub fn cache_size(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "cache_size").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_cache_size(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "cache_size", value)
    }
    pub fn compression(self, ui: &Ui) -> aylis::prelude::ApiCompression {
        handles::read_enum::<aylis::prelude::ApiCompression>(ui, self.id, "compression")
    }
    pub fn set_compression(self, ui: &mut Ui, value: aylis::prelude::ApiCompression) {
        handles::write(ui, self.id, "compression", PropValue::enum_value(value))
    }
    pub fn compress_responses(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "compress_responses").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_compress_responses(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "compress_responses", value)
    }
    pub fn block_after(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "block_after").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_block_after(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "block_after", value)
    }
    pub fn block_window(self, ui: &Ui) -> f64 {
        handles::read(ui, self.id, "block_window").and_then(|v| v.to_f64().ok()).unwrap_or_default()
    }
    pub fn set_block_window(self, ui: &mut Ui, value: f64) {
        handles::write(ui, self.id, "block_window", value)
    }
    pub fn block_time(self, ui: &Ui) -> f64 {
        handles::read(ui, self.id, "block_time").and_then(|v| v.to_f64().ok()).unwrap_or_default()
    }
    pub fn set_block_time(self, ui: &mut Ui, value: f64) {
        handles::write(ui, self.id, "block_time", value)
    }
    pub fn health_path(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "health_path"))
    }
    pub fn set_health_path(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "health_path", Into::<String>::into(value))
    }
    pub fn metrics(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "metrics").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_metrics(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "metrics", value)
    }
    pub fn metrics_path(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "metrics_path"))
    }
    pub fn set_metrics_path(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "metrics_path", Into::<String>::into(value))
    }
    pub fn metrics_token_env(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "metrics_token_env"))
    }
    pub fn set_metrics_token_env(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "metrics_token_env", Into::<String>::into(value))
    }
    pub fn metrics_days(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "metrics_days").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_metrics_days(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "metrics_days", value)
    }
    pub fn database(self, ui: &Ui) -> Option<ComponentId> {
        handles::read_ref(ui, self.id, "database")
    }
    pub fn set_database(self, ui: &mut Ui, value: impl Into<handles::Ref>) {
        handles::write(ui, self.id, "database", Into::<handles::Ref>::into(value))
    }
    pub fn multi_instance(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "multi_instance").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_multi_instance(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "multi_instance", value)
    }
    pub fn title(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "title"))
    }
    pub fn set_title(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "title", Into::<String>::into(value))
    }
    pub fn version(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "version"))
    }
    pub fn set_version(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "version", Into::<String>::into(value))
    }
    pub fn description(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "description"))
    }
    pub fn set_description(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "description", Into::<String>::into(value))
    }
    pub fn on_error_response(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_error_response"))
    }
    pub fn set_on_error_response(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_error_response", Into::<String>::into(value))
    }
    pub fn error_schema(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "error_schema"))
    }
    pub fn set_error_schema(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "error_schema", Into::<String>::into(value))
    }
    pub fn docs(self, ui: &Ui) -> aylis::prelude::ApiDocs {
        handles::read_enum::<aylis::prelude::ApiDocs>(ui, self.id, "docs")
    }
    pub fn set_docs(self, ui: &mut Ui, value: aylis::prelude::ApiDocs) {
        handles::write(ui, self.id, "docs", PropValue::enum_value(value))
    }
    pub fn docs_path(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "docs_path"))
    }
    pub fn set_docs_path(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "docs_path", Into::<String>::into(value))
    }
    pub fn docs_page(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "docs_page"))
    }
    pub fn set_docs_page(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "docs_page", Into::<String>::into(value))
    }
    pub fn stats(self, ui: &Ui) -> aylis::prelude::ApiStats {
        handles::read_enum::<aylis::prelude::ApiStats>(ui, self.id, "stats")
    }
    pub fn set_stats(self, ui: &mut Ui, value: aylis::prelude::ApiStats) {
        handles::write(ui, self.id, "stats", PropValue::enum_value(value))
    }
    pub fn stats_path(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "stats_path"))
    }
    pub fn set_stats_path(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "stats_path", Into::<String>::into(value))
    }
    pub fn stats_page(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "stats_page"))
    }
    pub fn set_stats_page(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "stats_page", Into::<String>::into(value))
    }
    pub fn stats_file(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "stats_file"))
    }
    pub fn set_stats_file(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "stats_file", Into::<String>::into(value))
    }
    pub fn stats_days(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "stats_days").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_stats_days(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "stats_days", value)
    }
    pub fn stats_calls(self, ui: &Ui) -> i64 {
        handles::read(ui, self.id, "stats_calls").and_then(|v| v.to_i64().ok()).unwrap_or_default()
    }
    pub fn set_stats_calls(self, ui: &mut Ui, value: i64) {
        handles::write(ui, self.id, "stats_calls", value)
    }
    pub fn log(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "log").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_log(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "log", value)
    }
    pub fn on_request(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_request"))
    }
    pub fn set_on_request(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_request", Into::<String>::into(value))
    }
    pub fn on_error(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_error"))
    }
    pub fn set_on_error(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_error", Into::<String>::into(value))
    }
    pub fn on_block(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "on_block"))
    }
    pub fn set_on_block(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "on_block", Into::<String>::into(value))
    }
    pub fn url(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "url"))
    }
    pub fn set_url(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "url", Into::<String>::into(value))
    }
    pub fn docs_url(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "docs_url"))
    }
    pub fn set_docs_url(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "docs_url", Into::<String>::into(value))
    }
    pub fn stats_url(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "stats_url"))
    }
    pub fn set_stats_url(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "stats_url", Into::<String>::into(value))
    }
    pub fn running(self, ui: &Ui) -> bool {
        handles::read(ui, self.id, "running").and_then(|v| v.to_bool().ok()).unwrap_or_default()
    }
    pub fn set_running(self, ui: &mut Ui, value: bool) {
        handles::write(ui, self.id, "running", value)
    }
    pub fn last_error(self, ui: &Ui) -> String {
        handles::text(ui, handles::read(ui, self.id, "last_error"))
    }
    pub fn set_last_error(self, ui: &mut Ui, value: impl Into<String>) {
        handles::write(ui, self.id, "last_error", Into::<String>::into(value))
    }
    pub fn refresh_routes(self, ui: &mut Ui) -> Result<(), String> {
        handles::try_call(ui, self.id, "refresh_routes", &[]).map(|_| ())
    }
    pub fn blocked_addresses(self, ui: &mut Ui) -> Result<Vec<String>, String> {
        let v = handles::try_call(ui, self.id, "blocked_addresses", &[])?;
        Ok(v.to_list().unwrap_or_default())
    }
    pub fn unblock_address(self, ui: &mut Ui, address: &str) -> Result<bool, String> {
        let v = handles::try_call(ui, self.id, "unblock_address", &[PropValue::String(address.to_string())])?;
        Ok(v.to_bool().unwrap_or_default())
    }
}
