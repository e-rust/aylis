//! O Oracle, pelo cliente dele (o Instant Client): o programa compila sem nada da Oracle, e quem o roda
//! precisa ter o cliente instalado.

use std::sync::Arc;
use std::time::Duration;

use aylis_core::providers::{DbConnection, DbDialect, DbDriver, DbError, DbErrorKind, DbIsolation, DbPlaceholder, DbRows, DbSettings, DbStep, DbTls, DbValue};
use aylis_core::{Date, DateTime};
use oracle::sql_type::{Blob, IntervalDS, OracleType, Timestamp, ToSql};
use oracle::{Connector, Error, ErrorKind, Row, SqlValue, Statement};

use crate::sql::{column_name, statements};
use crate::value::{stamp_text, time_text};

pub(crate) struct Oracle;

const DIALECT: DbDialect = DbDialect { name: "oracle", placeholder: DbPlaceholder::Named, null_in_text: false, backslash_escapes: false, error_ends_transaction: false };

/// O formato das datas em texto na conexão: o mesmo dos valores (`2026-12-16T10:20:30.5`), e o ponto nos
/// decimais, seja qual for o idioma do computador.
const FORMATS: &str = r#"alter session set nls_date_format = 'YYYY-MM-DD"T"HH24:MI:SS' nls_timestamp_format = 'YYYY-MM-DD"T"HH24:MI:SS.FF' nls_timestamp_tz_format = 'YYYY-MM-DD"T"HH24:MI:SS.FFTZH:TZM' nls_numeric_characters = '.,'"#;

/// Onde ficam os valores do `session_variables`: o Oracle não tem variáveis de sessão. As triggers leem
/// com `aylis_session.get_value('app.user')`.
const SESSION: [&str; 2] = [
    "create or replace package aylis_session as procedure set_value(p_name varchar2, p_value varchar2); function get_value(p_name varchar2) return varchar2; end;",
    "create or replace package body aylis_session as type t_values is table of varchar2(4000) index by varchar2(100); g_values t_values; \
     procedure set_value(p_name varchar2, p_value varchar2) is begin g_values(p_name) := p_value; end; \
     function get_value(p_name varchar2) return varchar2 is begin return case when g_values.exists(p_name) then g_values(p_name) end; end; end;",
];

/// Quantas linhas vêm de cada vez.
const BATCH: u32 = 200;
/// O maior texto e os maiores bytes que vão no próprio comando; os outros vão como `clob` e `blob`.
const INLINE_TEXT: usize = 4000;
const INLINE_BYTES: usize = 2000;

impl DbDriver for Oracle {
    fn dialect(&self) -> DbDialect {
        DIALECT
    }

    fn connect(&self, s: &DbSettings) -> Result<Box<dyn DbConnection>, DbError> {
        let lost = |e: Error| DbError { kind: DbErrorKind::Connection, ..error(&e) };
        let place = address(s).map_err(|m| DbError::new(DbErrorKind::Connection, m))?;
        let mut conn = Connector::new(&s.user, &s.password, place).connect().map_err(|e| {
            let mut e = lost(e);
            // O TCPS fica noutra porta, e quase todo Oracle vem sem ele: o erro do cliente não diz isso.
            if s.real_tls() != DbTls::Off && !matches!(e.code.as_str(), "1017" | "28000" | "28001" | "DPI-1047") {
                e.message += "\nA conexão pede o TCPS (o tls do Database). Se o servidor não tem, use tls = off, só numa rede fechada";
            }
            e
        })?;
        conn.set_autocommit(true);
        let limit = |t: Duration| (!t.is_zero()).then_some(t);
        conn.set_call_timeout(limit(s.connect_timeout)).map_err(lost)?;
        conn.execute(FORMATS, &[]).map_err(lost)?;
        let module: String = s.application.chars().scan(0, |n, c| { *n += c.len_utf8(); (*n <= 48).then_some(c) }).collect();
        conn.set_module(&module).map_err(lost)?;
        conn.set_call_timeout(limit(s.statement_timeout)).map_err(lost)?;
        Ok(Box::new(Connection { conn, closed: false }))
    }
}

