//! O CRUD pronto (o `ApiTable`) com um `ClientDataSet` de verdade do outro lado, em cada banco: a lista
//! por partes, o delta de mestre e detalhe, o registro que outra pessoa mudou e o que é de outra
//! empresa. Os bancos vêm das variáveis `AYLIS_TEST_*`; o SQLite roda sempre.
#![cfg(feature = "server")]

#[path = "../../aylis-db/tests/support/mod.rs"]
#[allow(dead_code)]
mod banks;
mod support;

use std::path::PathBuf;

use aylis_api::{ApiChangeKind, ApiContext, ApiCredentials, ApiError, ApiUser, register_auth, register_table};
use aylis_core::Ui;
use aylis_data::json::{delta_to_json, value_to_json};
use aylis_data::{ClientDataSet, DataSource, Field, FieldType, data_set};
use aylis_db::{DbPool, pool};
use banks::Bank;
use serde_json::{Value, json};
use support::{Reply, new_ui, send, start};

/// Um banco do teste: um dos de verdade ou um SQLite num arquivo, apagado no fim.
struct Target {
    name: String,
    driver: &'static str,
    database: Value,
    file: Option<PathBuf>,
}

impl Drop for Target {
    fn drop(&mut self) {
        if let Some(file) = &self.file {
            ["", "-wal", "-shm"].iter().for_each(|end| drop(std::fs::remove_file(format!("{}{end}", file.display()))));
        }
    }
}

fn targets(test: &str) -> Vec<Target> {
    let file = std::env::temp_dir().join(format!("aylis-api-{test}-{}.db", std::process::id()));
    let sqlite = Target { name: "Sqlite".into(), driver: "SqliteDriver", database: json!({ "database": file.display().to_string() }), file: Some(file) };
    let real = banks::banks().into_iter().map(|b| Target { name: format!("{b:?}"), driver: b.driver(), database: json!({ "url_env": Bank::env(b) }), file: None });
    real.chain([sqlite]).collect()
}

/// Uma API com a tabela de pedidos e os itens dentro dela. As tabelas do banco levam o nome do teste.
fn server(target: &Target, test: &str, more: Value) -> (Ui, u16, DbPool) {
    let mut ui = new_ui();
    aylis_db::register(&mut ui);
    let mut database = json!({ "class": "Database", "name": "db", "provider": "driver", "log_statements": "off" });
    target.database.as_object().unwrap().iter().for_each(|(k, v)| database[k] = v.clone());
    let items = json!({ "class": "ApiTable", "name": "tabItens", "table": format!("{test}_itens"), "path": "itens", "data_set": "cdsItens", "fields": ["produto", "qtd"], "master_fields": ["pedido_id=id"], "handler": "conferir" });
    let mut orders = json!({ "class": "ApiTable", "name": "tabPedidos", "table": format!("{test}_pedidos"), "fields": ["cliente", "total", "situacao", "quando", "foto"], "read_only_fields": ["situacao"],
        "filter_fields": ["cliente", "id"], "order_by": ["cliente"], "scope": ["empresa=@user.empresa"], "page_size": 3, "handler": "conferir", "children": [items] });
    more.as_object().unwrap().iter().for_each(|(k, v)| orders[k] = v.clone());
    let layout = json!({ "aylis": 1, "root": { "class": "DataModule", "name": "dm", "children": [
        { "class": target.driver, "name": "driver" }, database,
        { "class": "ApiServer", "name": "apiServer", "port": 0, "base_path": "/api", "log": false, "auth": "api_key", "auth_handler": "quem", "database": "db" },
        { "class": "ApiModule", "name": "modPedidos", "path": "/pedidos", "children": [orders] }] } });
    register_auth(&mut ui, "dm.quem", |c, _| match c {
        // A chave é `empresa` ou `empresa:ler`, sem a permissão de gravar.
        ApiCredentials::ApiKey(k) if !k.is_empty() => {
            let (company, only) = k.split_once(':').unwrap_or((k, ""));
            Ok(ApiUser::new(k, if only.is_empty() { &["gravar"] } else { &[] }).with("empresa", company))
        }
        _ => Err(ApiError::unauthorized()),
    });
    register_table(&mut ui, "dm.conferir", |change, db, _: &ApiContext| {
        if change.table.ends_with("_pedidos") && change.kind != ApiChangeKind::Delete {
            if change.value("total").and_then(|v| v.as_f64().or_else(|| v.as_str()?.parse().ok())).unwrap_or(0.0) < 0.0 {
                return Err(ApiError::bad_request("total negativo"));
            }
            if change.value("cliente").and_then(Value::as_str) == Some("antigo") {
                assert!(!change.old.is_empty() && db.value::<i64>(if db.dialect() == "firebird" { "select 1 from rdb$database" } else { "select 1" }, &[])? == 1);
            }
            // Uma coluna que a tela só lê: quem grava é o código.
            change.new.insert("situacao".into(), "conferido".into());
        }
        Ok(())
    });
    aylis_json::load(&mut ui, &layout.to_string(), None).unwrap();
    let id = ui.find("db").unwrap();
    let pool = pool(&mut ui, id).unwrap();
    create(&pool, test);
    let port = start(&mut ui).unwrap();
    (ui, port, pool)
}

