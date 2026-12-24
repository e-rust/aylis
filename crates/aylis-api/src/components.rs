//! Os componentes da API (o `ApiServer`, as rotas e os arquivos) e o registro dos handlers.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::Arc;

use aylis_core::prop::{PropKind, RecordInfo};
use aylis_core::{Component, ComponentId, EventArg, EventArgs, EventCtx, EventValue, MethodInfo, PropEnum, PropValue, Ui, properties};
use serde::{Deserialize, Serialize};

use crate::context::States;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
use crate::model::Module;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
use crate::limits::ApiSharedStore;
use crate::model::{self, ApiAccess, ApiBusy, ApiCacheBy, ApiCompression, ApiCompressionChoice, ApiDocs, ApiFilesSource, ApiInherit, ApiRateBy, ApiRepeat, ApiRouteKind, ApiStats, ParamPlace, ParamType, Route};
use crate::sessions::ApiSessionStore;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
use crate::live::{ApiMessage, ApiSocket, ApiSockets};
use crate::{ApiAuthModes, ApiTableActions, ApiContext, ApiCredentials, ApiError, ApiRequest, ApiResponse, ApiUser};

/// Uma rota do app: roda numa thread do servidor.
pub(crate) type RouteFn = Arc<dyn Fn(&ApiRequest, &ApiContext) -> Result<ApiResponse, ApiError> + Send + Sync>;
/// A conferência de credenciais do app.
pub(crate) type AuthFn = Arc<dyn Fn(&ApiCredentials, &ApiContext) -> Result<ApiUser, ApiError> + Send + Sync>;
/// O `on_error_response`: o erro e o pedido, e a resposta no formato do app.
pub(crate) type ErrorFn = Arc<dyn Fn(&ApiError, &ApiContext) -> Result<ApiResponse, ApiError> + Send + Sync>;

/// Uma tarefa agendada do app.
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub(crate) type TaskFn = Arc<dyn Fn(&ApiContext) -> Result<(), ApiError> + Send + Sync>;

/// A conferência de cada registro de uma tabela, antes de gravar.
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub(crate) type ChangeFn = Arc<dyn Fn(&mut crate::ApiChange, &aylis_db::Db, &ApiContext) -> Result<(), ApiError> + Send + Sync>;

/// O que o app registrou neste `Ui`.
#[derive(Default)]
pub(crate) struct Registry {
    pub routes: HashMap<String, RouteFn>,
    pub auths: HashMap<String, AuthFn>,
    pub error_responses: HashMap<String, ErrorFn>,
    pub states: States,
    #[cfg_attr(not(all(feature = "server", not(target_arch = "wasm32"))), allow(dead_code))]
    sessions: Option<Arc<dyn ApiSessionStore>>,
    /// As da memória são deste `Ui`, e religar o servidor não as perde.
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    memory: Arc<crate::sessions::MemorySessions>,
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    metrics: Arc<crate::metrics::Metrics>,
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    shared: Option<Arc<dyn ApiSharedStore>>,
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub lives: HashMap<String, crate::live::Live>,
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    tasks: HashMap<String, TaskFn>,
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    changes: HashMap<String, ChangeFn>,
    /// Quem está ligado nas rotas que ficam abertas.
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub hub: Arc<crate::live::Hub>,
}

/// A função que o app registrou para cada nome citado no cadastro.
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
impl Registry {
    pub fn route(&self, name: &str) -> Option<RouteFn> {
        self.routes.get(name).cloned()
    }

    pub fn live(&self, name: &str, socket: bool) -> Option<crate::live::Live> {
        self.lives.get(name).filter(|l| l.is_socket() == socket).cloned()
    }

    pub fn change(&self, name: &str) -> Option<ChangeFn> {
        self.changes.get(name).cloned()
    }

    fn error_response(&self, name: &str) -> Option<ErrorFn> {
        self.error_responses.get(name).cloned()
    }

    fn auth(&self, name: &str) -> Option<AuthFn> {
        self.auths.get(name).cloned()
    }

    fn task(&self, name: &str) -> Option<TaskFn> {
        self.tasks.get(name).cloned()
    }
}

/// Registra o handler de uma rota pelo nome (`dmClientes.obter`). O código gerado chama.
pub fn register_route(ui: &mut Ui, name: &str, handler: impl Fn(&ApiRequest, &ApiContext) -> Result<ApiResponse, ApiError> + Send + Sync + 'static) {
    ui.extension::<Registry>().routes.insert(name.to_string(), Arc::new(handler));
}

/// Registra uma rota WebSocket pelo nome (`dmChat.conversar`): quem abre, quem recebe cada mensagem
/// e quem fica sabendo do fim. O código gerado chama.
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub fn register_socket(
    ui: &mut Ui,
    name: &str,
    open: impl Fn(&ApiRequest, &ApiSocket, &ApiContext) -> Result<(), ApiError> + Send + Sync + 'static,
    message: impl Fn(&ApiRequest, ApiMessage, &ApiSocket, &ApiContext) -> Result<(), ApiError> + Send + Sync + 'static,
    close: impl Fn(&ApiRequest, &ApiSocket, &ApiContext) -> Result<(), ApiError> + Send + Sync + 'static,
) {
    ui.extension::<Registry>().lives.insert(name.to_string(), crate::live::Live::socket(open, message, close));
}

/// Registra uma rota de eventos (SSE) pelo nome. O código gerado chama.
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub fn register_events(ui: &mut Ui, name: &str, open: impl Fn(&ApiRequest, &ApiSocket, &ApiContext) -> Result<(), ApiError> + Send + Sync + 'static) {
    ui.extension::<Registry>().lives.insert(name.to_string(), crate::live::Live::events(open));
}

/// Registra o handler de um [`ApiTable`] pelo nome (`dmPedidos.conferir`): roda antes de gravar cada
/// registro, na mesma transação. O código gerado chama.
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub fn register_table(ui: &mut Ui, name: &str, check: impl Fn(&mut crate::ApiChange, &aylis_db::Db, &ApiContext) -> Result<(), ApiError> + Send + Sync + 'static) {
    ui.extension::<Registry>().changes.insert(name.to_string(), Arc::new(check));
}

/// Registra uma tarefa agendada pelo nome (`dmRotinas.limpar`). O código gerado chama.
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub fn register_task(ui: &mut Ui, name: &str, job: impl Fn(&ApiContext) -> Result<(), ApiError> + Send + Sync + 'static) {
    ui.extension::<Registry>().tasks.insert(name.to_string(), Arc::new(job));
}

/// Quem está ligado e entrou no grupo, para avisar a partir dos componentes (um `Timer`, o `on_create`).
/// Nas rotas, use o [`ApiContext::sockets`].
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub fn sockets(ui: &mut Ui, group: &str) -> ApiSockets {
    ui.extension::<Registry>().hub.group(group)
}

/// As conexões abertas de um usuário (veja [`sockets`]).
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub fn user_sockets(ui: &mut Ui, user: &str) -> ApiSockets {
    ui.extension::<Registry>().hub.user(user)
}

/// Registra o `on_error_response` de um servidor pelo nome (`dmPrincipal.formatar_erro`). O
/// código gerado chama.
pub fn register_error_response(ui: &mut Ui, name: &str, handler: impl Fn(&ApiError, &ApiContext) -> Result<ApiResponse, ApiError> + Send + Sync + 'static) {
    ui.extension::<Registry>().error_responses.insert(name.to_string(), Arc::new(handler));
}

/// Registra o `auth_handler` de um servidor pelo nome (`dmPrincipal.autenticar`). O código
/// gerado chama.
pub fn register_auth(ui: &mut Ui, name: &str, handler: impl Fn(&ApiCredentials, &ApiContext) -> Result<ApiUser, ApiError> + Send + Sync + 'static) {
    ui.extension::<Registry>().auths.insert(name.to_string(), Arc::new(handler));
}

/// Guarda o que as rotas dividem (o pool de conexões, a configuração), um por tipo. Elas leem
/// com o [`ApiContext::state`]. O lugar é o `on_create` do DataModule principal.
pub fn set_state<T: Any + Send + Sync>(ui: &mut Ui, value: T) {
    if let Ok(mut s) = ui.extension::<Registry>().states.write() {
        s.insert(TypeId::of::<T>(), Arc::new(value));
    }
}

/// Guarda as sessões (o [`ApiContext::open_session`]) no lugar do app, como o banco, e não na
/// memória. O lugar é o `on_create` do DataModule principal.
pub fn set_session_store(ui: &mut Ui, store: impl ApiSessionStore + 'static) {
    ui.extension::<Registry>().sessions = Some(Arc::new(store));
}

/// O lugar em que as cópias do programa dividem as travas, os limites por minuto e os pedidos
/// repetidos, no lugar do banco (um Redis). O lugar é o `on_create` do DataModule principal.
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub fn set_shared_store(ui: &mut Ui, store: impl ApiSharedStore + 'static) {
    ui.extension::<Registry>().shared = Some(Arc::new(store));
}

/// Limpa as respostas guardadas com este nome (o `cache_names` das rotas; `*`: todas), para avisar a
/// partir dos componentes. Nas rotas, use o `cache_clear` ou o [`ApiContext::clear_cache`].
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub fn clear_cache(ui: &mut Ui, name: &str) {
    ui.extension::<Registry>().hub.clear_cache(name);
}

/// Os arquivos na memória de um [`ApiFiles`]: o que o código põe aqui vai para o navegador.
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub fn files(ui: &Ui, id: ComponentId) -> Result<crate::ApiFileStore, String> {
    ui.get::<ApiFiles>(id).map(|f| f.store.clone()).ok_or_else(|| "ApiFiles: componente não encontrado".into())
}

/// Registra as classes deste crate.
pub fn register(ui: &mut Ui) {
    ui.register_class::<ApiServer>("System");
    ui.register_class::<ApiModule>("System");
    ui.register_class::<ApiRoute>("System");
    ui.register_class::<ApiOpenId>("System");
    ui.register_class::<ApiFiles>("System");
    ui.register_class::<ApiTable>("System");
    ui.register_class::<ApiTask>("System");
}

