//! Quanto uma rota aceita: pedidos ao mesmo tempo, um por vez para o mesmo valor, por minuto e o
//! pedido que chega repetido.
//!
//! Dentro de um programa, tudo fica na memória. Com mais de uma cópia dele (o
//! [`multi_instance`](crate::ApiServer::multi_instance)), a memória decide primeiro e o
//! [`ApiSharedStore`] decide entre as cópias. O que se pega ali tem prazo, renovado enquanto o
//! handler roda: uma cópia que caiu não prende nada para sempre.

use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aylis_core::messages::t;
use tokio::runtime::Handle;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::{ApiError, ApiResponse};

/// O prazo do que se pega no lugar comum, renovado a cada terço.
const LEASE: Duration = Duration::from_secs(30);
/// O maior corpo de resposta guardado para um pedido repetido; passando disso, o repetido é
/// recusado, em vez de receber a mesma resposta.
pub(crate) const SAVED_BODY: usize = 256 * 1024;
/// O que as respostas guardadas podem somar na memória.
const SAVED_TOTAL: usize = 64 * 1024 * 1024;
/// As contagens e os pedidos guardados; passando disso, os vencidos saem.
const ENTRIES: usize = 10_000;

/// O lugar em que as cópias do programa se entendem. O Aylis traz o do banco de dados; um app pode
/// dar o seu (um Redis) com o [`set_shared_store`](crate::set_shared_store).
///
/// As chaves são códigos de tamanho fixo. As horas devem ser as do lugar, e não as de cada máquina.
pub trait ApiSharedStore: Send + Sync {
    /// Pega uma das `limit` vagas da chave por `lease`. `false`: estão todas ocupadas. Uma vaga
    /// vencida conta como livre.
    fn acquire(&self, key: &str, holder: &str, limit: u32, lease: Duration) -> Result<bool, ApiError>;

    /// Estende o prazo das vagas de `holder`.
    fn renew(&self, holder: &str, lease: Duration) -> Result<(), ApiError>;

    /// Solta as vagas de `holder`.
    fn release(&self, holder: &str) -> Result<(), ApiError>;

    /// Conta mais um na chave: o total na janela e quanto falta para ela acabar.
    fn count(&self, key: &str, window: Duration) -> Result<(u32, Duration), ApiError>;

    /// O mesmo, contando `times` de uma vez.
    fn count_many(&self, key: &str, times: u32, window: Duration) -> Result<(u32, Duration), ApiError> {
        let mut last = (0, window);
        for _ in 0..times.max(1) {
            last = self.count(key, window)?;
        }
        Ok(last)
    }

    /// Começa um pedido que não pode repetir: o primeiro leva o [`ApiRepeated::New`]; os outros, o
    /// que houve com ele. Precisa ser uma operação só.
    fn begin(&self, key: &str, holder: &str, mark: &str, lease: Duration) -> Result<ApiRepeated, ApiError>;

    /// O pedido acabou. Com a resposta, os repetidos a recebem por `window`; sem ela (falhou), ele
    /// pode ser refeito.
    fn finish(&self, key: &str, holder: &str, saved: Option<&ApiSaved>, window: Duration) -> Result<(), ApiError>;

    /// Leva mensagens às outras cópias, na ordem: é o que faz o aviso de uma chegar a quem está ligado
    /// noutra. Sem isto, ele só chega a quem está na mesma cópia.
    fn publish(&self, _messages: &[Vec<u8>]) -> Result<(), ApiError> {
        Err(ApiError::internal("o set_shared_store do app não leva as mensagens (o publish e o received)"))
    }

    /// O que foi publicado, por qualquer cópia (esta também), desde a última chamada. A primeira só
    /// marca de onde começar.
    fn received(&self) -> Result<Vec<Vec<u8>>, ApiError> {
        Err(ApiError::internal("o set_shared_store do app não leva as mensagens (o publish e o received)"))
    }
}

/// O que se sabe de um pedido que chegou com uma chave.
#[derive(Clone, Debug, PartialEq)]
pub enum ApiRepeated {
    New,
    /// O primeiro ainda está rodando; a marca é a do conteúdo dele.
    Running { mark: String },
    Done(ApiSaved),
}

/// A resposta guardada para os pedidos repetidos.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ApiSaved {
    /// A marca do conteúdo do pedido: a mesma chave com outro conteúdo é um engano.
    pub mark: String,
    pub status: u16,
    pub headers: Vec<(String, String)>,
    /// `None`: grande demais para guardar (ou um arquivo).
    pub body: Option<Vec<u8>>,
}

