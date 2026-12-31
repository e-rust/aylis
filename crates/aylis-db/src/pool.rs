//! O pool: as conexões abertas que os pedidos dividem. Abre até o máximo, entrega a usada por último,
//! põe quem espera em fila e fecha as que sobram ou envelhecem.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak, mpsc};
use std::time::{Duration, Instant};

use aylis_core::providers::{DbConnection, DbDialect, DbDriver, DbError, DbErrorKind, DbSettings};
use serde::{Deserialize, Serialize};

use crate::connection::Db;
use crate::monitor::{DbLog, DbStatement, DbStatementLog, Monitor};

/// Parada há mais que isto, a conexão é conferida antes de ser entregue.
const CHECK_AFTER: Duration = Duration::from_secs(5);

/// Os limites do pool.
#[derive(Clone, Debug, PartialEq)]
pub struct DbPoolSettings {
    /// O nome do `Database`, para as medidas e as mensagens.
    pub name: String,
    /// Conexões abertas ao mesmo tempo.
    pub size: u32,
    /// As que ficam abertas mesmo sem uso.
    pub min: u32,
    /// Quanto esperar por uma livre.
    pub wait: Duration,
    /// Sem uso por este tempo, fecha (menos as do `min`). Zero: não fecha.
    pub idle: Duration,
    /// Aberta há este tempo, fecha ao ser devolvida. Zero: não fecha.
    pub lifetime: Duration,
    /// Os valores gravados na conexão a cada uso: o nome no banco e de onde vem (`@user`), ou um
    /// texto fixo.
    pub session: Vec<(String, String)>,
    pub log: DbLog,
    pub slow_statement: Duration,
    /// Os parâmetros de texto como `varchar` (só o SQL Server; veja o `Database.text_as_varchar`).
    pub text_as_varchar: bool,
}

impl Default for DbPoolSettings {
    fn default() -> Self {
        Self {
            name: String::new(),
            size: 10,
            min: 0,
            wait: Duration::from_secs(5),
            idle: Duration::from_secs(600),
            lifetime: Duration::from_secs(1800),
            session: Vec::new(),
            log: DbLog::Slow,
            slow_statement: Duration::from_secs(1),
            text_as_varchar: false,
        }
    }
}

/// Como o pool está e o que já fez.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DbPoolStats {
    pub database: String,
    pub size: u32,
    /// Abertas agora, e quantas delas estão livres.
    pub open: u32,
    pub idle: u32,
    /// Quem está na fila agora.
    pub waiting: u32,
    /// Quantas vezes se esperou, quanto tempo ao todo e quantas desistiram.
    pub waited: u64,
    pub wait_ms: f64,
    pub timeouts: u64,
    /// As conexões abertas desde o começo e as que falharam ao abrir.
    pub opened: u64,
    pub failed: u64,
    pub commits: u64,
    pub rollbacks: u64,
}

/// Uma conexão do pool.
pub(crate) struct Conn {
    pub raw: Box<dyn DbConnection>,
    born: Instant,
    since: Instant,
    /// O que está gravado nela: o que não mudou não é gravado de novo.
    pub session: Vec<(String, String)>,
}

#[derive(Default)]
struct State {
    idle: VecDeque<Conn>,
    /// Abertas ou abrindo.
    open: u32,
    /// Quem espera, por ordem de chegada.
    queue: VecDeque<u64>,
    next: u64,
}

#[derive(Default)]
pub(crate) struct Totals {
    waited: AtomicU64,
    wait_us: AtomicU64,
    timeouts: AtomicU64,
    opened: AtomicU64,
    failed: AtomicU64,
    pub commits: AtomicU64,
    pub rollbacks: AtomicU64,
}

pub(crate) struct Inner {
    pub settings: DbPoolSettings,
    target: DbSettings,
    driver: Arc<dyn DbDriver>,
    pub dialect: DbDialect,
    state: Mutex<State>,
    changed: Condvar,
    pub totals: Totals,
    pub monitor: Monitor,
    /// Fechar o canal termina a thread que cuida das paradas.
    _keeper: Mutex<mpsc::Sender<()>>,
}

