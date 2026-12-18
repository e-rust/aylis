//! O histórico das estatísticas: um arquivo SQLite da própria API (`stats_file`), com os números de
//! cada rota de 10 em 10 segundos, os comandos dos bancos e as últimas chamadas de cada rota.
//!
//! Atender um pedido só põe uma linha numa fila na memória; quem grava é uma thread, uma vez a cada
//! [`SLOT`]. Com o disco cheio ou o arquivo com defeito, a API continua e tenta de novo.

use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::{Duration, Instant};

use aylis_db::{Db, DbError, DbPool, DbRow, DbStatement, DbWatch, ToDb};
use serde_json::{Value, json};

use crate::metrics::{ApiMetric, Metrics, Reader, TIME_BUCKETS, now_ms};

/// O menor agrupamento, em segundos.
const SLOT: i64 = 10;
/// Por quanto tempo ficam os números de 10 em 10 segundos; depois, só os de minuto.
const FINE: i64 = 2 * 24 * 3600;
/// O maior período que se lê de 10 em 10 segundos.
const FINE_MINUTES: u32 = 24 * 60;
/// O agrupamento dos comandos dos bancos, em segundos.
const STATEMENT_SLOT: i64 = 600;
/// Os agrupamentos que a página pode pedir.
const STEPS: [i64; 6] = [SLOT, 60, 300, 900, 1800, 3600];
/// As chamadas à espera de serem gravadas; num pico maior, as mais velhas se perdem (os números não).
const WAITING_CALLS: usize = 20_000;
/// Os grupos à espera com o arquivo sem gravar (10 minutos).
const WAITING_SLOTS: usize = 60;
/// De quantas em quantas voltas sai o que venceu (10 minutos).
const CLEAN_EVERY: u32 = 60;
/// As chamadas de uma página da lista.
const CALLS: usize = 500;
/// Os comandos que um período mostra: os que mais tomaram tempo.
const STATEMENTS: usize = 200;
/// O tamanho máximo do caminho e do usuário guardados.
const TEXT: usize = 300;

const SUMS: [&str; 9] = ["requests", "refused", "failed", "cached", "total_us", "bytes_in", "bytes_out", "messages_in", "messages_out"];

/// Uma chamada atendida.
struct Call {
    /// Quando chegou, em milissegundos desde 1970.
    moment: i64,
    route: Arc<str>,
    method: String,
    path: String,
    ip: IpAddr,
    /// Quem se identificou; vazio: ninguém.
    user: String,
    status: u16,
    us: u64,
    bytes_in: u64,
    bytes_out: u64,
}

/// Uma chamada em andamento. Vai para a fila quando o último que a usa a solta: num arquivo, no fim do
/// envio, e numa conexão que fica aberta, quando ela fecha.
pub(crate) struct Trace {
    history: Arc<History>,
    started: Instant,
    moment: i64,
    pub bytes_in: AtomicU64,
    pub bytes_out: AtomicU64,
    /// O que só se sabe ao responder; sem ele, a chamada não é guardada.
    known: Mutex<Option<Call>>,
}

impl Trace {
    pub fn start(history: &Arc<History>) -> Option<Arc<Trace>> {
        (history.keep > 0).then(|| Arc::new(Trace { history: history.clone(), started: Instant::now(), moment: now_ms(), bytes_in: AtomicU64::new(0), bytes_out: AtomicU64::new(0), known: Mutex::default() }))
    }

    /// O que se sabe com a resposta pronta; o tempo e os bytes vêm no fim.
    pub fn answered(&self, route: Arc<str>, method: &str, path: &str, ip: IpAddr, user: &str, status: u16) {
        let cut = |t: &str| t.chars().take(TEXT).collect::<String>();
        *lock(&self.known) = Some(Call { moment: self.moment, route, method: method.to_string(), path: cut(path), ip, user: cut(user), status, us: 0, bytes_in: 0, bytes_out: 0 });
    }
}

impl Drop for Trace {
    fn drop(&mut self) {
        let Some(mut call) = self.known.get_mut().unwrap_or_else(|e| e.into_inner()).take() else { return };
        call.us = u64::try_from(self.started.elapsed().as_micros()).unwrap_or(u64::MAX);
        (call.bytes_in, call.bytes_out) = (self.bytes_in.load(Relaxed), self.bytes_out.load(Relaxed));
        self.history.push(call);
    }
}

