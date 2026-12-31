//! O Firebird, com o cliente em Rust puro: sem a `fbclient` do sistema.

use std::sync::mpsc;
use std::time::Duration;

use aylis_core::providers::{DbConnection, DbDialect, DbDriver, DbError, DbErrorKind, DbIsolation, DbPlaceholder, DbRows, DbSettings, DbStep, DbTls, DbValue};
use aylis_core::{Date, DateTime};
use rsfbclient_core::{
    Column, Dialect, FbError, FbTimestamp, FirebirdClientDbOps, FirebirdClientSqlOps, FixedDecimal, FreeStmtOp, SqlType, StmtType, TrDataAccessMode, TrIsolationLevel, TrLockResolution, TrOp, TrRecordVersion, TransactionConfiguration, ZonedTimestamp, charset, ibase,
};
use rsfbclient_rust::{DbHandle, RustFbClient, RustFbClientAttachmentConfig, TrHandle};

use crate::sql::{column_name, statements};
use crate::value::{stamp_text, time_text};

pub(crate) struct Firebird;

const DIALECT: DbDialect = DbDialect { name: "firebird", placeholder: DbPlaceholder::Question, null_in_text: false, backslash_escapes: false, error_ends_transaction: false };

/// Quanto esperar o banco fechar uma conexão.
const GOODBYE: Duration = Duration::from_secs(2);

impl DbDriver for Firebird {
    fn dialect(&self) -> DbDialect {
        DIALECT
    }

    fn connect(&self, s: &DbSettings) -> Result<Box<dyn DbConnection>, DbError> {
        let refused = |m: &str| DbError::new(DbErrorKind::Connection, m);
        if !s.ca_file.is_empty() {
            return Err(refused("o Firebird não usa certificados: deixe o ca_file vazio"));
        }
        let host = s.host.trim().trim_matches(['[', ']']);
        let place = RustFbClientAttachmentConfig {
            host: if host.is_empty() { "localhost" } else { host }.into(),
            port: if s.port == 0 { 3050 } else { s.port },
            db_name: s.database.clone(),
            user: s.user.clone(),
            pass: s.password.clone(),
            role_name: None,
        };
        // A biblioteca não tem um prazo para a conversa do começo: ela fica noutra thread, e quem espera
        // desiste na hora certa.
        let (tell, told) = mpsc::channel();
        std::thread::Builder::new()
            .name("aylis-db-firebird".into())
            .spawn(move || {
                let mut client = RustFbClient::new(charset::UTF_8);
                let _ = client.set_exact_zoned_times();
                let _ = client.set_exact_zoned_timestamps();
                let result = client.attach_database(&place, Dialect::D3, false);
                if let Err(mpsc::SendError(Ok((mut client, mut db)))) = tell.send(result.map(|db| (client, db))) {
                    let _ = client.set_io_timeout(Some(GOODBYE));
                    let _ = client.detach_database(&mut db);
                }
            })
            .map_err(|e| refused(&e.to_string()))?;
        let result = if s.connect_timeout.is_zero() { told.recv().map_err(|_| ()) } else { told.recv_timeout(s.connect_timeout).map_err(|_| ()) };
        let (client, db) = result.map_err(|()| refused("o servidor não respondeu a tempo"))?.map_err(|e| DbError { kind: DbErrorKind::Connection, ..error(&e) })?;
        let mut c = Connection { client, db, tr: None, version: 0, closed: false };
        let limit = (!s.statement_timeout.is_zero()).then(|| s.statement_timeout + Duration::from_secs(1));
        c.client.set_io_timeout(limit).map_err(|e| error(&e))?;
        let version = c.text("select rdb$get_context('SYSTEM', 'ENGINE_VERSION') from rdb$database").map_err(|e| DbError { kind: DbErrorKind::Connection, ..e })?;
        c.version = version.split('.').next().and_then(|v| v.parse().ok()).unwrap_or(0);
        if s.real_tls() != DbTls::Off && !c.text("select rdb$get_context('SYSTEM', 'WIRE_ENCRYPTED') from rdb$database").is_ok_and(|t| t.eq_ignore_ascii_case("true")) {
            return Err(refused("a conexão com o Firebird ficou sem criptografia (o WireCrypt do servidor): ligue-a lá ou, numa rede fechada, use tls = off"));
        }
        if limit.is_some() && c.version >= 4 {
            c.alone(&format!("set statement timeout {} millisecond", s.statement_timeout.as_millis()))?;
        }
        Ok(Box::new(c))
    }
}

