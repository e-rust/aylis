//! O SQL Server. O driver é assíncrono: cada conexão tem o seu laço, que roda na thread de quem a
//! usa.

use std::time::Duration;

use aylis_core::providers::{DbConnection, DbDialect, DbDriver, DbError, DbErrorKind, DbIsolation, DbPlaceholder, DbRows, DbSettings, DbStep, DbTls, DbValue};
use aylis_core::{Date, DateTime};
use futures_util::TryStreamExt;
use tiberius::error::Error;
use tiberius::numeric::Numeric;
use tiberius::time as tds;
use tiberius::{AuthMethod, Client, ColumnData, ColumnType, Config, EncryptionLevel, IntoSql, IsolationLevel, Query, QueryItem, QueryStream, SqlBrowser};
use tokio::net::TcpStream;
use tokio::runtime::Runtime;
use tokio_util::compat::{Compat, TokioAsyncWriteCompatExt};

use crate::tls;
use crate::value::{stamp_text, time_text};

pub(crate) struct SqlServer;

impl DbDriver for SqlServer {
    fn dialect(&self) -> DbDialect {
        DbDialect { name: "sqlserver", placeholder: DbPlaceholder::AtP, null_in_text: true, backslash_escapes: false, error_ends_transaction: false }
    }

    fn connect(&self, s: &DbSettings) -> Result<Box<dyn DbConnection>, DbError> {
        tls::install();
        let mut c = Config::new();
        // `servidor\INSTANCIA`: a porta vem do SQL Browser.
        let (host, instance) = s.host.trim().split_once('\\').map_or((s.host.trim(), None), |(h, i)| (h, Some(i)));
        c.host(if host.is_empty() { "localhost" } else { host });
        if let Some(i) = instance {
            c.instance_name(i);
        }
        if s.port != 0 || instance.is_none() {
            c.port(if s.port == 0 { 1433 } else { s.port });
        }
        c.database(&s.database);
        c.application_name(&s.application);
        c.authentication(AuthMethod::sql_server(&s.user, &s.password));
        match s.real_tls() {
            // A senha vai criptografada de qualquer jeito.
            DbTls::Off => {
                c.encryption(EncryptionLevel::Off);
                c.trust_cert();
            }
            mode => {
                c.encryption(EncryptionLevel::Required);
                if mode == DbTls::Require {
                    c.trust_cert();
                } else if !s.ca_file.is_empty() {
                    c.trust_cert_ca(&s.ca_file);
                }
            }
        }
        let limit = |t: Duration| (!t.is_zero()).then_some(t);
        c.handshake_timeout(limit(s.connect_timeout));
        c.command_timeout(limit(s.statement_timeout));
        let lost = |m: String| DbError::new(DbErrorKind::Connection, m);
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| lost(e.to_string()))?;
        let client = runtime.block_on(async {
            let open = async {
                if instance.is_some() && s.port == 0 {
                    return TcpStream::connect_named(&c).await.map_err(|e| lost(e.to_string()));
                }
                TcpStream::connect(c.get_addr()).await.map_err(|e| lost(e.to_string()))
            };
            let tcp = match limit(s.connect_timeout) {
                None => open.await?,
                Some(t) => tokio::time::timeout(t, open).await.map_err(|_| lost("o servidor não respondeu a tempo".into()))??,
            };
            let _ = tcp.set_nodelay(true);
            Client::connect(c.clone(), tcp.compat_write()).await.map_err(|e| DbError { kind: DbErrorKind::Connection, ..error(&e) })
        })?;
        Ok(Box::new(Connection { runtime, client, closed: false, isolated: false }))
    }
}

struct Connection {
    runtime: Runtime,
    client: Client<Compat<TcpStream>>,
    closed: bool,
    /// O isolamento pedido numa transação continua valendo na conexão depois dela.
    isolated: bool,
}

impl Connection {
    fn failed(&mut self, e: Error) -> DbError {
        // Só um erro do próprio banco deixa a conversa em ordem.
        self.closed |= !matches!(e, Error::Server(_) | Error::Conversion(_) | Error::BulkInput(_)) || matches!(&e, Error::Server(t) if t.class() >= 20);
        error(&e)
    }

