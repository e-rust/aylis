//! O servidor: o hyper numa thread própria, com a conferência de cada pedido antes do código do
//! app e os handlers no conjunto de threads do tokio.

use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use aylis_core::messages::{t, tf};
use aylis_core::{ComponentId, Poster};
use aylis_db::secret_from_env;
use base64::Engine;
use http_body_util::{BodyExt, Either, Full, Limited};
use hyper::body::{Bytes, Incoming};
use hyper::header::{HeaderMap, HeaderName, HeaderValue};
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::{TokioIo, TokioTimer};
use serde_json::{Map, Value};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, oneshot, watch};

use crate::cache::{self, Fill, Found, Rule};
use crate::components::{ApiServer, AuthFn, RouteFn, fire_block, fire_log};
use crate::compression::{Accepts, Encoding};
use crate::context::{Databases, Source, States};
use crate::limits::{ApiSaved, ApiSharedStore, Hold, Limits, Want, busy_route, busy_with_the_same, code, hex, too_many};
use crate::files::{Root, Site, Wanted, can_pack};
use crate::form::{ApiFile, ApiForm};
use crate::guard::Guard;
use crate::live::{self, Bus, Conversation, EventBody, Hub, Live, Opened, Runner};
#[cfg(feature = "stats")]
use crate::history::History;
use crate::metrics::{Attending, Counted, Counters, Metrics};
use crate::openapi;
use crate::model::{self, ApiAccess, ApiAuth, ApiBusy, ApiCompression, ApiDocs, ApiMethod, ApiPage, ApiRateBy, ApiRepeat, ApiRouteKind, ApiStats, Invalid, LockPart, Module, Param, ParamPlace, ParamType, Route, ServerInfo};
use crate::pages::Page;
use crate::sessions::{ApiSessionStore, TokenMaker};
use crate::tasks::TaskRun;
use crate::store::{Keeper, KeeperJob, instance_name};
use crate::token::{MIN_SECRET, Signer};
use crate::transfer::{IncomingReader, Log, Moving, Outgoing, Part, part_of};
use crate::{ApiAuthModes, ApiContext, ApiCredentials, ApiError, ApiLog, ApiRequest, ApiResponse, ApiUser};

/// Quanto o servidor espera os pedidos em andamento ao parar.
const STOP_WAIT: Duration = Duration::from_secs(10);
/// Quanto uma conexão tem para mandar os cabeçalhos de um pedido (também a espera entre dois
/// pedidos da mesma conexão).
const HEADER_WAIT: Duration = Duration::from_secs(30);
/// Os arquivos recebidos ao mesmo tempo (as rotas com `stream_body`): cada um prende uma thread,
/// quase sempre parada à espera da rede. Os `workers` ficam para as outras rotas.
const UPLOADS: usize = 1024;
/// O que uma conexão guarda à espera da rede. O padrão do hyper (400 KB) pesa com milhares de
/// clientes lentos. É também o maior tamanho dos cabeçalhos de um pedido.
const CONNECTION_BUFFER: usize = 64 * 1024;
/// As threads de bloqueio a mais, para a leitura dos arquivos enviados não esperar os handlers.
const READERS: usize = 64;
/// Os `on_request` à espera da thread dos componentes; passando disso, os novos não são avisados,
/// em vez de a fila crescer sem fim.
const PENDING_EVENTS: usize = 10_000;

/// Os pedidos ao mesmo tempo numa conexão HTTP/2: ela conta como uma no `max_connections`.
#[cfg(feature = "https")]
const STREAMS: u32 = 128;
/// Por quanto tempo vale uma conferência do `health_path`, e quanto o banco tem para responder.
const HEALTH_KEPT: Duration = Duration::from_secs(2);
const HEALTH_WAIT: Duration = Duration::from_secs(5);

/// Cada banco e o que há de errado com ele.
type Checks = Vec<(String, Option<String>)>;

/// O corpo que vai para a rede: na memória, lido aos pedaços ou os eventos de uma conexão aberta.
type OutBody = Either<Full<Bytes>, Either<Outgoing, EventBody>>;

// ---------------------------------------------------------------------------
// A configuração

/// O que o servidor usa do componente, já conferido.
pub(crate) struct Config {
    address: SocketAddr,
    auth: ApiAuthModes,
    auth_fn: Option<AuthFn>,
    /// O `on_error_response`: as respostas de erro no formato do app.
    pub(crate) error_fn: Option<crate::components::ErrorFn>,
    api_key_header: String,
    signer: Option<Arc<Signer>>,
    cors: Vec<String>,
    cors_headers: Vec<String>,
    max_body: usize,
    timeout: Duration,
    max_connections: usize,
    max_sockets: usize,
    sockets_per_user: u32,
    socket_ping: Duration,
    workers: usize,
    rate_limit: u32,
    cache_size: usize,
    title: String,
    metrics_path: String,
    /// O das métricas e o das estatísticas.
    metrics_token: Option<String>,
    stats: ApiStats,
    log: bool,
    compression: ApiCompression,
    proxies: Vec<model::Network>,
    /// Vazio: não há a página.
    health_path: String,
    /// Quem insiste depois de recusado.
    guard: Option<Guard>,
    block_after: u32,
    #[cfg(feature = "https")]
    https: Option<Arc<crate::https::Https>>,
}

impl Config {
    pub fn new(s: &ApiServer, auth_fn: Option<AuthFn>, protected: bool) -> Result<Config, String> {
        let port = u16::try_from(s.port).map_err(|_| format!("porta inválida: {}", s.port))?;
        let ip = match s.address.trim() {
            "" if s.allow_network => IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            "" => IpAddr::V4(Ipv4Addr::LOCALHOST),
            text => text.parse().map_err(|_| format!("endereço inválido: '{text}' (um IP, como 127.0.0.1)"))?,
        };
        if !ip.is_loopback() && !s.allow_network {
            return Err(format!("o endereço {ip} abre a API para a rede: ligue o allow_network se é isso mesmo"));
        }
        let env = s.secret_env.trim();
        let signer = if env.is_empty() {
            if !s.auth.has(ApiAuth::Jwt) {
                None
            } else if !ip.is_loopback() {
                if protected {
                    return Err("para atender a rede com jwt no auth, diga no secret_env a variável de ambiente que tem o segredo".into());
                }
                None
            } else {
                // Só neste computador, como no desenvolvimento: um segredo sorteado a cada execução,
                // para a primeira rota protegida funcionar sem configurar nada.
                let mut secret = [0u8; MIN_SECRET];
                ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut secret).map_err(|_| "o sistema não deu números aleatórios para o segredo".to_string())?;
                if protected {
                    aylis_core::stderr_line!("API: sem secret_env, o segredo vale só para esta execução: os tokens de agora não servem na próxima");
                }
                Some(Arc::new(Signer::new(&secret, &s.token_issuer, s.token_lifetime, s.session_lifetime)))
            }
        } else {
            let secret = secret_from_env(env).unwrap_or_default();
            if secret.len() < MIN_SECRET {
                return Err(format!("a variável de ambiente {env} (secret_env) não existe ou tem menos de {MIN_SECRET} caracteres"));
            }
            Some(Arc::new(Signer::new(secret.as_bytes(), &s.token_issuer, s.token_lifetime, s.session_lifetime)))
        };
        let header = s.api_key_header.trim().to_ascii_lowercase();
        if s.auth.has(ApiAuth::ApiKey) && HeaderName::from_bytes(header.as_bytes()).is_err() {
            return Err(format!("api_key_header inválido: '{}'", s.api_key_header));
        }
        let metrics_path = if s.metrics && !s.metrics_path.trim().is_empty() { model::join_path(&[&s.metrics_path]) } else { String::new() };
        let metrics_env = s.metrics_token_env.trim();
        let metrics_token = if metrics_env.is_empty() || metrics_path.is_empty() && !(s.stats == ApiStats::Auto && s.has_stats()) {
            None
        } else {
            Some(secret_from_env(metrics_env).filter(|t| t.len() >= 16).ok_or_else(|| format!("a variável de ambiente {metrics_env} (metrics_token_env) não existe ou tem menos de 16 caracteres"))?)
        };
        let secure = match (s.tls_cert.trim(), s.tls_key.trim()) {
            ("", "") => false,
            (_, "") | ("", _) => return Err("o HTTPS precisa dos dois: o tls_cert (o certificado) e o tls_key (a chave dele)".into()),
            _ => true,
        };
        #[cfg(not(feature = "https"))]
        if secure {
            return Err("o HTTPS não está neste programa (falta a feature api-https: gere o código de novo)".into());
        }
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        Ok(Config {
            address: SocketAddr::new(ip, port),
            auth: s.auth,
            auth_fn,
            error_fn: None,
            api_key_header: header,
            signer,
            cors: model::cors_list(&s.cors_origins.join(";"))?,
            cors_headers: model::cors_header_list(&s.cors_headers.join(";"))?,
            max_body: s.max_body as usize,
            timeout: Duration::from_millis(u64::from(s.request_timeout.max(1))),
            max_connections: (s.max_connections as usize).clamp(1, Semaphore::MAX_PERMITS),
            max_sockets: (s.max_sockets as usize).clamp(1, Semaphore::MAX_PERMITS.min(u32::MAX as usize)),
            sockets_per_user: s.sockets_per_user,
            socket_ping: Duration::from_millis(u64::from(s.socket_ping.max(100))),
            workers: if s.workers == 0 { (cores * 4).max(16) } else { s.workers as usize }.min(4096),
            rate_limit: s.rate_limit,
            cache_size: s.cache_size as usize,
            title: s.title.trim().to_string(),
            metrics_path,
            metrics_token,
            stats: s.stats,
            log: s.log,
            compression: s.compression,
            proxies: model::proxy_list(&s.trusted_proxies.join(";"))?,
            health_path: if s.health_path.trim().is_empty() { String::new() } else { model::join_path(&[&s.health_path]) },
            guard: Guard::new(s.block_after, s.block_window, s.block_time),
            block_after: s.block_after,
            #[cfg(feature = "https")]
            https: secure.then(|| crate::https::Https::new(&s.tls_cert, &s.tls_key)).transpose()?.map(Arc::new),
        })
    }
}

// ---------------------------------------------------------------------------
// A tabela de rotas

/// O nome deste programa, sem o `.exe`: o mesmo em todas as cópias dele.
pub(crate) fn program() -> String {
    std::env::current_exe().ok().and_then(|p| Some(p.file_stem()?.to_string_lossy().into_owned())).unwrap_or_default()
}

struct Entry {
    method: ApiMethod,
    access: ApiAccess,
    permissions: Vec<String>,
    params: Vec<Param>,
    /// As regras entre os parâmetros, conferidas depois deles.
    rules: Vec<model::Rule>,
    stream_body: bool,
    /// O da rota; `None`: o do servidor.
    max_body: Option<u64>,
    /// `None`: a rota existe no cadastro e não no código (501).
    handler: Option<RouteFn>,
    kind: ApiRouteKind,
    /// O código de uma rota que fica aberta, no lugar do `handler`.
    live: Option<Live>,
    /// O método e o caminho do cadastro.
    name: Arc<str>,
    /// O código da rota nas chaves das travas, dos limites e dos repetidos.
    code: String,
    max_concurrent: u32,
    lock: Vec<LockPart>,
    lock_name: String,
    when_busy: ApiBusy,
    rate_limit: u32,
    rate_by: ApiRateBy,
    repeat: ApiRepeat,
    repeat_time: Duration,
    /// As respostas guardadas; `None`: a rota não guarda.
    cache: Option<Rule>,
    /// Os nomes que ela limpa no cache quando dá certo.
    clears: Vec<String>,
    /// Como vão as respostas (`none`: a rota não compacta).
    compression: ApiCompression,
    counters: Option<Arc<Counters>>,
}

/// As rotas ligadas, por caminho.
#[derive(Default)]
pub(crate) struct Table {
    paths: matchit::Router<Vec<Arc<Entry>>>,
    /// As rotas dos módulos que não diferenciam maiúsculas, pelo caminho em minúsculas
    /// ([`model::folded_path`]).
    folded: Option<matchit::Router<Vec<Arc<Entry>>>>,
    /// O `%2F` vale como barra para achar a rota (`decode_slashes`).
    decode_slashes: bool,
    protected: bool,
    /// Tem rotas que ficam abertas.
    live: bool,
    /// Tem rotas que guardam as respostas.
    cached: bool,
    docs: Option<Docs>,
    stats: Option<Page>,
    /// Os arquivos, do caminho mais longo ao mais curto.
    sites: Vec<Arc<Site>>,
    /// O `base_path`, sem a barra do fim.
    base: String,
    #[cfg(feature = "openid")]
    providers: Vec<Arc<crate::openid::OpenId>>,
}