struct Connection {
    client: RustFbClient,
    db: DbHandle,
    /// A transação aberta pelo app. Sem ela, cada comando tem a sua.
    tr: Option<TrHandle>,
    version: u32,
    closed: bool,
}

impl Drop for Connection {
    fn drop(&mut self) {
        if !self.closed {
            let _ = self.client.set_io_timeout(Some(GOODBYE));
            if let Some(mut tr) = self.tr.take() {
                let _ = self.client.transaction_operation(&mut tr, TrOp::Rollback);
            }
            let _ = self.client.detach_database(&mut self.db);
        }
    }
}

impl Connection {
    fn failed(&mut self, e: FbError) -> DbError {
        let result = error(&e);
        match &e {
            FbError::Io(_) if !self.closed => {
                self.closed = true;
                if result.kind == DbErrorKind::Timeout {
                    // Sem isto, o comando seguiria rodando no banco depois de dado como perdido.
                    let _ = self.client.statement_interrupt().and_then(|stop| stop());
                }
                if let Ok(socket) = self.client.clone_socket() {
                    let _ = socket.shutdown(std::net::Shutdown::Write);
                }
            }
            _ if result.kind == DbErrorKind::Connection => self.closed = true,
            _ => {}
        }
        result
    }

    fn begin(&mut self, level: DbIsolation) -> Result<TrHandle, DbError> {
        let isolation = match level {
            DbIsolation::Default | DbIsolation::ReadCommitted => TrIsolationLevel::ReadCommited(TrRecordVersion::RecordVersion),
            DbIsolation::RepeatableRead => TrIsolationLevel::Concurrency,
            DbIsolation::Serializable => TrIsolationLevel::Consistency,
        };
        // O `serializable` trava as tabelas inteiras: quem chega depois refaz, sem esperar os 10 segundos
        // que o banco leva para perceber um deadlock. Nos outros, a espera não pode ter um prazo dela: com
        // ele, o banco deixa de procurar deadlocks. Quem a limita é o `statement_timeout`.
        let lock_resolution = if level == DbIsolation::Serializable { TrLockResolution::NoWait } else { TrLockResolution::Wait(None) };
        let how = TransactionConfiguration { data_access: TrDataAccessMode::ReadWrite, isolation, lock_resolution };
        self.client.begin_transaction(&mut self.db, how).map_err(|e| self.failed(e))
    }

    fn finish(&mut self, mut tr: TrHandle, op: TrOp) -> Result<(), DbError> {
        let done = self.client.transaction_operation(&mut tr, op);
        done.map_err(|e| {
            if op == TrOp::Commit {
                // Um `commit` recusado (uma mudança na estrutura) deixa a transação aberta.
                let _ = self.client.transaction_operation(&mut tr, TrOp::Rollback);
            }
            self.failed(e)
        })
    }

    /// Roda `job` na transação aberta ou numa só dele.
    fn within<T>(&mut self, job: impl FnOnce(&mut Self, &mut TrHandle) -> Result<T, DbError>) -> Result<T, DbError> {
        if let Some(mut tr) = self.tr {
            return job(self, &mut tr);
        }
        let mut tr = self.begin(DbIsolation::Default)?;
        match job(self, &mut tr) {
            Ok(value) => self.finish(tr, TrOp::Commit).map(|()| value),
            Err(e) => {
                if !self.closed {
                    let _ = self.finish(tr, TrOp::Rollback);
                }
                Err(e)
            }
        }
    }

    /// Um comando sem parâmetros nem linhas.
    fn alone(&mut self, sql: &str) -> Result<(), DbError> {
        self.within(|c, tr| c.client.exec_immediate(&mut c.db, tr, Dialect::D3, sql).map_err(|e| c.failed(e)))
    }

    /// O texto de uma consulta simples.
    fn text(&mut self, sql: &str) -> Result<String, DbError> {
        struct First(String);
        impl DbRows for First {
            fn columns(&mut self, _: Vec<String>) {}
            fn row(&mut self, values: Vec<DbValue>) -> bool {
                if let Some(DbValue::Text(t)) = values.into_iter().next() {
                    self.0 = t;
                }
                true
            }
        }
        let mut first = First(String::new());
        self.run(sql, &[], Some(&mut first))?;
        Ok(first.0)
    }

