//! O que um handler de rota recebe e devolve.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::io::{Cursor, Read, Seek};
use std::path::Path;
use std::sync::{Arc, Mutex, RwLock};

use aylis_core::messages::{t, tf};
use aylis_core::{Date, Poster, Ui};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::sessions::{ApiSessionStore, TokenMaker};

/// Quem fez o pedido.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ApiUser {
    /// O identificador (no JWT, o `sub`).
    pub id: String,
    pub permissions: Vec<String>,
    /// O que mais o token trouxer (a empresa, o nome).
    pub claims: Map<String, Value>,
}

impl ApiUser {
    pub fn new(id: impl Into<String>, permissions: &[&str]) -> Self {
        Self { id: id.into(), permissions: permissions.iter().map(|p| p.to_string()).collect(), claims: Map::new() }
    }

    /// Acrescenta um dado ao token (`with("empresa", 3)`).
    pub fn with(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.claims.insert(name.to_string(), value.into());
        self
    }

    pub fn can(&self, permission: &str) -> bool {
        self.permissions.iter().any(|p| p == permission)
    }
}

/// O que o pedido trouxe para se identificar (o `auth_handler` confere).
#[derive(Clone, PartialEq)]
pub enum ApiCredentials {
    /// O JWT já conferido (assinatura e validade): o app ainda pode recusar ou trocar as
    /// permissões.
    Token(ApiUser),
    /// O token de um provedor externo, já conferido: o nome do [`ApiOpenId`](crate::ApiOpenId) e quem
    /// é. O lugar de procurar o usuário no seu banco e dar as permissões dele.
    OpenId { provider: String, user: ApiUser },
    ApiKey(String),
    Basic { user: String, password: String },
    /// O modo `custom`, com um pedido sem nenhuma das outras: leia-o pelo contexto.
    Custom,
}

/// Sem a chave nem a senha: um `{:?}` num log não pode mostrá-las.
impl std::fmt::Debug for ApiCredentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Token(user) => write!(f, "Token({})", user.id),
            Self::OpenId { provider, user } => write!(f, "OpenId({provider}, {})", user.id),
            Self::ApiKey(_) => f.write_str("ApiKey(*)"),
            Self::Basic { user, .. } => write!(f, "Basic({user}, *)"),
            Self::Custom => f.write_str("Custom"),
        }
    }
}

/// Um erro de rota: o status e a mensagem que vão ao cliente (`application/problem+json`).
///
/// Um `String` (o `?` de uma função do app) vira um 500 sem a mensagem: ela vai só para o log, e
/// não para quem chama, que veria o texto de um erro do banco.
#[derive(Clone, Debug, PartialEq)]
pub struct ApiError {
    pub status: u16,
    pub message: String,
    /// O que está errado em cada parâmetro.
    pub fields: Vec<ApiFieldError>,
    /// O detalhe que só vai para o log.
    pub detail: String,
    /// Em quantos segundos vale tentar de novo (o `Retry-After`).
    pub retry_after: Option<u32>,
    /// Os cabeçalhos que vão com a resposta (o `Allow` do 405).
    pub headers: Vec<(String, String)>,
    /// Veio do handler da rota (o `Err` dele), e não da conferência do Aylis.
    pub from_handler: bool,
}

/// O que está errado num parâmetro: o nome, a mensagem e a regra que falhou.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ApiFieldError {
    /// O nome do parâmetro (`cliente.nome`, `itens[2].qtd`); numa regra entre parâmetros, os
    /// grupos dela (`cpf;cnpj`).
    pub field: String,
    pub message: String,
    /// A regra: `required`, `kind` (o tipo), `min`, `max`, `values` (os valores aceitos),
    /// `together` (os que vão juntos) ou `rule` (uma regra entre os parâmetros). Vazio: do app
    /// ([`ApiError::invalid`]).
    pub rule: String,
}

impl ApiError {
    pub fn new(status: u16, message: impl Into<String>) -> Self {
        Self { status, message: message.into(), fields: Vec::new(), detail: String::new(), retry_after: None, headers: Vec::new(), from_handler: false }
    }

