//! O SQLite e as migrações, num arquivo temporário: sem servidor nenhum para subir.

#![cfg(feature = "sqlite")]

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

use aylis_core::{Date, DateTime, PropValue, Time, Ui};
use aylis_db::{Database, DbError, DbErrorKind, DbIsolation, DbMigration, DbPool, DbValue};
use serde_json::json;

type Done = Result<(), DbError>;

/// Um arquivo novo, apagado no fim.
struct File(PathBuf);

impl File {
    fn new(name: &str) -> Self {
        let file = Self(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("sqlite-{name}-{}.db", std::process::id())));
        file.clear();
        file
    }

    fn clear(&self) {
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{end}", self.0.display()));
        }
    }

    fn open(&self, set: impl FnOnce(&mut Database)) -> DbPool {
        let (mut ui, id) = self.component(set);
        aylis_db::pool(&mut ui, id).unwrap()
    }

    fn component(&self, set: impl FnOnce(&mut Database)) -> (Ui, aylis_core::ComponentId) {
        let mut ui = Ui::new();
        aylis_controls_system::register(&mut ui);
        aylis_db::register(&mut ui);
        let module = ui.create("DataModule", None).unwrap();
        let driver = ui.create("SqliteDriver", Some(module)).unwrap();
        let id = ui.create("Database", Some(module)).unwrap();
        ui.set_name(id, "db").unwrap();
        ui.set_prop(id, "provider", PropValue::Component(Some(driver))).unwrap();
        let c = ui.get_mut::<Database>(id).unwrap();
        c.database = self.0.display().to_string();
        c.log_statements = aylis_db::DbLog::Off;
        set(c);
        (ui, id)
    }
}

impl Drop for File {
    fn drop(&mut self) {
        // O pool fecha as conexões noutra thread.
        std::thread::sleep(Duration::from_millis(50));
        self.clear();
    }
}

#[test]
fn every_value_goes_and_comes_back() {
    let file = File::new("values");
    let db = file.open(|_| {}).connect().unwrap();
    db.script("create table t (id integer primary key, b boolean, i bigint, d decimal(10,2), f double, s varchar(50), x blob, dt date, tm time, ts datetime, j json)").unwrap();
    let insert = "insert into t values (:id, :b, :i, :d, :f, :s, :x, :dt, :tm, :ts, :j)";
    let (day, time) = (Date::new(2026, 12, 16).unwrap(), Time::with_millis(23, 59, 59, 120).unwrap());
    let (ts, j) = (DateTime::new(day, time), json!({"a": [1, null, "ç"]}));
    let text = "'); drop table t; -- çãé😀";
    db.execute(insert, &[("id", &1), ("b", &true), ("i", &i64::MIN), ("d", &DbValue::Decimal("10.5".into())), ("f", &0.1), ("s", &text), ("x", &vec![0u8, 255]), ("dt", &day), ("tm", &time), ("ts", &ts), ("j", &j)]).unwrap();
    let r = db.first("select * from t", &[]).unwrap().unwrap();
    assert_eq!(
        r.values(),
        [
            DbValue::Int(1),
            DbValue::Bool(true),
            DbValue::Int(i64::MIN),
            DbValue::Decimal("10.50".into()),
            DbValue::Float(0.1),
            DbValue::Text(text.into()),
            DbValue::Bytes(vec![0, 255]),
            DbValue::Date(day),
            DbValue::Time("23:59:59.12".into()),
            DbValue::DateTime("2026-12-16T23:59:59.12".into()),
            DbValue::Json(j.to_string()),
        ]
    );
    assert_eq!((r.get::<DateTime>("ts").unwrap(), r.get::<Time>("tm").unwrap()), (ts, time));
    // A busca pelo valor e pelas funções do banco.
    let found: i64 = db.value("select id from t where d = :d and dt = :dt and ts = :ts and ts > datetime('2026-12-16 10:00:00') and id in (:ids)", &[("d", &10.5), ("dt", &day), ("ts", &ts), ("ids", &vec![1i64, 7])]).unwrap();
    assert_eq!(found, 1);
    let none: Option<i64> = None;
    assert_eq!(db.execute("update t set s = :s, x = null", &[("s", &none)]).unwrap(), 1);
    assert_eq!(db.value::<Option<String>>("select s from t", &[]).unwrap(), None);
    assert_eq!(db.value::<i64>("insert into t (s) values ('novo') returning id", &[]).unwrap(), 2);
    // Um comando que não muda nada conta zero, e não a conta do anterior.
    assert_eq!((db.execute("update t set s = 'x'", &[]).unwrap(), db.execute("delete from t where id = 99", &[]).unwrap(), db.execute("create table u (id int)", &[]).unwrap()), (2, 0, 0));
}