impl Drop for Inner {
    fn drop(&mut self) {
        let state = self.state.get_mut().unwrap_or_else(|e| e.into_inner());
        let idle = std::mem::take(&mut state.idle);
        if !idle.is_empty() {
            // Fechar conversa com o banco, e alguns drivers não deixam fazer isso dentro de um runtime
            // assíncrono: quem solta o pool por último pode ser um servidor parando.
            let _ = std::thread::Builder::new().name("aylis-db-close".into()).spawn(move || drop(idle));
        }
    }
}

/// Um pool de conexões, para guardar e dividir entre as threads.
#[derive(Clone)]
pub struct DbPool(pub(crate) Arc<Inner>);

impl std::fmt::Debug for DbPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DbPool({}, {:?})", self.0.settings.name, self.0.target)
    }
}

impl DbPool {
    /// Não conecta ainda: a primeira conexão abre no primeiro uso (ou logo, com o `min`).
    pub fn new(driver: Arc<dyn DbDriver>, target: DbSettings, mut settings: DbPoolSettings) -> Self {
        settings.size = settings.size.max(1);
        settings.min = settings.min.min(settings.size);
        let (keeper, stopped) = mpsc::channel();
        let pool = Self(Arc::new(Inner {
            monitor: Monitor::new(&settings.name, settings.log, settings.slow_statement),
            dialect: driver.dialect(),
            settings,
            target,
            driver,
            state: Mutex::default(),
            changed: Condvar::new(),
            totals: Totals::default(),
            _keeper: Mutex::new(keeper),
        }));
        pool.keep(stopped);
        pool
    }

    /// Outro pool para o mesmo banco, com as conexões e as medidas dele: para uma tarefa que não pode
    /// esperar pelas conexões deste. Não leva o `session_variables` nem escreve os comandos no log.
    pub fn separate(&self, size: u32) -> DbPool {
        let settings = DbPoolSettings { size, min: 0, session: Vec::new(), log: DbLog::Off, ..self.0.settings.clone() };
        DbPool::new(self.0.driver.clone(), self.0.target.clone(), settings)
    }

    /// Uma conexão só, com outro prazo para os comandos (zero: nenhum), para atualizar o banco.
    pub(crate) fn single(&self, statement_timeout: Duration) -> DbPool {
        let target = DbSettings { statement_timeout, ..self.0.target.clone() };
        let settings = DbPoolSettings { size: 1, min: 0, session: Vec::new(), log: DbLog::Off, ..self.0.settings.clone() };
        DbPool::new(self.0.driver.clone(), target, settings)
    }

    /// Uma conexão, sem ninguém identificado.
    pub fn connect(&self) -> Result<Db, DbError> {
        self.connect_as("", |_| None)
    }

    /// Uma conexão para quem está usando: `source` é o nome nas medidas (a rota), e `who` dá os
    /// valores do `session` que começam por `@` (recebe `user` para o `@user`). Um que ele não tem
    /// vai vazio: a conexão nunca leva o usuário do pedido anterior.
    pub fn connect_as(&self, source: &str, who: impl Fn(&str) -> Option<String>) -> Result<Db, DbError> {
        let wanted: Vec<(String, String)> = self.0.settings.session.iter().map(|(name, from)| (name.clone(), from.strip_prefix('@').map_or_else(|| from.clone(), |w| who(w).unwrap_or_default()))).collect();
        let mut conn = self.take()?;
        if conn.session != wanted {
            // Falhando no meio, não se sabe o que ficou gravado: a conexão não volta ao pool.
            if let Err(e) = conn.raw.set_session(&wanted) {
                self.lose(conn);
                return Err(e);
            }
            conn.session = wanted;
        }
        Ok(Db::new(self.clone(), conn, source.to_string()))
    }

    /// O banco responde? Com todas as conexões em uso, ele está ocupado, e não fora do ar.
    pub fn check(&self) -> Result<(), DbError> {
        match self.take() {
            Ok(mut conn) => match conn.raw.ping() {
                Ok(()) => {
                    self.give_back(conn);
                    Ok(())
                }
                Err(e) => {
                    self.lose(conn);
                    Err(e)
                }
            },
            Err(e) if e.kind == DbErrorKind::Busy => Ok(()),
            Err(e) => Err(e),
        }
    }