/// O que uma volta da thread grava.
struct Slot {
    moment: i64,
    routes: Vec<ApiMetric>,
    statements: Vec<DbStatement>,
}

/// O que se pede do histórico.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Period {
    minutes: u32,
    /// De quantos em quantos segundos.
    step: i64,
}

pub(crate) struct History {
    pool: DbPool,
    /// Por quantos dias guardar.
    pub days: u32,
    /// As últimas chamadas guardadas de cada rota.
    pub keep: u32,
    metrics: Arc<Metrics>,
    /// Os comandos de cada banco do app.
    watches: Vec<DbWatch>,
    calls: Mutex<VecDeque<Call>>,
    /// As chamadas que não couberam na fila.
    lost: AtomicU64,
    /// Quem grava, um por vez: o que espera e o número de cada nome.
    writer: Mutex<Writer>,
}

#[derive(Default)]
struct Writer {
    slots: VecDeque<Slot>,
    routes: HashMap<String, i64>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// O arquivo: um caminho relativo é ao lado do executável; vazio, `data/<programa>-stats.db`.
pub(crate) fn place(text: &str) -> Result<PathBuf, String> {
    let text = text.trim();
    let path = if text.is_empty() { PathBuf::from(format!("data/{}-stats.db", crate::server::program())) } else { PathBuf::from(text) };
    if path.is_absolute() {
        return Ok(path);
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(exe.parent().unwrap_or(Path::new(".")).join(path))
}

/// As colunas das faixas de tempo.
fn times() -> Vec<String> {
    (0..=TIME_BUCKETS.len()).map(|i| format!("t{i}")).collect()
}

fn tables() -> String {
    let columns: String = SUMS.iter().map(|n| n.to_string()).chain(times()).map(|n| format!(", {n} integer not null")).collect();
    let numbers = |name: &str| format!("create table if not exists {name} (moment integer not null, route integer not null{columns}, max_us integer not null, primary key (moment, route)) without rowid;\n");
    format!(
        "create table if not exists routes (id integer primary key, name text not null unique);\n{}{}\
         create table if not exists statement_texts (id integer primary key, database text not null, source text not null, sql text not null, unique (database, source, sql));\n\
         create table if not exists statements (moment integer not null, statement integer not null, runs integer not null, errors integer not null, row_total integer not null, total_us integer not null, max_us integer not null, primary key (moment, statement)) without rowid;\n\
         create table if not exists calls (id integer primary key autoincrement, moment integer not null, route integer not null, method text not null, path text not null, ip text not null, user text not null, status integer not null, us integer not null, bytes_in integer not null, bytes_out integer not null);\n\
         create index if not exists calls_route on calls (route, id);\n\
         create index if not exists calls_moment on calls (moment);\n\
         pragma user_version = 1;",
        numbers("seconds"),
        numbers("minutes"),
    )
}

/// Soma a linha na que já existe (o programa reiniciado no mesmo grupo, ou outra cópia dele).
fn upsert(table: &str) -> String {
    let sums: Vec<String> = SUMS.iter().map(|n| n.to_string()).chain(times()).collect();
    let values: Vec<String> = sums.iter().map(|n| format!(":{n}")).collect();
    let add: Vec<String> = sums.iter().map(|n| format!("{n} = {n} + excluded.{n}")).collect();
    format!(
        "insert into {table} (moment, route, {}, max_us) values (:moment, :route, {}, :max_us) on conflict (moment, route) do update set {}, max_us = max(max_us, excluded.max_us)",
        sums.join(", "),
        values.join(", "),
        add.join(", ")
    )
}

impl History {
    /// Abre (ou cria) o arquivo.
    pub fn open(file: &Path, days: u32, keep: u32, metrics: Arc<Metrics>, pools: &[DbPool]) -> Result<History, String> {
        let failed = |e: String| format!("o arquivo das estatísticas ({}) não abriu: {e}", file.display());
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|e| failed(e.to_string()))?;
        }
        let pool = aylis_db::sqlite_file(file, "estatísticas", 3);
        pool.connect().and_then(|db| db.script(&tables())).map_err(|e| failed(e.to_string()))?;
        Ok(History { pool, days, keep, metrics, watches: pools.iter().map(DbPool::watch).collect(), calls: Mutex::default(), lost: AtomicU64::new(0), writer: Mutex::default() })
    }