#[test]
fn each_error_has_its_kind() {
    let file = File::new("errors");
    let db = file.open(|_| {}).connect().unwrap();
    db.script(
        "create table p (id int primary key, email varchar(30) not null unique, age int check (age >= 0));
         create table c (id int primary key, p int not null references p (id));
         create trigger p_tr before insert on p when new.age = 13 begin select raise(abort, 'idade recusada'); end;
         insert into p values (1, 'ana@segredo.com', 20); insert into c values (1, 1)",
    )
    .unwrap();
    for (sql, kind) in [
        ("insert into p values (2, 'ana@segredo.com', 1)", DbErrorKind::Duplicate),
        ("insert into p values (1, 'b', 1)", DbErrorKind::Duplicate),
        ("insert into c values (2, 99)", DbErrorKind::ForeignKey),
        ("delete from p where id = 1", DbErrorKind::ForeignKey),
        ("insert into p values (3, null, 1)", DbErrorKind::Constraint),
        ("insert into p values (3, 'c', -1)", DbErrorKind::Constraint),
        ("insert into nada values (1)", DbErrorKind::Other),
        ("selec 1", DbErrorKind::Other),
    ] {
        let e = db.execute(sql, &[]).unwrap_err();
        assert_eq!(e.kind, kind, "{sql}: {e}");
        assert!(!e.code.is_empty() && !e.to_string().contains("segredo"), "{e}");
    }
    let e = db.execute("insert into p values (4, 'd', 13)", &[]).unwrap_err();
    assert_eq!((e.kind, e.raised()), (DbErrorKind::Raised, Some("idade recusada")));
    assert_eq!(db.value::<i64>("select count(*) from p", &[]).unwrap(), 1);
}

#[test]
fn all_or_nothing() {
    let file = File::new("tx");
    let pool = file.open(|_| {});
    let (db, other) = (pool.connect().unwrap(), pool.connect().unwrap());
    db.script("create table t (id int primary key)").unwrap();
    let add = |db: &aylis_db::Db, id: i32| db.execute("insert into t values (:id)", &[("id", &id)]).map(|_| ());
    let count = |db: &aylis_db::Db| db.value::<i64>("select count(*) from t", &[]).unwrap();
    db.transaction(|db| {
        add(db, 1)?;
        // Quem lê não espera quem grava, e não vê o que ainda não foi confirmado.
        assert_eq!(count(&other), 0);
        let inner: Done = db.transaction(|db| { add(db, 2)?; add(db, 1) });
        assert_eq!(inner.unwrap_err().kind, DbErrorKind::Duplicate);
        db.transaction(|db| add(db, 3))
    })
    .unwrap();
    assert_eq!(count(&other), 2);
    let gone: Done = db.transaction(|db| { add(db, 4)?; Err(DbError::new(DbErrorKind::Other, "volta")) });
    assert!(gone.is_err() && count(&other) == 2);
    db.script("begin; insert into t values (5)").unwrap();
    drop(db);
    assert_eq!(count(&pool.connect().unwrap()), 2, "o que um script abriu não fica");
    assert!(other.execute("commit", &[]).is_err());
}

