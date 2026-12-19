//! Os bancos de verdade dos testes: cada um vem de uma variável de ambiente com o endereço, e sem ela
//! é pulado. O `docs/testes-do-banco.md` diz como subir os quatro no Docker.

use aylis_core::{PropValue, Ui};
use aylis_db::{Database, DbPool};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bank {
    Postgres,
    MySql,
    MariaDb,
    SqlServer,
}

use Bank::*;

impl Bank {
    pub fn env(self) -> &'static str {
        match self {
            Postgres => "AYLIS_TEST_POSTGRES",
            MySql => "AYLIS_TEST_MYSQL",
            MariaDb => "AYLIS_TEST_MARIADB",
            SqlServer => "AYLIS_TEST_SQLSERVER",
        }
    }

    fn driver(self) -> &'static str {
        match self {
            Postgres => "PostgresDriver",
            MySql | MariaDb => "MySqlDriver",
            SqlServer => "SqlServerDriver",
        }
    }

    /// O texto de cada banco: PostgreSQL, MySQL/MariaDB e SQL Server.
    pub fn pick<'a>(self, postgres: &'a str, mysql: &'a str, sqlserver: &'a str) -> &'a str {
        match self {
            Postgres => postgres,
            MySql | MariaDb => mysql,
            SqlServer => sqlserver,
        }
    }

    /// Uma consulta sem tabela que demora `seconds`.
    pub fn sleep(self, seconds: u32) -> String {
        match self {
            Postgres => format!("select pg_sleep({seconds})"),
            MySql | MariaDb => format!("select sleep({seconds})"),
            SqlServer => format!("waitfor delay '00:00:{seconds:02}'"),
        }
    }

    pub fn drop_table(self, name: &str) -> String {
        format!("drop table if exists {name}")
    }
}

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
    let all: Vec<Bank> = [Postgres, MySql, MariaDb, SqlServer].into_iter().filter(|b| std::env::var(b.env()).is_ok()).collect();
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