    fn run_in(&mut self, tr: &mut TrHandle, sql: &str, params: &[DbValue], rows: Option<&mut dyn DbRows>) -> Result<u64, DbError> {
        let (kind, mut stmt) = self.client.prepare_statement(&mut self.db, tr, Dialect::D3, sql).map_err(|e| self.failed(e))?;
        let result = self.run_statement(tr, kind, &mut stmt, params, rows);
        if !self.closed {
            let _ = self.client.free_statement(&mut stmt, FreeStmtOp::Drop);
        }
        result
    }

    fn run_statement(&mut self, tr: &mut TrHandle, kind: StmtType, stmt: &mut Statement, params: &[DbValue], rows: Option<&mut dyn DbRows>) -> Result<u64, DbError> {
        let params = self.bound(stmt, params)?;
        let names: Vec<String> = self.client.output_column_names(stmt).iter().map(|n| column_name(n)).collect();
        if names.is_empty() {
            let changed = self.client.execute(&mut self.db, tr, stmt, params).map_err(|e| self.failed(e))?;
            if let Some(rows) = rows {
                rows.columns(names);
                return Ok(0);
            }
            return Ok(changed as u64);
        }
        let cursor = matches!(kind, StmtType::Select | StmtType::SelectForUpd);
        let mut found = if cursor {
            self.client.execute_cursor(&mut self.db, tr, stmt, params).map_err(|e| self.failed(e))?;
            None
        } else {
            // Uma procedure ou um `insert ... returning`: uma linha só, junto com o comando.
            Some(self.client.execute2(&mut self.db, tr, stmt, params).map_err(|e| self.failed(e))?)
        };
        let mut rows = rows;
        if let Some(rows) = &mut rows {
            rows.columns(names);
        }
        let mut read = 0;
        while let Some(row) = if cursor { self.client.fetch(&mut self.db, tr, stmt).map_err(|e| self.failed(e))? } else { found.take().filter(|r| !r.is_empty()) } {
            read += 1;
            let Some(rows) = &mut rows else { continue };
            let values = row.into_iter().map(|c| { let name = c.name.clone(); from_bank(c).map_err(|m| DbError::new(DbErrorKind::Other, format!("a coluna '{}': {m}", column_name(&name)))) }).collect::<Result<_, _>>()?;
            if !rows.row(values) {
                break;
            }
        }
        Ok(read)
    }

    /// Os valores no jeito do banco. Uma data e hora em texto (`2026-12-16T10:20:30`, como vem num JSON)
    /// só vira data quando o lugar dela é de data: o Firebird não entende o `T` no meio.
    fn bound(&mut self, stmt: &mut Statement, params: &[DbValue]) -> Result<Vec<SqlType>, DbError> {
        let iso = |v: &DbValue| matches!(v, DbValue::Text(s) if s.len() >= 19 && s.as_bytes()[10] == b'T' && DateTime::parse_iso(s).is_some());
        let places = if params.iter().any(iso) { self.client.statement_descriptors(stmt).map_err(|e| self.failed(e))?.0 } else { Vec::new() };
        let zoned = self.version >= 4;
        params
            .iter()
            .enumerate()
            .map(|(i, v)| match v {
                DbValue::Text(s) if iso(v) && places.get(i).is_some_and(|p| matches!(p.sql_type, ibase::SQL_TIMESTAMP | ibase::SQL_TIMESTAMP_TZ | ibase::SQL_TYPE_DATE)) => to_bank(&DbValue::DateTime(s.clone()), zoned),
                v => to_bank(v, zoned),
            })
            .collect()
    }
}

type Statement = <RustFbClient as FirebirdClientSqlOps>::StmtHandle;

impl DbConnection for Connection {
    fn run(&mut self, sql: &str, params: &[DbValue], rows: Option<&mut dyn DbRows>) -> Result<u64, DbError> {
        self.within(|c, tr| c.run_in(tr, sql, params, rows))
    }

