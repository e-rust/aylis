//! O PostgreSQL. Os parâmetros vão em texto, e o banco os converte para o tipo da coluna (um `"5"`
//! serve para um `integer`); os resultados voltam no formato binário dele.

use std::collections::HashMap;
use std::error::Error as StdError;
use std::time::Duration;

use aylis_core::providers::{DbConnection, DbDialect, DbDriver, DbError, DbErrorKind, DbPlaceholder, DbRows, DbSettings, DbStep, DbTls, DbValue};
use aylis_core::{Date, DateTime};
use bytes::BytesMut;
use postgres::config::SslMode;
use postgres::fallible_iterator::FallibleIterator;
use postgres::types::{Format, FromSql, IsNull, Kind, ToSql, Type};
use postgres::{Client, Config, NoTls, Statement};

use crate::tls;
use crate::value::{stamp_text, time_text};

/// Os comandos preparados guardados por conexão.
const STATEMENTS: usize = 256;

type Boxed = Box<dyn StdError + Sync + Send>;

pub(crate) struct Postgres;

impl DbDriver for Postgres {
    fn dialect(&self) -> DbDialect {
        DbDialect { name: "postgres", placeholder: DbPlaceholder::Dollar, null_in_text: false, backslash_escapes: false, error_ends_transaction: true }
    }

    fn connect(&self, s: &DbSettings) -> Result<Box<dyn DbConnection>, DbError> {
        let mut c = Config::new();
        c.host(if s.host.trim().is_empty() { "localhost" } else { s.host.trim() });
        c.port(if s.port == 0 { 5432 } else { s.port });
        c.user(&s.user).password(&s.password).dbname(&s.database).application_name(&s.application);
        // Uma rede que cai sem avisar não deixa a conexão esperando para sempre.
        c.keepalives(true).keepalives_idle(Duration::from_secs(30)).keepalives_interval(Duration::from_secs(10)).keepalives_retries(3);
        if !s.connect_timeout.is_zero() {
            c.connect_timeout(s.connect_timeout);
        }
        let client = match s.real_tls() {
            DbTls::Off => c.ssl_mode(SslMode::Disable).connect(NoTls),
            mode => c.ssl_mode(SslMode::Require).connect(tokio_postgres_rustls::MakeRustlsConnect::new(tls::config(mode == DbTls::Verify, &s.ca_file)?)),
        };
        let mut client = client.map_err(|e| DbError { kind: DbErrorKind::Connection, ..error(&e) })?;
        // O banco encerra o comando sozinho, sem perder a conexão.
        if !s.statement_timeout.is_zero() {
            client.batch_execute(&format!("set statement_timeout = {}", s.statement_timeout.as_millis())).map_err(|e| error(&e))?;
        }
        Ok(Box::new(Connection { client, statements: HashMap::new(), used: 0, in_transaction: false }))
    }
}

struct Connection {
    client: Client,
    /// Os preparados, com a última vez de cada um.
    statements: HashMap<String, (Statement, u64)>,
    used: u64,
    in_transaction: bool,
}

impl Connection {
    fn statement(&mut self, sql: &str) -> Result<Statement, DbError> {
        self.used += 1;
        if let Some((s, used)) = self.statements.get_mut(sql) {
            *used = self.used;
            return Ok(s.clone());
        }
        let statement = self.client.prepare(sql).map_err(|e| error(&e))?;
        if self.statements.len() >= STATEMENTS
            && let Some(oldest) = self.statements.iter().min_by_key(|(_, (_, used))| *used).map(|(k, _)| k.clone())
        {
            self.statements.remove(&oldest);
        }
        self.statements.insert(sql.to_string(), (statement.clone(), self.used));
        Ok(statement)
    }