#[test]
fn many_threads_writing_lose_nothing() {
    let file = File::new("many");
    let pool = file.open(|_| {});
    pool.connect().unwrap().script("create table t (id int primary key, v int); insert into t values (1, 0)").unwrap();
    let meet = Arc::new(Barrier::new(8));
    std::thread::scope(|s| {
        for _ in 0..8 {
            let (pool, meet) = (pool.clone(), meet.clone());
            s.spawn(move || {
                meet.wait();
                for _ in 0..25 {
                    let db = pool.connect().unwrap();
                    db.transaction_retry(DbIsolation::Serializable, 5, |db| {
                        let v: i64 = db.value("select v from t", &[])?;
                        db.execute("update t set v = :v", &[("v", &(v + 1))])
                    })
                    .unwrap();
                }
            });
        }
    });
    assert_eq!(pool.connect().unwrap().value::<i64>("select v from t", &[]).unwrap(), 200);
}

#[test]
fn the_trigger_knows_who_is_calling() {
    let file = File::new("who");
    let pool = file.open(|c| c.session_variables = aylis_core::texts(["app.user=@user"]));
    pool.connect().unwrap().script("create table t (id int); create table audit (id int, who text); create trigger t_tr after insert on t begin insert into audit values (new.id, aylis_session('app.user')); end").unwrap();
    std::thread::scope(|s| {
        for i in 0..20 {
            let pool = &pool;
            s.spawn(move || {
                let db = pool.connect_as("", |_| (i % 5 != 0).then(|| format!("pessoa {i}"))).unwrap();
                assert_eq!(db.execute("insert into t values (:i)", &[("i", &i)]).unwrap(), 1);
            });
        }
    });
    for (id, who) in pool.connect().unwrap().query_as::<(i64, String)>("select id, who from audit", &[]).unwrap() {
        assert_eq!(who, if id % 5 == 0 { String::new() } else { format!("pessoa {id}") });
    }
}

#[test]
fn a_slow_command_is_stopped() {
    let file = File::new("slow");
    let pool = file.open(|c| c.statement_timeout = 300);
    let db = pool.connect().unwrap();
    let began = Instant::now();
    let e = db.value::<i64>("with recursive n(x) as (select 1 union all select x + 1 from n) select count(*) from n", &[]).unwrap_err();
    assert!(e.kind == DbErrorKind::Timeout && began.elapsed() < Duration::from_secs(5), "{e}");
    assert_eq!(db.value::<i64>("select 1", &[]).unwrap(), 1);
    // Ler aos poucos, e parar no meio.
    let mut seen = 0;
    db.each("with recursive n(x) as (select 1 union all select x + 1 from n) select x from n", &[], |_| { seen += 1; Ok::<_, DbError>(seen < 10) }).unwrap();
    assert_eq!((seen, db.value::<i64>("select 2", &[]).unwrap()), (10, 2));
}

#[test]
fn a_wrong_place() {
    for database in ["", ":memory:", "nao/existe/aqui.db"] {
        let file = File::new("wrong");
        let e = file.open(|c| c.database = database.into()).connect().map(drop).unwrap_err();
        assert_eq!(e.kind, DbErrorKind::Connection, "{database}: {e}");
    }
}

// ---------------------------------------------------------------------------
// As migrações

fn scripts(list: &[(&str, &str)]) -> Vec<DbMigration> {
    DbMigration::from_files(list.iter().map(|(n, s)| (n.to_string(), s.to_string())), "sqlite").unwrap()
}