    fn script(&mut self, sql: &str) -> Result<(), DbError> {
        // Um por vez, cada um confirmado: uma tabela criada só aceita linhas depois do `commit`.
        for one in statements(sql, &DIALECT) {
            let words: Vec<String> = one.split_whitespace().take(2).map(str::to_ascii_lowercase).collect();
            match (words.first().map_or("", String::as_str), words.get(1).map_or("", String::as_str)) {
                ("set", "transaction") if self.tr.is_none() => self.tr = Some(self.begin(DbIsolation::Default)?),
                ("commit", next) if next != "retain" => self.step(DbStep::Commit)?,
                ("rollback", "" | "work") => self.step(DbStep::Rollback)?,
                _ => self.alone(&one)?,
            }
        }
        Ok(())
    }

    fn set_session(&mut self, values: &[(String, String)]) -> Result<(), DbError> {
        if values.is_empty() {
            return Ok(());
        }
        let calls = vec!["rdb$set_context('USER_SESSION', ?, ?)"; values.len()].join(", ");
        let values: Vec<DbValue> = values.iter().flat_map(|(n, v)| [DbValue::Text(n.clone()), DbValue::Text(v.clone())]).collect();
        self.run(&format!("select {calls} from rdb$database"), &values, Some(&mut Nobody)).map(|_| ())
    }

    fn step(&mut self, step: DbStep) -> Result<(), DbError> {
        match step {
            DbStep::Begin(level) => {
                self.tr = Some(self.begin(level)?);
                Ok(())
            }
            DbStep::Commit => match self.tr.take() {
                Some(tr) => self.finish(tr, TrOp::Commit),
                None => Ok(()),
            },
            DbStep::Rollback => match self.tr.take() {
                Some(tr) if !self.closed => self.finish(tr, TrOp::Rollback),
                _ => Ok(()),
            },
            DbStep::Save(n) => self.alone(&format!("savepoint aylis_{n}")),
            DbStep::RollbackTo(n) => self.alone(&format!("rollback to savepoint aylis_{n}")),
            DbStep::Release(n) => self.alone(&format!("release savepoint aylis_{n} only")),
        }
    }

    fn transaction_open(&mut self) -> bool {
        !self.closed && self.tr.is_some()
    }

    fn ping(&mut self) -> Result<(), DbError> {
        self.client.probe_attachment(&mut self.db).map_err(|e| self.failed(e))
    }

    fn is_closed(&self) -> bool {
        self.closed
    }
}

/// Quem não quer as linhas.
struct Nobody;

impl DbRows for Nobody {
    fn columns(&mut self, _: Vec<String>) {}
    fn row(&mut self, _: Vec<DbValue>) -> bool {
        true
    }
}

// ---------------------------------------------------------------------------
// Os erros

fn error(e: &FbError) -> DbError {
    let (message, codes) = match e {
        FbError::Sql { msg, diagnostics, .. } => (msg, &diagnostics.gds_codes),
        FbError::Io(e) => {
            let kind = if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock) { DbErrorKind::Timeout } else { DbErrorKind::Connection };
            return DbError::new(kind, e.to_string());
        }
        FbError::Other(m) => return DbError::new(DbErrorKind::Other, m.clone()),
    };
    let kind = codes.iter().find_map(|c| kind(*c)).unwrap_or_default();
    // O primeiro que diz algo: o "dynamic SQL error" e o "arithmetic exception" vêm antes do motivo.
    let code = codes.iter().find(|c| self::kind(**c) == Some(kind)).or(codes.first()).map(u32::to_string).unwrap_or_default();
    let message = if kind == DbErrorKind::Raised { raised(message) } else { hide(message) };
    DbError::new(kind, message).with_code(code)
}

fn kind(code: u32) -> Option<DbErrorKind> {
    Some(match code {
        ibase::isc_unique_key_violation | ibase::isc_no_dup => DbErrorKind::Duplicate,
        ibase::isc_foreign_key | ibase::isc_foreign_key_target_doesnt_exist | ibase::isc_foreign_key_references_present => DbErrorKind::ForeignKey,
        // A regra, o nulo, o número que não cabe e o texto longo demais.
        ibase::isc_check_constraint | ibase::isc_not_valid | ibase::isc_not_valid_for_var | ibase::isc_string_truncation | ibase::isc_numeric_out_of_range => DbErrorKind::Constraint,
        // Deadlock, espera por uma trava e linha mudada por outra transação.
        ibase::isc_deadlock | ibase::isc_lock_conflict | ibase::isc_update_conflict | ibase::isc_lock_timeout => DbErrorKind::Conflict,
        ibase::isc_cancelled => DbErrorKind::Timeout,
        ibase::isc_network_error | ibase::isc_net_connect_err | ibase::isc_net_read_err | ibase::isc_net_write_err | ibase::isc_login | ibase::isc_shutdown | ibase::isc_att_shutdown | ibase::isc_unavailable | ibase::isc_bad_db_handle => DbErrorKind::Connection,
        ibase::isc_except | ibase::isc_except2 | ibase::isc_formatted_exception => DbErrorKind::Raised,
        _ => return None,
    })
}

