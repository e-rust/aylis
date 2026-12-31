//! Uma conexão em uso: as consultas, os comandos e as transações.

use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

use aylis_core::providers::{DbError, DbErrorKind, DbIsolation, DbRows, DbStep, DbValue};
use serde::de::DeserializeOwned;

use crate::pool::{Conn, DbPool};
use crate::sql;
use crate::value::{DbRow, FromDb, ToDb, wrong_type};

/// Os parâmetros de um comando: o nome, como no `:nome` do texto, e o valor.
pub type DbParams<'a> = &'a [(&'a str, &'a dyn ToDb)];

/// Uma conexão do pool; volta para ele ao sair de uso. Cada comando vale por si, ou todos juntos
/// dentro do [`transaction`](Self::transaction).
///
/// ```ignore
/// let db = ctx.db()?;
/// let clientes: Vec<Cliente> = db.query_as("select id, nome from clientes where ativo = :ativo", &[("ativo", &true)])?;
/// ```
pub struct Db {
    pool: DbPool,
    source: String,
    /// Só falta depois de devolvida.
    conn: RefCell<Option<Conn>>,
    /// Quantas transações abertas, uma dentro da outra.
    depth: Cell<u32>,
    /// O erro que deixou a transação sem conserto.
    lost: RefCell<Option<DbError>>,
    /// O banco pediu para refazer a transação.
    conflict: Cell<bool>,
    /// Um script pode ter mexido na conexão (uma transação aberta, o usuário gravado).
    dirty: Cell<bool>,
    /// Veja o [`Db::set_quiet`].
    quiet: Cell<bool>,
}

fn reading() -> DbError {
    DbError::new(DbErrorKind::Other, "a conexão está lendo uma consulta (o each): dentro dele, use outra conexão")
}

impl Db {
    pub(crate) fn new(pool: DbPool, conn: Conn, source: String) -> Self {
        Self { pool, source, conn: RefCell::new(Some(conn)), depth: Cell::new(0), lost: RefCell::default(), conflict: Cell::new(false), dirty: Cell::new(false), quiet: Cell::new(false) }
    }