/// Os arquivos das páginas que a API mostra.
#[derive(Default)]
pub(crate) struct Pages {
    pub docs: Option<Root>,
    pub stats: Option<Root>,
}

/// A documentação pronta para servir.
struct Docs {
    page: Page,
    /// Só para este computador.
    local: bool,
    json: Bytes,
}

impl Docs {
    /// A página ou o documento, se o pedido é de um deles.
    fn answer(&self, uri: &hyper::Uri, headers: &HeaderMap, remote: IpAddr, accepts: Accepts) -> Option<ApiResponse> {
        let rest = self.page.rest(uri.path())?;
        // Para quem não pode ver, ela não existe.
        if self.local && !from_this_computer(headers, remote) {
            return None;
        }
        if rest == "/openapi.json" {
            let r = ApiResponse::bytes("application/json", self.json.to_vec()).with_header("cache-control", "no-cache");
            return Some(cache::pack(r, self.page.encoding(accepts)));
        }
        self.page.answer(uri.path(), uri.query(), accepts)
    }
}

/// O pedido saiu deste computador, e não veio de fora por um proxy que roda nele.
fn from_this_computer(headers: &HeaderMap, remote: IpAddr) -> bool {
    remote.is_loopback() && !["forwarded", "x-forwarded-for", "x-forwarded-host", "x-real-ip"].iter().any(|h| headers.contains_key(*h))
}

/// Como a rota guarda e o que ela diz a quem recebe.
fn cache_rule(server: &ServerInfo, r: &Route, params: &[Param], names: Vec<String>) -> Rule {
    let protected = r.access == ApiAccess::Authenticated;
    // Uma resposta de quem se identificou nunca fica num cache do caminho, que a daria a outro.
    let who = if protected { "private" } else { "public" };
    let control = if r.cache_browser > 0 { format!("{who}, max-age={}", r.cache_browser.div_ceil(1000)) } else { format!("{who}, no-cache") };
    let mut vary: Vec<&str> = Vec::new();
    if protected {
        vary.push("Authorization");
        if server.auth.has(ApiAuth::ApiKey) {
            vary.push(&server.api_key_header);
        }
    }
    vary.extend(params.iter().filter(|p| p.place == ParamPlace::Header).map(|p| p.name.as_str()));
    Rule { by: r.cache_by, time: Duration::from_millis(r.cache_time.into()), names, control, vary: vary.join(", ") }
}

impl Table {
    pub fn build(server: &ServerInfo, modules: &[Module], providers: &[model::Provider], pages: Pages, code_of: &crate::components::Registry, metrics: Option<&Metrics>) -> Result<Table, String> {
        let base = server.base_path.as_str();
        // O que o módulo toma do servidor, decidido (a conferência compara os caminhos com isso).
        let modules = &model::with_server(Some(server), modules.to_vec());
        // Sem handler, a rota ainda entra (501), para a API poder ser escrita aos poucos.
        let problems: Vec<String> = model::check(modules).into_iter().chain(model::check_providers(providers)).filter(|p| !p.pending).map(|p| format!("{}.{}: {}", p.form, p.component, p.message)).collect();
        if !problems.is_empty() {
            return Err(problems.join("\n"));
        }
        #[cfg(not(feature = "openid"))]
        if let Some(p) = providers.iter().find(|p| p.enabled) {
            return Err(format!("{}.{}: o ApiOpenId não está neste programa (falta a feature api-openid: gere o código de novo)", p.form, p.name));
        }
        #[cfg(not(feature = "brotli"))]
        if server.compression == ApiCompression::Brotli || modules.iter().filter(|m| m.enabled).any(|m| m.routes.iter().any(|r| r.enabled && m.route_compression(r) == ApiCompression::Brotli)) {
            return Err("o Brotli não está neste programa (falta a feature api-brotli: gere o código de novo)".into());
        }
        let mut by_path: HashMap<String, Vec<Arc<Entry>>> = HashMap::new();
        let mut by_folded: HashMap<String, Vec<Arc<Entry>>> = HashMap::new();
        let mut protected = false;
        let mut live = false;
        let mut cached = false;
        // Dois programas no mesmo banco não dividem as travas.
        let app = program();
        for m in modules.iter().filter(|m| m.enabled) {
            for r in m.routes.iter().filter(|r| r.enabled) {
                let path = m.full_path(base, r);
                let mut params = r.checked_params(&path).map_err(|e| format!("{}.{}: {e}", m.form, r.name))?;
                let names_fold = m.case_insensitive_params == model::ApiInherit::Yes;
                for p in &mut params {
                    p.case_insensitive = p.case.resolve(names_fold) && matches!(p.place, ParamPlace::Query | ParamPlace::Body | ParamPlace::Form);
                }
                protected |= r.access == ApiAccess::Authenticated;
                live |= r.kind.is_live();
                cached |= r.cache_time > 0;
                let names = |property, list| Route::cache_list(property, list, &params).map_err(|e| format!("{}.{}: {e}", m.form, r.name));
                let cache = (r.cache_time > 0).then(|| names("cache_names", &r.cache_names)).transpose()?.map(|names| cache_rule(server, r, &params, names));
                let clears = names("cache_clear", &r.cache_clear)?;
                let key = format!("{}.{}", m.form, r.handler);
                let handler = match &r.table {
                    Some(t) => Some(crate::table::handler(&m.form, t, code_of)?),
                    None if r.kind.is_live() => None,
                    None => code_of.route(&key),
                };
                let name = format!("{} {path}", r.method.verb());
                let rules = r.checked_rules(&params).map_err(|e| format!("{}.{}: {e}", m.form, r.name))?;
                let entry = Entry {
                    rules,
                    method: r.method,
                    access: r.access,
                    permissions: r.permissions(),
                    stream_body: r.stream_body,
                    max_body: u64::try_from(r.max_body).ok().filter(|n| *n > 0),
                    handler,
                    kind: r.kind,
                    live: if r.kind.is_live() { code_of.live(&key, r.kind == ApiRouteKind::WebSocket) } else { None },
                    code: code(&[app.as_bytes(), name.as_bytes()]),
                    max_concurrent: r.max_concurrent,
                    lock: r.lock_parts(&params).map_err(|e| format!("{}.{}: {e}", m.form, r.name))?,
                    lock_name: if r.lock_name.trim().is_empty() { name.clone() } else { code(&[app.as_bytes(), r.lock_name.trim().as_bytes()]) },
                    when_busy: r.when_busy,
                    rate_limit: r.rate_limit,
                    rate_by: r.rate_by,
                    repeat: r.repeat,
                    repeat_time: Duration::from_millis(r.repeat_time()),
                    cache,
                    clears,
                    compression: m.route_compression(r),
                    counters: metrics.map(|m| m.route(&name)),
                    name: name.as_str().into(),
                    params,
                };
                let entry = Arc::new(entry);
                if m.case_insensitive_paths == model::ApiInherit::Yes {
                    by_folded.entry(model::folded_path(&path)).or_default().push(entry.clone());
                }
                by_path.entry(path).or_default().push(entry);
            }
        }
        // Uma rota do app no mesmo caminho vale mais que a página.
        let free = |page| server.page_path(page).filter(|p| !by_path.contains_key(p));
        let packs = server.compression != ApiCompression::None;
        let docs = free(ApiPage::Docs).zip(pages.docs).map(|(path, root)| Docs {
            page: Page::new(&path, root, packs),
            local: server.docs == ApiDocs::Local,
            json: openapi::document(server, modules, providers, "").to_string().into(),
        });
        let stats = free(ApiPage::Stats).zip(pages.stats).map(|(path, root)| Page::new(&path, root, packs));
        let mut paths = matchit::Router::new();
        for (path, entries) in by_path {
            paths.insert(path.clone(), entries).map_err(|e| format!("{path}: o caminho conflita com outro ({e}): use o mesmo nome de parâmetro nos dois"))?;
        }
        let folded = if by_folded.is_empty() {
            None
        } else {
            let mut router = matchit::Router::new();
            for (path, entries) in by_folded {
                router.insert(path.clone(), entries).map_err(|e| format!("{path}: sem diferenciar maiúsculas, o caminho conflita com outro ({e})"))?;
            }
            Some(router)
        };
        Ok(Table {
            paths,
            folded,
            decode_slashes: server.decode_slashes,
            protected,
            live,
            cached,
            docs,
            stats,
            sites: Vec::new(),
            base: model::join_path(&[base]).trim_end_matches('/').to_string(),
            #[cfg(feature = "openid")]
            providers: providers.iter().filter(|p| p.enabled).map(|p| Arc::new(crate::openid::OpenId::new(p))).collect(),
        })
    }

    pub fn with_sites(mut self, sites: Vec<Site>, metrics: Option<&Metrics>) -> Table {
        self.sites = sites.into_iter().map(|s| Arc::new(Site { counters: metrics.map(|m| m.route(&format!("GET {}/*", s.path))), ..s })).collect();
        self.sites.sort_by_key(|s| std::cmp::Reverse(s.path.len()));
        self
    }

    /// O site de `path`. Dentro do `base_path`, só um que também esteja nele: quem chama a API com o
    /// endereço errado espera um 404, e não uma página.
    fn site(&self, path: &str) -> Option<&Arc<Site>> {
        let in_api = !self.base.is_empty() && path.strip_prefix(&self.base).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
        self.sites.iter().find(|s| s.has(path)).filter(|s| !in_api || s.path.len() > self.base.len())
    }

    /// A rota de `path` e os valores dos `{parâmetros}`: pelo caminho exato e, nos módulos que
    /// não diferenciam maiúsculas, pelo caminho em minúsculas (com os valores tirados do caminho
    /// como veio). Com o `decode_slashes`, o mesmo com o `%2F` virando barra, se ainda não achou.
    fn find(&self, path: &str) -> Option<(Vec<Arc<Entry>>, Vec<(String, String)>)> {
        let found = self.find_in(path);
        if found.is_some() || !self.decode_slashes {
            return found;
        }
        let decoded = path.replace("%2F", "/").replace("%2f", "/");
        if decoded == path { None } else { self.find_in(&decoded) }
    }

    fn find_in(&self, path: &str) -> Option<(Vec<Arc<Entry>>, Vec<(String, String)>)> {
        if let Ok(m) = self.paths.at(path) {
            return Some((m.value.clone(), m.params.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()));
        }
        // `to_ascii_lowercase` não muda as posições: o valor de cada parâmetro sai do original.
        let lower = path.to_ascii_lowercase();
        let m = self.folded.as_ref()?.at(&lower).ok()?;
        let start = lower.as_ptr() as usize;
        let params = m
            .params
            .iter()
            .map(|(k, v)| {
                let at = v.as_ptr() as usize - start;
                (k.to_string(), path[at..at + v.len()].to_string())
            })
            .collect();
        Some((m.value.clone(), params))
    }

    pub fn has_protected(&self) -> bool {
        self.protected
    }

    /// Aceita tokens de um provedor externo.
    pub fn has_providers(&self) -> bool {
        #[cfg(feature = "openid")]
        return !self.providers.is_empty();
        #[cfg(not(feature = "openid"))]
        false
    }
}

// ---------------------------------------------------------------------------
// Ligar e parar

struct Shared {
    config: Config,
    table: RwLock<Arc<Table>>,
    states: States,
    poster: Poster,
    notify: Option<ComponentId>,
    /// Quem ouve o `on_block`.
    blocked: Option<ComponentId>,
    workers: Arc<Semaphore>,
    uploads: Arc<Semaphore>,
    log: Option<Log>,
    /// Os `on_request` ainda não atendidos.
    pending_events: Arc<AtomicUsize>,
    /// A última conferência do `health_path`: quem pergunta sem parar não vai ao banco toda vez.
    health: tokio::sync::Mutex<Option<(Instant, Checks)>>,
    sessions: Arc<dyn ApiSessionStore>,
    limits: Arc<Limits>,
    metrics: Option<Arc<Metrics>>,
    /// O arquivo das estatísticas.
    #[cfg(feature = "stats")]
    history: Option<Arc<History>>,
    databases: Arc<Databases>,
    hub: Arc<Hub>,
    /// As vagas das rotas que ficam abertas.
    sockets: Arc<Semaphore>,
    /// Vira `true` ao parar: quem está ligado é encerrado.
    stopping: watch::Sender<bool>,
}