    /// O tipo do erro, para o `on_error_response` do `ApiServer` escolher o formato: `validation`
    /// (os parâmetros, com os [`fields`](Self::fields)), `bad_request`, `unauthorized`, `forbidden`,
    /// `not_found`, `method_not_allowed`, `conflict`, `too_large`, `unsupported_media_type`,
    /// `too_many_requests`, `internal`, `not_implemented`, `unavailable`, `timeout` ou `other`.
    pub fn kind(&self) -> &'static str {
        match self.status {
            400 if !self.fields.is_empty() => "validation",
            400 => "bad_request",
            401 => "unauthorized",
            403 => "forbidden",
            404 => "not_found",
            405 => "method_not_allowed",
            409 => "conflict",
            413 => "too_large",
            415 => "unsupported_media_type",
            429 => "too_many_requests",
            500 => "internal",
            501 => "not_implemented",
            503 => "unavailable",
            504 => "timeout",
            _ => "other",
        }
    }

    /// Com um cabeçalho a mais na resposta.
    pub fn with_header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.push((name.to_ascii_lowercase(), value.into()));
        self
    }

    /// 400: o pedido está errado.
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(400, message)
    }

    /// 400 com o que está errado num parâmetro.
    pub fn invalid(field: &str, message: impl Into<String>) -> Self {
        Self { fields: vec![ApiFieldError { field: field.to_string(), message: message.into(), rule: String::new() }], ..Self::new(400, t("Parâmetros inválidos")) }
    }

    /// 401: falta se identificar.
    pub fn unauthorized() -> Self {
        Self::new(401, t("Autenticação necessária"))
    }

    /// 503: algo de que a API depende está fora do ar; tentar de novo adianta.
    pub fn unavailable(detail: impl std::fmt::Display) -> Self {
        Self { detail: detail.to_string(), ..Self::new(503, t("Serviço indisponível no momento")) }
    }

    /// 403: identificado, mas sem permissão.
    pub fn forbidden() -> Self {
        Self::new(403, t("Sem permissão para esta operação"))
    }

    /// 404 (`not_found("Cliente")` → "Cliente: não encontrado").
    pub fn not_found(what: &str) -> Self {
        Self::new(404, if what.is_empty() { t("Não encontrado") } else { tf("{0}: não encontrado", &[&what]) })
    }

    /// 409: conflito com o que já existe.
    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(409, message)
    }

    /// 500: o detalhe vai só para o log.
    pub fn internal(detail: impl std::fmt::Display) -> Self {
        Self { detail: detail.to_string(), ..Self::new(500, t("Erro interno do servidor")) }
    }

    /// 501: a rota existe e ainda não foi escrita.
    pub fn not_implemented() -> Self {
        Self::new(501, t("Rota ainda não implementada"))
    }

    /// A resposta que vai ao cliente.
    pub fn response(&self) -> ApiResponse {
        let mut body = json!({ "status": self.status, "title": self.message });
        if !self.fields.is_empty() {
            body["errors"] = self.fields.iter().map(|f| json!({ "field": f.field, "message": f.message })).collect();
        }
        let r = ApiResponse { status: self.status, headers: vec![("content-type".into(), "application/problem+json".into())], body: body.to_string().into_bytes(), source: None };
        self.protocol_headers(r)
    }

    /// Os cabeçalhos do protocolo (o `Retry-After` e os de [`headers`](Self::headers)) na
    /// resposta `r`, a não ser que ela já os tenha: valem também para a do `on_error_response`.
    pub(crate) fn protocol_headers(&self, mut r: ApiResponse) -> ApiResponse {
        let has = |r: &ApiResponse, name: &str| r.headers.iter().any(|(n, _)| n.eq_ignore_ascii_case(name));
        if let Some(seconds) = self.retry_after.filter(|_| !has(&r, "retry-after")) {
            r = r.with_header("retry-after", seconds.to_string());
        }
        for (name, value) in &self.headers {
            if !has(&r, name) {
                r = r.with_header(name, value.clone());
            }
        }
        r
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.status, if self.detail.is_empty() { &self.message } else { &self.detail })
    }
}

impl std::error::Error for ApiError {}

