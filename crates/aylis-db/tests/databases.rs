//! A mesma bateria em cada banco: os valores, os erros, as transações, o pool e as triggers.

#![cfg(all(feature = "postgres", feature = "mysql", feature = "sqlserver", feature = "firebird", feature = "oracle"))]

mod support;

use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Barrier, mpsc};
use std::time::{Duration, Instant};

use aylis_core::{Date, DateTime, Time};
use aylis_db::{DbError, DbErrorKind, DbIsolation, DbMigration, DbTls, DbValue, ToDb};
use serde::Deserialize;
use serde_json::json;
use support::Bank::*;
use support::*;

type Done = Result<(), DbError>;

// ---------------------------------------------------------------------------
// Os valores

#[test]
fn every_value_goes_and_comes_back() {
    each_bank(|bank, pool| {
        let db = pool.connect().unwrap();
        db.script(&bank.drop_table("t_values")).unwrap();
        db.script(bank.pick(
            "create table t_values (id int primary key, b boolean, i bigint, d decimal(38,10), f double precision, s text, x bytea, dt date, tm time(6), ts timestamp(6), j json)",
            "create table t_values (id int primary key, b boolean, i bigint, d decimal(38,10), f double, s longtext character set utf8mb4, x longblob, dt date, tm time(6), ts datetime(6), j json)",
            "create table t_values (id int primary key, b bit, i bigint, d decimal(38,10), f float, s nvarchar(max), x varbinary(max), dt date, tm time(6), ts datetime2(6), j nvarchar(max))",
            "create table t_values (id int primary key, b boolean, i bigint, d decimal(38,10), f double precision, s blob sub_type text, x blob, dt date, tm time, ts timestamp, j blob sub_type text)",
            "create table t_values (id int primary key, b boolean, i number(19), d number(38,10), f binary_double, s clob, x blob, dt date, tm interval day to second(6), ts timestamp(6), j clob)",
        ))
        .unwrap();
        let insert = "insert into t_values (id, b, i, d, f, s, x, dt, tm, ts, j) values (:id, :b, :i, :d, :f, :s, :x, :dt, :tm, :ts, :j)";
        let day = Date::new(2026, 12, 16).unwrap();
        let time = Time::with_millis(23, 59, 59, 123).unwrap();
        let dec = |s: &str| DbValue::Decimal(s.into());
        let long = "çãé😀'\"\\%_;--\n\t".repeat(20_000);
        let bytes: Vec<u8> = (0..300_000u32).map(|i| (i % 256) as u8).collect();
        let j = json!({"a": [1, null, "ç"], "b": {"c": 1.5}});
        let rows: [(i32, bool, i64, DbValue, f64, &str, Vec<u8>, Date, Time); 4] = [
            (1, true, i64::MAX, dec("1234567890123456789012345678.0123456789"), 0.1, "", vec![], day, time),
            (2, false, i64::MIN, dec("-0.0000000001"), -1.7976931348623157e308, long.as_str(), bytes, Date::new(1753, 1, 1).unwrap(), Time::default()),
            (3, true, 0, dec("0"), 5e-300, "'); drop table t_values; --", vec![0], Date::new(9999, 12, 31).unwrap(), time),
            (4, true, -1, dec("99.5"), 0.0, " espaços  ", vec![255, 0, 255], Date::new(1900, 2, 28).unwrap(), time),
        ];
        for (id, b, i, d, f, s, x, dt, tm) in &rows {
            let ts = DateTime::new(*dt, *tm);
            assert_eq!(db.execute(insert, &[("id", id), ("b", b), ("i", i), ("d", d), ("f", f), ("s", s), ("x", x), ("dt", dt), ("tm", tm), ("ts", &ts), ("j", &j)]).unwrap(), 1);
            let r = db.first("select * from t_values where id = :id", &[("id", id)]).unwrap().unwrap();
            assert_eq!((r.get::<bool>("b").unwrap(), r.get::<i64>("i").unwrap(), r.get::<f64>("f").unwrap()), (*b, *i, *f), "{bank:?} {id}");
            // No Oracle, o texto vazio é nulo, e os bytes vazios voltam nulos.
            assert!(r.get::<Option<String>>("s").unwrap().unwrap_or_default() == *s && r.get::<Option<Vec<u8>>>("x").unwrap().unwrap_or_default() == *x, "{bank:?} {id}");
            assert_eq!((r.get::<Date>("dt").unwrap(), r.get::<Time>("tm").unwrap(), r.get::<DateTime>("ts").unwrap()), (*dt, *tm, ts), "{bank:?} {id}");
            assert_eq!(*r.value("b").unwrap(), DbValue::Bool(*b), "{bank:?}");
            let DbValue::Decimal(got) = r.value("d").unwrap() else { panic!("{bank:?}: {:?}", r.value("d")) };
            let DbValue::Decimal(sent) = d else { unreachable!() };
            assert_eq!(got.split_once('.').unwrap().1.len(), 10, "{bank:?}: as casas da coluna");
            let trim = |s: &str| if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s.to_string() };
            assert_eq!(trim(got), trim(sent), "{bank:?}");
            let back: serde_json::Value = serde_json::from_str(&r.get::<String>("j").unwrap()).unwrap();
            assert_eq!(back, j, "{bank:?}");
        }
        assert_eq!(db.value::<i64>("select count(*) from t_values", &[]).unwrap(), 4, "a tabela continua lá");

        if bank == Oracle {
            assert_eq!(db.value::<i64>("select dbms_lob.getlength(x) from t_values where id = 1", &[]).unwrap(), 0, "o que foi gravado é vazio, e não nulo");
        }

        // Tudo nulo.
        let none: Option<i64> = None;
        let params: Vec<(&str, &dyn ToDb)> = ["b", "i", "d", "f", "s", "x", "dt", "tm", "ts", "j"].into_iter().map(|n| (n, &none as &dyn ToDb)).chain([("id", &5 as &dyn ToDb)]).collect();
        // Um nulo sem tipo numa coluna de bytes do SQL Server precisa do literal, que o `bind` escreve.
        db.execute(insert, &params).unwrap();
        let r = db.first("select * from t_values where id = 5", &[]).unwrap().unwrap();
        assert!(r.values()[1..].iter().all(|v| *v == DbValue::Null), "{bank:?}: {r:?}");
        assert!(r.get::<String>("s").is_err() && r.get::<Option<String>>("s").unwrap().is_none());
        // A busca pelo próprio valor.
        for (id, b, i, d, _, _, _, dt, tm) in &rows {
            let ts = DateTime::new(*dt, *tm);
            let found: i32 = db.value("select id from t_values where id = :id and b = :b and i = :i and d = :d and dt = :dt and tm = :tm and ts = :ts", &[("id", id), ("b", b), ("i", i), ("d", d), ("dt", dt), ("tm", tm), ("ts", &ts)]).unwrap();
            assert_eq!(found, *id, "{bank:?}");
        }
        db.script(&bank.drop_table("t_values")).unwrap();
    });
}

