//! O MySQL e o MariaDB.

use std::collections::HashMap;
use std::time::Duration;

use aylis_core::Date;
use aylis_core::providers::{DbConnection, DbDialect, DbDriver, DbError, DbErrorKind, DbPlaceholder, DbRows, DbSettings, DbStep, DbTls, DbValue};
use mysql::consts::{ColumnFlags, ColumnType};
use mysql::prelude::Queryable;
use mysql::{Column, Conn, Error, Opts, OptsBuilder, Params, SslOpts, Value};

use crate::tls;
use crate::value::{stamp_text, time_text};

/// O conjunto de caracteres das colunas de bytes.
const BINARY: u16 = 63;
/// "Este comando não pode ser preparado": vai pelo outro protocolo.
const NOT_PREPARABLE: u16 = 1295;

pub(crate) struct MySql;

impl DbDriver for MySql {
    fn dialect(&self) -> DbDialect {
        DbDialect { name: "mysql", placeholder: DbPlaceholder::Question, null_in_text: false, backslash_escapes: true, error_ends_transaction: false }
    }

    fn connect(&self, s: &DbSettings) -> Result<Box<dyn DbConnection>, DbError> {
        tls::install();
        let host = s.host.trim().trim_matches(['[', ']']);
        let ssl = match s.real_tls() {
            DbTls::Off => None,
            DbTls::Require => Some(SslOpts::default().with_danger_accept_invalid_certs(true).with_danger_skip_domain_validation(true)),
            _ if s.ca_file.is_empty() => Some(SslOpts::default()),
            _ => Some(SslOpts::default().with_root_cert_path(Some(std::path::PathBuf::from(&s.ca_file)))),
        };
        let limit = |t: Duration, more| (!t.is_zero()).then(|| t + more);
        let opts: Opts = OptsBuilder::new()
            .ip_or_hostname(Some(if host.is_empty() { "localhost" } else { host }))
            .tcp_port(if s.port == 0 { 3306 } else { s.port })
            .user(Some(&s.user))
            .pass(Some(&s.password))
            .db_name(Some(&s.database).filter(|d| !d.is_empty()))
            .prefer_socket(false)
            .ssl_opts(ssl)
            .tcp_keepalive_time_ms(Some(30_000))
            .tcp_connect_timeout(limit(s.connect_timeout, Duration::ZERO))
            // O banco só limita as consultas; para o resto, quem desiste é a conexão.
            .read_timeout(limit(s.statement_timeout, Duration::from_secs(1)))
            .write_timeout(limit(s.statement_timeout, Duration::from_secs(1)))
            .connect_attrs(Some(HashMap::from([("program_name".to_string(), s.application.clone())])))
            .into();
        let mut conn = Conn::new(opts.clone()).map_err(|e| DbError { kind: DbErrorKind::Connection, ..error(&e) })?;
        if !s.statement_timeout.is_zero() {
            let ms = s.statement_timeout.as_millis();
            // O MariaDB tem outro nome para o mesmo limite, e em segundos.
            let own = conn.query_drop(format!("set session max_execution_time = {ms}"));
            own.or_else(|_| conn.query_drop(format!("set session max_statement_time = {}", ms as f64 / 1000.0))).map_err(|e| error(&e))?;
        }
        Ok(Box::new(Connection { conn, opts, closed: false }))
    }
}

struct Connection {
    conn: Conn,
    opts: Opts,
    closed: bool,
}

impl Connection {
    fn failed(&mut self, e: Error) -> DbError {
        let e = error(&e);
        let lost = matches!(e.kind, DbErrorKind::Connection) || (e.kind == DbErrorKind::Timeout && e.code.is_empty());
        if lost && !self.closed {
            self.closed = true;
            if e.kind == DbErrorKind::Timeout {
                // Sem isto, o comando seguiria rodando no banco depois de dado como perdido.
                let id = self.conn.connection_id();
                let opts = OptsBuilder::from_opts(self.opts.clone()).read_timeout(Some(Duration::from_secs(5)));
                let _ = Conn::new(opts).and_then(|mut c| c.query_drop(format!("kill {id}")));
            }
        }
        e
    }
}

/// Entrega as linhas do primeiro resultado; o resto (uma procedure devolve vários) é lido e largado.
fn deliver<T: mysql::prelude::Protocol>(mut found: mysql::QueryResult<'_, '_, '_, T>, rows: &mut Option<&mut dyn DbRows>) -> Result<u64, Error> {
    let Some(rows) = rows else {
        let mut changed = 0;
        while let Some(mut set) = found.iter() {
            changed += set.affected_rows();
            set.try_for_each(|r| r.map(|_| ()))?;
        }
        return Ok(changed);
    };
    let mut read = 0;
    let mut first = true;
    while let Some(set) = found.iter() {
        let columns: Vec<Column> = set.columns().as_ref().to_vec();
        if first {
            rows.columns(columns.iter().map(|c| c.name_str().into_owned()).collect());
        }
        let mut more = first;
        for row in set {
            let row = row?;
            if more {
                read += 1;
                more = rows.row(row.unwrap().into_iter().zip(&columns).map(|(v, c)| from_bank(v, c)).collect());
            }
        }
        first = first && columns.is_empty();
    }
    Ok(read)
}

