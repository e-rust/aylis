//! O SQLite: um arquivo, sem servidor. Serve para um programa só; várias máquinas pedem outro banco.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aylis_core::Date;
use aylis_core::providers::{DbConnection, DbDialect, DbDriver, DbError, DbErrorKind, DbPlaceholder, DbRows, DbSettings, DbStep, DbValue};
use rusqlite::functions::FunctionFlags;
use rusqlite::types::{Value, ValueRef};
use rusqlite::{Connection as Conn, Error, ErrorCode, OpenFlags, params_from_iter};

/// Quantos passos do SQLite entre uma conferida do prazo e outra.
const STEPS: i32 = 1_000;
/// Quanto esperar por quem está gravando, se o comando não tem prazo.
const BUSY: Duration = Duration::from_secs(30);

pub(crate) struct Sqlite;

/// Um arquivo do próprio programa (as estatísticas, um cache), sem um `Database`. `name`: como ele
/// aparece nas mensagens.
pub fn sqlite_file(path: &Path, name: &str, size: u32) -> crate::DbPool {
    let target = DbSettings { database: path.to_string_lossy().into_owned(), ..Default::default() };
    crate::DbPool::new(Arc::new(Sqlite), target, crate::DbPoolSettings { name: name.to_string(), size, log: crate::DbLog::Off, ..Default::default() })
}

impl DbDriver for Sqlite {
    fn dialect(&self) -> DbDialect {
        DbDialect { name: "sqlite", placeholder: DbPlaceholder::Question, null_in_text: false, backslash_escapes: false, error_ends_transaction: false }
    }

