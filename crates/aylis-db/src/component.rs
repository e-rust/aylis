//! O componente da conexão e os provedores de cada banco.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use aylis_core::prop::{PropKind, RecordInfo};
use aylis_core::providers::{DatabaseProvider, DbDriver, DbSettings, DbTls, Provided};
use aylis_core::{Component, ComponentId, EventArg, EventArgs, EventCtx, EventValue, MethodInfo, PropValue, Ui, properties};

use crate::migrate::DbMigration;
use crate::monitor::{DbLog, DbStatementLog};
use crate::pool::{DbPool, DbPoolSettings};

/// Registra as classes deste crate.
pub fn register(ui: &mut Ui) {
    #[cfg(all(any(feature = "mysql", feature = "postgres", feature = "sqlserver"), not(target_arch = "wasm32")))]
    crate::tls::install();
    ui.register_class::<Database>("System");
    ui.register_class::<PostgresDriver>("Providers");
    ui.register_class::<MySqlDriver>("Providers");
    ui.register_class::<SqlServerDriver>("Providers");
    ui.register_class::<FirebirdDriver>("Providers");
    ui.register_class::<OracleDriver>("Providers");
    ui.register_class::<SqliteDriver>("Providers");
}

/// O registro do [`DbStatementLog`] no acesso tipado.
pub const DB_STATEMENT_LOG: RecordInfo = RecordInfo {
    name: "DbStatementLog",
    fields: &[
        ("database", PropKind::String),
        ("source", PropKind::String),
        ("sql", PropKind::String),
        ("rows", PropKind::Int),
        ("elapsed_ms", PropKind::Int),
        ("error", PropKind::String),
    ],
};