// ---------------------------------------------------------------------------
// As vagas

/// As vagas de cada chave, neste programa. Quem espera é atendido por ordem de chegada.
#[derive(Default)]
pub(crate) struct Gates(Mutex<HashMap<String, Arc<Semaphore>>>);

/// Uma vaga pega (ou a espera por ela); soltar devolve.
pub(crate) struct Pass {
    gates: Arc<Gates>,
    key: String,
    place: Option<Arc<Semaphore>>,
    permit: Option<OwnedSemaphorePermit>,
}

impl Gates {
    fn pass(self: &Arc<Self>, key: &str, limit: u32) -> Pass {
        let key = format!("{limit}:{key}");
        let mut map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let place = map.entry(key.clone()).or_insert_with(|| Arc::new(Semaphore::new(limit as usize))).clone();
        Pass { gates: self.clone(), key, place: Some(place), permit: None }
    }

    fn try_enter(self: &Arc<Self>, key: &str, limit: u32) -> Option<Pass> {
        let mut pass = self.pass(key, limit);
        pass.permit = pass.place.clone()?.try_acquire_owned().ok();
        pass.permit.is_some().then_some(pass)
    }

    async fn enter(self: &Arc<Self>, key: &str, limit: u32) -> Option<Pass> {
        let mut pass = self.pass(key, limit);
        pass.permit = pass.place.clone()?.acquire_owned().await.ok();
        Some(pass)
    }
}

impl Drop for Pass {
    fn drop(&mut self) {
        self.permit = None;
        self.place = None;
        // A chave sai com o último que a usava: são tantas quantos os valores que chegam.
        let mut map = self.gates.0.lock().unwrap_or_else(|e| e.into_inner());
        if map.get(&self.key).is_some_and(|p| Arc::strong_count(p) == 1) {
            map.remove(&self.key);
        }
    }
}

// ---------------------------------------------------------------------------
// As contagens

/// Quantos pedidos em cada janela, por chave.
pub(crate) struct Windows<K>(Mutex<HashMap<K, (Instant, u32)>>);

impl<K> Default for Windows<K> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<K: Hash + Eq> Windows<K> {
    /// Conta mais um: o total e quanto falta para a janela acabar.
    pub fn count(&self, key: K, window: Duration) -> (u32, Duration) {
        let mut map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        if map.len() >= ENTRIES && !map.contains_key(&key) {
            map.retain(|_, (since, _)| now.duration_since(*since) < window);
            // Cheio de chaves novas: recomeça a contar, em vez de crescer sem fim.
            if map.len() >= ENTRIES {
                map.clear();
            }
        }
        let entry = map.entry(key).or_insert((now, 0));
        if now.duration_since(entry.0) >= window {
            *entry = (now, 0);
        }
        entry.1 = entry.1.saturating_add(1);
        (entry.1, window.saturating_sub(now.duration_since(entry.0)))
    }
}

/// A conta de um endereço, entre as cópias: cada uma soma na memória e leva aos poucos ao lugar comum,
/// para não haver uma ida ao banco por pedido.
#[derive(Clone, Copy, Default)]
struct Tally {
    /// O total de todas, na última vez que se soube.
    known: u32,
    /// Os desta cópia que ainda não foram levados.
    pending: u32,
    ends: Option<Instant>,
}

// ---------------------------------------------------------------------------
// Os pedidos repetidos, na memória

#[derive(Default)]
struct Repeats {
    /// O que houve com cada um e até quando vale (rodando, até acabar).
    seen: HashMap<String, (ApiRepeated, Option<Instant>)>,
    /// A soma dos corpos guardados.
    bytes: usize,
    clean_at: usize,
}

impl Repeats {
    fn begin(&mut self, key: &str, mark: &str) -> ApiRepeated {
        let now = Instant::now();
        let over = |until: &Option<Instant>| until.is_some_and(|u| u <= now);
        if self.seen.len() >= self.clean_at.max(ENTRIES) {
            self.seen.retain(|_, (_, until)| !over(until));
            self.bytes = self.seen.values().map(|(r, _)| size(r)).sum();
            self.clean_at = self.seen.len() * 2;
        }
        if let Some((found, until)) = self.seen.get(key) {
            if !over(until) {
                return found.clone();
            }
            self.bytes -= size(found);
        }
        self.seen.insert(key.to_string(), (ApiRepeated::Running { mark: mark.to_string() }, None));
        ApiRepeated::New
    }

