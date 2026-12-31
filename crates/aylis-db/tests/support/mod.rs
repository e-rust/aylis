//! Os bancos de verdade dos testes: cada um vem de uma variável de ambiente com o endereço, e sem ela
//! é pulado. O `docs/testes-do-banco.md` diz como subir cada um.

use aylis_core::{PropValue, Ui};
use aylis_db::{Database, DbPool};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bank {
    Postgres,
    MySql,
    MariaDb,
    SqlServer,
    Firebird,
    Oracle,
}

use Bank::*;

impl Bank {
    pub fn env(self) -> &'static str {
        match self {
            Postgres => "AYLIS_TEST_POSTGRES",
            MySql => "AYLIS_TEST_MYSQL",
            MariaDb => "AYLIS_TEST_MARIADB",
            SqlServer => "AYLIS_TEST_SQLSERVER",
            Firebird => "AYLIS_TEST_FIREBIRD",
            Oracle => "AYLIS_TEST_ORACLE",
        }
    }

    pub fn driver(self) -> &'static str {
        match self {
            Postgres => "PostgresDriver",
            MySql | MariaDb => "MySqlDriver",
            SqlServer => "SqlServerDriver",
            Firebird => "FirebirdDriver",
            Oracle => "OracleDriver",
        }
    }

    /// O texto de cada banco: PostgreSQL, MySQL/MariaDB, SQL Server, Firebird e Oracle.
    pub fn pick<'a>(self, postgres: &'a str, mysql: &'a str, sqlserver: &'a str, firebird: &'a str, oracle: &'a str) -> &'a str {
        match self {
            Postgres => postgres,
            MySql | MariaDb => mysql,
            SqlServer => sqlserver,
            Firebird => firebird,
            Oracle => oracle,
        }
    }

    /// Uma consulta sem tabela que demora `seconds`.
    pub fn sleep(self, seconds: u32) -> String {
        match self {
            Postgres => format!("select pg_sleep({seconds})"),
            MySql | MariaDb => format!("select sleep({seconds})"),
            SqlServer => format!("waitfor delay '00:00:{seconds:02}'"),
            // O Firebird não tem um `sleep`: uma conta que demora muito mais que isso.
            Firebird => format!("select count(*) from {HEAVY}"),
            Oracle => format!("begin dbms_session.sleep({seconds}); end;"),
        }
    }

    pub fn drop_table(self, name: &str) -> String {
        match self {
            // Só o Firebird 6 tem o `if exists`.
            Firebird => format!("execute block as begin if (exists (select 1 from rdb$relations where rdb$relation_name = '{}')) then execute statement 'drop table {name}'; end", name.to_uppercase()),
            _ => format!("drop table if exists {name}"),
        }
    }

    /// Um `select` sem tabela: o Firebird pede uma.
    pub fn select(self, what: &str) -> String {
        format!("select {what}{}", if self == Firebird { " from rdb$database" } else { "" })
    }
}

/// Uma junção do Firebird que leva horas.
pub const HEAVY: &str = "rdb$fields a cross join rdb$fields b cross join rdb$fields c cross join rdb$fields d";

/// Um `Ui` com o `Database` como num DataModule.
pub fn component(bank: Bank, set: impl FnOnce(&mut Database)) -> (Ui, aylis_core::ComponentId) {
    let mut ui = Ui::new();
    aylis_controls_system::register(&mut ui);
    aylis_db::register(&mut ui);
    let module = ui.create("DataModule", None).unwrap();
    let driver = ui.create(bank.driver(), Some(module)).unwrap();
    let id = ui.create("Database", Some(module)).unwrap();
    ui.set_name(id, "db").unwrap();
    ui.set_prop(id, "provider", PropValue::Component(Some(driver))).unwrap();
    let c = ui.get_mut::<Database>(id).unwrap();
    c.url_env = bank.env().into();
    c.log_statements = aylis_db::DbLog::Off;
    set(c);
    (ui, id)
}

pub fn open(bank: Bank, set: impl FnOnce(&mut Database)) -> DbPool {
    let (mut ui, id) = component(bank, set);
    aylis_db::pool(&mut ui, id).unwrap()
}

pub fn banks() -> Vec<Bank> {
    let all: Vec<Bank> = [Postgres, MySql, MariaDb, SqlServer, Firebird, Oracle].into_iter().filter(|b| std::env::var(b.env()).is_ok()).collect();
    if all.is_empty() {
        eprintln!("[aylis-skip] pulado: nenhum banco nas variáveis AYLIS_TEST_*");
    }
    all
}

/// Roda `job` em cada banco, com o nome dele numa falha.
pub fn each_bank(job: impl Fn(Bank, DbPool)) {
    for bank in banks() {
        eprintln!("--- {bank:?}");
        job(bank, open(bank, |_| {}));
    }
}

/// O mesmo, com um SQLite num arquivo temporário junto: ele não precisa de servidor, e roda sempre.
#[allow(dead_code)] // só os testes do `aylis-api` a usam
pub fn each_bank_and_sqlite(job: impl Fn(&str, DbPool)) {
    for bank in banks() {
        eprintln!("--- {bank:?}");
        job(&format!("{bank:?}"), open(bank, |_| {}));
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let file = std::env::temp_dir().join(format!("aylis-test-{stamp}.db")).display().to_string();
    let mut ui = Ui::new();
    aylis_controls_system::register(&mut ui);
    aylis_db::register(&mut ui);
    let module = ui.create("DataModule", None).unwrap();
    let driver = ui.create("SqliteDriver", Some(module)).unwrap();
    let id = ui.create("Database", Some(module)).unwrap();
    ui.set_prop(id, "provider", PropValue::Component(Some(driver))).unwrap();
    let c = ui.get_mut::<Database>(id).unwrap();
    (c.database, c.log_statements) = (file.clone(), aylis_db::DbLog::Off);
    // Sem a feature, não há o que testar.
    if let Ok(pool) = aylis_db::pool(&mut ui, id) {
        job("Sqlite", pool);
    }
    drop(ui);
    std::thread::sleep(std::time::Duration::from_millis(100));
    for end in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{file}{end}"));
    }
}
