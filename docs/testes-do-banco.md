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
| `AYLIS_TEST_FIREBIRD` | Firebird 4 ou mais novo |
| `AYLIS_TEST_ORACLE` | Oracle 23ai ou mais novo (os testes usam o `boolean`). Pede o Instant Client no `PATH` |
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

## O Firebird e o Oracle

O Oracle grátis (`gvenzl/oracle-free:slim`, ~850 MB) leva um ou dois minutos para subir na primeira vez. O
usuário cria tabelas, triggers e o pacote `aylis_session`; o `alter system` e o `v_$session` são só para o
teste que derruba uma conexão.

```powershell
docker run -d --name aylis-test-oracle -p 127.0.0.1:1521:1521 -e ORACLE_PASSWORD=$senha -e APP_USER=aylis -e APP_USER_PASSWORD=$senha gvenzl/oracle-free:slim
$grants = @'
alter session set container = FREEPDB1;
grant create procedure, create trigger, create sequence, alter system to aylis;
grant select on v_$session to aylis;
grant execute on dbms_session to aylis;
'@
$grants | docker exec -i aylis-test-oracle sqlplus -s / as sysdba
$env:AYLIS_TEST_ORACLE = 'oracle://aylis:Aylis_test_1%21@127.0.0.1:1521/FREEPDB1'
```

O **Instant Client** (o Basic Light basta) vem da página da Oracle: extraia numa pasta e ponha-a no `PATH`.

O Firebird roda sem instalar, pelo `.zip` oficial. Numa pasta só dele, com `RemoteBindAddress = 127.0.0.1` no
`firebird.conf`:

```powershell
.\isql.exe -user SYSDBA employee      # create user SYSDBA password '...'; commit; quit;
.\isql.exe -user SYSDBA               # create database 'C:\temp\aylis.fdb' default character set utf8; quit;
.\firebird.exe -a
$env:AYLIS_TEST_FIREBIRD = 'firebird://SYSDBA:<senha>@127.0.0.1:3050/C:/temp/aylis.fdb'
```

## Rodar

Um por vez: alguns testes derrubam conexões e esgotam o pool de propósito.

```powershell
cargo test -p aylis-db --all-features -- --test-threads=1
cargo test -p aylis-api --features openid --lib --test database --test tables -- --test-threads=1
```

## Apagar

```powershell
docker rm -f aylis-test-pg aylis-test-mysql aylis-test-mariadb aylis-test-mssql aylis-test-oracle
```

O Firebird para no menu do ícone dele; depois, apague a pasta e o arquivo do banco.