impl EventValue for DbStatementLog {
    const ARG: EventArg = EventArg::Value(PropKind::Record(&DB_STATEMENT_LOG));
    fn from_args(args: &EventArgs) -> Option<Self> {
        match args {
            EventArgs::Text(t) | EventArgs::Value(PropValue::String(t)) => serde_json::from_str(t).ok(),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Os provedores

macro_rules! driver {
    ($class:ident, $feature:literal, $driver:path) => {
        impl Component for $class {
            fn class_name(&self) -> &'static str {
                stringify!($class)
            }

            fn provided(&self) -> Option<Provided<'_>> {
                Some(Provided::Database(self))
            }
        }

        impl DatabaseProvider for $class {
            #[cfg(all(feature = $feature, not(target_arch = "wasm32")))]
            fn driver(&self) -> Result<Arc<dyn DbDriver>, String> {
                Ok(Arc::new($driver))
            }

            #[cfg(not(all(feature = $feature, not(target_arch = "wasm32"))))]
            fn driver(&self) -> Result<Arc<dyn DbDriver>, String> {
                Err(concat!("o programa foi compilado sem o ", stringify!($class), " (a feature db-", $feature, ")").into())
            }
        }
    };
}

/// O PostgreSQL, para o `provider` do [`Database`].
#[derive(Default)]
pub struct PostgresDriver {}

driver!(PostgresDriver, "postgres", crate::postgres::Postgres);

/// O MySQL e o MariaDB, para o `provider` do [`Database`].
#[derive(Default)]
pub struct MySqlDriver {}

driver!(MySqlDriver, "mysql", crate::mysql::MySql);

/// O SQL Server, para o `provider` do [`Database`].
#[derive(Default)]
pub struct SqlServerDriver {}

driver!(SqlServerDriver, "sqlserver", crate::sqlserver::SqlServer);

/// O Firebird (3 ou mais novo; conferido no 5), para o `provider` do [`Database`]. O `database` é o arquivo no computador
/// do banco (`C:/dados/loja.fdb`) ou o apelido dele no `databases.conf`. Não pede nada instalado.
#[derive(Default)]
pub struct FirebirdDriver {}

driver!(FirebirdDriver, "firebird", crate::firebird::Firebird);

/// O Oracle (12.2 ou mais novo; conferido no 26ai), para o `provider` do [`Database`]. O `database` é o serviço (`FREEPDB1`)
/// ou, com `sid:` na frente, o SID. Quem roda o programa precisa do Instant Client da Oracle, com a pasta
/// dele no `PATH`; ele é gratuito e não vai junto do programa.
#[derive(Default)]
pub struct OracleDriver {}

driver!(OracleDriver, "oracle", crate::oracle::Oracle);

/// O SQLite, para o `provider` do [`Database`]: um arquivo (o `database`), sem servidor. Serve para um
/// programa pequeno numa máquina só; uma gravação por vez.
#[derive(Default)]
pub struct SqliteDriver {}

driver!(SqliteDriver, "sqlite", crate::sqlite::Sqlite);

// ---------------------------------------------------------------------------
// Database

/// A conexão com um banco de dados, do lado do servidor (uma API, um serviço). Diz onde ele está e
/// quantas conexões abrir; o código pega uma, usa e ela volta para o pool.
///
/// A senha nunca fica aqui: vem da variável de ambiente do `password_env`, ou junto com o resto no
/// `url_env`.
pub struct Database {
    /// Qual banco é: um `PostgresDriver`, `MySqlDriver`, `SqlServerDriver`, `FirebirdDriver`,
    /// `OracleDriver` ou `SqliteDriver`.
    pub provider: Option<ComponentId>,
    /// O computador do banco. No SQL Server, pode ter a instância (`servidor\SQLEXPRESS`).
    pub host: String,
    /// 0: a porta padrão do banco.
    pub port: u32,
    /// O nome do banco de dados. No SQLite, o arquivo (`dados/loja.db`): um relativo é ao lado do
    /// executável. No Firebird, o arquivo no computador do banco ou o apelido dele; no Oracle, o serviço.
    pub database: String,
    /// Com quem o programa entra no banco.
    pub user: String,
    /// A variável de ambiente que tem a senha. Com `_FILE` no fim do nome dela (`DB_PASSWORD_FILE`),
    /// a senha é lida do arquivo, como nos segredos do Docker.
    pub password_env: String,
    /// A variável de ambiente com o endereço inteiro (`postgres://usuario:senha@host:5432/banco`).
    /// O que vier nela vale mais que o `host`, o `port`, o `database` e o `user`.
    pub url_env: String,
    /// O nome do programa que o banco vê (o `PROGRAM_NAME()` do SQL Server, o `application_name` do
    /// PostgreSQL, o `program_name` do MySQL, o módulo no Oracle), para uma regra de logon ou o monitor
    /// do banco. Vazio: o nome do executável. O SQLite e o Firebird não têm.
    pub application_name: String,
    /// A criptografia da conexão. `auto`: sem, neste computador; com, e conferindo o certificado,
    /// para fora dele. O Firebird não usa certificados: a criptografia dele nasce da senha, e aqui só se
    /// confere que está ligada.
    pub tls: DbTls,
    /// O certificado (PEM) de quem assinou o do servidor, se não for um conhecido do sistema. No Oracle,
    /// a pasta da carteira (wallet).
    pub ca_file: String,
    /// O máximo de conexões abertas ao mesmo tempo. Com várias cópias do programa, cada uma tem o seu.
    pub pool_size: u32,
    /// As conexões que ficam abertas mesmo sem uso.
    pub pool_min: u32,
    /// Quanto esperar por uma conexão livre antes de desistir, em ms.
    pub pool_wait: u32,
    /// Sem uso por este tempo, a conexão fecha. 0: não fecha.
    pub idle_timeout: u32,
    /// Uma conexão aberta há este tempo é trocada por uma nova. 0: não troca.
    pub max_lifetime: u32,
    /// Quanto esperar o banco aceitar uma conexão nova.
    pub connect_timeout: u32,
    /// O tempo máximo de um comando, em ms. 0: sem limite.
    pub statement_timeout: u32,
    /// O que gravar na conexão a cada uso, para as triggers lerem: `app.user=@user` grava quem
    /// chamou a API, e `app.empresa=@user.empresa`, um dado dele.
    pub session_variables: Vec<String>,
    /// A pasta dos scripts que criam e atualizam o banco, dentro dos `assets` (`assets/migrations`):
    /// `0001_clientes.sql`, `0002_pedidos.sql`. O `ApiServer` roda os que faltam antes de atender; noutro
    /// programa, chame o `migrate`. Vazia: o banco não é atualizado.
    pub migrations: String,
    /// Os comandos que vão para o log e para o `on_statement`.
    pub log_statements: DbLog,
    /// A partir de quanto tempo um comando é lento, em ms.
    pub slow_statement: u32,
    /// Só no SQL Server: os parâmetros de texto vão como `varchar` (`CAST(@P1 AS VARCHAR(8000))`),
    /// e não como `nvarchar`. Para as colunas `varchar`: comparadas com um `nvarchar`, o banco
    /// converte a coluna inteira e deixa de usar o índice dela. O caractere que não existe na
    /// página de código do banco vira `?`, por isso nasce desligado.
    pub text_as_varchar: bool,
    pool: Option<DbPool>,
}

impl Default for Database {
    fn default() -> Self {
        Self {
            provider: None,
            host: "localhost".into(),
            port: 0,
            database: String::new(),
            user: String::new(),
            password_env: String::new(),
            url_env: String::new(),
            application_name: String::new(),
            tls: DbTls::Auto,
            ca_file: String::new(),
            pool_size: 10,
            pool_min: 0,
            pool_wait: 5_000,
            idle_timeout: 600_000,
            max_lifetime: 1_800_000,
            connect_timeout: 10_000,
            statement_timeout: 30_000,
            session_variables: Vec::new(),
            migrations: String::new(),
            log_statements: DbLog::Slow,
            slow_statement: 1_000,
            text_as_varchar: false,
            pool: None,
        }
    }
}

impl Component for Database {
    fn class_name(&self) -> &'static str {
        "Database"
    }