/// O endereço no jeito do Oracle. O `database` é o serviço (`FREEPDB1`) ou, com `sid:` na frente, o SID.
fn address(s: &DbSettings) -> Result<String, String> {
    let host = s.host.trim().trim_matches(['[', ']']);
    let host = if host.is_empty() { "localhost" } else { host };
    let (what, database) = match s.database.trim().split_once(':') {
        Some((k, sid)) if k.eq_ignore_ascii_case("sid") => ("SID", sid),
        _ => ("SERVICE_NAME", s.database.trim()),
    };
    for (name, text) in [("host", host), ("database", database), ("ca_file", s.ca_file.as_str())] {
        // Um parêntese mudaria o resto do endereço.
        if text.contains(['(', ')', '=', '"', '\'', '\n']) {
            return Err(format!("o {name} tem um caractere que o endereço do Oracle não aceita"));
        }
    }
    let tls = s.real_tls();
    let (protocol, port) = if tls == DbTls::Off { ("TCP", 1521) } else { ("TCPS", 2484) };
    let port = if s.port == 0 { port } else { s.port };
    let wait = match s.connect_timeout.as_secs_f64().ceil() as u64 {
        0 => String::new(),
        n => format!("(CONNECT_TIMEOUT={n})(TRANSPORT_CONNECT_TIMEOUT={n})(RETRY_COUNT=0)"),
    };
    let security = match tls {
        DbTls::Off => String::new(),
        tls => {
            let wallet = if s.ca_file.is_empty() { String::new() } else { format!("(MY_WALLET_DIRECTORY={})", s.ca_file) };
            format!("(SECURITY=(SSL_SERVER_DN_MATCH={}){wallet})", if tls == DbTls::Require { "OFF" } else { "ON" })
        }
    };
    Ok(format!("(DESCRIPTION={wait}(ADDRESS=(PROTOCOL={protocol})(HOST={host})(PORT={port}))(CONNECT_DATA=({what}={database})){security})"))
}

struct Connection {
    conn: oracle::Connection,
    closed: bool,
}

impl Connection {
    fn failed(&mut self, e: Error) -> DbError {
        let result = error(&e);
        self.closed |= result.kind == DbErrorKind::Connection || e.to_string().contains("DPI-1080");
        result
    }

    /// Um comando sem linhas nem parâmetros. O que cria algo com erro de compilação falha: o Oracle só
    /// avisaria, e a trigger quebrada recusaria tudo depois.
    fn alone(&mut self, sql: &str) -> Result<(), DbError> {
        self.conn.execute(sql, &[]).map(|_| ()).map_err(|e| self.failed(e))?;
        if !self.conn.last_warning().is_some_and(|w| w.db_error().is_some_and(|e| e.code() == 24344)) {
            return Ok(());
        }
        let words = sql.split(|c: char| c.is_whitespace() || c == '(').filter(|w| !w.is_empty());
        let name = words.skip_while(|w| !["trigger", "procedure", "function", "package", "type"].contains(&w.to_ascii_lowercase().as_str())).skip(1).find(|w| !w.eq_ignore_ascii_case("body")).unwrap_or_default();
        let name = name.rsplit('.').next().unwrap_or_default();
        let name = name.strip_prefix('"').map_or_else(|| name.to_uppercase(), |n| n.trim_end_matches('"').to_string());
        let why = self.conn.query_as::<(i64, String)>("select line, text from user_errors where name = :1 and attribute = 'ERROR' order by sequence fetch first 3 rows only", &[&name]);
        let why: Vec<String> = why.map(|rows| rows.flatten().map(|(line, text)| format!("linha {line}: {}", text.trim())).collect()).unwrap_or_default();
        Err(DbError::new(DbErrorKind::Other, format!("{name} foi criado com erro: {}", why.join("; "))).with_code("24344"))
    }

    fn run_query(&mut self, sql: &str, params: &[DbValue], rows: &mut dyn DbRows) -> Result<u64, Error> {
        let mut stmt = self.conn.statement(sql).fetch_array_size(BATCH).prefetch_rows(BATCH).build()?;
        bind(&self.conn, &mut stmt, params)?;
        if stmt.is_query() {
            return deliver(stmt.query(&[])?, rows);
        }
        stmt.execute(&[])?;
        // Uma procedure devolve linhas com o `dbms_sql.return_result`.
        if stmt.is_plsql()
            && let Some(mut found) = stmt.implicit_result()?
        {
            return deliver(found.query()?, rows);
        }
        rows.columns(Vec::new());
        Ok(0)
    }

