//! Quanto cada rota atende e quanto demora. Contar é somar num número da rota, sem trava: ligado,
//! não muda o tempo de um pedido.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, RwLock};

use aylis_db::{DbPool, DbPoolStats, DbStatement};
use serde::{Deserialize, Serialize};

/// Os limites das faixas de tempo, em milissegundos (a última é o que passa disso).
pub const TIME_BUCKETS: [u64; 11] = [5, 10, 25, 50, 100, 250, 500, 1000, 2500, 5000, 10_000];

/// Os números de uma rota, desde que o servidor ligou ou num minuto.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ApiMetric {
    /// O método e o caminho (`GET /api/clientes/{id}`); `-`: o que não era de rota nenhuma.
    pub route: String,
    pub requests: u64,
    /// As recusas do que veio errado (4xx).
    pub refused: u64,
    /// As falhas do servidor (5xx).
    pub failed: u64,
    /// Os que receberam uma resposta guardada, sem rodar o handler (o `cache_time`).
    pub cached: u64,
    /// O tempo somado e o maior, em milissegundos. Num arquivo, até começar a mandar.
    pub total_ms: f64,
    pub max_ms: f64,
    /// Os bytes de corpo, recebidos e enviados.
    pub bytes_in: u64,
    pub bytes_out: u64,
    /// Nas rotas que ficam abertas: quantos estão ligados agora e as mensagens nos dois sentidos.
    pub connections: u64,
    pub messages_in: u64,
    pub messages_out: u64,
    /// Os pedidos em cada faixa do [`TIME_BUCKETS`].
    pub times: Vec<u64>,
}

impl ApiMetric {
    /// O tempo médio, em milissegundos.
    pub fn average_ms(&self) -> f64 {
        if self.requests == 0 { 0.0 } else { self.total_ms / self.requests as f64 }
    }

    /// Em quanto tempo a parte `part` dos pedidos foi atendida (0,95: 95% deles), pelo limite da faixa.
    pub fn percentile_ms(&self, part: f64) -> f64 {
        let wanted = (self.requests as f64 * part).ceil() as u64;
        let mut sum = 0;
        for (i, n) in self.times.iter().enumerate() {
            sum += n;
            if sum >= wanted {
                return TIME_BUCKETS.get(i).map_or(self.max_ms, |t| (*t as f64).min(self.max_ms));
            }
        }
        self.max_ms
    }
}

/// Os contadores de uma rota.
#[derive(Default)]
pub(crate) struct Counters {
    #[cfg_attr(not(feature = "stats"), allow(dead_code))]
    pub name: Arc<str>,
    requests: AtomicU64,
    refused: AtomicU64,
    failed: AtomicU64,
    pub cached: AtomicU64,
    total_us: AtomicU64,
    max_us: AtomicU64,
    /// O maior desde a última guarda de cada [`Reader`].
    recent_max_us: [AtomicU64; 2],
    pub bytes_in: AtomicU64,
    pub bytes_out: AtomicU64,
    pub connections: AtomicU64,
    pub messages_in: AtomicU64,
    pub messages_out: AtomicU64,
    times: [AtomicU64; TIME_BUCKETS.len() + 1],
    running: AtomicU64,
}

/// Um pedido sendo atendido.
pub(crate) struct Attending(Arc<Counters>);

impl Attending {
    pub fn done(self, status: u16, us: u64) {
        let c = &self.0;
        c.requests.fetch_add(1, Relaxed);
        match status {
            400..500 => drop(c.refused.fetch_add(1, Relaxed)),
            500.. => drop(c.failed.fetch_add(1, Relaxed)),
            _ => {}
        }
        c.total_us.fetch_add(us, Relaxed);
        c.max_us.fetch_max(us, Relaxed);
        for max in &c.recent_max_us {
            max.fetch_max(us, Relaxed);
        }
        let i = TIME_BUCKETS.iter().position(|t| us <= t * 1000).unwrap_or(TIME_BUCKETS.len());
        c.times[i].fetch_add(1, Relaxed);
    }
}

impl Drop for Attending {
    fn drop(&mut self) {
        self.0.running.fetch_sub(1, Relaxed);
    }
}

/// Onde somar os bytes de um pedido: na rota e, com o histórico, na chamada.
#[derive(Clone, Default)]
pub(crate) struct Counted {
    pub counters: Option<Arc<Counters>>,
    #[cfg(feature = "stats")]
    pub trace: Option<Arc<crate::history::Trace>>,
}

