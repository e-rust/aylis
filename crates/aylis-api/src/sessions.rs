//! As sessões: quem entrou uma vez continua entrando com um token de renovação, e sair (ou trocar a
//! senha) vale na hora.
//!
//! O token de acesso dura pouco e leva o código da sessão; o servidor só o aceita com a sessão
//! aberta. O de renovação muda a cada uso: se um já usado aparecer de novo, alguém o copiou, e a
//! sessão inteira cai. O que fica guardado não tem segredo nenhum: os tokens são assinados, e só o
//! número do último vale.

use std::collections::HashMap;
use std::sync::RwLock;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::{ApiContext, ApiError, ApiUser};

/// Duas abas do navegador (ou uma resposta que se perdeu) renovam com o mesmo token quase juntas:
/// por este tempo, o anterior ainda devolve o atual, em milissegundos.
const GRACE: u64 = 10_000;

/// Uma sessão aberta, como o [`ApiSessionStore`] a guarda.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ApiSession {
    pub id: String,
    /// Quem entrou, como estava ao entrar.
    pub user: ApiUser,
    /// O número do último token de renovação.
    pub counter: u64,
    /// As horas em milissegundos desde 1970.
    pub created_at: u64,
    pub renewed_at: u64,
    /// Sem renovar até aqui, acaba.
    pub expires_at: u64,
}

/// Onde as sessões ficam. O padrão é a memória: elas acabam quando o programa para, e cada cópia dele
/// tem as suas. Para durar, ligue ao seu banco com o [`set_session_store`](crate::set_session_store).
///
/// O servidor chama o [`get`](Self::get) a cada pedido com um token de sessão, numa das `workers`
/// threads.
pub trait ApiSessionStore: Send + Sync {
    fn create(&self, session: ApiSession) -> Result<(), ApiError>;

    fn get(&self, id: &str) -> Result<Option<ApiSession>, ApiError>;

    /// Passa o `counter` de `from` para `from + 1`, com as horas novas. `false`: ele já não era
    /// `from`. Precisa ser uma operação só (`UPDATE ... WHERE id = ? AND counter = ?`): dois pedidos
    /// juntos não podem renovar os dois.
    fn renew(&self, id: &str, from: u64, renewed_at: u64, expires_at: u64) -> Result<bool, ApiError>;

    /// Fecha uma sessão; não existir não é erro.
    fn remove(&self, id: &str) -> Result<(), ApiError>;

    /// Fecha todas as do usuário.
    fn remove_user(&self, user: &str) -> Result<(), ApiError>;
}

/// Os tokens de uma sessão, com os nomes do OAuth 2.0: é só devolver no JSON.
#[derive(Clone, PartialEq, Serialize)]
pub struct ApiTokens {
    /// Vai no `Authorization: Bearer` de cada pedido.
    pub access_token: String,
    /// Só para a rota que renova; troque pelo novo a cada uso.
    pub refresh_token: String,
    pub token_type: &'static str,
    /// Em quantos segundos o de acesso vence.
    pub expires_in: u64,
}

/// Sem os tokens: um `{:?}` num log não pode mostrá-los.
impl std::fmt::Debug for ApiTokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ApiTokens(*, {} s)", self.expires_in)
    }
}

/// Quem assina e confere os tokens (o servidor, com o segredo dele).
pub(crate) trait TokenMaker: Send + Sync {
    fn access(&self, user: &ApiUser, session: Option<&str>) -> String;
    fn refresh(&self, session: &str, counter: u64) -> String;
    /// A sessão e o número de um token de renovação assinado por este servidor.
    fn read_refresh(&self, token: &str) -> Option<(String, u64)>;
    /// Um código sorteado.
    fn new_id(&self) -> Result<String, ApiError>;
    /// A validade do token de acesso, em segundos.
    fn lifetime(&self) -> u64;
    /// A validade da sessão sem renovar, em milissegundos.
    fn session_lifetime(&self) -> u64;
}

impl ApiContext {
    fn maker(&self) -> Result<&dyn TokenMaker, ApiError> {
        self.tokens.as_deref().ok_or_else(|| ApiError::internal("o servidor não tem segredo para assinar os tokens (ligue o jwt no auth, com o secret_env)"))
    }

    /// O JWT do usuário, pronto para a resposta do login (validade: o `token_lifetime`). Não dá para
    /// cancelar antes de vencer: para isso, use o [`open_session`](Self::open_session).
    pub fn issue_token(&self, user: &ApiUser) -> Result<String, ApiError> {
        Ok(self.maker()?.access(user, None))
    }

    /// Abre uma sessão para quem acabou de entrar: o token de acesso e o de renovação.
    pub fn open_session(&self, user: &ApiUser) -> Result<ApiTokens, ApiError> {
        let maker = self.maker()?;
        let now = now();
        let session = ApiSession { id: maker.new_id()?, user: user.clone(), counter: 1, created_at: now, renewed_at: now, expires_at: now.saturating_add(maker.session_lifetime()) };
        let tokens = tokens(maker, user, &session.id, session.counter);
        self.sessions()?.create(session)?;
        Ok(tokens)
    }