#[test]
fn the_types_of_each_bank() {
    let check = |bank: Bank, sql: &str, expected: &[(&str, DbValue)]| {
        if !banks().contains(&bank) {
            return;
        }
        let db = open(bank, |_| {}).connect().unwrap();
        let r = db.first(sql, &[]).unwrap().unwrap();
        for (name, value) in expected {
            assert_eq!(r.value(name), Some(value), "{bank:?} {name}");
        }
        assert_eq!(r.columns().len(), expected.len(), "{bank:?}: faltou conferir uma coluna");
    };
    let (text, int, dec, date) = (|s: &str| DbValue::Text(s.into()), DbValue::Int, |s: &str| DbValue::Decimal(s.into()), |s: &str| DbValue::DateTime(s.into()));
    let list = |v: Vec<DbValue>| DbValue::List(v);
    check(
        Postgres,
        "select 1::int2 i2, 0.1::float4 f4, 'x'::char(3) c3, 'v'::varchar v, 'n'::name n, '12.30'::money m, 'a0eebc99-9c0b-4ef8-bb6d-6bb9bd380a11'::uuid u, '{\"a\": 1}'::jsonb jb,
         '2026-12-16 10:20:30.5-03'::timestamptz tz, '10:20:30.000001'::time t, '10:20:30-03'::timetz ttz, '1 year 2 days 00:00:01'::interval iv, '10.0.0.1'::inet ip, '10.0.0.0/8'::cidr net, '::1'::inet ip6,
         '08:00:2b:01:02:03'::macaddr mac, array[1,null,3] a, array[['a','b'],['c','d']] aa, '{}'::int[] e, 'infinity'::timestamp inf, '-infinity'::date minf, 'NaN'::numeric nan, 1e20::numeric big, 12::oid o, '24:00'::time t24, 'NaN'::float8 is not null ok, null::int nul",
        &[
            ("i2", int(1)), ("f4", DbValue::Float(0.1)), ("c3", text("x  ")), ("v", text("v")), ("n", text("n")), ("m", dec("12.30")), ("u", text("a0eebc99-9c0b-4ef8-bb6d-6bb9bd380a11")),
            ("jb", DbValue::Json("{\"a\": 1}".into())), ("tz", date("2026-12-16T13:20:30.5Z")), ("t", DbValue::Time("10:20:30.000001".into())), ("ttz", text("10:20:30-03:00")), ("iv", text("1 year 2 days 00:00:01")),
            ("ip", text("10.0.0.1")), ("net", text("10.0.0.0/8")), ("ip6", text("::1")), ("mac", text("08:00:2b:01:02:03")), ("a", list(vec![int(1), DbValue::Null, int(3)])),
            ("aa", list(vec![list(vec![text("a"), text("b")]), list(vec![text("c"), text("d")])])), ("e", list(vec![])), ("inf", text("infinity")), ("minf", text("-infinity")), ("nan", dec("NaN")),
            ("big", dec("100000000000000000000")), ("o", int(12)), ("t24", DbValue::Time("24:00:00".into())), ("ok", DbValue::Bool(true)), ("nul", DbValue::Null),
        ],
    );
    for bank in [MySql, MariaDb] {
        check(
            bank,
            "select cast(18446744073709551615 as unsigned) u, cast(-5 as signed) s, cast('2026-12-16 10:20:30.5' as datetime(6)) d, cast('-30:00:01' as time) t, cast('x' as binary) b, 1.50 dc, 'ç' c, null n, 1 = 1 yes",
            &[("u", dec("18446744073709551615")), ("s", int(-5)), ("d", date("2026-12-16T10:20:30.5")), ("t", DbValue::Time("-30:00:01".into())), ("b", DbValue::Bytes(b"x".to_vec())), ("dc", dec("1.50")), ("c", text("ç")), ("n", DbValue::Null), ("yes", if bank == MySql { int(1) } else { int(1) })],
        );
    }
    check(
        SqlServer,
        "select cast(255 as tinyint) t, cast(-1 as smallint) s, cast(0.1 as real) r, cast('2026-12-16T10:20:30.997' as datetime) dt, cast('2026-12-16T10:20:00' as smalldatetime) sd, cast('2026-12-16T10:20:30.1234567' as datetime2(7)) d2,
         cast('2026-12-16T10:20:30-03:00' as datetimeoffset) o, cast('A0EEBC99-9C0B-4EF8-BB6D-6BB9BD380A11' as uniqueidentifier) u, cast(12.3 as money) m, cast('<a>1</a>' as xml) x, cast('é' as varchar(5)) v, cast('a' as char(3)) c, cast('10:20:30.5' as time) h, null n",
        &[
            ("t", int(255)), ("s", int(-1)), ("r", DbValue::Float(0.1)), ("dt", date("2026-12-16T10:20:30.997")), ("sd", date("2026-12-16T10:20:00")), ("d2", date("2026-12-16T10:20:30.123456")), ("o", date("2026-12-16T13:20:30Z")),
            ("u", text("a0eebc99-9c0b-4ef8-bb6d-6bb9bd380a11")), ("m", dec("12.3000")), ("x", text("<a>1</a>")), ("v", text("é")), ("c", text("a  ")), ("h", DbValue::Time("10:20:30.5".into())), ("n", DbValue::Null),
        ],
    );
    check(
        Firebird,
        "select cast(-1 as smallint) s, cast(0.1 as float) f, cast('x' as char(3)) c3, cast('é' as varchar(5)) v, cast(1234.5 as numeric(9,2)) n92, cast(12 as int128) i, cast('170141183460469231731687303715884105727' as int128) big, cast('1.10' as decfloat(34)) df,
         timestamp '2026-12-16 10:20:30.1234' ts, timestamp '2026-12-16 10:20:30.5 -03:00' tz, time '10:20:30.0001' t, time '10:20:30 -03:00' ttz, date '2026-12-16' d, 1 = 1 ok, x'00ff' b, cast('txt' as blob sub_type text) bt, cast(x'01' as blob) bb, null nul, 1 \"Mista\" from rdb$database",
        &[
            ("s", int(-1)), ("f", DbValue::Float(0.1)), ("c3", text("x  ")), ("v", text("é")), ("n92", dec("1234.50")), ("i", int(12)), ("big", dec("170141183460469231731687303715884105727")), ("df", dec("1.10")),
            ("ts", date("2026-12-16T10:20:30.1234")), ("tz", date("2026-12-16T13:20:30.5Z")), ("t", DbValue::Time("10:20:30.0001".into())), ("ttz", text("10:20:30-03:00")), ("d", DbValue::Date(Date::new(2026, 12, 16).unwrap())), ("ok", DbValue::Bool(true)),
            ("b", DbValue::Bytes(vec![0, 255])), ("bt", text("txt")), ("bb", DbValue::Bytes(vec![1])), ("nul", DbValue::Null), ("Mista", int(1)),
        ],
    );
    check(
        Oracle,
        "select cast(5 as number(3)) n3, cast(1234.5 as number(9,2)) n92, 1/4 q, 12345678901234567890123 big, cast(0.1 as binary_float) bf, cast(0.1 as binary_double) bd, cast(1.5 as float) f, cast('x' as char(3)) c3, n'é' nv, to_clob('longo') c, hextoraw('00ff') r, to_blob(hextoraw('01')) b,
         to_date('2026-12-16T10:20:30') d, to_timestamp('2026-12-16T10:20:30.123456') ts, to_timestamp_tz('2026-12-16T10:20:30.5-03:00') tz, interval '-30:00:01' hour to second iv, interval '1-2' year to month ym, true ok, json_serialize(json('{\"a\":1}')) j, null nul, 1 \"Mista\" from dual",
        &[
            ("n3", int(5)), ("n92", dec("1234.50")), ("q", dec("0.25")), ("big", dec("12345678901234567890123")), ("bf", DbValue::Float(0.1)), ("bd", DbValue::Float(0.1)), ("f", DbValue::Float(1.5)), ("c3", text("x  ")), ("nv", text("é")), ("c", text("longo")), ("r", DbValue::Bytes(vec![0, 255])), ("b", DbValue::Bytes(vec![1])),
            ("d", date("2026-12-16T10:20:30")), ("ts", date("2026-12-16T10:20:30.123456")), ("tz", date("2026-12-16T13:20:30.5Z")), ("iv", DbValue::Time("-30:00:01".into())), ("ym", text("+01-02")), ("ok", DbValue::Bool(true)), ("j", text("{\"a\":1}")), ("nul", DbValue::Null), ("Mista", int(1)),
        ],
    );
}

#[test]
fn enums_domains_and_composites_of_postgres() {
    if !banks().contains(&Postgres) {
        return;
    }
    let db = open(Postgres, |_| {}).connect().unwrap();
    db.script("drop table if exists t_kinds; drop domain if exists cpf_t; drop type if exists mood_t; drop type if exists pair_t; create type mood_t as enum ('feliz','triste'); create domain cpf_t as varchar(11) check (length(value) = 11); create type pair_t as (a int, b int); create table t_kinds (m mood_t, c cpf_t, ms mood_t[])").unwrap();
    db.execute("insert into t_kinds values (:m, :c, array[:m]::mood_t[])", &[("m", &"feliz"), ("c", &"12345678901")]).unwrap();
    let r = db.first("select * from t_kinds", &[]).unwrap().unwrap();
    assert_eq!(r.values(), [DbValue::Text("feliz".into()), DbValue::Text("12345678901".into()), DbValue::List(vec![DbValue::Text("feliz".into())])]);
    assert_eq!(db.execute("insert into t_kinds (c) values (:c)", &[("c", &"1")]).unwrap_err().kind, DbErrorKind::Constraint);
    let e = db.query("select row(1,2)::pair_t p", &[]).unwrap_err();
    assert!(e.message.contains("::text"), "{e}");
    assert_eq!(db.value::<String>("select (row(1,2)::pair_t)::text", &[]).unwrap(), "(1,2)");
    db.script("drop table t_kinds; drop domain cpf_t; drop type mood_t; drop type pair_t").unwrap();
}

#[test]
fn a_local_time_is_the_same_instant_in_the_database() {
    if !banks().contains(&Postgres) {
        return;
    }
    // Sem a plataforma, o local do teste é o UTC; a sessão do banco fica noutro fuso.
    let db = open(Postgres, |_| {}).connect().unwrap();
    db.script("set time zone 'America/Sao_Paulo'").unwrap();
    let at = DateTime::parse_iso("2026-12-16T10:00:00").unwrap();
    let text: String = db.value("select to_char(:at::timestamptz at time zone 'UTC', 'YYYY-MM-DD HH24:MI')", &[("at", &at)]).unwrap();
    assert_eq!(text, "2026-12-16 10:00");
    assert_eq!(db.value::<DateTime>("select :at::timestamptz", &[("at", &at)]).unwrap(), at);
    assert_eq!(db.value::<DateTime>("select :at::timestamp", &[("at", &at)]).unwrap(), at, "sem fuso, a hora fica como está");
}