    properties! {
        provider: Option<ComponentId> => "Data",
        host: String => "Data",
        port: u32 [max(65535.0)] => "Data",
        database: String => "Data",
        user: String => "Data",
        migrations: String => "Data",
        application_name: String => "Data",
        password_env: String => "Security",
        url_env: String => "Security",
        tls: DbTls => "Security",
        ca_file: String => "Security",
        session_variables: Vec<String> => "Security",
        pool_size: u32 [min(1.0), max(10000.0)] => "Limits",
        pool_min: u32 => "Limits",
        pool_wait: u32 as Duration => "Limits",
        idle_timeout: u32 as Duration => "Limits",
        max_lifetime: u32 as Duration => "Limits",
        connect_timeout: u32 as Duration => "Limits",
        statement_timeout: u32 as Duration => "Limits",
        log_statements: DbLog => "Behavior",
        slow_statement: u32 as Duration => "Behavior",
        text_as_varchar: bool => "Behavior";
        events: on_statement: DbStatementLog
    }

    fn default_event(&self) -> Option<&'static str> {
        Some("on_statement")
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[MethodInfo::new("migrate", &[], Some(PropKind::Int))];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, _args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            // O componente está com o `invoke`: emprestado de volta, para o pool ficar nele.
            "migrate" => self.migrate(ctx.ui, ctx.id).map(|ran| PropValue::Int(ran.len() as i64)),
            _ => Err(format!("Database não tem o método '{method}'")),
        }
    }

    fn property_changed(&mut self, _ctx: &mut EventCtx<'_>, _name: &str) {
        // O próximo uso abre com a configuração nova.
        self.pool = None;
    }
}