/// O que o servidor recebe do app, além da configuração.
pub(crate) struct Parts {
    pub states: States,
    pub sessions: Arc<dyn ApiSessionStore>,
    pub limits: Arc<Limits>,
    pub metrics: Option<Arc<Metrics>>,
    pub databases: Arc<Databases>,
    /// A guarda das métricas e a limpeza do lugar comum.
    pub keeper: Option<KeeperJob>,
    /// O arquivo das estatísticas (com o `stats_path` e o `stats_days`).
    #[cfg(feature = "stats")]
    pub history: Option<Arc<History>>,
    pub hub: Arc<Hub>,
    /// Por onde os avisos chegam às outras cópias (com o `multi_instance`).
    pub others: Option<Arc<dyn ApiSharedStore>>,
    pub tasks: Vec<TaskRun>,
}

/// O servidor ligado; soltar para de aceitar, espera os pedidos em andamento e fecha.
pub(crate) struct Running {
    address: SocketAddr,
    shared: Arc<Shared>,
    stop: Option<oneshot::Sender<()>>,
    done: mpsc::Receiver<()>,
    others: Option<Arc<dyn ApiSharedStore>>,
    /// Só começa com uma rota que fica aberta.
    bus: Option<Bus>,
    runtime: tokio::runtime::Handle,
    /// As que esperam a hora das tarefas agendadas.
    tasks: Vec<tokio::task::JoinHandle<()>>,
    /// As vagas das que estão rodando.
    task_places: Arc<Semaphore>,
    /// Termina depois do servidor: as métricas dos últimos pedidos também são guardadas.
    _keeper: Option<Keeper>,
    #[cfg(feature = "stats")]
    _writing: Option<crate::history::Writing>,
}

impl Running {
    /// O endereço para chamar (`0.0.0.0` não se chama: vira `127.0.0.1`).
    pub fn address(&self) -> SocketAddr {
        if self.address.ip().is_unspecified() { SocketAddr::new(Ipv4Addr::LOCALHOST.into(), self.address.port()) } else { self.address }
    }

    /// A página da documentação está no ar.
    pub fn has_docs(&self) -> bool {
        self.shared.table.read().is_ok_and(|t| t.docs.is_some())
    }

    /// Os endereços bloqueados agora.
    pub fn blocked(&self) -> Vec<String> {
        self.shared.config.guard.as_ref().map(Guard::list).unwrap_or_default()
    }

    /// Solta um endereço; `false`: não estava bloqueado.
    pub fn unblock(&self, ip: IpAddr) -> bool {
        self.shared.config.guard.as_ref().is_some_and(|g| g.unblock(ip))
    }

    /// A página das estatísticas está no ar.
    pub fn has_stats(&self) -> bool {
        self.shared.table.read().is_ok_and(|t| t.stats.is_some())
    }

    pub fn replace(&mut self, table: Table) -> Result<(), String> {
        self.start_bus(table.live || table.cached)?;
        if let Ok(mut current) = self.shared.table.write() {
            *current = Arc::new(table);
        }
        // A rota pode ter mudado o que guarda e com que nome.
        self.shared.hub.cache.clear(cache::ALL);
        Ok(())
    }

    /// Troca as tarefas agendadas; as que estão rodando terminam.
    pub fn schedule(&mut self, tasks: Vec<TaskRun>) {
        self.tasks.drain(..).for_each(|t| t.abort());
        for task in tasks {
            let shared = self.shared.clone();
            let context = move || ApiContext {
                id: new_id(),
                states: shared.states.clone(),
                poster: Some(shared.poster.clone()),
                sessions: Some(shared.sessions.clone()),
                limits: Some(shared.limits.clone()),
                metrics: shared.metrics.clone(),
                databases: shared.databases.clone(),
                hub: shared.hub.clone(),
                ..Default::default()
            };
            self.tasks.push(self.runtime.spawn(crate::tasks::watch(task, program(), self.task_places.clone(), context)));
        }
    }

    fn start_bus(&mut self, live: bool) -> Result<(), String> {
        if let Some(store) = self.others.as_ref().filter(|_| live && self.bus.is_none()) {
            self.bus = Some(Bus::start(store.clone(), self.shared.hub.clone()).map_err(|e| e.to_string())?);
        }
        Ok(())
    }

    /// Tem como identificar quem chama uma rota protegida, sem contar os provedores externos.
    pub fn can_identify(&self) -> bool {
        let c = &self.shared.config;
        c.auth.has(ApiAuth::Jwt) && c.signer.is_some() || c.auth_fn.is_some() && !c.auth.is_empty()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // Nenhuma começa mais, e a que está no meio tem o mesmo prazo dos pedidos.
        self.tasks.drain(..).for_each(|t| t.abort());
        let until = Instant::now() + STOP_WAIT;
        while self.task_places.available_permits() < crate::tasks::TOGETHER && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        let _ = self.done.recv_timeout(STOP_WAIT + Duration::from_secs(1));
        if let Some(log) = &self.shared.log {
            log.flush();
        }
    }
}

pub(crate) fn start(config: Config, table: Table, parts: Parts, poster: Poster, notify: Option<ComponentId>, blocked: Option<ComponentId>) -> Result<Running, String> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(std::thread::available_parallelism().map_or(4, |n| n.get()).max(2))
        .max_blocking_threads(config.workers + UPLOADS + READERS + crate::tasks::TOGETHER)
        .thread_name("aylis-api")
        .enable_io()
        .enable_time()
        .build()
        .map_err(|e| format!("não consegui criar as threads do servidor: {e}"))?;
    // Na thread de quem liga: a porta ocupada é um erro de ligar.
    let listener = {
        let _in = runtime.enter();
        listen(config.address).map_err(|e| format!("não consegui ouvir em {}: {e}", config.address))?
    };
    let address = listener.local_addr().map_err(|e| e.to_string())?;
    let log = if config.log { Some(Log::start().map_err(|e| e.to_string())?) } else { None };
    let shared = Arc::new(Shared {
        workers: Arc::new(Semaphore::new(config.workers)),
        uploads: Arc::new(Semaphore::new(UPLOADS)),
        sockets: Arc::new(Semaphore::new(config.max_sockets)),
        log,
        pending_events: Arc::default(),
        table: RwLock::new(Arc::new(table)),
        health: tokio::sync::Mutex::default(),
        config,
        states: parts.states,
        poster,
        notify,
        blocked,
        sessions: parts.sessions,
        limits: parts.limits,
        #[cfg(feature = "stats")]
        history: parts.history,
        metrics: parts.metrics,
        databases: parts.databases,
        hub: parts.hub,
        stopping: watch::Sender::new(false),
    });
    let handle = runtime.handle().clone();
    let keeper = parts.keeper.map(|k| Keeper::start(KeeperJob { instance: instance_name(address.port()), ..k })).transpose().map_err(|e| e.to_string())?;
    #[cfg(feature = "stats")]
    let writing = shared.history.clone().map(crate::history::Writing::start).transpose().map_err(|e| e.to_string())?;
    let (stop, stopped) = oneshot::channel();
    let (finished, done) = mpsc::channel();
    let server = shared.clone();
    std::thread::Builder::new()
        .name("aylis-api-main".into())
        .spawn(move || {
            runtime.block_on(serve(listener, server, stopped));
            // Um handler que ainda roda não segura o programa.
            runtime.shutdown_background();
            let _ = finished.send(());
        })
        .map_err(|e| e.to_string())?;
    shared.hub.cache.reset(shared.config.cache_size);
    let live = shared.table.read().is_ok_and(|t| t.live || t.cached);
    let mut running = Running { address, shared, stop: Some(stop), done, others: parts.others, bus: None, runtime: handle, tasks: Vec::new(), task_places: Arc::new(Semaphore::new(crate::tasks::TOGETHER)), _keeper: keeper,
        #[cfg(feature = "stats")]
        _writing: writing,
    };
    running.start_bus(live)?;
    running.schedule(parts.tasks);
    Ok(running)
}

/// Ouve com a maior fila de espera do sistema: a da biblioteca padrão é de 128, e um pico de
/// milhares de conexões novas passaria dela e seria recusado.
fn listen(address: SocketAddr) -> std::io::Result<tokio::net::TcpListener> {
    let socket = socket2::Socket::new(socket2::Domain::for_address(address), socket2::Type::STREAM, Some(socket2::Protocol::TCP))?;
    // No Windows, esta opção deixaria outro programa tomar a porta; no Unix, só evita a espera de
    // quem reinicia.
    #[cfg(not(windows))]
    socket.set_reuse_address(true)?;
    socket.bind(&address.into())?;
    // No Windows, um número positivo para em 200; o negativo (`SOMAXCONN_HINT`) vai até 65.535. Nos
    // outros, o sistema corta no máximo dele.
    socket.listen(if cfg!(windows) { -65_535 } else { i32::MAX })?;
    socket.set_nonblocking(true)?;
    tokio::net::TcpListener::from_std(socket.into())
}

async fn serve(listener: tokio::net::TcpListener, shared: Arc<Shared>, mut stopped: oneshot::Receiver<()>) {
    let connections = Arc::new(Semaphore::new(shared.config.max_connections));
    let credentials = tokio::spawn(watch_credentials(shared.clone()));
    #[cfg(feature = "https")]
    let certificate = shared.config.https.clone().map(|h| tokio::spawn(h.watch()));
    loop {
        // A vaga antes do `accept`: cheio, quem chega espera na fila do sistema.
        let permit = tokio::select! {
            p = connections.clone().acquire_owned() => p,
            _ = &mut stopped => break,
        };
        let Ok(permit) = permit else { break };
        let (stream, remote) = tokio::select! {
            a = listener.accept() => match a {
                Ok(a) => a,
                Err(_) => {
                    // Sem descritores livres, por exemplo: respira e tenta de novo.
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    continue;
                }
            },
            _ = &mut stopped => break,
        };
        let _ = stream.set_nodelay(true);
        let s = shared.clone();
        // A vaga volta no fim da conexão, ou antes, se ela virar uma que fica aberta (essas têm as suas).
        let permit: Place = Arc::new(Mutex::new(Some(permit)));
        let place = permit.clone();
        let service = hyper::service::service_fn(move |request| {
            let (s, place) = (s.clone(), place.clone());
            async move { Ok::<_, Infallible>(answer(s, request, remote.ip(), place).await) }
        });
        let stream = Moving::new(stream, shared.config.timeout);
        // O canal só fecha quando a última conexão solta a ponta dela: é por ele que a parada espera.
        let mut stopping = shared.stopping.subscribe();
        // As duas conexões (a do HTTP e a do HTTPS, que também fala HTTP/2) não têm um tipo em comum.
        macro_rules! drive {
            ($connection:expr) => {{
                let mut connection = std::pin::pin!($connection);
                let ended = tokio::select! {
                    _ = connection.as_mut() => true,
                    _ = stopping.wait_for(|s| *s) => false,
                };
                if !ended {
                    // Termina o pedido em andamento e não aceita outro.
                    connection.as_mut().graceful_shutdown();
                    let _ = connection.await;
                }
            }};
        }
        #[cfg(feature = "https")]
        if let Some(https) = &shared.config.https {
            let acceptor = https.acceptor();
            tokio::spawn(async move {
                // Quem conecta e não termina de combinar a criptografia não fica com a vaga.
                let stream = tokio::select! {
                    s = tokio::time::timeout(HEADER_WAIT, acceptor.accept(stream)) => s.ok().and_then(Result::ok),
                    _ = stopping.wait_for(|s| *s) => None,
                };
                if let Some(stream) = stream {
                    let mut builder = hyper_util::server::conn::auto::Builder::new(hyper_util::rt::TokioExecutor::new());
                    builder.http1().timer(TokioTimer::new()).header_read_timeout(HEADER_WAIT).max_buf_size(CONNECTION_BUFFER);
                    builder.http2().timer(TokioTimer::new()).max_concurrent_streams(STREAMS).max_header_list_size(CONNECTION_BUFFER as u32).keep_alive_interval(HEADER_WAIT);
                    drive!(builder.serve_connection_with_upgrades(TokioIo::new(stream), service));
                }
                free(&permit);
            });
            continue;
        }
        let connection = hyper::server::conn::http1::Builder::new().timer(TokioTimer::new()).header_read_timeout(HEADER_WAIT).max_buf_size(CONNECTION_BUFFER).serve_connection(TokioIo::new(stream), service).with_upgrades();
        tokio::spawn(async move {
            drive!(connection);
            free(&permit);
        });
    }
    drop(listener);
    credentials.abort();
    #[cfg(feature = "https")]
    if let Some(task) = certificate {
        task.abort();
    }
    shared.stopping.send_replace(true);
    let _ = tokio::time::timeout(STOP_WAIT, shared.stopping.closed()).await;
}