    fn connect(&self, s: &DbSettings) -> Result<Box<dyn DbConnection>, DbError> {
        let path = place(&s.database).map_err(|m| DbError::new(DbErrorKind::Connection, m))?;
        let failed = |e: Error| DbError { kind: DbErrorKind::Connection, ..error(&e) };
        let mut conn = Conn::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE | OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(failed)?;
        conn.busy_timeout(if s.statement_timeout.is_zero() { BUSY } else { s.statement_timeout }).map_err(failed)?;
        // Com o WAL, quem lê não espera quem grava. As chaves estrangeiras nascem desligadas no SQLite.
        // Na criação do arquivo, dois programas trocando o modo juntos recebem "ocupado" sem esperar.
        let began = Instant::now();
        while let Err(e) = conn.query_row("pragma journal_mode = wal", [], |_| Ok(())) {
            if error(&e).kind != DbErrorKind::Conflict || began.elapsed() > Duration::from_secs(5) {
                return Err(failed(e));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        conn.execute_batch("pragma foreign_keys = on").map_err(failed)?;
        let session: Session = Arc::default();
        let read = session.clone();
        // O SQLite não tem variável de sessão: as triggers leem por esta função.
        conn.create_scalar_function("aylis_session", 1, FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_INNOCUOUS, move |c| {
            let name: String = c.get(0)?;
            Ok(read.lock().unwrap_or_else(|e| e.into_inner()).get(&name).cloned())
        })
        .map_err(failed)?;
        let deadline: Arc<Mutex<Option<Instant>>> = Arc::default();
        if !s.statement_timeout.is_zero() {
            let until = deadline.clone();
            conn.progress_handler(STEPS, Some(move || until.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| Instant::now() > t))).map_err(failed)?;
        }
        Ok(Box::new(Connection { conn, session, deadline, limit: s.statement_timeout, closed: false }))
    }
}

/// O caminho do arquivo: um relativo é ao lado do executável, e não da pasta de onde ele foi aberto
/// (a de um serviço do Windows é a do sistema).
fn place(text: &str) -> Result<PathBuf, String> {
    let text = text.trim();
    if text.is_empty() || text.starts_with(':') {
        return Err("diga o arquivo do banco no database (dados/loja.db)".into());
    }
    let path = Path::new(text);
    if path.is_absolute() {
        return Ok(path.into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(exe.parent().unwrap_or(Path::new(".")).join(path))
}

type Session = Arc<Mutex<HashMap<String, String>>>;

struct Connection {
    conn: Conn,
    session: Session,
    /// Até quando o comando em execução pode ir.
    deadline: Arc<Mutex<Option<Instant>>>,
    limit: Duration,
    closed: bool,
}

impl Connection {
    /// Roda com o prazo do comando.
    fn timed<T>(&mut self, job: impl FnOnce(&Conn) -> Result<T, Error>) -> Result<T, DbError> {
        let set = |t| *self.deadline.lock().unwrap_or_else(|e| e.into_inner()) = t;
        if !self.limit.is_zero() {
            set(Some(Instant::now() + self.limit));
        }
        let result = job(&self.conn);
        set(None);
        result.map_err(|e| {
            let e = error(&e);
            self.closed |= e.kind == DbErrorKind::Connection;
            e
        })
    }
}

impl DbConnection for Connection {
    fn run(&mut self, sql: &str, params: &[DbValue], rows: Option<&mut dyn DbRows>) -> Result<u64, DbError> {
        let values = params.iter().map(to_bank).collect::<Result<Vec<_>, _>>()?;
        self.timed(|conn| {
            let mut statement = conn.prepare_cached(sql)?;
            let before = conn.total_changes();
            let kinds: Vec<Kind> = statement.columns().map(|c| Kind::of(c.decl_type())).collect();
            let names: Vec<String> = statement.column_names().into_iter().map(str::to_string).collect();
            let mut read = 0;
            let mut found = statement.query(params_from_iter(values))?;
            match rows {
                None => while found.next()?.is_some() {},
                Some(rows) => {
                    if !names.is_empty() {
                        rows.columns(names);
                    }
                    while let Some(row) = found.next()? {
                        read += 1;
                        let values = kinds.iter().enumerate().map(|(i, k)| Ok(k.read(row.get_ref(i)?))).collect::<Result<Vec<_>, Error>>()?;
                        if !rows.row(values) {
                            break;
                        }
                    }
                    if !kinds.is_empty() {
                        return Ok(read);
                    }
                }
            }
            // O `changes` continua com a conta do comando anterior num que não grava.
            Ok(if conn.total_changes() == before { 0 } else { conn.changes() })
        })
    }

    fn script(&mut self, sql: &str) -> Result<(), DbError> {
        self.timed(|conn| conn.execute_batch(sql))
    }

    fn set_session(&mut self, values: &[(String, String)]) -> Result<(), DbError> {
        *self.session.lock().unwrap_or_else(|e| e.into_inner()) = values.iter().cloned().collect();
        Ok(())
    }

    fn step(&mut self, step: DbStep) -> Result<(), DbError> {
        let sql = match step {
            // Já reserva a gravação: quem lê e depois grava não perde a vez no meio. Toda transação do
            // SQLite é `serializable`.
            DbStep::Begin(_) => "begin immediate".to_string(),
            DbStep::Commit => "commit".into(),
            // Sem transação aberta, o `rollback` é um erro.
            DbStep::Rollback if self.conn.is_autocommit() => return Ok(()),
            DbStep::Rollback => "rollback".into(),
            DbStep::Save(n) => format!("savepoint aylis_{n}"),
            DbStep::RollbackTo(n) => format!("rollback to aylis_{n}"),
            DbStep::Release(n) => format!("release aylis_{n}"),
        };
        self.timed(|conn| conn.execute_batch(&sql))
    }

    fn transaction_open(&mut self) -> bool {
        !self.conn.is_autocommit()
    }

    fn ping(&mut self) -> Result<(), DbError> {
        self.timed(|conn| conn.query_row("select 1", [], |_| Ok(())))
    }

    fn is_closed(&self) -> bool {
        self.closed
    }
}

fn error(e: &Error) -> DbError {
    let (code, message) = match e {
        Error::SqliteFailure(f, text) => (*f, text.clone().unwrap_or_else(|| f.to_string())),
        Error::SqlInputError { error, msg, .. } => (*error, msg.clone()),
        other => return DbError::new(DbErrorKind::Other, other.to_string()),
    };
    let kind = match code.extended_code.get() {
        // Única, chave primária e a chave interna.
        2067 | 1555 | 2579 => DbErrorKind::Duplicate,
        787 => DbErrorKind::ForeignKey,
        1811 => DbErrorKind::Raised,
        _ => match code.code {
            ErrorCode::ConstraintViolation | ErrorCode::TypeMismatch | ErrorCode::TooBig => DbErrorKind::Constraint,
            ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked => DbErrorKind::Conflict,
            ErrorCode::OperationInterrupted => DbErrorKind::Timeout,
            ErrorCode::CannotOpen | ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt | ErrorCode::SystemIoFailure => DbErrorKind::Connection,
            _ => DbErrorKind::Other,
        },
    };
    DbError::new(kind, message).with_code(code.extended_code.to_string())
}

/// A data e a hora como o `datetime()` do SQLite escreve, para as comparações de texto valerem.
fn stamp(text: &str) -> String {
    let text = text.trim_end_matches(['Z', 'z']).replacen('T', " ", 1);
    part(&text).to_string()
}

/// Sem os zeros do fim dos segundos.
fn part(text: &str) -> &str {
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { text }
}

fn to_bank(v: &DbValue) -> Result<Value, DbError> {
    Ok(match v {
        DbValue::Null => Value::Null,
        DbValue::Bool(b) => Value::Integer(i64::from(*b)),
        DbValue::Int(i) => Value::Integer(*i),
        DbValue::Float(f) if f.is_nan() => return Err(DbError::new(DbErrorKind::Other, "o SQLite não guarda NaN")),
        DbValue::Float(f) => Value::Real(*f),
        DbValue::Bytes(b) => Value::Blob(b.clone()),
        DbValue::Date(d) => Value::Text(d.to_string()),
        DbValue::DateTime(s) => Value::Text(stamp(s)),
        DbValue::Time(s) => Value::Text(part(s).to_string()),
        DbValue::Decimal(s) | DbValue::Text(s) | DbValue::Json(s) => Value::Text(s.clone()),
        DbValue::List(_) => return Err(DbError::new(DbErrorKind::Other, "uma lista num parâmetro só")),
    })
}

/// O que a coluna guarda. O SQLite só tem cinco tipos: o resto vem de como ela foi declarada.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Native,
    Bool,
    Date,
    Time,
    DateTime,
    Json,
    /// Com as casas do `decimal(10,2)`.
    Decimal(Option<usize>),
}

impl Kind {
    fn of(declared: Option<&str>) -> Self {
        let text = declared.unwrap_or_default().to_ascii_lowercase();
        let (name, rest) = text.split_once('(').unwrap_or((&text, ""));
        match name.trim() {
            "bool" | "boolean" => Kind::Bool,
            "date" => Kind::Date,
            "time" => Kind::Time,
            "datetime" | "timestamp" => Kind::DateTime,
            "json" => Kind::Json,
            "decimal" | "numeric" | "money" => Kind::Decimal(rest.split_once(',').and_then(|(_, s)| s.trim_end_matches(')').trim().parse().ok())),
            _ => Kind::Native,
        }
    }

    fn read(self, v: ValueRef<'_>) -> DbValue {
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        match (self, v) {
            (_, ValueRef::Null) => DbValue::Null,
            (_, ValueRef::Blob(b)) => DbValue::Bytes(b.to_vec()),
            (Kind::Bool, ValueRef::Integer(i @ (0 | 1))) => DbValue::Bool(i == 1),
            (Kind::Decimal(places), ValueRef::Integer(i)) => DbValue::Decimal(match places {
                Some(p) if p > 0 => format!("{i}.{}", "0".repeat(p)),
                _ => i.to_string(),
            }),
            (Kind::Decimal(places), ValueRef::Real(f)) => DbValue::Decimal(places.map_or_else(|| f.to_string(), |p| format!("{f:.p$}"))),
            (Kind::Decimal(_), ValueRef::Text(b)) => DbValue::Decimal(text(b)),
            (Kind::Date, ValueRef::Text(b)) => Date::parse_iso(&text(b)).map_or_else(|| DbValue::Text(text(b)), DbValue::Date),
            (Kind::Time, ValueRef::Text(b)) => DbValue::Time(text(b)),
            (Kind::DateTime, ValueRef::Text(b)) => DbValue::DateTime(text(b).replacen(' ', "T", 1)),
            (Kind::Json, ValueRef::Text(b)) => DbValue::Json(text(b)),
            (_, ValueRef::Integer(i)) => DbValue::Int(i),
            (_, ValueRef::Real(f)) => DbValue::Float(f),
            (_, ValueRef::Text(b)) => DbValue::Text(text(b)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_declared_type_says_what_it_is() {
        assert_eq!(Kind::of(Some("DECIMAL(10, 2)")), Kind::Decimal(Some(2)));
        assert_eq!((Kind::of(Some("varchar(20)")), Kind::of(None), Kind::of(Some("Boolean"))), (Kind::Native, Kind::Native, Kind::Bool));
        assert_eq!(Kind::Decimal(Some(2)).read(ValueRef::Real(0.1 + 0.2)), DbValue::Decimal("0.30".into()));
        assert_eq!((stamp("2026-12-16T10:00:00.000"), stamp("2026-12-16T10:00:00.120Z"), part("10:00:00")), ("2026-12-16 10:00:00".into(), "2026-12-16 10:00:00.12".into(), "10:00:00"));
    }
}