    fn run_once(&mut self, sql: &str, params: &[DbValue], rows: &mut Option<&mut dyn DbRows>) -> Result<u64, DbError> {
        let statement = self.statement(sql)?;
        if statement.params().len() != params.len() {
            return Err(DbError::new(DbErrorKind::Other, "use parâmetros com nome (:codigo) no lugar do $1"));
        }
        let mut found = self.client.query_raw(&statement, params.iter().map(Param)).map_err(|e| error(&e))?;
        let Some(rows) = rows else {
            while found.next().map_err(|e| error(&e))?.is_some() {}
            return Ok(found.rows_affected().unwrap_or(0));
        };
        rows.columns(statement.columns().iter().map(|c| c.name().to_string()).collect());
        let mut read = 0;
        while let Some(row) = found.next().map_err(|e| error(&e))? {
            let mut values = Vec::with_capacity(row.len());
            for i in 0..row.len() {
                let cell: Cell = row.try_get(i).map_err(|e| DbError::new(DbErrorKind::Other, format!("a coluna '{}': {}", row.columns()[i].name(), cause(&e))))?;
                values.push(cell.0);
            }
            read += 1;
            if !rows.row(values) {
                break;
            }
        }
        Ok(read)
    }
}

impl DbConnection for Connection {
    fn run(&mut self, sql: &str, params: &[DbValue], mut rows: Option<&mut dyn DbRows>) -> Result<u64, DbError> {
        let result = self.run_once(sql, params, &mut rows);
        // A tabela mudou depois de preparar: o comando guardado não vale mais.
        if matches!(&result, Err(e) if e.code == "0A000" || e.code == "26000") && self.statements.remove(sql).is_some() && !self.in_transaction {
            return self.run_once(sql, params, &mut rows);
        }
        result
    }

    fn script(&mut self, sql: &str) -> Result<(), DbError> {
        self.client.batch_execute(sql).map_err(|e| error(&e))
    }

    fn set_session(&mut self, values: &[(String, String)]) -> Result<(), DbError> {
        if values.is_empty() {
            return Ok(());
        }
        let calls: Vec<String> = values.iter().enumerate().map(|(i, (name, _))| format!("set_config('{}', ${}, false)", name.replace('\'', "''"), i + 1)).collect();
        let values: Vec<DbValue> = values.iter().map(|(_, v)| DbValue::Text(v.clone())).collect();
        self.run(&format!("select {}", calls.join(", ")), &values, None).map(|_| ())
    }

    fn step(&mut self, step: DbStep) -> Result<(), DbError> {
        let sql = match step {
            DbStep::Begin(level) => level.sql().map_or_else(|| "begin".to_string(), |l| format!("begin isolation level {l}")),
            DbStep::Commit => "commit".into(),
            DbStep::Rollback => "rollback".into(),
            DbStep::Save(n) => format!("savepoint aylis_{n}"),
            DbStep::RollbackTo(n) => format!("rollback to savepoint aylis_{n}"),
            DbStep::Release(n) => format!("release savepoint aylis_{n}"),
        };
        self.client.batch_execute(&sql).map_err(|e| error(&e))?;
        match step {
            DbStep::Begin(_) => self.in_transaction = true,
            DbStep::Commit | DbStep::Rollback => self.in_transaction = false,
            _ => {}
        }
        Ok(())
    }

    fn ping(&mut self) -> Result<(), DbError> {
        self.client.is_valid(Duration::from_secs(5)).map_err(|e| error(&e))
    }

    fn is_closed(&self) -> bool {
        self.client.is_closed()
    }
}

/// O erro de dentro: o de fora só diz a etapa ("db error").
fn cause(e: &dyn StdError) -> String {
    let mut inner = e;
    while let Some(next) = inner.source() {
        inner = next;
    }
    inner.to_string()
}

