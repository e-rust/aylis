//! As rotas de um `ApiTable`: a lista por partes, um registro e o delta do `ClientDataSet`.
//!
//! Nenhum texto de quem chama vira SQL: os nomes são conferidos com as colunas da tabela (e vão
//! escritos como o banco os tem), e os valores vão em parâmetros.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use aylis_core::messages::t;
use aylis_db::{Db, DbError, DbErrorKind, DbIsolation, DbRow, DbValue, ToDb};
use serde_json::{Map, Value, json};

use crate::components::{ChangeFn, RouteFn};
use crate::crud::{ApiTableActions, Table, TableJob, TableRoute, items, pairs, sort_item};
use crate::{ApiContext, ApiError, ApiRequest, ApiResponse};

/// O que vai acontecer com um registro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApiChangeKind {
    Insert,
    Update,
    Delete,
}

impl ApiChangeKind {
    fn parse(op: &str) -> Option<Self> {
        Some(match op {
            "insert" => Self::Insert,
            "update" => Self::Update,
            "delete" => Self::Delete,
            _ => return None,
        })
    }

    /// `insert`, `update` ou `delete`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Insert => "insert",
            Self::Update => "update",
            Self::Delete => "delete",
        }
    }

    fn action(self) -> ApiTableActions {
        match self {
            Self::Insert => ApiTableActions::INSERT,
            Self::Update => ApiTableActions::UPDATE,
            Self::Delete => ApiTableActions::DELETE,
        }
    }
}

/// Um registro prestes a ser gravado, no handler de um [`ApiTable`](crate::ApiTable).
#[derive(Clone, Debug, PartialEq)]
pub struct ApiChange {
    /// A tabela, sem o esquema: o mesmo handler pode servir ao mestre e ao detalhe.
    pub table: String,
    pub kind: ApiChangeKind,
    /// A chave do registro (numa inclusão, só se quem chama a deu).
    pub key: Map<String, Value>,
    /// O registro como está no banco, travado até o fim da transação; vazio numa inclusão.
    pub old: Map<String, Value>,
    /// O que vai ser gravado: todos os campos numa inclusão, só os alterados numa alteração. O handler
    /// muda, tira e acrescenta à vontade, em qualquer coluna da tabela.
    pub new: Map<String, Value>,
}

impl ApiChange {
    /// O valor de uma coluna depois de gravar: o novo ou, se não muda, o que já está no banco.
    pub fn value(&self, column: &str) -> Option<&Value> {
        get(&self.new, column).or_else(|| get(&self.old, column))
    }
}

/// O que veio no delta para um registro.
struct Change {
    reference: u64,
    kind: ApiChangeKind,
    /// 0: a tabela; os outros, os detalhes.
    table: usize,
    key: Map<String, Value>,
    old: Map<String, Value>,
    new: Map<String, Value>,
    /// O mestre incluído no mesmo delta, e os pares (campo do detalhe, campo do mestre).
    master: Option<(u64, Vec<(String, String)>)>,
}

/// Por que a gravação parou.
enum Stop {
    /// Um registro foi recusado: volta para a tela, no lugar dele.
    Record(String),
    /// A gravação toda falhou.
    All(ApiError),
}

impl From<DbError> for Stop {
    fn from(e: DbError) -> Self {
        match e.kind {
            DbErrorKind::Raised => Self::Record(e.message),
            DbErrorKind::Constraint => Self::Record(t("Falta um valor obrigatório, ou um deles não é aceito")),
            DbErrorKind::Duplicate | DbErrorKind::ForeignKey => Self::Record(ApiError::from(e).message),
            _ => Self::All(e.into()),
        }
    }
}

impl From<ApiError> for Stop {
    fn from(e: ApiError) -> Self {
        if (400..500).contains(&e.status) { Self::Record(e.message) } else { Self::All(e) }
    }
}

/// As colunas de uma tabela, com os nomes como o banco os tem.
struct Columns {
    all: Vec<String>,
    /// As que a API entrega.
    shown: Vec<String>,
    keys: Vec<String>,
    /// As que quem chama pode gravar.
    writable: Vec<String>,
}

impl Columns {
    fn find(&self, name: &str) -> Option<&String> {
        find(&self.all, name)
    }
}

fn find<'a>(list: &'a [String], name: &str) -> Option<&'a String> {
    list.iter().find(|c| *c == name).or_else(|| list.iter().find(|c| c.eq_ignore_ascii_case(name)))
}