impl DbConnection for Connection {
    fn run(&mut self, sql: &str, params: &[DbValue], mut rows: Option<&mut dyn DbRows>) -> Result<u64, DbError> {
        let values = params.iter().map(to_bank).collect::<Result<Vec<_>, _>>()?;
        let params = if values.is_empty() { Params::Empty } else { Params::Positional(values) };
        let mut result = self.conn.exec_iter(sql, &params).and_then(|f| deliver(f, &mut rows));
        if matches!(&result, Err(Error::MySqlError(e)) if e.code == NOT_PREPARABLE) && matches!(params, Params::Empty) {
            result = self.conn.query_iter(sql).and_then(|f| deliver(f, &mut rows));
        }
        result.map_err(|e| self.failed(e))
    }

    fn script(&mut self, sql: &str) -> Result<(), DbError> {
        let result = self.conn.query_iter(sql).and_then(|f| deliver(f, &mut None));
        result.map(|_| ()).map_err(|e| self.failed(e))
    }

    fn set_session(&mut self, values: &[(String, String)]) -> Result<(), DbError> {
        if values.is_empty() {
            return Ok(());
        }
        let names: Vec<String> = values.iter().map(|(name, _)| format!("@`{}` = ?", name.replace('`', "``"))).collect();
        let values: Vec<DbValue> = values.iter().map(|(_, v)| DbValue::Text(v.clone())).collect();
        self.run(&format!("set {}", names.join(", ")), &values, None).map(|_| ())
    }

    fn step(&mut self, step: DbStep) -> Result<(), DbError> {
        let sql = match step {
            DbStep::Begin(level) => {
                // Vale só para a próxima transação.
                if let Some(l) = level.sql() {
                    self.conn.query_drop(format!("set transaction isolation level {l}")).map_err(|e| self.failed(e))?;
                }
                "start transaction".to_string()
            }
            DbStep::Commit => "commit".into(),
            DbStep::Rollback => "rollback".into(),
            DbStep::Save(n) => format!("savepoint aylis_{n}"),
            DbStep::RollbackTo(n) => format!("rollback to savepoint aylis_{n}"),
            DbStep::Release(n) => format!("release savepoint aylis_{n}"),
        };
        self.conn.query_drop(sql).map_err(|e| self.failed(e))
    }

    fn ping(&mut self) -> Result<(), DbError> {
        self.conn.ping().map_err(|e| self.failed(e))
    }

    fn is_closed(&self) -> bool {
        self.closed
    }
}

fn error(e: &Error) -> DbError {
    match e {
        Error::MySqlError(e) => {
            let kind = match e.code {
                1062 | 1586 => DbErrorKind::Duplicate,
                1216 | 1217 | 1451 | 1452 => DbErrorKind::ForeignKey,
                // Nulo, regra (do MySQL e do MariaDB), número que não cabe e texto longo demais.
                1048 | 1364 | 3819 | 4025 | 1264 | 1406 => DbErrorKind::Constraint,
                // Deadlock, espera por uma trava e linha mudada por outra transação.
                1213 | 1205 | 3572 | 1020 => DbErrorKind::Conflict,
                3024 | 1969 | 1317 => DbErrorKind::Timeout,
                1040 | 1053 | 1203 | 1927 | 2006 | 2013 | 4031 => DbErrorKind::Connection,
                1644 => DbErrorKind::Raised,
                _ if e.state == "45000" => DbErrorKind::Raised,
                _ => DbErrorKind::Other,
            };
            // O valor repetido (um e-mail, um CPF) não vai para o log: "Duplicate entry 'x' for key 'y'".
            let message = match (kind, e.message.rfind(" for key ")) {
                (DbErrorKind::Duplicate, Some(at)) => format!("Duplicate entry{}", &e.message[at..]),
                _ => e.message.clone(),
            };
            DbError::new(kind, message).with_code(e.code.to_string())
        }
        Error::IoError(io) => lost(io),
        // A falha da rede no meio de uma resposta vem dentro de outro erro.
        Error::CodecError(codec) => match std::error::Error::source(codec).and_then(|s| s.downcast_ref()) {
            Some(io) => lost(io),
            None => DbError::new(DbErrorKind::Connection, codec.to_string()),
        },
        Error::DriverError(_) | Error::TlsError(_) => DbError::new(DbErrorKind::Connection, e.to_string()),
        _ => DbError::new(DbErrorKind::Other, e.to_string()),
    }
}

/// A conexão caiu, ou o prazo do comando passou.
fn lost(io: &std::io::Error) -> DbError {
    let waited = matches!(io.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock);
    DbError::new(if waited { DbErrorKind::Timeout } else { DbErrorKind::Connection }, io.to_string())
}