    fn push(&self, call: Call) {
        let mut calls = lock(&self.calls);
        if calls.len() >= WAITING_CALLS {
            calls.pop_front();
            self.lost.fetch_add(1, Relaxed);
        }
        calls.push_back(call);
    }

    /// Grava o que se juntou no grupo que começou em `moment` (segundos desde 1970).
    fn save(&self, moment: i64) -> Result<(), DbError> {
        let mut writer = lock(&self.writer);
        let slot = Slot { moment, routes: self.metrics.since_last(Reader::File), statements: self.watches.iter().flat_map(DbWatch::take).collect() };
        if !slot.routes.is_empty() || !slot.statements.is_empty() {
            writer.slots.push_back(slot);
        }
        if writer.slots.len() > WAITING_SLOTS {
            writer.slots.pop_front();
        }
        let db = self.pool.connect()?;
        while let Some(slot) = writer.slots.pop_front() {
            if let Err(e) = save_slot(&db, &mut writer.routes, &slot) {
                writer.slots.push_front(slot);
                return Err(e);
            }
        }
        self.save_calls(&db, &mut writer.routes)
    }

    fn save_calls(&self, db: &Db, routes: &mut HashMap<String, i64>) -> Result<(), DbError> {
        let calls = std::mem::take(&mut *lock(&self.calls));
        if calls.is_empty() {
            return Ok(());
        }
        // Só as que vão ficar: de trás para a frente, até o limite de cada rota.
        let mut count: HashMap<&str, u32> = HashMap::new();
        let mut kept: Vec<&Call> = Vec::new();
        for c in calls.iter().rev() {
            let n = count.entry(&c.route).or_default();
            *n += 1;
            if *n <= self.keep {
                kept.push(c);
            }
        }
        let mut known = routes.clone();
        db.transaction(|db| {
            for c in kept.iter().rev() {
                let (route, ip, status) = (route_id(db, &mut known, &c.route)?, c.ip.to_string(), i64::from(c.status));
                db.execute(
                    "insert into calls (moment, route, method, path, ip, user, status, us, bytes_in, bytes_out) values (:moment, :route, :method, :path, :ip, :user, :status, :us, :in, :out)",
                    &[("moment", &c.moment), ("route", &route), ("method", &c.method), ("path", &c.path), ("ip", &ip), ("user", &c.user), ("status", &status), ("us", &c.us), ("in", &c.bytes_in), ("out", &c.bytes_out)],
                )?;
            }
            for name in count.keys() {
                let route = route_id(db, &mut known, name)?;
                db.execute("delete from calls where route = :route and id <= (select id from calls where route = :route order by id desc limit 1 offset :keep)", &[("route", &route), ("keep", &self.keep)])?;
            }
            Ok::<_, DbError>(())
        })?;
        *routes = known;
        Ok(())
    }

    /// Tira o que passou do prazo.
    fn clean(&self, now: i64) -> Result<(), DbError> {
        let old = now - i64::from(self.days) * 24 * 3600;
        let db = self.pool.connect()?;
        db.execute("delete from seconds where moment < :old", &[("old", &old.max(now - FINE))])?;
        for table in ["minutes", "statements"] {
            db.execute(&format!("delete from {table} where moment < :old"), &[("old", &old)])?;
        }
        db.execute("delete from statement_texts where id not in (select statement from statements)", &[])?;
        db.execute("delete from calls where moment < :old", &[("old", &(old * 1000))]).map(|_| ())
    }

    /// O período pedido, se ele existe: dentro do que se guarda e num agrupamento conhecido.
    pub fn period(&self, minutes: &str, step: &str) -> Option<Period> {
        let minutes = minutes.parse::<u32>().ok().filter(|m| *m > 0 && *m <= self.days.saturating_mul(24 * 60))?;
        let step = step.parse::<i64>().ok().filter(|s| STEPS.contains(s) && (*s >= 60 || minutes <= FINE_MINUTES))?;
        Some(Period { minutes, step })
    }