    /// Troca um token de renovação por tokens novos (a rota é pública: o de acesso já venceu).
    ///
    /// O `check` recebe quem entrou e devolve como ele está agora, relido do banco: é onde uma
    /// permissão tirada deixa de valer. Se ele recusar (401 ou 403), a sessão é fechada.
    pub fn renew_session(&self, refresh_token: &str, check: impl FnOnce(ApiUser) -> Result<ApiUser, ApiError>) -> Result<ApiTokens, ApiError> {
        let (maker, store) = (self.maker()?, self.sessions()?);
        let (id, number) = maker.read_refresh(refresh_token).ok_or_else(ApiError::unauthorized)?;
        let open = || store.get(&id)?.filter(|s| s.expires_at > now()).ok_or_else(ApiError::unauthorized);
        let mut session = open()?;
        let user = match check(session.user.clone()) {
            Ok(u) => u,
            Err(e) => {
                if matches!(e.status, 401 | 403) {
                    self.end_session(&id)?;
                }
                return Err(e);
            }
        };
        if session.counter == number {
            let at = now();
            if store.renew(&id, number, at, at.saturating_add(maker.session_lifetime()))? {
                return Ok(tokens(maker, &user, &id, number + 1));
            }
            // Outro pedido renovou no meio: vale a regra de quem chega logo depois.
            session = open()?;
        }
        if number < session.counter {
            if number + 1 == session.counter && now().saturating_sub(session.renewed_at) <= GRACE {
                return Ok(tokens(maker, &user, &id, session.counter));
            }
            self.end_session(&id)?;
            aylis_core::stderr_line!("API: um token de renovação já usado voltou: a sessão de {:?} foi fechada", session.user.id);
        }
        Err(ApiError::unauthorized())
    }

    /// Sair: fecha a sessão deste pedido. Os tokens dela param de valer na hora, e as conexões
    /// abertas com eles (WebSocket, eventos) são encerradas.
    pub fn close_session(&self) -> Result<(), ApiError> {
        let id = self.session().ok_or_else(|| ApiError::bad_request("o pedido não é de uma sessão"))?;
        self.end_session(id)
    }

    /// Apaga a sessão e encerra as conexões abertas com ela.
    fn end_session(&self, id: &str) -> Result<(), ApiError> {
        self.sessions()?.remove(id)?;
        #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
        self.hub.session(id).close();
        Ok(())
    }

    /// Fecha todas as sessões de um usuário (trocou a senha, foi bloqueado) e as conexões abertas dele.
    pub fn close_user_sessions(&self, user: &str) -> Result<(), ApiError> {
        self.sessions()?.remove_user(user)?;
        #[cfg(all(feature = "server", not(target_arch = "wasm32")))]
        self.hub.user(user).close();
        Ok(())
    }

    /// O código da sessão deste pedido; `None` com outro tipo de credencial.
    pub fn session(&self) -> Option<&str> {
        self.session.as_deref()
    }

    fn sessions(&self) -> Result<&dyn ApiSessionStore, ApiError> {
        self.sessions.as_deref().ok_or_else(|| ApiError::internal("as sessões só existem no servidor ligado"))
    }
}

fn tokens(maker: &dyn TokenMaker, user: &ApiUser, session: &str, counter: u64) -> ApiTokens {
    ApiTokens { access_token: maker.access(user, Some(session)), refresh_token: maker.refresh(session, counter), token_type: "Bearer", expires_in: maker.lifetime() }
}

pub(crate) fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// As sessões na memória.
#[derive(Default)]
#[cfg_attr(not(all(feature = "server", not(target_arch = "wasm32"))), allow(dead_code))]
pub(crate) struct MemorySessions(RwLock<Memory>);

#[derive(Default)]
#[cfg_attr(not(all(feature = "server", not(target_arch = "wasm32"))), allow(dead_code))]
struct Memory {
    open: HashMap<String, ApiSession>,
    /// Com quantas limpar de novo as vencidas.
    clean_at: usize,
}

#[cfg_attr(not(all(feature = "server", not(target_arch = "wasm32"))), allow(dead_code))]
impl MemorySessions {
    fn change<T>(&self, f: impl FnOnce(&mut Memory) -> T) -> T {
        f(&mut self.0.write().unwrap_or_else(|e| e.into_inner()))
    }
}

impl ApiSessionStore for MemorySessions {
    fn create(&self, session: ApiSession) -> Result<(), ApiError> {
        self.change(|m| {
            if m.open.len() >= m.clean_at {
                let now = now();
                m.open.retain(|_, s| s.expires_at > now);
                // Só quando dobrar: a limpeza não percorre tudo a cada entrada.
                m.clean_at = (m.open.len() * 2).max(1024);
            }
            m.open.insert(session.id.clone(), session);
        });
        Ok(())
    }

    fn get(&self, id: &str) -> Result<Option<ApiSession>, ApiError> {
        Ok(self.0.read().unwrap_or_else(|e| e.into_inner()).open.get(id).cloned())
    }

    fn renew(&self, id: &str, from: u64, renewed_at: u64, expires_at: u64) -> Result<bool, ApiError> {
        Ok(self.change(|m| {
            let Some(s) = m.open.get_mut(id).filter(|s| s.counter == from) else { return false };
            (s.counter, s.renewed_at, s.expires_at) = (from + 1, renewed_at, expires_at);
            true
        }))
    }

    fn remove(&self, id: &str) -> Result<(), ApiError> {
        self.change(|m| m.open.remove(id));
        Ok(())
    }

    fn remove_user(&self, user: &str) -> Result<(), ApiError> {
        self.change(|m| m.open.retain(|_, s| s.user.id != user));
        Ok(())
    }
}