/// O registro do [`ApiParam`](crate::ApiParam) no acesso tipado e no editor da IDE.
pub static API_PARAM_RECORD: RecordInfo = RecordInfo {
    name: "ApiParam",
    fields: &[
        ("name", PropKind::String),
        ("place", PropKind::Enum(ParamPlace::NAMES)),
        ("kind", PropKind::Enum(ParamType::NAMES)),
        ("required", PropKind::Bool),
        ("default", PropKind::String),
        ("min", PropKind::String),
        ("max", PropKind::String),
        ("values", PropKind::String),
        ("description", PropKind::String),
        ("case_insensitive", PropKind::Enum(ApiInherit::NAMES)),
        // Os campos de um objeto do corpo: outros parâmetros, que podem ter campos também.
        ("fields", PropKind::RecordList(&API_PARAM_RECORD)),
    ],
};

/// O registro do [`ApiRule`](crate::model::ApiRule) no acesso tipado e no editor da IDE.
pub static API_RULE_RECORD: RecordInfo = RecordInfo {
    name: "ApiRule",
    fields: &[("kind", PropKind::Enum(model::ApiRuleKind::NAMES)), ("params", PropKind::String), ("message", PropKind::String)],
};

/// O registro do [`ApiReply`](crate::ApiReply) no acesso tipado e no editor da IDE.
pub const API_REPLY_RECORD: RecordInfo = RecordInfo { name: "ApiReply", fields: &[("status", PropKind::Int), ("description", PropKind::String), ("example", PropKind::String)] };

/// Um pedido atendido (o `on_request` do [`ApiServer`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ApiLog {
    pub method: String,
    /// O caminho, sem a query (que pode levar dados pessoais).
    pub path: String,
    pub status: i64,
    pub elapsed_ms: i64,
    /// Quem chamou (vazio: ninguém se identificou).
    pub user: String,
    pub remote: String,
    /// O detalhe de um erro interno.
    pub error: String,
    /// O número do pedido, o mesmo do cabeçalho `x-request-id` da resposta.
    pub id: String,
}

/// O registro do [`ApiLog`] no acesso tipado.
pub const API_LOG: RecordInfo = RecordInfo {
    name: "ApiLog",
    fields: &[
        ("method", PropKind::String),
        ("path", PropKind::String),
        ("status", PropKind::Int),
        ("elapsed_ms", PropKind::Int),
        ("user", PropKind::String),
        ("remote", PropKind::String),
        ("error", PropKind::String),
        ("id", PropKind::String),
    ],
};