impl Counted {
    pub fn received(&self, bytes: u64) {
        if let Some(c) = &self.counters {
            c.bytes_in.fetch_add(bytes, Relaxed);
        }
        #[cfg(feature = "stats")]
        if let Some(t) = &self.trace {
            t.bytes_in.fetch_add(bytes, Relaxed);
        }
    }

    pub fn sent(&self, bytes: u64) {
        if let Some(c) = &self.counters {
            c.bytes_out.fetch_add(bytes, Relaxed);
        }
        #[cfg(feature = "stats")]
        if let Some(t) = &self.trace {
            t.bytes_out.fetch_add(bytes, Relaxed);
        }
    }
}

impl Counters {
    pub fn start(self: &Arc<Self>) -> Attending {
        self.running.fetch_add(1, Relaxed);
        Attending(self.clone())
    }

    fn read(&self, route: &str, max: u64) -> ApiMetric {
        let get = |n: &AtomicU64| n.load(Relaxed);
        ApiMetric {
            route: route.to_string(),
            requests: get(&self.requests),
            refused: get(&self.refused),
            failed: get(&self.failed),
            cached: get(&self.cached),
            total_ms: get(&self.total_us) as f64 / 1000.0,
            max_ms: max as f64 / 1000.0,
            bytes_in: get(&self.bytes_in),
            bytes_out: get(&self.bytes_out),
            connections: get(&self.connections),
            messages_in: get(&self.messages_in),
            messages_out: get(&self.messages_out),
            times: self.times.iter().map(get).collect(),
        }
    }
}

/// Quem guarda o que mudou desde a última vez, cada um no seu ritmo.
#[derive(Clone, Copy)]
pub(crate) enum Reader {
    /// O banco do app (`metrics_days`).
    Database,
    /// O arquivo das estatísticas.
    #[cfg_attr(not(feature = "stats"), allow(dead_code))]
    File,
}

/// Os contadores de um servidor, por rota. Reler as rotas não zera nada.
pub(crate) struct Metrics {
    /// Desde quando conta, em milissegundos desde 1970.
    since: i64,
    routes: RwLock<BTreeMap<String, Arc<Counters>>>,
    /// Como estavam na última guarda.
    last: [std::sync::Mutex<HashMap<String, ApiMetric>>; 2],
}

impl Default for Metrics {
    fn default() -> Self {
        Self { since: now_ms(), routes: Default::default(), last: Default::default() }
    }
}

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Os comandos que a página das estatísticas mostra: os que mais tomaram tempo.
const STATEMENTS: usize = 200;