/// O pool do `Database` `id`, criado no primeiro uso.
pub fn pool(ui: &mut Ui, id: ComponentId) -> Result<DbPool, String> {
    let name = ui.name(id).unwrap_or_default();
    let c = ui.get::<Database>(id).ok_or_else(|| format!("{name} não é um Database"))?;
    if let Some(pool) = &c.pool {
        return Ok(pool.clone());
    }
    let pool = c.open(ui, id)?;
    if let Some(c) = ui.get_mut::<Database>(id) {
        c.pool = Some(pool.clone());
    }
    Ok(pool)
}

/// Roda os scripts do `migrations` que faltam no banco e devolve os nomes deles (veja o
/// [`DbPool::migrate`]). Sem a pasta, não faz nada.
pub fn migrate(ui: &mut Ui, id: ComponentId) -> Result<Vec<String>, String> {
    let pool = pool(ui, id)?;
    let c = ui.get::<Database>(id).ok_or("não é um Database")?;
    c.run_migrations(ui, id, &pool)
}

impl Database {
    fn migrate(&mut self, ui: &Ui, id: ComponentId) -> Result<Vec<String>, String> {
        let pool = match &self.pool {
            Some(p) => p.clone(),
            None => self.open(ui, id)?,
        };
        self.pool = Some(pool.clone());
        self.run_migrations(ui, id, &pool)
    }

    fn run_migrations(&self, ui: &Ui, id: ComponentId, pool: &DbPool) -> Result<Vec<String>, String> {
        let folder = self.migrations.trim();
        if folder.is_empty() {
            return Ok(Vec::new());
        }
        let name = ui.name(id).unwrap_or_default();
        let wrong = |m: String| format!("{name}: {m}");
        let folder = migrations_folder(folder).map_err(wrong)?;
        let resources = ui.services().resources.as_ref().ok_or_else(|| wrong("este programa não tem os arquivos do projeto".into()))?;
        let prefix = format!("{folder}/");
        let files = resources.list(&prefix).into_iter().filter(|f| f.ends_with(".sql")).filter_map(|f| {
            let text = String::from_utf8_lossy(&resources.read(&f)?).into_owned();
            Some((f.strip_prefix(&prefix)?.to_string(), text))
        });
        let found = DbMigration::from_files(files, pool.dialect()).map_err(wrong)?;
        if found.is_empty() {
            return Err(wrong(format!("nenhum script em {folder} (migrations)")));
        }
        pool.migrate(&found).map_err(|e| wrong(e.to_string()))
    }

    fn open(&self, ui: &Ui, id: ComponentId) -> Result<DbPool, String> {
        let c = self;
        let name = ui.name(id).unwrap_or_default().to_string();
        let wrong = |m: String| format!("{name}: {m}");
        let provider = c.provider.ok_or_else(|| wrong("escolha o banco no provider".into()))?;
        let driver = match ui.provided(provider) {
            Some(Provided::Database(p)) => p.driver().map_err(wrong)?,
            _ => return Err(wrong("o provider não é de um banco de dados".into())),
        };
        let mut target = DbSettings {
            host: c.host.trim().into(),
            port: c.port.min(65_535) as u16,
            database: c.database.trim().into(),
            user: c.user.trim().into(),
            password: String::new(),
            tls: c.tls,
            ca_file: c.ca_file.trim().into(),
            connect_timeout: ms(c.connect_timeout),
            statement_timeout: ms(c.statement_timeout),
            application: application(&c.application_name),
        };
        let secret = |name: &str, prop: &str| secret_from_env(name).ok_or_else(|| format!("a variável de ambiente {name} ({prop}) não existe"));
        if !c.password_env.trim().is_empty() {
            target.password = secret(c.password_env.trim(), "password_env").map_err(wrong)?;
        }
        if !c.url_env.trim().is_empty() {
            let url = secret(c.url_env.trim(), "url_env").map_err(wrong)?;
            // O motivo nunca leva o endereço: ele tem a senha.
            read_url(&url, driver.dialect().name, &mut target).map_err(|m| wrong(format!("a variável {} (url_env): {m}", c.url_env.trim())))?;
        }
        let settings = DbPoolSettings {
            name: name.clone(),
            size: c.pool_size,
            min: c.pool_min,
            wait: ms(c.pool_wait),
            idle: ms(c.idle_timeout),
            lifetime: ms(c.max_lifetime),
            session: session_variables(&c.session_variables, driver.dialect().name).map_err(wrong)?,
            log: c.log_statements,
            slow_statement: ms(c.slow_statement),
            text_as_varchar: c.text_as_varchar,
        };
        let pool = DbPool::new(driver, target, settings);
        if ui.has_handler(id, "on_statement") {
            let poster = ui.poster();
            pool.on_statement(move |log| {
                let Ok(text) = serde_json::to_string(log) else { return };
                poster.post_to(id, move |ui| {
                    ui.fire(id, "on_statement", &EventArgs::Text(text));
                });
            });
        }
        Ok(pool)
    }
}

