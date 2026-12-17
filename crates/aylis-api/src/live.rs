//! As rotas que ficam abertas: o WebSocket e os eventos (SSE), os grupos e os avisos entre as cópias
//! do programa.
//!
//! Uma conexão parada não prende thread: só as funções do app ocupam uma, enquanto rodam. O que se
//! manda vai para a fila de cada conexão; a de quem não lê enche e é cortada, em vez de segurar os
//! outros ou encher a memória.

use std::collections::{BTreeSet, HashMap};
use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak, mpsc as threads};
use std::time::{Duration, Instant};

use aylis_core::messages::t;
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use futures_util::stream::Stream;
use futures_util::{SinkExt, StreamExt};
use http_body_util::StreamBody;
use hyper::body::{Bytes, Frame};
use hyper::header::HeaderMap;
use hyper::upgrade::OnUpgrade;
use hyper_util::rt::TokioIo;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::{Notify, OwnedSemaphorePermit, mpsc, watch};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, Role, WebSocketConfig};
use tokio_tungstenite::tungstenite::{Error as WsError, Message, Utf8Bytes};

use crate::cache::Cache;
use crate::limits::ApiSharedStore;
use crate::metrics::Counters;
use crate::{ApiContext, ApiError, ApiRequest};

/// O que as mensagens à espera de uma conexão podem somar (uma sozinha pode passar); acima disso, ela
/// não está lendo e é cortada.
const QUEUE_BYTES: usize = 4 * 1024 * 1024;
/// O que cada mensagem conta além do conteúdo: muitas pequenas também ocupam memória.
const MESSAGE_COST: usize = 256;
/// Quantas mensagens vão numa escrita só.
const TOGETHER: usize = 128;
/// O que uma conexão reserva para ler. O padrão (128 KB) pesa com milhares de conexões paradas.
const READ_BUFFER: usize = 4 * 1024;
/// Quanto esperar o outro lado ao encerrar.
const GOODBYE: Duration = Duration::from_secs(2);
/// Em quanto tempo o navegador volta a ligar numa rota de eventos que caiu, em milissegundos.
const RETRY: u32 = 3000;

// ---------------------------------------------------------------------------
// A mensagem

#[derive(Clone, Debug, PartialEq)]
enum Data {
    Text(String),
    Bytes(Vec<u8>),
}

/// Uma mensagem de uma rota que fica aberta, recebida ou a mandar.
#[derive(Clone, Debug, PartialEq)]
pub struct ApiMessage {
    data: Data,
    event: String,
    id: String,
}

impl ApiMessage {
    /// Um valor em JSON (qualquer `Serialize`, ou o `json!`).
    pub fn json<T: Serialize + ?Sized>(value: &T) -> Self {
        Self::text(serde_json::to_string(value).unwrap_or_else(|e| {
            aylis_core::stderr_line!("API: uma mensagem não virou JSON: {e}");
            "null".into()
        }))
    }

    pub fn text(text: impl Into<String>) -> Self {
        Self { data: Data::Text(text.into()), event: String::new(), id: String::new() }
    }

    /// Uma mensagem binária. Numa rota de eventos, que só leva texto, vai em base64.
    pub fn bytes(bytes: Vec<u8>) -> Self {
        Self { data: Data::Bytes(bytes), event: String::new(), id: String::new() }
    }

    /// O nome do acontecimento. Nos eventos, é o do `addEventListener`; no WebSocket, a mensagem vai
    /// como `{"event": "...", "data": ...}`.
    pub fn with_event(mut self, event: &str) -> Self {
        self.event = one_line(event);
        self
    }

    /// O número desta mensagem. Quem volta depois de uma queda manda o último no `Last-Event-ID`, e
    /// a rota de eventos pode mandar o que faltou.
    pub fn with_id(mut self, id: impl ToString) -> Self {
        self.id = one_line(&id.to_string());
        self
    }

    /// O texto que chegou; uma mensagem binária é um 400.
    pub fn as_text(&self) -> Result<&str, ApiError> {
        match &self.data {
            Data::Text(text) => Ok(text),
            Data::Bytes(_) => Err(ApiError::bad_request(t("A mensagem precisa ser um texto"))),
        }
    }

    /// O conteúdo como veio.
    pub fn as_bytes(&self) -> &[u8] {
        match &self.data {
            Data::Text(text) => text.as_bytes(),
            Data::Bytes(bytes) => bytes,
        }
    }

    pub fn is_binary(&self) -> bool {
        matches!(self.data, Data::Bytes(_))
    }

    /// O JSON que chegou, no tipo do app (`#[derive(Deserialize)]`). Um que não serve é um 400.
    pub fn read<T: DeserializeOwned>(&self) -> Result<T, ApiError> {
        serde_json::from_slice(self.as_bytes()).map_err(|e| ApiError { detail: e.to_string(), ..ApiError::bad_request(t("A mensagem não está no formato esperado")) })
    }

    fn for_socket(&self) -> Message {
        if self.event.is_empty() && self.id.is_empty() {
            return match &self.data {
                Data::Text(text) => Message::Text(Utf8Bytes::from(text.as_str())),
                Data::Bytes(bytes) => Message::Binary(Bytes::copy_from_slice(bytes)),
            };
        }
        let mut out = json!({ "data": match &self.data {
            Data::Text(text) => serde_json::from_str(text).unwrap_or_else(|_| Value::from(text.as_str())),
            Data::Bytes(bytes) => STANDARD.encode(bytes).into(),
        } });
        for (name, value) in [("event", &self.event), ("id", &self.id)] {
            if !value.is_empty() {
                out[name] = value.as_str().into();
            }
        }
        Message::Text(out.to_string().into())
    }