fn error(e: &postgres::Error) -> DbError {
    let Some(db) = e.as_db_error() else {
        let kind = match e.source() {
            Some(s) if s.is::<std::io::Error>() => DbErrorKind::Connection,
            _ if e.is_closed() => DbErrorKind::Connection,
            _ => DbErrorKind::Other,
        };
        return DbError::new(kind, cause(e));
    };
    let code = db.code().code();
    let kind = match code {
        "23505" | "23P01" => DbErrorKind::Duplicate,
        "23503" | "23001" => DbErrorKind::ForeignKey,
        // Nulo, regra, texto longo demais e número que não cabe.
        "23502" | "23514" | "22001" | "22003" | "44000" => DbErrorKind::Constraint,
        "40001" | "40P01" | "55P03" => DbErrorKind::Conflict,
        "57014" | "25P04" => DbErrorKind::Timeout,
        "53300" | "57P01" | "57P02" | "57P03" | "57P05" | "25P03" => DbErrorKind::Connection,
        "P0001" => DbErrorKind::Raised,
        c if c.starts_with("08") => DbErrorKind::Connection,
        // Os códigos que o PostgreSQL não usa: o `raise ... using errcode` de alguém.
        c if c.starts_with("45") || !c.starts_with(|f: char| f.is_ascii_digit() || "FHPX".contains(f)) => DbErrorKind::Raised,
        _ => DbErrorKind::Other,
    };
    // O `detail` traz os valores da linha: fica fora do log.
    DbError::new(kind, db.message()).with_code(code)
}

// ---------------------------------------------------------------------------
// Para o banco

#[derive(Debug)]
struct Param<'a>(&'a DbValue);

impl ToSql for Param<'_> {
    fn to_sql(&self, ty: &Type, out: &mut BytesMut) -> Result<IsNull, Boxed> {
        let text = match self.0 {
            DbValue::Null => return Ok(IsNull::Yes),
            DbValue::Bytes(b) => {
                if *base(ty) != Type::BYTEA {
                    return Err(format!("bytes num parâmetro do tipo {ty}").into());
                }
                out.extend_from_slice(b);
                return Ok(IsNull::No);
            }
            DbValue::Bool(b) if matches!(*base(ty), Type::INT2 | Type::INT4 | Type::INT8 | Type::NUMERIC) => i32::from(*b).to_string(),
            DbValue::Bool(b) => b.to_string(),
            DbValue::Int(i) => i.to_string(),
            DbValue::Float(f) => f.to_string(),
            DbValue::Date(d) => d.to_string(),
            DbValue::DateTime(s) => with_offset(s),
            DbValue::Decimal(s) | DbValue::Text(s) | DbValue::Time(s) | DbValue::Json(s) => s.clone(),
            DbValue::List(_) => return Err("uma lista num parâmetro só".into()),
        };
        if text.contains('\0') {
            return Err("o PostgreSQL não guarda o caractere nulo num texto".into());
        }
        out.extend_from_slice(text.as_bytes());
        Ok(IsNull::No)
    }

    fn accepts(_: &Type) -> bool {
        true
    }

    fn encode_format(&self, _: &Type) -> Format {
        if matches!(self.0, DbValue::Bytes(_)) { Format::Binary } else { Format::Text }
    }

    fn to_sql_checked(&self, ty: &Type, out: &mut BytesMut) -> Result<IsNull, Boxed> {
        self.to_sql(ty, out)
    }
}

/// Um domínio vale pelo tipo de baixo dele.
fn base(ty: &Type) -> &Type {
    if let Kind::Domain(inner) = ty.kind() { base(inner) } else { ty }
}

/// A hora sem fuso é a do programa, e não a da sessão no banco: leva o fuso daqui. Numa coluna sem
/// fuso, o PostgreSQL o ignora e guarda a hora como está.
fn with_offset(text: &str) -> String {
    let zoned = text.ends_with(['Z', 'z']) || text.get(11..).is_some_and(|t| t.contains(['+', '-']));
    let Some(at) = DateTime::parse_iso(text).filter(|_| !zoned) else { return text.to_string() };
    let local = at.to_unix();
    let offset = aylis_core::platform::local_offset(local - aylis_core::platform::local_offset(local));
    let (sign, o) = (if offset < 0 { '-' } else { '+' }, offset.abs());
    format!("{text}{sign}{:02}:{:02}", o / 3600, o / 60 % 60)
}