impl Metrics {
    /// O que a página das estatísticas mostra de agora.
    pub fn stats<'a>(&self, pools: impl Iterator<Item = &'a DbPool>) -> serde_json::Value {
        let pools: Vec<&DbPool> = pools.collect();
        let mut statements: Vec<DbStatement> = pools.iter().flat_map(|p| p.statements()).collect();
        statements.sort_by(|a, b| b.total_ms.total_cmp(&a.total_ms));
        statements.truncate(STATEMENTS);
        let running: u64 = self.routes.read().unwrap_or_else(|e| e.into_inner()).values().map(|c| c.running.load(Relaxed)).sum();
        serde_json::json!({
            "since": self.since,
            "now": now_ms(),
            "running": running,
            "time_buckets": TIME_BUCKETS,
            "routes": self.all(),
            "pools": pools.iter().map(|p| p.stats()).collect::<Vec<_>>(),
            "statements": statements,
        })
    }

    pub fn route(&self, name: &str) -> Arc<Counters> {
        self.routes.write().unwrap_or_else(|e| e.into_inner()).entry(name.to_string()).or_insert_with(|| Arc::new(Counters { name: name.into(), ..Default::default() })).clone()
    }

    /// Tudo desde que o servidor ligou.
    pub fn all(&self) -> Vec<ApiMetric> {
        self.routes.read().unwrap_or_else(|e| e.into_inner()).iter().map(|(name, c)| c.read(name, c.max_us.load(Relaxed))).collect()
    }

    /// O que mudou desde a última vez deste leitor.
    pub fn since_last(&self, reader: Reader) -> Vec<ApiMetric> {
        let mut last = self.last[reader as usize].lock().unwrap_or_else(|e| e.into_inner());
        let routes = self.routes.read().unwrap_or_else(|e| e.into_inner());
        let mut out = Vec::new();
        for (name, c) in routes.iter() {
            let max = c.recent_max_us[reader as usize].swap(0, Relaxed);
            let now = c.read(name, max);
            let before = last.insert(name.clone(), now.clone()).unwrap_or_default();
            if now.requests == before.requests && now.bytes_in == before.bytes_in && now.bytes_out == before.bytes_out && now.messages_in == before.messages_in && now.messages_out == before.messages_out && now.connections == 0 {
                continue;
            }
            out.push(ApiMetric {
                requests: now.requests - before.requests,
                refused: now.refused - before.refused,
                failed: now.failed - before.failed,
                cached: now.cached - before.cached,
                total_ms: now.total_ms - before.total_ms,
                bytes_in: now.bytes_in - before.bytes_in,
                bytes_out: now.bytes_out - before.bytes_out,
                messages_in: now.messages_in - before.messages_in,
                messages_out: now.messages_out - before.messages_out,
                times: now.times.iter().enumerate().map(|(i, n)| n - before.times.get(i).copied().unwrap_or(0)).collect(),
                ..now
            });
        }
        out
    }

    /// No formato do Prometheus.
    pub fn prometheus(&self) -> String {
        let mut out = String::new();
        let list = self.all();
        let mut family = |name: &str, kind: &str, help: &str, lines: &mut dyn FnMut(&mut String, &ApiMetric)| {
            let _ = writeln!(out, "# HELP {name} {help}\n# TYPE {name} {kind}");
            list.iter().for_each(|m| lines(&mut out, m));
        };
        family("aylis_api_requests_total", "counter", "Pedidos atendidos", &mut |out, m| {
            let route = label(&m.route);
            for (result, n) in [("ok", m.requests - m.refused - m.failed), ("refused", m.refused), ("failed", m.failed)] {
                let _ = writeln!(out, "aylis_api_requests_total{{route=\"{route}\",result=\"{result}\"}} {n}");
            }
        });
        family("aylis_api_cached_total", "counter", "Pedidos respondidos pelo cache", &mut |out, m| {
            let _ = writeln!(out, "aylis_api_cached_total{{route=\"{}\"}} {}", label(&m.route), m.cached);
        });
        family("aylis_api_request_seconds", "histogram", "Tempo de cada pedido", &mut |out, m| {
            let route = label(&m.route);
            let mut sum = 0;
            for (i, n) in m.times.iter().enumerate() {
                sum += n;
                let until = TIME_BUCKETS.get(i).map_or("+Inf".to_string(), |t| (*t as f64 / 1000.0).to_string());
                let _ = writeln!(out, "aylis_api_request_seconds_bucket{{route=\"{route}\",le=\"{until}\"}} {sum}");
            }
            let _ = writeln!(out, "aylis_api_request_seconds_sum{{route=\"{route}\"}} {}\naylis_api_request_seconds_count{{route=\"{route}\"}} {sum}", m.total_ms / 1000.0);
        });
        family("aylis_api_received_bytes_total", "counter", "Bytes de corpo recebidos", &mut |out, m| {
            let _ = writeln!(out, "aylis_api_received_bytes_total{{route=\"{}\"}} {}", label(&m.route), m.bytes_in);
        });
        family("aylis_api_sent_bytes_total", "counter", "Bytes de corpo enviados", &mut |out, m| {
            let _ = writeln!(out, "aylis_api_sent_bytes_total{{route=\"{}\"}} {}", label(&m.route), m.bytes_out);
        });
        let live: Vec<&ApiMetric> = list.iter().filter(|m| m.connections + m.messages_in + m.messages_out > 0).collect();
        if !live.is_empty() {
            let _ = writeln!(out, "# HELP aylis_api_connections Conexões abertas (WebSocket e eventos)\n# TYPE aylis_api_connections gauge");
            for m in &live {
                let _ = writeln!(out, "aylis_api_connections{{route=\"{}\"}} {}", label(&m.route), m.connections);
            }
            let _ = writeln!(out, "# HELP aylis_api_messages_total Mensagens das conexões abertas\n# TYPE aylis_api_messages_total counter");
            for m in live {
                for (way, n) in [("in", m.messages_in), ("out", m.messages_out)] {
                    let _ = writeln!(out, "aylis_api_messages_total{{route=\"{}\",way=\"{way}\"}} {n}", label(&m.route));
                }
            }
        }
        let _ = writeln!(out, "# HELP aylis_api_requests_running Pedidos sendo atendidos agora\n# TYPE aylis_api_requests_running gauge");
        for (name, c) in self.routes.read().unwrap_or_else(|e| e.into_inner()).iter() {
            let _ = writeln!(out, "aylis_api_requests_running{{route=\"{}\"}} {}", label(name), c.running.load(Relaxed));
        }
        out
    }
}

