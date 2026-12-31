//! # aylis-db
//!
//! O banco de dados do lado do servidor (uma API, um serviço). A tela nunca conecta: ela fala com a
//! API.
//!
//! | Componente | O que é |
//! |---|---|
//! | [`Database`] | a conexão: onde fica o banco, o pool, quem chama visível nas triggers, o log |
//! | [`PostgresDriver`], [`MySqlDriver`], [`SqlServerDriver`], [`FirebirdDriver`], [`OracleDriver`], [`SqliteDriver`] | o provedor de cada banco |
//!
//! O código pega uma conexão ([`Db`]) do pool ([`DbPool`]), usa e solta. Os parâmetros vão por nome
//! (`:codigo`) em todos os bancos, e nunca no meio do texto.

mod component;
mod connection;
#[cfg(all(feature = "firebird", not(target_arch = "wasm32")))]
mod firebird;
mod migrate;
mod monitor;
#[cfg(all(feature = "mysql", not(target_arch = "wasm32")))]
mod mysql;
#[cfg(all(feature = "oracle", not(target_arch = "wasm32")))]
mod oracle;
mod pool;
#[cfg(all(feature = "postgres", not(target_arch = "wasm32")))]
mod postgres;
mod sql;
#[cfg(all(feature = "sqlite", not(target_arch = "wasm32")))]
mod sqlite;
#[cfg(all(feature = "sqlserver", not(target_arch = "wasm32")))]
mod sqlserver;
#[cfg(all(any(feature = "mysql", feature = "postgres", feature = "sqlserver"), not(target_arch = "wasm32")))]
mod tls;
mod value;

pub use aylis_core::providers::{DbError, DbErrorKind, DbIsolation, DbSettings, DbTls, DbValue};
pub use component::{DB_STATEMENT_LOG, Database, FirebirdDriver, MySqlDriver, OracleDriver, PostgresDriver, SqlServerDriver, SqliteDriver, databases, migrate, pool, register, secret_from_env};
pub use connection::{Db, DbParams};
pub use migrate::DbMigration;
pub use monitor::{DbLog, DbStatement, DbStatementLog, DbWatch};
pub use pool::{DbPool, DbPoolSettings, DbPoolStats};
#[cfg(all(feature = "sqlite", not(target_arch = "wasm32")))]
pub use sqlite::sqlite_file;
pub use value::{DbRow, FromDb, ToDb, to_json as value_to_json};