// ---------------------------------------------------------------------------
// Do banco

struct Cell(DbValue);

impl<'a> FromSql<'a> for Cell {
    fn from_sql(ty: &Type, raw: &'a [u8]) -> Result<Self, Boxed> {
        read(ty, raw).map(Cell)
    }

    fn from_sql_null(_: &Type) -> Result<Self, Boxed> {
        Ok(Cell(DbValue::Null))
    }

    fn accepts(_: &Type) -> bool {
        true
    }
}

/// Lê um pedaço de tamanho fixo e avança.
fn cut<const N: usize>(raw: &mut &[u8]) -> Result<[u8; N], Boxed> {
    let (head, rest) = raw.split_first_chunk::<N>().ok_or("o banco mandou um valor incompleto")?;
    *raw = rest;
    Ok(*head)
}

fn text(raw: &[u8]) -> Result<String, Boxed> {
    Ok(std::str::from_utf8(raw)?.to_string())
}

const DAY: i64 = 86_400_000_000;
/// De 1970 a 2000, em dias: o PostgreSQL conta de 2000.
const EPOCH: i64 = 10_957;

fn date(days: i64) -> Result<Date, Boxed> {
    Date::from_days(days + EPOCH).ok_or_else(|| "a data está fora do alcance (leia com ::text)".into())
}

fn endless(up: bool) -> DbValue {
    DbValue::Text(if up { "infinity" } else { "-infinity" }.into())
}

fn read(ty: &Type, mut raw: &[u8]) -> Result<DbValue, Boxed> {
    let r = &mut raw;
    Ok(match *ty {
        Type::BOOL => DbValue::Bool(cut::<1>(r)?[0] != 0),
        Type::INT2 => DbValue::Int(i16::from_be_bytes(cut(r)?).into()),
        Type::INT4 => DbValue::Int(i32::from_be_bytes(cut(r)?).into()),
        Type::INT8 => DbValue::Int(i64::from_be_bytes(cut(r)?)),
        Type::OID | Type::XID | Type::CID | Type::REGCLASS | Type::REGTYPE | Type::REGPROC => DbValue::Int(u32::from_be_bytes(cut(r)?).into()),
        Type::FLOAT4 => {
            // O número mais curto que volta ao mesmo valor: 0.1, e não 0.10000000149.
            let f = f32::from_be_bytes(cut(r)?);
            DbValue::Float(f.to_string().parse().unwrap_or(f64::from(f)))
        }
        Type::FLOAT8 => DbValue::Float(f64::from_be_bytes(cut(r)?)),
        Type::NUMERIC => DbValue::Decimal(numeric(r)?),
        Type::MONEY => {
            let cents = i64::from_be_bytes(cut(r)?);
            DbValue::Decimal(format!("{}{}.{:02}", if cents < 0 { "-" } else { "" }, cents.unsigned_abs() / 100, cents.unsigned_abs() % 100))
        }
        Type::BYTEA => DbValue::Bytes(r.to_vec()),
        Type::JSON => DbValue::Json(text(r)?),
        Type::JSONB => {
            cut::<1>(r)?;
            DbValue::Json(text(r)?)
        }
        Type::DATE => match i32::from_be_bytes(cut(r)?) {
            d @ (i32::MAX | i32::MIN) => endless(d > 0),
            d => DbValue::Date(date(d.into())?),
        },
        Type::TIME => DbValue::Time(time_text(i64::from_be_bytes(cut(r)?))),
        Type::TIMETZ => {
            let time = time_text(i64::from_be_bytes(cut(r)?));
            // O fuso vem com o sinal trocado.
            let west = i32::from_be_bytes(cut(r)?);
            let o = west.abs();
            DbValue::Text(format!("{time}{}{:02}:{:02}", if west > 0 { '-' } else { '+' }, o / 3600, o / 60 % 60))
        }
        Type::TIMESTAMP | Type::TIMESTAMPTZ => match i64::from_be_bytes(cut(r)?) {
            t @ (i64::MAX | i64::MIN) => endless(t > 0),
            t => DbValue::DateTime(stamp_text(date(t.div_euclid(DAY))?, t.rem_euclid(DAY), *ty == Type::TIMESTAMPTZ)),
        },
        Type::INTERVAL => {
            let (time, days, months) = (i64::from_be_bytes(cut(r)?), i32::from_be_bytes(cut(r)?), i32::from_be_bytes(cut(r)?));
            DbValue::Text(interval(months, days, time))
        }
        Type::UUID => {
            let hex: String = cut::<16>(r)?.iter().map(|b| format!("{b:02x}")).collect();
            DbValue::Text([&hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..]].join("-"))
        }
        Type::INET | Type::CIDR => DbValue::Text(address(r)?),
        Type::MACADDR | Type::MACADDR8 => DbValue::Text(r.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(":")),
        Type::VOID => DbValue::Null,
        _ => match ty.kind() {
            Kind::Domain(inner) => read(inner, r)?,
            Kind::Enum(_) => DbValue::Text(text(r)?),
            Kind::Array(item) => {
                let size = i32::from_be_bytes(cut(r)?);
                cut::<8>(r)?;
                let mut sizes = Vec::new();
                for _ in 0..size {
                    sizes.push(i32::from_be_bytes(cut(r)?));
                    cut::<4>(r)?;
                }
                if sizes.is_empty() { DbValue::List(Vec::new()) } else { array(item, &sizes, r)? }
            }
            // O `citext` e outros de extensões com o texto como formato.
            _ if <&str as FromSql>::accepts(ty) => DbValue::Text(text(r)?),
            _ => return Err(format!("o tipo {ty} não é lido direto: use ::text na consulta").into()),
        },
    })
}