fn get<'a>(map: &'a Map<String, Value>, name: &str) -> Option<&'a Value> {
    map.get(name).or_else(|| map.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v))
}

/// Um comando com os parâmetros dele.
#[derive(Default)]
struct Sql {
    text: String,
    params: Vec<(String, DbValue)>,
}

impl Sql {
    fn param(&mut self, value: DbValue) -> String {
        let name = format!("p{}", self.params.len());
        let mark = format!(":{name}");
        self.params.push((name, value));
        mark
    }

    fn with<T>(&self, run: impl FnOnce(&str, &[(&str, &dyn ToDb)]) -> T) -> T {
        let params: Vec<(&str, &dyn ToDb)> = self.params.iter().map(|(n, v)| (n.as_str(), v as &dyn ToDb)).collect();
        run(&self.text, &params)
    }
}

/// Uma tabela com os detalhes, pronta para atender.
struct Plan {
    table: Arc<Table>,
    /// Na ordem: a tabela e os detalhes.
    checks: Vec<Option<ChangeFn>>,
    columns: Vec<OnceLock<Arc<Columns>>>,
}

/// O handler de uma rota da tabela.
pub(crate) fn handler(form: &str, route: &TableRoute, code: &crate::components::Registry) -> Result<RouteFn, String> {
    let table = &route.table;
    let checks = std::iter::once(&**table)
        .chain(&table.details)
        .map(|d| match d.handler.trim() {
            "" => Ok(None),
            // Sem a conferência, gravar deixaria passar o que ela recusa.
            h => code.change(&format!("{form}.{h}")).map(Some).ok_or_else(|| format!("{form}.{}: o handler {h} não existe no código", d.name)),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let columns = checks.iter().map(|_| OnceLock::new()).collect();
    let (plan, job) = (Plan { table: table.clone(), checks, columns }, route.job);
    Ok(Arc::new(move |request, ctx| match job {
        TableJob::List => plan.list(0, request, ctx),
        TableJob::Details(i) => plan.list(i + 1, request, ctx),
        TableJob::Get => plan.get(request, ctx),
        TableJob::Apply => plan.apply(request, ctx),
    }))
}

fn quote(dialect: &str, name: &str) -> String {
    match dialect {
        "mysql" => format!("`{}`", name.replace('`', "``")),
        "sqlserver" => format!("[{}]", name.replace(']', "]]")),
        // O nome criado sem aspas está em maiúsculas no banco, e o `aylis-db` o devolve em minúsculas.
        "firebird" | "oracle" if !name.chars().any(char::is_uppercase) => format!("\"{}\"", name.to_uppercase().replace('"', "\"\"")),
        _ => format!("\"{}\"", name.replace('"', "\"\"")),
    }
}

/// Um valor do JSON para o banco; uma lista de bytes é um campo binário do `ClientDataSet`.
fn to_db(value: &Value) -> DbValue {
    let bytes = value.as_array().filter(|a| !a.is_empty()).and_then(|a| a.iter().map(|v| v.as_u64().and_then(|n| u8::try_from(n).ok())).collect::<Option<Vec<u8>>>());
    bytes.map_or_else(|| value.to_db(), DbValue::Bytes)
}

/// Uma linha como o `ClientDataSet` a lê: os bytes vão numa lista, e não em base64.
fn to_map(row: &DbRow) -> Map<String, Value> {
    let mut map = match serde_json::to_value(row) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    };
    for (name, value) in row.columns().iter().zip(row.values()) {
        if let DbValue::Bytes(b) = value {
            map.insert(name.clone(), b.iter().map(|n| Value::from(*n)).collect());
        }
    }
    map
}

/// O valor do banco e o que voltou da tela são o mesmo, escrito de outro jeito (`1500` e `"1500.00"`,
/// `1` e `true`, a hora com mais casas).
fn same(bank: &Value, screen: &Value) -> bool {
    let number = |v: &Value| match v {
        Value::Number(n) => n.as_f64(),
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        Value::String(s) => s.parse::<f64>().ok(),
        _ => None,
    };
    if bank == screen {
        return true;
    }
    match (bank, screen) {
        (Value::String(a), Value::String(b)) => {
            let zeros = |s: &str| if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s.to_string() };
            let is_time = |s: &str| s.len() >= 19 && s.as_bytes()[10] == b'T';
            // A tela guarda até o milissegundo.
            let cut = |s: &str| zeros(&s.trim_end_matches('Z').chars().take(23).collect::<String>());
            if is_time(a) && is_time(b) { cut(a) == cut(b) } else { number(bank).is_some() && number(screen).is_some() && zeros(a) == zeros(b) }
        }
        // Um campo JSON, que a tela guarda em texto.
        (Value::Object(_) | Value::Array(_), Value::String(text)) => serde_json::from_str::<Value>(text).is_ok_and(|v| v == *bank),
        _ => number(bank).is_some() && number(bank) == number(screen),
    }
}