#[test]
fn each_script_runs_once_and_in_order() {
    let file = File::new("migrate");
    let pool = file.open(|_| {});
    let first = [("0001_a.sql", "create table a (id int primary key); insert into a values (1)"), ("0002_b.sql", "alter table a add nome text; update a set nome = 'um'")];
    assert_eq!(pool.migrate(&scripts(&first)).unwrap(), ["0001_a.sql", "0002_b.sql"]);
    assert!(pool.migrate(&scripts(&first)).unwrap().is_empty());
    let name = || pool.connect().unwrap().value::<String>("select nome from a", &[]).unwrap();
    assert_eq!(name(), "um");

    // O que falha não deixa metade, e o seguinte não roda.
    let bad = [first[0], first[1], ("0003_c.sql", "update a set nome = 'tres'; insert into a values (1, 'repetido')"), ("0004_d.sql", "create table d (id int)")];
    let e = pool.migrate(&scripts(&bad)).unwrap_err();
    assert!(e.message.contains("0003_c.sql") && name() == "um", "{e}");
    let fixed = [first[0], first[1], ("0003_c.sql", "update a set nome = 'tres'"), bad[3]];
    assert_eq!(pool.migrate(&scripts(&fixed)).unwrap(), ["0003_c.sql", "0004_d.sql"]);

    // Um que já rodou não pode mudar, e um novo não pode ficar atrás dele.
    let changed = [("0001_a.sql", "create table a (id int)"), first[1]];
    assert!(pool.migrate(&scripts(&changed)).unwrap_err().message.contains("mudou depois"));
    assert!(pool.migrate(&scripts(&[fixed[3], ("0002_z.sql", "select 1")][1..])).unwrap_err().message.contains("mudou depois"));
    let mut late = scripts(&fixed);
    late.retain(|m| m.version != 2);
    pool.connect().unwrap().execute("delete from aylis_migrations where version = 2", &[]).unwrap();
    assert!(pool.migrate(&scripts(&fixed)).unwrap_err().message.contains("mais velho"));
    // Uma cópia antiga do programa, com menos scripts, continua ligando.
    assert!(pool.migrate(&late).unwrap().is_empty());
}

#[test]
fn several_copies_starting_together() {
    let file = File::new("together");
    let all: Vec<(String, String)> = (1..=12).map(|i| (format!("{i:04}_t.sql"), format!("create table t{i} (id int); insert into t{i} values ({i})"))).collect();
    let all = DbMigration::from_files(all, "sqlite").unwrap();
    let (meet, ran) = (Barrier::new(6), AtomicU32::new(0));
    std::thread::scope(|s| {
        for _ in 0..6 {
            s.spawn(|| {
                let pool = file.open(|_| {});
                meet.wait();
                ran.fetch_add(pool.migrate(&all).unwrap().len() as u32, SeqCst);
            });
        }
    });
    assert_eq!(ran.load(SeqCst), 12);
}

#[test]
fn the_component_reads_the_assets() {
    struct Assets;
    impl aylis_core::platform::ResourceService for Assets {
        fn read(&self, path: &str) -> Option<Vec<u8>> {
            self.list("").contains(&path.to_string()).then(|| b"create table a (id int)".to_vec())
        }
        fn list(&self, prefix: &str) -> Vec<String> {
            ["assets/leia.txt", "assets/migrations/0001_a.sql"].iter().filter(|p| p.starts_with(prefix)).map(|p| p.to_string()).collect()
        }
    }
    let file = File::new("component");
    let (mut ui, id) = file.component(|c| c.migrations = "assets/migrations/".into());
    assert!(aylis_db::migrate(&mut ui, id).unwrap_err().contains("arquivos do projeto"));
    ui.services_mut().resources = Some(Box::new(Assets));
    assert_eq!(ui.invoke(id, "migrate", &[]).unwrap(), PropValue::Int(1));
    assert_eq!(ui.invoke(id, "migrate", &[]).unwrap(), PropValue::Int(0));
    for bad in ["assets", "../fora", "assets/../x", "C:/x", "assets/vazia"] {
        ui.set_prop(id, "migrations", bad).unwrap();
        assert!(aylis_db::migrate(&mut ui, id).is_err(), "{bad}");
    }
}