    /// Um `insert ... returning id`: o Oracle só devolve em variáveis (`into`), que este código põe.
    fn run_returning(&mut self, sql: &str, columns: &str, params: &[DbValue], rows: &mut dyn DbRows) -> Result<u64, Error> {
        // Os tipos das colunas; o que não se descobre vem em texto.
        let types = table_of(sql).and_then(|table| {
            let found = self.conn.query(&format!("select {columns} from {table} where 1 = 0"), &[]).ok()?;
            Some(found.column_info().iter().map(|c| (column_name(c.name()), c.oracle_type().clone())).collect::<Vec<_>>())
        });
        let types = types.unwrap_or_else(|| columns.split(',').map(|c| (column_name(c.trim().trim_matches('"')), OracleType::Varchar2(4000))).collect());
        let marks: Vec<String> = (1..=types.len()).map(|i| format!(":r{i}")).collect();
        let mut stmt = self.conn.statement(&format!("{} into {}", sql.trim_end().trim_end_matches(';'), marks.join(", "))).build()?;
        bind(&self.conn, &mut stmt, params)?;
        for (i, (_, kind)) in types.iter().enumerate() {
            stmt.bind(format!("r{}", i + 1).as_str(), &(&None::<String>, kind))?;
        }
        stmt.execute(&[])?;
        rows.columns(types.iter().map(|(n, _)| n.clone()).collect());
        let mut columns: Vec<std::vec::IntoIter<DbValue>> = Vec::new();
        for i in 1..=types.len() {
            let values = stmt.returned_values::<_, Returned>(format!("r{i}").as_str())?;
            columns.push(values.into_iter().map(|v| v.0.unwrap_or_default()).collect::<Vec<_>>().into_iter());
        }
        let mut read = 0;
        while let Some(row) = columns.iter_mut().map(Iterator::next).collect::<Option<Vec<_>>>().filter(|r| !r.is_empty()) {
            read += 1;
            if !rows.row(row) {
                break;
            }
        }
        Ok(read)
    }
}

/// Um valor devolvido pelo `returning`.
struct Returned(Option<DbValue>);

impl oracle::sql_type::FromSql for Returned {
    fn from_sql(v: &SqlValue) -> oracle::Result<Self> {
        from_bank(v).map(|v| Returned(Some(v)))
    }
}

fn deliver(found: oracle::ResultSet<'_, Row>, rows: &mut dyn DbRows) -> Result<u64, Error> {
    rows.columns(found.column_info().iter().map(|c| column_name(c.name())).collect());
    let mut read = 0;
    for row in found {
        read += 1;
        if !rows.row(row?.sql_values().iter().map(from_bank).collect::<Result<_, _>>()?) {
            break;
        }
    }
    Ok(read)
}

fn bind(conn: &oracle::Connection, stmt: &mut Statement, params: &[DbValue]) -> Result<(), Error> {
    for (i, v) in params.iter().enumerate() {
        let name = format!("p{}", i + 1);
        let name = name.as_str();
        let text = |stmt: &mut Statement, s: &str| if s.len() > INLINE_TEXT { stmt.bind(name, &(&s, &OracleType::CLOB)) } else { stmt.bind(name, &s) };
        match v {
            DbValue::Null | DbValue::List(_) => stmt.bind(name, &None::<String>)?,
            // Vale no `boolean` do 23 e no `number(1)` de antes dele.
            DbValue::Bool(b) => stmt.bind(name, &i64::from(*b))?,
            DbValue::Int(n) => stmt.bind(name, n)?,
            DbValue::Float(f) => stmt.bind(name, &(f, &OracleType::BinaryDouble))?,
            // A biblioteca só confere os números com até 19 algarismos de cada lado; os outros vão em
            // texto, que o banco converte sem perder nada.
            DbValue::Decimal(s) if s.trim_start_matches('-').split('.').all(|p| p.len() <= 19) => stmt.bind(name, &(&s.as_str(), &OracleType::Number(0, 0)) as &dyn ToSql)?,
            DbValue::Decimal(s) => stmt.bind(name, &s.as_str())?,
            // Um `raw` vazio seria um nulo.
            DbValue::Bytes(b) if b.is_empty() => stmt.bind(name, &Blob::new(conn)?)?,
            DbValue::Bytes(b) if b.len() > INLINE_BYTES => stmt.bind(name, &(b, &OracleType::BLOB))?,
            DbValue::Bytes(b) => stmt.bind(name, b)?,
            DbValue::Date(d) => stmt.bind(name, &(&day(d, 0, 0)?, &OracleType::Date))?,
            DbValue::Time(s) => match interval(s) {
                Some(t) => stmt.bind(name, &t?)?,
                None => text(stmt, s)?,
            },
            DbValue::DateTime(s) => match stamp(s) {
                // Sem frações, no tipo `date`: comparado com um `timestamp`, o banco converteria a coluna
                // `date` inteira e deixaria de usar o índice dela.
                Some((at, 0, false)) => stmt.bind(name, &(&day(&at.date, seconds(&at), 0)?, &OracleType::Date))?,
                Some((at, nanos, false)) => stmt.bind(name, &(&day(&at.date, seconds(&at), nanos)?, &OracleType::Timestamp(9)))?,
                Some((at, nanos, true)) => stmt.bind(name, &(&day(&at.date, seconds(&at), nanos)?.and_tz_hm_offset(0, 0)?, &OracleType::TimestampTZ(9)))?,
                None => text(stmt, s)?,
            },
            DbValue::Text(s) | DbValue::Json(s) => text(stmt, s)?,
        }
    }
    Ok(())
}

