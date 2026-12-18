//! O que cada comando custa: quantas vezes rodou, as linhas, o tempo e os erros, por comando e por
//! quem o rodou (a rota da API). Os valores nunca entram: só o texto, com eles trocados por `?`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock, Weak};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Os comandos diferentes que se contam; passando disso, os novos somam num só.
const STATEMENTS: usize = 2000;
/// O nome do que passou do limite.
const OTHERS: &str = "(outros comandos)";

/// Os números de um comando.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DbStatement {
    /// O componente `Database`.
    pub database: String,
    /// Quem rodou: numa API, a rota (`GET /api/clientes`).
    pub source: String,
    /// O comando, sem os valores.
    pub sql: String,
    pub count: u64,
    pub errors: u64,
    /// As linhas lidas ou mudadas.
    pub rows: u64,
    pub total_ms: f64,
    pub max_ms: f64,
}

impl DbStatement {
    pub fn average_ms(&self) -> f64 {
        if self.count == 0 { 0.0 } else { self.total_ms / self.count as f64 }
    }
}

/// Um comando que rodou (o `on_statement` do `Database`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DbStatementLog {
    pub database: String,
    pub source: String,
    pub sql: String,
    pub rows: i64,
    pub elapsed_ms: i64,
    /// O erro, se falhou.
    pub error: String,
}

/// Que comandos vão para o log e para o `on_statement`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DbLog {
    /// Os que passam do `slow_statement` e os que falham.
    #[default]
    Slow,
    /// Todos.
    All,
    Off,
}

impl aylis_core::PropEnum for DbLog {
    const NAMES: &'static [&'static str] = &["slow", "all", "off"];

    fn from_index(index: usize) -> Option<Self> {
        [Self::Slow, Self::All, Self::Off].get(index).copied()
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// Os números de um comando, por quem o rodou e pelo texto dele.
type Counted = HashMap<(String, String), DbStatement>;
type Hook = Arc<dyn Fn(&DbStatementLog) + Send + Sync>;

pub(crate) struct Monitor {
    database: String,
    log: DbLog,
    slow: Duration,
    all: Mutex<Counted>,
    /// O mesmo desde a última guarda.
    recent: Mutex<Counted>,
    /// Quem mais acompanha, cada um com a sua conta.
    watches: RwLock<Vec<Weak<Mutex<Counted>>>>,
    hook: RwLock<Option<Hook>>,
}

/// Os comandos que rodaram desde a última leitura, para quem guarda os números por conta própria
/// ([`DbPool::watch`](crate::DbPool::watch)). Soltar para de contar.
pub struct DbWatch(Arc<Mutex<Counted>>);

impl DbWatch {
    /// Os que rodaram desde a última vez.
    pub fn take(&self) -> Vec<DbStatement> {
        sorted(std::mem::take(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner())).into_values().collect())
    }
}

impl Monitor {
    pub fn new(database: &str, log: DbLog, slow: Duration) -> Self {
        Self { database: database.to_string(), log, slow, all: Mutex::default(), recent: Mutex::default(), watches: RwLock::default(), hook: RwLock::default() }
    }

    pub fn set_hook(&self, hook: Hook) {
        *self.hook.write().unwrap_or_else(|e| e.into_inner()) = Some(hook);
    }

    pub fn watch(&self) -> DbWatch {
        let counted = Arc::default();
        let mut watches = self.watches.write().unwrap_or_else(|e| e.into_inner());
        watches.retain(|w| w.strong_count() > 0);
        watches.push(Arc::downgrade(&counted));
        DbWatch(counted)
    }