/// A vaga de uma conexão entre as do `max_connections`.
type Place = Arc<Mutex<Option<OwnedSemaphorePermit>>>;

fn free(place: &Place) {
    drop(place.lock().unwrap_or_else(|e| e.into_inner()).take());
}

/// De quanto em quanto tempo conferir se as credenciais das conexões abertas ainda valem, e de
/// quantas em quantas vezes também as sessões (uma consulta por sessão). Sair encerra as conexões na
/// hora: isto pega a sessão que venceu ou que foi apagada por fora.
const CREDENTIALS_EVERY: Duration = Duration::from_secs(5);
const SESSIONS_EVERY: u32 = 60;

async fn watch_credentials(shared: Arc<Shared>) {
    for turn in 1u32.. {
        tokio::time::sleep(CREDENTIALS_EVERY).await;
        let now = crate::sessions::now();
        let open = shared.hub.expire(now / 1000);
        if turn % SESSIONS_EVERY != 0 || open.is_empty() {
            continue;
        }
        let (store, hub) = (shared.sessions.clone(), shared.hub.clone());
        let check = move || {
            for id in open {
                // Com o banco fora do ar, ninguém cai: confere na próxima.
                if store.get(&id).is_ok_and(|s| s.is_none_or(|s| s.expires_at <= now)) {
                    hub.session(&id).close();
                }
            }
            Ok(())
        };
        let _ = run(&shared.workers, check).await;
    }
}

// ---------------------------------------------------------------------------
// Um pedido

/// De onde veio um pedido e o número dele.
struct Caller {
    /// Quem conectou: o proxy, se houver um.
    peer: IpAddr,
    /// Quem chamou.
    ip: IpAddr,
    id: Arc<str>,
}

impl Caller {
    fn new(peer: IpAddr, headers: &HeaderMap, proxies: &[model::Network]) -> Self {
        // Um IPv4 pode chegar escrito como IPv6.
        let peer = peer.to_canonical();
        let trusted = model::in_networks(peer, proxies);
        // O número que o proxy já deu: o mesmo pedido com um número só nos dois registros.
        let given = headers.get(REQUEST_ID).and_then(|v| v.to_str().ok()).filter(|v| trusted && (1..=64).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)));
        let id = given.map_or_else(new_id, Arc::from);
        Self { peer, ip: if trusted { behind(peer, headers, proxies) } else { peer }, id }
    }
}

const REQUEST_ID: &str = "x-request-id";

fn new_id() -> Arc<str> {
    let mut bytes = [0u8; 8];
    if ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut bytes).is_err() {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        bytes = NEXT.fetch_add(1, Ordering::Relaxed).to_be_bytes();
    }
    hex(&bytes).into()
}

/// Quem chamou, pelo `X-Forwarded-For`. Cada proxy acrescenta no fim o endereço de quem lhe conectou:
/// lido do fim para o começo, o primeiro que não é um proxy de confiança é quem chamou. O que está
/// antes dele foi escrito por ele mesmo, e pode ser mentira.
fn behind(peer: IpAddr, headers: &HeaderMap, proxies: &[model::Network]) -> IpAddr {
    let all: Vec<&str> = headers.get_all("x-forwarded-for").iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(',')).map(str::trim).collect();
    let mut last = peer;
    for text in all.into_iter().rev() {
        let ip = text.parse::<IpAddr>().ok().or_else(|| text.parse::<SocketAddr>().ok().map(|a| a.ip())).or_else(|| text.strip_prefix('[')?.strip_suffix(']')?.parse().ok());
        let Some(ip) = ip else { break };
        last = ip.to_canonical();
        if !model::in_networks(last, proxies) {
            break;
        }
    }
    last
}

/// Conta a recusa de quem não é um proxy de confiança (bloqueá-lo fecharia a API para todos).
fn refused(shared: &Shared, ip: IpAddr) {
    let Some(guard) = shared.config.guard.as_ref().filter(|_| !model::in_networks(ip, &shared.config.proxies)) else { return };
    let Some(address) = guard.refused(ip) else { return };
    aylis_core::stderr_line!("API: {address} bloqueado depois de {} recusas", shared.config.block_after);
    if let Some(id) = shared.blocked {
        shared.poster.post(move |ui| fire_block(ui, id, address));
    }
}

/// Pergunta a todos os bancos, ao mesmo tempo, se eles respondem.
async fn check_databases(databases: &Databases) -> Checks {
    let checks: Vec<_> = databases
        .all
        .iter()
        .map(|(name, pool)| {
            let pool = pool.clone();
            (name.clone(), tokio::task::spawn_blocking(move || pool.and_then(|p| p.check().map_err(|e| e.to_string()))))
        })
        .collect();
    let until = tokio::time::Instant::now() + HEALTH_WAIT;
    let mut out = Vec::new();
    for (name, check) in checks {
        let error = match tokio::time::timeout_at(until, check).await {
            Ok(Ok(done)) => done.err(),
            Ok(Err(e)) => Some(e.to_string()),
            Err(_) => Some("o banco não respondeu a tempo".into()),
        };
        if let Some(e) = &error {
            aylis_core::stderr_line!("API: o banco {name} não responde: {e}");
        }
        out.push((name, error));
    }
    out
}

/// Se a API e os bancos respondem, para o Docker, o Kubernetes ou o balanceador. Com `live`, só se o
/// programa está de pé: um banco fora do ar não se conserta reiniciando a API.
async fn health(shared: &Shared, live: bool, details: bool) -> ApiResponse {
    let mut found = Checks::new();
    if !live {
        let mut last = shared.health.lock().await;
        if last.as_ref().is_none_or(|(at, _)| at.elapsed() > HEALTH_KEPT) {
            let checks = check_databases(&shared.databases).await;
            *last = Some((Instant::now(), checks));
        }
        found = last.as_ref().map(|(_, all)| all.clone()).unwrap_or_default();
    }
    let ok = found.iter().all(|(_, e)| e.is_none());
    let mut body = serde_json::json!({ "status": if ok { "ok" } else { "error" } });
    // Os nomes e os erros dos bancos, só para este computador.
    if details && !found.is_empty() {
        body["databases"] = found.into_iter().map(|(n, e)| (n, Value::from(e.unwrap_or_else(|| "ok".into())))).collect::<Map<_, _>>().into();
    }
    ApiResponse::json(&body).with_status(if ok { 200 } else { 503 }).with_header("cache-control", "no-store")
}

/// Responde um pedido: a rota e, por fora dela, o CORS, o registro e os cabeçalhos comuns.
async fn answer(shared: Arc<Shared>, request: Request<Incoming>, remote: IpAddr, place: Place) -> Response<OutBody> {
    let started = Instant::now();
    let method = request.method().clone();
    let path = request.uri().path().to_string();
    let origin = allowed_origin(&shared.config.cors, request.headers());
    let asked = Asked::new(&method, request.headers());
    let caller = Caller::new(remote, request.headers(), &shared.config.proxies);
    let health_path = &shared.config.health_path;
    if !health_path.is_empty()
        && (asked.get || asked.head)
        && let Some(rest) = path.strip_prefix(health_path.as_str()).filter(|r| matches!(*r, "" | "/live"))
    {
        // Fora do limite, das métricas e do registro: vem um a cada poucos segundos.
        let r = health(&shared, !rest.is_empty(), from_this_computer(request.headers(), caller.peer)).await;
        return to_http(r, origin, &asked, path);
    }
    let mut seen = Seen {
        #[cfg(feature = "stats")]
        trace: shared.history.as_ref().and_then(crate::history::Trace::start),
        ..Default::default()
    };
    // O pedido, para o `on_error_response` (só com ele: a cópia dos cabeçalhos custa).
    let asked_for = shared.config.error_fn.is_some().then(|| {
        let headers: Vec<(String, String)> = request.headers().iter().filter_map(|(n, v)| Some((n.as_str().to_ascii_lowercase(), v.to_str().ok()?.to_string()))).collect();
        (request.uri().query().unwrap_or_default().to_string(), headers)
    });
    let blocked = shared.config.guard.as_ref().and_then(|g| g.blocked(caller.ip));
    let result = match blocked {
        Some(left) => Err(ApiError { message: t("Acesso bloqueado por um tempo, por muitos pedidos recusados"), ..too_many(left) }),
        None => route(&shared, request, &caller, &mut seen, &place).await,
    };
    let (response, error) = match result {
        Ok(r) => (r, String::new()),
        Err(mut e) => {
            if e.status == 401 {
                e = e.with_header("www-authenticate", if shared.config.auth == ApiAuthModes::BASIC { "Basic realm=\"api\"" } else { "Bearer" });
            }
            let mut detail = e.detail.clone();
            let r = match (&shared.config.error_fn, asked_for) {
                (Some(format), Some((query, headers))) => {
                    let ctx = error_context(&shared, &caller, method.as_str(), &path, query, headers);
                    let (format, error) = (format.clone(), e.clone());
                    match run(&shared.workers, move || format(&error, &ctx)).await {
                        Ok(custom) => e.protocol_headers(custom),
                        // O formato do app falhou: o padrão, e o porquê no log.
                        Err(failed) => {
                            aylis_core::stderr_line!("API: o on_error_response falhou ({failed}); foi o problem+json");
                            detail = format!("{detail} (o on_error_response falhou: {failed})").trim().to_string();
                            e.response()
                        }
                    }
                }
                _ => e.response(),
            };
            (r, detail)
        }
    };
    if blocked.is_none() && matches!(response.status, 401 | 403 | 429) {
        refused(&shared, caller.ip);
    }
    let log = ApiLog {
        method: method.to_string(),
        path,
        status: i64::from(response.status),
        elapsed_ms: i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX),
        user: std::mem::take(&mut seen.user),
        remote: caller.ip.to_string(),
        error,
        id: caller.id.to_string(),
    };
    let path = log.path.clone();
    let mut log = log;
    let mut out = to_http(response, origin, &asked, path);
    if !shared.config.cors.is_empty() {
        // Em toda resposta, também na de quem não mandou a origem (uma imagem): guardada pelo
        // navegador, ela serviria depois a uma chamada que precisa do CORS.
        out.headers_mut().append("vary", HeaderValue::from_static("Origin"));
    }
    let kind = out.headers().get("content-type").and_then(|v| v.to_str().ok()).is_some_and(can_pack);
    if seen.packs && kind && !out.headers().get_all("vary").iter().any(|v| v == "Accept-Encoding") {
        // Também na que não foi compactada: um cache do caminho não a dá a quem aceita a outra.
        out.headers_mut().append("vary", HeaderValue::from_static("Accept-Encoding"));
    }
    if let Ok(id) = HeaderValue::from_str(&caller.id) {
        out.headers_mut().insert(REQUEST_ID, id);
    }
    log.status = i64::from(out.status().as_u16());
    #[cfg(feature = "stats")]
    let mut route_name: Option<Arc<str>> = None;
    if let Some(metrics) = shared.metrics.as_ref().filter(|_| !seen.stats) {
        // O que não é de rota nenhuma soma num lugar só: quem varre a API não cria mil nomes.
        let counters = seen.counters.take().unwrap_or_else(|| metrics.route("-"));
        let counted = seen.counted(Some(counters.clone()));
        match out.body_mut() {
            Either::Left(memory) => counted.sent(hyper::body::Body::size_hint(memory).exact().unwrap_or(0)),
            Either::Right(Either::Left(file)) => file.counted = counted,
            // Cada mensagem já conta.
            Either::Right(Either::Right(_)) => {}
        }
        #[cfg(feature = "stats")]
        {
            route_name = Some(counters.name.clone());
        }
        seen.attending.take().unwrap_or_else(|| counters.start()).done(out.status().as_u16(), u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX));
    }
    #[cfg(feature = "stats")]
    if let (Some(trace), Some(name)) = (seen.trace.take(), route_name) {
        trace.answered(name, &log.method, &log.path, caller.ip, &log.user, out.status().as_u16());
    }
    if !seen.stats || log.status >= 400 {
        record(&shared, log);
    }
    out
}