    fn for_events(&self) -> Bytes {
        let mut out = String::new();
        for (name, value) in [("event", &self.event), ("id", &self.id)] {
            if !value.is_empty() {
                out.push_str(&format!("{name}: {value}\n"));
            }
        }
        let encoded;
        let text = match &self.data {
            Data::Text(text) => text.as_str(),
            Data::Bytes(bytes) => {
                encoded = STANDARD.encode(bytes);
                &encoded
            }
        };
        // Cada linha no seu `data:`: uma quebra no texto não abre outro evento.
        for line in text.replace("\r\n", "\n").split(['\n', '\r']) {
            out.push_str(&format!("data: {line}\n"));
        }
        out.push('\n');
        out.into()
    }
}

/// Um nome que cabe numa linha do formato dos eventos.
fn one_line(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}

/// Uma mensagem a caminho de muitos, montada uma vez para cada tipo de rota.
struct Packed {
    message: ApiMessage,
    socket: OnceLock<Message>,
    events: OnceLock<Bytes>,
}

impl Packed {
    fn new(message: ApiMessage) -> Arc<Self> {
        Arc::new(Self { message, socket: OnceLock::new(), events: OnceLock::new() })
    }

    fn size(&self) -> usize {
        self.message.as_bytes().len()
    }
}

enum Out {
    Message(Arc<Packed>),
    Close,
}

// ---------------------------------------------------------------------------
// Uma conexão

/// Uma conexão aberta, de uma rota WebSocket ou de eventos. Pode ser guardada e usada de qualquer
/// thread; depois que a conexão acaba, mandar não faz nada.
#[derive(Clone)]
pub struct ApiSocket(Arc<Inner>);

struct Inner {
    id: String,
    user: Option<String>,
    session: Option<String>,
    /// Quando a credencial vence, em segundos desde 1970 (só a que não é de uma sessão).
    expires: Option<u64>,
    hub: Weak<Hub>,
    /// Sem limite de quantidade: quem limita é o `waiting`, em bytes.
    queue: mpsc::UnboundedSender<Out>,
    waiting: AtomicUsize,
    groups: Mutex<BTreeSet<String>>,
    closed: AtomicBool,
    /// Corta já, sem mandar o que está na fila.
    cut: Notify,
    /// O que foi mandado, no [`ApiSocket::for_test`].
    sent: Option<Mutex<Vec<ApiMessage>>>,
}

impl std::fmt::Debug for ApiSocket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ApiSocket").field("id", &self.0.id).field("open", &self.is_open()).finish()
    }
}

impl ApiSocket {
    fn new(hub: Weak<Hub>, user: Option<String>, session: Option<String>, expires: Option<u64>, test: bool) -> (Self, mpsc::UnboundedReceiver<Out>) {
        let (queue, waiting) = mpsc::unbounded_channel();
        let socket = Self(Arc::new(Inner {
            id: random_id(),
            user,
            session,
            expires,
            hub,
            queue,
            waiting: AtomicUsize::new(0),
            groups: Mutex::default(),
            closed: AtomicBool::new(false),
            cut: Notify::new(),
            sent: test.then(Mutex::default),
        }));
        (socket, waiting)
    }

    /// Uma conexão para testar as funções de uma rota sem servidor: o que elas mandam fica no
    /// [`sent`](Self::sent).
    pub fn for_test() -> Self {
        Self::new(Weak::new(), None, None, None, true).0
    }

    /// O que foi mandado a uma conexão do [`for_test`](Self::for_test).
    pub fn sent(&self) -> Vec<ApiMessage> {
        self.0.sent.as_ref().map(|s| locked(s).clone()).unwrap_or_default()
    }

    /// Um código só desta conexão.
    pub fn id(&self) -> &str {
        &self.0.id
    }

    /// Manda uma mensagem. Ela vai para a fila da conexão, e a função não espera. `false`: a conexão
    /// já acabou, ou tinha 4 MB à espera (ninguém lendo) e foi cortada.
    pub fn send(&self, message: ApiMessage) -> bool {
        if let Some(sent) = &self.0.sent {
            if self.is_open() {
                locked(sent).push(message);
            }
            return self.is_open();
        }
        self.push(&Packed::new(message))
    }

    fn push(&self, message: &Arc<Packed>) -> bool {
        if !self.is_open() {
            return false;
        }
        let size = message.size() + MESSAGE_COST;
        let before = self.0.waiting.fetch_add(size, Relaxed);
        if before > 0 && before + size > QUEUE_BYTES || self.0.queue.send(Out::Message(message.clone())).is_err() {
            self.0.closed.store(true, Relaxed);
            self.0.cut.notify_one();
            return false;
        }
        true
    }

    /// A mensagem saiu da fila.
    fn taken(&self, message: &Packed) {
        self.0.waiting.fetch_sub(message.size() + MESSAGE_COST, Relaxed);
    }

    /// Entra num grupo (uma sala, um pedido, uma empresa). Quem está nele recebe o que for mandado
    /// pelo [`ApiContext::sockets`]. O grupo existe enquanto houver alguém.
    ///
    /// Confira antes se quem chama pode ver o assunto: o nome do grupo não protege nada.
    pub fn join(&self, group: &str) {
        match self.0.hub.upgrade() {
            Some(hub) => hub.join(self, group),
            None => drop(locked(&self.0.groups).insert(group.to_string())),
        }
    }