#[test]
fn a_parameter_of_another_type_is_converted() {
    each_bank(|bank, pool| {
        let db = pool.connect().unwrap();
        db.script(&bank.drop_table("t_convert")).unwrap();
        db.script("create table t_convert (i int, s varchar(20), d decimal(10,2))").unwrap();
        // O texto de um JSON num inteiro, o inteiro num texto e num decimal.
        db.execute("insert into t_convert values (:i, :s, :d)", &[("i", &"42"), ("s", &7), ("d", &10)]).unwrap();
        let r = db.first("select * from t_convert", &[]).unwrap().unwrap();
        assert_eq!((r.get::<i32>("i").unwrap(), r.get::<String>("s").unwrap(), r.get::<f64>("d").unwrap()), (42, "7".into(), 10.0), "{bank:?}");
        let sum: i64 = db.value("select sum(i) from t_convert", &[]).unwrap();
        assert_eq!(sum, 42, "{bank:?}");
        // O filtro opcional, com e sem valor.
        for (filter, count) in [(None, 1), (Some("7"), 1), (Some("8"), 0)] {
            let n: i64 = db.value(bank.pick("select count(*) from t_convert where (:s::text is null or s = :s)", "select count(*) from t_convert where (:s is null or s = :s)", "select count(*) from t_convert where (:s is null or s = :s)", "select count(*) from t_convert where (:s is null or s = :s)", "select count(*) from t_convert where (:s is null or s = :s)"), &[("s", &filter)]).unwrap();
            assert_eq!(n, count, "{bank:?} {filter:?}");
        }
        db.script(&bank.drop_table("t_convert")).unwrap();
    });
}

#[test]
fn lists_rows_and_structs() {
    #[derive(Debug, Deserialize, PartialEq)]
    struct Item {
        id: i32,
        nome: String,
        preco: Option<f64>,
    }
    each_bank(|bank, pool| {
        let db = pool.connect().unwrap();
        db.script(&bank.drop_table("t_items")).unwrap();
        db.script("create table t_items (id int primary key, nome varchar(50), preco decimal(10,2))").unwrap();
        for i in 1..=5 {
            db.execute("insert into t_items values (:id, :nome, :preco)", &[("id", &i), ("nome", &format!("item {i}")), ("preco", &(i % 2 == 0).then_some(f64::from(i) + 0.5))]).unwrap();
        }
        let of = |ids: Vec<i64>| db.query_as::<Item>("select id, nome, preco from t_items where id in (:ids) order by id", &[("ids", &ids)]).unwrap();
        assert_eq!(of(vec![5, 2, 99]), [Item { id: 2, nome: "item 2".into(), preco: Some(2.5) }, Item { id: 5, nome: "item 5".into(), preco: None }], "{bank:?}");
        assert!(of(vec![]).is_empty());
        assert_eq!(of((1..=500).collect()).len(), 5, "{bank:?}");
        let names: Vec<(i32, String)> = db.query_as("select id, nome from t_items where nome in (:n) order by id", &[("n", &vec!["item 1", "item 3"])]).unwrap();
        assert_eq!(names, [(1, "item 1".into()), (3, "item 3".into())], "{bank:?}");
        assert_eq!(db.first_as::<Item>("select * from t_items where id = 99", &[]).unwrap(), None);
        assert!(db.value::<i64>("select id from t_items where id = 99", &[]).is_err());
        assert_eq!(db.value::<Option<i64>>("select id from t_items where id = 99", &[]).unwrap(), None);
        let rows = db.query("select id, nome, preco from t_items order by id", &[]).unwrap();
        assert_eq!(serde_json::to_string(&rows[0]).unwrap(), r#"{"id":1,"nome":"item 1","preco":null}"#, "{bank:?}");
        assert_eq!(serde_json::to_string(&rows[1]).unwrap(), r#"{"id":2,"nome":"item 2","preco":2.5}"#, "{bank:?}");
        // Os nomes vêm mesmo sem linha nenhuma, e o comando que não é consulta não tem linhas.
        assert!(db.query("update t_items set nome = nome where id = 1", &[]).unwrap().is_empty(), "{bank:?}");
        assert_eq!(db.execute("update t_items set preco = 1", &[]).unwrap(), 5, "{bank:?}");
        assert_eq!(db.execute("delete from t_items where id > :id", &[("id", &3)]).unwrap(), 2, "{bank:?}");
        assert_eq!(db.execute("delete from t_items where id > :id", &[("id", &3)]).unwrap(), 0, "{bank:?}");
        db.script(&bank.drop_table("t_items")).unwrap();
    });
}

#[test]
fn many_rows_one_at_a_time() {
    each_bank(|bank, pool| {
        let db = pool.connect().unwrap();
        let sql = bank.pick(
            "select n from generate_series(1, 200000) n",
            "with recursive a(d) as (select 0 union all select d + 1 from a where d < 9) select 1 + a.d + 10 * b.d + 100 * c.d + 1000 * e.d + 10000 * f.d n from a, a b, a c, a e, a f union all select 100000 + 1 + a.d + 10 * b.d + 100 * c.d + 1000 * e.d + 10000 * f.d n from a, a b, a c, a e, a f",
            "select top 200000 row_number() over (order by (select null)) n from sys.all_columns a cross join sys.all_columns b",
            "with recursive a(d) as (select 0 from rdb$database union all select d + 1 from a where d < 9) select 1 + x.d + 10 * b.d + 100 * c.d + 1000 * e.d + 10000 * f.d + 100000 * g.d n from a x cross join a b cross join a c cross join a e cross join a f cross join a g where g.d < 2",
            "select level n from dual connect by level <= 200000",
        );
        let (mut count, mut sum) = (0u64, 0i64);
        db.each(sql, &[], |r| {
            count += 1;
            sum += r.get::<i64>("n")?;
            Ok::<_, DbError>(true)
        })
        .unwrap();
        assert_eq!((count, sum), (200_000, 200_000 * 200_001 / 2), "{bank:?}");
        // Parar no meio deixa a conexão boa.
        let mut seen = 0;
        db.each(sql, &[], |_| {
            seen += 1;
            Ok::<_, DbError>(seen < 10)
        })
        .unwrap();
        assert_eq!((seen, db.value::<i64>(&bank.select("7"), &[]).unwrap()), (10, 7), "{bank:?}");
        // O erro de quem lê sai como está, e a conexão também continua boa.
        let e = db.each(sql, &[], |_| Err::<bool, _>(DbError::new(DbErrorKind::Other, "meu"))).unwrap_err();
        assert_eq!((e.message.as_str(), db.value::<i64>(&bank.select("8"), &[]).unwrap()), ("meu", 8), "{bank:?}");
        // Ocupada lendo: diz o que fazer, e outra conexão serve.
        let mut inside = None;
        db.each(&bank.select("1 a"), &[], |_| {
            inside = Some((db.query(&bank.select("2"), &[]).unwrap_err().message, pool.connect()?.value::<i64>(&bank.select("3"), &[])?));
            Ok::<_, DbError>(true)
        })
        .unwrap();
        let (message, other) = inside.unwrap();
        assert!(message.contains("each") && other == 3, "{bank:?} {message}");
    });
}

// ---------------------------------------------------------------------------
// Os erros

#[test]
fn each_error_has_its_kind() {
    each_bank(|bank, pool| {
        let db = pool.connect().unwrap();
        for t in ["t_child", "t_parent"] {
            db.script(&bank.drop_table(t)).unwrap();
        }
        // O `int` do Oracle tem 38 algarismos.
        db.script(&format!("create table t_parent (id int primary key, email varchar(30) not null unique, age {} check (age >= 0))", if bank == Oracle { "number(9)" } else { "int" })).unwrap();
        db.script("create table t_child (id int primary key, parent int not null, foreign key (parent) references t_parent (id))").unwrap();
        db.execute("insert into t_parent values (1, 'ana@segredo.com', 20)", &[]).unwrap();
        db.execute("insert into t_child values (1, 1)", &[]).unwrap();
        let long = "x".repeat(31);
        for (sql, kind) in [
            ("insert into t_parent values (2, 'ana@segredo.com', 1)", DbErrorKind::Duplicate),
            ("insert into t_parent values (1, 'b', 1)", DbErrorKind::Duplicate),
            ("insert into t_child values (2, 99)", DbErrorKind::ForeignKey),
            ("delete from t_parent where id = 1", DbErrorKind::ForeignKey),
            ("insert into t_parent values (3, null, 1)", DbErrorKind::Constraint),
            ("insert into t_parent values (3, 'c', -1)", DbErrorKind::Constraint),
            ("insert into t_parent values (3, 'c', 99999999999)", DbErrorKind::Constraint),
            (&format!("insert into t_parent values (3, '{long}', 1)"), DbErrorKind::Constraint),
            ("insert into t_nada values (1)", DbErrorKind::Other),
            ("selec 1", DbErrorKind::Other),
        ] {
            for text in [sql.to_string(), format!("{sql} ")] {
                let e = db.execute(&text, &[]).unwrap_err();
                assert_eq!(e.kind, kind, "{bank:?} {sql}: {e}");
                assert!(!e.code.is_empty() && !e.to_string().contains("segredo"), "{bank:?}: {e}");
            }
            assert_eq!(db.query(sql, &[]).unwrap_err().kind, kind, "{bank:?}");
            // A conexão continua boa.
            assert_eq!(db.value::<i64>(&bank.select("1"), &[]).unwrap(), 1, "{bank:?}");
        }
        assert_eq!(db.value::<i64>("select count(*) from t_parent", &[]).unwrap(), 1, "{bank:?}");
        // Com o valor em parâmetro também.
        let e = db.execute("insert into t_parent values (:id, :e, 1)", &[("id", &2), ("e", &"ana@segredo.com")]).unwrap_err();
        assert!(e.kind == DbErrorKind::Duplicate && !e.to_string().contains("segredo"), "{bank:?}: {e}");
        assert_eq!(e.statement, "insert into t_parent values (:id, :e, ?)");
        assert!(db.execute("select :a", &[]).unwrap_err().message.contains(":a"));
        for t in ["t_child", "t_parent"] {
            db.script(&bank.drop_table(t)).unwrap();
        }
    });
}

#[test]
fn an_error_in_the_middle_of_the_rows() {
    each_bank(|bank, pool| {
        let db = pool.connect().unwrap();
        db.script(&bank.drop_table("t_mid")).unwrap();
        db.script("create table t_mid (s varchar(10))").unwrap();
        for s in ["1", "2", "x"] {
            db.execute("insert into t_mid values (:s)", &[("s", &s)]).unwrap();
        }
        let result = db.query(bank.pick("select s::int from t_mid", "select json_extract(s, concat('$', if(s = 'x', '[', ''))) from t_mid", "select cast(s as int) n from t_mid", "select cast(s as int) n from t_mid", "select cast(s as int) n from t_mid"), &[]);
        // O MariaDB só avisa.
        assert!(result.is_err() || bank == MariaDb, "{bank:?}: {result:?}");
        assert_eq!(db.value::<i64>("select count(*) from t_mid", &[]).unwrap(), 3, "{bank:?}");
        db.script(&bank.drop_table("t_mid")).unwrap();
    });
}

/// Uma trigger que recusa o valor negativo, com a mensagem de quem a escreveu.
fn refusing_trigger(bank: Bank, table: &str) -> String {
    match bank {
        Postgres => format!(
            "create or replace function {table}_check() returns trigger language plpgsql as $$ begin if new.v < 0 then raise exception 'valor negativo'; end if; return new; end $$; create trigger {table}_tr before insert on {table} for each row execute function {table}_check()"
        ),
        MySql | MariaDb => format!("create trigger {table}_tr before insert on {table} for each row begin if new.v < 0 then signal sqlstate '45000' set message_text = 'valor negativo'; end if; end"),
        SqlServer => format!("GO\ncreate trigger {table}_tr on {table} after insert as begin set nocount on; if exists (select 1 from inserted where v < 0) throw 50001, 'valor negativo', 1; end\nGO"),
        Firebird => format!("recreate exception e_{table} 'outra'; create trigger {table}_tr for {table} before insert as begin if (new.v < 0) then exception e_{table} 'valor negativo'; end"),
        Oracle => format!("create or replace trigger {table}_tr before insert on {table} for each row begin if :new.v < 0 then raise_application_error(-20001, 'valor negativo'); end if; end;"),
    }
}

#[test]
fn a_trigger_refuses_with_its_own_message() {
    each_bank(|bank, pool| {
        let db = pool.connect().unwrap();
        db.script(&bank.drop_table("t_refuse")).unwrap();
        db.script("create table t_refuse (v int)").unwrap();
        db.script(&refusing_trigger(bank, "t_refuse")).unwrap();
        db.execute("insert into t_refuse values (1)", &[]).unwrap();
        let e = db.execute("insert into t_refuse values (:v)", &[("v", &-1)]).unwrap_err();
        assert_eq!((e.kind, e.raised()), (DbErrorKind::Raised, Some("valor negativo")), "{bank:?}: {e}");

        // Dentro de uma transação, o que vier depois de um erro ignorado não grava pela metade.
        let result: Done = db.transaction(|db| {
            db.execute("insert into t_refuse values (2)", &[])?;
            let _ = db.execute("insert into t_refuse values (-1)", &[]);
            db.execute("insert into t_refuse values (3)", &[])?;
            Ok(())
        });
        let rows: Vec<(i64,)> = db.query_as("select v from t_refuse order by v", &[]).unwrap();
        match bank {
            // Estes desfazem só o comando, e a transação segue inteira.
            MySql | MariaDb | Firebird | Oracle => assert!(result.is_ok() && rows == [(1,), (2,), (3,)], "{bank:?}: {result:?} {rows:?}"),
            _ => assert!(result.unwrap_err().kind == DbErrorKind::Raised && rows == [(1,)], "{bank:?}: {rows:?}"),
        }
        db.script(&bank.drop_table("t_refuse")).unwrap();
    });
}

// ---------------------------------------------------------------------------
// Transações

fn count(db: &aylis_db::Db, table: &str) -> i64 {
    db.value(&format!("select count(*) from {table}"), &[]).unwrap()
}

#[test]
fn all_or_nothing() {
    each_bank(|bank, pool| {
        let db = pool.connect().unwrap();
        let other = pool.connect().unwrap();
        db.script(&bank.drop_table("t_tx")).unwrap();
        db.script("create table t_tx (id int primary key)").unwrap();
        let add = |db: &aylis_db::Db, id: i32| db.execute("insert into t_tx values (:id)", &[("id", &id)]).map(|_| ());

        let n: i32 = db.transaction(|db| { add(db, 1)?; add(db, 2)?; Ok::<_, DbError>(5) }).unwrap();
        assert_eq!((n, count(&other, "t_tx")), (5, 2), "{bank:?}");
        // O erro do app também desfaz, com o tipo dele.
        let e: Result<(), String> = db.transaction(|db| { add(db, 3)?; Err("não quero".into()) });
        assert_eq!((e.unwrap_err().as_str(), count(&other, "t_tx")), ("não quero", 2), "{bank:?}");
        // O pânico também, e a conexão volta limpa.
        let p = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| db.transaction(|db| -> Done { add(db, 4)?; panic!("de propósito") })));
        assert!(p.is_err());
        assert_eq!(count(&other, "t_tx"), 2, "{bank:?}");
        add(&db, 5).unwrap();
        assert_eq!(count(&other, "t_tx"), 3, "{bank:?}: fora da transação, vale na hora");
        // Um erro do banco no meio.
        assert!(db.transaction(|db| { add(db, 6)?; add(db, 1) }).is_err());
        assert_eq!(count(&other, "t_tx"), 3, "{bank:?}");

        // Uma dentro da outra: só a de dentro se perde.
        db.transaction(|db| {
            add(db, 10)?;
            let inner: Done = db.transaction(|db| { add(db, 11)?; db.transaction(|db| add(db, 12))?; Err(DbError::new(DbErrorKind::Other, "volta")) });
            assert!(inner.is_err());
            let inner: Done = db.transaction(|db| { add(db, 13)?; add(db, 10) });
            assert_eq!(inner.unwrap_err().kind, DbErrorKind::Duplicate, "{bank:?}");
            db.transaction(|db| add(db, 14))?;
            add(db, 15)
        })
        .unwrap();
        let ids: Vec<(i32,)> = db.query_as("select id from t_tx where id >= 10 order by id", &[]).unwrap();
        assert_eq!(ids, [(10,), (14,), (15,)], "{bank:?}");
        // A de fora desfaz também o que a de dentro confirmou.
        let _: Done = db.transaction(|db| { db.transaction(|db| add(db, 20))?; Err(DbError::new(DbErrorKind::Other, "volta")) });
        assert_eq!(count(&other, "t_tx"), 6, "{bank:?}");

        // O controle é do `transaction`.
        for sql in ["begin transaction", "commit", "rollback"] {
            assert!(db.execute(sql, &[]).unwrap_err().message.contains("transaction"), "{bank:?}");
        }
        let s = pool.stats();
        assert_eq!((s.commits, s.rollbacks), (2, 4), "{bank:?}");
        drop((db, other));
        let db = pool.connect().unwrap();
        db.script(&bank.drop_table("t_tx")).unwrap();
    });
}