/// A pasta dos scripts dentro dos `assets`, sem a barra do fim.
pub fn migrations_folder(text: &str) -> Result<String, String> {
    let folder = text.trim().replace('\\', "/").trim_end_matches('/').to_string();
    let good = folder.split('/').next() == Some("assets") && folder.split('/').count() > 1 && folder.split('/').all(|p| !p.is_empty() && p != "." && p != "..");
    if good { Ok(folder) } else { Err(format!("a pasta '{folder}' do migrations precisa ficar dentro dos assets (assets/migrations)")) }
}

/// As conexões dos DataModules abertos, pelo nome do componente. Uma mal configurada leva o motivo.
pub fn databases(ui: &mut Ui) -> BTreeMap<String, Result<DbPool, String>> {
    let ids: Vec<ComponentId> = ui.components().filter(|id| ui.get::<Database>(*id).is_some()).collect();
    ids.into_iter().map(|id| (ui.name(id).unwrap_or_default().to_string(), pool(ui, id))).collect()
}

/// O nome do programa que o banco vê: o escolhido ou o do executável.
fn application(chosen: &str) -> String {
    let name: String = chosen.trim().chars().filter(|c| !c.is_control()).collect();
    if !name.is_empty() {
        return name;
    }
    std::env::current_exe().ok().and_then(|p| Some(p.file_stem()?.to_string_lossy().into_owned())).unwrap_or_else(|| "aylis".into())
}

fn ms(n: u32) -> Duration {
    Duration::from_millis(n.into())
}

/// O valor de uma variável de ambiente ou, com `_FILE` no fim do nome, o do arquivo que ela aponta
/// (os segredos do Docker). Vazio conta como se não existisse.
pub fn secret_from_env(name: &str) -> Option<String> {
    let direct = std::env::var(name).ok().filter(|v| !v.is_empty());
    direct.or_else(|| {
        let text = std::fs::read_to_string(std::env::var(format!("{name}_FILE")).ok()?).ok()?;
        Some(text.trim_end_matches(['\r', '\n']).to_string()).filter(|v| !v.is_empty())
    })
}

/// `["app.user=@user", "app.empresa=@user.empresa"]`. As falhas são do programador, e não de quem chama.
fn session_variables(items: &[String], dialect: &str) -> Result<Vec<(String, String)>, String> {
    let mut list: Vec<(String, String)> = Vec::new();
    for item in items.iter().map(|i| i.trim()).filter(|i| !i.is_empty()) {
        let (name, from) = item.split_once('=').map(|(n, f)| (n.trim(), f.trim())).ok_or_else(|| format!("o session_variables '{item}' precisa ser nome=valor"))?;
        let good = name.len() <= 60 && name.starts_with(|c: char| c.is_ascii_alphabetic()) && !name.ends_with('.') && !name.contains("..") && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.'));
        if !good {
            return Err(format!("o nome '{name}' do session_variables só pode ter letras sem acento, números, _ e ponto"));
        }
        if dialect == "postgres" && !name.contains('.') {
            return Err(format!("no PostgreSQL, o nome '{name}' do session_variables precisa de um ponto (app.{name})"));
        }
        if list.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) {
            return Err(format!("o nome '{name}' aparece duas vezes no session_variables"));
        }
        list.push((name.to_string(), from.to_string()));
    }
    Ok(list)
}