    /// Sai de um grupo.
    pub fn leave(&self, group: &str) {
        let hub = self.0.hub.upgrade();
        // Sempre a trava do hub antes da dos grupos, como no `join`.
        let mut state = hub.as_ref().map(|h| h.state());
        locked(&self.0.groups).remove(group);
        if let Some(state) = &mut state {
            state.leave(&group_key(group), &self.0.id);
        }
    }

    /// Os grupos em que está (na função do fim da conexão, os em que estava).
    pub fn groups(&self) -> Vec<String> {
        locked(&self.0.groups).iter().cloned().collect()
    }

    /// Encerra a conexão, depois de mandar o que está na fila. Um navegador numa rota de eventos liga
    /// de novo sozinho: para ele parar, mande antes um evento que a página entenda.
    pub fn close(&self) {
        if !self.0.closed.swap(true, Relaxed) {
            let _ = self.0.queue.send(Out::Close);
        }
    }

    pub fn is_open(&self) -> bool {
        !self.0.closed.load(Relaxed)
    }
}

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn random_id() -> String {
    let mut bytes = [0u8; 16];
    // Sem sorte no sistema, o relógio e um número ainda separam uma da outra.
    if ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut bytes).is_err() {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        bytes[..8].copy_from_slice(&crate::sessions::now().to_be_bytes());
        bytes[8..].copy_from_slice(&NEXT.fetch_add(1, Relaxed).to_be_bytes());
    }
    URL_SAFE_NO_PAD.encode(bytes)
}

// ---------------------------------------------------------------------------
// Os grupos

/// Os do app, os de cada usuário e os de cada sessão, separados pelo começo: um nome de grupo que veio
/// de quem chama nunca alcança as mensagens de outro usuário.
fn group_key(group: &str) -> String {
    format!("g:{group}")
}

fn user_key(user: &str) -> String {
    format!("u:{user}")
}

const SESSION: &str = "s:";

fn session_key(session: &str) -> String {
    format!("{SESSION}{session}")
}

/// Quem está ligado nesta cópia do programa.
pub(crate) struct Hub {
    /// O código desta cópia nos avisos entre elas.
    id: String,
    state: Mutex<State>,
    /// Para as outras cópias, com o `multi_instance`.
    others: Mutex<Option<threads::SyncSender<Vec<u8>>>>,
    /// O número do último aviso às outras.
    number: AtomicU64,
    lost: AtomicUsize,
    /// As respostas guardadas das rotas: limpar também passa pelas outras cópias.
    pub cache: Arc<Cache>,
}

#[derive(Default)]
struct State {
    sockets: HashMap<String, ApiSocket>,
    groups: HashMap<String, HashMap<String, ApiSocket>>,
}

impl State {
    fn enter(&mut self, key: String, socket: &ApiSocket) {
        self.groups.entry(key).or_default().insert(socket.0.id.clone(), socket.clone());
    }

    fn leave(&mut self, key: &str, id: &str) {
        if let Some(group) = self.groups.get_mut(key) {
            group.remove(id);
            if group.is_empty() {
                self.groups.remove(key);
            }
        }
    }
}

impl Default for Hub {
    fn default() -> Self {
        Self { id: random_id(), state: Mutex::default(), others: Mutex::default(), number: AtomicU64::new(0), lost: AtomicUsize::new(0), cache: Arc::default() }
    }
}

/// Um aviso de uma cópia do programa às outras. Sem conteúdo, encerra as conexões; com `clear`, limpa
/// o cache.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Notice {
    /// De qual cópia, e o número dele nela.
    from: String,
    number: u64,
    key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    /// Em base64.
    #[serde(skip_serializing_if = "Option::is_none")]
    bytes: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    event: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    clear: String,
}

