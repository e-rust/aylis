//! O contrato dos bancos de dados: o `Database` (do `aylis-db`) cuida do pool, das transações e das
//! medidas; um componente provedor diz como falar com cada banco. O banco é do lado do servidor (uma
//! API, um serviço): a tela nunca conecta.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use crate::Date;

/// Um valor que vai a um banco ou volta dele.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum DbValue {
    #[default]
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    /// Um número exato, em texto (`1234.50`): o dinheiro não passa por arredondamento.
    Decimal(String),
    Text(String),
    Bytes(Vec<u8>),
    Date(Date),
    /// `hh:nn:ss`, com até 6 casas de segundo.
    Time(String),
    /// `aaaa-mm-ddThh:nn:ss`, com até 6 casas; com fuso, vem em UTC (o `Z` no fim).
    DateTime(String),
    /// Um JSON em texto.
    Json(String),
    /// Vários valores para um parâmetro só (`in (:codigos)`), ou uma lista do PostgreSQL.
    List(Vec<DbValue>),
}

/// O que um erro do banco é, para o app decidir.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DbErrorKind {
    /// Não conectou, ou a conexão caiu.
    Connection,
    /// Nenhuma conexão do pool ficou livre a tempo.
    Busy,
    /// Passou do tempo máximo do comando.
    Timeout,
    /// Já existe um registro com a mesma chave.
    Duplicate,
    /// Aponta para um registro que não existe, ou há outros apontando para ele.
    ForeignKey,
    /// Um campo obrigatório, uma regra do banco (`check`) ou um valor que não cabe no campo.
    Constraint,
    /// O banco desfez a transação por outra ao mesmo tempo (deadlock): refazer adianta.
    Conflict,
    /// Um erro levantado de propósito numa trigger ou procedure, com a mensagem de quem a escreveu.
    Raised,
    /// O comando está errado, ou outro erro qualquer.
    #[default]
    Other,
}

/// Um erro do banco. O texto traz o detalhe para o log; não o mostre a quem chama.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DbError {
    pub kind: DbErrorKind,
    pub message: String,
    /// O código do banco (`23505`, `1062`).
    pub code: String,
    /// O comando, sem os valores.
    pub statement: String,
}

impl DbError {
    pub fn new(kind: DbErrorKind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into(), ..Default::default() }
    }

    pub fn with_code(mut self, code: impl Into<String>) -> Self {
        self.code = code.into();
        self
    }

    /// Refazer a transação inteira pode dar certo.
    pub fn can_retry(&self) -> bool {
        self.kind == DbErrorKind::Conflict
    }

    /// A mensagem de um erro levantado de propósito no banco (`RAISE EXCEPTION`, `SIGNAL`, `THROW`).
    pub fn raised(&self) -> Option<&str> {
        (self.kind == DbErrorKind::Raised).then_some(self.message.as_str())
    }
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)?;
        if !self.code.is_empty() {
            write!(f, " ({})", self.code)?;
        }
        if !self.statement.is_empty() {
            write!(f, " em: {}", self.statement)?;
        }
        Ok(())
    }
}

impl std::error::Error for DbError {}

/// Para o `?` de um handler, que devolve o erro em texto.
impl From<DbError> for String {
    fn from(e: DbError) -> Self {
        e.to_string()
    }
}

/// Onde conectar.
#[derive(Clone, Default, PartialEq)]
pub struct DbSettings {
    pub host: String,
    /// 0: a porta padrão do banco.
    pub port: u16,
    pub database: String,
    pub user: String,
    pub password: String,
    pub tls: DbTls,
    /// O certificado (PEM) de quem assinou o do servidor; vazio: os do sistema.
    pub ca_file: String,
    pub connect_timeout: Duration,
    /// O tempo máximo de um comando; zero: sem limite.
    pub statement_timeout: Duration,
    /// O nome do programa, como o banco mostra nas conexões.
    pub application: String,
}

/// Sem a senha: um `{:?}` num log não pode mostrá-la.
impl fmt::Debug for DbSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DbSettings({}@{}:{}/{}, {:?})", self.user, self.host, self.port, self.database, self.tls)
    }
}

/// A criptografia da conexão com o banco.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DbTls {
    /// Neste computador, sem; para fora dele, com, e conferindo o certificado (o `verify`).
    #[default]
    Auto,
    /// Sem criptografia: só numa rede fechada (a do Docker Compose).
    Off,
    /// Com criptografia, sem conferir de quem é o certificado.
    Require,
    /// Com criptografia, conferindo o certificado e o nome do servidor.
    Verify,
}

impl crate::prop::PropEnum for DbTls {
    const NAMES: &'static [&'static str] = &["auto", "off", "require", "verify"];

    fn from_index(index: usize) -> Option<Self> {
        [Self::Auto, Self::Off, Self::Require, Self::Verify].get(index).copied()
    }

    fn index(self) -> usize {
        self as usize
    }
}