impl From<String> for ApiError {
    fn from(detail: String) -> Self {
        Self::internal(detail)
    }
}

impl From<&str> for ApiError {
    fn from(detail: &str) -> Self {
        Self::internal(detail)
    }
}

/// O erro do banco. Para quem chama, só o que serve para agir: 503 (fora do ar, ocupado ou desfeito
/// por outro ao mesmo tempo: tente de novo) ou 409 (já existe, está ligado a outro cadastro). O
/// resto é um 500. O texto do banco vai só para o log: para mostrar o de uma trigger, use o
/// [`DbError::raised`](aylis_db::DbError::raised).
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
impl From<aylis_db::DbError> for ApiError {
    fn from(e: aylis_db::DbError) -> Self {
        use aylis_db::DbErrorKind::{Busy, Conflict, Connection, Duplicate, ForeignKey};
        match e.kind {
            Connection | Busy | Conflict => Self { retry_after: Some(1), ..Self::unavailable(e) },
            Duplicate => Self { detail: e.to_string(), ..Self::conflict(t("Já existe um cadastro igual")) },
            ForeignKey => Self { detail: e.to_string(), ..Self::conflict(t("O cadastro está ligado a outro")) },
            _ => Self::internal(e),
        }
    }
}

/// O erro de ler ou gravar um arquivo: um 500 (o detalhe só no log), ou o do próprio pedido quando
/// foi o [`ApiContext::reader`] que recusou (o limite, o cliente que parou).
impl From<std::io::Error> for ApiError {
    fn from(e: std::io::Error) -> Self {
        match e.get_ref().and_then(|inner| inner.downcast_ref::<ApiError>()) {
            Some(own) => own.clone(),
            None => Self::internal(e),
        }
    }
}

/// Um conteúdo que se lê de qualquer ponto (um arquivo).
pub(crate) trait ReadSeek: Read + Seek + Send {}
impl<T: Read + Seek + Send> ReadSeek for T {}

/// O corpo lido aos pedaços, enquanto vai para a rede.
#[cfg_attr(not(all(feature = "server", not(target_arch = "wasm32"))), allow(dead_code))]
pub(crate) enum Source {
    /// Com o tamanho e de qualquer ponto: atende pedidos de parte do arquivo (`Range`).
    Seek(Box<dyn ReadSeek>, u64),
    /// Em sequência; sem o tamanho, vai em blocos (`chunked`).
    Read(Box<dyn Read + Send>, Option<u64>),
    /// Um corpo na memória dividido entre as respostas (as do cache).
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    Shared(hyper::body::Bytes),
    /// Uma conexão que fica aberta (as rotas de eventos).
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    Live(crate::live::EventBody),
}

/// A resposta de uma rota.
pub struct ApiResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    /// O corpo na memória (vazio no [`file`](Self::file) e no [`stream`](Self::stream)).
    pub body: Vec<u8>,
    pub(crate) source: Option<Source>,
}

impl std::fmt::Debug for ApiResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ApiResponse").field("status", &self.status).field("headers", &self.headers).field("body", &String::from_utf8_lossy(&self.body)).field("stream", &self.source.is_some()).finish()
    }
}

impl ApiResponse {
    /// 200 com o valor em JSON (qualquer `Serialize`, ou o `json!`).
    pub fn json<T: Serialize + ?Sized>(value: &T) -> Self {
        match serde_json::to_vec(value) {
            Ok(body) => Self::bytes("application/json", body),
            Err(e) => ApiError::internal(e).response(),
        }
    }

    /// 201 com o valor em JSON.
    pub fn created<T: Serialize + ?Sized>(value: &T) -> Self {
        let mut r = Self::json(value);
        if r.status == 200 {
            r.status = 201;
        }
        r
    }

    /// 200 com texto.
    pub fn text(text: impl Into<String>) -> Self {
        Self::bytes("text/plain; charset=utf-8", text.into().into_bytes())
    }

    /// 200 com bytes (um PDF, uma imagem).
    pub fn bytes(content_type: &str, body: Vec<u8>) -> Self {
        Self { status: 200, headers: vec![("content-type".into(), content_type.into())], body, source: None }
    }