/// Num registro novo, o banco é que dá esta chave.
fn is_generated(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::Number(n)) => n.as_i64().is_some_and(|n| n < 0),
        Some(Value::String(s)) => s.is_empty(),
        _ => false,
    }
}

impl Plan {
    fn at(&self, i: usize) -> &Table {
        if i == 0 { &self.table } else { &self.table.details[i - 1] }
    }

    fn columns(&self, db: &Db, i: usize) -> Result<Arc<Columns>, ApiError> {
        if let Some(c) = self.columns[i].get() {
            return Ok(c.clone());
        }
        let table = self.at(i);
        let all = db.columns(&format!("select * from {} where 1 = 0", table.table.trim()), &[])?;
        let exact = |property: &str, names: Vec<&str>| -> Result<Vec<String>, ApiError> {
            names.into_iter().map(|n| find(&all, n).cloned().ok_or_else(|| ApiError::internal(format!("{}: {property}: a tabela {} não tem a coluna {n}", table.name, table.table)))).collect()
        };
        let keys = exact("key_fields", table.keys())?;
        let links = exact("master_fields", if i == 0 { Vec::new() } else { pairs("", &table.master_fields).unwrap_or_default().into_iter().map(|(own, _)| own).collect() })?;
        let fixed = exact("scope", pairs("", &table.scope).unwrap_or_default().into_iter().map(|(c, _)| c).collect())?;
        let read_only = exact("read_only_fields", items(&table.read_only_fields))?;
        exact("filter_fields", items(&table.filter_fields))?;
        let mut shown = if table.fields.trim() == "*" { all.clone() } else { exact("fields", items(&table.fields))? };
        // Sem a chave, a tela não teria como gravar; sem a ligação, o detalhe não acharia o mestre.
        for name in keys.iter().chain(&links) {
            if !shown.contains(name) {
                shown.push(name.clone());
            }
        }
        let writable = shown.iter().filter(|c| !read_only.contains(c) && !fixed.contains(c)).cloned().collect();
        let columns = Arc::new(Columns { all, shown, keys, writable });
        Ok(self.columns[i].get_or_init(|| columns).clone())
    }

    /// O nome de uma coluna como se escreve neste banco, com `alias` na frente.
    fn column(&self, db: &Db, columns: &Columns, alias: &str, name: &str) -> Result<String, ApiError> {
        let name = columns.find(name).ok_or_else(|| ApiError::internal(format!("{}: não há a coluna {name}", self.table.name)))?;
        let quoted = quote(db.dialect(), name);
        Ok(if alias.is_empty() { quoted } else { format!("{alias}.{quoted}") })
    }