impl Hub {
    fn state(&self) -> MutexGuard<'_, State> {
        locked(&self.state)
    }

    pub fn group(self: &Arc<Self>, group: &str) -> ApiSockets {
        ApiSockets { hub: self.clone(), key: group_key(group) }
    }

    pub fn user(self: &Arc<Self>, user: &str) -> ApiSockets {
        ApiSockets { hub: self.clone(), key: user_key(user) }
    }

    pub fn session(self: &Arc<Self>, session: &str) -> ApiSockets {
        ApiSockets { hub: self.clone(), key: session_key(session) }
    }

    /// Põe uma conexão nova; `None`: o usuário já tem `limit` abertas.
    fn open(self: &Arc<Self>, ctx: &ApiContext, expires: Option<u64>, limit: u32) -> Option<(ApiSocket, mpsc::UnboundedReceiver<Out>)> {
        let user = ctx.user.as_ref().map(|u| u.id.clone());
        let (socket, waiting) = ApiSocket::new(Arc::downgrade(self), user, ctx.session.clone(), expires, false);
        let mut state = self.state();
        if let Some(user) = &socket.0.user {
            let key = user_key(user);
            if limit > 0 && state.groups.get(&key).is_some_and(|g| g.len() >= limit as usize) {
                return None;
            }
            state.enter(key, &socket);
        }
        if let Some(session) = &socket.0.session {
            state.enter(session_key(session), &socket);
        }
        state.sockets.insert(socket.0.id.clone(), socket.clone());
        Some((socket, waiting))
    }

    fn join(&self, socket: &ApiSocket, group: &str) {
        let mut state = self.state();
        // Com a trava: uma conexão que acabou de sair não volta para a lista.
        if state.sockets.contains_key(&socket.0.id) {
            locked(&socket.0.groups).insert(group.to_string());
            state.enter(group_key(group), socket);
        }
    }

    fn remove(&self, socket: &ApiSocket) {
        socket.0.closed.store(true, Relaxed);
        let mut state = self.state();
        let id = &socket.0.id;
        if state.sockets.remove(id).is_none() {
            return;
        }
        locked(&socket.0.groups).iter().for_each(|g| state.leave(&group_key(g), id));
        if let Some(user) = &socket.0.user {
            state.leave(&user_key(user), id);
        }
        if let Some(session) = &socket.0.session {
            state.leave(&session_key(session), id);
        }
    }

    /// Entrega aos desta cópia (`None`: encerra as conexões). Com a trava, todos recebem na mesma
    /// ordem; pôr numa fila não espera.
    fn deliver(&self, key: &str, message: Option<ApiMessage>) -> usize {
        let packed = message.map(Packed::new);
        let state = self.state();
        let Some(group) = state.groups.get(key) else { return 0 };
        match packed {
            Some(message) => group.values().filter(|s| s.push(&message)).count(),
            None => group.values().inspect(|s| s.close()).count(),
        }
    }

    fn tell_others(&self, key: &str, message: Option<&ApiMessage>) {
        // Sem outras cópias, nem monta o aviso.
        if locked(&self.others).is_none() {
            return;
        }
        let mut notice = Notice { key: key.to_string(), ..Default::default() };
        if let Some(m) = message {
            match &m.data {
                Data::Text(text) => notice.text = Some(text.clone()),
                Data::Bytes(bytes) => notice.bytes = Some(STANDARD.encode(bytes)),
            }
            (notice.event, notice.id) = (m.event.clone(), m.id.clone());
        }
        self.tell(notice);
    }

    /// Limpa o que as rotas guardaram com este nome, aqui e nas outras cópias.
    pub fn clear_cache(&self, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        self.cache.clear(name);
        self.tell(Notice { clear: name.to_string(), ..Default::default() });
    }

    fn tell(&self, notice: Notice) {
        // Com a trava: o número e a ordem na fila são os mesmos.
        let others = locked(&self.others);
        let Some(queue) = others.as_ref() else { return };
        let notice = Notice { from: self.id.clone(), number: self.number.fetch_add(1, Relaxed) + 1, ..notice };
        if queue.try_send(serde_json::to_vec(&notice).unwrap_or_default()).is_err() && self.lost.fetch_add(1, Relaxed) == 0 {
            aylis_core::stderr_line!("API: os avisos às outras cópias do programa passaram do que o banco acompanha, e alguns se perderam");
        }
    }

    /// Entrega o que veio de outra cópia. `last` tem o último número de cada uma: um aviso gravado
    /// duas vezes não chega duas vezes.
    fn receive(&self, data: &[u8], last: &mut HashMap<String, u64>) {
        let Ok(notice) = serde_json::from_slice::<Notice>(data) else { return };
        if notice.from == self.id || last.get(&notice.from).is_some_and(|n| *n >= notice.number) {
            return;
        }
        last.insert(notice.from, notice.number);
        if !notice.clear.is_empty() {
            self.cache.clear(&notice.clear);
            return;
        }
        let data = match (notice.text, notice.bytes.and_then(|b| STANDARD.decode(b).ok())) {
            (Some(text), _) => Some(Data::Text(text)),
            (None, bytes) => bytes.map(Data::Bytes),
        };
        self.deliver(&notice.key, data.map(|data| ApiMessage { data, event: notice.event, id: notice.id }));
    }

    /// Encerra as conexões cuja credencial venceu e devolve as sessões das outras.
    pub fn expire(&self, now: u64) -> Vec<String> {
        let state = self.state();
        state.sockets.values().filter(|s| s.0.expires.is_some_and(|at| at <= now)).for_each(ApiSocket::close);
        state.groups.keys().filter_map(|k| k.strip_prefix(SESSION)).map(str::to_string).collect()
    }

    fn is_empty(&self) -> bool {
        self.state().sockets.is_empty()
    }
}

/// As conexões de um grupo ou de um usuário (o [`ApiContext::sockets`]).
#[derive(Clone)]
pub struct ApiSockets {
    hub: Arc<Hub>,
    key: String,
}

impl ApiSockets {
    /// Manda a todos. Devolve quantos desta cópia do programa vão receber; com o `multi_instance`, os
    /// das outras recebem em seguida.
    pub fn send(&self, message: ApiMessage) -> usize {
        self.hub.tell_others(&self.key, Some(&message));
        self.hub.deliver(&self.key, Some(message))
    }

    /// Encerra as conexões, aqui e nas outras cópias.
    pub fn close(&self) {
        self.hub.tell_others(&self.key, None);
        self.hub.deliver(&self.key, None);
    }

    /// Quantos estão ligados, só nesta cópia do programa.
    pub fn count(&self) -> usize {
        self.hub.state().groups.get(&self.key).map_or(0, HashMap::len)
    }
}

// ---------------------------------------------------------------------------
// As funções de uma rota

type OpenFn = dyn Fn(&ApiRequest, &ApiSocket, &ApiContext) -> Result<(), ApiError> + Send + Sync;
type MessageFn = dyn Fn(&ApiRequest, ApiMessage, &ApiSocket, &ApiContext) -> Result<(), ApiError> + Send + Sync;

/// O código do app de uma rota que fica aberta.
#[derive(Clone)]
pub(crate) struct Live {
    pub open: Arc<OpenFn>,
    /// Só no WebSocket.
    message: Option<Arc<MessageFn>>,
    close: Option<Arc<OpenFn>>,
}