impl DbConnection for Connection {
    fn run(&mut self, sql: &str, params: &[DbValue], rows: Option<&mut dyn DbRows>) -> Result<u64, DbError> {
        if params.iter().any(|p| matches!(p, DbValue::Float(f) if f.is_nan())) {
            return Err(DbError::new(DbErrorKind::Other, "NaN num parâmetro do Oracle"));
        }
        let result = match rows {
            Some(rows) => match returning(sql) {
                Some(columns) => self.run_returning(sql, columns, params, rows),
                None => self.run_query(sql, params, rows),
            },
            None => (|| {
                let mut stmt = self.conn.statement(sql).build()?;
                bind(&self.conn, &mut stmt, params)?;
                if stmt.is_query() {
                    return stmt.query(&[]).map(|_| 0);
                }
                stmt.execute(&[])?;
                if stmt.is_dml() { stmt.row_count() } else { Ok(0) }
            })(),
        };
        result.map_err(|e| self.failed(e))
    }

    fn script(&mut self, sql: &str) -> Result<(), DbError> {
        for one in statements(sql, &DIALECT) {
            let words: Vec<String> = one.split_whitespace().take(2).map(str::to_ascii_lowercase).collect();
            match (words.first().map_or("", String::as_str), words.get(1).map_or("", String::as_str)) {
                ("set", "transaction") => {
                    self.conn.set_autocommit(false);
                    self.alone(&one)?;
                }
                ("commit", _) => self.step(DbStep::Commit)?,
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
        let calls: String = (0..values.len()).map(|i| format!("aylis_session.set_value(:p{}, :p{}); ", i * 2 + 1, i * 2 + 2)).collect();
        let sql = format!("begin {calls}end;");
        let values: Vec<DbValue> = values.iter().flat_map(|(n, v)| [DbValue::Text(n.clone()), DbValue::Text(v.clone())]).collect();
        let mut result = self.run(&sql, &values, None);
        // Na primeira vez, o pacote ainda não existe. Várias conexões juntas podem criá-lo ao mesmo tempo:
        // a que perde a vez (ou vê o pacote mudar) tenta de novo.
        for _ in 0..5 {
            match &result {
                Err(e) if e.code == "6550" && e.message.contains("AYLIS_SESSION") => {
                    SESSION.iter().try_for_each(|s| self.alone(s)).map_err(|e| DbError { message: format!("o session_variables precisa do pacote aylis_session, e não consegui criá-lo: {}", e.message), ..e })?;
                }
                Err(e) if matches!(e.code.as_str(), "4061" | "4065" | "4068" | "6508") => std::thread::sleep(Duration::from_millis(50)),
                _ => return result.map(|_| ()),
            }
            result = self.run(&sql, &values, None);
        }
        result.map(|_| ())
    }

    fn step(&mut self, step: DbStep) -> Result<(), DbError> {
        match step {
            // A transação começa sozinha no primeiro comando.
            DbStep::Begin(level) => {
                self.conn.set_autocommit(false);
                match level {
                    DbIsolation::Default | DbIsolation::ReadCommitted => Ok(()),
                    // O Oracle não tem o `repeatable read`: vale o que garante mais.
                    DbIsolation::RepeatableRead | DbIsolation::Serializable => self.alone("set transaction isolation level serializable"),
                }
            }
            DbStep::Commit => {
                self.conn.commit().map_err(|e| self.failed(e))?;
                self.conn.set_autocommit(true);
                Ok(())
            }
            DbStep::Rollback => {
                self.conn.rollback().map_err(|e| self.failed(e))?;
                self.conn.set_autocommit(true);
                Ok(())
            }
            DbStep::Save(n) => self.alone(&format!("savepoint aylis_{n}")),
            DbStep::RollbackTo(n) => self.alone(&format!("rollback to savepoint aylis_{n}")),
            DbStep::Release(_) => Ok(()),
        }
    }

    fn transaction_open(&mut self) -> bool {
        !self.closed
    }

    fn ping(&mut self) -> Result<(), DbError> {
        self.conn.ping().map_err(|e| self.failed(e))
    }

    fn is_closed(&self) -> bool {
        self.closed
    }
}

// ---------------------------------------------------------------------------
// O texto do `returning`

/// As colunas de um `insert ... returning id, nome` sem o `into`.
fn returning(sql: &str) -> Option<&str> {
    let first = sql.split_whitespace().next()?.to_ascii_lowercase();
    if !matches!(first.as_str(), "insert" | "update" | "delete") {
        return None;
    }
    let lower = sql.to_ascii_lowercase();
    let at = lower.rfind("returning")?;
    let columns = sql[at + "returning".len()..].trim().trim_end_matches(';').trim();
    let alone = lower[..at].ends_with(|c: char| c.is_whitespace() || c == ')') && sql[at + "returning".len()..].starts_with(char::is_whitespace);
    // Só nomes: um texto, um cálculo ou o `into` ficam como estão.
    let names = !columns.is_empty() && columns.split(',').all(|c| { let c = c.trim().trim_matches('"'); !c.is_empty() && c.chars().all(|c| c.is_alphanumeric() || "_$#.".contains(c)) });
    (alone && names).then_some(columns)
}

/// `insert into t (...)`, `update t set`, `delete from t`: o `t`.
fn table_of(sql: &str) -> Option<&str> {
    let mut words = sql.split_whitespace();
    let mut word = words.next()?;
    while matches!(word.to_ascii_lowercase().as_str(), "insert" | "update" | "delete" | "into" | "from") {
        word = words.next()?;
    }
    let name = word.split('(').next()?;
    (!name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || "_$#.\"".contains(c))).then_some(name)
}

// ---------------------------------------------------------------------------
// Os erros

fn error(e: &Error) -> DbError {
    let text = e.to_string();
    let Some(db) = e.db_error() else {
        return DbError::new(DbErrorKind::Other, text);
    };
    // O endereço da ajuda de cada erro só ocuparia o log.
    let message = db.message().lines().filter(|l| !l.starts_with("Help: http")).collect::<Vec<_>>().join("\n");
    let code = db.code();
    if message.contains("DPI-1047") {
        return DbError::new(DbErrorKind::Connection, "não achei o cliente do Oracle neste computador: instale o Instant Client (de 64 bits) e ponha a pasta dele no PATH (no Linux, no ldconfig ou no LD_LIBRARY_PATH)").with_code("DPI-1047");
    }
    // O erro do próprio cliente não tem número: ele está no texto (`DPI-1067`, `ORA-03156`).
    let kind = if message.contains("ORA-03156") || message.contains("ORA-03136") || message.contains("DPI-1067") {
        DbErrorKind::Timeout
    } else if message.contains("DPI-1010") || message.contains("DPI-1080") {
        DbErrorKind::Connection
    } else {
        kind(code)
    };
    let own = message.split_whitespace().next().filter(|w| code == 0 && w.starts_with("DPI-")).map(|w| w.trim_end_matches(':').to_string());
    let message = match kind {
        // O texto do `raise_application_error`, sem o número nem o lugar no código.
        DbErrorKind::Raised => {
            let own = message.strip_prefix(&format!("ORA-{code:05}: ")).unwrap_or(&message);
            own.split("\nORA-").next().unwrap_or(own).to_string()
        }
        _ => hide(&message),
    };
    DbError::new(kind, message).with_code(own.unwrap_or_else(|| code.to_string()))
}

fn kind(code: i32) -> DbErrorKind {
    match code {
        1 => DbErrorKind::Duplicate,
        2291 | 2292 => DbErrorKind::ForeignKey,
        // Nulo, regra, número que não cabe e texto longo demais.
        1400 | 1407 | 2290 | 1438 | 12899 | 1401 | 1426 | 22835 => DbErrorKind::Constraint,
        // Deadlock, linha mudada por outra transação e trava que não se esperou.
        60 | 8177 | 54 | 30006 => DbErrorKind::Conflict,
        1013 | 40 | 51 => DbErrorKind::Timeout,
        20000..=20999 => DbErrorKind::Raised,
        28 | 1012 | 1017 | 1033 | 1034 | 1035 | 1089 | 1090 | 1092 | 2396 | 3113 | 3114 | 3135 | 28000 | 28001 | 28759 | 28860..=29049 | 12150..=12699 => DbErrorKind::Connection,
        _ => DbErrorKind::Other,
    }
}

/// O valor recusado (um e-mail, um CPF) não vai para o log: o 23 o escreve no erro da chave repetida.
fn hide(message: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    for line in message.lines().filter(|l| !l.starts_with("ORA-03301")) {
        let cut = [" due to values (", " with values ("].iter().find_map(|mark| line.find(mark).map(|at| &line[..at]));
        lines.push(cut.unwrap_or(line));
    }
    lines.join("\n")
}

// ---------------------------------------------------------------------------
// Os valores

fn seconds(at: &DateTime) -> u32 {
    at.to_unix().rem_euclid(86_400) as u32
}

fn day(d: &Date, seconds: u32, nanos: u32) -> Result<Timestamp, Error> {
    Timestamp::new(d.year(), d.month().into(), d.day().into(), seconds / 3600, seconds / 60 % 60, seconds % 60, nanos)
}

/// As frações de segundo em bilionésimos.
fn nanos(part: &str) -> Option<u32> {
    let digits = &part[..part.len().min(9)];
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) { None } else { format!("{digits:0<9}").parse().ok() }
}

