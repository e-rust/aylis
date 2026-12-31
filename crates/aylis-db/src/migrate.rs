//! As mudanças da estrutura do banco por versão: cada script roda uma vez só, na ordem, e o banco
//! guarda quais já rodaram (a tabela `aylis_migrations`).

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use aylis_core::providers::{DbError, DbErrorKind};

use crate::connection::Db;
use crate::pool::DbPool;

/// Quanto esperar por outra cópia do programa que está atualizando o banco.
const WAIT: Duration = Duration::from_secs(600);

/// Um script de atualização do banco.
#[derive(Clone, Debug, PartialEq)]
pub struct DbMigration {
    /// O número do começo do nome do arquivo (`0012_clientes.sql` → 12).
    pub version: i64,
    /// O nome do arquivo.
    pub name: String,
    pub sql: String,
}

impl DbMigration {
    /// Os scripts de uma pasta, em ordem: `0001_clientes.sql` ou, quando o texto muda de um banco para
    /// o outro, `0001_clientes.postgres.sql`. Os de outro banco ficam de fora, e os que não são `.sql`
    /// também.
    pub fn from_files(files: impl IntoIterator<Item = (String, String)>, dialect: &str) -> Result<Vec<DbMigration>, String> {
        const BANKS: [&str; 6] = ["postgres", "mysql", "sqlserver", "sqlite", "firebird", "oracle"];
        let mut found: BTreeMap<i64, (bool, DbMigration)> = BTreeMap::new();
        for (name, sql) in files {
            let Some(stem) = name.strip_suffix(".sql").filter(|s| !s.contains(['/', '\\'])) else { continue };
            let (stem, bank) = stem.rsplit_once('.').filter(|(_, b)| BANKS.contains(b)).map_or((stem, None), |(s, b)| (s, Some(b)));
            let digits = stem.len() - stem.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            let version: i64 = stem[..digits].parse().ok().filter(|v| *v > 0 && stem[digits..].starts_with('_')).ok_or_else(|| format!("o script '{name}' precisa começar pelo número da versão e um _ (0001_clientes.sql)"))?;
            if bank.is_some_and(|b| b != dialect) {
                continue;
            }
            if name.chars().count() > 200 {
                return Err(format!("o nome do script {version} passa de 200 caracteres"));
            }
            let own = bank.is_some();
            match found.get(&version) {
                Some((before, m)) if *before == own => return Err(format!("a versão {version} está em dois scripts: {} e {name}", m.name)),
                // O escrito para este banco vale mais que o geral.
                Some((true, _)) => {}
                _ => {
                    found.insert(version, (own, DbMigration { version, name, sql }));
                }
            }
        }
        Ok(found.into_values().map(|(_, m)| m).collect())
    }

    /// Um comando que o banco recusa dentro de uma transação (o `create index concurrently`): a
    /// primeira linha do script diz `-- no transaction`.
    fn alone(&self) -> bool {
        self.sql.trim_start_matches('\u{feff}').lines().next().is_some_and(|l| l.trim().eq_ignore_ascii_case("-- no transaction"))
    }

    /// A marca do texto: um script já aplicado não pode mudar. As quebras de linha de cada sistema não
    /// contam.
    fn mark(&self) -> String {
        let text = self.sql.trim_start_matches('\u{feff}');
        let hash = text.trim_end().bytes().filter(|b| *b != b'\r').fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
        format!("{hash:016x}")
    }
}

fn wrong(m: String) -> DbError {
    DbError::new(DbErrorKind::Other, m)
}