fn create(pool: &DbPool, test: &str) {
    let db = pool.connect().unwrap();
    let pick = |pg: &str, my: &str, ms: &str, lite: &str, fire: &str, ora: &str| match db.dialect() { "mysql" => my, "sqlserver" => ms, "sqlite" => lite, "firebird" => fire, "oracle" => ora, _ => pg }.to_string();
    let id = pick("id serial primary key", "id int auto_increment primary key", "id int identity primary key", "id integer primary key", "id int generated by default as identity primary key", "id number(9) generated by default as identity primary key");
    let (bytes, when) = (pick("bytea", "blob", "varbinary(max)", "blob", "blob", "blob"), pick("timestamp", "datetime(3)", "datetime2(3)", "datetime", "timestamp", "timestamp(3)"));
    for table in ["itens", "pedidos"] {
        let bank = if db.dialect() == "firebird" { Bank::Firebird } else { Bank::Postgres };
        db.script(&bank.drop_table(&format!("{test}_{table}"))).unwrap();
    }
    db.script(&format!("create table {test}_pedidos ({id}, empresa int not null, cliente varchar(60) not null, total decimal(12,2), situacao varchar(20), quando {when}, foto {bytes}, segredo varchar(20) default 'x')")).unwrap();
    // O `int` do Oracle tem 38 algarismos.
    let int = pick("int", "int", "int", "int", "int", "number(9)");
    db.script(&format!("create table {test}_itens ({id}, pedido_id int not null, produto varchar(40), qtd {int} default 1, foreign key (pedido_id) references {test}_pedidos(id))")).unwrap();
    for (company, name, total) in [(1, "Carla", "30.00"), (1, "Ana", "10.50"), (1, "Bruno", "20.00"), (1, "Ana", "5.00"), (2, "Outra", "99.00")] {
        db.execute(&format!("insert into {test}_pedidos (empresa, cliente, total, quando) values (:e, :c, :t, :q)"), &[("q", &"2026-12-16T10:20:30"), ("e", &company), ("c", &name), ("t", &total)]).unwrap();
    }
    db.execute(&format!("insert into {test}_itens (pedido_id, produto, qtd) values (1, 'caneta', 3)"), &[]).unwrap();
    db.execute(&format!("insert into {test}_itens (pedido_id, produto, qtd) values (5, 'alheio', 3)"), &[]).unwrap();
}

fn get(port: u16, who: &str, path: &str) -> Reply {
    send(port, "GET", path, &[("X-Api-Key", who)], "")
}

fn save(port: u16, who: &str, body: &Value) -> Reply {
    send(port, "POST", "/pedidos/changes", &[("X-Api-Key", who)], &body.to_string())
}

fn names(reply: &Reply) -> Vec<String> {
    reply.json()["rows"].as_array().unwrap_or_else(|| panic!("{} {}", reply.status, reply.body)).iter().map(|r| format!("{}{}", r["cliente"].as_str().unwrap(), r["id"])).collect()
}