    /// 200 com um arquivo do disco, lido aos pedaços: a memória não cresce com o tamanho dele. O
    /// navegador continua um download interrompido (`Range`) e não baixa de novo o que não mudou
    /// (`ETag`). Um arquivo que não existe é um 404.
    ///
    /// Nunca monte o caminho com um nome que veio do pedido: ache-o pelo código, no banco.
    pub fn file(path: impl AsRef<Path>) -> Result<Self, ApiError> {
        let path = path.as_ref();
        let missing = || ApiError { detail: format!("o arquivo {} não existe", path.display()), ..ApiError::not_found("") };
        let file = std::fs::File::open(path).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { missing() } else { ApiError::internal(format!("{}: {e}", path.display())) })?;
        let info = file.metadata()?;
        if !info.is_file() {
            return Err(missing());
        }
        let changed = info.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).unwrap_or_default();
        let kind = content_type_of(path.extension().and_then(|e| e.to_str()).unwrap_or_default());
        let r = Self { source: Some(Source::Seek(Box::new(file), info.len())), ..Self::bytes(kind, Vec::new()) };
        Ok(r.with_header("etag", format!("\"{:x}-{:x}\"", info.len(), changed.as_nanos())))
    }

    /// 200 com um conteúdo que se lê de qualquer ponto, aos pedaços (como o [`file`](Self::file)).
    pub fn seekable(content_type: &str, mut content: impl Read + Seek + Send + 'static) -> Result<Self, ApiError> {
        let length = content.seek(std::io::SeekFrom::End(0))?;
        Ok(Self { source: Some(Source::Seek(Box::new(content), length)), ..Self::bytes(content_type, Vec::new()) })
    }

    /// 200 com um conteúdo lido em sequência, aos pedaços (outro servidor, um arquivo gerado na
    /// hora). Com o tamanho, quem baixa vê o progresso; se vier menos, a conexão é cortada, para
    /// ninguém tomar um arquivo pela metade como inteiro.
    pub fn stream(content_type: &str, length: Option<u64>, content: impl Read + Send + 'static) -> Self {
        Self { source: Some(Source::Read(Box::new(content), length)), ..Self::bytes(content_type, Vec::new()) }
    }

    /// Baixa com esse nome, em vez de abrir no navegador. Use sempre nos arquivos que outras
    /// pessoas enviaram: um HTML aberto ali rodaria como se fosse do seu site.
    pub fn with_download(self, name: &str) -> Self {
        let plain: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || " ._-()".contains(c) { c } else { '_' }).collect();
        self.with_header("content-disposition", format!("attachment; filename=\"{plain}\"; filename*=UTF-8''{}", crate::model::percent_encode(name)))
    }

    /// 204: deu certo, sem conteúdo.
    pub fn no_content() -> Self {
        Self { status: 204, headers: Vec::new(), body: Vec::new(), source: None }
    }

    pub fn with_status(mut self, status: u16) -> Self {
        self.status = status;
        self
    }

    pub fn with_header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.push((name.to_string(), value.into()));
        self
    }
}

/// O tipo do conteúdo pela extensão; o que não se conhece baixa como binário.
pub(crate) fn content_type_of(extension: &str) -> &'static str {
    match extension.to_ascii_lowercase().as_str() {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "txt" | "log" => "text/plain; charset=utf-8",
        "csv" => "text/csv; charset=utf-8",
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "webmanifest" => "application/manifest+json",
        "wasm" => "application/wasm",
        "ico" => "image/x-icon",
        "avif" => "image/avif",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "md" => "text/markdown; charset=utf-8",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        "xml" => "application/xml",
        "zip" => "application/zip",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        _ => "application/octet-stream",
    }
}

/// O corpo que ainda está chegando, até alguém o pegar.
pub(crate) type BodySlot = Arc<Mutex<Option<Box<dyn Read + Send>>>>;

/// O que as rotas dividem, um por tipo.
pub(crate) type States = Arc<RwLock<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>>;