impl DbPool {
    /// Roda os scripts que faltam neste banco, na ordem, e devolve os nomes deles. Com várias cópias do
    /// programa ligando juntas, uma faz e as outras esperam.
    ///
    /// Cada script vai numa transação: se falhar, o banco fica como antes dele. No MySQL, no Firebird e no
    /// Oracle, em que cada `create` e `alter` é confirmado sozinho, o que falhou no meio fica marcado, e é
    /// preciso consertar à mão.
    pub fn migrate(&self, migrations: &[DbMigration]) -> Result<Vec<String>, DbError> {
        if migrations.is_empty() {
            return Ok(Vec::new());
        }
        // Uma conexão própria, sem o prazo dos comandos: criar um índice pode levar minutos. Ela fecha no
        // fim, e a trava vai junto.
        let pool = self.single(Duration::ZERO);
        let db = pool.connect()?;
        if !matches!(db.dialect(), "firebird" | "oracle") {
            lock(&db)?;
            return run_missing(&db, migrations);
        }
        // Estes não têm uma trava da conexão para qualquer usuário: outra conexão deixa uma linha sem
        // confirmar numa tabela só disto, e quem tentar a mesma linha espera. A tabela fica sempre vazia.
        create(&db, "aylis_migrations_lock", "id int not null primary key")?;
        let waiting = self.single(WAIT);
        let holder = waiting.connect()?;
        let mut done = None;
        let held: Result<(), DbError> = holder.transaction(|h| {
            h.execute("insert into aylis_migrations_lock (id) values (1)", &[])?;
            done = Some(run_missing(&db, migrations));
            Err(DbError::default())
        });
        done.unwrap_or_else(|| Err(held.err().map(|e| if matches!(e.kind, DbErrorKind::Timeout | DbErrorKind::Conflict) { busy() } else { e }).unwrap_or_default()))
    }
}

/// Cria uma tabela destas, se faltar. Outra cópia pode criá-la ao mesmo tempo.
fn create(db: &Db, name: &str, columns: &str) -> Result<(), DbError> {
    let exists = || db.query(&format!("select 1 from {name} where 1 = 0"), &[]).map(|_| ());
    if exists().is_ok() {
        return Ok(());
    }
    let mut made = Ok(());
    for tried in 0..10 {
        made = db.script(&format!("create table {name} ({columns})"));
        if made.is_ok() || exists().is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(20 * tried));
    }
    made
}

fn run_missing(db: &Db, migrations: &[DbMigration]) -> Result<Vec<String>, DbError> {
    let (number, key, now) = match db.dialect() {
        "sqlserver" => ("bigint", "varchar(200)", "datetime2 default sysutcdatetime()"),
        "mysql" => ("bigint", "varchar(200) character set utf8mb4", "datetime default current_timestamp"),
        "oracle" => ("number(19)", "varchar2(200 char)", "timestamp default current_timestamp"),
        _ => ("bigint", "varchar(200)", "timestamp default current_timestamp"),
    };
    create(db, "aylis_migrations", &format!("version {number} not null primary key, name {key} not null, mark varchar(40) not null, done int not null, applied_at {now}"))?;
    let applied: BTreeMap<i64, (String, String, i64)> =
        db.query_as::<(i64, String, String, i64)>("select version, name, mark, done from aylis_migrations", &[])?.into_iter().map(|(v, n, m, d)| (v, (n, m, d))).collect();
    if let Some((v, (name, ..))) = applied.iter().find(|(_, (_, _, done))| *done == 0) {
        return Err(wrong(format!("o script {name} parou no meio da última vez: confira o banco, termine ou desfaça o que ele fez e, na tabela aylis_migrations, ponha done = 1 ou apague a linha da versão {v}")));
    }
    let last = applied.keys().next_back().copied().unwrap_or(0);
    let mut ran = Vec::new();
    for m in migrations {
        match applied.get(&m.version) {
            Some((_, mark, _)) if *mark == m.mark() => continue,
            Some((name, ..)) => return Err(wrong(format!("o script {name} já rodou neste banco e mudou depois: desfaça a mudança e escreva outra versão"))),
            None if m.version < last => return Err(wrong(format!("o script {} é mais velho que o último que rodou neste banco ({last}): dê a ele um número maior", m.name))),
            None => {}
        }
        let failed = |e: DbError| DbError { message: format!("o script {} falhou: {}", m.name, e.message), statement: String::new(), ..e };
        if apply(db, m).map_err(failed)? {
            ran.push(m.name.clone());
        }
    }
    Ok(ran)
}