    /// Um lote sem parâmetros.
    fn batch(&mut self, sql: &str) -> Result<(), DbError> {
        let result = self.runtime.block_on(async { self.client.simple_query(sql).await?.into_results().await });
        result.map(|_| ()).map_err(|e| self.failed(e))
    }

    /// Um número de uma consulta simples.
    fn number(&mut self, sql: &str) -> Result<i64, DbError> {
        let result = self.runtime.block_on(async { self.client.simple_query(sql).await?.into_results().await });
        let sets = result.map_err(|e| self.failed(e))?;
        let cell = sets.last().and_then(|s| s.first()).and_then(|r| r.cells().next().map(|(_, c)| from_bank(c)));
        Ok(if let Some(Ok(DbValue::Int(i))) = cell { i } else { 0 })
    }
}

/// Entrega as linhas do primeiro resultado. Quem as recebe roda fora do laço desta conexão, para
/// poder usar outra ali dentro.
fn deliver(runtime: &Runtime, mut found: QueryStream<'_>, rows: &mut dyn DbRows) -> Result<Result<u64, DbError>, Error> {
    let mut read = 0;
    let mut told = false;
    while let Some(item) = runtime.block_on(found.try_next())? {
        match item {
            QueryItem::Metadata(m) if m.result_index() == 0 => {
                told = true;
                rows.columns(m.columns().iter().map(|c| c.name().to_string()).collect());
            }
            QueryItem::Row(row) if row.result_index() == 0 => {
                let mut values = Vec::with_capacity(row.len());
                for (column, cell) in row.cells() {
                    match (from_bank(cell), column.column_type()) {
                        // O dinheiro tem 4 casas certas.
                        (Ok(DbValue::Float(f)), ColumnType::Money | ColumnType::Money4) => values.push(DbValue::Decimal(format!("{f:.4}"))),
                        (Ok(v), _) => values.push(v),
                        (Err(m), _) => return Ok(Err(DbError::new(DbErrorKind::Other, format!("a coluna '{}': {m}", column.name())))),
                    }
                }
                read += 1;
                if !rows.row(values) {
                    break;
                }
            }
            _ => {}
        }
    }
    if !told {
        rows.columns(Vec::new());
    }
    Ok(Ok(read))
}

impl DbConnection for Connection {
    fn run(&mut self, sql: &str, params: &[DbValue], rows: Option<&mut dyn DbRows>) -> Result<u64, DbError> {
        // Uma tabela `#temporaria` criada com parâmetros acabaria junto com o comando.
        let plain = params.is_empty() && sql.contains('#');
        if plain && rows.is_none() {
            return self.number(&format!("{sql}\n;select @@rowcount")).map(|n| n.max(0) as u64);
        }
        let mut query = Query::new(sql);
        for p in params {
            query.bind(to_bank(p)?);
        }
        let (runtime, client) = (&self.runtime, &mut self.client);
        let result = match rows {
            // O último é o do comando; os de antes são os das triggers dele.
            None => runtime.block_on(query.execute(client)).map(|r| Ok(r.rows_affected().last().copied().unwrap_or(0))),
            Some(rows) => {
                let found = if plain { runtime.block_on(client.simple_query(sql)) } else { runtime.block_on(query.query(client)) };
                found.and_then(|f| deliver(runtime, f, rows))
            }
        };
        result.map_err(|e| self.failed(e))?
    }

    fn script(&mut self, sql: &str) -> Result<(), DbError> {
        batches(sql).iter().try_for_each(|b| self.batch(b))
    }

    fn set_session(&mut self, values: &[(String, String)]) -> Result<(), DbError> {
        if values.is_empty() {
            return Ok(());
        }
        let calls: Vec<String> = values.iter().enumerate().map(|(i, (name, _))| format!("exec sp_set_session_context @key = N'{}', @value = @P{};", name.replace('\'', "''"), i + 1)).collect();
        let values: Vec<DbValue> = values.iter().map(|(_, v)| DbValue::Text(v.clone())).collect();
        self.run(&calls.join(" "), &values, None).map(|_| ())
    }