/// O pedido em volta dos parâmetros: quem chama, os cabeçalhos, o que o app divide entre as rotas.
#[derive(Clone, Default)]
pub struct ApiContext {
    pub(crate) user: Option<ApiUser>,
    pub(crate) method: String,
    pub(crate) path: String,
    pub(crate) query: String,
    /// Nomes em minúsculas.
    pub(crate) headers: Arc<Vec<(String, String)>>,
    pub(crate) body: Arc<Vec<u8>>,
    /// Só na rota com `stream_body`.
    pub(crate) incoming: Option<BodySlot>,
    pub(crate) remote: String,
    pub(crate) id: Arc<str>,
    pub(crate) states: States,
    pub(crate) poster: Option<Poster>,
    /// A sessão do token deste pedido.
    pub(crate) session: Option<String>,
    pub(crate) tokens: Option<Arc<dyn TokenMaker>>,
    pub(crate) sessions: Option<Arc<dyn ApiSessionStore>>,
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub(crate) limits: Option<Arc<crate::limits::Limits>>,
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub(crate) metrics: Option<Arc<crate::metrics::Metrics>>,
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub(crate) databases: Arc<Databases>,
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub(crate) hub: Arc<crate::live::Hub>,
    /// O método e o caminho como no cadastro.
    pub(crate) route: Arc<str>,
}

/// Os bancos que as rotas usam.
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
#[derive(Default)]
pub(crate) struct Databases {
    /// O do `ctx.db()`.
    pub default: Option<aylis_db::DbPool>,
    pub all: std::collections::BTreeMap<String, Result<aylis_db::DbPool, String>>,
}

#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
impl Databases {
    pub fn pools(&self) -> impl Iterator<Item = &aylis_db::DbPool> {
        self.all.values().filter_map(|p| p.as_ref().ok())
    }
}

/// Uma trava pega no meio de um handler (o [`ApiContext::lock`]); solta ao sair de uso.
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub struct ApiLock {
    _hold: Option<crate::limits::Hold>,
}

impl ApiContext {
    /// Um contexto para testar um handler sem servidor.
    pub fn for_test(user: Option<ApiUser>) -> Self {
        Self { user, ..Default::default() }
    }

    /// Quem chama; 401 numa rota pública sem ninguém.
    pub fn user(&self) -> Result<&ApiUser, ApiError> {
        self.user.as_ref().ok_or_else(ApiError::unauthorized)
    }

    /// Espera uma biblioteca `async` (um cliente HTTP, um SDK) dentro do handler, que é síncrono
    /// como num servidor Indy: a thread do pedido espera a resposta, sem thread nova e sem criar
    /// outro runtime a cada pedido. Usa o runtime do próprio servidor; fora dele (um teste, uma
    /// tarefa sem servidor), um só para esta espera. Não chame de dentro de outro `async`.
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub fn block_on<F: std::future::Future>(&self, fut: F) -> F::Output {
        match tokio::runtime::Handle::try_current() {
            Ok(handle) => handle.block_on(fut),
            Err(_) => tokio::runtime::Builder::new_current_thread().enable_all().build().expect("runtime para o block_on").block_on(fut),
        }
    }