/// `postgres://usuario:senha@host:5432/banco?sslmode=require`
fn read_url(url: &str, dialect: &str, target: &mut DbSettings) -> Result<(), String> {
    let (scheme, rest) = url.trim().split_once("://").ok_or("não é um endereço (banco://usuario:senha@host:porta/nome)")?;
    let of = match scheme.to_ascii_lowercase().as_str() {
        "postgres" | "postgresql" => "postgres",
        "mysql" | "mariadb" => "mysql",
        "sqlserver" | "mssql" => "sqlserver",
        "firebird" | "fb" => "firebird",
        "oracle" => "oracle",
        "sqlite" | "file" => "sqlite",
        other => return Err(format!("não conheço o banco '{other}'")),
    };
    if of != dialect {
        return Err(format!("é de {of}, e o provider, de {dialect}"));
    }
    let (rest, query) = rest.split_once('?').unwrap_or((rest, ""));
    if of == "sqlite" {
        // Só o arquivo: `sqlite://dados/loja.db`, `sqlite:///var/lib/loja.db`, `sqlite:///C:/dados/loja.db`.
        let file = decode(rest)?;
        let drive = file.strip_prefix('/').filter(|f| f.as_bytes().get(1) == Some(&b':'));
        target.database = drive.map_or(file.clone(), str::to_string);
        return Ok(());
    }
    let (place, database) = rest.split_once('/').unwrap_or((rest, ""));
    // A senha pode ter um `@` que esqueceram de escapar: vale o último.
    let host = match place.rsplit_once('@') {
        None => place,
        Some((who, host)) => {
            let (user, password) = who.split_once(':').unwrap_or((who, ""));
            target.user = decode(user)?;
            if !password.is_empty() {
                target.password = decode(password)?;
            }
            host
        }
    };
    // O IPv6 vem entre colchetes: `[::1]:5432`.
    let (name, port) = match host.rsplit_once(':') {
        Some((name, port)) if !port.ends_with(']') => (name, Some(port)),
        _ => (host, None),
    };
    if !name.is_empty() {
        target.host = decode(name)?.trim_matches(['[', ']']).to_string();
    }
    target.port = port.map_or(Ok(0), |p| p.parse().map_err(|_| "a porta não é um número".to_string()))?;
    if !database.is_empty() {
        target.database = decode(database)?;
    }
    for (key, value) in query.split('&').filter_map(|p| p.split_once('=')) {
        if matches!(key.to_ascii_lowercase().as_str(), "sslmode" | "ssl-mode" | "ssl_mode" | "tls") {
            target.tls = match value.to_ascii_lowercase().as_str() {
                "disable" | "disabled" | "off" | "false" => DbTls::Off,
                "require" | "required" | "true" => DbTls::Require,
                "verify-ca" | "verify-full" | "verify_ca" | "verify_identity" | "verify" => DbTls::Verify,
                // O `prefer` aceita ficar sem; aqui a escolha é do `tls`.
                _ => target.tls,
            };
        }
    }
    Ok(())
}