    /// O banco: `postgres`, `mysql`, `sqlserver`, `firebird`, `oracle` ou `sqlite`.
    pub fn dialect(&self) -> &'static str {
        self.pool.dialect()
    }

    /// Deixa fora das medidas e do registro o que esta conexão rodar daqui em diante, menos os erros.
    /// É para a consulta que se repete o tempo todo sozinha (uma leitura de fila): ela esconderia as
    /// que importam.
    pub fn set_quiet(&self, quiet: bool) {
        self.quiet.set(quiet);
    }

    // -----------------------------------------------------------------------
    // Consultas e comandos

    /// As linhas de uma consulta.
    pub fn query(&self, sql: &str, params: DbParams) -> Result<Vec<DbRow>, DbError> {
        let mut rows = Vec::new();
        self.each(sql, params, |row| {
            rows.push(row);
            Ok::<_, DbError>(true)
        })?;
        Ok(rows)
    }

    /// As linhas, cada uma numa `struct` (com `#[derive(Deserialize)]`) ou numa tupla.
    pub fn query_as<T: DeserializeOwned>(&self, sql: &str, params: DbParams) -> Result<Vec<T>, DbError> {
        self.query(sql, params)?.iter().map(DbRow::to).collect()
    }

    /// A primeira linha; `None`: nenhuma.
    pub fn first(&self, sql: &str, params: DbParams) -> Result<Option<DbRow>, DbError> {
        let mut found = None;
        self.each(sql, params, |row| {
            // Lê até o fim: um `insert ... returning` parado no meio não termina em todo banco.
            found.get_or_insert(row);
            Ok::<_, DbError>(true)
        })?;
        Ok(found)
    }

    /// A primeira linha numa `struct` ou numa tupla.
    pub fn first_as<T: DeserializeOwned>(&self, sql: &str, params: DbParams) -> Result<Option<T>, DbError> {
        self.first(sql, params)?.map(|r| r.to()).transpose()
    }

    /// O valor da primeira coluna da primeira linha (um `count(*)`, o código de um `returning`).
    /// Sem linha nenhuma, é um erro; peça um `Option` para receber `None`.
    pub fn value<T: FromDb>(&self, sql: &str, params: DbParams) -> Result<T, DbError> {
        let Some(row) = self.first(sql, params)? else {
            return T::from_db(&DbValue::Null).ok_or_else(|| DbError::new(DbErrorKind::Other, "a consulta não achou nada (use Option)"));
        };
        let (Some(name), Some(value)) = (row.names.first(), row.values.first()) else {
            return Err(DbError::new(DbErrorKind::Other, "o comando não devolveu colunas"));
        };
        T::from_db(value).ok_or_else(|| wrong_type::<T>(name, value))
    }

    /// Os nomes das colunas de uma consulta, mesmo sem linha nenhuma.
    pub fn columns(&self, sql: &str, params: DbParams) -> Result<Vec<String>, DbError> {
        struct Names(Vec<String>);
        impl DbRows for Names {
            fn columns(&mut self, names: Vec<String>) {
                self.0 = names;
            }
            fn row(&mut self, _: Vec<DbValue>) -> bool {
                true
            }
        }
        let mut names = Names(Vec::new());
        self.run(sql, params, Some(&mut names))?;
        Ok(names.0)
    }

    /// Uma linha por vez, sem guardar todas na memória: um relatório grande. `false` para de ler.
    /// Enquanto lê, a conexão está ocupada: um comando ali dentro usa outra.
    pub fn each<E: From<DbError>>(&self, sql: &str, params: DbParams, job: impl FnMut(DbRow) -> Result<bool, E>) -> Result<(), E> {
        struct Reader<F, E> {
            names: Arc<Vec<String>>,
            job: F,
            error: Option<E>,
        }
        impl<F: FnMut(DbRow) -> Result<bool, E>, E> DbRows for Reader<F, E> {
            fn columns(&mut self, names: Vec<String>) {
                self.names = Arc::new(names);
            }
            fn row(&mut self, values: Vec<DbValue>) -> bool {
                (self.job)(DbRow { names: self.names.clone(), values }).unwrap_or_else(|e| {
                    self.error = Some(e);
                    false
                })
            }
        }
        let mut reader = Reader { names: Arc::default(), job, error: None };
        let done = self.run(sql, params, Some(&mut reader));
        match reader.error {
            Some(e) => Err(e),
            None => done.map(|_| ()).map_err(E::from),
        }
    }

    /// Um `insert`, `update` ou `delete`: quantas linhas mudou.
    pub fn execute(&self, sql: &str, params: DbParams) -> Result<u64, DbError> {
        self.run(sql, params, None)
    }

    /// Vários comandos num texto só, sem parâmetros (criar tabelas, um script de atualização). No SQL
    /// Server, o `GO` sozinho na linha separa os lotes; no Oracle, a `/`; no Firebird vale o `SET TERM`.
    pub fn script(&self, sql: &str) -> Result<(), DbError> {
        self.dirty.set(true);
        self.timed(sql, |conn| conn.raw.script(sql).map(|()| 0)).map(|_| ())
    }

    fn run(&self, text: &str, params: DbParams, rows: Option<&mut dyn DbRows>) -> Result<u64, DbError> {
        let dialect = &self.pool.0.dialect;
        if sql::changes_transaction(text, dialect) {
            return Err(DbError::new(DbErrorKind::Other, "use o transaction: ele confirma, desfaz e devolve a conexão limpa"));
        }
        if sql::changes_session(text) {
            self.dirty.set(true);
        }
        let params: Vec<(&str, DbValue)> = params.iter().map(|(n, v)| (*n, v.to_db())).collect();
        let varchar = self.pool.0.settings.text_as_varchar && dialect.placeholder == aylis_core::providers::DbPlaceholder::AtP;
        let (sql, values) = sql::bind_with(text, &params, dialect, varchar).map_err(|e| DbError { statement: sql::shape(text, dialect), ..e })?;
        self.timed(text, |conn| conn.raw.run(&sql, &values, rows))
    }

    /// Roda na conexão, mede e cuida do que um erro faz com a transação.
    fn timed(&self, text: &str, job: impl FnOnce(&mut Conn) -> Result<u64, DbError>) -> Result<u64, DbError> {
        if let Some(e) = &*self.lost.borrow() {
            return Err(DbError { message: format!("a transação já tinha falhado: {}", e.message), ..e.clone() });
        }
        let shape = sql::shape(text, &self.pool.0.dialect);
        let began = Instant::now();
        let result = {
            let mut conn = self.conn.try_borrow_mut().map_err(|_| reading())?;
            job(conn.as_mut().ok_or_else(reading)?)
        };
        let error = result.as_ref().err().map(|e| e.message.as_str());
        if error.is_some() || !self.quiet.get() {
            self.pool.0.monitor.record(&self.source, &shape, *result.as_ref().unwrap_or(&0), began.elapsed(), error);
        }
        result.map_err(|mut e| {
            e.statement = shape;
            self.failed(&e);
            e
        })
    }

    /// Depois de um erro, a transação pode já não existir no banco: seguir gravaria só o resto, fora
    /// dela.
    fn failed(&self, e: &DbError) {
        if e.kind == DbErrorKind::Conflict {
            self.conflict.set(true);
        }
        if self.depth.get() > 0 && (self.pool.0.dialect.error_ends_transaction || whole(e) || !self.still_open()) {
            *self.lost.borrow_mut() = Some(e.clone());
        }
    }

    fn still_open(&self) -> bool {
        self.conn.try_borrow_mut().is_ok_and(|mut c| c.as_mut().is_some_and(|c| c.raw.transaction_open()))
    }

    // -----------------------------------------------------------------------
    // Transações

    /// Roda tudo numa transação: com `Ok`, confirma; com `Err` (ou num pânico), desfaz.
    ///
    /// ```ignore
    /// db.transaction(|db| {
    ///     db.execute("update contas set saldo = saldo - :v where id = :de", &[("v", &valor), ("de", &de)])?;
    ///     db.execute("update contas set saldo = saldo + :v where id = :para", &[("v", &valor), ("para", &para)])?;
    ///     Ok(())
    /// })?;
    /// ```
    ///
    /// Uma dentro de outra desfaz só a parte dela.
    pub fn transaction<T, E: From<DbError>>(&self, job: impl FnOnce(&Db) -> Result<T, E>) -> Result<T, E> {
        self.transaction_at(DbIsolation::Default, job)
    }

    /// A mesma, dizendo quanto ela enxerga das outras. Só vale na de fora.
    pub fn transaction_at<T, E: From<DbError>>(&self, isolation: DbIsolation, job: impl FnOnce(&Db) -> Result<T, E>) -> Result<T, E> {
        // No `Err` e no pânico, desfaz ao sair.
        struct Open<'a>(&'a Db, u32, bool);
        impl Drop for Open<'_> {
            fn drop(&mut self) {
                if self.2 {
                    self.0.roll_back(self.1);
                }
            }
        }
        let depth = self.begin(isolation)?;
        let mut open = Open(self, depth, true);
        let value = job(self)?;
        open.2 = false;
        self.finish(depth)?;
        Ok(value)
    }

    /// A mesma, refeita do começo até `times` vezes quando o banco a desfaz por outra ao mesmo tempo
    /// (o deadlock, o `serializable`). O `job` roda de novo: só o que é do banco pode estar nele.
    pub fn transaction_retry<T, E: From<DbError>>(&self, isolation: DbIsolation, times: u32, mut job: impl FnMut(&Db) -> Result<T, E>) -> Result<T, E> {
        for tried in 1.. {
            let result = self.transaction_at(isolation, &mut job);
            // Dentro de outra, quem refaz é a de fora.
            if result.is_ok() || self.depth.get() > 0 || !self.conflict.get() || tried >= times {
                return result;
            }
            // Cada thread espera um pouco diferente: as que se cruzaram não voltam juntas.
            std::thread::sleep(Duration::from_millis(u64::from(tried) * 5 + spread(tried)));
        }
        unreachable!("o laço só termina pelo return")
    }

    fn step(&self, step: DbStep) -> Result<(), DbError> {
        let mut conn = self.conn.try_borrow_mut().map_err(|_| reading())?;
        conn.as_mut().ok_or_else(reading)?.raw.step(step)
    }

    fn begin(&self, isolation: DbIsolation) -> Result<u32, DbError> {
        let depth = self.depth.get();
        if depth == 0 {
            self.conflict.set(false);
            self.lost.borrow_mut().take();
            self.step(DbStep::Begin(isolation))?;
        } else {
            if let Some(e) = &*self.lost.borrow() {
                return Err(e.clone());
            }
            self.step(DbStep::Save(depth))?;
        }
        self.depth.set(depth + 1);
        Ok(depth)
    }

    fn finish(&self, depth: u32) -> Result<(), DbError> {
        // Um comando falhou e o app não ligou: o banco não vai gravar, então não deu certo.
        let lost = self.lost.borrow().clone();
        if let Some(e) = lost {
            self.roll_back(depth);
            return Err(e);
        }
        if depth > 0 {
            self.step(DbStep::Release(depth))?;
            self.depth.set(depth);
            return Ok(());
        }
        if let Err(e) = self.step(DbStep::Commit) {
            if e.kind == DbErrorKind::Conflict {
                self.conflict.set(true);
            }
            self.roll_back(0);
            return Err(e);
        }
        self.depth.set(0);
        self.pool.0.totals.commits.fetch_add(1, Relaxed);
        Ok(())
    }

    fn roll_back(&self, depth: u32) {
        self.depth.set(depth);
        if depth == 0 {
            self.pool.0.totals.rollbacks.fetch_add(1, Relaxed);
            self.lost.borrow_mut().take();
            if self.step(DbStep::Rollback).is_err() {
                // Desfaz de novo (ou fecha) antes de devolver.
                self.dirty.set(true);
            }
            return;
        }
        // Se o banco desfez a transação inteira, não há mais para onde voltar.
        if self.lost.borrow().as_ref().is_some_and(whole) {
            return;
        }
        let lost = self.step(DbStep::RollbackTo(depth)).err();
        *self.lost.borrow_mut() = lost;
    }
}

/// O erro desfez a transação inteira, e não só o comando.
fn whole(e: &DbError) -> bool {
    matches!(e.kind, DbErrorKind::Conflict | DbErrorKind::Connection)
}

/// De 0 a 19 ms, diferente para cada thread e tentativa.
fn spread(tried: u32) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    (std::thread::current().id(), tried).hash(&mut h);
    h.finish() % 20
}

impl Drop for Db {
    fn drop(&mut self) {
        let Some(mut conn) = self.conn.get_mut().take() else { return };
        if self.dirty.get() || self.depth.get() > 0 {
            // O que um script abriu e não fechou não fica para o próximo.
            if conn.raw.step(DbStep::Rollback).is_err() {
                return self.pool.lose(conn);
            }
            conn.session.clear();
        }
        self.pool.give_back(conn);
    }
}