    fn finish(&mut self, key: &str, saved: Option<&ApiSaved>, window: Duration) {
        let Some(saved) = saved else {
            self.seen.remove(key);
            return;
        };
        let mut saved = saved.clone();
        if self.bytes + saved.body.as_ref().map_or(0, Vec::len) > SAVED_TOTAL {
            // O repetido ainda é barrado; só não recebe a resposta de novo.
            saved.body = None;
        }
        let done = ApiRepeated::Done(saved);
        self.bytes += size(&done);
        self.seen.insert(key.to_string(), (done, Some(Instant::now() + window)));
    }
}

fn size(r: &ApiRepeated) -> usize {
    if let ApiRepeated::Done(s) = r { s.body.as_ref().map_or(0, Vec::len) } else { 0 }
}

// ---------------------------------------------------------------------------
// Tudo junto

/// O controle de um servidor.
#[derive(Default)]
pub(crate) struct Limits {
    gates: Arc<Gates>,
    windows: Windows<String>,
    tallies: Mutex<HashMap<std::net::IpAddr, Tally>>,
    /// Quando se avisou que o lugar comum não responde: um aviso por minuto, e não um por pedido.
    warned: Mutex<Option<Instant>>,
    repeats: Mutex<Repeats>,
    /// Entre as cópias do programa.
    shared: Option<Arc<dyn ApiSharedStore>>,
}

/// Uma vaga a pegar.
pub(crate) struct Want {
    pub key: String,
    pub limit: u32,
    /// O que dizer a quem chega com ela ocupada.
    pub busy: fn() -> ApiError,
}

impl Limits {
    pub fn new(shared: Option<Arc<dyn ApiSharedStore>>) -> Self {
        Self { shared, ..Default::default() }
    }

    /// Conta um pedido no limite do servidor, que é por endereço. Com mais de uma cópia do programa, a
    /// soma entre elas pode passar do limite em até 5% por cópia: o preço de não ir ao banco a cada um.
    pub async fn rate_address(&self, ip: std::net::IpAddr, limit: u32) -> Result<(), ApiError> {
        const MINUTE: Duration = Duration::from_secs(60);
        let key = || code(&[b"server", ip.to_string().as_bytes()]);
        let Some(store) = &self.shared else {
            let (count, left) = self.windows.count(key(), MINUTE);
            return if count <= limit { Ok(()) } else { Err(too_many(left)) };
        };
        let now = Instant::now();
        let sending = {
            let mut all = self.tallies.lock().unwrap_or_else(|e| e.into_inner());
            if all.len() >= ENTRIES && !all.contains_key(&ip) {
                all.retain(|_, t| t.ends.is_some_and(|e| e > now));
                if all.len() >= ENTRIES {
                    all.clear();
                }
            }
            let t = all.entry(ip).or_default();
            if t.ends.is_none_or(|e| e <= now) {
                *t = Tally { ends: Some(now + MINUTE), ..Tally::default() };
            }
            if t.known + t.pending >= limit {
                return Err(too_many(t.ends.map_or(MINUTE, |e| e - now)));
            }
            t.pending += 1;
            // O primeiro já leva: ele traz o que as outras contaram.
            if t.known > 0 && t.pending < (limit / 20).max(1) {
                return Ok(());
            }
            std::mem::take(&mut t.pending)
        };
        let (store, key) = (store.clone(), key());
        let found = blocking(move || store.count_many(&key, sending, MINUTE)).await;
        let mut all = self.tallies.lock().unwrap_or_else(|e| e.into_inner());
        let t = all.entry(ip).or_default();
        match found {
            Ok((total, left)) => {
                t.known = total;
                t.ends = Some(now + left);
                if total <= limit { Ok(()) } else { Err(too_many(left)) }
            }
            // Sem o banco, vale a conta desta cópia: as rotas que não o usam continuam.
            Err(e) => {
                t.known += sending;
                drop(all);
                let mut warned = self.warned.lock().unwrap_or_else(|e| e.into_inner());
                if warned.is_none_or(|w| w.elapsed() > MINUTE) {
                    *warned = Some(Instant::now());
                    aylis_core::stderr_line!("API: o rate_limit está contando só nesta cópia: {e}");
                }
                Ok(())
            }
        }
    }