/// O lado do app: os dois datasets, ligados como mestre e detalhe.
fn screen() -> (Ui, aylis_core::ComponentId, aylis_core::ComponentId) {
    let mut ui = new_ui();
    let module = ui.create("DataModule", None).unwrap();
    let orders = ui.add(ClientDataSet::new().with_key("id"), module);
    ui.set_name(orders, "cdsPedidos").unwrap();
    for (name, kind) in [("id", FieldType::AutoInc), ("cliente", FieldType::String), ("total", FieldType::Currency), ("situacao", FieldType::String), ("quando", FieldType::DateTime), ("foto", FieldType::Blob)] {
        ui.add(Field::new(name, kind), orders);
    }
    let items = ui.add(ClientDataSet::new().with_key("id"), module);
    ui.set_name(items, "cdsItens").unwrap();
    for (name, kind) in [("id", FieldType::AutoInc), ("pedido_id", FieldType::Integer), ("produto", FieldType::String), ("qtd", FieldType::Integer)] {
        ui.add(Field::new(name, kind), items);
    }
    let source = ui.add(DataSource::new(orders), module);
    ui.set_prop(items, "master_source", aylis_core::PropValue::Component(Some(source))).unwrap();
    ui.set_prop(items, "master_fields", r#"[{"field": "pedido_id", "master_field": "id"}]"#).unwrap();
    (ui, orders, items)
}

/// Carrega os pedidos da API.
fn load(ui: &mut Ui, orders: aylis_core::ComponentId, port: u16) {
    let reply = get(port, "1", "/pedidos?sort=id");
    assert_eq!(reply.status, 200, "{}", reply.body);
    data_set(ui, orders).load_json(&reply.json()["rows"]).unwrap();
}

/// O `apply_updates` do app: manda o delta e aplica a resposta.
fn apply(ui: &mut Ui, orders: aylis_core::ComponentId, port: u16) -> Value {
    let delta = delta_to_json("cdsPedidos", &data_set(ui, orders).delta_with_details().unwrap());
    let reply = send(port, "POST", "/pedidos/changes", &[("X-Api-Key", "1")], &delta);
    assert_eq!(reply.status, 200, "{delta}\n{}", reply.body);
    data_set(ui, orders).reconcile_json(&reply.body).unwrap();
    reply.json()
}

#[test]
fn a_client_data_set_loads_changes_and_saves() {
    for target in targets("tables_save") {
        eprintln!("--- {}", target.name);
        let (_api, port, pool) = server(&target, "tables_save", json!({}));
        let (mut ui, orders, items) = screen();
        load(&mut ui, orders, port);
        data_set(&mut ui, items).load_json(&json!([])).unwrap();
        assert_eq!(value_to_json(&data_set(&mut ui, orders).value("total").unwrap()), "30.00");

        // Um pedido novo com dois itens, uma alteração e uma exclusão, num delta só.
        let mut ds = data_set(&mut ui, orders);
        ds.edit().unwrap();
        ds.set_value("cliente", "Carla Souza").unwrap();
        ds.post().unwrap();
        ds.append().unwrap();
        ds.set_value("cliente", "Dênis").unwrap();
        ds.set_value("total", aylis_data::Value::Decimal(aylis_data::Decimal::parse("12.34").unwrap())).unwrap();
        ds.set_value("foto", aylis_data::Value::Blob(vec![0, 200, 255])).unwrap();
        ds.post().unwrap();
        for product in ["lápis", "borracha"] {
            let mut ds = data_set(&mut ui, items);
            ds.append().unwrap();
            ds.set_value("produto", product).unwrap();
            ds.set_value("qtd", 2i64).unwrap();
            ds.post().unwrap();
        }
        let reply = apply(&mut ui, orders, port);
        assert!(reply["results"].as_array().unwrap().iter().all(|r| r["error"].is_null()), "{reply}");
        let mut ds = data_set(&mut ui, orders);
        assert!(ds.delta_with_details().unwrap().is_empty(), "tudo gravado");
        assert!(ds.locate("cliente", "Dênis").unwrap());
        let id = value_to_json(&ds.value("id").unwrap()).as_i64().unwrap();
        assert!(id > 5, "a chave do banco voltou: {id}");
        assert_eq!(value_to_json(&ds.value("situacao").unwrap()), "conferido", "o que o código gravou também voltou");
        let db = pool.connect().unwrap();
        let saved: Vec<(String, i64)> = db.query_as("select i.produto, i.qtd from tables_save_itens i where i.pedido_id = :id order by i.id", &[("id", &id)]).unwrap();
        assert_eq!(saved, [("lápis".to_string(), 2), ("borracha".to_string(), 2)]);
        assert_eq!(db.value::<i64>("select empresa from tables_save_pedidos where id = :id", &[("id", &id)]).unwrap(), 1, "nasce na empresa de quem gravou");
        drop(db);
        let one = get(port, "1", &format!("/pedidos/{id}")).json();
        assert_eq!((&one["foto"], &one["total"], &one["segredo"]), (&json!([0, 200, 255]), &json!(12.34), &Value::Null), "a coluna fora do fields não sai: {one}");

        // Carregado de novo, o pedido sai com os itens: o delta traz as exclusões na ordem certa.
        let rows = get(port, "1", &format!("/pedidos/{id}/itens")).json();
        assert_eq!(rows["rows"][1]["produto"], "borracha", "{rows}");
        load(&mut ui, orders, port);
        data_set(&mut ui, items).load_json(&get(port, "1", "/pedidos/1/itens").json()["rows"]).unwrap();
        data_set(&mut ui, items).delete().unwrap();
        data_set(&mut ui, orders).delete().unwrap();
        let reply = apply(&mut ui, orders, port);
        assert!(reply["results"].as_array().unwrap().iter().all(|r| r["error"].is_null()), "{reply}");
        assert_eq!(get(port, "1", "/pedidos/1").status, 404);
    }
}

#[test]
fn what_another_person_changed_is_not_overwritten() {
    for target in targets("tables_conflict") {
        eprintln!("--- {}", target.name);
        let (_api, port, pool) = server(&target, "tables_conflict", json!({}));
        let change = |id: i64, old: &str, new: &str| json!({ "ref": id, "op": "update", "key": { "id": id }, "old": { "cliente": old }, "new": { "cliente": new } });
        let first = save(port, "1", &json!({ "changes": [change(1, "Carla", "Clara")] })).json();
        assert_eq!(first["results"], json!([{ "ref": 1 }]));
        // A segunda tela ainda tem o nome antigo: nada dela é gravado, nem a parte que estava certa.
        let reply = save(port, "1", &json!({ "changes": [change(2, "Ana", "Ana Lima"), change(1, "Carla", "Carla B.")] }));
        assert_eq!(reply.status, 200);
        let results = reply.json()["results"].as_array().unwrap().clone();
        assert_eq!((results.len(), &results[0]["ref"]), (1, &json!(1)), "{results:?}");
        assert!(results[0]["error"].as_str().unwrap().contains("Outra pessoa"));
        let names: Vec<String> = pool.connect().unwrap().query_as::<(String,)>("select cliente from tables_conflict_pedidos where id in (1, 2) order by id", &[]).unwrap().into_iter().map(|(n,)| n).collect();
        assert_eq!(names, ["Clara", "Ana"]);
        // O decimal e a hora voltam da tela escritos de outro jeito, e são os mesmos.
        let same = json!({ "ref": 9, "op": "update", "key": { "id": 1 }, "old": { "total": "30.00", "quando": "2026-12-16T10:20:30.000", "nome_de_outra_tabela": "x" }, "new": { "total": "31.00" } });
        assert_eq!(save(port, "1", &json!({ "changes": [same] })).json()["results"], json!([{ "ref": 9 }]));
        // Dois gravando o mesmo ao mesmo tempo: um passa, o outro fica sabendo.
        let all: Vec<Value> = std::thread::scope(|s| {
            let threads: Vec<_> = (0..6).map(|n| s.spawn(move || save(port, "1", &json!({ "changes": [change(3, "Bruno", &format!("B{n}"))] })).json())).collect();
            threads.into_iter().map(|t| t.join().unwrap()).collect()
        });
        assert_eq!(all.iter().filter(|r| r["results"][0]["error"].is_null()).count(), 1, "{all:?}");
        // A regra do app e a do banco recusam com a mensagem, e o que já tinha passado volta.
        for (bad, message) in [(json!({ "cliente": "x", "total": -1 }), "total negativo"), (json!({ "cliente": null }), "obrigatório")] {
            let body = json!({ "changes": [{ "ref": 1, "op": "insert", "new": { "cliente": "Passou" } }, { "ref": 2, "op": "insert", "new": bad }] });
            let reply = save(port, "1", &body).json();
            assert!(reply["results"][0]["ref"] == 2 && reply["results"][0]["error"].as_str().is_some_and(|e| e.contains(message)), "{reply}");
        }
        assert!(get(port, "1", "/pedidos?cliente=Passou").json()["rows"].as_array().unwrap().is_empty());
    }
}

#[test]
fn the_list_comes_in_parts_in_the_asked_order() {
    for target in targets("tables_list") {
        eprintln!("--- {}", target.name);
        let (_api, port, _) = server(&target, "tables_list", json!({}));
        let first = get(port, "1", "/pedidos");
        assert_eq!((names(&first), &first.json()["has_more"]), (vec!["Ana2".into(), "Ana4".into(), "Bruno3".into()], &json!(true)));
        let next = get(port, "1", "/pedidos?offset=3");
        assert_eq!((names(&next), &next.json()["has_more"]), (vec!["Carla1".into()], &json!(false)));
        assert_eq!(names(&get(port, "1", "/pedidos?sort=total%20desc&limit=2")), ["Carla1", "Bruno3"]);
        assert_eq!(names(&get(port, "1", "/pedidos?cliente=Ana")), ["Ana2", "Ana4"]);
        assert_eq!(names(&get(port, "1", "/pedidos?cliente=%25r%25&sort=cliente%3Bid")), ["Bruno3", "Carla1"]);
        assert_eq!(names(&get(port, "1", "/pedidos?id=3")), ["Bruno3"]);
        // O que vem de quem chama nunca vira SQL, e o que não existe ou não sai é recusado.
        for bad in ["sort=segredo", "sort=id;drop%20table%20x", "sort=(select%201)", "limit=99", "offset=-1"] {
            assert_eq!(get(port, "1", &format!("/pedidos?{bad}")).status, 400, "{bad}");
        }
        assert!(names(&get(port, "1", "/pedidos?cliente=%27%20or%201%3D1%20--")).is_empty());
        assert_eq!(get(port, "1", "/pedidos/3").json()["cliente"], "Bruno");
    }
}

#[test]
fn each_company_only_reaches_its_own() {
    for target in targets("tables_scope") {
        eprintln!("--- {}", target.name);
        let (_api, port, pool) = server(&target, "tables_scope", json!({ "write_permission": ["gravar"] }));
        assert_eq!(names(&get(port, "2", "/pedidos")), ["Outra5"]);
        for path in ["/pedidos/5", "/pedidos/999"] {
            assert_eq!(get(port, "1", path).status, 404, "{path}");
        }
        assert_eq!(get(port, "1", "/pedidos/5/itens").json()["rows"], json!([]), "nem os itens do pedido alheio");
        assert_eq!(send(port, "GET", "/pedidos", &[], "").status, 401);
        // Só a leitura, sem a permissão de gravar.
        assert_eq!((get(port, "1:ler", "/pedidos").status, save(port, "1:ler", &json!({ "changes": [] })).status), (200, 403));
        let refused = |change: Value| {
            let reply = save(port, "1", &json!({ "data_set": "cdsPedidos", "changes": [change] }));
            assert!(reply.json()["results"][0]["error"].is_string(), "{change}\n{}", reply.body);
        };
        let count = || pool.connect().unwrap().value::<i64>("select count(*) from tables_scope_itens", &[]).unwrap();
        let item = pool.connect().unwrap().value::<i64>("select id from tables_scope_itens where produto = 'alheio'", &[]).unwrap();
        refused(json!({ "ref": 1, "op": "update", "key": { "id": 5 }, "old": { "cliente": "Outra" }, "new": { "cliente": "tomei" } }));
        refused(json!({ "ref": 1, "op": "delete", "key": { "id": 5 }, "old": {} }));
        refused(json!({ "ref": 1, "op": "insert", "data_set": "cdsItens", "new": { "pedido_id": 5, "produto": "intruso" } }));
        refused(json!({ "ref": 1, "op": "update", "data_set": "cdsItens", "key": { "id": item }, "new": { "produto": "meu" } }));
        refused(json!({ "ref": 1, "op": "delete", "data_set": "cdsItens", "key": { "id": item } }));
        // Um item meu não pode ir para o pedido dos outros.
        refused(json!({ "ref": 1, "op": "update", "data_set": "cdsItens", "key": { "id": 1 }, "new": { "pedido_id": 5 } }));
        assert_eq!(count(), 2);
        // A empresa não é de quem chama escolher, e o que ele só lê não é gravado.
        let reply = save(port, "1", &json!({ "changes": [{ "ref": 1, "op": "insert", "new": { "cliente": "Eva", "empresa": 2, "situacao": "pago", "segredo": "y" } }] })).json();
        let id = reply["results"][0]["values"]["situacao"].as_str().map(|s| assert_eq!(s, "conferido")).and_then(|()| get(port, "1", "/pedidos?cliente=Eva").json()["rows"][0]["id"].as_i64());
        let row: (i64, String) = pool.connect().unwrap().first_as("select empresa, segredo from tables_scope_pedidos where id = :id", &[("id", &id)]).unwrap().unwrap_or_else(|| panic!("{reply}"));
        assert_eq!(row, (1, "x".to_string()));
        for bad in [json!({ "changes": [{ "op": "update" }] }), json!({ "changes": [{ "ref": 1, "op": "drop" }] }), json!({ "changes": [{ "ref": 1, "op": "delete", "data_set": "outro" }] }), json!({ "changes": 3 })] {
            assert_eq!(save(port, "1", &bad).status, 400, "{bad}");
        }
    }
}

#[test]
fn what_the_register_forbids() {
    let target = targets("tables_actions").pop().unwrap();
    let (mut ui, port, _) = server(&target, "tables_actions", json!({ "actions": ["read", "update"] }));
    assert_eq!(save(port, "1", &json!({ "changes": [{ "ref": 1, "op": "delete", "key": { "id": 1 } }] })).status, 403);
    assert_eq!(save(port, "1", &json!({ "changes": [{ "ref": 1, "op": "update", "key": { "id": 1 }, "new": { "total": 1 } }] })).status, 200);
    // A coluna que não existe aparece para quem fez a API, e não para quem a chama.
    let (api, table) = (ui.find("apiServer").unwrap(), ui.find("tabPedidos").unwrap());
    ui.set_prop(table, "fields", r#"["cliente", "nao_existe"]"#).unwrap();
    ui.invoke(api, "refresh_routes", &[]).unwrap();
    let reply = get(port, "1", "/pedidos");
    assert!(reply.status == 500 && !reply.body.contains("nao_existe"), "{}", reply.body);
    for (property, value, message) in [("fields", "", "fields"), ("table", "x; drop", "table"), ("scope", r#"["empresa=3"]"#, "scope"), ("handler", "sumiu", "sumiu"), ("key_fields", "", "key_fields")] {
        let before = ui.get_prop(table, property).unwrap();
        ui.set_prop(table, property, value).unwrap();
        let error = ui.invoke(api, "refresh_routes", &[]).unwrap_err().to_string();
        assert!(error.contains(message), "{property}: {error}");
        ui.set_prop(table, property, before).unwrap();
    }
}