/// A linha no terminal e o `on_request`.
fn record(shared: &Shared, log: ApiLog) {
    if let Some(out) = &shared.log {
        // O `{:?}` escapa quebras de linha: quem chama não escreve uma linha falsa no log.
        let user = if log.user.is_empty() { "-".to_string() } else { format!("{:?}", log.user) };
        out.line(format!("{} {} {} {} ms {} {user} {}", log.method, log.path, log.status, log.elapsed_ms, log.remote, log.id));
    }
    if !log.error.is_empty() {
        aylis_core::stderr_line!("API: {} {} [{}]: {}", log.method, log.path, log.id, log.error);
    }
    if let Some(id) = shared.notify {
        let pending = shared.pending_events.clone();
        if pending.fetch_add(1, Ordering::Relaxed) >= PENDING_EVENTS {
            pending.fetch_sub(1, Ordering::Relaxed);
            return;
        }
        shared.poster.post(move |ui| {
            pending.fetch_sub(1, Ordering::Relaxed);
            fire_log(ui, id, &log);
        });
    }
}

/// O `ApiContext` do `on_error_response`: o pedido como veio (sem o corpo), quem chamou e o
/// que as rotas dividem. Sem o usuário: o erro pode ter vindo antes de saber quem é.
fn error_context(shared: &Arc<Shared>, caller: &Caller, method: &str, path: &str, query: String, headers: Vec<(String, String)>) -> ApiContext {
    let config = &shared.config;
    ApiContext {
        user: None,
        method: method.to_string(),
        path: path.to_string(),
        query,
        headers: Arc::new(headers),
        body: Arc::default(),
        incoming: None,
        remote: caller.ip.to_string(),
        id: caller.id.clone(),
        states: shared.states.clone(),
        poster: Some(shared.poster.clone()),
        session: None,
        tokens: config.signer.clone().map(|s| s as Arc<dyn TokenMaker>),
        sessions: Some(shared.sessions.clone()),
        limits: Some(shared.limits.clone()),
        metrics: shared.metrics.clone(),
        databases: shared.databases.clone(),
        hub: shared.hub.clone(),
        route: Arc::from(""),
    }
}

fn too_late() -> ApiError {
    ApiError::new(504, t("O pedido demorou demais"))
}

/// O que se sabe de um pedido enquanto ele é conferido, para o registro e as métricas.
#[derive(Default)]
struct Seen {
    user: String,
    counters: Option<Arc<Counters>>,
    attending: Option<Attending>,
    #[cfg(feature = "stats")]
    trace: Option<Arc<crate::history::Trace>>,
    /// É da página das estatísticas, que se relê sozinha: não muda os números que mostra.
    stats: bool,
    /// A resposta muda com o `Accept-Encoding`, também quando não foi compactada.
    packs: bool,
}

impl Seen {
    /// Onde somar os bytes deste pedido.
    fn counted(&self, counters: Option<Arc<Counters>>) -> Counted {
        Counted {
            counters,
            #[cfg(feature = "stats")]
            trace: self.trace.clone(),
        }
    }
}

/// O pedido conferido, pronto para o código do app.
enum Ready {
    Answer(ApiResponse),
    Run(Box<Run>),
    Open(Box<Opening>),
}

/// Um handler a rodar.
struct Run {
    handler: RouteFn,
    request: ApiRequest,
    ctx: ApiContext,
    entry: Arc<Entry>,
    hold: Hold,
    /// A resposta dele serve também a quem espera por uma igual.
    fill: Option<Fill>,
    encoding: Option<Encoding>,
}

/// Uma conexão que vai ficar aberta, já conferida.
struct Opening {
    live: Live,
    request: ApiRequest,
    ctx: ApiContext,
    opened: Opened,
    /// A maior mensagem aceita.
    limit: usize,
    /// No WebSocket: a conexão e os cabeçalhos que a aceitam.
    upgrade: Option<(hyper::upgrade::OnUpgrade, Vec<(String, String)>)>,
}

/// O prazo vale para o pedido todo. Na rota que recebe um arquivo, só até o handler começar: daí em
/// diante conta o tempo sem chegar nada (o [`IncomingReader`]), e não o tamanho do arquivo.
async fn route(shared: &Arc<Shared>, request: Request<Incoming>, caller: &Caller, seen: &mut Seen, place: &Place) -> Result<ApiResponse, ApiError> {
    let until = tokio::time::Instant::now() + shared.config.timeout;
    match tokio::time::timeout_at(until, prepare(shared, request, caller, seen)).await.map_err(|_| too_late())?? {
        Ready::Answer(r) => Ok(r),
        Ready::Run(work) => {
            let Run { handler, request, ctx, entry, hold, fill, encoding } = *work;
            let stream = entry.stream_body;
            // As travas vão com o handler, e não com o pedido: num prazo estourado, ele ainda roda.
            let job = move || {
                // O `Err` do handler: o `on_error_response` fica sabendo que é do app.
                let mut result = handler(&request, &ctx).map_err(|mut e| {
                    e.from_handler = true;
                    e
                });
                if let (Some(fill), Some(rule)) = (fill, &entry.cache) {
                    result = fill.finish(rule, encoding, result);
                }
                // Antes de responder: quem gravou e lê em seguida já encontra o novo.
                if !entry.clears.is_empty() && result.as_ref().is_ok_and(|r| r.status < 400) {
                    cache::names(&entry.clears, &request).iter().for_each(|n| ctx.clear_cache(n));
                }
                hold.end(&result);
                result.map(|r| cache::pack(r, encoding))
            };
            if !stream {
                return tokio::time::timeout_at(until, run(&shared.workers, job)).await.map_err(|_| too_late())?;
            }
            let permit = tokio::time::timeout_at(until, shared.uploads.clone().acquire_owned()).await.map_err(|_| too_late())?.map_err(ApiError::internal)?;
            run_with(permit, job).await
        }
        Ready::Open(opening) => open(shared, *opening, until, place).await,
    }
}

/// Chama a função do app que abre a conexão (ela ainda pode recusar, com um status comum) e deixa a
/// conexão aberta.
async fn open(shared: &Arc<Shared>, opening: Opening, until: tokio::time::Instant, place: &Place) -> Result<ApiResponse, ApiError> {
    let Opening { live, request, ctx, opened, limit, upgrade } = opening;
    let (first, req, socket, c) = (live.open.clone(), request.clone(), opened.socket.clone(), ctx.clone());
    tokio::time::timeout_at(until, run(&shared.workers, move || first(&req, &socket, &c))).await.map_err(|_| too_late())??;
    let (ping, stopping) = (shared.config.socket_ping, shared.stopping.subscribe());
    if let Some((upgrade, headers)) = upgrade {
        let workers = shared.workers.clone();
        let runner: Runner = Arc::new(move |job| {
            let workers = workers.clone();
            Box::pin(async move { run(&workers, job).await })
        });
        tokio::spawn(Conversation::new(opened, live, request, ctx, limit, ping, stopping, runner).run(upgrade));
        return Ok(ApiResponse { status: 101, headers, body: Vec::new(), source: None });
    }
    free(place);
    let body = live::events(opened, ping, stopping);
    let r = ApiResponse { status: 200, headers: vec![("content-type".into(), "text/event-stream".into())], body: Vec::new(), source: Some(Source::Live(body)) };
    // Sem guardar nem juntar no caminho: o nginx seguraria os eventos até encher um pedaço.
    Ok(r.with_header("cache-control", "no-cache").with_header("x-accel-buffering", "no").with_header("connection", "close"))
}

/// Um arquivo do site: lido (e compactado na primeira vez) fora das threads da rede.
async fn site_file(shared: &Arc<Shared>, site: Arc<Site>, head: &hyper::http::request::Parts) -> Result<ApiResponse, ApiError> {
    const ALLOW: &str = "GET, HEAD, OPTIONS";
    if head.method == Method::OPTIONS {
        return Ok(ApiResponse::no_content().with_header("allow", ALLOW));
    }
    if head.method != Method::GET && head.method != Method::HEAD {
        return Err(ApiError::new(405, t("Método não aceito nesta rota")).with_header("allow", ALLOW));
    }
    let header = |name: &str| head.headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or_default();
    let wanted = Wanted { path: head.uri.path().to_string(), query: head.uri.query().map(str::to_string), page: header("accept").contains("text/html"), accepts: Accepts::new(&head.headers), ranged: head.headers.contains_key("range") };
    run(&shared.workers, move || site.answer(&wanted)).await
}

