# Os testes do banco de dados

Os testes do `aylis-db` e os do banco na API (`aylis-api/database`) rodam num banco de verdade. Cada um
vem de uma variável de ambiente; sem ela, é pulado. Os do SQLite (`aylis-db/sqlite`) rodam sempre, num arquivo
temporário.

| Variável | Banco |
|---|---|
| `AYLIS_TEST_POSTGRES` | PostgreSQL |
| `AYLIS_TEST_MYSQL` | MySQL |
| `AYLIS_TEST_MARIADB` | MariaDB |
| `AYLIS_TEST_SQLSERVER` | SQL Server |
| `AYLIS_TEST_CA` | O certificado (PEM) de quem assinou o dos bancos, para o teste do TLS. Opcional |

## Subir os quatro no Docker

As portas ficam só neste computador. O SQL Server pede que você aceite a licença (`ACCEPT_EULA`), e a
senha dele precisa de maiúscula, minúscula, número e símbolo.

```powershell
$senha = 'Aylis_test_1!'
docker run -d --name aylis-test-pg -p 127.0.0.1:15432:5432 -e POSTGRES_PASSWORD=$senha -e POSTGRES_DB=aylis postgres:17-alpine
docker run -d --name aylis-test-mysql -p 127.0.0.1:13306:3306 -e MYSQL_ROOT_PASSWORD=$senha -e MYSQL_DATABASE=aylis mysql:8.4
docker run -d --name aylis-test-mariadb -p 127.0.0.1:13307:3306 -e MARIADB_ROOT_PASSWORD=$senha -e MARIADB_DATABASE=aylis mariadb:11
docker run -d --name aylis-test-mssql -p 127.0.0.1:11433:1433 -e ACCEPT_EULA=Y -e MSSQL_SA_PASSWORD=$senha mcr.microsoft.com/mssql/server:2022-latest
docker exec aylis-test-mssql /opt/mssql-tools18/bin/sqlcmd -S localhost -U sa -P $senha -C -Q "create database aylis"
```

As variáveis (o `!` da senha vira `%21` no endereço):

```powershell
$env:AYLIS_TEST_POSTGRES = 'postgres://postgres:Aylis_test_1%21@127.0.0.1:15432/aylis'
$env:AYLIS_TEST_MYSQL = 'mysql://root:Aylis_test_1%21@127.0.0.1:13306/aylis'
$env:AYLIS_TEST_MARIADB = 'mariadb://root:Aylis_test_1%21@127.0.0.1:13307/aylis'
$env:AYLIS_TEST_SQLSERVER = 'sqlserver://sa:Aylis_test_1%21@127.0.0.1:11433/aylis'
```

## Rodar

Um por vez: alguns testes derrubam conexões e esgotam o pool de propósito.

```powershell
cargo test -p aylis-db --all-features -- --test-threads=1
cargo test -p aylis-api --features openid --lib --test database --test tables -- --test-threads=1
```

## Apagar

```powershell
docker rm -f aylis-test-pg aylis-test-mysql aylis-test-mariadb aylis-test-mssql
```