/// Uma lista do banco, com outras dentro se tiver mais de uma dimensão.
fn array(item: &Type, sizes: &[i32], raw: &mut &[u8]) -> Result<DbValue, Boxed> {
    let mut list = Vec::new();
    for _ in 0..sizes[0] {
        list.push(if sizes.len() > 1 {
            array(item, &sizes[1..], raw)?
        } else {
            match usize::try_from(i32::from_be_bytes(cut(raw)?)) {
                Err(_) => DbValue::Null,
                Ok(len) => {
                    let (cell, rest) = raw.split_at_checked(len).ok_or("o banco mandou uma lista incompleta")?;
                    *raw = rest;
                    read(item, cell)?
                }
            }
        });
    }
    Ok(DbValue::List(list))
}

/// Grupos de 4 algarismos, com a posição do primeiro e quantas casas mostrar.
fn numeric(raw: &mut &[u8]) -> Result<String, Boxed> {
    let count = u16::from_be_bytes(cut(raw)?);
    let weight = i32::from(i16::from_be_bytes(cut(raw)?));
    let sign = u16::from_be_bytes(cut(raw)?);
    let scale = usize::from(u16::from_be_bytes(cut(raw)?));
    match sign {
        0xC000 => return Ok("NaN".into()),
        0xD000 => return Ok("Infinity".into()),
        0xF000 => return Ok("-Infinity".into()),
        _ => {}
    }
    let mut groups = Vec::with_capacity(count.into());
    for _ in 0..count {
        groups.push(u16::from_be_bytes(cut(raw)?));
    }
    let group = |at: i32| usize::try_from(at).ok().and_then(|i| groups.get(i)).copied().unwrap_or(0);
    let mut whole: String = (0..=weight).map(|i| format!("{:04}", group(i))).collect();
    whole = whole.trim_start_matches('0').to_string();
    if whole.is_empty() {
        whole.push('0');
    }
    let mut part = String::new();
    let mut at = weight + 1;
    // Um número muito pequeno começa com grupos vazios.
    for skipped in 0..(-at).max(0) {
        if part.len() >= scale || skipped > 5000 {
            break;
        }
        part.push_str("0000");
    }
    at = at.max(0);
    while part.len() < scale {
        part.push_str(&format!("{:04}", group(at)));
        at += 1;
    }
    part.truncate(scale);
    Ok(format!("{}{whole}{}{part}", if sign == 0x4000 { "-" } else { "" }, if scale > 0 { "." } else { "" }))
}