impl Live {
    pub fn socket(
        open: impl Fn(&ApiRequest, &ApiSocket, &ApiContext) -> Result<(), ApiError> + Send + Sync + 'static,
        message: impl Fn(&ApiRequest, ApiMessage, &ApiSocket, &ApiContext) -> Result<(), ApiError> + Send + Sync + 'static,
        close: impl Fn(&ApiRequest, &ApiSocket, &ApiContext) -> Result<(), ApiError> + Send + Sync + 'static,
    ) -> Self {
        Self { open: Arc::new(open), message: Some(Arc::new(message)), close: Some(Arc::new(close)) }
    }

    pub fn events(open: impl Fn(&ApiRequest, &ApiSocket, &ApiContext) -> Result<(), ApiError> + Send + Sync + 'static) -> Self {
        Self { open: Arc::new(open), message: None, close: None }
    }

    pub fn is_socket(&self) -> bool {
        self.message.is_some()
    }
}

/// Uma conexão aberta e o que ela ocupa; soltar a tira dos grupos e devolve a vaga.
pub(crate) struct Opened {
    pub socket: ApiSocket,
    waiting: mpsc::UnboundedReceiver<Out>,
    hub: Arc<Hub>,
    counters: Option<Arc<Counters>>,
    _permit: OwnedSemaphorePermit,
}

impl Opened {
    pub fn new(ctx: &ApiContext, expires: Option<u64>, limit: u32, permit: OwnedSemaphorePermit, counters: Option<Arc<Counters>>) -> Result<Self, ApiError> {
        let (socket, waiting) = ctx.hub.open(ctx, expires, limit).ok_or_else(|| ApiError::new(429, t("Conexões abertas demais deste usuário")))?;
        if let Some(c) = &counters {
            c.connections.fetch_add(1, Relaxed);
        }
        Ok(Self { socket, waiting, hub: ctx.hub.clone(), counters, _permit: permit })
    }

    fn sent(&self, bytes: usize) {
        if let Some(c) = &self.counters {
            c.messages_out.fetch_add(1, Relaxed);
            c.bytes_out.fetch_add(bytes as u64, Relaxed);
        }
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        self.hub.remove(&self.socket);
        if let Some(c) = &self.counters {
            c.connections.fetch_sub(1, Relaxed);
        }
    }
}

/// Espera o servidor parar.
async fn stopped(stopping: &mut watch::Receiver<bool>) {
    let _ = stopping.wait_for(|s| *s).await;
}

// ---------------------------------------------------------------------------
// Os eventos (SSE)

/// O corpo de uma resposta de eventos: o que for mandado à conexão, até ela acabar.
pub(crate) type EventBody = StreamBody<Pin<Box<dyn Stream<Item = io::Result<Frame<Bytes>>> + Send>>>;

pub(crate) fn events(opened: Opened, ping: Duration, stopping: watch::Receiver<bool>) -> EventBody {
    let tick = tokio::time::interval_at(tokio::time::Instant::now() + ping, ping);
    // A primeira linha sai na hora: quem chama sabe que ligou.
    let first = futures_util::stream::iter([Ok(Frame::data(Bytes::from(format!("retry: {RETRY}\n\n"))))]);
    let rest = futures_util::stream::unfold((opened, tick, stopping), |(mut opened, mut tick, mut stopping)| async move {
        let socket = opened.socket.clone();
        let data = tokio::select! {
            biased;
            () = socket.0.cut.notified() => return None,
            () = stopped(&mut stopping) => return None,
            out = opened.waiting.recv() => match out {
                Some(Out::Message(m)) => {
                    socket.taken(&m);
                    let data = m.events.get_or_init(|| m.message.for_events()).clone();
                    opened.sent(data.len());
                    data
                }
                Some(Out::Close) | None => return None,
            },
            // Um comentário: ninguém o vê, e mandá-lo descobre quem já se foi.
            _ = tick.tick() => Bytes::from_static(b":\n\n"),
        };
        Some((Ok(Frame::data(data)), (opened, tick, stopping)))
    });
    StreamBody::new(Box::pin(first.chain(rest)))
}

// ---------------------------------------------------------------------------
// O WebSocket

/// O protocolo com que uma página manda a credencial, já que ela não escolhe os cabeçalhos:
/// `new WebSocket(endereço, ["bearer", token])` ou `["api-key", encodeURIComponent(chave)]`.
const BEARER: &str = "bearer";
const API_KEY: &str = "api-key";

fn protocols(headers: &HeaderMap) -> Vec<&str> {
    headers.get_all("sec-websocket-protocol").iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(',')).map(str::trim).filter(|p| !p.is_empty()).collect()
}

/// A credencial que veio no protocolo: o cabeçalho que ela seria e o valor.
pub(crate) fn credential_in_protocol(headers: &HeaderMap, key_header: &str) -> Option<(String, String)> {
    match protocols(headers)[..] {
        [BEARER, token, ..] => Some(("authorization".into(), format!("Bearer {token}"))),
        // O protocolo não aceita qualquer letra: a chave vem como o `encodeURIComponent` a deixa.
        [API_KEY, key, ..] => Some((key_header.to_ascii_lowercase(), crate::server::decode(key, false)?)),
        _ => None,
    }
}