/// Os pools e os comandos de cada rota, no formato do Prometheus. O texto dos comandos fica de fora
/// (cada um seria uma série): ele está no [`ApiContext::statements`](crate::ApiContext::statements)
/// e na tabela `aylis_api_statements`.
pub(crate) fn databases<'a>(pools: impl Iterator<Item = &'a DbPool>) -> String {
    let pools: Vec<&DbPool> = pools.collect();
    let mut out = String::new();
    if pools.is_empty() {
        return out;
    }
    let stats: Vec<DbPoolStats> = pools.iter().map(|p| p.stats()).collect();
    let _ = writeln!(out, "# HELP aylis_db_connections Conexões do pool\n# TYPE aylis_db_connections gauge");
    for s in &stats {
        for (state, n) in [("used", s.open.saturating_sub(s.idle)), ("idle", s.idle), ("waiting", s.waiting), ("limit", s.size)] {
            let _ = writeln!(out, "aylis_db_connections{{database=\"{}\",state=\"{state}\"}} {n}", label(&s.database));
        }
    }
    let mut family = |name: &str, help: &str, value: fn(&DbPoolStats) -> f64| {
        let _ = writeln!(out, "# HELP {name} {help}\n# TYPE {name} counter");
        for s in &stats {
            let _ = writeln!(out, "{name}{{database=\"{}\"}} {}", label(&s.database), value(s));
        }
    };
    family("aylis_db_wait_seconds_total", "Tempo à espera de uma conexão livre", |s| s.wait_ms / 1000.0);
    family("aylis_db_wait_timeouts_total", "Quem desistiu de esperar uma conexão", |s| s.timeouts as f64);
    family("aylis_db_commits_total", "Transações confirmadas", |s| s.commits as f64);
    family("aylis_db_rollbacks_total", "Transações desfeitas", |s| s.rollbacks as f64);
    let mut routes: BTreeMap<(String, String), DbStatement> = BTreeMap::new();
    for s in pools.iter().flat_map(|p| p.statements()) {
        let r = routes.entry((s.database, s.source)).or_default();
        r.count += s.count;
        r.errors += s.errors;
        r.rows += s.rows;
        r.total_ms += s.total_ms;
    }
    let mut family = |name: &str, help: &str, value: fn(&DbStatement) -> f64| {
        let _ = writeln!(out, "# HELP {name} {help}\n# TYPE {name} counter");
        for ((database, route), r) in &routes {
            let _ = writeln!(out, "{name}{{database=\"{}\",route=\"{}\"}} {}", label(database), label(route), value(r));
        }
    };
    family("aylis_db_statements_total", "Comandos no banco", |r| r.count as f64);
    family("aylis_db_statement_errors_total", "Comandos que falharam", |r| r.errors as f64);
    family("aylis_db_rows_total", "Linhas lidas ou mudadas", |r| r.rows as f64);
    family("aylis_db_statement_seconds_total", "Tempo dos comandos", |r| r.total_ms / 1000.0);
    out
}

/// Um valor de rótulo do Prometheus.
pub(crate) fn label(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_totals_the_minute_and_the_text() {
        let m = Metrics::default();
        let c = m.route("GET /a");
        c.start().done(200, 4_000);
        c.start().done(404, 30_000);
        assert_eq!(m.since_last(Reader::Database).len(), 1);
        assert!(m.since_last(Reader::Database).is_empty(), "nada novo");
        c.start().done(500, 20_000_000);
        let running = c.start();
        let minute = &m.since_last(Reader::Database)[0];
        assert_eq!((minute.requests, minute.failed, minute.refused, minute.max_ms), (1, 1, 0, 20_000.0));
        assert_eq!(minute.times.iter().sum::<u64>(), 1);
        let all = &m.all()[0];
        assert_eq!((all.requests, all.refused, all.failed), (3, 1, 1));
        assert_eq!((all.percentile_ms(0.3), all.percentile_ms(0.6), all.percentile_ms(1.0)), (5.0, 50.0, 20_000.0));
        let text = m.prometheus();
        for line in [
            "aylis_api_requests_total{route=\"GET /a\",result=\"ok\"} 1",
            "aylis_api_request_seconds_bucket{route=\"GET /a\",le=\"0.005\"} 1",
            "aylis_api_request_seconds_bucket{route=\"GET /a\",le=\"+Inf\"} 3",
            "aylis_api_requests_running{route=\"GET /a\"} 1",
        ] {
            assert!(text.lines().any(|l| l == line), "{line}\n{text}");
        }
        drop(running);
        assert!(m.prometheus().contains("aylis_api_requests_running{route=\"GET /a\"} 0"));
    }
}