    /// O método do pedido (`GET`, `POST`...): numa rota com vários `methods`, diz qual veio.
    pub fn method(&self) -> &str {
        &self.method
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    /// O método e o caminho do cadastro (`GET /api/clientes/{id}`): o mesmo para todos os pedidos da
    /// rota.
    pub fn route(&self) -> &str {
        &self.route
    }

    /// A query como veio (`pagina=2&ordem=nome`).
    pub fn query(&self) -> &str {
        &self.query
    }

    /// O primeiro cabeçalho com o nome (sem diferença de maiúsculas).
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    /// O corpo como veio (um arquivo, um formato próprio). No `auth_handler` ainda não foi lido.
    pub fn body(&self) -> &[u8] {
        &self.body
    }

    /// O corpo para ler aos pedaços (`std::io::copy` para um arquivo). Na rota com `stream_body`,
    /// vem direto da rede, sem passar inteiro pela memória, e só pode ser pego uma vez; nas outras,
    /// lê o [`body`](Self::body). Passar do limite ou o cliente parar é um erro de leitura, que o
    /// `?` do handler leva à resposta certa.
    pub fn reader(&self) -> Result<Box<dyn Read + Send>, ApiError> {
        let Some(slot) = &self.incoming else { return Ok(Box::new(Cursor::new(self.body.as_ref().clone()))) };
        slot.lock().ok().and_then(|mut s| s.take()).ok_or_else(|| ApiError::internal("o corpo do pedido já foi pego com o reader"))
    }

    /// Põe o corpo neste contexto (os testes sem servidor).
    pub fn with_body(mut self, body: Vec<u8>) -> Self {
        self.body = Arc::new(body);
        self
    }

    /// O formulário (`multipart/form-data`) para ler uma parte por vez, sem guardar os arquivos na
    /// memória. É para a rota com `stream_body`; nas outras, diga os campos nos parâmetros (o tipo
    /// `file`) e receba-os prontos.
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub fn form(&self) -> Result<crate::ApiForm, ApiError> {
        crate::ApiForm::new(self.header("content-type").unwrap_or_default(), self.reader()?)
    }

    /// O endereço de quem chamou. Atrás de um proxy, o dele, a não ser que o `trusted_proxies` do
    /// servidor diga que ele é de confiança: aí, o que ele informa.
    pub fn remote(&self) -> &str {
        &self.remote
    }

    /// O número deste pedido, o mesmo do registro e do cabeçalho `x-request-id` da resposta: quem
    /// reclama de um erro manda o número, e você acha a linha.
    pub fn request_id(&self) -> &str {
        &self.id
    }

    /// O que o app guardou com o [`set_state`](crate::set_state) (o pool de conexões, a
    /// configuração).
    pub fn state<T: Any + Send + Sync>(&self) -> Result<Arc<T>, ApiError> {
        let found = self.states.read().ok().and_then(|s| s.get(&TypeId::of::<T>()).cloned());
        found.and_then(|s| s.downcast::<T>().ok()).ok_or_else(|| ApiError::internal(format!("o estado {} não foi posto com o set_state", std::any::type_name::<T>())))
    }

    /// Guarda um estado neste contexto (os testes sem servidor).
    pub fn with_state<T: Any + Send + Sync>(self, value: T) -> Self {
        if let Ok(mut s) = self.states.write() {
            s.insert(TypeId::of::<T>(), Arc::new(value));
        }
        self
    }

    /// Um por vez para o que só se sabe no meio do handler (o pedido que a nota aponta):
    /// `let _lock = ctx.lock(&format!("pedido {id}"))?;`. Ocupada, é um 409. Com o
    /// `multi_instance`, vale entre todas as cópias do programa. Não é a mesma do `lock_by`.
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub fn lock(&self, name: &str) -> Result<ApiLock, ApiError> {
        use crate::limits::{Want, busy_with_the_same, code};
        let want = Want { key: code(&[b"handler", name.as_bytes()]), limit: 1, busy: busy_with_the_same };
        Ok(ApiLock { _hold: self.limits.as_ref().map(|l| l.enter_now(&want)).transpose()? })
    }

    /// Uma conexão do banco da API (o `database` do servidor), que volta ao pool ao sair de uso. Leva
    /// quem chamou nas variáveis do `session_variables`, para as triggers.
    ///
    /// ```ignore
    /// let db = ctx.db()?;
    /// let clientes: Vec<Cliente> = db.query_as("select id, nome from clientes where nome like :nome", &[("nome", &filtro)])?;
    /// ```
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub fn db(&self) -> Result<aylis_db::Db, ApiError> {
        let pool = self.databases.default.as_ref().ok_or_else(|| ApiError::internal("a API não tem banco: aponte o database do ApiServer para um Database"))?;
        self.connect(pool)
    }

    /// Uma conexão de outro banco, pelo nome do `Database`.
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub fn db_named(&self, name: &str) -> Result<aylis_db::Db, ApiError> {
        match self.databases.all.get(name) {
            Some(Ok(pool)) => self.connect(pool),
            Some(Err(e)) => Err(ApiError::internal(e)),
            None => Err(ApiError::internal(format!("não há um Database com o nome {name}"))),
        }
    }

    /// Roda tudo numa transação do banco da API: com `Ok`, confirma; com `Err`, desfaz.
    ///
    /// ```ignore
    /// ctx.transaction(|db| {
    ///     db.execute("update contas set saldo = saldo - :v where id = :de", &[("v", &r.valor), ("de", &r.de)])?;
    ///     db.execute("update contas set saldo = saldo + :v where id = :para", &[("v", &r.valor), ("para", &r.para)])?;
    ///     Ok(ApiResponse::no_content())
    /// })
    /// ```
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub fn transaction<T>(&self, job: impl FnOnce(&aylis_db::Db) -> Result<T, ApiError>) -> Result<T, ApiError> {
        self.db()?.transaction(job)
    }

    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    fn connect(&self, pool: &aylis_db::DbPool) -> Result<aylis_db::Db, ApiError> {
        Ok(pool.connect_as(&self.route, |name| self.who(name))?)
    }

    /// O que vai num `@nome` do `session_variables`: `user`, `user.campo` (um dado do token) e
    /// `address`.
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub(crate) fn who(&self, name: &str) -> Option<String> {
        match name {
            "user" => self.user.as_ref().map(|u| u.id.clone()),
            "address" => Some(self.remote.clone()),
            _ => match self.user.as_ref()?.claims.get(name.strip_prefix("user.")?)? {
                Value::Null => None,
                Value::String(s) => Some(s.clone()),
                other => Some(other.to_string()),
            },
        }
    }

    /// Os comandos que os bancos rodaram desde o começo, por rota, os que mais gastaram na frente.
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub fn statements(&self) -> Vec<aylis_db::DbStatement> {
        let mut all: Vec<_> = self.databases.pools().flat_map(|p| p.statements()).collect();
        all.sort_by(|a, b| b.total_ms.total_cmp(&a.total_ms));
        all
    }

    /// Põe o banco neste contexto (os testes sem servidor).
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub fn with_db(mut self, pool: aylis_db::DbPool) -> Self {
        let all = std::iter::once((pool.name().to_string(), Ok(pool.clone()))).collect();
        self.databases = Arc::new(Databases { default: Some(pool), all });
        self
    }

    /// Os números de cada rota desde que o servidor ligou (vazio sem o `metrics` ligado).
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub fn metrics(&self) -> Vec<crate::ApiMetric> {
        self.metrics.as_ref().map(|m| m.all()).unwrap_or_default()
    }

    /// Quem está ligado nas rotas WebSocket e de eventos e entrou no grupo
    /// ([`ApiSocket::join`](crate::ApiSocket::join)), de qualquer rota:
    /// `ctx.sockets("pedido 7").send(ApiMessage::json(&pedido))`. Com o `multi_instance`, também quem
    /// está nas outras cópias do programa.
    ///
    /// Numa transação, avise depois dela: quem recebe pode ler o banco antes de ela valer.
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub fn sockets(&self, group: &str) -> crate::ApiSockets {
        self.hub.group(group)
    }

    /// Todas as conexões abertas de um usuário (o celular e o computador dele).
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub fn user_sockets(&self, user: &str) -> crate::ApiSockets {
        self.hub.user(user)
    }

    /// Limpa as respostas guardadas com este nome (o `cache_names` das rotas; `*`: todas), aqui e, com
    /// o `multi_instance`, nas outras cópias do programa. Para o que a rota sempre limpa, o
    /// `cache_clear` dela basta.
    ///
    /// Numa transação, limpe depois dela: um pedido no meio guardaria de novo o valor antigo. E antes
    /// de avisar quem está ligado ([`sockets`](Self::sockets)): o `cache_clear` só limpa no fim.
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub fn clear_cache(&self, name: &str) {
        self.hub.clear_cache(name);
    }

    /// Roda `job` na thread dos componentes (um aviso num DataModule). O handler não espera.
    pub fn post(&self, job: impl FnOnce(&mut Ui) + Send + 'static) {
        if let Some(poster) = &self.poster {
            poster.post(job);
        }
    }
}

/// Os parâmetros de um pedido, já conferidos: o pedido tipado gerado lê daqui.
#[derive(Clone, Debug, Default)]
pub struct ApiRequest {
    pub(crate) values: Map<String, Value>,
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub(crate) files: HashMap<String, Vec<crate::ApiFile>>,
}

impl ApiRequest {
    /// Monta um pedido à mão (testes).
    pub fn from_values(values: Map<String, Value>) -> Self {
        Self { values, ..Default::default() }
    }