/// Confere o pedido de abertura: os cabeçalhos da resposta que aceita a conexão.
pub(crate) fn accept(headers: &HeaderMap, cors: &[String]) -> Result<Vec<(String, String)>, ApiError> {
    let text = |name: &str| headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or_default();
    let has = |name: &str, word: &str| headers.get_all(name).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(',')).any(|v| v.trim().eq_ignore_ascii_case(word));
    let key = text("sec-websocket-key").trim();
    if !has("upgrade", "websocket") || !has("connection", "upgrade") || text("sec-websocket-version").trim() != "13" || STANDARD.decode(key).map_or(0, |k| k.len()) != 16 {
        return Err(ApiError::new(426, t("Esta rota é um WebSocket: ligue com ws:// ou wss://")));
    }
    // O navegador deixa qualquer página abrir um WebSocket em qualquer lugar, com os cookies junto: só
    // a do mesmo endereço e as do `cors_origins` passam. Quem não é navegador não manda a origem.
    if let Some(origin) = headers.get("origin") {
        let origin = origin.to_str().unwrap_or_default().trim_end_matches('/');
        let same = origin.split_once("://").is_some_and(|(_, host)| !host.is_empty() && host.eq_ignore_ascii_case(text("host")));
        if !same && !cors.iter().any(|c| c == "*" || c.eq_ignore_ascii_case(origin)) {
            return Err(ApiError { detail: format!("WebSocket de outro site: {origin:?} (o cors_origins diz quais podem)"), ..ApiError::forbidden() });
        }
    }
    let mark = ring::digest::digest(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY, format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes());
    let mut out = vec![("connection".to_string(), "Upgrade".to_string()), ("upgrade".into(), "websocket".into()), ("sec-websocket-accept".into(), STANDARD.encode(mark.as_ref()))];
    // O navegador desiste se o servidor não escolher um dos que ele ofereceu. O token nunca volta.
    if let Some(p) = protocols(headers).first().filter(|p| [BEARER, API_KEY].contains(*p)) {
        out.push(("sec-websocket-protocol".into(), p.to_string()));
    }
    Ok(out)
}

type Job = Box<dyn FnOnce() -> Result<(), ApiError> + Send>;
type Working = Pin<Box<dyn Future<Output = Result<(), ApiError>> + Send>>;
/// Roda uma função do app numa thread do servidor.
pub(crate) type Runner = Arc<dyn Fn(Job) -> Working + Send + Sync>;

/// O que as funções do app recebem em toda chamada.
struct App {
    live: Live,
    request: ApiRequest,
    socket: ApiSocket,
    ctx: ApiContext,
}

/// O que uma conexão WebSocket usa até acabar.
pub(crate) struct Conversation {
    opened: Opened,
    app: Arc<App>,
    /// A maior mensagem aceita.
    limit: usize,
    ping: Duration,
    stopping: watch::Receiver<bool>,
    runner: Runner,
}

/// Por que a conexão acabou.
enum End {
    /// O outro lado saiu, ou a rede caiu.
    Gone,
    Say(CloseCode, &'static str),
}

impl Conversation {
    #[allow(clippy::too_many_arguments)]
    pub fn new(opened: Opened, live: Live, request: ApiRequest, ctx: ApiContext, limit: usize, ping: Duration, stopping: watch::Receiver<bool>, runner: Runner) -> Self {
        let app = Arc::new(App { live, request, socket: opened.socket.clone(), ctx });
        Self { opened, app, limit, ping, stopping, runner }
    }

    /// Cuida da conexão até o fim e avisa o app (o `_close`).
    pub async fn run(mut self, upgrade: OnUpgrade) {
        if let Ok(Ok(upgraded)) = tokio::time::timeout(Duration::from_secs(30), upgrade).await {
            let mut config = WebSocketConfig::default();
            config.read_buffer_size = READ_BUFFER;
            config.write_buffer_size = READ_BUFFER;
            config.max_message_size = Some(self.limit);
            config.max_frame_size = Some(self.limit);
            let mut ws = WebSocketStream::from_raw_socket(TokioIo::new(upgraded), Role::Server, Some(config)).await;
            if let End::Say(code, reason) = self.talk(&mut ws).await {
                let _ = tokio::time::timeout(GOODBYE, async {
                    let _ = ws.close(Some(CloseFrame { code, reason: Utf8Bytes::from_static(reason) })).await;
                    // Espera a resposta: fechar com algo por ler cortaria o que ainda vai no caminho.
                    while let Some(Ok(_)) = ws.next().await {}
                })
                .await;
            }
        }
        // Fora dos grupos antes do aviso: "fulano saiu" não vai para quem saiu.
        self.opened.hub.remove(&self.opened.socket);
        let app = self.app.clone();
        let result = (self.runner)(Box::new(move || app.live.close.as_ref().map_or(Ok(()), |f| f(&app.request, &app.socket, &app.ctx)))).await;
        if let Err(e) = result {
            aylis_core::stderr_line!("API: {}: no fim da conexão: {e}", self.app.ctx.path());
        }
    }

