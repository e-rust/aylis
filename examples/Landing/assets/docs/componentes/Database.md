# Database

A conexão com um banco de dados, do lado do servidor (uma API, um serviço). Diz onde ele está e quantas conexões abrir; o código pega uma, usa e ela volta para o pool.

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `log_statements` | Registrar os comandos SQL | um de: `slow`, `all`, `off` | Os comandos que vão para o log e para o `on_statement`. |
| `slow_statement` | Comando demorado a partir de | duração (ms) | A partir de quanto tempo um comando é lento, em ms. |
| `text_as_varchar` | Texto como varchar | lógico | Só no SQL Server: os parâmetros de texto vão como `varchar` (`CAST(@P1 AS VARCHAR(8000))`), e não como `nvarchar`. Para as colunas `varchar`: comparadas com um `nvarchar`, o banco converte a coluna inteira e deixa de usar o índice dela. O caractere que não existe na página de código do banco vira `?`, por isso nasce desligado. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Qual banco é: um `PostgresDriver`, `MySqlDriver`, `SqlServerDriver`, `FirebirdDriver`, `OracleDriver` ou `SqliteDriver`. |
| `host` | Embutido em | texto | O computador do banco. No SQL Server, pode ter a instância (`servidor\SQLEXPRESS`). |
| `port` | Porta | inteiro | 0: a porta padrão do banco. |
| `database` | Banco de dados | texto | O nome do banco de dados. No SQLite, o arquivo (`dados/loja.db`): um relativo é ao lado do executável. No Firebird, o arquivo no computador do banco ou o apelido dele; no Oracle, o serviço. |
| `user` | Usuário | texto | Com quem o programa entra no banco. |
| `migrations` | Pasta das migrações | texto | A pasta dos scripts que criam e atualizam o banco, dentro dos `assets` (`assets/migrations`): `0001_clientes.sql`, `0002_pedidos.sql`. O `ApiServer` roda os que faltam antes de atender; noutro programa, chame o `migrate`. Vazia: o banco não é atualizado. |
| `application_name` | Nome do programa | texto | O nome do programa que o banco vê (o `PROGRAM_NAME()` do SQL Server, o `application_name` do PostgreSQL, o `program_name` do MySQL, o módulo no Oracle), para uma regra de logon ou o monitor do banco. Vazio: o nome do executável. O SQLite e o Firebird não têm. |

### Limites

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `pool_size` | Máximo de conexões no pool | inteiro | O máximo de conexões abertas ao mesmo tempo. Com várias cópias do programa, cada uma tem o seu. |
| `pool_min` | Mínimo de conexões no pool | inteiro | As conexões que ficam abertas mesmo sem uso. |
| `pool_wait` | Espera por uma conexão | duração (ms) | Quanto esperar por uma conexão livre antes de desistir, em ms. |
| `idle_timeout` | Fechar a parada após | duração (ms) | Sem uso por este tempo, a conexão fecha. 0: não fecha. |
| `max_lifetime` | Vida de uma conexão | duração (ms) | Uma conexão aberta há este tempo é trocada por uma nova. 0: não troca. |
| `connect_timeout` | Tempo limite para conectar | duração (ms) | Quanto esperar o banco aceitar uma conexão nova. |
| `statement_timeout` | Prazo de um comando | duração (ms) | O tempo máximo de um comando, em ms. 0: sem limite. |

### Segurança

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `password_env` | Variável da senha | texto | A variável de ambiente que tem a senha. Com `_FILE` no fim do nome dela (`DB_PASSWORD_FILE`), a senha é lida do arquivo, como nos segredos do Docker. |
| `url_env` | Variável da conexão | texto | A variável de ambiente com o endereço inteiro (`postgres://usuario:senha@host:5432/banco`). O que vier nela vale mais que o `host`, o `port`, o `database` e o `user`. |
| `tls` | Conexão cifrada (TLS) | um de: `auto`, `off`, `require`, `verify` | A criptografia da conexão. `auto`: sem, neste computador; com, e conferindo o certificado, para fora dele. O Firebird não usa certificados: a criptografia dele nasce da senha, e aqui só se confere que está ligada. |
| `ca_file` | Certificado da autoridade | texto | O certificado (PEM) de quem assinou o do servidor, se não for um conhecido do sistema. No Oracle, a pasta da carteira (wallet). |
| `session_variables` | Variáveis da sessão | lista de textos (`["a", "b"]`) | O que gravar na conexão a cada uso, para as triggers lerem: `app.user=@user` grava quem chamou a API, e `app.empresa=@user.empresa`, um dado dele. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_statement` | — | — |  |

## Em código

No form, o `Database1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Database", "name": "Database1", "on_statement": "database1_statement" }
```

E o handler, um método do form (`self.Database1` já é um `Database`):

```rust
impl FrmPrincipal {
    pub fn database1_statement(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("Database1: on_statement");
    }
}
```