#[test]
fn what_a_script_leaves_open_does_not_stay() {
    each_bank(|bank, _| {
        let pool = open(bank, |c| c.pool_size = 1);
        let db = pool.connect().unwrap();
        db.script(&bank.drop_table("t_left")).unwrap();
        db.script("create table t_left (id int)").unwrap();
        db.script(bank.pick("begin; insert into t_left values (1)", "start transaction; insert into t_left values (1)", "begin transaction; insert into t_left values (1)", "set transaction; insert into t_left values (1)", "set transaction read write; insert into t_left values (1)")).unwrap();
        drop(db);
        let db = pool.connect().unwrap();
        assert_eq!(count(&db, "t_left"), 0, "{bank:?}");
        assert_eq!(pool.stats().opened, 1, "{bank:?}: a mesma conexão");
        db.script("insert into t_left values (1); insert into t_left values (2); insert into t_left values (3)").unwrap();
        assert_eq!(count(&db, "t_left"), 3, "{bank:?}");
        assert!(db.script("insert into t_left values (4); insert into t_nada values (2)").is_err(), "{bank:?}: o erro do segundo comando aparece");
        db.script(&bank.drop_table("t_left")).unwrap();
    });
}

#[test]
fn a_deadlock_is_done_again() {
    each_bank(|bank, pool| {
        let db = pool.connect().unwrap();
        db.script(&bank.drop_table("t_dead")).unwrap();
        db.script("create table t_dead (id int primary key, v int)").unwrap();
        db.script("insert into t_dead values (1, 0); insert into t_dead values (2, 0)").unwrap();
        drop(db);
        let meet = Arc::new(Barrier::new(2));
        let tries = Arc::new(AtomicU32::new(0));
        std::thread::scope(|s| {
            for (a, b) in [(1, 2), (2, 1)] {
                let (pool, meet, tries) = (pool.clone(), meet.clone(), tries.clone());
                s.spawn(move || {
                    let mut first = true;
                    let db = pool.connect().unwrap();
                    db.transaction_retry(DbIsolation::Default, 5, |db| {
                        tries.fetch_add(1, SeqCst);
                        db.execute("update t_dead set v = v + 1 where id = :a", &[("a", &a)])?;
                        if std::mem::take(&mut first) {
                            meet.wait();
                        }
                        db.execute("update t_dead set v = v + 1 where id = :b", &[("b", &b)])?;
                        Ok::<_, DbError>(())
                    })
                    .unwrap();
                });
            }
        });
        let db = pool.connect().unwrap();
        assert_eq!(db.query_as::<(i64,)>("select v from t_dead", &[]).unwrap(), [(2,), (2,)], "{bank:?}");
        assert!(tries.load(SeqCst) >= 3, "{bank:?}: alguém refez");
        db.script(&bank.drop_table("t_dead")).unwrap();
    });
}