    /// Conta um pedido; passando do limite, o 429 com a espera.
    pub async fn rate(&self, key: String, limit: u32) -> Result<(), ApiError> {
        const MINUTE: Duration = Duration::from_secs(60);
        let (count, left) = match &self.shared {
            None => self.windows.count(key, MINUTE),
            Some(store) => {
                let store = store.clone();
                blocking(move || store.count(&key, MINUTE)).await?
            }
        };
        if count <= limit { Ok(()) } else { Err(too_many(left)) }
    }

    /// Pega as vagas, na ordem; com `wait`, espera por elas (quem chama dá o prazo).
    pub async fn enter(&self, wants: &[Want], wait: bool, hold: &mut Hold) -> Result<(), ApiError> {
        for want in wants {
            let pass = if wait { self.gates.enter(&want.key, want.limit).await } else { self.gates.try_enter(&want.key, want.limit) };
            hold.passes.push(pass.ok_or_else(want.busy)?);
            let Some(store) = &self.shared else { continue };
            let mut pause = Duration::from_millis(25);
            loop {
                let (store, key, limit, holder) = (store.clone(), want.key.clone(), want.limit, hold.share(store));
                if blocking(move || store.acquire(&key, &holder, limit, LEASE)).await? {
                    break;
                }
                if !wait {
                    return Err((want.busy)());
                }
                tokio::time::sleep(pause).await;
                pause = (pause * 2).min(Duration::from_millis(400));
            }
        }
        Ok(())
    }

    /// É a primeira vez que esta chave aparece, entre todas as cópias. Sem o lugar comum, sempre é.
    pub fn first(&self, key: &str, window: Duration) -> Result<bool, ApiError> {
        self.shared.as_ref().map_or(Ok(true), |s| Ok(s.count(key, window)?.0 == 1))
    }

    /// O mesmo, do meio de um handler: sem esperar.
    pub fn enter_now(&self, want: &Want) -> Result<Hold, ApiError> {
        let mut hold = Hold::default();
        hold.passes.push(self.gates.try_enter(&want.key, want.limit).ok_or_else(want.busy)?);
        if let Some(store) = &self.shared {
            let holder = hold.share(store);
            if !store.acquire(&want.key, &holder, want.limit, LEASE)? {
                return Err((want.busy)());
            }
        }
        Ok(hold)
    }

    /// Começa um pedido que não pode repetir. `Some`: a resposta do primeiro.
    pub async fn begin(self: &Arc<Self>, key: String, mark: String, window: Duration, hold: &mut Hold) -> Result<Option<ApiSaved>, ApiError> {
        let found = match &self.shared {
            None => self.repeats.lock().unwrap_or_else(|e| e.into_inner()).begin(&key, &mark),
            Some(store) => {
                let (store, key, mark, holder) = (store.clone(), key.clone(), mark.clone(), hold.share(store));
                blocking(move || store.begin(&key, &holder, &mark, LEASE)).await?
            }
        };
        match found {
            ApiRepeated::New => {
                hold.repeat = Some(Repeat { limits: self.clone(), key, mark, window });
                Ok(None)
            }
            ApiRepeated::Running { mark: other } | ApiRepeated::Done(ApiSaved { mark: other, .. }) if other != mark => Err(ApiError::new(422, t("A chave do pedido já foi usada com outro conteúdo"))),
            ApiRepeated::Running { .. } => Err(busy_with_the_same()),
            ApiRepeated::Done(saved) if saved.body.is_none() => Err(ApiError::conflict(t("Este pedido já foi atendido"))),
            ApiRepeated::Done(saved) => Ok(Some(saved)),
        }
    }
}

/// O que um pedido segura enquanto roda. Solta no fim do handler (o [`end`](Self::end)) ou, se ele
/// nem chegou a rodar, ao ser largado.
#[derive(Default)]
pub(crate) struct Hold {
    passes: Vec<Pass>,
    repeat: Option<Repeat>,
    shared: Option<SharedHold>,
}

struct Repeat {
    limits: Arc<Limits>,
    key: String,
    mark: String,
    window: Duration,
}

struct SharedHold {
    store: Arc<dyn ApiSharedStore>,
    holder: String,
    /// Renova o prazo enquanto o handler roda.
    renewing: tokio::task::JoinHandle<()>,
}