    pub fn record(&self, source: &str, sql: &str, rows: u64, elapsed: Duration, error: Option<&str>) {
        let ms = elapsed.as_secs_f64() * 1000.0;
        let watches: Vec<_> = self.watches.read().unwrap_or_else(|e| e.into_inner()).iter().filter_map(Weak::upgrade).collect();
        for counted in [&self.all, &self.recent].into_iter().chain(watches.iter().map(|w| &**w)) {
            let mut map = counted.lock().unwrap_or_else(|e| e.into_inner());
            let mut key = (source.to_string(), sql.to_string());
            if map.len() >= STATEMENTS && !map.contains_key(&key) {
                key = (String::new(), OTHERS.to_string());
            }
            let s = map.entry(key).or_insert_with_key(|(source, sql)| DbStatement { database: self.database.clone(), source: source.clone(), sql: sql.clone(), ..Default::default() });
            s.count += 1;
            s.errors += u64::from(error.is_some());
            s.rows += rows;
            s.total_ms += ms;
            s.max_ms = s.max_ms.max(ms);
        }
        let shown = match self.log {
            DbLog::Off => false,
            DbLog::All => true,
            DbLog::Slow => error.is_some() || elapsed >= self.slow,
        };
        if !shown {
            return;
        }
        let log = DbStatementLog {
            database: self.database.clone(),
            source: source.to_string(),
            sql: sql.to_string(),
            rows: i64::try_from(rows).unwrap_or(i64::MAX),
            elapsed_ms: elapsed.as_millis() as i64,
            error: error.unwrap_or_default().to_string(),
        };
        let from = if source.is_empty() { String::new() } else { format!(" [{source}]") };
        // O `{:?}` tira as quebras de linha que a mensagem possa ter.
        let failed = if log.error.is_empty() { String::new() } else { format!(" ERRO: {:?}", log.error) };
        aylis_core::stderr_line!("{}: {} ms, {} linhas{from} {}{failed}", log.database, log.elapsed_ms, log.rows, log.sql);
        let hook = self.hook.read().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(hook) = hook {
            hook(&log);
        }
    }

    /// Todos desde o começo, os que mais gastaram na frente.
    pub fn statements(&self) -> Vec<DbStatement> {
        sorted(self.all.lock().unwrap_or_else(|e| e.into_inner()).values().cloned().collect())
    }

    /// Os que rodaram desde a última vez.
    pub fn since_last(&self) -> Vec<DbStatement> {
        sorted(std::mem::take(&mut *self.recent.lock().unwrap_or_else(|e| e.into_inner())).into_values().collect())
    }
}

fn sorted(mut list: Vec<DbStatement>) -> Vec<DbStatement> {
    list.sort_by(|a, b| b.total_ms.total_cmp(&a.total_ms).then_with(|| a.sql.cmp(&b.sql)));
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_of_each_one() {
        let m = Monitor::new("db", DbLog::Slow, Duration::from_millis(100));
        let watch = m.watch();
        drop(m.watch());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s = seen.clone();
        m.set_hook(Arc::new(move |l| s.lock().unwrap().push(l.clone())));
        m.record("GET /a", "select ?", 2, Duration::from_millis(10), None);
        m.record("GET /a", "select ?", 3, Duration::from_millis(200), None);
        m.record("GET /b", "select ?", 0, Duration::from_millis(1), Some("falhou"));
        let all = m.statements();
        assert_eq!((all.len(), all[0].source.as_str(), all[0].count, all[0].rows, all[0].max_ms), (2, "GET /a", 2, 5, 200.0));
        assert_eq!((all[1].errors, all[0].average_ms()), (1, 105.0));
        assert_eq!((m.since_last().len(), m.since_last().len(), m.statements().len()), (2, 0, 2));
        assert_eq!((watch.take().len(), watch.take().len()), (2, 0), "cada um com a sua conta");
        let seen = seen.lock().unwrap();
        assert_eq!((seen.len(), seen[0].elapsed_ms, seen[1].error.as_str()), (2, 200, "falhou"), "o lento e o que falhou");
    }

    #[test]
    fn commands_without_end_do_not_fill_the_memory() {
        let m = Monitor::new("db", DbLog::Off, Duration::ZERO);
        for i in 0..STATEMENTS + 50 {
            m.record("", &format!("select c{i}"), 1, Duration::ZERO, None);
        }
        let all = m.statements();
        assert_eq!(all.len(), STATEMENTS + 1);
        assert_eq!(all.iter().find(|s| s.sql == OTHERS).unwrap().count, 50);
    }
}