impl EventValue for ApiLog {
    const ARG: EventArg = EventArg::Value(PropKind::Record(&API_LOG));
    fn from_args(args: &EventArgs) -> Option<Self> {
        match args {
            EventArgs::Text(t) | EventArgs::Value(PropValue::String(t)) => serde_json::from_str(t).ok(),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// ApiServer

/// O servidor HTTP da API (console e serviço). Com `active`, atende as rotas de todos os
/// [`ApiModule`] dos DataModules abertos.
///
/// Nasce fechado: só em `127.0.0.1` (ouvir na rede é o `allow_network`) e com toda rota pedindo
/// autenticação, menos as marcadas como públicas. O segredo do JWT vem da variável de ambiente
/// do `secret_env`, nunca do form. O HTTPS fica com o proxy na frente (nginx, Caddy, IIS) ou com a
/// própria API, pelo `tls_cert`.
///
/// Os handlers rodam em até `workers` threads ao mesmo tempo; passando disso, o pedido espera na
/// fila até o `request_timeout`.
pub struct ApiServer {
    /// Liga o servidor (fora do designer); desligado, ele termina os pedidos em andamento e para.
    pub active: bool,
    /// A porta; 0: uma livre (o endereço fica em `url`).
    pub port: u32,
    /// Ouve na rede. Desligado (o padrão), só este computador alcança a API.
    pub allow_network: bool,
    /// O IP em que ouve; vazio: `127.0.0.1` ou, com `allow_network`, todos.
    pub address: String,
    /// O começo de todos os caminhos (`/api/v1`).
    pub base_path: String,
    /// Como quem chama pode se identificar: um modo ou vários ao mesmo tempo (as pessoas com `jwt` e
    /// os sistemas com `api_key`). Os provedores externos são do [`ApiOpenId`].
    pub auth: ApiAuthModes,
    /// A função do fonte que confere as credenciais (`fn(&ApiCredentials, &ApiContext) ->
    /// Result<ApiUser, ApiError>`), de todos os modos. Obrigatória no `api_key`, no `basic` e no
    /// `custom`; um token já chega a ela conferido.
    pub auth_handler: String,
    /// O cabeçalho da chave no modo `api_key`.
    pub api_key_header: String,
    /// A variável de ambiente com o segredo do JWT (32 bytes ou mais). Vazia, só sem
    /// `allow_network`: um segredo sorteado a cada execução (os tokens caem ao reiniciar).
    pub secret_env: String,
    /// Quem emite o token (`iss`); preenchido, os de outro emissor são recusados.
    pub token_issuer: String,
    /// Por quanto tempo vale o token de acesso (o do `issue_token` e o das sessões).
    pub token_lifetime: u32,
    /// Por quanto tempo uma sessão (`open_session`) dura sem ser renovada.
    pub session_lifetime: u32,
    /// Os sites que podem chamar a API pelo navegador (o CORS): o protocolo, o
    /// domínio e a porta, sem caminho (`["https://loja.com", "http://localhost:5173"]`). `*`: qualquer um;
    /// vazio: nenhum. O site que a própria API entrega (o `ApiFiles`) não precisa.
    pub cors_origins: Vec<String>,
    /// Os cabeçalhos que os sites do `cors_origins` podem mandar além do `Authorization`, do
    /// `Content-Type`, da chave da API e dos declarados nas rotas (`X-Empresa`).
    /// `*`: os que o navegador pedir. Vazio: nenhum a mais.
    pub cors_headers: Vec<String>,
    /// O certificado do HTTPS, em PEM (o `fullchain.pem`); vazio: só HTTP, com o HTTPS no proxy da
    /// frente. Um caminho relativo é ao lado do executável. Trocado no disco (a renovação), vale em
    /// menos de um minuto, sem reiniciar. Com ele, a API fala também HTTP/2.
    pub tls_cert: String,
    /// A chave do certificado, em PEM (o `privkey.pem`). Fica no servidor, nunca no projeto.
    pub tls_key: String,
    /// Os proxies na frente da API (nginx, Caddy, o balanceador): um IP ou uma rede
    /// (`["10.0.0.2", "172.16.0.0/12"]`). Só deles se aceita o endereço de quem chamou (o `X-Forwarded-For`)
    /// e o número do pedido. Vazio: o `rate_limit` e o registro veem o endereço do proxy.
    pub trusted_proxies: Vec<String>,
    /// Acha a rota sem diferenciar maiúsculas na parte fixa do caminho (`/tsmecm/t07u` acha
    /// `/TSMECM/T07U`); o valor de um `{parâmetro}` chega como veio. Cada módulo pode mudar.
    pub case_insensitive_paths: bool,
    /// O nome dos parâmetros da query e do formulário sem diferenciar maiúsculas (`?TOP=` vale pelo
    /// `top`). Cada módulo e cada parâmetro podem mudar.
    pub case_insensitive_params: bool,
    /// O `%2F` (a barra codificada) vale como barra para achar a rota: `/pasta%2Farquivos` acha
    /// `/pasta/arquivos`. Nasce desligado: um proxy ou uma regra por caminho na frente da API pode
    /// ver outro endereço que ela, e dar passagem ao que não devia. O valor de um `{parâmetro}`
    /// continua podendo trazer o `%2F`.
    pub decode_slashes: bool,
    /// O maior corpo aceito, em bytes.
    pub max_body: u32,
    /// Quanto um pedido pode demorar, com a leitura do corpo e a espera na fila. No envio e no
    /// recebimento de arquivos, quanto a conexão pode ficar sem andar.
    pub request_timeout: u32,
    /// Conexões abertas ao mesmo tempo; as outras esperam.
    pub max_connections: u32,
    /// Conexões das rotas que ficam abertas (WebSocket e eventos) ao mesmo tempo, em cada cópia do
    /// programa; passando disso, 503. Não contam no `max_connections`.
    pub max_sockets: u32,
    /// Conexões abertas ao mesmo tempo de cada usuário, em cada cópia; 0: sem limite. Numa rota
    /// pública não há usuário: só o `max_sockets` vale.
    pub sockets_per_user: u32,
    /// De quanto em quanto tempo conferir se quem está ligado ainda está lá. Mantém viva também a
    /// conexão que passa por um proxy: deixe menor que o prazo dele (60 segundos, no nginx).
    pub socket_ping: u32,
    /// Handlers ao mesmo tempo; 0: pelo número de núcleos (no mínimo 16).
    pub workers: u32,
    /// Pedidos por minuto de cada endereço; 0: sem limite. Atrás de um proxy, diga-o no
    /// `trusted_proxies`, ou todos contam juntos. Com o `multi_instance`, a conta é de todas as cópias.
    pub rate_limit: u32,
    /// A memória para as respostas guardadas (o `cache_time` das rotas), em bytes, em cada cópia do
    /// programa. Cheia, saem as usadas há mais tempo; uma resposta de mais de um quarto dela não é
    /// guardada. 0: nada fica guardado.
    pub cache_size: u32,
    /// Como vão as respostas de texto a partir de 1 KB, para quem aceita: `gzip`, `brotli` (menor; quem
    /// não o aceita recebe gzip) ou `none`. Vale para o site do [`ApiFiles`], com os arquivos já
    /// compactados na publicação (`app.js.br`, ao lado do original), e para as rotas. O navegador só
    /// aceita o Brotli por HTTPS e no próprio computador. O módulo, a rota e a tabela podem mudar.
    pub compression: ApiCompression,
    /// Compacta também as respostas das rotas, e não só o site. O módulo, a rota e a tabela podem
    /// mudar.
    pub compress_responses: bool,
    /// Bloqueia por um tempo o endereço que insiste depois de recusado: com esta quantidade de
    /// respostas 401, 403 e 429 no `block_window`, ele passa a receber só 429. 0 (o padrão): ninguém
    /// é bloqueado. Num IPv6, vale para a rede dele (/64). Atrás de um proxy, diga-o no
    /// `trusted_proxies`, ou todos são bloqueados juntos. Cada cópia do programa tem a sua lista.
    pub block_after: u32,
    /// Em quanto tempo as recusas do `block_after` contam.
    pub block_window: u32,
    /// Por quanto tempo o endereço fica bloqueado.
    pub block_time: u32,
    /// O caminho em que o Docker ou o balanceador pergunta se está tudo bem (`/health`), fora do
    /// `base_path`: 200, ou 503 com um dos bancos fora do ar. `/health/live` diz só se o programa está de
    /// pé. Não conta no limite nem no registro. Vazio: não há.
    pub health_path: String,
    /// Conta os pedidos, os tempos e os bytes de cada rota (o `ctx.metrics()` e o `metrics_path`).
    pub metrics: bool,
    /// O caminho em que as métricas saem no formato do Prometheus (`/metrics`), fora do `base_path`;
    /// vazio: não saem. Sem o `metrics_token_env`, só este computador as lê.
    pub metrics_path: String,
    /// A variável de ambiente com o token de quem lê as métricas pela rede (`Bearer`).
    pub metrics_token_env: String,
    /// Guarda as métricas de cada minuto no banco por estes dias (as tabelas `aylis_api_metrics` e
    /// `aylis_api_statements`); 0: não guarda. Precisa do `metrics` e do `database`.
    pub metrics_days: u32,
    /// O banco das rotas (o `ctx.db()`), das métricas guardadas e do `multi_instance`. Vazio, com um
    /// `Database` só nos DataModules abertos, é ele.
    pub database: Option<ComponentId>,
    /// Várias cópias do programa atendem a mesma API (o Docker com réplicas): as travas, os limites
    /// das rotas, os pedidos repetidos e as sessões passam a valer entre todas, pelo banco.
    pub multi_instance: bool,
    /// O nome da API na documentação (vazio: o do componente).
    pub title: String,
    /// A versão da API na documentação (vazia: 1.0.0).
    pub version: String,
    /// O texto do alto da documentação: o que a API faz e como começar.
    pub description: String,
    /// A função do fonte que escreve as respostas de erro no formato do app (`fn(&ApiError,
    /// &ApiContext) -> Result<ApiResponse, ApiError>`): as do próprio Aylis (os parâmetros, 401,
    /// 403, 404, 405, 413, 415, 429, 503, 504) e os `Err` dos handlers. O `ApiError` diz o status, a
    /// mensagem, o tipo (`kind()`) e cada parâmetro errado com a regra que falhou. Vazia: o
    /// `application/problem+json`. Se ela falhar, vai o `problem+json`, e a falha vai para o log.
    pub on_error_response: String,
    /// O JSON Schema do corpo dos erros na documentação (o formato do `on_error_response`, como
    /// `application/json`). Vazio: o do `problem+json`.
    pub error_schema: String,
    /// Quem vê a página da documentação, com todas as rotas e o teste delas. Nasce só para este
    /// computador.
    pub docs: ApiDocs,
    /// O caminho da página, fora do `base_path`; o OpenAPI (Swagger) fica em `openapi.json` dentro
    /// dele. Vazio: não há página.
    pub docs_path: String,
    /// A página da documentação feita por você: a pasta dos `assets` com o projeto web publicado
    /// (`assets/docs`). Vazio: a pronta.
    pub docs_page: String,
    /// Quem vê a página das estatísticas. `auto`: com o `metrics_token_env`, quem tem o token; sem
    /// ele, só este computador. `public` a abre, sem token, para quem alcança a API: use numa rede de
    /// confiança. O `metrics_path` não muda.
    pub stats: ApiStats,
    /// O caminho da página das estatísticas (`/stats`), fora do `base_path`: os pedidos, os tempos, os
    /// erros e os comandos do banco. Precisa do `metrics`. Quem a vê é o `stats` que diz. Vazio: não
    /// há página.
    pub stats_path: String,
    /// A página das estatísticas feita por você, como no `docs_page` (`assets/stats`). Vazio: a pronta.
    pub stats_page: String,
    /// O arquivo SQLite em que as estatísticas ficam guardadas, ao lado do executável. Vazio:
    /// `data/<programa>-stats.db`. No Docker, ponha-o num volume.
    pub stats_file: String,
    /// Por quantos dias as estatísticas ficam guardadas (os números, e as chamadas com o IP e o
    /// usuário); 0: nada é gravado, e a página mostra só o que houve desde que a API ligou.
    pub stats_days: u32,
    /// Quantas chamadas de cada rota ficam guardadas, as últimas, com o IP, o usuário e o tempo; 0:
    /// nenhuma.
    pub stats_calls: u32,
    /// Escreve uma linha por pedido na saída do programa (método, caminho, status, tempo). Num
    /// pico que o terminal não acompanha, as linhas a mais são contadas e não escritas.
    pub log: bool,
    running: Option<Running>,
    /// Já tentou ligar com a configuração atual (uma falha não se repete a cada volta do timer).
    attempted: bool,
    last_error: String,
}

#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
type Running = crate::server::Running;

/// Sem o servidor compilado, nunca há um ligado.
#[cfg(not(all(feature = "server", not(target_arch = "wasm32"))))]
enum Running {}

impl Default for ApiServer {
    fn default() -> Self {
        Self {
            active: false,
            port: u32::from(model::DEFAULT_PORT),
            allow_network: false,
            address: String::new(),
            base_path: String::new(),
            auth: ApiAuthModes::JWT,
            auth_handler: String::new(),
            api_key_header: model::DEFAULT_KEY_HEADER.into(),
            secret_env: String::new(),
            token_issuer: String::new(),
            token_lifetime: 3_600_000,
            // 30 dias.
            session_lifetime: 2_592_000_000,
            cors_origins: Vec::new(),
            cors_headers: Vec::new(),
            tls_cert: String::new(),
            tls_key: String::new(),
            trusted_proxies: Vec::new(),
            case_insensitive_paths: false,
            case_insensitive_params: false,
            decode_slashes: false,
            max_body: 1024 * 1024,
            request_timeout: 30_000,
            max_connections: 10_000,
            max_sockets: 10_000,
            sockets_per_user: 20,
            socket_ping: 25_000,
            workers: 0,
            rate_limit: 0,
            cache_size: 64 * 1024 * 1024,
            compression: ApiCompression::Gzip,
            compress_responses: true,
            block_after: 0,
            block_window: model::DEFAULT_BLOCK_WINDOW,
            block_time: model::DEFAULT_BLOCK_TIME,
            health_path: String::new(),
            metrics: false,
            metrics_path: String::new(),
            metrics_token_env: String::new(),
            metrics_days: 0,
            database: None,
            multi_instance: false,
            title: String::new(),
            version: String::new(),
            description: String::new(),
            on_error_response: String::new(),
            error_schema: String::new(),
            docs: ApiDocs::Local,
            docs_path: model::DEFAULT_DOCS_PATH.into(),
            docs_page: String::new(),
            stats: ApiStats::Auto,
            stats_path: String::new(),
            stats_page: String::new(),
            stats_file: String::new(),
            stats_days: crate::model::DEFAULT_STATS_DAYS,
            stats_calls: crate::model::DEFAULT_STATS_CALLS,
            log: true,
            running: None,
            attempted: false,
            last_error: String::new(),
        }
    }
}

impl ApiServer {
    pub fn running(&self) -> bool {
        self.running.is_some()
    }

    /// O endereço da API com o `base_path` (vazio: parada).
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub fn url(&self) -> String {
        self.running.as_ref().map_or_else(String::new, |r| format!("{}://{}{}", self.scheme(), r.address(), model::join_path(&[&self.base_path]).trim_end_matches('/')))
    }

    #[cfg(not(all(feature = "server", not(target_arch = "wasm32"))))]
    pub fn url(&self) -> String {
        String::new()
    }

    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    fn scheme(&self) -> &'static str {
        if self.tls_cert.trim().is_empty() { "http" } else { "https" }
    }

    /// O endereço da documentação (vazio: parada ou sem a página).
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub fn docs_url(&self) -> String {
        match (&self.running, crate::openapi::page_path(&self.info(""))) {
            (Some(r), Some(path)) if r.has_docs() => format!("{}://{}{path}", self.scheme(), r.address()),
            _ => String::new(),
        }
    }

    #[cfg(not(all(feature = "server", not(target_arch = "wasm32"))))]
    pub fn docs_url(&self) -> String {
        String::new()
    }

    /// O endereço da página das estatísticas (vazio: parada ou sem a página).
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub fn stats_url(&self) -> String {
        match (&self.running, self.info("").page_path(model::ApiPage::Stats)) {
            (Some(r), Some(path)) if r.has_stats() => format!("{}://{}{path}", self.scheme(), r.address()),
            _ => String::new(),
        }
    }

    #[cfg(not(all(feature = "server", not(target_arch = "wasm32"))))]
    pub fn stats_url(&self) -> String {
        String::new()
    }

    /// Os endereços bloqueados agora (o `block_after`); num IPv6, a rede (`2001:db8:1:2::/64`).
    pub fn blocked_addresses(&self) -> Vec<String> {
        #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
        return self.running.as_ref().map(Running::blocked).unwrap_or_default();
        #[cfg(not(all(feature = "server", not(target_arch = "wasm32"))))]
        Vec::new()
    }

    /// Solta um endereço bloqueado; `false`: ele não estava.
    pub fn unblock_address(&self, address: &str) -> Result<bool, String> {
        let text = address.trim();
        let ip: std::net::IpAddr = text.split('/').next().unwrap_or_default().parse().map_err(|_| format!("endereço inválido: '{text}'"))?;
        #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
        return Ok(self.running.as_ref().is_some_and(|r| r.unblock(ip)));
        #[cfg(not(all(feature = "server", not(target_arch = "wasm32"))))]
        {
            let _ = ip;
            Ok(false)
        }
    }

    /// O servidor mostra a página das estatísticas.
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    pub(crate) fn has_stats(&self) -> bool {
        self.stats != ApiStats::Off && !self.stats_path.trim().is_empty()
    }

    /// O servidor como o modelo o vê.
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    fn info(&self, name: &str) -> model::ServerInfo {
        model::ServerInfo {
            form: String::new(),
            name: name.to_string(),
            address: self.address.clone(),
            port: self.port as u16,
            base_path: self.base_path.clone(),
            auth: self.auth,
            api_key_header: self.api_key_header.clone(),
            title: self.title.clone(),
            version: self.version.clone(),
            description: self.description.clone(),
            error_schema: self.error_schema.clone(),
            docs: self.docs,
            docs_path: self.docs_path.clone(),
            docs_page: self.docs_page.clone(),
            metrics: self.metrics,
            metrics_token_env: self.metrics_token_env.clone(),
            metrics_days: self.metrics_days,
            stats: self.stats,
            stats_path: self.stats_path.clone(),
            stats_page: self.stats_page.clone(),
            stats_file: self.stats_file.clone(),
            stats_days: self.stats_days,
            stats_calls: self.stats_calls,
            cors_origins: self.cors_origins.join(";"),
            cors_headers: self.cors_headers.join(";"),
            trusted_proxies: self.trusted_proxies.join(";"),
            case_insensitive_paths: self.case_insensitive_paths,
            case_insensitive_params: self.case_insensitive_params,
            decode_slashes: self.decode_slashes,
            compression: self.compression,
            compress_responses: self.compress_responses,
            block_after: self.block_after,
            block_window: self.block_window,
            block_time: self.block_time,
        }
    }

    /// A falha da última tentativa de ligar (vazia: nenhuma).
    pub fn last_error(&self) -> String {
        self.last_error.clone()
    }

    fn ignore_text(&mut self, _: String) {}
    fn ignore_bool(&mut self, _: bool) {}

    /// Liga ou desliga conforme o `active` (nunca no designer).
    fn sync(&mut self, ctx: &mut EventCtx<'_>) {
        if ctx.ui.design_mode() {
            return;
        }
        if !self.active {
            self.running = None;
            self.attempted = false;
            return;
        }
        if self.running.is_some() || self.attempted {
            return;
        }
        self.attempted = true;
        match self.start(ctx) {
            Ok(running) => {
                self.last_error.clear();
                self.running = Some(running);
                if self.log {
                    println!("API: {}", self.url());
                    let docs = self.docs_url();
                    if !docs.is_empty() {
                        println!("Documentação: {docs}");
                    }
                    let stats = self.stats_url();
                    if !stats.is_empty() {
                        println!("Estatísticas: {stats}");
                    }
                }
            }
            Err(e) => self.fail(ctx, e),
        }
    }

    /// A falha vai para o `on_error` ou, sem ninguém nele, para o stderr: uma API que não ligou não
    /// pode ficar em silêncio.
    fn fail(&mut self, ctx: &mut EventCtx<'_>, error: String) {
        self.last_error = error.clone();
        if ctx.ui.has_handler(ctx.id, "on_error") {
            ctx.fire("on_error", EventArgs::Text(error));
        } else {
            aylis_core::stderr_line!("API: {error}");
        }
    }

    #[cfg(not(all(feature = "server", not(target_arch = "wasm32"))))]
    fn start(&mut self, _ctx: &mut EventCtx<'_>) -> Result<Running, String> {
        Err("o servidor da API não está neste programa (só em Rust, no console e no serviço, com a feature api)".into())
    }

    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    fn start(&mut self, ctx: &mut EventCtx<'_>) -> Result<Running, String> {
        use crate::server::Config;
        let table = self.table(ctx)?;
        let auth_name = self.auth_handler.trim();
        let auth_fn = if auth_name.is_empty() {
            None
        } else {
            let form = ctx.ui.form_of(ctx.id);
            let name = format!("{}.{auth_name}", ctx.ui.name(form).unwrap_or_default());
            Some(ctx.ui.extension::<Registry>().auth(&name).ok_or_else(|| format!("o auth_handler {name} não existe no código"))?)
        };
        if table.has_protected() {
            let by_app: Vec<String> = self.auth.names().into_iter().filter(|m| m != "jwt").collect();
            if !by_app.is_empty() && auth_fn.is_none() {
                return Err(format!("com {} no auth, as rotas protegidas precisam do auth_handler", by_app.join(", ")));
            }
            if self.auth.is_empty() && !table.has_providers() {
                return Err("há rotas protegidas e nenhum jeito de se identificar: escolha um modo no auth ou acrescente um ApiOpenId".into());
            }
        }
        let error_name = self.on_error_response.trim();
        let error_fn = if error_name.is_empty() {
            None
        } else {
            let form = ctx.ui.form_of(ctx.id);
            let name = format!("{}.{error_name}", ctx.ui.name(form).unwrap_or_default());
            Some(ctx.ui.extension::<Registry>().error_response(&name).ok_or_else(|| format!("o on_error_response {name} não existe no código"))?)
        };
        let mut config = Config::new(self, auth_fn, table.has_protected())?;
        config.error_fn = error_fn;
        let notify = ctx.ui.has_handler(ctx.id, "on_request").then_some(ctx.id);
        if self.multi_instance && table.has_protected() && self.auth.has(model::ApiAuth::Jwt) && self.secret_env.trim().is_empty() {
            return Err("com o multi_instance, o segredo dos tokens tem de ser o mesmo em todas as cópias: diga a variável de ambiente no secret_env".into());
        }
        if self.metrics_days > 0 && !self.metrics {
            return Err("o metrics_days guarda as métricas: ligue também o metrics".into());
        }
        let tasks = tasks(ctx.ui)?;
        let databases = Arc::new(self.databases(ctx.ui)?);
        let registry = ctx.ui.extension::<Registry>();
        #[cfg(not(feature = "stats"))]
        if self.has_stats() {
            return Err("as estatísticas não estão neste programa (falta a feature api-stats: gere o código de novo)".into());
        }
        #[cfg(feature = "stats")]
        let history = if !self.has_stats() || self.stats_days == 0 {
            None
        } else {
            let pools: Vec<_> = databases.pools().cloned().collect();
            let opened = crate::history::place(&self.stats_file).and_then(|file| crate::history::History::open(&file, self.stats_days, self.stats_calls, registry.metrics.clone(), &pools));
            // Uma pasta sem permissão de gravação não derruba a API: a página fica com os números de agora.
            opened.map(Arc::new).map_err(|e| aylis_core::stderr_line!("API: {e}")).ok()
        };
        let (mut sessions, mut shared) = (registry.sessions.clone(), registry.shared.clone());
        // O app pode ter dado os dois lugares (um Redis): então o banco não faz falta.
        let in_database = self.multi_instance && (shared.is_none() || sessions.is_none());
        let keeper = if in_database || self.metrics_days > 0 {
            let pool = databases.default.as_ref().ok_or("o multi_instance e o metrics_days precisam de um banco: aponte o database para um Database")?;
            let store = Arc::new(crate::store::DbStore::new(pool, &crate::server::program()));
            if in_database {
                shared.get_or_insert_with(|| store.clone());
                sessions.get_or_insert_with(|| store.clone());
            }
            let pools = databases.pools().cloned().collect();
            Some(crate::store::KeeperJob { store, shared: in_database, metrics_days: self.metrics_days, metrics: registry.metrics.clone(), pools, instance: String::new() })
        } else {
            None
        };
        let parts = crate::server::Parts {
            states: registry.states.clone(),
            sessions: sessions.unwrap_or_else(|| registry.memory.clone()),
            limits: Arc::new(crate::limits::Limits::new(shared.clone())),
            metrics: self.metrics.then(|| registry.metrics.clone()),
            databases,
            keeper,
            #[cfg(feature = "stats")]
            history,
            hub: registry.hub.clone(),
            others: shared,
            tasks,
        };
        let blocked = ctx.ui.has_handler(ctx.id, "on_block").then_some(ctx.id);
        crate::server::start(config, table, parts, ctx.ui.poster(), notify, blocked)
    }

    /// Os bancos dos DataModules abertos e qual é o das rotas.
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    fn databases(&self, ui: &mut Ui) -> Result<crate::context::Databases, String> {
        let chosen = self.database.map(|id| aylis_db::pool(ui, id)).transpose()?;
        let all = aylis_db::databases(ui);
        let default = match chosen {
            None if all.len() == 1 => all.values().next().cloned().transpose()?,
            chosen => chosen,
        };
        for error in all.values().filter_map(|p| p.as_ref().err()) {
            aylis_core::stderr_line!("API: {error}");
        }
        // A estrutura dos bancos em dia antes do primeiro pedido.
        let ids: Vec<ComponentId> = ui.components().filter(|id| ui.get::<aylis_db::Database>(*id).is_some_and(|d| !d.migrations.trim().is_empty())).collect();
        for id in ids {
            let ran = aylis_db::migrate(ui, id)?;
            if self.log && !ran.is_empty() {
                println!("Banco {} atualizado: {}", ui.name(id).unwrap_or_default(), ran.join(", "));
            }
        }
        Ok(crate::context::Databases { default, all })
    }

    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    fn table(&self, ctx: &mut EventCtx<'_>) -> Result<crate::server::Table, String> {
        let info = self.info(ctx.ui.name(ctx.id).unwrap_or_default());
        let (modules, providers) = (modules(ctx.ui), providers(ctx.ui));
        let problems: Vec<String> = model::check_server(&info).into_iter().map(|p| p.message).collect();
        if !problems.is_empty() {
            return Err(problems.join("\n"));
        }
        let (pages, sites) = (pages(ctx.ui, &info)?, sites(ctx.ui, &info)?);
        let registry = ctx.ui.extension::<Registry>();
        let metrics = self.metrics.then_some(&*registry.metrics);
        let table = crate::server::Table::build(&info, &modules, &providers, pages, registry, metrics)?;
        Ok(table.with_sites(sites, metrics))
    }

    /// Relê os módulos, as rotas e os provedores sem parar (um DataModule criado depois, uma rota desligada).
    fn refresh(&mut self, ctx: &mut EventCtx<'_>) -> Result<(), String> {
        #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
        if self.running.is_some() {
            let (table, tasks) = (self.table(ctx)?, tasks(ctx.ui)?);
            let Some(running) = &mut self.running else { return Ok(()) };
            if table.has_protected() && !table.has_providers() && !running.can_identify() {
                return Err("há rotas protegidas, e o servidor ligou sem como identificar quem chama: desligue e ligue o active".into());
            }
            running.replace(table)?;
            running.schedule(tasks);
            return Ok(());
        }
        self.attempted = false;
        self.sync(ctx);
        Ok(())
    }
}

/// Os módulos dos DataModules abertos, por form e nome.
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
fn modules(ui: &Ui) -> Vec<Module> {
    let mut out: Vec<Module> = ui
        .components()
        .filter_map(|id| {
            let m = ui.get::<ApiModule>(id)?;
            let routes = ui
                .children(id)
                .iter()
                .flat_map(|&r| match (ui.get::<ApiRoute>(r), ui.get::<ApiTable>(r)) {
                    (Some(route), _) => route.routes(ui.name(r).unwrap_or_default()),
                    (_, Some(_)) => Arc::new(table(ui, r)).routes(),
                    _ => Vec::new(),
                })
                .collect();
            Some(Module {
                form: ui.name(ui.form_of(id)).unwrap_or_default().to_string(),
                name: ui.name(id).unwrap_or_default().to_string(),
                title: m.title.clone(),
                path: m.path.clone(),
                description: m.description.clone(),
                enabled: m.enabled,
                case_insensitive_paths: m.case_insensitive_paths,
                case_insensitive_params: m.case_insensitive_params,
                compression: m.compression,
                compress_responses: m.compress_responses,
                routes,
            })
        })
        .collect();
    out.sort_by(|a, b| (&a.form, &a.name).cmp(&(&b.form, &b.name)));
    out
}

/// Uma tabela com os detalhes dela, como o modelo a confere.
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
fn table(ui: &Ui, id: ComponentId) -> model::Table {
    let details = ui.children(id).iter().filter(|c| ui.get::<ApiTable>(**c).is_some()).map(|c| table(ui, *c)).collect();
    ui.get::<ApiTable>(id).map(|t| t.info(ui.name(id).unwrap_or_default(), details)).unwrap_or_default()
}

/// Os provedores externos dos DataModules abertos.
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
fn providers(ui: &Ui) -> Vec<model::Provider> {
    let mut out: Vec<model::Provider> = ui.components().filter_map(|id| Some(ui.get::<ApiOpenId>(id)?.provider(ui.name(ui.form_of(id)).unwrap_or_default(), ui.name(id).unwrap_or_default()))).collect();
    out.sort_by(|a, b| (&a.form, &a.name).cmp(&(&b.form, &b.name)));
    out
}

/// As tarefas agendadas dos DataModules abertos. A que ainda não tem função no código fica de fora.
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
fn tasks(ui: &mut Ui) -> Result<Vec<crate::tasks::TaskRun>, String> {
    let mut all: Vec<model::Task> = ui.components().filter_map(|id| Some(ui.get::<ApiTask>(id)?.task(ui.name(ui.form_of(id)).unwrap_or_default(), ui.name(id).unwrap_or_default()))).collect();
    all.sort_by(|a, b| (&a.form, &a.name).cmp(&(&b.form, &b.name)));
    let problems: Vec<String> = model::check_tasks(&all).into_iter().filter(|p| !p.pending).map(|p| format!("{}.{}: {}", p.form, p.component, p.message)).collect();
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let jobs = ui.extension::<Registry>();
    let mut out = Vec::new();
    for t in all.iter().filter(|t| t.enabled) {
        match jobs.task(&format!("{}.{}", t.form, t.handler.trim())) {
            Some(job) => out.push(crate::tasks::TaskRun::new(t, job)?),
            None => aylis_core::stderr_line!("API: a tarefa {}.{} não tem função no código", t.form, t.name),
        }
    }
    Ok(out)
}

/// Os arquivos de uma pasta dos `assets` do projeto, na memória.
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
fn project_files(ui: &Ui, folder: &str) -> Result<crate::files::Root, String> {
    let resources = ui.services().resources.as_ref().ok_or("este programa não tem os arquivos do projeto")?;
    let prefix = format!("{folder}/");
    let files: Vec<(String, Vec<u8>)> = resources.list(&prefix).into_iter().filter_map(|name| Some((name.strip_prefix(&prefix)?.to_string(), resources.read(&name)?))).collect();
    if files.is_empty() { Err(format!("nenhum arquivo em {folder}")) } else { Ok(crate::files::Root::memory(files)) }
}

/// Os arquivos das páginas ligadas: a personalizada ou a pronta.
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
fn pages(ui: &Ui, info: &model::ServerInfo) -> Result<crate::server::Pages, String> {
    use model::ApiPage;
    let root = |page: ApiPage| {
        if info.page_path(page).is_none() {
            return Ok(None);
        }
        if let Some(folder) = model::asset_folder(info.page_folder(page)) {
            return project_files(ui, &folder).map(Some).map_err(|e| format!("{}: {e} (publique o projeto da página nela)", page.property()));
        }
        match page {
            // A documentação nasce ligada: sem a página, a API liga assim mesmo, com o `openapi.json`.
            ApiPage::Docs => crate::pages::docs().or_else(|e| {
                aylis_core::stderr_line!("API: documentação: {e}");
                Ok::<_, &str>(crate::files::Root::memory([]))
            }),
            ApiPage::Stats => crate::pages::stats(),
        }
        .map(Some)
        .map_err(|e| format!("{}: {e}", page.property()))
    };
    Ok(crate::server::Pages { docs: root(ApiPage::Docs)?, stats: root(ApiPage::Stats)? })
}

/// Os sites dos DataModules abertos, com os arquivos do projeto já na memória.
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
fn sites(ui: &Ui, info: &model::ServerInfo) -> Result<Vec<crate::files::Site>, String> {
    use crate::files::{Csp, Root, Site};
    let mut all: Vec<(model::Site, crate::ApiFileStore)> = ui
        .components()
        .filter_map(|id| {
            let f = ui.get::<ApiFiles>(id)?;
            Some((f.site(ui.name(ui.form_of(id)).unwrap_or_default(), ui.name(id).unwrap_or_default()), f.store.clone()))
        })
        .collect();
    all.sort_by(|(a, _), (b, _)| (&a.form, &a.name).cmp(&(&b.form, &b.name)));
    let infos: Vec<model::Site> = all.iter().map(|(s, _)| s.clone()).collect();
    let problems: Vec<String> = model::check_sites(&infos).into_iter().map(|p| format!("{}.{}: {}", p.form, p.component, p.message)).collect();
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    all.into_iter()
        .filter(|(s, _)| s.enabled)
        .map(|(s, store)| {
            let root = match s.source {
                model::ApiFilesSource::Folder => Root::folder(s.folder.trim()),
                model::ApiFilesSource::Memory => Ok(Root::memory([])),
                model::ApiFilesSource::Project => s.project_folder().and_then(|folder| project_files(ui, &folder)),
            }
            .map_err(|e| format!("{}.{}: {e}", s.form, s.name))?;
            let (path, max_age) = (s.full_path().trim_end_matches('/').to_string(), s.cache_browser.div_ceil(1000));
            Ok(Site { path, root, store, index: s.index.trim().to_string(), single_page: s.single_page, max_age, csp: Csp::new(&s.content_security_policy), compression: info.compression, counters: None })
        })
        .collect()
}

impl Component for ApiServer {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "ApiServer"
    }

    properties! {
        active: bool => "Behavior",
        port: u32 [max(65535.0)] => "Behavior",
        allow_network: bool => "Behavior",
        address: String => "Behavior",
        base_path: String => "Behavior",
        auth: ApiAuthModes => "Security",
        auth_handler: String => "Security",
        api_key_header: String => "Security",
        secret_env: String => "Security",
        token_issuer: String => "Security",
        token_lifetime: u32 as Duration => "Security",
        session_lifetime: u32 as Duration => "Security",
        cors_origins: Vec<String> => "Security",
        cors_headers: Vec<String> => "Security",
        tls_cert: String => "Security",
        tls_key: String => "Security",
        trusted_proxies: Vec<String> => "Security",
        case_insensitive_paths: bool => "Behavior",
        case_insensitive_params: bool => "Behavior",
        decode_slashes: bool => "Security",
        max_body: u32 => "Limits",
        request_timeout: u32 as Duration => "Limits",
        max_connections: u32 => "Limits",
        max_sockets: u32 => "Limits",
        sockets_per_user: u32 => "Limits",
        socket_ping: u32 as Duration => "Limits",
        workers: u32 => "Limits",
        rate_limit: u32 => "Limits",
        cache_size: u32 => "Cache",
        compression: ApiCompression => "Behavior",
        compress_responses: bool => "Behavior",
        block_after: u32 => "Security",
        block_window: u32 as Duration => "Security",
        block_time: u32 as Duration => "Security",
        health_path: String => "Behavior",
        metrics: bool => "Behavior",
        metrics_path: String => "Behavior",
        metrics_token_env: String => "Security",
        metrics_days: u32 => "Behavior",
        database: Option<ComponentId> => "Data",
        multi_instance: bool => "Behavior",
        title: String => "Documentation",
        version: String => "Documentation",
        description: String => "Documentation",
        on_error_response: String => "Behavior",
        error_schema: String => "Documentation",
        docs: ApiDocs => "Documentation",
        docs_path: String => "Documentation",
        docs_page: String => "Documentation",
        stats: ApiStats => "Security",
        stats_path: String => "Behavior",
        stats_page: String => "Behavior",
        stats_file: String => "Behavior",
        stats_days: u32 => "Behavior",
        stats_calls: u32 => "Behavior",
        log: bool => "Behavior";
        events: on_request: ApiLog, on_error: String, on_block: String;
        computed: url: String => url / ignore_text, docs_url: String => docs_url / ignore_text, stats_url: String => stats_url / ignore_text, running: bool => running / ignore_bool, last_error: String => last_error / ignore_text
    }

    fn default_event(&self) -> Option<&'static str> {
        Some("on_request")
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("refresh_routes", &[], None),
            MethodInfo::new("blocked_addresses", &[], Some(PropKind::List)),
            MethodInfo::new("unblock_address", &[PropKind::String], Some(PropKind::Bool)).params(&["address"]),
        ];
        METHODS
    }

    /// `blocked_addresses()`: os endereços bloqueados agora (o `block_after`); `unblock_address(address)`
    /// solta um deles (`false`: não estava bloqueado).
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "refresh_routes" => self.refresh(ctx).map(|()| PropValue::Null),
            "blocked_addresses" => Ok(PropValue::List(self.blocked_addresses())),
            "unblock_address" => {
                let address = args.first().and_then(|v| v.to_str().ok()).ok_or("unblock_address: falta o endereço")?;
                self.unblock_address(address).map(PropValue::Bool)
            }
            _ => Err(format!("ApiServer não tem o método '{method}'")),
        }
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if !matches!(name, "url" | "docs_url" | "stats_url" | "running" | "last_error") {
            // Religa com a configuração nova.
            self.running = None;
            self.attempted = false;
        }
        // Ligar fica para o timer: todos os DataModules do início já carregados, e várias
        // propriedades trocadas em seguida religam uma vez só.
        if !self.active {
            self.sync(ctx);
        }
    }
}