    /// Os valores do `scope` de quem chama. Sem um deles, não há o que mostrar.
    fn scope<'a>(&self, table: &'a Table, ctx: &ApiContext) -> Result<Vec<(&'a str, DbValue)>, ApiError> {
        let list = pairs("scope", &table.scope).map_err(ApiError::internal)?;
        list.into_iter().map(|(column, who)| Ok((column, DbValue::Text(ctx.who(who.trim_start_matches('@')).filter(|v| !v.is_empty()).ok_or_else(ApiError::forbidden)?)))).collect()
    }

    /// O que prende a tabela `i` (o `t0` da consulta) aos registros de quem chama.
    fn limits(&self, db: &Db, i: usize, ctx: &ApiContext, sql: &mut Sql) -> Result<Vec<String>, ApiError> {
        let columns = self.columns(db, i)?;
        let mut out = Vec::new();
        for (name, value) in self.scope(self.at(i), ctx)? {
            out.push(format!("{} = {}", self.column(db, &columns, "t0", name)?, sql.param(value)));
        }
        if i > 0 {
            let scope = self.scope(&self.table, ctx)?;
            if !scope.is_empty() {
                let master = self.columns(db, 0)?;
                let mut inner = Vec::new();
                for (own, to) in pairs("master_fields", &self.at(i).master_fields).map_err(ApiError::internal)? {
                    inner.push(format!("{} = {}", self.column(db, &master, "m", to)?, self.column(db, &columns, "t0", own)?));
                }
                for (name, value) in scope {
                    inner.push(format!("{} = {}", self.column(db, &master, "m", name)?, sql.param(value)));
                }
                out.push(format!("exists (select 1 from {} m where {})", self.table.table.trim(), inner.join(" and ")));
            }
        }
        Ok(out)
    }

    fn select(&self, db: &Db, i: usize, hint: &str) -> Result<String, ApiError> {
        let columns = self.columns(db, i)?;
        let names: Vec<String> = columns.shown.iter().map(|c| format!("t0.{}", quote(db.dialect(), c))).collect();
        Ok(format!("select {} from {} t0{hint}", names.join(", "), self.at(i).table.trim()))
    }

    // -----------------------------------------------------------------------
    // A leitura

    fn list(&self, i: usize, request: &ApiRequest, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {
        let db = ctx.db()?;
        let (table, columns) = (self.at(i), self.columns(&db, i)?);
        let mut sql = Sql::default();
        let mut wheres = self.limits(&db, i, ctx, &mut sql)?;
        let mut from_caller = i > 0;
        if i > 0 {
            for (own, to) in pairs("master_fields", &table.master_fields).map_err(ApiError::internal)? {
                let key = self.table.keys().into_iter().find(|k| k.eq_ignore_ascii_case(to)).unwrap_or(to);
                let value = request.required::<String>(key)?;
                wheres.push(format!("{} = {}", self.column(&db, &columns, "t0", own)?, sql.param(DbValue::Text(value))));
            }
        }
        for field in items(&table.filter_fields) {
            let Some(value) = request.optional::<String>(field)? else { continue };
            from_caller = true;
            let test = if value.contains('%') { "like" } else { "=" };
            wheres.push(format!("{} {test} {}", self.column(&db, &columns, "t0", field)?, sql.param(DbValue::Text(value))));
        }
        let asked = request.optional::<String>("sort")?.unwrap_or_default();
        let mut order: Vec<(String, bool)> = Vec::new();
        for item in items(if asked.trim().is_empty() { &table.order_by } else { &asked }) {
            let found = sort_item(item).and_then(|(name, down)| Some((find(&columns.shown, name)?.clone(), down)));
            order.push(found.ok_or_else(|| ApiError::invalid("sort", t("valor inválido")))?);
        }
        // A chave no fim: sem ela, dois iguais poderiam trocar de lugar entre uma parte e outra.
        for key in &columns.keys {
            if !order.iter().any(|(name, _)| name == key) {
                order.push((key.clone(), false));
            }
        }
        let order: Vec<String> = order.iter().map(|(name, down)| format!("t0.{}{}", quote(db.dialect(), name), if *down { " desc" } else { "" })).collect();
        let (limit, offset) = (request.required::<i64>("limit")?, request.required::<i64>("offset")?);
        // Um a mais, só para saber se há.
        let (count, skip) = (sql.param(DbValue::Int(limit + 1)), sql.param(DbValue::Int(offset)));
        let page = if matches!(db.dialect(), "sqlserver" | "firebird" | "oracle") { format!("offset {skip} rows fetch next {count} rows only") } else { format!("limit {count} offset {skip}") };
        let filter = if wheres.is_empty() { String::new() } else { format!(" where {}", wheres.join(" and ")) };
        sql.text = format!("{}{filter} order by {} {page}", self.select(&db, i, "")?, order.join(", "));
        let mut rows = sql.with(|text, params| db.query(text, params)).map_err(|e| refused(e, from_caller))?;
        let has_more = rows.len() as i64 > limit;
        rows.truncate(limit as usize);
        Ok(ApiResponse::json(&json!({ "rows": rows.iter().map(to_map).collect::<Vec<_>>(), "has_more": has_more })))
    }

    fn get(&self, request: &ApiRequest, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {
        let db = ctx.db()?;
        let key = self.table.keys().into_iter().map(|k| Ok((k.to_string(), Value::String(request.required::<String>(k)?)))).collect::<Result<_, ApiError>>()?;
        let found = self.read(&db, 0, &key, ctx, false)?.map_err(|e| refused(e, true))?;
        found.map(|row| ApiResponse::json(&row)).ok_or_else(|| ApiError::not_found(&t("registro")))
    }

    /// O registro da chave, se quem chama o alcança. Com `lock`, ninguém mais o muda até o fim da
    /// transação.
    #[allow(clippy::type_complexity)]
    fn read(&self, db: &Db, i: usize, key: &Map<String, Value>, ctx: &ApiContext, lock: bool) -> Result<Result<Option<Map<String, Value>>, DbError>, ApiError> {
        let mut sql = Sql::default();
        let mut wheres = self.limits(db, i, ctx, &mut sql)?;
        wheres.extend(self.key_is(db, i, key, "t0", &mut sql)?);
        let (hint, end) = match (lock, db.dialect()) {
            (true, "sqlserver") => (" with (updlock, rowlock)", ""),
            (true, "postgres" | "mysql" | "oracle") => ("", " for update"),
            (true, "firebird") => ("", " with lock"),
            // O SQLite já deixa um gravar por vez.
            _ => ("", ""),
        };
        sql.text = format!("{} where {}{end}", self.select(db, i, hint)?, wheres.join(" and "));
        Ok(sql.with(|text, params| db.first(text, params)).map(|row| row.as_ref().map(to_map)))
    }

    fn key_is(&self, db: &Db, i: usize, key: &Map<String, Value>, alias: &str, sql: &mut Sql) -> Result<Vec<String>, ApiError> {
        let columns = self.columns(db, i)?;
        columns
            .keys
            .iter()
            .map(|name| {
                let value = get(key, name).filter(|v| !v.is_null()).ok_or_else(|| ApiError::invalid("changes", format!("falta a chave {name}")))?;
                Ok(format!("{} = {}", self.column(db, &columns, alias, name)?, sql.param(to_db(value))))
            })
            .collect()
    }

    // -----------------------------------------------------------------------
    // A gravação

    fn parse(&self, request: &ApiRequest) -> Result<Vec<Change>, ApiError> {
        let top = request.optional::<String>("data_set")?.unwrap_or_default();
        let list = request.required::<Vec<Value>>("changes")?;
        let map = |v: &Value| v.as_object().cloned().unwrap_or_default();
        list.iter()
            .map(|c| {
                let wrong = |what: &str| ApiError::invalid("changes", format!("{}: {what}", t("valor inválido")));
                let data_set = c["data_set"].as_str().unwrap_or_default();
                // O nome que a tela dá ao principal vale; o detalhe é achado pelo dele.
                let table = if data_set.is_empty() || data_set.eq_ignore_ascii_case(&top) {
                    0
                } else {
                    match self.table.details.iter().position(|d| d.enabled && d.is_for(data_set)) {
                        Some(i) => i + 1,
                        None if self.table.is_for(data_set) => 0,
                        None => return Err(wrong(&format!("data_set {data_set}"))),
                    }
                };
                let kind = c["op"].as_str().and_then(ApiChangeKind::parse).ok_or_else(|| wrong("op"))?;
                if !self.at(table).actions.contains(kind.action()) {
                    return Err(ApiError::forbidden());
                }
                let master = c["master"].as_object().and_then(|m| {
                    let fields = m.get("fields")?.as_object()?.iter().filter_map(|(d, m)| Some((d.clone(), m.as_str()?.to_string()))).collect();
                    Some((m.get("ref")?.as_u64()?, fields))
                });
                Ok(Change { reference: c["ref"].as_u64().ok_or_else(|| wrong("ref"))?, kind, table, key: map(&c["key"]), old: map(&c["old"]), new: map(&c["new"]), master })
            })
            .collect()
    }

    fn apply(&self, request: &ApiRequest, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {
        let changes = self.parse(request)?;
        let db = ctx.db()?;
        let mut stopped = 0;
        let done = db.transaction_retry(DbIsolation::Default, 3, |db| {
            // O que o banco deu a cada registro incluído, para os detalhes dele.
            let mut made: HashMap<u64, Map<String, Value>> = HashMap::new();
            let mut results = Vec::with_capacity(changes.len());
            for change in &changes {
                stopped = change.reference;
                let values = self.write(db, change, &made, ctx)?;
                let mut result = json!({ "ref": change.reference });
                if !values.is_empty() {
                    result["values"] = Value::Object(values.clone());
                }
                results.push(result);
                if change.kind == ApiChangeKind::Insert {
                    let mut row = change.new.clone();
                    row.extend(values);
                    made.insert(change.reference, row);
                }
            }
            Ok::<_, Stop>(results)
        });
        match done {
            Ok(results) => Ok(ApiResponse::json(&json!({ "results": results }))),
            // Só o que falhou volta: um registro sem resultado continua pendente na tela.
            Err(Stop::Record(message)) => Ok(ApiResponse::json(&json!({ "results": [{ "ref": stopped, "error": message }] }))),
            Err(Stop::All(e)) => Err(e),
        }
    }

    /// Grava um registro. Devolve o que o banco mudou no que veio.
    fn write(&self, db: &Db, change: &Change, made: &HashMap<u64, Map<String, Value>>, ctx: &ApiContext) -> Result<Map<String, Value>, Stop> {
        let i = change.table;
        let (table, columns) = (self.at(i), self.columns(db, i)?);
        let mut sent = change.new.clone();
        if let Some((master, fields)) = &change.master {
            let row = made.get(master).ok_or_else(|| ApiError::invalid("changes", t("valor inválido")))?;
            for (own, to) in fields {
                if let Some(value) = get(row, to) {
                    sent.retain(|n, _| !n.eq_ignore_ascii_case(own));
                    sent.insert(own.clone(), value.clone());
                }
            }
        }
        let old = if change.kind == ApiChangeKind::Insert {
            Map::new()
        } else {
            let changed = || Stop::Record(t("Outra pessoa mudou ou excluiu este registro depois que você o abriu: carregue de novo"));
            let row = self.read(db, i, &change.key, ctx, true)??.ok_or_else(changed)?;
            // O que a tela tinha e não é da tabela (um nome trazido de outra) não se confere.
            if change.old.iter().any(|(name, value)| get(&row, name).is_some_and(|now| !same(now, value))) {
                return Err(changed());
            }
            row
        };
        let new = sent.iter().filter_map(|(name, value)| Some((find(&columns.writable, name)?.clone(), value.clone()))).collect();
        let key = columns.keys.iter().filter_map(|k| Some((k.clone(), get(&change.key, k)?.clone()))).filter(|(_, v)| change.kind != ApiChangeKind::Insert || !is_generated(Some(v))).collect();
        let mut record = ApiChange { table: table.short_name().to_string(), kind: change.kind, key, old, new };
        if let Some(check) = &self.checks[i] {
            check(&mut record, db, ctx)?;
        }
        if change.kind == ApiChangeKind::Delete {
            let mut sql = Sql::default();
            let wheres = self.key_is(db, i, &change.key, "", &mut sql)?;
            sql.text = format!("delete from {} where {}", table.table.trim(), wheres.join(" and "));
            sql.with(|text, params| db.execute(text, params))?;
            return Ok(Map::new());
        }
        let mut new: Vec<(String, DbValue)> = Vec::new();
        for (name, value) in &record.new {
            let name = columns.find(name).ok_or_else(|| ApiError::internal(format!("{}: a tabela {} não tem a coluna {name}", table.name, table.table)))?;
            new.push((name.clone(), to_db(value)));
        }
        let key = if change.kind == ApiChangeKind::Insert {
            for (column, value) in self.scope(table, ctx)? {
                let name = columns.find(column).cloned().unwrap_or_default();
                new.retain(|(n, _)| *n != name);
                new.push((name, value));
            }
            self.insert(db, table, &columns, new, &record.new)?
        } else {
            if !new.is_empty() {
                let mut sql = Sql::default();
                let sets: Vec<String> = new.into_iter().map(|(name, value)| format!("{} = {}", quote(db.dialect(), &name), sql.param(value))).collect();
                let wheres = self.key_is(db, i, &change.key, "", &mut sql)?;
                sql.text = format!("update {} set {} where {}", table.table.trim(), sets.join(", "), wheres.join(" and "));
                sql.with(|text, params| db.execute(text, params))?;
            }
            columns.keys.iter().filter_map(|k| Some((k.clone(), get(&record.new, k).or_else(|| get(&change.key, k))?.clone()))).collect()
        };
        // Lido de volta: o que uma trigger ou um valor padrão mudou, e se ele ficou ao alcance de quem
        // gravou (um item posto no pedido de outra empresa).
        let row = self.read(db, i, &key, ctx, false)??.ok_or_else(|| Stop::Record(t("O registro ficaria fora do que você pode ver")))?;
        Ok(change.new.iter().filter_map(|(name, before)| Some((name.clone(), get(&row, name).filter(|now| !same(now, before))?.clone()))).collect())
    }

    /// Inclui e devolve a chave.
    fn insert(&self, db: &Db, table: &Table, columns: &Columns, mut new: Vec<(String, DbValue)>, given: &Map<String, Value>) -> Result<Map<String, Value>, Stop> {
        let generated = match columns.keys.as_slice() {
            [key] if is_generated(get(given, key)) => Some(key),
            _ => None,
        };
        if let Some(key) = generated {
            new.retain(|(name, _)| name != key);
        }
        let dialect = db.dialect();
        let mut sql = Sql::default();
        let names: Vec<String> = new.iter().map(|(name, _)| quote(dialect, name)).collect();
        let marks: Vec<String> = new.into_iter().map(|(_, value)| sql.param(value)).collect();
        let (names, values) = match (names.is_empty(), dialect) {
            (true, "mysql") => ("()".to_string(), "values ()".to_string()),
            // O Oracle não tem o `default values`: uma coluna qualquer com o padrão dela.
            (true, "oracle") => (format!("({})", quote(dialect, generated.or(columns.all.first()).map_or("", String::as_str))), "values (default)".to_string()),
            (true, _) => (String::new(), "default values".to_string()),
            _ => (format!("({})", names.join(", ")), format!("values ({})", marks.join(", "))),
        };
        let into = format!("insert into {} {names}", table.table.trim());
        let Some(key) = generated else {
            sql.text = format!("{into} {values}");
            sql.with(|text, params| db.execute(text, params))?;
            return Ok(columns.keys.iter().filter_map(|k| Some((k.clone(), get(given, k)?.clone()))).collect());
        };
        let quoted = quote(dialect, key);
        let value: Option<DbValue> = match dialect {
            "mysql" => {
                sql.text = format!("{into} {values}");
                sql.with(|text, params| db.execute(text, params))?;
                db.first("select last_insert_id()", &[])?.and_then(|r| r.values().first().cloned())
            }
            // Pela tabela em memória: o `output` direto é recusado numa tabela com triggers.
            "sqlserver" => {
                sql.text = format!("set nocount on; declare @made table (k nvarchar(200)); {into} output inserted.{quoted} into @made {values}; select k from @made");
                sql.with(|text, params| db.first(text, params))?.and_then(|r| r.values().first().cloned())
            }
            _ => {
                sql.text = format!("{into} {values} returning {quoted}");
                sql.with(|text, params| db.first(text, params))?.and_then(|r| r.values().first().cloned())
            }
        };
        let value = match value {
            Some(DbValue::Text(s)) => s.parse::<i64>().map_or(Value::String(s), Value::from),
            Some(DbValue::Int(n)) => Value::from(n),
            _ => return Err(Stop::All(ApiError::internal(format!("{}: o banco não deu a chave {key} do registro novo", table.name)))),
        };
        Ok(std::iter::once((key.clone(), value)).collect())
    }
}

/// Um valor que o banco não entende onde ele foi posto é um engano de quem chama.
fn refused(e: DbError, from_caller: bool) -> ApiError {
    match e.kind {
        DbErrorKind::Other | DbErrorKind::Constraint if from_caller => ApiError { detail: e.to_string(), ..ApiError::bad_request(t("valor inválido")) },
        _ => e.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_value_written_in_another_way() {
        for (bank, screen) in [(json!(1500), json!("1500.00")), (json!(0.5), json!("0.50")), (json!(1), json!(true)), (json!("2026-12-16T10:20:30.123456"), json!("2026-12-16T10:20:30.123")), (json!("2026-12-16T10:20:30"), json!("2026-12-16T10:20:30.000")), (json!({"a": 1}), json!("{\"a\": 1}")), (Value::Null, Value::Null)] {
            assert!(same(&bank, &screen), "{bank} {screen}");
        }
        for (bank, screen) in [(json!("01"), json!("1")), (json!(2), json!(true)), (Value::Null, json!("")), (json!("a"), json!("b")), (json!("2026-12-16T10:20:30"), json!("2026-12-16T10:20:31"))] {
            assert!(!same(&bank, &screen), "{bank} {screen}");
        }
        assert!(is_generated(Some(&json!(-3))) && is_generated(None) && !is_generated(Some(&json!(7))));
        assert_eq!(to_db(&json!([1, 255])), DbValue::Bytes(vec![1, 255]));
    }
}