    /// Acrescenta um arquivo a um pedido montado à mão (testes).
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub fn with_file(mut self, name: &str, file: crate::ApiFile) -> Self {
        self.values.insert(name.to_string(), Value::Bool(true));
        self.files.entry(name.to_string()).or_default().push(file);
        self
    }

    /// Um parâmetro que sempre vem.
    pub fn required<T: FromParam>(&self, name: &str) -> Result<T, ApiError> {
        self.optional(name)?.ok_or_else(|| ApiError::invalid(name, t("obrigatório")))
    }

    /// Um parâmetro que pode faltar.
    pub fn optional<T: FromParam>(&self, name: &str) -> Result<Option<T>, ApiError> {
        match self.values.get(name) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => T::from_request(self, name, v).map(Some).ok_or_else(|| ApiError::invalid(name, t("valor inválido"))),
        }
    }
}

/// Um tipo que o pedido tipado tem como campo.
pub trait FromParam: Sized {
    fn from_param(value: &Value) -> Option<Self>;

    /// O mesmo, para o que não cabe no valor (um arquivo).
    fn from_request(_request: &ApiRequest, _name: &str, value: &Value) -> Option<Self> {
        Self::from_param(value)
    }

    /// Uma lista deles (`Vec<T>`); o arquivo a lê do pedido.
    fn list_from_request(_request: &ApiRequest, _name: &str, value: &Value) -> Option<Vec<Self>> {
        value.as_array()?.iter().map(Self::from_param).collect()
    }
}