    /// O banco deste pool: `postgres`, `mysql`, `sqlserver`, `firebird`, `oracle` ou `sqlite`.
    pub fn dialect(&self) -> &'static str {
        self.0.dialect.name
    }

    pub fn name(&self) -> &str {
        &self.0.settings.name
    }

    pub fn stats(&self) -> DbPoolStats {
        let t = &self.0.totals;
        let state = self.state();
        DbPoolStats {
            database: self.0.settings.name.clone(),
            size: self.0.settings.size,
            open: state.open,
            idle: state.idle.len() as u32,
            waiting: state.queue.len() as u32,
            waited: t.waited.load(Relaxed),
            wait_ms: t.wait_us.load(Relaxed) as f64 / 1000.0,
            timeouts: t.timeouts.load(Relaxed),
            opened: t.opened.load(Relaxed),
            failed: t.failed.load(Relaxed),
            commits: t.commits.load(Relaxed),
            rollbacks: t.rollbacks.load(Relaxed),
        }
    }

    /// Os comandos que rodaram, os que mais gastaram na frente.
    pub fn statements(&self) -> Vec<DbStatement> {
        self.0.monitor.statements()
    }

    /// Os comandos que rodaram desde a última chamada desta função.
    pub fn statements_since_last(&self) -> Vec<DbStatement> {
        self.0.monitor.since_last()
    }

    /// Acompanha os comandos daqui para a frente, sem mexer no [`Self::statements_since_last`].
    pub fn watch(&self) -> crate::DbWatch {
        self.0.monitor.watch()
    }

    /// Chama `hook` a cada comando que vai para o log, na thread de quem o rodou.
    pub fn on_statement(&self, hook: impl Fn(&DbStatementLog) + Send + Sync + 'static) {
        self.0.monitor.set_hook(Arc::new(hook));
    }

    /// Fecha as conexões livres (a senha mudou); as em uso continuam.
    pub fn close_idle(&self) {
        let closed: Vec<Conn> = {
            let mut state = self.state();
            state.open -= state.idle.len() as u32;
            state.idle.drain(..).collect()
        };
        drop(closed);
        self.0.changed.notify_all();
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn take(&self) -> Result<Conn, DbError> {
        loop {
            let Some(mut conn) = self.place()? else { return self.open() };
            // Fechar e conferir são conversas com o banco: fora da trava do pool.
            let stale = conn.raw.is_closed() || self.too_old(&conn) || (conn.since.elapsed() > CHECK_AFTER && conn.raw.ping().is_err());
            if !stale {
                return Ok(conn);
            }
            self.lose(conn);
        }
    }

    fn too_old(&self, conn: &Conn) -> bool {
        let life = self.0.settings.lifetime;
        !life.is_zero() && conn.born.elapsed() > life
    }

    /// Uma conexão livre ou o lugar para abrir uma (`None`), na ordem de chegada.
    fn place(&self) -> Result<Option<Conn>, DbError> {
        let s = &self.0.settings;
        let began = Instant::now();
        let mut state = self.state();
        let mut ticket = None;
        loop {
            let my_turn = match ticket {
                Some(t) => state.queue.front() == Some(&t),
                None => state.queue.is_empty(),
            };
            let found = if !my_turn {
                None
            } else if let Some(conn) = state.idle.pop_back() {
                Some(Some(conn))
            } else if state.open < s.size {
                state.open += 1;
                Some(None)
            } else {
                None
            };
            if let Some(found) = found {
                if ticket.is_some() {
                    state.queue.pop_front();
                    self.waited(began);
                    // O próximo da fila também pode ter lugar.
                    self.0.changed.notify_all();
                }
                return Ok(found);
            }
            let left = s.wait.saturating_sub(began.elapsed());
            if left.is_zero() {
                state.queue.retain(|q| Some(*q) != ticket);
                drop(state);
                self.0.changed.notify_all();
                self.waited(began);
                self.0.totals.timeouts.fetch_add(1, Relaxed);
                return Err(DbError::new(DbErrorKind::Busy, format!("{}: as {} conexões ficaram ocupadas por {} ms (pool_size, pool_wait)", s.name, s.size, s.wait.as_millis())));
            }
            if ticket.is_none() {
                state.next += 1;
                let t = state.next;
                state.queue.push_back(t);
                ticket = Some(t);
            }
            state = self.0.changed.wait_timeout(state, left).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    fn waited(&self, began: Instant) {
        self.0.totals.waited.fetch_add(1, Relaxed);
        self.0.totals.wait_us.fetch_add(began.elapsed().as_micros() as u64, Relaxed);
    }

    /// Abre uma no lugar já contado.
    fn open(&self) -> Result<Conn, DbError> {
        // Um pânico no driver não pode prender o lugar.
        struct Place<'a>(&'a DbPool, bool);
        impl Drop for Place<'_> {
            fn drop(&mut self) {
                if !self.1 {
                    self.0.free_place();
                }
            }
        }
        let mut place = Place(self, false);
        match self.0.driver.connect(&self.0.target) {
            Ok(raw) => {
                place.1 = true;
                self.0.totals.opened.fetch_add(1, Relaxed);
                let now = Instant::now();
                Ok(Conn { raw, born: now, since: now, session: Vec::new() })
            }
            Err(mut e) => {
                self.0.totals.failed.fetch_add(1, Relaxed);
                e.message = format!("{}: {}", self.0.settings.name, e.message);
                Err(e)
            }
        }
    }

    fn free_place(&self) {
        self.state().open -= 1;
        self.0.changed.notify_all();
    }

    /// Fecha uma que não serve mais.
    pub(crate) fn lose(&self, conn: Conn) {
        drop(conn);
        self.free_place();
    }

    /// Devolve uma.
    pub(crate) fn give_back(&self, mut conn: Conn) {
        if conn.raw.is_closed() || self.too_old(&conn) {
            return self.lose(conn);
        }
        conn.since = Instant::now();
        self.state().idle.push_back(conn);
        self.0.changed.notify_all();
    }

    /// A thread que fecha as paradas e mantém as do `min`. Termina com o pool.
    fn keep(&self, stopped: mpsc::Receiver<()>) {
        let s = &self.0.settings;
        if s.idle.is_zero() && s.lifetime.is_zero() && s.min == 0 {
            return;
        }
        let shortest = [s.idle, s.lifetime].into_iter().filter(|d| !d.is_zero()).min().unwrap_or(Duration::from_secs(30));
        let every = (shortest / 4).clamp(Duration::from_millis(100), Duration::from_secs(30));
        let weak: Weak<Inner> = Arc::downgrade(&self.0);
        let mut now = s.min > 0;
        let _ = std::thread::Builder::new().name("aylis-db-pool".into()).spawn(move || {
            let mut told = false;
            while std::mem::take(&mut now) || stopped.recv_timeout(every) == Err(mpsc::RecvTimeoutError::Timeout) {
                let Some(inner) = weak.upgrade() else { return };
                let pool = DbPool(inner);
                pool.close_old();
                match pool.fill() {
                    Ok(()) => told = false,
                    // Uma vez por queda, e não a cada volta.
                    Err(e) if !told => {
                        told = true;
                        aylis_core::stderr_line!("{e}");
                    }
                    Err(_) => {}
                }
            }
        });
    }

    fn close_old(&self) {
        let s = &self.0.settings;
        let mut closed: Vec<Conn> = Vec::new();
        {
            let mut state = self.state();
            let mut i = 0;
            while i < state.idle.len() {
                let conn = &state.idle[i];
                let unused = !s.idle.is_zero() && conn.since.elapsed() > s.idle && state.open > s.min;
                if unused || self.too_old(conn) || conn.raw.is_closed() {
                    closed.extend(state.idle.remove(i));
                    state.open -= 1;
                } else {
                    i += 1;
                }
            }
        }
        if !closed.is_empty() {
            drop(closed);
            self.0.changed.notify_all();
        }
    }

    /// Abre as que faltam para o `min`.
    fn fill(&self) -> Result<(), DbError> {
        loop {
            {
                let mut state = self.state();
                if state.open >= self.0.settings.min {
                    return Ok(());
                }
                state.open += 1;
            }
            let conn = self.open()?;
            self.give_back(conn);
        }
    }
}