fn busy() -> DbError {
    DbError::new(DbErrorKind::Busy, "outra cópia do programa está atualizando o banco há mais de 10 minutos")
}

/// `false`: outra cópia já tinha feito.
fn apply(db: &Db, m: &DbMigration) -> Result<bool, DbError> {
    let add = |db: &Db, done: i32| db.execute("insert into aylis_migrations (version, name, mark, done) values (:version, :name, :mark, :done)", &[("version", &m.version), ("name", &m.name), ("mark", &m.mark()), ("done", &done)]);
    let sql = m.sql.trim_start_matches('\u{feff}');
    if m.alone() || matches!(db.dialect(), "mysql" | "firebird" | "oracle") {
        add(db, 0)?;
        db.script(sql)?;
        db.execute("update aylis_migrations set done = 1 where version = :version", &[("version", &m.version)])?;
        return Ok(true);
    }
    db.transaction(|db| {
        if db.value::<i64>("select count(*) from aylis_migrations where version = :version", &[("version", &m.version)])? > 0 {
            return Ok(false);
        }
        db.script(sql)?;
        add(db, 1)?;
        Ok(true)
    })
}

/// Uma cópia por vez. A trava é da conexão: cai com ela, mesmo se o programa morrer no meio.
fn lock(db: &Db) -> Result<(), DbError> {
    let sql = match db.dialect() {
        "postgres" => "select case when pg_try_advisory_lock(4706912753) then 1 else 0 end",
        "mysql" => "select get_lock(concat('aylis_migrations_', md5(database())), 0)",
        "sqlserver" => "declare @r int; exec @r = sp_getapplock @Resource = 'aylis_migrations', @LockMode = 'Exclusive', @LockOwner = 'Session', @LockTimeout = 0; select case when @r >= 0 then 1 else 0 end as r",
        // A transação de cada script já reserva o arquivo.
        _ => return Ok(()),
    };
    let began = Instant::now();
    while db.value::<Option<i64>>(sql, &[])? != Some(1) {
        if began.elapsed() > WAIT {
            return Err(busy());
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(names: &[&str], dialect: &str) -> Result<Vec<String>, String> {
        DbMigration::from_files(names.iter().map(|n| (n.to_string(), format!("-- {n}"))), dialect).map(|all| all.into_iter().map(|m| format!("{}:{}", m.version, m.name)).collect())
    }

    #[test]
    fn the_files_of_a_folder() {
        assert_eq!(read(&["0010_c.sql", "0002_b.sql", "leia.md", "1_a.sql", "velhos/0001_x.sql"], "postgres").unwrap(), ["1:1_a.sql", "2:0002_b.sql", "10:0010_c.sql"]);
        // O do banco vale mais que o geral, em qualquer ordem.
        let names = ["0001_a.mysql.sql", "0001_a.sql", "0002_b.sql", "0002_b.mysql.sql", "0003_c.sqlite.sql"];
        assert_eq!(read(&names, "mysql").unwrap(), ["1:0001_a.mysql.sql", "2:0002_b.mysql.sql"]);
        assert_eq!(read(&names, "sqlite").unwrap(), ["1:0001_a.sql", "2:0002_b.sql", "3:0003_c.sqlite.sql"]);
        for bad in [&["clientes.sql"][..], &["1.sql"], &["0_a.sql"], &["1_a.sql", "01_b.sql"], &["99999999999999999999_a.sql"]] {
            assert!(read(bad, "postgres").is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_line_ends_do_not_change_the_mark() {
        let of = |sql: &str| DbMigration { version: 1, name: String::new(), sql: sql.into() };
        assert_eq!(of("a\r\nb\r\n").mark(), of("\u{feff}a\nb").mark());
        assert_ne!(of("a").mark(), of("b").mark());
        assert!(of("-- NO transaction\r\ncreate").alone() && !of("create -- no transaction").alone());
    }
}