/// Como o PostgreSQL escreve: `1 year 2 mons 3 days 04:05:06`.
fn interval(months: i32, days: i32, time: i64) -> String {
    let mut parts = Vec::new();
    for (n, one, many) in [(months / 12, "year", "years"), (months % 12, "mon", "mons"), (days, "day", "days")] {
        if n != 0 {
            parts.push(format!("{n} {}", if n == 1 { one } else { many }));
        }
    }
    if time != 0 || parts.is_empty() {
        parts.push(format!("{}{}", if time < 0 { "-" } else { "" }, time_text(time.abs())));
    }
    parts.join(" ")
}

/// A família, os bits da rede, se é uma rede e o endereço.
fn address(raw: &mut &[u8]) -> Result<String, Boxed> {
    let [_, bits, cidr, len] = cut::<4>(raw)?;
    let ip: std::net::IpAddr = match len {
        4 => cut::<4>(raw)?.into(),
        16 => cut::<16>(raw)?.into(),
        _ => return Err("o banco mandou um endereço inválido".into()),
    };
    Ok(if cidr == 0 && bits == len * 8 { ip.to_string() } else { format!("{ip}/{bits}") })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(count: &[u16], weight: i16, sign: u16, scale: u16) -> String {
        let mut raw = Vec::new();
        for n in [count.len() as u16, weight as u16, sign, scale].iter().chain(count) {
            raw.extend(n.to_be_bytes());
        }
        numeric(&mut raw.as_slice()).unwrap()
    }

    #[test]
    fn exact_numbers() {
        for (text, n) in [
            ("1234.50", number(&[1234, 5000], 0, 0, 2)),
            ("0", number(&[], 0, 0, 0)),
            ("0.00", number(&[], 0, 0, 2)),
            ("-0.01", number(&[100], -1, 0x4000, 2)),
            ("0.00000001", number(&[1], -2, 0, 8)),
            ("0.000000000001", number(&[1], -3, 0, 12)),
            ("10000", number(&[1], 1, 0, 0)),
            ("123456789.1", number(&[1, 2345, 6789, 1000], 2, 0, 1)),
            ("NaN", number(&[], 0, 0xC000, 0)),
        ] {
            assert_eq!(n, text);
        }
        assert!(numeric(&mut [0u8, 2, 0].as_slice()).is_err());
    }

    #[test]
    fn intervals_like_the_database() {
        assert_eq!(interval(14, 3, 14_706_000_000), "1 year 2 mons 3 days 04:05:06");
        assert_eq!((interval(0, 0, 0), interval(0, -1, -1_500_000)), ("00:00:00".into(), "-1 days -00:00:01.5".into()));
    }

    #[test]
    fn the_zone_goes_only_where_it_is_missing() {
        assert_eq!(with_offset("2026-12-16T10:00:00Z"), "2026-12-16T10:00:00Z");
        assert_eq!(with_offset("2026-12-16T10:00:00-03:00"), "2026-12-16T10:00:00-03:00");
        assert_eq!(with_offset("2026-12-16T10:00:00.123"), "2026-12-16T10:00:00.123+00:00", "sem a plataforma, o local é o UTC");
        assert_eq!(with_offset("ontem"), "ontem");
    }
}