/// Só o texto de quem escreveu a `exception`: sem o número e o nome dela, e sem o lugar no código.
fn raised(message: &str) -> String {
    let own: Vec<&str> = message.lines().skip_while(|l| l.starts_with("exception ")).skip(1).take_while(|l| !l.starts_with("At ")).collect();
    if own.is_empty() { message.to_string() } else { own.join("\n") }
}

/// O valor recusado (um e-mail, um CPF) não vai para o log.
fn hide(message: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in message.lines() {
        if line.starts_with("Problematic key value is") {
            continue;
        }
        let cut = [", value \"", "conversion error from string \""].iter().find_map(|mark| line.find(mark).map(|at| &line[..at + mark.len() - 2]));
        lines.push(cut.unwrap_or(line).to_string());
    }
    lines.join("\n")
}

// ---------------------------------------------------------------------------
// Os valores

/// De 1858-11-17 a 1970-01-01, em dias.
const EPOCH: i64 = 40_587;
/// O fuso UTC, no número do Firebird.
const GMT: u16 = 65_535;

/// `hh:nn:ss.ffffff` nas frações do Firebird (1/10000 de segundo), sem arredondar.
fn ticks(part: &str) -> u32 {
    let digits: String = part.chars().take_while(char::is_ascii_digit).take(4).collect();
    format!("{digits:0<4}").parse().unwrap_or(0)
}

fn stamp(s: &str) -> Option<(FbTimestamp, bool)> {
    let utc = s.ends_with(['Z', 'z']);
    let plain = s.trim_end_matches(['Z', 'z']);
    let at = DateTime::parse_iso(plain)?;
    let part = plain.split_once('.').map_or(0, |(_, p)| ticks(p));
    let date = i32::try_from(at.date.to_days() + EPOCH).ok()?;
    let seconds = at.to_unix().rem_euclid(86_400) as u32;
    Some((FbTimestamp::new(date, seconds * 10_000 + part), utc))
}

fn decimal(s: &str) -> Option<FixedDecimal> {
    let (whole, part) = s.trim().split_once('.').unwrap_or((s.trim(), ""));
    let digits = format!("{whole}{part}");
    (part.len() <= 38 && part.bytes().all(|b| b.is_ascii_digit())).then(|| digits.parse().ok().map(|n| FixedDecimal::new(n, -(part.len() as i8))))?
}

fn to_bank(v: &DbValue, zoned: bool) -> Result<SqlType, DbError> {
    let wrong = |m: &str| Err(DbError::new(DbErrorKind::Other, m));
    Ok(match v {
        DbValue::Null => SqlType::Null,
        DbValue::Bool(b) => SqlType::Boolean(*b),
        DbValue::Int(i) => SqlType::Integer(*i),
        DbValue::Float(f) if !f.is_finite() => return wrong("o Firebird não guarda NaN nem infinito"),
        DbValue::Float(f) => SqlType::Floating(*f),
        DbValue::Decimal(s) => decimal(s).map_or_else(|| SqlType::Text(s.clone()), SqlType::Decimal),
        DbValue::Bytes(b) if b.len() <= 32_767 => SqlType::Octets(b.clone()),
        DbValue::Bytes(b) => SqlType::Binary(b.clone()),
        DbValue::Date(d) => SqlType::Text(d.to_string()),
        // O texto com mais de 4 casas é recusado.
        DbValue::Time(s) => SqlType::Text(s.split_once('.').map_or_else(|| s.clone(), |(t, p)| format!("{t}.{:04}", ticks(p)))),
        DbValue::DateTime(s) => match stamp(s) {
            Some((t, true)) if zoned => SqlType::ZonedTimestamp(ZonedTimestamp { utc_date: t.date, utc_time: t.time, zone_id: GMT, offset_minutes: 0 }),
            Some((t, _)) => SqlType::Timestamp(t),
            None => SqlType::Text(s.clone()),
        },
        DbValue::Text(s) | DbValue::Json(s) => SqlType::Text(s.clone()),
        DbValue::List(_) => return wrong("uma lista num parâmetro só"),
    })
}