    fn step(&mut self, step: DbStep) -> Result<(), DbError> {
        match step {
            DbStep::Begin(level) => {
                let wanted = match level {
                    DbIsolation::Default => IsolationLevel::Unspecified,
                    DbIsolation::ReadCommitted => IsolationLevel::ReadCommitted,
                    DbIsolation::RepeatableRead => IsolationLevel::RepeatableRead,
                    DbIsolation::Serializable => IsolationLevel::Serializable,
                };
                self.isolated = level != DbIsolation::Default;
                self.runtime.block_on(self.client.begin_transaction_with_isolation(wanted)).map_err(|e| self.failed(e))
            }
            DbStep::Commit => {
                self.runtime.block_on(self.client.commit_transaction()).map_err(|e| self.failed(e))?;
                self.reset_isolation()
            }
            DbStep::Rollback => {
                self.batch("if @@trancount > 0 rollback transaction")?;
                self.reset_isolation()
            }
            DbStep::Save(n) => self.batch(&format!("save transaction aylis_{n}")),
            DbStep::RollbackTo(n) => self.batch(&format!("rollback transaction aylis_{n}")),
            DbStep::Release(_) => Ok(()),
        }
    }

    fn transaction_open(&mut self) -> bool {
        // Um erro numa trigger acaba com a transação, e o comando seguinte valeria sozinho.
        !self.closed && self.number("select cast(xact_state() as int)").is_ok_and(|n| n == 1)
    }

    fn ping(&mut self) -> Result<(), DbError> {
        self.batch("select 1")
    }

    fn is_closed(&self) -> bool {
        self.closed
    }
}

impl Connection {
    fn reset_isolation(&mut self) -> Result<(), DbError> {
        if std::mem::take(&mut self.isolated) { self.batch("set transaction isolation level read committed") } else { Ok(()) }
    }
}

/// Os lotes de um script: o `GO` sozinho na linha os separa, como nas ferramentas do SQL Server.
fn batches(sql: &str) -> Vec<String> {
    let mut list = vec![String::new()];
    for line in sql.lines() {
        if line.trim().trim_end_matches(';').eq_ignore_ascii_case("go") {
            list.push(String::new());
        } else if let Some(last) = list.last_mut() {
            last.push_str(line);
            last.push('\n');
        }
    }
    list.retain(|b| !b.trim().is_empty());
    list
}

fn error(e: &Error) -> DbError {
    let Error::Server(t) = e else {
        let waited = matches!(e, Error::Io { kind: std::io::ErrorKind::TimedOut, .. });
        let kind = match e {
            _ if waited => DbErrorKind::Timeout,
            Error::Io { .. } | Error::Tls(_) | Error::Protocol(_) | Error::Routing { .. } => DbErrorKind::Connection,
            _ => DbErrorKind::Other,
        };
        return DbError::new(kind, e.to_string());
    };
    let kind = match t.code() {
        2601 | 2627 => DbErrorKind::Duplicate,
        // A mesma mensagem serve para a chave estrangeira e para o `check`.
        547 if t.message().contains("CHECK") => DbErrorKind::Constraint,
        547 => DbErrorKind::ForeignKey,
        // Nulo, texto longo demais e número que não cabe.
        515 | 2628 | 8152 | 8115 | 220 => DbErrorKind::Constraint,
        // Deadlock, espera por uma trava e linha mudada por outra transação.
        1205 | 1222 | 3960 | 41302 | 41305 | 41325 => DbErrorKind::Conflict,
        4060 | 18456 | 17142 | 6005 => DbErrorKind::Connection,
        50000.. => DbErrorKind::Raised,
        _ => DbErrorKind::Other,
    };
    // O valor repetido (um e-mail, um CPF) não vai para o log.
    let message = match t.message().find(" The duplicate key value is") {
        Some(at) => t.message()[..at].to_string(),
        None => t.message().to_string(),
    };
    DbError::new(kind, message).with_code(t.code().to_string())
}

// ---------------------------------------------------------------------------
// Os valores