impl DbSettings {
    /// A criptografia a usar, com o `auto` resolvido.
    pub fn real_tls(&self) -> DbTls {
        let host = self.host.trim();
        let local = host.is_empty() || host.eq_ignore_ascii_case("localhost") || host.starts_with('/') || host.trim_matches(['[', ']']).parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback());
        match self.tls {
            DbTls::Auto if local => DbTls::Off,
            DbTls::Auto => DbTls::Verify,
            other => other,
        }
    }
}

/// Quanto uma transação enxerga das outras ao mesmo tempo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DbIsolation {
    /// O padrão do banco.
    #[default]
    Default,
    ReadCommitted,
    RepeatableRead,
    /// Como se rodasse sozinha; o banco pode pedir para refazer ([`DbErrorKind::Conflict`]).
    Serializable,
}

impl DbIsolation {
    /// Como se escreve no SQL.
    pub fn sql(self) -> Option<&'static str> {
        match self {
            Self::Default => None,
            Self::ReadCommitted => Some("read committed"),
            Self::RepeatableRead => Some("repeatable read"),
            Self::Serializable => Some("serializable"),
        }
    }
}

/// Um passo de uma transação; os pontos de dentro dela são numerados.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DbStep {
    Begin(DbIsolation),
    Commit,
    Rollback,
    /// Marca um ponto para onde voltar.
    Save(u32),
    RollbackTo(u32),
    /// Esquece o ponto, ficando com o que foi feito.
    Release(u32),
}

/// Como o banco escreve os parâmetros.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DbPlaceholder {
    /// `$1`
    Dollar,
    /// `@P1`
    AtP,
    /// `?`, na ordem
    Question,
    /// `:p1`, pelo nome
    Named,
}

/// O que muda de um banco para outro no texto dos comandos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DbDialect {
    /// `postgres`, `mysql`, `sqlserver`, `sqlite`, `firebird`, `oracle`.
    pub name: &'static str,
    pub placeholder: DbPlaceholder,
    /// O nulo vai escrito no comando: o banco não converte um parâmetro nulo sem tipo.
    pub null_in_text: bool,
    /// Num texto, a barra invertida escapa o próximo caractere.
    pub backslash_escapes: bool,
    /// Num erro dentro da transação, o banco recusa os comandos seguintes até desfazer.
    pub error_ends_transaction: bool,
}

/// Quem recebe as linhas de uma consulta, uma por vez.
pub trait DbRows {
    /// Os nomes das colunas, antes da primeira linha (também sem linha nenhuma).
    fn columns(&mut self, names: Vec<String>);
    /// `false`: não quer mais.
    fn row(&mut self, values: Vec<DbValue>) -> bool;
}

/// Uma conexão aberta, usada por uma thread por vez.
pub trait DbConnection: Send {
    /// Roda um comando, já com os parâmetros no jeito do banco. Com `rows`, entrega as linhas dele.
    /// Devolve quantas linhas mudou (ou leu).
    fn run(&mut self, sql: &str, params: &[DbValue], rows: Option<&mut dyn DbRows>) -> Result<u64, DbError>;

    /// Roda um texto com vários comandos, sem parâmetros.
    fn script(&mut self, sql: &str) -> Result<(), DbError>;

    /// Grava valores na conexão, para as triggers e as regras do banco lerem.
    fn set_session(&mut self, values: &[(String, String)]) -> Result<(), DbError>;

    fn step(&mut self, step: DbStep) -> Result<(), DbError>;

    /// Depois de um erro, a transação ainda existe e aceita comandos? Há banco que a desfaz sozinho.
    fn transaction_open(&mut self) -> bool {
        true
    }

    /// Confere se o banco ainda responde.
    fn ping(&mut self) -> Result<(), DbError>;

    /// A conexão não serve mais.
    fn is_closed(&self) -> bool;
}

/// Quem sabe falar com um banco.
pub trait DbDriver: Send + Sync {
    fn dialect(&self) -> DbDialect;
    fn connect(&self, settings: &DbSettings) -> Result<Box<dyn DbConnection>, DbError>;
}

/// O componente provedor de um banco.
pub trait DatabaseProvider {
    /// `Err`: o programa foi compilado sem ele.
    fn driver(&self) -> Result<Arc<dyn DbDriver>, String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outside_this_computer_the_connection_is_encrypted() {
        let tls = |host: &str, tls| DbSettings { host: host.into(), tls, ..Default::default() }.real_tls();
        for local in ["", "localhost", "127.0.0.1", "[::1]", "/var/run/postgresql"] {
            assert_eq!(tls(local, DbTls::Auto), DbTls::Off, "{local}");
        }
        for other in ["db", "10.0.0.5", "localhost.mal.com", "127.0.0.1.mal.com"] {
            assert_eq!(tls(other, DbTls::Auto), DbTls::Verify, "{other}");
        }
        assert_eq!((tls("db", DbTls::Off), tls("localhost", DbTls::Require)), (DbTls::Off, DbTls::Require));
        let shown = format!("{:?}", DbSettings { password: "segredo".into(), ..Default::default() });
        assert!(!shown.contains("segredo"));
    }
}