/// Um campo obrigatório de um objeto (o tipo gerado de um parâmetro com `fields`).
pub fn field_required<T: FromParam>(object: &Map<String, Value>, name: &str) -> Option<T> {
    T::from_param(object.get(name)?)
}

/// Um campo que pode faltar: `Some(None)` quando não veio, `None` quando veio errado.
pub fn field_optional<T: FromParam>(object: &Map<String, Value>, name: &str) -> Option<Option<T>> {
    match object.get(name) {
        None | Some(Value::Null) => Some(None),
        Some(v) => T::from_param(v).map(Some),
    }
}

#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
impl FromParam for crate::ApiFile {
    fn from_param(_: &Value) -> Option<Self> {
        None
    }

    fn from_request(request: &ApiRequest, name: &str, _: &Value) -> Option<Self> {
        request.files.get(name)?.first().cloned()
    }

    fn list_from_request(request: &ApiRequest, name: &str, _: &Value) -> Option<Vec<Self>> {
        Some(request.files.get(name).cloned().unwrap_or_default())
    }
}

impl<T: FromParam> FromParam for Vec<T> {
    fn from_param(value: &Value) -> Option<Self> {
        value.as_array()?.iter().map(T::from_param).collect()
    }

    fn from_request(request: &ApiRequest, name: &str, value: &Value) -> Option<Self> {
        T::list_from_request(request, name, value)
    }
}

impl FromParam for Value {
    fn from_param(value: &Value) -> Option<Self> {
        Some(value.clone())
    }
}

impl FromParam for String {
    fn from_param(value: &Value) -> Option<Self> {
        value.as_str().map(str::to_string)
    }
}

impl FromParam for i64 {
    fn from_param(value: &Value) -> Option<Self> {
        value.as_i64()
    }
}

impl FromParam for f64 {
    fn from_param(value: &Value) -> Option<Self> {
        value.as_f64()
    }
}

impl FromParam for bool {
    fn from_param(value: &Value) -> Option<Self> {
        value.as_bool()
    }
}

impl FromParam for Date {
    fn from_param(value: &Value) -> Option<Self> {
        Date::parse_iso(value.as_str()?)
    }
}


impl FromParam for Map<String, Value> {
    fn from_param(value: &Value) -> Option<Self> {
        value.as_object().cloned()
    }
}
