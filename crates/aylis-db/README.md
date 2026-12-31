# aylis-db

A conexão do Aylis com o banco de dados, do lado do servidor (uma API, um serviço): o pool, as
transações, o usuário de quem chama visível nas triggers e as medidas de cada comando. Os bancos são
provedores, um por feature: PostgreSQL, MySQL/MariaDB, SQL Server, Firebird, Oracle
(precisa do Instant Client na máquina) e SQLite.

Este crate é uma peça do Aylis: os apps não dependem dele direto, e sim do
[`aylis`](https://crates.io/crates/aylis), que junta todos e liga só o que o projeto usa.

## Links

- Site e documentação: https://e-rust.github.io/aylis/
- Código e releases: https://github.com/e-rust/aylis

## Licença

MIT.