    async fn talk<S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin>(&mut self, ws: &mut WebSocketStream<S>) -> End {
        let socket = self.opened.socket.clone();
        let mut tick = tokio::time::interval_at(tokio::time::Instant::now() + self.ping, self.ping);
        let mut heard = Instant::now();
        // A mensagem sendo atendida. Uma por vez, na ordem: enquanto isso, não se lê a seguinte.
        let mut working: Option<Working> = None;
        let end = loop {
            let mut send: Vec<Message> = Vec::new();
            let mut last = false;
            tokio::select! {
                () = socket.0.cut.notified() => break End::Say(CloseCode::Again, "slow reader"),
                () = stopped(&mut self.stopping) => break End::Say(CloseCode::Away, "server stopping"),
                out = self.opened.waiting.recv() => {
                    // O que já está na fila vai junto, numa escrita só.
                    let mut next = out;
                    loop {
                        match next {
                            Some(Out::Message(m)) => {
                                socket.taken(&m);
                                self.opened.sent(m.size());
                                send.push(m.socket.get_or_init(|| m.message.for_socket()).clone());
                            }
                            Some(Out::Close) | None => last = true,
                        }
                        if last || send.len() >= TOGETHER {
                            break;
                        }
                        match self.opened.waiting.try_recv() {
                            Ok(more) => next = Some(more),
                            Err(_) => break,
                        }
                    }
                }
                got = ws.next(), if working.is_none() => {
                    heard = Instant::now();
                    let message = match got {
                        Some(Ok(Message::Text(text))) => ApiMessage::text(text.as_str()),
                        Some(Ok(Message::Binary(bytes))) => ApiMessage::bytes(bytes.to_vec()),
                        // A biblioteca já pôs a resposta de um `ping` na escrita: falta mandar.
                        Some(Ok(Message::Ping(_))) => {
                            if !matches!(tokio::time::timeout(self.ping, ws.flush()).await, Ok(Ok(()))) {
                                break End::Gone;
                            }
                            continue;
                        }
                        Some(Ok(Message::Pong(_) | Message::Frame(_))) => continue,
                        Some(Ok(Message::Close(_))) => break End::Say(CloseCode::Normal, ""),
                        Some(Err(WsError::Capacity(_))) => break End::Say(CloseCode::Size, "message too big"),
                        Some(Err(WsError::Utf8)) => break End::Say(CloseCode::Invalid, "invalid utf-8"),
                        Some(Err(WsError::Protocol(_))) => break End::Say(CloseCode::Protocol, "protocol error"),
                        Some(Err(_)) | None => break End::Gone,
                    };
                    if let Some(c) = &self.opened.counters {
                        c.messages_in.fetch_add(1, Relaxed);
                        c.bytes_in.fetch_add(message.as_bytes().len() as u64, Relaxed);
                    }
                    let app = self.app.clone();
                    working = Some((self.runner)(Box::new(move || app.live.message.as_ref().map_or(Ok(()), |f| f(&app.request, message, &app.socket, &app.ctx)))));
                }
                done = async { working.as_mut().expect("conferido no if").await }, if working.is_some() => {
                    working = None;
                    heard = Instant::now();
                    if let Err(e) = done {
                        if !e.detail.is_empty() {
                            aylis_core::stderr_line!("API: {}: {}", self.app.ctx.path(), e.detail);
                        }
                        // A recusa volta como mensagem, e a conexão continua.
                        send.push(Message::Text(String::from_utf8_lossy(&e.response().body).into_owned().into()));
                    }
                }
                _ = tick.tick() => {
                    if working.is_none() && heard.elapsed() > self.ping * 5 / 2 {
                        break End::Gone;
                    }
                    send.push(Message::Ping(Bytes::new()));
                }
            }
            if !send.is_empty() {
                let writing = async {
                    for m in send {
                        ws.feed(m).await?;
                    }
                    ws.flush().await
                };
                // Quem não lê não segura o fim: o corte e a parada valem no meio da escrita.
                let written = tokio::select! {
                    w = writing => w,
                    () = socket.0.cut.notified() => break End::Gone,
                    () = stopped(&mut self.stopping) => break End::Gone,
                };
                if written.is_err() {
                    break End::Gone;
                }
            }
            if last {
                break End::Say(CloseCode::Normal, "");
            }
        };
        // A função em andamento termina antes do aviso do fim.
        if let Some(working) = working {
            let _ = working.await;
        }
        end
    }
}

// ---------------------------------------------------------------------------
// Entre as cópias do programa

/// Os avisos à espera do banco.
const NOTICES: usize = 10_000;
/// Quantos gravar de uma vez.
const BATCH: usize = 200;
/// De quanto em quanto tempo ler os das outras cópias: com alguém ligado e sem ninguém.
const READ_EVERY: Duration = Duration::from_millis(200);
const READ_IDLE: Duration = Duration::from_secs(2);

/// As duas threads que levam e trazem os avisos; soltar manda o que falta e termina.
pub(crate) struct Bus {
    hub: Arc<Hub>,
    stop: Arc<AtomicBool>,
    reader: std::thread::JoinHandle<()>,
    written: threads::Receiver<()>,
}

impl Bus {
    pub fn start(store: Arc<dyn ApiSharedStore>, hub: Arc<Hub>) -> io::Result<Bus> {
        let (queue, notices) = threads::sync_channel::<Vec<u8>>(NOTICES);
        let (done, written) = threads::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let writer = store.clone();
        std::thread::Builder::new().name("aylis-api-notices".into()).spawn(move || {
            let mut told = false;
            while let Ok(first) = notices.recv() {
                let batch: Vec<Vec<u8>> = std::iter::once(first).chain(notices.try_iter().take(BATCH - 1)).collect();
                tell_once(&mut told, writer.publish(&batch));
            }
            let _ = done.send(());
        })?;
        let (reading, for_hub) = (stop.clone(), hub.clone());
        let reader = std::thread::Builder::new().name("aylis-api-others".into()).spawn(move || {
            let (mut told, mut last) = (false, HashMap::new());
            while !reading.load(Relaxed) {
                let list = store.received();
                if let Ok(list) = &list {
                    list.iter().for_each(|data| for_hub.receive(data, &mut last));
                }
                tell_once(&mut told, list.map(|_| ()));
                std::thread::park_timeout(if for_hub.is_empty() && for_hub.cache.is_empty() { READ_IDLE } else { READ_EVERY });
            }
        })?;
        *locked(&hub.others) = Some(queue);
        hub.cache.set_reader(Some(reader.thread().clone()));
        Ok(Bus { hub, stop, reader, written })
    }