    /// Os números de um período que termina em `now` (segundos desde 1970): a evolução, com os vazios,
    /// e os totais por rota e por comando.
    pub fn read(&self, period: Period, now: i64) -> Result<Value, DbError> {
        let Period { minutes, step } = period;
        let table = if step < 60 { "seconds" } else { "minutes" };
        let end = now.div_euclid(step) * step + step;
        let count = (i64::from(minutes) * 60).div_euclid(step).max(1);
        let from = end - count * step;
        let sums: String = SUMS.iter().map(|n| n.to_string()).chain(times()).map(|n| format!(", sum({n}) as {n}")).collect();
        let db = self.pool.connect()?;
        let columns = ["requests", "refused", "failed", "total_us", "bytes_in", "bytes_out"];
        let mut points: Vec<Vec<i64>> = vec![vec![0; count as usize]; columns.len()];
        for row in db.query(&format!("select moment - moment % :step as slot{sums} from {table} where moment >= :from and moment < :end group by 1"), &[("step", &step), ("from", &from), ("end", &end)])? {
            let Some(i) = usize::try_from((row.get::<i64>("slot")? - from).div_euclid(step)).ok().filter(|i| *i < count as usize) else { continue };
            for (list, name) in points.iter_mut().zip(columns) {
                list[i] = row.get(name)?;
            }
        }
        let route = |r: &DbRow| -> Result<Value, DbError> {
            let n = |name: &str| r.get::<i64>(name);
            Ok(json!({
                "route": r.get::<String>("name")?, "requests": n("requests")?, "refused": n("refused")?, "failed": n("failed")?, "cached": n("cached")?,
                "total_ms": ms(n("total_us")?), "max_ms": ms(n("max_us")?), "bytes_in": n("bytes_in")?, "bytes_out": n("bytes_out")?,
                "messages_in": n("messages_in")?, "messages_out": n("messages_out")?,
                "times": times().iter().map(|t| n(t)).collect::<Result<Vec<_>, _>>()?,
            }))
        };
        let routes = db.query(&format!("select r.name{sums}, max(max_us) as max_us from {table} join routes r on r.id = route where moment >= :from and moment < :end group by r.name"), &[("from", &from), ("end", &end)])?;
        let statement = |r: &DbRow| -> Result<Value, DbError> {
            let (text, n) = (|name: &str| r.get::<String>(name), |name: &str| r.get::<i64>(name));
            Ok(json!({ "database": text("database")?, "source": text("source")?, "sql": text("sql")?, "count": n("runs")?, "errors": n("errors")?, "rows": n("row_total")?, "total_ms": ms(n("total_us")?), "max_ms": ms(n("max_us")?) }))
        };
        let statements = db.query(
            "select t.database, t.source, t.sql, sum(runs) as runs, sum(errors) as errors, sum(row_total) as row_total, sum(total_us) as total_us, max(max_us) as max_us \
             from statements join statement_texts t on t.id = statement where moment >= :from and moment < :end group by t.id order by sum(total_us) desc limit :limit",
            &[("from", &(from - from.rem_euclid(STATEMENT_SLOT))), ("end", &end), ("limit", &(STATEMENTS as i64))],
        )?;
        let points: serde_json::Map<String, Value> = columns.iter().zip(points).map(|(name, list)| (name.to_string(), list.into())).collect();
        Ok(json!({
            "minutes": minutes, "step": step, "from": from, "points": points,
            "routes": routes.iter().map(route).collect::<Result<Vec<_>, _>>()?,
            "statements": statements.iter().map(statement).collect::<Result<Vec<_>, _>>()?,
        }))
    }