/// A data e hora, os bilionésimos e se está em UTC.
fn stamp(s: &str) -> Option<(DateTime, u32, bool)> {
    let plain = s.trim_end_matches(['Z', 'z']);
    let at = DateTime::parse_iso(plain)?;
    let part = plain.split_once('.').map_or(Some(0), |(_, p)| nanos(p))?;
    Some((at, part, plain.len() < s.len()))
}

/// `-30:00:01.5` num `interval day to second`: o Oracle não tem um tipo só de hora.
fn interval(s: &str) -> Option<Result<IntervalDS, Error>> {
    let (sign, text) = s.strip_prefix('-').map_or((1, s), |t| (-1, t));
    let (text, part) = text.split_once('.').unwrap_or((text, "0"));
    let mut parts = text.split(':').map(str::parse::<i32>);
    let (h, m, sec) = (parts.next()?.ok()?, parts.next()?.ok()?, parts.next().unwrap_or(Ok(0)).ok()?);
    let part = nanos(part)? as i32;
    parts.next().is_none().then(|| IntervalDS::new(sign * (h / 24), sign * (h % 24), sign * m, sign * sec, sign * part))
}

fn from_bank(v: &SqlValue) -> oracle::Result<DbValue> {
    if v.is_null()? {
        return Ok(DbValue::Null);
    }
    let date = |t: &Timestamp| Date::new(t.year(), t.month() as u8, t.day() as u8).ok_or_else(|| Error::new(ErrorKind::OutOfRange, "a data está fora do alcance"));
    let micros = |t: &Timestamp| i64::from(t.hour() * 3600 + t.minute() * 60 + t.second()) * 1_000_000 + i64::from(t.nanosecond() / 1000);
    Ok(match v.oracle_type()? {
        OracleType::Number(_, scale @ 1..) => {
            // As casas da coluna, como nos outros bancos: `1500.00`, e não `1500`.
            let text = v.get::<String>()?;
            let (whole, part) = text.split_once('.').unwrap_or((&text, ""));
            DbValue::Decimal(format!("{whole}.{part:0<width$}", width = *scale as usize))
        }
        OracleType::Number(..) | OracleType::Int64 | OracleType::UInt64 => {
            let text = v.get::<String>()?;
            text.parse().map_or_else(|_| DbValue::Decimal(text), DbValue::Int)
        }
        OracleType::BinaryFloat => {
            // O número mais curto que volta ao mesmo valor: 0.1, e não 0.10000000149.
            let f = v.get::<f32>()?;
            DbValue::Float(f.to_string().parse().unwrap_or(f64::from(f)))
        }
        OracleType::BinaryDouble | OracleType::Float(_) => DbValue::Float(v.get()?),
        OracleType::Boolean => DbValue::Bool(v.get()?),
        // O `date` do Oracle tem hora.
        OracleType::Date | OracleType::Timestamp(_) | OracleType::TimestampLTZ(_) => {
            let t: Timestamp = v.get()?;
            DbValue::DateTime(stamp_text(date(&t)?, micros(&t), false))
        }
        OracleType::TimestampTZ(_) => {
            const DAY: i64 = 86_400_000_000;
            let t: Timestamp = v.get()?;
            let us = micros(&t) - i64::from(t.tz_offset()) * 1_000_000;
            let day = Date::from_days(date(&t)?.to_days() + us.div_euclid(DAY)).ok_or_else(|| Error::new(ErrorKind::OutOfRange, "a data está fora do alcance"))?;
            DbValue::DateTime(stamp_text(day, us.rem_euclid(DAY), true))
        }
        OracleType::IntervalDS(..) => {
            let t: IntervalDS = v.get()?;
            let total = ((i64::from(t.days()) * 24 + i64::from(t.hours())) * 3600 + i64::from(t.minutes()) * 60 + i64::from(t.seconds())) * 1_000_000 + i64::from(t.nanoseconds() / 1000);
            DbValue::Time(format!("{}{}", if total < 0 { "-" } else { "" }, time_text(total.abs())))
        }
        OracleType::Raw(_) | OracleType::LongRaw | OracleType::BLOB => DbValue::Bytes(v.get()?),
        OracleType::Json => DbValue::Json(v.get()?),
        _ => DbValue::Text(v.get()?),
    })
}