    /// Alguém ligou: começa a ler na frequência de quem tem conexões.
    pub fn wake(&self) {
        self.reader.thread().unpark();
    }
}

fn tell_once(told: &mut bool, result: Result<(), ApiError>) {
    match result {
        Ok(()) => *told = false,
        Err(e) if !*told => {
            *told = true;
            aylis_core::stderr_line!("API: os avisos entre as cópias do programa falharam (só chegam a quem está nesta): {e}");
        }
        Err(_) => {}
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        *locked(&self.hub.others) = None;
        self.hub.cache.set_reader(None);
        self.stop.store(true, Relaxed);
        self.wake();
        // Com o banco fora do ar, o programa não fica preso.
        let _ = self.written.recv_timeout(Duration::from_secs(5));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_in_each_kind_of_route() {
        let m = ApiMessage::json(&json!({ "a": 1 }));
        assert_eq!(m.for_socket(), Message::Text("{\"a\":1}".into()));
        assert_eq!(&m.for_events()[..], b"data: {\"a\":1}\n\n");
        // Um nome com quebra de linha não abre outro evento.
        let m = ApiMessage::text("um\r\ndois\rtres\n").with_event("x\ndata: y").with_id(7);
        assert_eq!(&m.for_events()[..], b"event: xdata: y\nid: 7\ndata: um\ndata: dois\ndata: tres\ndata: \n\n");
        let m = ApiMessage::json(&[1, 2]).with_event("lista");
        let Message::Text(text) = m.for_socket() else { panic!() };
        assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), json!({ "event": "lista", "data": [1, 2] }));
        assert_eq!((m.read::<Vec<i32>>().unwrap(), m.read::<String>().unwrap_err().status), (vec![1, 2], 400));
        assert!(ApiMessage::bytes(vec![255]).as_text().is_err());
    }

    #[test]
    fn groups_users_and_who_does_not_read() {
        let hub = Arc::new(Hub::default());
        let ctx = |user: &str| ApiContext::for_test(Some(crate::ApiUser::new(user, &[])));
        let (ana, mut ana_out) = hub.open(&ctx("ana"), Some(100), 1).unwrap();
        assert!(hub.open(&ctx("ana"), None, 1).is_none(), "o limite por usuário");
        let (bia, mut bia_out) = hub.open(&ctx("bia"), None, 1).unwrap();
        ana.join("sala");
        bia.join("sala");
        bia.join("u:ana");
        assert_eq!((hub.group("sala").count(), hub.group("sala").send(ApiMessage::text("oi")), hub.group("outra").send(ApiMessage::text("x"))), (2, 2, 0));
        assert_eq!(hub.user("ana").send(ApiMessage::text("só ela")), 1, "um grupo com o nome de um usuário não recebe o dele");
        assert!(matches!((ana_out.try_recv(), ana_out.try_recv(), ana_out.try_recv()), (Ok(Out::Message(_)), Ok(Out::Message(_)), Err(_))));
        assert!(matches!((bia_out.try_recv(), bia_out.try_recv()), (Ok(Out::Message(_)), Err(_))));
        bia.leave("sala");
        assert_eq!((bia.groups(), hub.group("sala").count()), (vec!["u:ana".to_string()], 1));

        // A credencial que venceu encerra a conexão.
        assert!(hub.expire(99).is_empty() && ana.is_open());
        hub.expire(100);
        assert!(!ana.is_open() && !ana.send(ApiMessage::text("x")) && bia.is_open());
        assert!(matches!(ana_out.try_recv(), Ok(Out::Close)));
        hub.remove(&ana);
        ana.join("sala");
        assert_eq!((hub.group("sala").count(), hub.user("ana").count()), (0, 0), "quem saiu não volta");

        // Uma fila que não anda é cortada, com muitas pequenas ou poucas grandes.
        let sent = (0..QUEUE_BYTES).take_while(|_| bia.send(ApiMessage::text("x"))).count();
        assert!(sent > 10_000 && !bia.is_open(), "{sent}");
        let (caio, _out) = hub.open(&ctx("caio"), None, 1).unwrap();
        let big = || ApiMessage::bytes(vec![0; QUEUE_BYTES + 1]);
        assert!(caio.send(big()), "uma sozinha pode passar do limite");
        assert!(!caio.send(big()));
    }

    #[test]
    fn a_notice_from_another_copy_arrives_once() {
        let (a, b) = (Arc::new(Hub::default()), Arc::new(Hub::default()));
        let (queue, notices) = threads::sync_channel(10);
        *locked(&a.others) = Some(queue);
        let (socket, mut out) = b.open(&ApiContext::for_test(None), None, 0).unwrap();
        socket.join("sala");
        let sent = ApiMessage::bytes(vec![1, 2]).with_event("e").with_id("i");
        a.group("sala").send(sent.clone());
        let data = notices.try_recv().unwrap();
        let mut last = HashMap::new();
        b.receive(&data, &mut last);
        b.receive(&data, &mut last);
        let Ok(Out::Message(m)) = out.try_recv() else { panic!() };
        assert_eq!(m.message, sent);
        assert!(out.try_recv().is_err(), "a repetida");
        a.group("sala").close();
        b.receive(&notices.try_recv().unwrap(), &mut last);
        assert!(!socket.is_open());
    }
}