impl aylis_core::Timed for ApiServer {
    fn timer_interval(&self) -> Option<f64> {
        (self.active && self.running.is_none() && !self.attempted).then_some(0.05)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        self.sync(ctx);
    }
}

// ---------------------------------------------------------------------------
// ApiModule e ApiRoute

/// Um assunto da API (Clientes, Pedidos), com as rotas ([`ApiRoute`]) como filhas. Fica num
/// DataModule, que é o fonte dos handlers.
pub struct ApiModule {
    /// O nome na tela de rotas e na documentação (vazio: o do componente).
    pub title: String,
    /// O começo do caminho das rotas (`/clientes`).
    pub path: String,
    /// Sobre o assunto do módulo, na documentação.
    pub description: String,
    /// Desligado, nenhuma rota dele responde (404).
    pub enabled: bool,
    /// O caminho das rotas dele sem diferenciar maiúsculas: como o servidor diz, ou ligado ou
    /// desligado só neste módulo.
    pub case_insensitive_paths: ApiInherit,
    /// O nome dos parâmetros sem diferenciar maiúsculas: como o servidor diz, ou só neste módulo.
    pub case_insensitive_params: ApiInherit,
    /// A compactação das respostas das rotas dele: como o servidor, ou outra só aqui.
    pub compression: ApiCompressionChoice,
    /// Compacta as respostas das rotas dele: como o servidor diz, ou só aqui.
    pub compress_responses: ApiInherit,
}