fn to_bank(v: &DbValue) -> Result<Value, DbError> {
    Ok(match v {
        DbValue::Null => Value::NULL,
        DbValue::Bool(b) => Value::Int(i64::from(*b)),
        DbValue::Int(i) => Value::Int(*i),
        DbValue::Float(f) if !f.is_finite() => return Err(DbError::new(DbErrorKind::Other, "o MySQL não guarda NaN nem infinito")),
        DbValue::Float(f) => Value::Double(*f),
        DbValue::Bytes(b) => Value::Bytes(b.clone()),
        DbValue::Date(d) => Value::Bytes(d.to_string().into_bytes()),
        // O MySQL não lê o `Z`.
        DbValue::DateTime(s) => Value::Bytes(s.trim_end_matches(['Z', 'z']).replace('T', " ").into_bytes()),
        DbValue::Decimal(s) | DbValue::Text(s) | DbValue::Time(s) | DbValue::Json(s) => Value::Bytes(s.clone().into_bytes()),
        DbValue::List(_) => return Err(DbError::new(DbErrorKind::Other, "uma lista num parâmetro só")),
    })
}

fn from_bank(v: Value, column: &Column) -> DbValue {
    use ColumnType::*;
    let ty = column.column_type();
    let int = |i: i64| if ty == MYSQL_TYPE_TINY && column.column_length() == 1 { DbValue::Bool(i != 0) } else { DbValue::Int(i) };
    match v {
        Value::NULL => DbValue::Null,
        Value::Int(i) => int(i),
        Value::UInt(u) => i64::try_from(u).map_or_else(|_| DbValue::Decimal(u.to_string()), int),
        // O número mais curto que volta ao mesmo valor: 0.1, e não 0.10000000149.
        Value::Float(f) => DbValue::Float(f.to_string().parse().unwrap_or(f64::from(f))),
        Value::Double(f) => DbValue::Float(f),
        Value::Date(y, m, d, h, min, s, us) => {
            // O `0000-00-00` do MySQL não é uma data.
            let Some(date) = Date::new(y.into(), m, d) else { return DbValue::Null };
            if ty == MYSQL_TYPE_DATE {
                return DbValue::Date(date);
            }
            DbValue::DateTime(stamp_text(date, (i64::from(h) * 3600 + i64::from(min) * 60 + i64::from(s)) * 1_000_000 + i64::from(us), false))
        }
        // O `time` do MySQL passa de 24 horas e pode ser negativo.
        Value::Time(minus, d, h, m, s, us) => {
            let seconds = (i64::from(d) * 24 + i64::from(h)) * 3600 + i64::from(m) * 60 + i64::from(s);
            DbValue::Time(format!("{}{}", if minus { "-" } else { "" }, time_text(seconds * 1_000_000 + i64::from(us))))
        }
        Value::Bytes(b) => from_bytes(b, column, ty),
    }
}

fn from_bytes(b: Vec<u8>, column: &Column, ty: ColumnType) -> DbValue {
    use ColumnType::*;
    let text = |b: Vec<u8>| String::from_utf8(b).map_or_else(|e| DbValue::Bytes(e.into_bytes()), DbValue::Text);
    let written = |b: &[u8]| std::str::from_utf8(b).map(str::to_string).unwrap_or_default();
    match ty {
        MYSQL_TYPE_DECIMAL | MYSQL_TYPE_NEWDECIMAL => DbValue::Decimal(written(&b)),
        MYSQL_TYPE_JSON => DbValue::Json(written(&b)),
        MYSQL_TYPE_BIT if column.column_length() == 1 => DbValue::Bool(b.last() == Some(&1)),
        MYSQL_TYPE_BIT if b.len() <= 8 => {
            let n = b.iter().fold(0u64, |n, b| n << 8 | u64::from(*b));
            i64::try_from(n).map_or_else(|_| DbValue::Decimal(n.to_string()), DbValue::Int)
        }
        // Os números e as datas do protocolo de texto.
        MYSQL_TYPE_TINY | MYSQL_TYPE_SHORT | MYSQL_TYPE_INT24 | MYSQL_TYPE_LONG | MYSQL_TYPE_LONGLONG | MYSQL_TYPE_YEAR => {
            let s = written(&b);
            s.parse().map_or(DbValue::Decimal(s), DbValue::Int)
        }
        MYSQL_TYPE_FLOAT | MYSQL_TYPE_DOUBLE => written(&b).parse().map_or(DbValue::Null, DbValue::Float),
        MYSQL_TYPE_DATE => Date::parse_iso(&written(&b)).map_or(DbValue::Null, DbValue::Date),
        MYSQL_TYPE_DATETIME | MYSQL_TYPE_TIMESTAMP => DbValue::DateTime(written(&b).replace(' ', "T")),
        MYSQL_TYPE_TIME => DbValue::Time(written(&b)),
        // `enum` e `set` têm o conjunto binário em alguns servidores, mas são texto.
        _ if column.character_set() == BINARY && !column.flags().intersects(ColumnFlags::ENUM_FLAG | ColumnFlags::SET_FLAG) => DbValue::Bytes(b),
        _ => text(b),
    }
}