/// Um valor já no jeito do banco.
struct Param(ColumnData<'static>);

impl<'a> IntoSql<'a> for Param {
    fn into_sql(self) -> ColumnData<'a> {
        self.0
    }
}

/// De 0001-01-01 a 1970-01-01, em dias.
const EPOCH: i64 = 719_162;
/// De 1900-01-01 a 1970-01-01, em dias: o `datetime` conta de 1900.
const EPOCH_1900: i64 = 25_567;

fn to_bank(v: &DbValue) -> Result<Param, DbError> {
    let text = |s: &str| ColumnData::String(Some(s.to_string().into()));
    Ok(Param(match v {
        DbValue::Null => ColumnData::String(None),
        DbValue::Bool(b) => ColumnData::Bit(Some(*b)),
        DbValue::Int(i) => ColumnData::I64(Some(*i)),
        DbValue::Float(f) if !f.is_finite() => return Err(DbError::new(DbErrorKind::Other, "o SQL Server não guarda NaN nem infinito")),
        DbValue::Float(f) => ColumnData::F64(Some(*f)),
        DbValue::Decimal(s) => decimal(s).map_or_else(|| text(s), |n| ColumnData::Numeric(Some(n))),
        DbValue::Bytes(b) => ColumnData::Binary(Some(b.clone().into())),
        // Com o tipo: em texto, `2026-12-16` vira 16 de dezembro ou um erro conforme o idioma do banco.
        DbValue::Date(d) => ColumnData::Date(Some(tds::Date::new((d.to_days() + EPOCH) as u32))),
        DbValue::DateTime(s) => stamp(s).unwrap_or_else(|| text(s)),
        DbValue::Text(s) | DbValue::Time(s) | DbValue::Json(s) => text(s),
        DbValue::List(_) => return Err(DbError::new(DbErrorKind::Other, "uma lista num parâmetro só")),
    }))
}

/// Até os milésimos vai em texto (o `T` no meio vale em todo idioma, e o banco o converte para o
/// `datetime` antigo sem diferença na comparação); com mais casas, no tipo que as guarda.
fn stamp(s: &str) -> Option<ColumnData<'static>> {
    let plain = s.trim_end_matches(['Z', 'z']);
    let digits = plain.split_once('.')?.1;
    if digits.len() <= 3 {
        return Some(ColumnData::String(Some(plain.to_string().into())));
    }
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let at = DateTime::parse_iso(plain)?;
    let part: u64 = format!("{:0<7}", &digits[..digits.len().min(7)]).parse().ok()?;
    let seconds = at.to_unix().rem_euclid(86_400) as u64;
    Some(ColumnData::DateTime2(Some(tds::DateTime2::new(tds::Date::new((at.date.to_days() + EPOCH) as u32), tds::Time::new(seconds * 10_000_000 + part, 7)))))
}

/// `1234.50` num decimal de até 38 algarismos.
fn decimal(s: &str) -> Option<Numeric> {
    let (whole, part) = s.trim().split_once('.').unwrap_or((s.trim(), ""));
    let digits = format!("{whole}{part}");
    let count = digits.trim_start_matches(['-', '+', '0']).len();
    (count <= 38 && part.len() <= 37).then(|| digits.parse().ok().map(|v| Numeric::new_with_scale(v, part.len() as u8)))?
}

fn date(days: i64) -> Result<Date, String> {
    Date::from_days(days).ok_or_else(|| "a data está fora do alcance".into())
}

/// As frações de segundo do banco, em microssegundos.
fn micros(t: &tds::Time) -> i64 {
    let scale = u32::from(t.scale());
    let n = t.increments() as i64;
    if scale >= 6 { n / 10i64.pow(scale - 6) } else { n * 10i64.pow(6 - scale) }
}