/// `%40` vira `@`.
fn decode(text: &str) -> Result<String, String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        if b != b'%' {
            out.push(b);
            continue;
        }
        let digit = |b: Option<u8>| b.and_then(|b| char::from(b).to_digit(16));
        match (digit(bytes.next()), digit(bytes.next())) {
            (Some(a), Some(b)) => out.push((a * 16 + b) as u8),
            _ => return Err("tem um % sozinho: escreva %25".into()),
        }
    }
    String::from_utf8(out).map_err(|_| "tem um caractere inválido".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_name_is_the_chosen_one_or_the_executable() {
        assert_eq!(application(" Loja API \n"), "Loja API");
        let exe = std::env::current_exe().unwrap().file_stem().unwrap().to_string_lossy().into_owned();
        assert_eq!(application("  "), exe);
    }

    fn url(text: &str, dialect: &str) -> Result<DbSettings, String> {
        let mut s = DbSettings { host: "localhost".into(), user: "do_form".into(), database: "do_form".into(), ..Default::default() };
        read_url(text, dialect, &mut s).map(|()| s)
    }

    #[test]
    fn the_address_in_one_variable() {
        let s = url("postgres://ana:s%40nh%25a@db.local:5433/loja?sslmode=require", "postgres").unwrap();
        assert_eq!((s.user.as_str(), s.password.as_str(), s.host.as_str(), s.port, s.database.as_str(), s.tls), ("ana", "s@nh%a", "db.local", 5433, "loja", DbTls::Require));
        let s = url("mysql://ana:a@b@db/loja", "mysql").unwrap();
        assert_eq!((s.password.as_str(), s.host.as_str(), s.port, s.tls), ("a@b", "db", 0, DbTls::Auto));
        let s = url("sqlserver://[::1]:1433", "sqlserver").unwrap();
        assert_eq!((s.host.as_str(), s.port, s.user.as_str(), s.database.as_str()), ("::1", 1433, "do_form", "do_form"));
        assert_eq!(url("postgresql://[::1]/x", "postgres").unwrap().host, "::1");
        for (text, file) in [("sqlite://dados/loja.db", "dados/loja.db"), ("sqlite:///var/loja.db", "/var/loja.db"), ("sqlite:///C:/a%20b/loja.db", "C:/a b/loja.db")] {
            assert_eq!(url(text, "sqlite").unwrap().database, file);
        }
        // O arquivo do Firebird tem barras, e o do Linux começa por uma.
        for (text, file) in [("firebird://a:b@db/C:/dados/loja.fdb", "C:/dados/loja.fdb"), ("firebird://a:b@db:3051//var/loja.fdb", "/var/loja.fdb"), ("fb://a:b@db/loja", "loja")] {
            assert_eq!(url(text, "firebird").unwrap().database, file);
        }
        assert_eq!(url("oracle://a:b@db:1521/FREEPDB1", "oracle").unwrap().database, "FREEPDB1");
        for (bad, dialect) in [("db:5432/x", "postgres"), ("db2://x/y", "postgres"), ("oracle://x/y", "postgres"), ("mysql://x/y", "postgres"), ("postgres://a:segredo%@h/d", "postgres"), ("postgres://a:segredo@h:70000/d", "postgres")] {
            let e = url(bad, dialect).unwrap_err();
            assert!(!e.contains("segredo"), "{e}");
        }
    }

    #[test]
    fn the_variables_of_the_connection() {
        let of = |t: &str| session_variables(&aylis_core::prop::list_from_line(t), "postgres");
        assert_eq!(of(" app.user = @user;\napp.origem=api=1").unwrap(), [("app.user".into(), "@user".into()), ("app.origem".into(), "api=1".into())]);
        assert!(of("").unwrap().is_empty());
        for bad in ["app.user", "user=@user", "app.us'er=@user", "app..x=1", ".x=1", "app.=1", "app.a=1;APP.A=2", "1.a=2"] {
            assert!(of(bad).is_err(), "{bad}");
        }
        assert!(session_variables(&["user=@user".into()], "mysql").is_ok());
    }

    #[test]
    fn a_secret_from_a_file() {
        let file = std::env::temp_dir().join(format!("aylis-db-secret-{}", std::process::id()));
        std::fs::write(&file, "do arquivo\r\n").unwrap();
        // SAFETY: um nome só deste teste, que ninguém mais lê.
        unsafe { std::env::set_var("AYLIS_DB_TEST_SECRET_FILE", &file) };
        assert_eq!(secret_from_env("AYLIS_DB_TEST_SECRET").as_deref(), Some("do arquivo"));
        assert_eq!(secret_from_env("AYLIS_DB_TEST_NOTHING"), None);
        std::fs::remove_file(file).unwrap();
    }
}