#[test]
fn counting_at_the_same_time_loses_nothing() {
    each_bank(|bank, pool| {
        let db = pool.connect().unwrap();
        db.script(&bank.drop_table("t_count")).unwrap();
        db.script("create table t_count (id int primary key, v int)").unwrap();
        db.execute("insert into t_count values (1, 0)", &[]).unwrap();
        drop(db);
        std::thread::scope(|s| {
            for _ in 0..6 {
                s.spawn(|| {
                    for _ in 0..5 {
                        let db = pool.connect().unwrap();
                        // Ler e depois gravar: só o `serializable` (e refazer) garante.
                        db.transaction_retry(DbIsolation::Serializable, 100, |db| {
                            let v: i64 = db.value("select v from t_count where id = 1", &[])?;
                            db.execute("update t_count set v = :v where id = 1", &[("v", &(v + 1))])
                        })
                        .unwrap();
                    }
                });
            }
        });
        let db = pool.connect().unwrap();
        assert_eq!(db.value::<i64>("select v from t_count", &[]).unwrap(), 30, "{bank:?}");
        if bank == SqlServer {
            // O isolamento pedido não fica na conexão.
            let level: i64 = db.value("select cast(transaction_isolation_level as int) from sys.dm_exec_sessions where session_id = @@spid", &[]).unwrap();
            assert_eq!(level, 2);
        }
        // Sem conflito, o erro do app não é refeito.
        let mut times = 0;
        let r: Result<(), String> = db.transaction_retry(DbIsolation::Default, 5, |_| { times += 1; Err("não".into()) });
        assert!(r.is_err() && times == 1, "{bank:?}");
        db.script(&bank.drop_table("t_count")).unwrap();
    });
}

// ---------------------------------------------------------------------------
// Quem está usando, nas triggers

#[test]
fn the_trigger_knows_who_is_calling() {
    each_bank(|bank, _| {
        let pool = open(bank, |c| {
            c.pool_size = 4;
            c.session_variables = aylis_core::texts(["app.user=@user", "app.company=@user.company", "app.origin=api"]);
        });
        let db = pool.connect().unwrap();
        for t in ["t_data", "t_audit"] {
            db.script(&bank.drop_table(t)).unwrap();
        }
        db.script("create table t_data (id int primary key, v int)").unwrap();
        db.script("create table t_audit (data_id int, who varchar(100), company varchar(100), origin varchar(100))").unwrap();
        db.script(match bank {
            Postgres => "create or replace function t_data_audit() returns trigger language plpgsql as $$ begin insert into t_audit values (new.id, current_setting('app.user', true), current_setting('app.company', true), current_setting('app.origin', true)); return new; end $$; create trigger t_data_tr after insert or update on t_data for each row execute function t_data_audit()",
            MySql | MariaDb => "create trigger t_data_tr after insert on t_data for each row insert into t_audit values (new.id, @`app.user`, @app.company, @app.origin)",
            Firebird => "create trigger t_data_tr for t_data after insert or update as begin insert into t_audit values (new.id, rdb$get_context('USER_SESSION', 'app.user'), rdb$get_context('USER_SESSION', 'app.company'), rdb$get_context('USER_SESSION', 'app.origin')); end",
            Oracle => "create or replace trigger t_data_tr after insert or update on t_data for each row begin insert into t_audit values (:new.id, aylis_session.get_value('app.user'), aylis_session.get_value('app.company'), aylis_session.get_value('app.origin')); end;",
            SqlServer => "GO\ncreate trigger t_data_tr on t_data after insert, update as insert into t_audit select id, cast(session_context(N'app.user') as varchar(100)), cast(session_context(N'app.company') as varchar(100)), cast(session_context(N'app.origin') as varchar(100)) from inserted\nGO",
        })
        .unwrap();
        drop(db);
        // 40 pessoas ao mesmo tempo em 4 conexões: ninguém grava no nome de outra.
        std::thread::scope(|s| {
            for i in 0..40 {
                let pool = &pool;
                s.spawn(move || {
                    let who = |name: &str| match name {
                        "user" if i % 10 != 0 => Some(format!("pessoa'{i}")),
                        "user.company" => Some(format!("empresa {}", i % 3)),
                        _ => None,
                    };
                    for j in 0..5 {
                        let db = pool.connect_as("POST /dados", who).unwrap();
                        let id = i * 100 + j;
                        assert_eq!(db.execute("insert into t_data values (:id, 1)", &[("id", &id)]).unwrap(), 1, "{bank:?}: a conta é a do comando, e não a da trigger");
                        if j == 4 {
                            // Desfazer não mexe no usuário da conexão.
                            let _: Done = db.transaction(|db| { db.execute("insert into t_data values (:id, 1)", &[("id", &(id + 50))])?; Err(DbError::default()) });
                            db.execute("insert into t_data values (:id, 1)", &[("id", &(id + 60))]).unwrap();
                        }
                    }
                });
            }
        });
        let db = pool.connect().unwrap();
        let rows: Vec<(i64, Option<String>, String, String)> = db.query_as("select data_id, who, company, origin from t_audit order by data_id", &[]).unwrap();
        assert_eq!(rows.len(), 240, "{bank:?}");
        for (id, who, company, origin) in rows {
            let i = id / 100;
            let expected = if i % 10 == 0 { String::new() } else { format!("pessoa'{i}") };
            // Para o Oracle, o texto vazio é nulo.
            assert_eq!((who.unwrap_or_default(), company, origin.as_str()), (expected, format!("empresa {}", i % 3), "api"), "{bank:?}");
        }
        drop(db);

        // O que o app trocar por conta própria não fica para o próximo.
        let one = open(bank, |c| {
            c.pool_size = 1;
            c.session_variables = aylis_core::texts(["app.user=@user"]);
        });
        let ana = |n: &str| (n == "user").then(|| "ana".to_string());
        let db = one.connect_as("", ana).unwrap();
        db.execute(bank.pick("select set_config('app.user', 'outro', false)", "set @app.user = 'outro'", "exec sp_set_session_context N'app.user', N'outro'", "select rdb$set_context('USER_SESSION', 'app.user', 'outro') from rdb$database", "begin aylis_session.set_value('app.user', 'outro'); end;"), &[]).unwrap();
        drop(db);
        let read = bank.pick("select current_setting('app.user', true)", "select cast(@app.user as char)", "select cast(session_context(N'app.user') as varchar(100))", "select rdb$get_context('USER_SESSION', 'app.user') from rdb$database", "select aylis_session.get_value('app.user') from dual");
        assert_eq!(one.connect_as("", ana).unwrap().value::<String>(read, &[]).unwrap(), "ana", "{bank:?}");
        assert_eq!(one.connect().unwrap().value::<Option<String>>(read, &[]).unwrap().unwrap_or_default(), "", "{bank:?}: sem ninguém");
        let db = one.connect().unwrap();
        for t in ["t_data", "t_audit"] {
            db.script(&bank.drop_table(t)).unwrap();
        }
    });
}

// ---------------------------------------------------------------------------
// O pool

#[test]
fn the_pool_never_passes_its_size() {
    each_bank(|bank, _| {
        let pool = open(bank, |c| {
            c.pool_size = 3;
            c.pool_wait = 60_000;
        });
        let (now, most) = (AtomicU32::new(0), AtomicU32::new(0));
        std::thread::scope(|s| {
            for _ in 0..30 {
                s.spawn(|| {
                    for _ in 0..20 {
                        let db = pool.connect().unwrap();
                        most.fetch_max(now.fetch_add(1, SeqCst) + 1, SeqCst);
                        assert_eq!(db.value::<i64>(&bank.select("1"), &[]).unwrap(), 1);
                        now.fetch_sub(1, SeqCst);
                    }
                });
            }
        });
        let s = pool.stats();
        assert_eq!((most.load(SeqCst), s.open, s.idle, s.opened, s.waiting, s.timeouts), (3, 3, 3, 3, 0, 0), "{bank:?}");
        assert!(s.waited > 0 && s.wait_ms > 0.0, "{bank:?}");
        assert_eq!(pool.statements()[0].count, 600, "{bank:?}");
    });
}