impl Default for ApiModule {
    fn default() -> Self {
        Self { title: String::new(), path: String::new(), description: String::new(), enabled: true, case_insensitive_paths: ApiInherit::Inherit, case_insensitive_params: ApiInherit::Inherit, compression: ApiCompressionChoice::Inherit, compress_responses: ApiInherit::Inherit }
    }
}

impl Component for ApiModule {
    fn class_name(&self) -> &'static str {
        "ApiModule"
    }

    properties! {
        title: String => "Behavior",
        path: String => "Behavior",
        description: String => "Documentation",
        enabled: bool => "Behavior",
        case_insensitive_paths: ApiInherit => "Behavior",
        case_insensitive_params: ApiInherit => "Behavior",
        compression: ApiCompressionChoice => "Behavior",
        compress_responses: ApiInherit => "Behavior"
    }
}

/// Uma rota da API: filha de um [`ApiModule`]. O servidor confere o acesso, a permissão e os
/// parâmetros antes de chamar o `handler`.
pub struct ApiRoute {
    /// Um pedido com resposta, ou uma conexão que fica aberta: `websocket` (mensagens nos dois
    /// sentidos) ou `events` (só do servidor para quem chama).
    pub kind: ApiRouteKind,
    /// Os métodos HTTP que a rota atende: quase sempre um; vários (ou `any`, todos) para uma rota
    /// antiga que responde igual a GET e a POST, com o mesmo handler (o `ctx.method()` diz qual
    /// veio). Uma rota que fica aberta é só GET.
    pub methods: crate::ApiMethods,
    /// O caminho depois do módulo (`/{id}`); vazio: o do módulo.
    pub path: String,
    /// Nasce protegida; `public` deixa qualquer um chamar.
    pub access: ApiAccess,
    /// As permissões que quem chama precisa ter, todas.
    pub permission: Vec<String>,
    /// A função no fonte do DataModule (`fn(XRequest, &ApiContext) -> Result<ApiResponse, ApiError>`).
    pub handler: String,
    /// Uma frase sobre o que a rota faz.
    pub summary: String,
    /// Os detalhes da rota, na documentação.
    pub description: String,
    /// O que ela responde, na documentação: o status, quando e um exemplo. As recusas do servidor
    /// (400, 401, 403, 409, 429) já entram sozinhas.
    pub replies: String,
    /// Em desuso: continua atendendo, e a documentação avisa para não começar a usar.
    pub deprecated: bool,
    /// Os parâmetros do caminho, da query, dos cabeçalhos e do corpo (JSON).
    pub params: String,
    /// As regras entre os parâmetros (JSON): `one_of` (exatamente um), `any_of` (ao menos um),
    /// `exclusive` (no máximo um) e `all_or_none`, com grupos `a+b` que vão juntos. O servidor
    /// recusa com 400, dizendo a regra; a documentação a mostra na rota.
    pub rules: String,
    /// O corpo chega aos pedaços ao handler (`ctx.reader()`), sem passar inteiro pela memória: para
    /// receber arquivos. O `request_timeout` vira o tempo sem chegar nada, e não o do envio todo.
    pub stream_body: bool,
    /// O maior corpo desta rota, em bytes; 0: o `max_body` do servidor.
    pub max_body: i64,
    /// Pedidos que a rota atende ao mesmo tempo; 1: um por vez; 0: sem limite.
    pub max_concurrent: u32,
    /// Um pedido por vez para o mesmo valor: os parâmetros que formam a chave
    /// (`pedido`). Também `@user` (quem chama), `@user.campo` (um dado dele, como a empresa) e
    /// `@address`. Com o parâmetro ausente, não trava.
    pub lock_by: Vec<String>,
    /// Divide a trava do `lock_by` com as rotas que têm o mesmo nome aqui (faturar e cancelar o
    /// mesmo pedido); vazio: a trava é só desta rota.
    pub lock_name: String,
    /// O que fazer com quem chega com a rota ou o valor ocupado: recusar ou deixar esperando a vez.
    pub when_busy: ApiBusy,
    /// Pedidos por minuto nesta rota; 0: sem limite. Conta também o `rate_limit` do servidor.
    pub rate_limit: u32,
    /// De quem são os pedidos que o `rate_limit` conta.
    pub rate_by: ApiRateBy,
    /// Como reconhecer o pedido repetido (a rede caiu, o clique duplo): ele recebe a resposta do
    /// primeiro, sem rodar o handler de novo. Só a que deu certo é guardada.
    pub repeat: ApiRepeat,
    /// Por quanto tempo um repetido é reconhecido; 0: um dia pela chave, 10 segundos pelo conteúdo.
    pub repeat_window: u32,
    /// Guarda a resposta (200, de um GET) na memória por este tempo: os pedidos iguais a recebem sem
    /// rodar o handler, e os que chegam juntos esperam o primeiro. O acesso, a permissão e os limites
    /// continuam conferidos em cada pedido. São iguais os de mesmo caminho, query e parâmetros: um
    /// cabeçalho que muda a resposta precisa estar no `params`. 0: não guarda.
    pub cache_time: u32,
    /// De quem é a resposta guardada. Nasce separada por usuário.
    pub cache_by: ApiCacheBy,
    /// Os nomes com que o `cache_clear` e o `ctx.clear_cache` limpam o que esta rota guardou;
    /// entre chaves, o valor de um parâmetro (`["clientes", "cliente {id}"]`).
    pub cache_names: Vec<String>,
    /// Por quanto tempo quem recebeu (o navegador, o app) usa a resposta sem perguntar de novo: limpar
    /// não alcança essa cópia. 0: pergunta sempre, e o que não mudou volta como 304, sem o corpo.
    pub cache_browser: u32,
    /// Os nomes que esta rota limpa quando dá certo (`["clientes", "cliente {id}"]`, ou
    /// `*` para todos): a que grava limpa o que as de leitura guardaram. Com o `multi_instance`, também
    /// nas outras cópias, em menos de um segundo.
    pub cache_clear: Vec<String>,
    /// A compactação das respostas dela: como o módulo, ou outra só aqui.
    pub compression: ApiCompressionChoice,
    /// Compacta as respostas dela: como o módulo diz, ou só aqui.
    pub compress_responses: ApiInherit,
    /// Desligada, responde 404.
    pub enabled: bool,
}