fn date(days: i32) -> Result<Date, String> {
    Date::from_days(i64::from(days) - EPOCH).ok_or_else(|| "a data está fora do alcance".into())
}

fn from_bank(c: Column) -> Result<DbValue, String> {
    let kind = c.raw_type & !1;
    Ok(match c.value {
        SqlType::Null => DbValue::Null,
        // O `decfloat` vem em texto.
        SqlType::Text(s) if matches!(kind, ibase::SQL_DEC16 | ibase::SQL_DEC34) => DbValue::Decimal(s.trim().to_string()),
        SqlType::Text(s) | SqlType::TextBlob(s) => DbValue::Text(s),
        SqlType::Integer(i) => DbValue::Int(i),
        SqlType::Int128(i) => i64::try_from(i).map_or_else(|_| DbValue::Decimal(i.to_string()), DbValue::Int),
        // O número mais curto que volta ao mesmo valor: 0.1, e não 0.10000000149.
        SqlType::Floating(f) if kind == ibase::SQL_FLOAT => DbValue::Float((f as f32).to_string().parse().unwrap_or(f)),
        SqlType::Floating(f) => DbValue::Float(f),
        SqlType::Decimal(d) => DbValue::Decimal(d.to_string()),
        SqlType::Timestamp(t) if kind == ibase::SQL_TYPE_DATE => DbValue::Date(date(t.date)?),
        SqlType::Timestamp(t) if kind == ibase::SQL_TYPE_TIME => DbValue::Time(time_text(i64::from(t.time) * 100)),
        SqlType::Timestamp(t) => DbValue::DateTime(stamp_text(date(t.date)?, i64::from(t.time) * 100, false)),
        SqlType::ZonedTimestamp(t) => DbValue::DateTime(stamp_text(date(t.utc_date)?, i64::from(t.utc_time) * 100, true)),
        SqlType::ZonedTime(t) => {
            let offset = i64::from(t.offset_minutes);
            let local = (i64::from(t.utc_time) * 100 + offset * 60_000_000).rem_euclid(86_400_000_000);
            DbValue::Text(format!("{}{}{:02}:{:02}", time_text(local), if offset < 0 { '-' } else { '+' }, offset.abs() / 60, offset.abs() % 60))
        }
        SqlType::Binary(b) | SqlType::Octets(b) => DbValue::Bytes(b),
        SqlType::Boolean(b) => DbValue::Bool(b),
        SqlType::Array(_) | SqlType::BlobRef(_) => return Err("um vetor (array) do Firebird não é lido: leia item por item".into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_numbers_and_times() {
        for s in ["1234.50", "-0.01", "0", "0.00", "-5", "12345678901234567890.123456", "1234567890123456789012345678.0123456789"] {
            assert_eq!(decimal(s).unwrap().to_string(), s);
        }
        assert!(decimal("abc").is_none() && decimal("").is_none() && decimal("1.2.3").is_none() && decimal(&"9".repeat(40)).is_none());
        let (t, utc) = stamp("1970-01-02T00:00:01.123456Z").unwrap();
        assert_eq!((i64::from(t.date), t.time, utc), (EPOCH + 1, 11_234, true));
        assert_eq!((ticks("5"), ticks(""), ticks("00019")), (5000, 0, 1));
    }

    #[test]
    fn what_the_log_does_not_see() {
        let m = hide("violation of PRIMARY or UNIQUE KEY constraint \"X\" on table \"T\"\nProblematic key value is (\"EMAIL\" = 'ana@segredo.com')");
        assert_eq!(m, "violation of PRIMARY or UNIQUE KEY constraint \"X\" on table \"T\"");
        assert_eq!(hide("validation error for column \"T\".\"E\", value \"segredo\""), "validation error for column \"T\".\"E\", value");
        assert_eq!(raised("exception 1\nE_NEG\nvalor negativo\nAt trigger 'T' line: 1, col: 2"), "valor negativo");
    }
}
