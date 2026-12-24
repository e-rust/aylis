//! # aylis-api
//!
//! As APIs do Aylis, no console e no serviço: as rotas são componentes, cadastradas na IDE, e o
//! código do app só recebe o pedido já conferido.
//!
//! | Componente | O que é |
//! |---|---|
//! | [`ApiServer`] | o servidor HTTP: a porta, a autenticação, o CORS e os limites |
//! | [`ApiModule`] | um assunto da API (Clientes, Pedidos): o título e o prefixo do caminho |
//! | [`ApiRoute`] | uma rota do módulo: método, caminho, acesso, permissão, parâmetros e handler |
//! | [`ApiOpenId`] | um provedor de login externo (Google, Microsoft, Keycloak) |
//! | [`ApiTable`] | uma tabela do banco: lista, um registro e o delta do `ClientDataSet`, sem handler |
//! | [`ApiTask`] | uma tarefa agendada (a limpeza da madrugada), uma vez só entre as cópias |
//! | [`ApiFiles`] | os arquivos de um site, com o `index.html`: a API entrega também o frontend |
//!
//! Os handlers de rota rodam em várias threads, ao contrário dos eventos: não recebem o `Ui` nem o
//! form. O que dividem fica no [`set_state`], e o [`ApiContext::post`] leva algo à thread dos
//! componentes.
//!
//! Uma rota também pode ficar aberta (o [`ApiRouteKind`]): WebSocket, com mensagens nos dois sentidos,
//! ou eventos (SSE), só do servidor para quem chama.
//!
//! O [`model`] não depende do servidor: o gerador de código e a IDE conferem as rotas por ele.

mod auth;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
mod cache;
mod components;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
mod compression;
mod context;
mod crud;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
mod files;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
mod form;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
mod guard;
#[cfg(all(feature = "stats", not(target_arch = "wasm32")))]
mod history;
#[cfg(all(feature = "https", not(target_arch = "wasm32")))]
mod https;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
mod limits;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
mod live;
mod methods;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
mod metrics;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
mod pages;
pub mod model;
#[cfg(all(feature = "openid", not(target_arch = "wasm32")))]
mod openid;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
mod server;
pub mod openapi;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
mod password;
mod sessions;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
mod store;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
mod table;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
mod tasks;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
mod token;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
mod transfer;

pub use auth::ApiAuthModes;
pub use methods::ApiMethods;
pub use crud::ApiTableActions;
pub use components::{API_LOG, API_PARAM_RECORD, API_REPLY_RECORD, API_RULE_RECORD, ApiFiles, ApiLog, ApiModule, ApiOpenId, ApiRoute, ApiServer, ApiTable, ApiTask, register, register_auth, register_error_response, register_route, set_session_store, set_state};
pub use context::{ApiContext, ApiCredentials, ApiError, ApiFieldError, ApiRequest, ApiResponse, ApiUser, FromParam, field_optional, field_required};
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub use components::{clear_cache, files, register_events, register_socket, register_table, register_task, set_shared_store, sockets, user_sockets};
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub use files::ApiFileStore;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub use form::{ApiFile, ApiForm, ApiPart};
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub use password::{hash_password, key_mark, new_key, password_is_outdated, verify_password};
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub use table::{ApiChange, ApiChangeKind};
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub use live::{ApiMessage, ApiSocket, ApiSockets};
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub use context::ApiLock;
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub use limits::{ApiRepeated, ApiSaved, ApiSharedStore};
#[cfg(all(feature = "server", not(target_arch = "wasm32")))]
pub use metrics::{ApiMetric, TIME_BUCKETS};
pub use model::{ApiAccess, ApiAuth, ApiBusy, ApiCacheBy, ApiCompression, ApiCompressionChoice, ApiDocs, ApiFilesSource, ApiInherit, ApiMethod, ApiParam, ApiRateBy, ApiRepeat, ApiReply, ApiRouteKind, ApiRule, ApiRuleKind, ApiStats, ParamPlace, ParamType};
pub use sessions::{ApiSession, ApiSessionStore, ApiTokens};