impl Hold {
    /// O código deste pedido no lugar comum, criado na primeira vaga.
    fn share(&mut self, store: &Arc<dyn ApiSharedStore>) -> String {
        self.shared
            .get_or_insert_with(|| {
                let holder = new_holder();
                let (s, h) = (store.clone(), holder.clone());
                let renewing = Handle::current().spawn(async move {
                    loop {
                        tokio::time::sleep(LEASE / 3).await;
                        let (s, h) = (s.clone(), h.clone());
                        if let Err(e) = blocking(move || s.renew(&h, LEASE)).await {
                            aylis_core::stderr_line!("API: não consegui renovar a trava de um pedido: {e}");
                        }
                    }
                });
                SharedHold { store: store.clone(), holder, renewing }
            })
            .holder
            .clone()
    }

    /// O handler acabou: guarda a resposta de um pedido que não pode repetir e solta tudo, antes de
    /// a resposta sair (quem chama em seguida já encontra livre). Na thread do handler.
    pub fn end(mut self, result: &Result<ApiResponse, ApiError>) {
        let saved = result.as_ref().ok().filter(|r| r.status < 400);
        self.let_go(saved);
    }

    /// Não vai rodar: solta tudo e espera soltar.
    pub async fn give_back(mut self) {
        if self.shared.is_some() {
            let _ = tokio::task::spawn_blocking(move || self.let_go(None)).await;
        }
    }

    fn let_go(&mut self, saved: Option<&ApiResponse>) {
        if let Some(r) = self.repeat.take() {
            let saved = saved.map(|s| ApiSaved { mark: r.mark.clone(), status: s.status, headers: s.headers.clone(), body: (s.source.is_none() && s.body.len() <= SAVED_BODY).then(|| s.body.clone()) });
            match &self.shared {
                None => r.limits.repeats.lock().unwrap_or_else(|e| e.into_inner()).finish(&r.key, saved.as_ref(), r.window),
                Some(s) => {
                    if let Err(e) = s.store.finish(&r.key, &s.holder, saved.as_ref(), r.window) {
                        aylis_core::stderr_line!("API: não consegui guardar a resposta de um pedido: {e}");
                    }
                }
            }
        }
        if let Some(s) = self.shared.take() {
            s.renewing.abort();
            if let Err(e) = s.store.release(&s.holder) {
                // Solta sozinha no fim do prazo.
                aylis_core::stderr_line!("API: não consegui soltar a trava de um pedido: {e}");
            }
        }
        self.passes.clear();
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        if self.shared.is_none() {
            self.let_go(None);
            return;
        }
        // Com o lugar comum, a rede: fora das threads do servidor.
        let mut rest = std::mem::take(self);
        if let Ok(handle) = Handle::try_current() {
            handle.spawn_blocking(move || rest.let_go(None));
        }
    }
}

fn new_holder() -> String {
    let mut bytes = [0u8; 16];
    // Sem números aleatórios no sistema, a hora ainda separa os pedidos.
    if ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut bytes).is_err() {
        bytes = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()).to_le_bytes();
    }
    hex(&bytes)
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// O código de uma chave: do mesmo tamanho para qualquer valor, e sem o dado de ninguém.
pub(crate) fn code(parts: &[&[u8]]) -> String {
    let mut all = ring::digest::Context::new(&ring::digest::SHA256);
    for p in parts {
        // O tamanho na frente: `a`+`bc` não é `ab`+`c`.
        all.update(&(p.len() as u64).to_le_bytes());
        all.update(p);
    }
    hex(all.finish().as_ref())
}

/// 409: um pedido com o mesmo valor (ou o próprio) ainda está rodando.
pub(crate) fn busy_with_the_same() -> ApiError {
    ApiError { retry_after: Some(1), ..ApiError::conflict(t("Já há um pedido igual em andamento")) }
}

/// 429: a rota está com todas as vagas ocupadas.
pub(crate) fn busy_route() -> ApiError {
    ApiError { retry_after: Some(1), ..ApiError::new(429, t("A rota já está atendendo outro pedido: tente de novo")) }
}

/// 429: passou do limite por minuto.
pub(crate) fn too_many(left: Duration) -> ApiError {
    ApiError { retry_after: Some(left.as_secs_f64().ceil().max(1.0) as u32), ..ApiError::new(429, t("Pedidos demais: tente de novo em um minuto")) }
}

/// Uma chamada ao lugar comum, que espera a rede, fora das threads do servidor.
async fn blocking<T: Send + 'static>(job: impl FnOnce() -> Result<T, ApiError> + Send + 'static) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(job).await.map_err(ApiError::internal)?
}