impl Default for ApiRoute {
    fn default() -> Self {
        Self {
            kind: ApiRouteKind::Request,
            methods: crate::ApiMethods::GET,
            path: String::new(),
            access: ApiAccess::Authenticated,
            permission: Vec::new(),
            handler: String::new(),
            summary: String::new(),
            description: String::new(),
            replies: String::new(),
            deprecated: false,
            params: String::new(),
            rules: String::new(),
            stream_body: false,
            max_body: 0,
            max_concurrent: 0,
            lock_by: Vec::new(),
            lock_name: String::new(),
            when_busy: ApiBusy::Reject,
            rate_limit: 0,
            rate_by: ApiRateBy::Caller,
            repeat: ApiRepeat::Off,
            repeat_window: 0,
            cache_time: 0,
            cache_by: ApiCacheBy::Caller,
            cache_names: Vec::new(),
            cache_browser: 0,
            cache_clear: Vec::new(),
            compression: ApiCompressionChoice::Inherit,
            compress_responses: ApiInherit::Inherit,
            enabled: true,
        }
    }
}

impl ApiRoute {
    /// A rota como o modelo a confere: uma por método.
    pub fn routes(&self, name: &str) -> Vec<Route> {
        self.route(name).each_method()
    }

    /// A rota como o modelo a confere, com o primeiro método.
    pub fn route(&self, name: &str) -> Route {
        Route {
            name: name.to_string(),
            kind: self.kind,
            method: self.methods.first(),
            methods: self.methods,
            path: self.path.clone(),
            access: self.access,
            permission: self.permission.join(";"),
            handler: self.handler.clone(),
            summary: self.summary.clone(),
            params: model::params_from_text(&self.params),
            rules: model::rules_from_text(&self.rules),
            stream_body: self.stream_body,
            max_body: self.max_body,
            max_concurrent: self.max_concurrent,
            lock_by: self.lock_by.join(";"),
            lock_name: self.lock_name.clone(),
            when_busy: self.when_busy,
            rate_limit: self.rate_limit,
            rate_by: self.rate_by,
            repeat: self.repeat,
            repeat_window: self.repeat_window,
            cache_time: self.cache_time,
            cache_by: self.cache_by,
            cache_names: self.cache_names.join(";"),
            cache_browser: self.cache_browser,
            cache_clear: self.cache_clear.join(";"),
            compression: self.compression,
            compress_responses: self.compress_responses,
            description: self.description.clone(),
            replies: model::replies_from_text(&self.replies),
            deprecated: self.deprecated,
            enabled: self.enabled,
            table: None,
        }
    }
}