/// O `oracle::Connection` já é `Send`; isto só o confere na compilação.
#[allow(dead_code)]
fn assert_send(c: Connection) -> Arc<dyn Send + Sync> {
    Arc::new(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_never_takes_more_than_it_should() {
        let s = DbSettings { database: "LOJA".into(), connect_timeout: Duration::from_millis(1500), ..Default::default() };
        assert_eq!(address(&s).unwrap(), "(DESCRIPTION=(CONNECT_TIMEOUT=2)(TRANSPORT_CONNECT_TIMEOUT=2)(RETRY_COUNT=0)(ADDRESS=(PROTOCOL=TCP)(HOST=localhost)(PORT=1521))(CONNECT_DATA=(SERVICE_NAME=LOJA)))");
        let out = address(&DbSettings { host: "db".into(), database: "sid:XE".into(), connect_timeout: Duration::ZERO, ..s.clone() }).unwrap();
        assert_eq!(out, "(DESCRIPTION=(ADDRESS=(PROTOCOL=TCPS)(HOST=db)(PORT=2484))(CONNECT_DATA=(SID=XE))(SECURITY=(SSL_SERVER_DN_MATCH=ON)))");
        assert!(address(&DbSettings { database: "x)(HOST=mal".into(), ..s }).is_err());
    }

    #[test]
    fn the_columns_of_a_returning() {
        assert_eq!(returning("insert into t (a) values (:p1) returning id, \"Nome\""), Some("id, \"Nome\""));
        for sql in ["insert into t values (1) returning id into :x", "select returning from t", "insert into t values ('x returning y')", "insert into t values (1)", "update t set returning = 1"] {
            assert_eq!(returning(sql), None, "{sql}");
        }
        assert_eq!((table_of("insert into s.t(a)"), table_of("UPDATE t set"), table_of("delete from \"T\" where")), (Some("s.t"), Some("t"), Some("\"T\"")));
    }

    #[test]
    fn hours_and_dates() {
        assert_eq!(interval("23:59:59.123").unwrap().unwrap(), IntervalDS::new(0, 23, 59, 59, 123_000_000).unwrap());
        assert_eq!(interval("-30:00:01").unwrap().unwrap(), IntervalDS::new(-1, -6, 0, -1, 0).unwrap());
        assert!(interval("agora").is_none() && interval("1:2:3:4").is_none());
        let (_, nanos, utc) = stamp("2026-12-16T10:20:30.5Z").unwrap();
        assert_eq!((nanos, utc), (500_000_000, true));
        assert_eq!(hide("ORA-00001: unique constraint (A.B) violated on table A.T columns (EMAIL) due to values ('x')\nORA-03301: row (EMAIL:'x') already exists\nb"), "ORA-00001: unique constraint (A.B) violated on table A.T columns (EMAIL)\nb");
    }
}