    /// As chamadas de uma rota, das últimas às primeiras, também as de agora. `before`: só as de antes
    /// desta.
    pub fn calls(&self, route: &str, before: Option<i64>) -> Result<Value, DbError> {
        let db = self.pool.connect()?;
        self.save_calls(&db, &mut lock(&self.writer).routes)?;
        let rows = db.query(
            "select c.* from calls c join routes r on r.id = c.route where r.name = :route and c.id < :before order by c.id desc limit :limit",
            &[("route", &route), ("before", &before.unwrap_or(i64::MAX)), ("limit", &(CALLS as i64 + 1))],
        )?;
        let call = |r: &DbRow| -> Result<Value, DbError> {
            let (text, n) = (|name: &str| r.get::<String>(name), |name: &str| r.get::<i64>(name));
            Ok(json!({
                "id": n("id")?, "moment": n("moment")?, "method": text("method")?, "path": text("path")?, "ip": text("ip")?, "user": text("user")?,
                "status": n("status")?, "ms": ms(n("us")?), "bytes_in": n("bytes_in")?, "bytes_out": n("bytes_out")?,
            }))
        };
        Ok(json!({ "route": route, "calls": rows.iter().take(CALLS).map(call).collect::<Result<Vec<_>, _>>()?, "more": rows.len() > CALLS, "lost": self.lost.load(Relaxed) }))
    }
}

/// Grava um grupo, inteiro ou nada. Um nome criado numa transação desfeita não fica no mapa.
fn save_slot(db: &Db, routes: &mut HashMap<String, i64>, slot: &Slot) -> Result<(), DbError> {
    let mut known = routes.clone();
    db.transaction(|db| {
        let (fine, coarse, names, zero) = (upsert("seconds"), upsert("minutes"), times(), 0u64);
        for m in &slot.routes {
            let route = route_id(db, &mut known, &m.route)?;
            let (total, max) = (us(m.total_ms), us(m.max_ms));
            for (sql, moment) in [(&fine, slot.moment), (&coarse, slot.moment - slot.moment.rem_euclid(60))] {
                let sums: [&dyn ToDb; 9] = [&m.requests, &m.refused, &m.failed, &m.cached, &total, &m.bytes_in, &m.bytes_out, &m.messages_in, &m.messages_out];
                let mut params: Vec<(&str, &dyn ToDb)> = vec![("moment", &moment), ("route", &route), ("max_us", &max)];
                params.extend(SUMS.into_iter().zip(sums));
                params.extend(names.iter().enumerate().map(|(i, name)| (name.as_str(), m.times.get(i).unwrap_or(&zero) as &dyn ToDb)));
                db.execute(sql, &params)?;
            }
        }
        let moment = slot.moment - slot.moment.rem_euclid(STATEMENT_SLOT);
        for s in &slot.statements {
            let text: &[(&str, &dyn ToDb)] = &[("database", &s.database), ("source", &s.source), ("sql", &s.sql)];
            db.execute("insert into statement_texts (database, source, sql) values (:database, :source, :sql) on conflict do nothing", text)?;
            let id: i64 = db.value("select id from statement_texts where database = :database and source = :source and sql = :sql", text)?;
            db.execute(
                "insert into statements (moment, statement, runs, errors, row_total, total_us, max_us) values (:moment, :id, :runs, :errors, :rows, :total, :max) \
                 on conflict (moment, statement) do update set runs = runs + excluded.runs, errors = errors + excluded.errors, row_total = row_total + excluded.row_total, total_us = total_us + excluded.total_us, max_us = max(max_us, excluded.max_us)",
                &[("moment", &moment), ("id", &id), ("runs", &s.count), ("errors", &s.errors), ("rows", &s.rows), ("total", &us(s.total_ms)), ("max", &us(s.max_ms))],
            )?;
        }
        Ok::<_, DbError>(())
    })?;
    *routes = known;
    Ok(())
}

fn ms(us: i64) -> f64 {
    us as f64 / 1000.0
}

fn us(ms: f64) -> i64 {
    (ms * 1000.0).round() as i64
}

fn route_id(db: &Db, known: &mut HashMap<String, i64>, name: &str) -> Result<i64, DbError> {
    if let Some(id) = known.get(name) {
        return Ok(*id);
    }
    db.execute("insert into routes (name) values (:name) on conflict do nothing", &[("name", &name)])?;
    let id = db.value("select id from routes where name = :name", &[("name", &name)])?;
    known.insert(name.to_string(), id);
    Ok(id)
}

/// A thread que grava; soltar grava o resto e termina.
pub(crate) struct Writing {
    stop: Option<mpsc::Sender<()>>,
    done: mpsc::Receiver<()>,
}