impl Component for ApiRoute {
    fn class_name(&self) -> &'static str {
        "ApiRoute"
    }

    properties! {
        kind: ApiRouteKind => "Behavior",
        methods: crate::ApiMethods => "Behavior",
        path: String => "Behavior",
        access: ApiAccess => "Security",
        permission: Vec<String> => "Security",
        handler: String => "Behavior",
        summary: String => "Documentation",
        description: String => "Documentation",
        replies: String as RecordList(&API_REPLY_RECORD) => "Documentation",
        deprecated: bool => "Documentation",
        params: String as RecordList(&API_PARAM_RECORD) => "Behavior",
        rules: String as RecordList(&API_RULE_RECORD) => "Behavior",
        stream_body: bool => "Behavior",
        max_body: i64 [min(0.0)] => "Limits",
        max_concurrent: u32 => "Limits",
        lock_by: Vec<String> => "Limits",
        lock_name: String => "Limits",
        when_busy: ApiBusy => "Limits",
        rate_limit: u32 => "Limits",
        rate_by: ApiRateBy => "Limits",
        repeat: ApiRepeat => "Limits",
        repeat_window: u32 as Duration => "Limits",
        cache_time: u32 as Duration => "Cache",
        cache_by: ApiCacheBy => "Cache",
        cache_names: Vec<String> => "Cache",
        cache_browser: u32 as Duration => "Cache",
        cache_clear: Vec<String> => "Cache",
        compression: ApiCompressionChoice => "Behavior",
        compress_responses: ApiInherit => "Behavior",
        enabled: bool => "Behavior"
    }
}

// ---------------------------------------------------------------------------
// ApiTable

/// Uma tabela do banco na API, sem escrever as rotas: a lista por partes, um registro, e a gravação do
/// que mudou num `ClientDataSet` (o delta do `apply_updates`), com mestre e detalhe. Fica num
/// [`ApiModule`] e usa o `database` do [`ApiServer`].
///
/// Saem três rotas: `GET /clientes` (`limit`, `offset`, `sort` e os `filter_fields`), `GET
/// /clientes/{id}` e `POST /clientes/changes`. A gravação é tudo ou nada, e um registro que outra
/// pessoa mudou depois da carga é recusado, em vez de gravado por cima.
///
/// Um detalhe (os itens do pedido) é outro `ApiTable` dentro deste, com o `master_fields`: ganha a
/// rota `GET /pedidos/{id}/itens` e entra no delta do mestre.
///
/// Nada sai sem dizer: o `fields` lista as colunas, e o `scope` prende cada um aos registros dele. A
/// regra de negócio fica no `handler`, que roda antes de gravar cada registro.
pub struct ApiTable {
    /// A tabela, com o esquema se preciso (`vendas.pedidos`).
    pub table: String,
    /// O caminho depois do módulo; vazio: o do módulo. Num detalhe, depois do registro do mestre;
    /// vazio: o nome da tabela.
    pub path: String,
    /// As colunas da chave. Uma só, com o valor vazio ou negativo num
    /// registro novo, é a que o banco gera.
    pub key_fields: Vec<String>,
    /// As colunas que a API entrega e grava; `*`: todas, também as que a tabela
    /// ganhar depois.
    pub fields: Vec<String>,
    /// As que saem e nunca são gravadas pelo que veio de quem chama (o `handler` ainda pode).
    pub read_only_fields: Vec<String>,
    /// As colunas que filtram a lista, cada uma num parâmetro (`?cidade=Recife`, `?nome=Ana%`).
    pub filter_fields: Vec<String>,
    /// A ordem de quando ninguém pede outra (`["nome", "total desc"]`); vazia: a da chave.
    pub order_by: Vec<String>,
    /// Só os registros de quem chama: `empresa_id=@user.empresa`. Vale na leitura e na gravação, e o
    /// registro novo já nasce com o valor. Também `@user`.
    pub scope: Vec<String>,
    /// Num detalhe, a ligação com o mestre: `pedido_id=id`.
    pub master_fields: Vec<String>,
    /// Num detalhe, o nome do `ClientDataSet` dele no app; vazio: o da tabela ou deste componente.
    pub data_set: String,
    /// O que se pode fazer.
    pub actions: ApiTableActions,
    /// O maior número de registros por resposta.
    pub page_size: u32,
    /// Nasce protegida; `public` deixa qualquer um chamar. Num detalhe, vale a do mestre.
    pub access: ApiAccess,
    /// As permissões para ler. Num detalhe, valem as do mestre.
    pub permission: Vec<String>,
    /// As que gravar também pede.
    pub write_permission: Vec<String>,
    /// A função no fonte do DataModule que roda antes de gravar cada registro, na mesma transação: ela
    /// muda os valores, ou recusa com um erro (`fn(&mut ApiChange, &Db, &ApiContext) -> Result<(), ApiError>`).
    pub handler: String,
    /// A compactação das respostas das rotas dela: como o módulo, ou outra só aqui.
    pub compression: ApiCompressionChoice,
    /// Compacta as respostas das rotas dela: como o módulo diz, ou só aqui.
    pub compress_responses: ApiInherit,
    /// Desligada, responde 404.
    pub enabled: bool,
}

impl Default for ApiTable {
    fn default() -> Self {
        Self {
            table: String::new(),
            path: String::new(),
            key_fields: aylis_core::texts(["id"]),
            fields: Vec::new(),
            read_only_fields: Vec::new(),
            filter_fields: Vec::new(),
            order_by: Vec::new(),
            scope: Vec::new(),
            master_fields: Vec::new(),
            data_set: String::new(),
            actions: ApiTableActions::ALL,
            page_size: crate::crud::DEFAULT_PAGE,
            access: ApiAccess::Authenticated,
            permission: Vec::new(),
            write_permission: Vec::new(),
            handler: String::new(),
            compression: ApiCompressionChoice::Inherit,
            compress_responses: ApiInherit::Inherit,
            enabled: true,
        }
    }
}

impl ApiTable {
    /// A tabela como o modelo a confere.
    pub fn info(&self, name: &str, details: Vec<model::Table>) -> model::Table {
        model::Table {
            name: name.to_string(),
            table: self.table.clone(),
            path: self.path.clone(),
            data_set: self.data_set.clone(),
            key_fields: self.key_fields.join(";"),
            fields: self.fields.join(";"),
            read_only_fields: self.read_only_fields.join(";"),
            filter_fields: self.filter_fields.join(";"),
            order_by: self.order_by.join(";"),
            scope: self.scope.join(";"),
            master_fields: self.master_fields.join(";"),
            actions: self.actions,
            page_size: self.page_size,
            access: self.access,
            permission: self.permission.join(";"),
            write_permission: self.write_permission.join(";"),
            handler: self.handler.clone(),
            compression: self.compression,
            compress_responses: self.compress_responses,
            enabled: self.enabled,
            details,
        }
    }
}

impl Component for ApiTable {
    fn class_name(&self) -> &'static str {
        "ApiTable"
    }

    properties! {
        table: String => "Data",
        path: String => "Behavior",
        key_fields: Vec<String> => "Data",
        fields: Vec<String> => "Data",
        read_only_fields: Vec<String> => "Data",
        filter_fields: Vec<String> => "Data",
        order_by: Vec<String> => "Data",
        scope: Vec<String> => "Security",
        master_fields: Vec<String> => "Data",
        data_set: String => "Data",
        actions: ApiTableActions => "Security",
        page_size: u32 [min(1.0), max(10000.0)] => "Limits",
        access: ApiAccess => "Security",
        permission: Vec<String> => "Security",
        write_permission: Vec<String> => "Security",
        handler: String => "Behavior",
        compression: ApiCompressionChoice => "Behavior",
        compress_responses: ApiInherit => "Behavior",
        enabled: bool => "Behavior"
    }
}