#[test]
fn a_full_pool_says_so() {
    each_bank(|bank, _| {
        let pool = open(bank, |c| {
            c.pool_size = 1;
            c.pool_wait = 200;
        });
        let held = pool.connect().unwrap();
        let began = Instant::now();
        let e = pool.connect().map(drop).unwrap_err();
        let waited = began.elapsed();
        assert!(e.kind == DbErrorKind::Busy && e.message.contains("pool_size"), "{bank:?}: {e}");
        assert!(waited >= Duration::from_millis(200) && waited < Duration::from_secs(2), "{bank:?}: {waited:?}");
        // Quem espera recebe assim que ela volta, na ordem de chegada.
        let pool2 = open(bank, |c| c.pool_size = 1);
        let first = pool2.connect().unwrap();
        let (tell, order) = mpsc::channel();
        std::thread::scope(|s| {
            for i in 0..5 {
                let (waiter, tell) = (pool2.clone(), tell.clone());
                s.spawn(move || {
                    let db = waiter.connect().unwrap();
                    tell.send(i).unwrap();
                    std::thread::sleep(Duration::from_millis(5));
                    drop(db);
                });
                let until = Instant::now() + Duration::from_secs(5);
                while pool2.stats().waiting <= i && Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            drop(first);
        });
        drop(tell);
        assert_eq!(order.iter().collect::<Vec<_>>(), [0, 1, 2, 3, 4], "{bank:?}");
        drop(held);
        assert!(pool.connect().is_ok());
        assert_eq!(pool.stats().timeouts, 1);
    });
}

#[test]
fn the_idle_and_the_old_close() {
    each_bank(|bank, _| {
        let pool = open(bank, |c| {
            c.pool_min = 1;
            c.idle_timeout = 400;
            c.max_lifetime = 0;
        });
        let until = Instant::now() + Duration::from_secs(10);
        while pool.stats().idle == 0 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(pool.stats().idle, 1, "{bank:?}: a do mínimo abre sozinha");
        let all: Vec<_> = (0..4).map(|_| pool.connect().unwrap()).collect();
        assert_eq!(pool.stats().open, 4);
        drop(all);
        std::thread::sleep(Duration::from_millis(1200));
        assert_eq!((pool.stats().open, pool.stats().idle), (1, 1), "{bank:?}");

        let pool = open(bank, |c| {
            c.max_lifetime = 300;
            c.idle_timeout = 0;
        });
        let db = pool.connect().unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(db.value::<i64>(&bank.select("1"), &[]).unwrap(), 1, "{bank:?}: em uso, não fecha");
        drop(db);
        assert_eq!(pool.stats().open, 0, "{bank:?}");
        drop(pool.connect().unwrap());
        pool.close_idle();
        assert_eq!((pool.stats().open, pool.stats().opened), (0, 2), "{bank:?}");
    });
}

/// O número da conexão no banco e como derrubá-la.
fn kill(bank: Bank, db: &aylis_db::Db, victim: i64) {
    let sql = match bank {
        Postgres => format!("select pg_terminate_backend({victim})"),
        MySql | MariaDb | SqlServer => format!("kill {victim}"),
        Firebird => format!("delete from mon$attachments where mon$attachment_id = {victim}"),
        // O número da conexão são dois, juntos no `KILL_ID`.
        Oracle => format!("alter system kill session '{},{}' immediate", victim / 1_000_000, victim % 1_000_000),
    };
    let done = db.script(&sql);
    // O Oracle pode responder que ela vai cair daqui a pouco (ORA-00031).
    assert!(done.is_ok() || bank == Oracle, "{bank:?}: {done:?}");
}

#[test]
fn a_connection_that_fell_is_replaced() {
    each_bank(|bank, pool| {
        let id = bank.pick("select pg_backend_pid()", "select connection_id()", "select cast(@@spid as int)", "select current_connection from rdb$database", "select sid * 1000000 + serial# from v$session where sid = sys_context('userenv', 'sid')");
        let killer = pool.connect().unwrap();
        // Caiu em uso: o erro diz que foi a conexão, e a próxima é nova.
        let db = pool.connect().unwrap();
        kill(bank, &killer, db.value(id, &[]).unwrap());
        std::thread::sleep(Duration::from_millis(300));
        let e = db.query(&bank.select("1"), &[]).unwrap_err();
        assert_eq!(e.kind, DbErrorKind::Connection, "{bank:?}: {e}");
        drop(db);
        assert_eq!(pool.connect().unwrap().value::<i64>(&bank.select("2"), &[]).unwrap(), 2, "{bank:?}");
        // Caiu no meio da transação: ela não segue numa conexão nova.
        let db = pool.connect().unwrap();
        let mut after = None;
        let r: Done = db.transaction(|db| {
            kill(bank, &killer, db.value(id, &[])?);
            std::thread::sleep(Duration::from_millis(300));
            let _ = db.query(&bank.select("1"), &[]);
            after = Some(db.query(&bank.select("1"), &[]).is_err());
            Ok(())
        });
        assert!(r.unwrap_err().kind == DbErrorKind::Connection && after == Some(true), "{bank:?}");
        drop(db);
        // Caiu parada, e há pouco: o primeiro uso falha ou a troca é percebida, mas não fica presa.
        let db = pool.connect().unwrap();
        let victim = db.value(id, &[]).unwrap();
        drop(db);
        kill(bank, &killer, victim);
        std::thread::sleep(Duration::from_millis(300));
        let worked = (0..2).filter(|_| pool.connect().and_then(|db| db.value::<i64>(&bank.select("1"), &[])).is_ok()).count();
        assert!(worked >= 1, "{bank:?}");
        // Parada há mais tempo, é conferida antes: nem o primeiro uso falha.
        let db = pool.connect().unwrap();
        let victim = db.value(id, &[]).unwrap();
        drop(db);
        kill(bank, &killer, victim);
        std::thread::sleep(Duration::from_millis(5300));
        assert_eq!(pool.connect().unwrap().value::<i64>(&bank.select("3"), &[]).unwrap(), 3, "{bank:?}");
    });
}

#[test]
fn wrong_place_or_password() {
    each_bank(|bank, _| {
        let url = std::env::var(bank.env()).unwrap();
        let (head, host) = url.rsplit_once('@').unwrap();
        let (who, _) = head.rsplit_once(':').unwrap();
        // SAFETY: cada nome é lido só por este teste, numa volta por vez.
        let with = |text: String| {
            unsafe { std::env::set_var("AYLIS_TEST_WRONG", text) };
            open(bank, |c| {
                c.url_env = "AYLIS_TEST_WRONG".into();
                c.connect_timeout = 3000;
            })
        };
        let place = host.split('/').next().unwrap();
        for wrong in [format!("{who}:errada123@{host}"), format!("{head}@{place}/nao_existe"), format!("{head}@127.0.0.1:1/aylis"), format!("{head}@nao.existe.invalid/aylis")] {
            let pool = with(wrong);
            for _ in 0..2 {
                let e = pool.connect().map(drop).unwrap_err();
                assert!(e.kind == DbErrorKind::Connection && !e.to_string().contains("errada123"), "{bank:?}: {e}");
            }
            let s = pool.stats();
            assert_eq!((s.open, s.failed), (0, 2), "{bank:?}: o lugar dela fica livre");
        }
        assert!(!format!("{:?}", open(bank, |_| {})).contains("Aylis_test"), "a senha não aparece");
    });
}

#[test]
fn a_slow_command_is_stopped() {
    each_bank(|bank, _| {
        let pool = open(bank, |c| {
            c.statement_timeout = 1000;
            c.pool_size = 2;
        });
        let db = pool.connect().unwrap();
        db.script(&bank.drop_table("t_slow")).unwrap();
        db.script("create table t_slow (id int primary key, v int)").unwrap();
        db.execute("insert into t_slow values (1, 0)", &[]).unwrap();
        let began = Instant::now();
        let r = db.query(&bank.sleep(20), &[]);
        // O `sleep` do MySQL, interrompido, devolve 1 em vez de um erro.
        assert!(r.as_ref().is_err_and(|e| e.kind == DbErrorKind::Timeout) || (bank == MySql && r.is_ok()), "{bank:?}: {r:?}");
        assert!(began.elapsed() < Duration::from_secs(8), "{bank:?}: {:?}", began.elapsed());
        drop(db);
        // Um comando que grava, parado, não termina depois.
        let db = pool.connect().unwrap();
        let heavy = format!("update t_slow set v = 1 where id = 1 and (select count(*) from {HEAVY}) > 0");
        let sql = bank.pick("update t_slow set v = 1 where id = 1 and pg_sleep(4) is not null", "update t_slow set v = sleep(4) + 1 where id = 1", "waitfor delay '00:00:04'; update t_slow set v = 1 where id = 1", &heavy, "begin dbms_session.sleep(4); update t_slow set v = 1 where id = 1; end;");
        let r = db.transaction(|db| db.execute(sql, &[]));
        assert!(r.as_ref().is_err_and(|e| e.kind == DbErrorKind::Timeout), "{bank:?}: {r:?}");
        drop(db);
        std::thread::sleep(Duration::from_secs(4));
        let db = pool.connect().unwrap();
        assert_eq!(db.value::<i64>("select v from t_slow", &[]).unwrap(), 0, "{bank:?}");
        db.script(&bank.drop_table("t_slow")).unwrap();
    });
}

#[test]
fn many_threads_writing() {
    each_bank(|bank, pool| {
        let db = pool.connect().unwrap();
        db.script(&bank.drop_table("t_many")).unwrap();
        db.script("create table t_many (id int primary key, t varchar(40))").unwrap();
        drop(db);
        std::thread::scope(|s| {
            for t in 0..24 {
                let pool = &pool;
                s.spawn(move || {
                    for i in 0..40 {
                        let db = pool.connect().unwrap();
                        db.transaction(|db| db.execute("insert into t_many values (:id, :t)", &[("id", &(t * 1000 + i)), ("t", &format!("{t}-{i}"))])).unwrap();
                        let back: String = db.value("select t from t_many where id = :id", &[("id", &(t * 1000 + i))]).unwrap();
                        assert_eq!(back, format!("{t}-{i}"), "{bank:?}");
                    }
                });
            }
        });
        let db = pool.connect().unwrap();
        assert_eq!(count(&db, "t_many"), 960, "{bank:?}");
        db.script(&bank.drop_table("t_many")).unwrap();
    });
}

// ---------------------------------------------------------------------------
// O resto

#[test]
fn a_table_that_changed_after_the_first_use() {
    each_bank(|bank, pool| {
        let (db, other) = (pool.connect().unwrap(), pool.connect().unwrap());
        db.script(&bank.drop_table("t_alter")).unwrap();
        db.script("create table t_alter (id int)").unwrap();
        db.execute("insert into t_alter values (1)", &[]).unwrap();
        assert_eq!(db.query("select * from t_alter", &[]).unwrap()[0].columns().len(), 1);
        other.script("alter table t_alter add novo varchar(10)").unwrap();
        assert_eq!(db.query("select * from t_alter", &[]).unwrap()[0].columns().len(), 2, "{bank:?}");
        db.script(&bank.drop_table("t_alter")).unwrap();
    });
}

#[test]
fn the_new_key_of_an_insert() {
    each_bank(|bank, pool| {
        let db = pool.connect().unwrap();
        db.script(&bank.drop_table("t_key")).unwrap();
        db.script(bank.pick("create table t_key (id serial primary key, n varchar(10))", "create table t_key (id int auto_increment primary key, n varchar(10))", "create table t_key (id int identity primary key, n varchar(10))", "create table t_key (id int generated by default as identity primary key, n varchar(10))", "create table t_key (id int generated by default as identity primary key, n varchar(10))")).unwrap();
        for expected in 1..=3 {
            let id: i64 = match bank {
                Postgres | MariaDb | Firebird | Oracle => db.value("insert into t_key (n) values (:n) returning id", &[("n", &"a")]).unwrap(),
                SqlServer => db.value("insert into t_key (n) output inserted.id values (:n)", &[("n", &"a")]).unwrap(),
                MySql => {
                    db.execute("insert into t_key (n) values (:n)", &[("n", &"a")]).unwrap();
                    db.value("select last_insert_id()", &[]).unwrap()
                }
            };
            assert_eq!(id, expected, "{bank:?}");
        }
        assert_eq!(count(&db, "t_key"), 3, "{bank:?}");
        db.script(&bank.drop_table("t_key")).unwrap();
    });
}

#[test]
fn procedures_and_temporary_tables() {
    each_bank(|bank, pool| {
        let db = pool.connect().unwrap();
        match bank {
            Postgres => {
                db.script("create or replace function f_double(n int) returns int language sql as 'select n * 2'").unwrap();
                assert_eq!(db.value::<i64>("select f_double(:n)", &[("n", &21)]).unwrap(), 42);
                db.script("drop function f_double").unwrap();
            }
            MySql | MariaDb => {
                db.script("drop procedure if exists p_double; create procedure p_double(n int) begin select n * 2 as d; select 'outro'; end").unwrap();
                assert_eq!(db.value::<i64>("call p_double(:n)", &[("n", &21)]).unwrap(), 42, "{bank:?}");
                db.script("drop procedure p_double").unwrap();
            }
            SqlServer => {
                db.script("GO\ncreate or alter procedure p_double @n int as begin set nocount on; select @n * 2 as d; select 'outro' end\nGO").unwrap();
                assert_eq!(db.value::<i64>("exec p_double :n", &[("n", &21)]).unwrap(), 42);
                db.script("drop procedure p_double").unwrap();
            }
            Firebird => {
                db.script("create or alter procedure p_double (n int) returns (d int) as begin d = n * 2; suspend; d = 0; suspend; end").unwrap();
                assert_eq!(db.value::<i64>("select d from p_double(:n)", &[("n", &21)]).unwrap(), 42);
                assert_eq!(db.value::<i64>("execute procedure p_double(:n)", &[("n", &21)]).unwrap(), 42);
                db.script("drop procedure p_double").unwrap();
            }
            Oracle => {
                db.script("create or replace procedure p_double(n int) as c sys_refcursor; begin open c for select n * 2 as d from dual; dbms_sql.return_result(c); end;\n/\n").unwrap();
                assert_eq!(db.value::<i64>("begin p_double(:n); end;", &[("n", &21)]).unwrap(), 42);
                let e = db.script("create or replace procedure p_double as begin nada; end;").unwrap_err();
                assert!(e.message.contains("P_DOUBLE") && e.message.contains("NADA"), "{e}");
                db.script("drop procedure p_double").unwrap();
            }
        }
        assert_eq!(db.value::<i64>(&bank.select("5"), &[]).unwrap(), 5, "{bank:?}");
        let name = bank.pick("tmp_x", "tmp_x", "#tmp_x", "tmp_x", "tmp_x");
        if matches!(bank, Firebird | Oracle) {
            db.script(&bank.drop_table(name)).unwrap();
        }
        db.execute(&bank.pick("create temporary table X (id int)", "create temporary table X (id int)", "create table X (id int)", "create global temporary table X (id int) on commit preserve rows", "create global temporary table X (id int) on commit preserve rows").replace('X', name), &[]).unwrap();
        let two = if bank == Firebird { "select 1 from rdb$database union all select 2 from rdb$database" } else { "values (1), (2)" };
        assert_eq!(db.execute(&format!("insert into {name} {two}"), &[]).unwrap(), 2, "{bank:?}");
        assert_eq!(db.execute(&format!("insert into {name} values (:a)"), &[("a", &3)]).unwrap(), 1, "{bank:?}");
        assert_eq!(db.query(&format!("select * from {name}"), &[]).unwrap().len(), 3, "{bank:?}");
        // O Oracle não apaga uma temporária com linhas da própria conexão.
        db.script(&format!("{}drop table {name}", if bank == Oracle { "truncate table tmp_x; " } else { "" })).unwrap();
    });
}

#[test]
fn everything_that_ran_is_measured() {
    each_bank(|bank, _| {
        let (mut ui, id) = component(bank, |c| c.log_statements = aylis_db::DbLog::All);
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let s = seen.clone();
        ui.on(id, "on_statement", move |_, _, args| s.lock().unwrap().push(<aylis_db::DbStatementLog as aylis_core::EventValue>::from_args(args).unwrap()));
        let pool = aylis_db::pool(&mut ui, id).unwrap();
        let db = pool.connect_as("GET /itens", |_| None).unwrap();
        for i in 0..3 {
            db.query(&format!("{} where 1 = :i", bank.select("1 as a  -- comentário\n")), &[("i", &i)]).unwrap();
        }
        let _ = db.execute("selec 'segredo'", &[]);
        let all = pool.statements();
        let of = |sql: &str| all.iter().find(|s| s.sql == sql).unwrap_or_else(|| panic!("{bank:?}: {all:?}")).clone();
        let good = of(&format!("{} where ? = :i", bank.select("? as a")));
        assert_eq!((good.count, good.rows, good.errors, good.source.as_str(), good.database.as_str()), (3, 1, 0, "GET /itens", "db"), "{bank:?}");
        assert!(good.total_ms > 0.0 && good.max_ms <= good.total_ms);
        assert_eq!((of("selec ?").errors, pool.statements_since_last().len(), pool.statements_since_last().len()), (1, 2, 0), "{bank:?}");
        ui.process_posted();
        let seen = seen.lock().unwrap();
        assert_eq!((seen.len(), seen[0].rows, seen[3].error.is_empty()), (4, 0, false), "{bank:?}");
    });
}

#[test]
fn migrations_run_once() {
    each_bank(|bank, pool| {
        let clean = |pool: &aylis_db::DbPool| {
            let db = pool.connect().unwrap();
            for t in ["aylis_migrations", "aylis_migrations_lock", "t_mig", "t_mig2"] {
                db.script(&bank.drop_table(t)).unwrap();
            }
        };
        clean(&pool);
        let of = |list: &[(&str, &str)]| DbMigration::from_files(list.iter().map(|(n, s)| (n.to_string(), s.to_string())), pool.dialect()).unwrap();
        let all = [("0001_a.sql", "create table t_mig (id int primary key);\ninsert into t_mig values (1);"), ("0002_b.sql", "alter table t_mig add nome varchar(10)"), ("0003_c.sqlserver.sql", "update t_mig set nome = 'ms'\nGO\ncreate table t_mig2 (id int)\nGO\n"), ("0003_c.sql", "update t_mig set nome = 'x'; create table t_mig2 (id int)")];
        // Seis cópias ligando juntas.
        let ran = AtomicU32::new(0);
        let meet = Barrier::new(6);
        std::thread::scope(|s| {
            for _ in 0..6 {
                s.spawn(|| {
                    let pool = open(bank, |_| {});
                    meet.wait();
                    ran.fetch_add(pool.migrate(&of(&all)).unwrap().len() as u32, SeqCst);
                });
            }
        });
        assert_eq!(ran.load(SeqCst), 3, "{bank:?}");
        assert_eq!(pool.connect().unwrap().value::<String>("select nome from t_mig", &[]).unwrap(), if bank == SqlServer { "ms" } else { "x" });
        let bad = [all[0], all[1], all[2], all[3], ("0004_d.sql", "update t_mig set nome = 'novo'; insert into t_mig values (1, 'r')")];
        assert!(pool.migrate(&of(&bad)).unwrap_err().message.contains("0004_d"), "{bank:?}");
        let name: String = pool.connect().unwrap().value("select nome from t_mig", &[]).unwrap();
        if matches!(bank, MySql | MariaDb | Firebird | Oracle) {
            assert!(pool.migrate(&of(&bad)).unwrap_err().message.contains("parou no meio"), "{bank:?}");
        } else {
            assert!(name != "novo" && pool.migrate(&of(&all)).unwrap().is_empty(), "{bank:?}: {name}");
        }
        clean(&pool);
    });
}

#[test]
fn the_encryption() {
    for bank in banks() {
        // O TLS do Oracle fica noutra porta: o banco do teste só tem a comum.
        let of = |tls| open(bank, |c| c.tls = tls).connect();
        assert!(of(DbTls::Off).is_ok(), "{bank:?}");
        let secure = match bank {
            Postgres => "select ssl from pg_stat_ssl where pid = pg_backend_pid()",
            MySql | MariaDb => "select variable_value <> '' from information_schema.session_status where variable_name = 'Ssl_cipher'",
            SqlServer => "select cast(case encrypt_option when 'TRUE' then 1 else 0 end as bit) from sys.dm_exec_connections where session_id = @@spid",
            Firebird => "select rdb$get_context('SYSTEM', 'WIRE_ENCRYPTED') = 'TRUE' from rdb$database",
            Oracle => "select sys_context('userenv', 'network_protocol') = 'tcps'",
        };
        let secure = if bank == MySql { "select variable_value <> '' from performance_schema.session_status where variable_name = 'Ssl_cipher'" } else { secure };
        match of(DbTls::Require) {
            Ok(db) => assert!(db.value::<bool>(secure, &[]).unwrap(), "{bank:?}"),
            // O PostgreSQL do teste pode estar sem certificado: pedir criptografia não pode cair para sem.
            Err(e) => assert!(matches!(bank, Postgres | Oracle) && e.kind == DbErrorKind::Connection, "{bank:?}: {e}"),
        }
        if bank == Firebird {
            // Sem certificados: a chave nasce da senha, e um `ca_file` não teria o que conferir.
            assert!(of(DbTls::Verify).unwrap().value::<bool>(secure, &[]).unwrap());
            let e = open(bank, |c| c.ca_file = "ca.pem".into()).connect().map(drop).unwrap_err();
            assert!(e.kind == DbErrorKind::Connection && e.message.contains("ca_file"), "{e}");
            continue;
        }
        let e = of(DbTls::Verify).map(drop).unwrap_err();
        assert_eq!(e.kind, DbErrorKind::Connection, "{bank:?}: o certificado de teste não é de ninguém conhecido");
        // Com o de quem assinou (`AYLIS_TEST_CA`, um PEM que vale para 127.0.0.1), confere.
        if let Some(ca) = std::env::var("AYLIS_TEST_CA").ok().filter(|_| bank != Oracle) {
            let with = |file: String| {
                open(bank, |c| {
                    c.tls = DbTls::Verify;
                    c.ca_file = file;
                })
                .connect()
            };
            assert!(with(ca.clone()).unwrap_or_else(|e| panic!("{bank:?}: {e}")).value::<bool>(secure, &[]).unwrap(), "{bank:?}");
            assert_eq!(with(format!("{ca}.nada")).map(drop).unwrap_err().kind, DbErrorKind::Connection, "{bank:?}");
        }
    }
}

/// O que um app manda sem pensar no banco: a data de um JSON, em texto, e o `returning` de várias colunas.
#[test]
fn firebird_and_oracle_take_what_the_others_take() {
    for bank in banks().into_iter().filter(|b| matches!(b, Firebird | Oracle)) {
        let db = open(bank, |_| {}).connect().unwrap();
        db.script(&bank.drop_table("t_same")).unwrap();
        db.script(bank.pick("", "", "", "create table t_same (id int generated by default as identity primary key, nome varchar(4000), ativo boolean, quando timestamp, dia date, hora time, n numeric(9,2) default 3, foto blob)", "create table t_same (id int generated by default as identity primary key, nome varchar2(4000), ativo number(1), quando timestamp, dia date, hora interval day to second, n number(9,2) default 3, foto blob not null)")).unwrap();
        let long = "ç".repeat(2000);
        let row = db
            .first("insert into t_same (nome, ativo, quando, dia, hora, foto) values (:nome, :ativo, :quando, :dia, :hora, :foto) returning id, nome, quando, n, foto", &[("nome", &long), ("ativo", &true), ("quando", &"2026-12-16T10:20:30.5"), ("dia", &"2026-12-16"), ("hora", &DbValue::Time("10:20:30.123456".into())), ("foto", &vec![1u8; 5000])])
            .unwrap()
            .unwrap();
        assert_eq!((row.columns().join(","), row.get::<i64>("id").unwrap(), row.get::<String>("nome").unwrap() == long), ("id,nome,quando,n,foto".into(), 1, true), "{bank:?}");
        assert_eq!((row.value("id"), row.value("quando"), row.value("n")), (Some(&DbValue::Int(1)), Some(&DbValue::DateTime("2026-12-16T10:20:30.5".into())), Some(&DbValue::Decimal("3.00".into()))), "{bank:?}");
        assert_eq!(row.get::<Vec<u8>>("foto").unwrap(), vec![1u8; 5000]);
        let hour: DbValue = db.value("select hora from t_same", &[]).unwrap();
        assert_eq!(hour, DbValue::Time(bank.pick("", "", "", "10:20:30.1234", "10:20:30.123456").into()), "{bank:?}");
        for (field, value) in [("quando", "2026-12-16T10:20:30.500"), ("quando", "2026-12-16 10:20:30.5"), ("dia", "2026-12-16")] {
            // O Oracle só lê o formato com o T, que é o do JSON.
            if bank == Oracle && value.contains(' ') {
                continue;
            }
            assert_eq!(db.value::<i64>(&format!("select count(*) from t_same where {field} = :v"), &[("v", &value)]).unwrap(), 1, "{bank:?} {field} {value}");
        }
        assert_eq!(db.query("update t_same set n = :n where ativo = :a returning n", &[("n", &DbValue::Decimal("7.5".into())), ("a", &true)]).unwrap()[0].value("n"), Some(&DbValue::Decimal("7.50".into())), "{bank:?}");
        assert!(db.query("delete from t_same where id = 99 returning id", &[]).unwrap().is_empty(), "{bank:?}");
        // Muitos comandos diferentes numa conexão só: os cursores fecham.
        for i in 0..700 {
            db.execute(&format!("update t_same set n = {i} where id = :id"), &[("id", &1)]).unwrap();
        }
        let e = db.execute("insert into t_same (nome, foto) values (:nome, :foto)", &[("nome", &"x".repeat(4001)), ("foto", &vec![1u8])]).unwrap_err();
        assert_eq!(e.kind, DbErrorKind::Constraint, "{bank:?}: {e}");
        db.script(&bank.drop_table("t_same")).unwrap();
    }
}

/// Um servidor que aceita a ligação e nunca responde não prende quem conecta.
#[test]
fn a_server_that_never_answers() {
    let mute = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    for bank in banks().into_iter().filter(|b| matches!(b, Firebird | Oracle)) {
        let scheme = bank.pick("", "", "", "firebird", "oracle");
        // SAFETY: o nome é lido só por este teste.
        unsafe { std::env::set_var("AYLIS_TEST_MUTE", format!("{scheme}://a:b@127.0.0.1:{}/x", mute.local_addr().unwrap().port())) };
        let began = Instant::now();
        let pool = open(bank, |c| {
            c.url_env = "AYLIS_TEST_MUTE".into();
            c.connect_timeout = 1500;
        });
        let e = pool.connect().map(drop).unwrap_err();
        assert!(e.kind == DbErrorKind::Connection && began.elapsed() < Duration::from_secs(8), "{bank:?}: {e} {:?}", began.elapsed());
    }
}