async fn prepare(shared: &Arc<Shared>, request: Request<Incoming>, caller: &Caller, seen: &mut Seen) -> Result<Ready, ApiError> {
    let config = &shared.config;
    let table = shared.table.read().map(|t| t.clone()).unwrap_or_default();
    // Uma página pede dezenas de arquivos: eles não contam no limite, que é das rotas.
    let site = {
        let path = request.uri().path();
        table.site(path).filter(|_| path != config.metrics_path && table.find(path).is_none()).cloned()
    };
    if config.rate_limit > 0 && site.is_none() {
        shared.limits.rate_address(caller.ip, config.rate_limit).await?;
    }
    let accepts = Accepts::new(request.headers());
    let (mut head, body) = request.into_parts();
    let path = head.uri.path().to_string();
    if !config.metrics_path.is_empty() && path == config.metrics_path && head.method == Method::GET {
        return metrics_page(shared, &head.headers, caller.peer).map(Ready::Answer);
    }
    if head.method == Method::GET
        && let Some(r) = table.docs.as_ref().and_then(|d| d.answer(&head.uri, &head.headers, caller.peer, accepts))
    {
        seen.packs = config.compression != ApiCompression::None;
        return Ok(Ready::Answer(r));
    }
    if head.method == Method::GET
        && let Some(page) = table.stats.as_ref().filter(|p| p.has(&path))
        && let Some(r) = stats_page(shared, page, &head, caller.peer, accepts).await?
    {
        seen.stats = true;
        seen.packs = config.compression != ApiCompression::None;
        return Ok(Ready::Answer(cache::pack(r, page.encoding(accepts))));
    }
    if let Some(site) = site {
        seen.counters = site.counters.clone();
        seen.attending = site.counters.as_ref().map(Counters::start);
        return site_file(shared, site, &head).await.map(Ready::Answer);
    }
    let (entries, found_params) = table.find(&path).ok_or_else(|| ApiError::not_found(""))?;
    let allow = || {
        let mut verbs: Vec<&str> = entries.iter().map(|e| e.method.verb()).collect();
        verbs.push("OPTIONS");
        verbs.join(", ")
    };
    if head.method == Method::OPTIONS {
        // O pedido prévio do CORS (os cabeçalhos da origem entram no `to_http`).
        let mut r = ApiResponse::no_content().with_header("allow", allow());
        if head.headers.contains_key("access-control-request-method") && allowed_origin(&config.cors, &head.headers).is_some() {
            let key = if config.auth.has(ApiAuth::ApiKey) { format!(", {}", config.api_key_header) } else { String::new() };
            let mut params: Vec<&str> = entries.iter().flat_map(|e| &e.params).filter(|p| p.place == ParamPlace::Header).map(|p| p.name.as_str()).collect();
            if entries.iter().any(|e| matches!(e.repeat, ApiRepeat::Key | ApiRepeat::KeyRequired)) {
                params.push(REPEAT_HEADER);
            }
            params.extend(config.cors_headers.iter().map(String::as_str).filter(|h| *h != "*"));
            let any = config.cors_headers.iter().any(|h| h == "*");
            // O `*` do próprio CORS não vale com o `Authorization`, e navegadores antigos não o
            // conhecem: vão os nomes pedidos. Só nomes: o texto volta na resposta.
            let asked = head.headers.get("access-control-request-headers").filter(|_| any).and_then(|v| v.to_str().ok()).unwrap_or_default();
            params.extend(asked.split(',').map(str::trim).filter(|h| model::header_name(h)));
            let extra = if params.is_empty() { String::new() } else { format!(", {}", params.join(", ")) };
            r = r
                .with_header("access-control-allow-methods", allow())
                .with_header("access-control-allow-headers", format!("authorization, content-type{key}{extra}"))
                .with_header("access-control-max-age", "600");
            if any {
                r = r.with_header("vary", "Access-Control-Request-Headers");
            }
        }
        return Ok(Ready::Answer(r));
    }
    // O HEAD é o GET sem o corpo.
    let verb = if head.method == Method::HEAD { "GET" } else { head.method.as_str() };
    let Some(entry) = entries.iter().find(|e| e.method.verb() == verb).cloned() else {
        return Err(ApiError::new(405, t("Método não aceito nesta rota")).with_header("allow", allow()));
    };
    if entry.kind.is_live() && head.method == Method::HEAD {
        return Err(ApiError::new(405, t("Método não aceito nesta rota")).with_header("allow", allow()));
    }
    seen.packs = entry.compression != ApiCompression::None;
    let encoding = accepts.choose(entry.compression);
    seen.counters = entry.counters.clone();
    seen.attending = entry.counters.as_ref().map(Counters::start);
    let mut raw_path: HashMap<String, String> = HashMap::new();
    for (name, value) in &found_params {
        raw_path.insert(name.clone(), decode(value, false).ok_or_else(|| ApiError::invalid(name, t("valor inválido")))?);
    }
    let mut headers: Vec<(String, String)> = head.headers.iter().map(|(k, v)| (k.to_string(), String::from_utf8_lossy(v.as_bytes()).into_owned())).collect();
    let mut accepted = None;
    if entry.kind == ApiRouteKind::WebSocket {
        match live::accept(&head.headers, &config.cors) {
            Ok(a) => accepted = Some(a),
            Err(e) if e.status == 426 => return Ok(Ready::Answer(e.response().with_header("upgrade", "websocket").with_header("connection", "Upgrade").with_header("sec-websocket-version", "13"))),
            Err(e) => return Err(e),
        }
        if let Some((name, value)) = live::credential_in_protocol(&head.headers, &config.api_key_header).filter(|(name, _)| !headers.iter().any(|(n, _)| n == name)) {
            headers.push((name, value));
        }
    }
    let mut ctx = ApiContext {
        user: None,
        method: head.method.to_string(),
        path: path.clone(),
        query: head.uri.query().unwrap_or_default().to_string(),
        headers: Arc::new(headers),
        body: Arc::default(),
        incoming: None,
        remote: caller.ip.to_string(),
        id: caller.id.clone(),
        states: shared.states.clone(),
        poster: Some(shared.poster.clone()),
        session: None,
        tokens: config.signer.clone().map(|s| s as Arc<dyn TokenMaker>),
        sessions: Some(shared.sessions.clone()),
        limits: Some(shared.limits.clone()),
        metrics: shared.metrics.clone(),
        databases: shared.databases.clone(),
        hub: shared.hub.clone(),
        route: entry.name.clone(),
    };
    let rate = |by: &str| shared.limits.rate(code(&[b"rate", entry.code.as_bytes(), by.as_bytes()]), entry.rate_limit);
    // Pelo endereço, antes de tudo: segura também quem tenta adivinhar uma credencial.
    if entry.rate_limit > 0 && (entry.rate_by == ApiRateBy::Address || entry.rate_by == ApiRateBy::Caller && entry.access == ApiAccess::Public) {
        rate(&ctx.remote).await?;
    }

    // Quem chama e o que pode, antes de ler o corpo.
    if entry.access == ApiAccess::Authenticated {
        let (user, session) = identify(shared, &table, &ctx).await?;
        seen.user = user.id.clone();
        if !entry.permissions.iter().all(|p| user.can(p)) {
            return Err(ApiError::forbidden());
        }
        ctx.user = Some(user);
        ctx.session = session;
    }
    match &ctx.user {
        _ if entry.rate_limit == 0 => {}
        Some(user) if entry.rate_by == ApiRateBy::Caller => rate(&format!("@{}", user.id)).await?,
        _ if entry.rate_by == ApiRateBy::Everyone => rate("").await?,
        _ => {}
    }

    let limit = entry.max_body.unwrap_or(config.max_body as u64);
    let too_big = || ApiError::new(413, tf("O corpo do pedido passa de {0} bytes", &[&limit]));
    if head.headers.get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok()).is_some_and(|n| n > limit) {
        return Err(too_big());
    }
    if entry.kind.is_live() {
        let request = read_params(&entry.params, &entry.rules, &raw_path, &ctx, None)?;
        let live = entry.live.clone().ok_or_else(|| ApiError { detail: "a rota não tem handler no código".into(), ..ApiError::not_implemented() })?;
        let permit = shared.sockets.clone().try_acquire_owned().map_err(|_| ApiError { retry_after: Some(5), ..ApiError::unavailable("o max_sockets foi atingido") })?;
        // Uma conexão não vale mais que o token que a abriu; a de uma sessão vale enquanto ela durar.
        let expires = if ctx.user.is_some() && ctx.session.is_none() { ctx.header("authorization").and_then(|a| a.split_once(' ')).and_then(|(_, token)| crate::token::expiry(token.trim())) } else { None };
        let opened = Opened::new(&ctx, expires, config.sockets_per_user, permit, seen.counted(entry.counters.clone()))?;
        let upgrade = match accepted {
            Some(headers) => Some((head.extensions.remove::<hyper::upgrade::OnUpgrade>().ok_or_else(|| ApiError::internal("a conexão não aceita virar um WebSocket"))?, headers)),
            None => None,
        };
        return Ok(Ready::Open(Box::new(Opening { live, request, ctx, opened, limit: usize::try_from(limit).unwrap_or(usize::MAX), upgrade })));
    }
    let mut form = None;
    if entry.stream_body {
        let reader = IncomingReader { body, handle: tokio::runtime::Handle::current(), chunk: Bytes::new(), limit, received: 0, idle: config.timeout, counted: seen.counted(entry.counters.clone()) };
        ctx.incoming = Some(Arc::new(Mutex::new(Some(Box::new(reader)))));
    } else {
        let bytes = match Limited::new(body, usize::try_from(limit).unwrap_or(usize::MAX)).collect().await {
            Ok(b) => Vec::from(b.to_bytes()),
            Err(e) if e.is::<http_body_util::LengthLimitError>() => return Err(too_big()),
            Err(_) => return Err(ApiError::bad_request(t("Não consegui ler o corpo do pedido"))),
        };
        seen.counted(entry.counters.clone()).received(bytes.len() as u64);
        if entry.params.iter().any(|p| p.kind.is_file()) {
            // Um corpo grande leva tempo para separar: fora das threads da rede. Os arquivos ficam só
            // nos campos, e não também no `ctx.body()`.
            let kind = ctx.header("content-type").unwrap_or_default().to_string();
            form = Some(tokio::task::spawn_blocking(move || read_form(&kind, bytes)).await.map_err(ApiError::internal)??);
        } else {
            ctx.body = Arc::new(bytes);
        }
    }
    let request = read_params(&entry.params, &entry.rules, &raw_path, &ctx, form)?;

    let handler = entry.handler.clone().ok_or_else(|| ApiError { detail: "a rota não tem handler no código".into(), ..ApiError::not_implemented() })?;
    let mut fill = None;
    if let Some(rule) = &entry.cache {
        // O HEAD aproveita o que houver, mas não guarda: o handler pode responder a ele sem o corpo.
        let found = shared.hub.cache.find(&rule.key(&entry.code, &request, &ctx), head.method == Method::GET, || cache::names(&rule.names, &request), rule.time);
        let saved = match found {
            Found::Hit(saved) => Some(saved),
            Found::Wait(mut waiting) => waiting.wait_for(Option::is_some).await.ok().and_then(|s| s.clone()),
            Found::Lead(f) => {
                fill = Some(f);
                None
            }
            Found::Miss => None,
        };
        if let Some(saved) = saved {
            if let Some(c) = &entry.counters {
                c.cached.fetch_add(1, Ordering::Relaxed);
            }
            return Ok(Ready::Answer(saved.response(encoding)));
        }
    }
    let mut hold = Hold::default();
    match take(shared, &entry, &request, &ctx, &mut hold).await {
        Ok(None) => Ok(Ready::Run(Box::new(Run { handler, request, ctx, entry, hold, fill, encoding }))),
        other => {
            // Antes de responder: quem tenta de novo na hora não encontra a trava deste.
            hold.give_back().await;
            let saved = other?.unwrap_or_default();
            let r = ApiResponse { status: saved.status, headers: saved.headers, body: saved.body.unwrap_or_default(), source: None };
            Ok(Ready::Answer(r.with_header("idempotency-replayed", "true")))
        }
    }
}

/// Pega o que a rota pede antes de rodar: a vez do valor, a vaga e o lugar de quem não pode repetir.
/// `Some`: já foi atendido, e esta é a resposta.
async fn take(shared: &Shared, entry: &Entry, request: &ApiRequest, ctx: &ApiContext, hold: &mut Hold) -> Result<Option<ApiSaved>, ApiError> {
    if let Some((key, mark)) = repeat_key(entry, request, ctx)?
        && let Some(saved) = shared.limits.begin(key, mark, entry.repeat_time, hold).await?
    {
        return Ok(Some(saved));
    }
    let mut wants = Vec::new();
    // A trava antes da vaga: quem espera por um valor não ocupa a rota.
    if let Some(key) = lock_key(entry, request, ctx) {
        wants.push(Want { key, limit: 1, busy: busy_with_the_same });
    }
    if entry.max_concurrent > 0 {
        wants.push(Want { key: code(&[b"route", entry.code.as_bytes()]), limit: entry.max_concurrent, busy: busy_route });
    }
    shared.limits.enter(&wants, entry.when_busy == ApiBusy::Wait, hold).await?;
    Ok(None)
}

/// O cabeçalho com que quem chama numera o pedido, para poder repeti-lo sem medo.
const REPEAT_HEADER: &str = "idempotency-key";

/// A chave de um pedido que não pode repetir e a marca do conteúdo dele; `None`: não se confere.
fn repeat_key(entry: &Entry, request: &ApiRequest, ctx: &ApiContext) -> Result<Option<(String, String)>, ApiError> {
    let given = ctx.header(REPEAT_HEADER).map(str::trim).filter(|k| !k.is_empty());
    let mark = if entry.params.iter().any(|p| p.kind.is_file()) {
        // Pelos valores: a marca entre as partes de um formulário é outra a cada envio.
        let values = serde_json::to_string(&request.values).unwrap_or_default();
        let files = entry.params.iter().filter_map(|p| request.files.get(&p.name)).flatten();
        let mut parts: Vec<&[u8]> = vec![ctx.path.as_bytes(), ctx.query.as_bytes(), values.as_bytes()];
        parts.extend(files.map(|f| f.bytes.as_slice()));
        code(&parts)
    } else {
        code(&[ctx.path.as_bytes(), ctx.query.as_bytes(), &ctx.body])
    };
    // De quem é: a chave de uma pessoa não devolve a resposta de outra.
    let who = ctx.user.as_ref().map(|u| u.id.as_str()).unwrap_or_default();
    let key = match (entry.repeat, given) {
        (ApiRepeat::Off, _) | (ApiRepeat::Key, None) => return Ok(None),
        (ApiRepeat::KeyRequired, None) => return Err(ApiError::invalid("Idempotency-Key", t("obrigatório"))),
        (ApiRepeat::Key | ApiRepeat::KeyRequired, Some(k)) if k.len() > 255 => return Err(ApiError::invalid("Idempotency-Key", tf("tamanho máximo: {0}", &[&255]))),
        (ApiRepeat::Key | ApiRepeat::KeyRequired, Some(k)) => code(&[b"repeat", entry.code.as_bytes(), who.as_bytes(), k.as_bytes()]),
        (ApiRepeat::Content, _) => {
            let from = if ctx.user.is_some() { "" } else { ctx.remote.as_str() };
            code(&[b"same", entry.code.as_bytes(), who.as_bytes(), from.as_bytes(), mark.as_bytes()])
        }
    };
    Ok(Some((key, mark)))
}

/// A chave do `lock_by`; `None` sem ele, ou se um dos valores não veio.
fn lock_key(entry: &Entry, request: &ApiRequest, ctx: &ApiContext) -> Option<String> {
    if entry.lock.is_empty() {
        return None;
    }
    let mut parts = vec!["lock".to_string(), entry.lock_name.clone()];
    for part in &entry.lock {
        let value = match part {
            LockPart::Param(name) => request.values.get(name),
            LockPart::Claim(name) => ctx.user.as_ref()?.claims.get(name),
            LockPart::User => {
                parts.push(ctx.user.as_ref()?.id.clone());
                continue;
            }
            LockPart::Address => {
                parts.push(ctx.remote.clone());
                continue;
            }
        };
        // Um número no caminho de uma rota e no corpo de outra é o mesmo valor.
        parts.push(match value? {
            Value::Null => return None,
            Value::String(s) => s.clone(),
            other => other.to_string(),
        });
    }
    Some(code(&parts.iter().map(|p| p.as_bytes()).collect::<Vec<_>>()))
}