// ---------------------------------------------------------------------------
// ApiOpenId

/// Um provedor de login externo (OpenID Connect): Google, Microsoft Entra, Keycloak, Auth0... Quem já
/// entrou nele chama a API com o token que recebeu, no `Authorization: Bearer`, ao lado dos modos do
/// `auth` do [`ApiServer`]. Um componente por provedor, no mesmo DataModule ou em outro.
///
/// O servidor busca as chaves do provedor (por HTTPS) e confere a assinatura, o emissor, o `audience`
/// e a validade. O login em si é do site ou do app, e não da API.
///
/// Estar no provedor não é ser seu usuário: no Google, qualquer conta passa. Dê as permissões no
/// `auth_handler` (o `ApiCredentials::OpenId`) ou pelo `permissions_claim`, e peça uma nas rotas.
pub struct ApiOpenId {
    /// O endereço do provedor, como no `iss` dos tokens (`https://accounts.google.com`).
    pub issuer: String,
    /// O código do seu aplicativo no provedor (o `aud` dos tokens); pode ter vários.
    /// Obrigatório: sem ele, um token dado a outro site serviria aqui.
    pub audience: Vec<String>,
    /// O campo do token com as permissões: uma lista ou um texto com espaços. Com ponto, um campo
    /// dentro de outro (`realm_access.roles`, no Keycloak). Vazio: nenhuma.
    pub permissions_claim: String,
    /// O começo do código do usuário (`google:1234`): separa os do provedor dos seus.
    pub user_prefix: String,
    /// Desligado, os tokens deste provedor são recusados.
    pub enabled: bool,
}

impl Default for ApiOpenId {
    fn default() -> Self {
        Self { issuer: String::new(), audience: Vec::new(), permissions_claim: model::DEFAULT_PERMISSIONS_CLAIM.into(), user_prefix: model::DEFAULT_USER_PREFIX.into(), enabled: true }
    }
}

impl ApiOpenId {
    /// O provedor como o modelo o confere.
    pub fn provider(&self, form: &str, name: &str) -> model::Provider {
        model::Provider {
            form: form.to_string(),
            name: name.to_string(),
            issuer: self.issuer.clone(),
            audience: self.audience.join(";"),
            permissions_claim: self.permissions_claim.clone(),
            user_prefix: self.user_prefix.clone(),
            enabled: self.enabled,
        }
    }
}

impl Component for ApiOpenId {
    fn class_name(&self) -> &'static str {
        "ApiOpenId"
    }

    properties! {
        issuer: String => "Security",
        audience: Vec<String> => "Security",
        permissions_claim: String => "Security",
        user_prefix: String => "Security",
        enabled: bool => "Behavior"
    }
}

/// Uma tarefa agendada da API (limpar o que venceu, mandar o resumo do dia): roda numa thread do
/// servidor enquanto ele está ligado, com o banco e o mesmo contexto das rotas.
///
/// Com o `multi_instance` do [`ApiServer`], cada hora roda uma vez só, na cópia que chegar primeiro.
/// Uma tarefa que ainda não terminou pula a hora seguinte. Uma que falha vai para o stderr e para as
/// métricas (`TASK dmRotinas.tskLimpar`), e roda de novo na próxima hora; a que passou com o programa
/// desligado não é refeita.
pub struct ApiTask {
    /// De quanto em quanto tempo, contado do começo do dia em UTC: de hora em hora roda na hora cheia.
    /// Zero: só pelo `at`.
    pub every: u32,
    /// As horas do dia, no fuso deste computador (`["03:00", "15:30"]`).
    pub at: Vec<String>,
    /// A função do fonte do DataModule.
    pub handler: String,
    /// Desligada, não roda.
    pub enabled: bool,
}

impl Default for ApiTask {
    fn default() -> Self {
        Self { every: 0, at: Vec::new(), handler: String::new(), enabled: true }
    }
}

impl ApiTask {
    /// A tarefa como o modelo a confere.
    pub fn task(&self, form: &str, name: &str) -> model::Task {
        model::Task { form: form.to_string(), name: name.to_string(), every: self.every, at: self.at.join(";"), handler: self.handler.clone(), enabled: self.enabled }
    }
}

impl Component for ApiTask {
    fn class_name(&self) -> &'static str {
        "ApiTask"
    }

    properties! {
        every: u32 as Duration => "Behavior",
        at: Vec<String> => "Behavior",
        handler: String => "Behavior",
        enabled: bool => "Behavior"
    }
}

/// Os arquivos de um site, entregues pela própria API como num nginx: o navegador abre o endereço e
/// recebe o `index.html`, os scripts e as imagens. Com a tela e a API no mesmo endereço, não é
/// preciso configurar o CORS nem publicar duas coisas.
///
/// Os arquivos vêm de uma pasta, dos `assets` do projeto (dentro do executável, sem pasta nenhuma no
/// servidor) ou só da memória, postos pelo código. Os postos pelo código valem mais que os outros.
///
/// Uma rota da API no mesmo caminho vale mais que um arquivo, e um endereço errado dentro do
/// `base_path` continua sendo um 404 da API. Os arquivos são públicos: o que é só de quem entrou sai
/// por uma rota. Nunca saem os nomes que começam com ponto (`.env`, `.git`), o que um atalho aponta
/// para fora da pasta nem a lista dos arquivos.
pub struct ApiFiles {
    /// O começo do endereço, fora do `base_path`; `/`: o site inteiro.
    pub path: String,
    /// De onde vêm os arquivos.
    pub source: ApiFilesSource,
    /// A pasta: com `source = folder`, um caminho do computador (um relativo vale ao lado do
    /// executável); com `project`, uma dentro dos `assets` (`assets/site`).
    pub folder: String,
    /// A página que abre numa pasta.
    pub index_page: String,
    /// O site é uma página só, que monta as telas pelo endereço (React, Vue, Angular): um caminho que
    /// não é arquivo (`/clientes/7`) abre o `index_page` da raiz, em vez de um 404.
    pub single_page: bool,
    /// Por quanto tempo o navegador usa um arquivo sem perguntar se mudou; 0: pergunta sempre, e o que
    /// não mudou não vem de novo. As páginas HTML perguntam sempre. Use um tempo quando o nome do
    /// arquivo muda com o conteúdo (`app.3f9c2a.js`).
    pub cache_browser: u32,
    /// O que o navegador pode carregar e executar no site (o cabeçalho `Content-Security-Policy`):
    /// `default-src 'self'; script-src 'self' 'wasm-unsafe-eval' {scripts}`. O `{scripts}` vira os
    /// códigos dos scripts escritos na própria página, como o que abre um app web do Aylis: só eles
    /// rodam, sem o `'unsafe-inline'`. Vazio: sem o cabeçalho.
    pub content_security_policy: String,
    /// Desligado, os arquivos não saem.
    pub enabled: bool,
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    store: crate::ApiFileStore,
}

impl Default for ApiFiles {
    fn default() -> Self {
        let s = model::Site::default();
        Self {
            path: s.path,
            source: s.source,
            folder: s.folder,
            index_page: s.index,
            single_page: s.single_page,
            cache_browser: s.cache_browser,
            content_security_policy: s.content_security_policy,
            enabled: s.enabled,
            #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
            store: Default::default(),
        }
    }
}

impl ApiFiles {
    /// O site como o modelo o confere.
    pub fn site(&self, form: &str, name: &str) -> model::Site {
        model::Site {
            form: form.to_string(),
            name: name.to_string(),
            path: self.path.clone(),
            source: self.source,
            folder: self.folder.clone(),
            index: self.index_page.clone(),
            single_page: self.single_page,
            cache_browser: self.cache_browser,
            content_security_policy: self.content_security_policy.trim().to_string(),
            enabled: self.enabled,
        }
    }
}

impl Component for ApiFiles {
    fn class_name(&self) -> &'static str {
        "ApiFiles"
    }

    properties! {
        path: String => "Behavior",
        source: ApiFilesSource => "Behavior",
        folder: String => "Behavior",
        index_page: String => "Behavior",
        single_page: bool => "Behavior",
        cache_browser: u32 as Duration => "Cache",
        content_security_policy: String => "Security",
        enabled: bool => "Behavior"
    }

    /// `put_text(path, content)` põe um arquivo de texto na memória; `remove_file(path)` o tira, e
    /// `clear_files()`, todos. Os de bytes vão pelo [`files`].
    #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
    fn invoke(&mut self, _ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        let text = |i: usize| args.get(i).and_then(|v| v.to_str().ok()).ok_or_else(|| format!("{method}: falta um texto"));
        match method {
            "put_text" => self.store.put(text(0)?, text(1)?.as_bytes()).map(|()| PropValue::Null),
            "remove_file" => Ok(PropValue::Bool(self.store.remove(text(0)?))),
            "clear_files" => {
                self.store.clear();
                Ok(PropValue::Null)
            }
            _ => Err(format!("ApiFiles não tem o método '{method}'")),
        }
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("put_text", &[PropKind::String, PropKind::String], None).params(&["path", "content"]),
            MethodInfo::new("remove_file", &[PropKind::String], Some(PropKind::Bool)).params(&["path"]),
            MethodInfo::new("clear_files", &[], None),
        ];
        METHODS
    }
}

/// O `on_block`: o endereço que acabou de ser bloqueado.
#[allow(dead_code)]
pub(crate) fn fire_block(ui: &mut Ui, id: ComponentId, address: String) {
    ui.fire(id, "on_block", &EventArgs::Text(address));
}

/// O servidor guarda o id para o `on_request`.
#[allow(dead_code)]
pub(crate) fn fire_log(ui: &mut Ui, id: ComponentId, log: &ApiLog) {
    ui.fire(id, "on_request", &EventArgs::Text(serde_json::to_string(log).unwrap_or_default()));
}