fn from_bank(c: &ColumnData) -> Result<DbValue, String> {
    const DAY: i64 = 86_400_000_000;
    let stamp = |days: i64, us: i64, utc| Ok::<_, String>(DbValue::DateTime(stamp_text(date(days + us.div_euclid(DAY))?, us.rem_euclid(DAY), utc)));
    Ok(match c {
        ColumnData::U8(Some(n)) => DbValue::Int((*n).into()),
        ColumnData::I16(Some(n)) => DbValue::Int((*n).into()),
        ColumnData::I32(Some(n)) => DbValue::Int((*n).into()),
        ColumnData::I64(Some(n)) => DbValue::Int(*n),
        // O número mais curto que volta ao mesmo valor: 0.1, e não 0.10000000149.
        ColumnData::F32(Some(f)) => DbValue::Float(f.to_string().parse().unwrap_or(f64::from(*f))),
        ColumnData::F64(Some(f)) => DbValue::Float(*f),
        ColumnData::Bit(Some(b)) => DbValue::Bool(*b),
        ColumnData::String(Some(s)) => DbValue::Text(s.to_string()),
        ColumnData::Guid(Some(g)) => DbValue::Text(g.to_string()),
        ColumnData::Binary(Some(b)) => DbValue::Bytes(b.to_vec()),
        ColumnData::Numeric(Some(n)) => {
            let scale = usize::from(n.scale());
            let digits = format!("{:0>width$}", n.value().unsigned_abs(), width = scale + 1);
            let (whole, part) = digits.split_at(digits.len() - scale);
            DbValue::Decimal(format!("{}{whole}{}{part}", if n.value() < 0 { "-" } else { "" }, if scale > 0 { "." } else { "" }))
        }
        ColumnData::Xml(Some(x)) => DbValue::Text(x.clone().into_owned().into_string()),
        // O `datetime` conta 1/300 de segundo, e o banco o mostra arredondado no milésimo.
        ColumnData::DateTime(Some(d)) => stamp(i64::from(d.days()) - EPOCH_1900, (i64::from(d.seconds_fragments()) * 10 + 1) / 3 * 1000, false)?,
        ColumnData::SmallDateTime(Some(d)) => stamp(i64::from(d.days()) - EPOCH_1900, i64::from(d.seconds_fragments()) * 60_000_000, false)?,
        ColumnData::Time(Some(t)) => DbValue::Time(time_text(micros(t))),
        ColumnData::Date(Some(d)) => DbValue::Date(date(i64::from(d.days()) - EPOCH)?),
        ColumnData::DateTime2(Some(d)) => stamp(i64::from(d.date().days()) - EPOCH, micros(&d.time()), false)?,
        // A hora já vem em UTC.
        ColumnData::DateTimeOffset(Some(d)) => stamp(i64::from(d.datetime2().date().days()) - EPOCH, micros(&d.datetime2().time()), true)?,
        _ => DbValue::Null,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_in_batches() {
        assert_eq!(batches("create table a(x int)\nGO\n\n go; \nselect 'go'\ngoto fim\n"), ["create table a(x int)\n", "select 'go'\ngoto fim\n"]);
        assert!(batches(" \nGO\n").is_empty());
    }

    #[test]
    fn exact_numbers_go_and_come_back() {
        for s in ["1234.50", "-0.01", "0", "0.00", "-5", "12345678901234567890.123456"] {
            let n = decimal(s).unwrap();
            assert_eq!(from_bank(&ColumnData::Numeric(Some(n))).unwrap(), DbValue::Decimal(s.into()));
        }
        assert!(decimal("abc").is_none() && decimal(&"9".repeat(39)).is_none() && decimal("").is_none());
    }

    #[test]
    fn the_dates_of_each_type() {
        let at = |c| from_bank(&c).unwrap();
        assert_eq!(at(ColumnData::DateTime(Some(tds::DateTime::new(0, 299)))), DbValue::DateTime("1900-01-01T00:00:00.997".into()));
        assert_eq!(at(ColumnData::DateTime(Some(tds::DateTime::new(0, 1)))), DbValue::DateTime("1900-01-01T00:00:00.003".into()));
        assert_eq!(at(ColumnData::Date(Some(tds::Date::new(0)))), DbValue::Date(Date::new(1, 1, 1).unwrap()));
        let Some(ColumnData::DateTime2(Some(d))) = stamp("2026-12-16T10:20:30.123456") else { panic!() };
        assert_eq!(at(ColumnData::DateTime2(Some(d))), DbValue::DateTime("2026-12-16T10:20:30.123456".into()));
    }
}