/// Quem pode ver as métricas: quem tem o token ou, sem um configurado, só este computador.
fn sees_metrics(shared: &Shared, headers: &HeaderMap, peer: IpAddr) -> bool {
    match &shared.config.metrics_token {
        // As duas marcas, e não os textos: o tempo da comparação não conta nada do token.
        Some(token) => headers.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).is_some_and(|t| code(&[t.trim().as_bytes()]) == code(&[token.as_bytes()])),
        None => from_this_computer(headers, peer),
    }
}

/// Quem pode ver as estatísticas (o `stats` do servidor).
fn sees_stats(shared: &Shared, headers: &HeaderMap, peer: IpAddr) -> bool {
    match shared.config.stats {
        ApiStats::Auto => sees_metrics(shared, headers, peer),
        ApiStats::Local => from_this_computer(headers, peer),
        ApiStats::Public => true,
        ApiStats::Off => false,
    }
}

/// Um arquivo da página das estatísticas (`None`: não existe) ou os números dela.
async fn stats_page(shared: &Arc<Shared>, page: &Page, head: &hyper::http::request::Parts, peer: IpAddr, accepts: Accepts) -> Result<Option<ApiResponse>, ApiError> {
    let path = head.uri.path();
    let number = match page.rest(path) {
        Some(rest @ ("/data.json" | "/history.json" | "/calls.json")) => rest,
        _ => {
            // A página não tem número nenhum: com um token, ela mesma o pede. Sem ele, para quem está
            // fora ela não existe.
            let open = match shared.config.stats {
                ApiStats::Auto => shared.config.metrics_token.is_some() || from_this_computer(&head.headers, peer),
                _ => sees_stats(shared, &head.headers, peer),
            };
            return Ok(if open { page.answer(path, head.uri.query(), accepts) } else { None });
        }
    };
    if !sees_stats(shared, &head.headers, peer) {
        // Sem token a pedir, para quem está fora a página não existe.
        return if shared.config.stats == ApiStats::Local { Ok(None) } else { Err(ApiError::unauthorized()) };
    }
    let json = |value: &Value| Ok(Some(ApiResponse::json(value).with_header("cache-control", "no-store")));
    if number == "/data.json" {
        let mut data = shared.metrics.as_ref().map(|m| m.stats(shared.databases.pools())).unwrap_or_default();
        data["title"] = shared.config.title.as_str().into();
        // Por quantos dias os números ficam guardados (0: só os de agora) e se há a lista das chamadas.
        (data["days"], data["calls"]) = (0.into(), false.into());
        #[cfg(feature = "stats")]
        if let Some(h) = &shared.history {
            (data["days"], data["calls"]) = (h.days.into(), (h.keep > 0).into());
        }
        return json(&data);
    }
    #[cfg(feature = "stats")]
    if let Some(history) = shared.history.clone() {
        let query = |name: &str| head.uri.query().unwrap_or_default().split('&').filter_map(|p| p.split_once('=')).find(|(n, _)| *n == name).map(|(_, v)| decode(v, true).unwrap_or_default());
        let failed = |e: aylis_db::DbError| ApiError::internal(format!("as estatísticas: {e}"));
        if number == "/history.json" {
            let (minutes, step) = (query("minutes").unwrap_or("60".into()), query("step").unwrap_or("60".into()));
            let period = history.period(&minutes, &step).ok_or_else(|| ApiError::invalid("minutes", t("valor inválido")))?;
            return json(&run(&shared.workers, move || history.read(period, crate::metrics::now_ms() / 1000).map_err(failed)).await?);
        }
        let route = query("route").unwrap_or_default();
        let before = query("before").map(|b| b.parse::<i64>()).transpose().map_err(|_| ApiError::invalid("before", t("precisa ser um número inteiro")))?;
        return json(&run(&shared.workers, move || history.calls(&route, before).map_err(failed)).await?);
    }
    Err(ApiError::not_found(""))
}

/// As métricas para o Prometheus.
fn metrics_page(shared: &Shared, headers: &HeaderMap, peer: IpAddr) -> Result<ApiResponse, ApiError> {
    if !sees_metrics(shared, headers, peer) {
        return Err(ApiError::unauthorized());
    }
    let mut text = shared.metrics.as_ref().map(|m| m.prometheus()).unwrap_or_default();
    text.push_str(&crate::metrics::databases(shared.databases.pools()));
    Ok(ApiResponse::bytes("text/plain; version=0.0.4; charset=utf-8", text.into_bytes()))
}

/// Roda código do app numa thread do servidor; um pânico vira um 500.
async fn run<T: Send + 'static>(threads: &Arc<Semaphore>, job: impl FnOnce() -> Result<T, ApiError> + Send + 'static) -> Result<T, ApiError> {
    let permit = threads.clone().acquire_owned().await.map_err(ApiError::internal)?;
    run_with(permit, job).await
}

async fn run_with<T: Send + 'static>(permit: OwnedSemaphorePermit, job: impl FnOnce() -> Result<T, ApiError> + Send + 'static) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(move || {
        // A vaga é da thread, e não do pedido: num prazo estourado, o código continua rodando.
        let _permit = permit;
        catch_unwind(AssertUnwindSafe(job)).unwrap_or_else(|panic| {
            Err(ApiError::internal(format!("pânico no handler: {}", panic_text(&*panic))))
        })
    })
    .await
    .map_err(ApiError::internal)?
}

pub(crate) fn panic_text(panic: &(dyn std::any::Any + Send)) -> String {
    panic.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| panic.downcast_ref::<String>().cloned()).unwrap_or_default()
}

/// Quem fez o pedido (e a sessão dele), pela credencial que veio e, se houver, pelo `auth_handler`.
async fn identify(shared: &Arc<Shared>, table: &Table, ctx: &ApiContext) -> Result<(ApiUser, Option<String>), ApiError> {
    let (credentials, session) = credentials(shared, table, ctx).await?.ok_or_else(ApiError::unauthorized)?;
    let user = match (&shared.config.auth_fn, credentials) {
        (Some(check), credentials) => {
            let (check, mut ctx) = (check.clone(), ctx.clone());
            ctx.session = session.clone();
            run(&shared.workers, move || check(&credentials, &ctx)).await?
        }
        (None, ApiCredentials::Token(user) | ApiCredentials::OpenId { user, .. }) => user,
        (None, _) => return Err(ApiError::unauthorized()),
    };
    Ok((user, session))
}

/// A credencial do pedido, entre as que o servidor aceita; um token já sai conferido.
async fn credentials(shared: &Arc<Shared>, table: &Table, ctx: &ApiContext) -> Result<Option<(ApiCredentials, Option<String>)>, ApiError> {
    let config = &shared.config;
    let scheme = |name: &str| {
        let (found, rest) = ctx.header("authorization")?.split_once(' ')?;
        found.eq_ignore_ascii_case(name).then(|| rest.trim())
    };
    if let Some(token) = scheme("bearer") {
        if config.auth.has(ApiAuth::Jwt)
            && let Some((user, session)) = config.signer.as_ref().and_then(|s| s.verify(token))
        {
            if let Some(id) = &session {
                // Cancelar vale na hora: sem a sessão aberta, o token não serve, mesmo no prazo.
                let (store, id) = (shared.sessions.clone(), id.clone());
                if !run(&shared.workers, move || store.get(&id)).await?.is_some_and(|s| s.expires_at > crate::sessions::now()) {
                    return Ok(None);
                }
            }
            return Ok(Some((ApiCredentials::Token(user), session)));
        }
        #[cfg(feature = "openid")]
        if !table.providers.is_empty()
            && let Some(issuer) = crate::openid::issuer_of(token)
            && let Some(provider) = table.providers.iter().find(|p| p.issued(&issuer))
        {
            return Ok(provider.verify(token).await?.map(|user| (ApiCredentials::OpenId { provider: provider.name.clone(), user }, None)));
        }
        #[cfg(not(feature = "openid"))]
        let _ = table;
    }
    if config.auth.has(ApiAuth::ApiKey)
        && let Some(key) = ctx.header(&config.api_key_header).filter(|k| !k.is_empty())
    {
        return Ok(Some((ApiCredentials::ApiKey(key.to_string()), None)));
    }
    if config.auth.has(ApiAuth::Basic)
        && let Some(text) = scheme("basic").and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok()).and_then(|b| String::from_utf8(b).ok())
        && let Some((user, password)) = text.split_once(':')
    {
        return Ok(Some((ApiCredentials::Basic { user: user.to_string(), password: password.to_string() }, None)));
    }
    Ok(config.auth.has(ApiAuth::Custom).then_some((ApiCredentials::Custom, None)))
}

// ---------------------------------------------------------------------------
// Os parâmetros

/// Lê e confere todos os parâmetros; o erro traz todos os que estão errados.
fn read_params(params: &[Param], rules: &[model::Rule], path: &HashMap<String, String>, ctx: &ApiContext, form: Option<Form>) -> Result<ApiRequest, ApiError> {
    let query = if params.iter().any(|p| matches!(p.place, ParamPlace::Query | ParamPlace::Form)) { parse_query(&ctx.query).ok_or_else(|| ApiError::bad_request(t("A query do endereço é inválida")))? } else { Vec::new() };
    let wants_body = params.iter().any(|p| matches!(p.place, ParamPlace::Body | ParamPlace::Form));
    // O `form` lê o corpo quando há corpo, e a query quando não há.
    let has_body = form.is_some() || !ctx.body.is_empty();
    // O corpo em formulário vale como o JSON: o `x-www-form-urlencoded` e o `multipart/form-data`
    // (os clientes que mandam formulário, um `curl -d`). Com arquivos, já veio separado.
    let form = match form {
        None if wants_body && !ctx.body.is_empty() => read_form_body(ctx)?,
        form => form,
    };
    let body = if wants_body && form.is_none() { read_body(ctx)? } else { Map::new() };
    let mut files: HashMap<String, Vec<ApiFile>> = HashMap::new();
    let in_form = form.is_some();
    let mut form = form.unwrap_or_default();
    let mut values = Map::new();
    let mut wrong: Vec<crate::ApiFieldError> = Vec::new();
    let mut fail = |field: String, message: String, rule: &str| wrong.push(crate::ApiFieldError { field, message, rule: rule.to_string() });
    // Os que vieram no pedido (um padrão não conta para as regras).
    let mut sent: HashSet<&str> = HashSet::new();
    for p in params {
        let found: Option<Result<Value, Invalid>> = match p.place {
            ParamPlace::Path => path.get(&p.name).map(|v| p.from_text(v)),
            ParamPlace::Header => ctx.header(&p.name).map(|v| p.from_text(v)),
            ParamPlace::Query if p.kind == ParamType::List => {
                let items: Vec<Value> = query.iter().filter(|(n, _)| p.named(n)).map(|(_, v)| Value::String(v.clone())).collect();
                (!items.is_empty()).then(|| Value::Array(items)).map(|v| p.check(&v).map(|()| v))
            }
            ParamPlace::Query => query.iter().find(|(n, _)| p.named(n)).map(|(_, v)| p.from_text(v)),
            ParamPlace::Form if !has_body && p.kind == ParamType::List => {
                let items: Vec<Value> = query.iter().filter(|(n, _)| p.named(n)).map(|(_, v)| Value::String(v.clone())).collect();
                (!items.is_empty()).then(|| Value::Array(items)).map(|v| p.check(&v).map(|()| v))
            }
            ParamPlace::Form if !has_body => query.iter().find(|(n, _)| p.named(n)).map(|(_, v)| p.from_text(v)),
            ParamPlace::Body | ParamPlace::Form if in_form => form.take(p, &mut files),
            ParamPlace::Body | ParamPlace::Form => body.get(&p.name).filter(|v| !v.is_null()).map(|v| p.accept(v.clone())),
        };
        if found.is_some() {
            sent.insert(&p.name);
        }
        match found {
            Some(Ok(v)) => {
                values.insert(p.name.clone(), v);
            }
            Some(Err(Invalid::Field { at, kind, inner })) => fail(format!("{}{at}", p.name), explain(kind, &inner), rule_of(&inner)),
            Some(Err(e)) => fail(p.name.clone(), explain(p.kind, &e), rule_of(&e)),
            None => match &p.default {
                Some(v) => {
                    values.insert(p.name.clone(), v.clone());
                }
                None if p.required => fail(p.name.clone(), t("obrigatório"), "required"),
                None => {}
            },
        }
    }
    drop(fail);
    if wrong.is_empty() {
        for r in rules {
            let Some(broken) = r.broken(&|n| sent.contains(n)) else { continue };
            let (message, rule) = match broken {
                model::Broken::Together(group) => (tf("{0} vão juntos", &[&group]), "together"),
                model::Broken::Rule if !r.message.trim().is_empty() => (r.message.trim().to_string(), "rule"),
                model::Broken::Rule => (crate::openapi::rule_text(r), "rule"),
            };
            let field: Vec<String> = r.groups.iter().map(|g| g.join("+")).collect();
            wrong.push(crate::ApiFieldError { field: field.join(";"), message, rule: rule.into() });
        }
    }
    if wrong.is_empty() { Ok(ApiRequest { values, files }) } else { Err(ApiError { fields: wrong, ..ApiError::new(400, t("Parâmetros inválidos")) }) }
}