impl Writing {
    pub fn start(history: Arc<History>) -> std::io::Result<Writing> {
        let (stop, stopped) = mpsc::channel::<()>();
        let (finished, done) = mpsc::channel();
        std::thread::Builder::new().name("aylis-api-stats".into()).spawn(move || {
            run(&history, &stopped);
            let _ = finished.send(());
        })?;
        Ok(Writing { stop: Some(stop), done })
    }
}

impl Drop for Writing {
    fn drop(&mut self) {
        self.stop = None;
        let _ = self.done.recv_timeout(Duration::from_secs(5));
    }
}

fn run(history: &History, stopped: &mpsc::Receiver<()>) {
    let mut told = false;
    for turn in 0u32.. {
        if turn % CLEAN_EVERY == 0
            && let Err(e) = history.clean(now_ms() / 1000)
        {
            aylis_core::stderr_line!("API: as estatísticas velhas não saíram: {e}");
        }
        // Até o fim do grupo de agora, pelo relógio: os de um minuto são sempre seis.
        let slot = now_ms().div_euclid(SLOT * 1000);
        let left = (slot + 1) * SLOT * 1000 - now_ms();
        let end = stopped.recv_timeout(Duration::from_millis(left.max(1) as u64)) != Err(mpsc::RecvTimeoutError::Timeout);
        match history.save(slot * SLOT) {
            Ok(()) => told = false,
            Err(e) if !told => {
                told = true;
                aylis_core::stderr_line!("API: as estatísticas não foram gravadas (tento de novo a cada {SLOT} segundos): {e}");
            }
            Err(_) => {}
        }
        if end {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn folder(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("aylis-stats-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Folder(dir)
    }

    fn open(f: &Folder, days: u32, keep: u32) -> Arc<History> {
        Arc::new(History::open(&f.0.join("sub/stats.db"), days, keep, Arc::default(), &[]).unwrap())
    }

    fn attend(h: &Arc<History>, route: &str, status: u16, us: u64, bytes: u64) {
        let c = h.metrics.route(route);
        c.start().done(status, us);
        c.bytes_out.fetch_add(bytes, Relaxed);
        c.bytes_in.fetch_add(1, Relaxed);
        if let Some(t) = Trace::start(h) {
            t.bytes_out.fetch_add(bytes, Relaxed);
            t.answered(c.name.clone(), "GET", "/api/a", "10.0.0.7".parse().unwrap(), "ana", status);
        }
    }

    /// Uma hora redonda.
    const NOON: i64 = 1_800_000_000;

    #[test]
    fn the_numbers_of_each_group_and_of_the_period() {
        let f = folder("groups");
        let h = open(&f, 30, 100);
        for (moment, count) in [(NOON - 7200, 1), (NOON, 2), (NOON + 10, 3), (NOON + 60, 4)] {
            (0..count).for_each(|i| attend(&h, "GET /a", if i == 0 { 500 } else { 200 }, 4_000, 100));
            h.save(moment).unwrap();
        }
        let read = |minutes: &str, step: &str, now: i64| h.read(h.period(minutes, step).unwrap(), now).unwrap();
        let sum = |v: &Value, name: &str| v["points"][name].as_array().unwrap().iter().filter_map(Value::as_i64).sum::<i64>();

        let fine = read("60", "10", NOON + 65);
        let requests = fine["points"]["requests"].as_array().unwrap();
        assert_eq!((requests.len(), fine["from"].as_i64()), (360, Some(NOON + 70 - 3600)), "com os vazios");
        let at = |moment: i64| requests[((moment - fine["from"].as_i64().unwrap()) / 10) as usize].as_i64().unwrap();
        assert_eq!((at(NOON), at(NOON + 10), at(NOON + 20), at(NOON + 60)), (2, 3, 0, 4));
        assert_eq!((sum(&fine, "requests"), sum(&fine, "failed"), sum(&fine, "bytes_out"), sum(&fine, "bytes_in")), (9, 3, 900, 9));

        // Os mesmos pedidos, por minuto e por hora.
        for (step, minutes, all) in [("60", "60", 9), ("300", "60", 9), ("3600", "180", 10), ("60", "43200", 10)] {
            let found = read(minutes, step, NOON + 65);
            assert_eq!(sum(&found, "requests"), all, "{step} {minutes}");
            assert_eq!(found["points"]["requests"].as_array().unwrap().len() as i64, minutes.parse::<i64>().unwrap() * 60 / step.parse::<i64>().unwrap());
            let route = &found["routes"][0];
            assert_eq!((route["requests"].as_i64(), route["times"][0].as_i64(), route["max_ms"].as_f64(), route["route"].as_str()), (Some(all), Some(all), Some(4.0), Some("GET /a")));
        }
        // Um grupo gravado em duas vezes (o programa reiniciado) soma.
        attend(&h, "GET /a", 200, 9_000, 0);
        h.save(NOON + 60).unwrap();
        assert_eq!(read("60", "10", NOON + 65)["points"]["requests"].as_array().unwrap()[359].as_i64(), Some(5));

        for (minutes, step) in [("0", "60"), ("-1", "60"), ("x", "60"), ("60", "7"), ("60", "0"), ("1441", "10"), ("43201", "3600"), ("99999999999", "60")] {
            assert_eq!(h.period(minutes, step), None, "{minutes} {step}");
        }
    }

    #[test]
    fn the_calls_of_a_route_and_how_many_stay() {
        let f = folder("calls");
        let h = open(&f, 30, 5);
        (0..3).for_each(|_| attend(&h, "GET /a", 200, 1, 7));
        attend(&h, "GET /b", 404, 1, 0);
        // Sem esperar a gravação.
        let found = h.calls("GET /a", None).unwrap();
        let first = &found["calls"][0];
        assert_eq!((found["calls"].as_array().unwrap().len(), first["ip"].as_str(), first["user"].as_str(), first["status"].as_i64(), first["bytes_out"].as_i64()), (3, Some("10.0.0.7"), Some("ana"), Some(200), Some(7)));
        assert!(first["id"].as_i64() > found["calls"][1]["id"].as_i64(), "as últimas primeiro: {found}");
        let before = found["calls"][1]["id"].as_i64();
        assert_eq!(h.calls("GET /a", before).unwrap()["calls"].as_array().unwrap().len(), 1);
        for _ in 0..4 {
            (0..4).for_each(|_| attend(&h, "GET /a", 200, 1, 7));
            h.save(NOON).unwrap();
        }
        (0..9).for_each(|_| attend(&h, "GET /a", 200, 1, 7));
        assert_eq!(h.calls("GET /a", None).unwrap()["calls"].as_array().unwrap().len(), 5);
        assert_eq!(h.calls("GET /b", None).unwrap()["calls"].as_array().unwrap().len(), 1, "a rota cheia não tira as da outra");
        assert_eq!(h.calls("GET /' or 1=1 --", None).unwrap()["calls"], json!([]));
        // Um pico: as mais velhas se perdem.
        (0..WAITING_CALLS + 10).for_each(|_| attend(&h, "GET /c", 200, 1, 0));
        assert_eq!((lock(&h.calls).len(), h.lost.load(Relaxed)), (WAITING_CALLS, 10));
        let none = folder("none");
        assert!(Trace::start(&open(&none, 30, 0)).is_none(), "sem guardar as chamadas");
    }

    #[test]
    fn what_is_past_the_days_leaves() {
        let f = folder("days");
        let h = open(&f, 3, 10);
        let day = 24 * 3600;
        for moment in [NOON - 4 * day, NOON - 3 * day + 60, NOON - day, NOON] {
            attend(&h, "GET /a", 200, 1, 0);
            h.save(moment).unwrap();
        }
        let count = |h: &History, table: &str| h.pool.connect().unwrap().value::<i64>(&format!("select count(*) from {table}"), &[]).unwrap();
        // As chamadas têm a hora de verdade, e não a do teste.
        let now = now_ms() / 1000;
        h.clean(now + 2 * day).unwrap();
        assert_eq!(count(&h, "calls"), 4);
        h.clean(NOON).unwrap();
        assert_eq!((count(&h, "seconds"), count(&h, "minutes")), (2, 3), "os de 10 segundos ficam 2 dias");
        h.clean((now + 4 * day).max(NOON)).unwrap();
        assert_eq!(count(&h, "calls"), 0);
        // Reabrir continua de onde parou.
        drop(h);
        let h = open(&f, 3, 10);
        assert_eq!(h.read(h.period("4320", "3600").unwrap(), NOON).unwrap()["routes"][0]["requests"].as_i64(), Some(2));
    }
}