/// Um formulário já separado.
#[derive(Default)]
struct Form {
    texts: Vec<(String, String)>,
    files: HashMap<String, Vec<ApiFile>>,
}

impl Form {
    /// O valor de um campo; os arquivos dele vão para `files`.
    fn take(&mut self, p: &Param, files: &mut HashMap<String, Vec<ApiFile>>) -> Option<Result<Value, Invalid>> {
        let checked = |v: Value| p.accept(v);
        if p.kind.is_file() {
            let key = self.files.keys().find(|n| p.named(n)).cloned()?;
            let list = self.files.remove(&key)?;
            let about = |f: &ApiFile| serde_json::json!({ "name": f.name, "size": f.bytes.len(), "extension": f.extension() });
            let value = match list.as_slice() {
                _ if p.kind == ParamType::Files => Value::Array(list.iter().map(about).collect()),
                [one] => about(one),
                _ => return Some(Err(Invalid::Type(p.kind))),
            };
            return Some(checked(value).inspect(|_| {
                files.insert(p.name.clone(), list);
            }));
        }
        let all: Vec<&str> = self.texts.iter().filter(|(n, _)| p.named(n)).map(|(_, v)| v.as_str()).collect();
        let first = *all.first()?;
        match p.kind {
            ParamType::Text => Some(p.from_text(first)),
            // Uma caixa vazia de um formulário é um campo que não veio.
            _ if all.len() == 1 && first.trim().is_empty() => None,
            // Uma lista é o nome repetido, ou o JSON dela.
            ParamType::List if all.len() > 1 || !first.trim_start().starts_with('[') => Some(checked(all.into())),
            ParamType::List | ParamType::Object => Some(serde_json::from_str(first).map_err(|_| Invalid::Type(p.kind)).and_then(checked)),
            _ => Some(p.from_text(first)),
        }
    }
}

fn read_form(kind: &str, body: Vec<u8>) -> Result<Form, ApiError> {
    let mut out = Form::default();
    let mut form = ApiForm::new(kind, std::io::Cursor::new(body))?;
    while let Some(part) = form.next_part()? {
        let Some(name) = part.file_name else {
            out.texts.push((part.name, form.text()?));
            continue;
        };
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut form, &mut bytes)?;
        // Um campo de arquivo em que ninguém escolheu nada chega sem nome e vazio.
        if !name.is_empty() || !bytes.is_empty() {
            out.files.entry(part.name).or_default().push(ApiFile { name, content_type: part.content_type, bytes });
        }
    }
    Ok(out)
}

/// O corpo em formulário (`x-www-form-urlencoded` ou `multipart/form-data`) já separado, ou `None`
/// quando é outro tipo (o JSON, lido por [`read_body`]).
fn read_form_body(ctx: &ApiContext) -> Result<Option<Form>, ApiError> {
    let header = ctx.header("content-type").unwrap_or_default();
    let kind = header.split(';').next().unwrap_or_default().trim().to_ascii_lowercase();
    match kind.as_str() {
        "application/x-www-form-urlencoded" => {
            let text = std::str::from_utf8(&ctx.body).map_err(|_| ApiError::bad_request(t("O formulário está incompleto ou malformado")))?;
            let texts = parse_query(text).ok_or_else(|| ApiError::bad_request(t("O formulário está incompleto ou malformado")))?;
            Ok(Some(Form { texts, files: HashMap::new() }))
        }
        "multipart/form-data" => read_form(header, ctx.body.to_vec()).map(Some),
        _ => Ok(None),
    }
}

/// O corpo como um objeto JSON (vazio: nenhum campo).
fn read_body(ctx: &ApiContext) -> Result<Map<String, Value>, ApiError> {
    if ctx.body.is_empty() {
        return Ok(Map::new());
    }
    let kind = ctx.header("content-type").unwrap_or_default().split(';').next().unwrap_or_default().trim().to_ascii_lowercase();
    if kind != "application/json" && !kind.ends_with("+json") {
        return Err(ApiError::new(415, t("O corpo precisa ser JSON ou um formulário (Content-Type: application/json, application/x-www-form-urlencoded ou multipart/form-data)")));
    }
    match serde_json::from_slice(&ctx.body) {
        Ok(Value::Object(m)) => Ok(m),
        Ok(_) => Err(ApiError::bad_request(t("O corpo precisa ser um objeto JSON"))),
        Err(e) => Err(ApiError::bad_request(tf("JSON inválido (linha {0}, coluna {1})", &[&e.line(), &e.column()]))),
    }
}

/// O que dizer de um valor recusado.
/// A regra que falhou, para o `on_error_response` (o [`crate::ApiFieldError::rule`]).
fn rule_of(e: &Invalid) -> &'static str {
    match e {
        Invalid::Type(_) => "kind",
        Invalid::Min(_) => "min",
        Invalid::Max(_) => "max",
        Invalid::Choice(_) => "values",
        Invalid::Missing => "required",
        Invalid::Field { inner, .. } => rule_of(inner),
    }
}

fn explain(kind: ParamType, e: &Invalid) -> String {
    let sized = matches!(kind, ParamType::Text | ParamType::List) || kind.is_file();
    match e {
        Invalid::Type(ParamType::Text) => t("precisa ser um texto"),
        Invalid::Type(ParamType::Integer) => t("precisa ser um número inteiro"),
        Invalid::Type(ParamType::Number) => t("precisa ser um número"),
        Invalid::Type(ParamType::Boolean) => t("precisa ser true ou false"),
        Invalid::Type(ParamType::Date) => t("precisa ser uma data (aaaa-mm-dd)"),
        Invalid::Type(ParamType::List) => t("precisa ser uma lista"),
        Invalid::Type(ParamType::Object) => t("precisa ser um objeto"),
        Invalid::Type(ParamType::File) => t("precisa ser um arquivo"),
        Invalid::Type(ParamType::Files) => t("precisa ser uma lista de arquivos"),
        Invalid::Min(v) if sized => tf("tamanho mínimo: {0}", &[v]),
        Invalid::Max(v) if sized => tf("tamanho máximo: {0}", &[v]),
        Invalid::Min(v) => tf("mínimo: {0}", &[v]),
        Invalid::Max(v) => tf("máximo: {0}", &[v]),
        Invalid::Choice(v) => tf("valores aceitos: {0}", &[v]),
        Invalid::Missing => t("obrigatório"),
        Invalid::Field { kind, inner, .. } => explain(*kind, inner),
    }
}

fn parse_query(text: &str) -> Option<Vec<(String, String)>> {
    text.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (name, value) = p.split_once('=').unwrap_or((p, ""));
            Some((decode(name, true)?, decode(value, true)?))
        })
        .collect()
}

/// Desfaz o `%XX` (e, na query, o `+`); `None` num `%` solto ou fora do UTF-8.
pub(crate) fn decode(text: &str, plus: bool) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                let digit = |at: usize| bytes.get(at).and_then(|b| (*b as char).to_digit(16));
                out.push((digit(i + 1)? * 16 + digit(i + 2)?) as u8);
                i += 2;
            }
            b'+' if plus => out.push(b' '),
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8(out).ok()
}

// ---------------------------------------------------------------------------
// A resposta

/// Os que a página de outro site já lê sem licença, e os que são do navegador.
const UNEXPOSED: &[&str] = &["cache-control", "content-language", "content-length", "content-type", "expires", "last-modified", "pragma", "set-cookie", "vary", "x-content-type-options", "connection", "upgrade"];

/// A origem a devolver no CORS: a do pedido, se está na lista.
fn allowed_origin(allowed: &[String], headers: &HeaderMap) -> Option<HeaderValue> {
    let origin = headers.get("origin")?;
    let text = origin.to_str().ok()?;
    if allowed.iter().any(|a| a == "*") {
        return Some(HeaderValue::from_static("*"));
    }
    allowed.iter().any(|a| a.eq_ignore_ascii_case(text)).then(|| origin.clone())
}

/// O que o pedido diz sobre a resposta que espera.
struct Asked {
    get: bool,
    head: bool,
    range: Option<String>,
    /// O `ETag` que o `Range` supõe: mudou o arquivo, vai inteiro.
    if_range: Option<String>,
    /// Os `ETag` que quem chama já tem.
    known: Option<String>,
}

impl Asked {
    fn new(method: &Method, headers: &HeaderMap) -> Self {
        let text = |name: &str| headers.get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
        Self { get: method == Method::GET, head: method == Method::HEAD, range: text("range"), if_range: text("if-range"), known: text("if-none-match") }
    }
}

fn to_http(mut r: ApiResponse, origin: Option<HeaderValue>, asked: &Asked, path: String) -> Response<OutBody> {
    let memory = |body: Vec<u8>| Either::Left(Full::new(Bytes::from(body)));
    let etag = r.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case("etag")).map(|(_, v)| v.clone());
    let mut length = Some(r.body.len() as u64);
    let body = if r.status == 200 && (asked.get || asked.head) && etag.is_some() && asked.known.as_ref().is_some_and(|k| k.split(',').any(|k| Some(k.trim()) == etag.as_deref() || k.trim() == "*")) {
        r.status = 304;
        length = None;
        memory(Vec::new())
    } else {
        match r.source.take() {
            None => memory(if asked.head { Vec::new() } else { r.body }),
            Some(Source::Shared(body)) => {
                length = Some(body.len() as u64);
                Either::Left(Full::new(if asked.head { Bytes::new() } else { body }))
            }
            Some(Source::Read(source, size)) => {
                length = size;
                if asked.head { memory(Vec::new()) } else { Either::Right(Either::Left(Outgoing::new(Source::Read(source, size), 0, size, path))) }
            }
            Some(Source::Live(body)) => {
                length = None;
                Either::Right(Either::Right(body))
            }
            Some(Source::Seek(source, size)) => {
                r.headers.push(("accept-ranges".into(), "bytes".into()));
                let valid = asked.get && r.status == 200 && asked.if_range.as_ref().is_none_or(|v| Some(v) == etag.as_ref());
                let (start, count) = match part_of(asked.range.as_deref().filter(|_| valid), size) {
                    Part::All => (0, size),
                    Part::Some(start, count) => {
                        r.status = 206;
                        r.headers.push(("content-range".into(), format!("bytes {start}-{}/{size}", start + count - 1)));
                        (start, count)
                    }
                    Part::Outside => {
                        r.status = 416;
                        r.headers.push(("content-range".into(), format!("bytes */{size}")));
                        (0, 0)
                    }
                };
                length = Some(count);
                if asked.head || count == 0 { memory(Vec::new()) } else { Either::Right(Either::Left(Outgoing::new(Source::Seek(source, size), start, Some(count), path))) }
            }
        }
    };
    let mut out = Response::new(body);
    *out.status_mut() = StatusCode::from_u16(r.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let headers = out.headers_mut();
    for (name, value) in &r.headers {
        // Um valor com quebra de linha não vira outro cabeçalho: sai fora.
        if let (Ok(n), Ok(v)) = (HeaderName::from_bytes(name.as_bytes()), HeaderValue::from_str(value)) {
            headers.append(n, v);
        }
    }
    if let Some(length) = length.filter(|_| asked.head) {
        headers.insert("content-length", HeaderValue::from(length));
    }
    headers.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    if let Some(origin) = origin {
        headers.insert("access-control-allow-origin", origin);
        // Sem isto, o código da página só lê os básicos: o `X-Total` da rota e o nome do arquivo viriam
        // na resposta e ele não os veria.
        let names: Vec<&str> = headers.keys().map(HeaderName::as_str).filter(|n| !n.starts_with("access-control-") && !UNEXPOSED.contains(n)).collect();
        if let Some(names) = (!names.is_empty()).then(|| HeaderValue::from_str(&names.join(", ")).ok()).flatten() {
            headers.insert("access-control-expose-headers", names);
        }
    }
    out
}
