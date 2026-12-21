//! O que uma API antiga aceita e quem migra precisa manter (relatado por um app): o caminho e o
//! nome dos parâmetros sem diferenciar maiúsculas, o `%2F` como barra e os nomes de formulário
//! com ponto e colchetes. Tudo nasce desligado.
#![cfg(feature = "server")]

use aylis_api::{ApiResponse, model, register_route};
use aylis_core::Ui;
use serde_json::{Value, json};

#[allow(dead_code)]
mod support;
use support::{new_ui, send, start};

fn get(port: u16, path: &str) -> support::Reply {
    send(port, "GET", path, &[], "")
}

/// O servidor com `server`, um módulo legado (`legacy`, com `module`) e um normal.
fn app(server: Value, module: Value, param: Value) -> Ui {
    let mut ui = new_ui();
    register_route(&mut ui, "dmApi.eco", |r, _| Ok(ApiResponse::json(&json!({ "top": r.optional::<i64>("top")?, "id": r.optional::<String>("id")? }))));
    register_route(&mut ui, "dmApi.campos", |r, _| Ok(ApiResponse::json(&json!({ "left": r.optional::<i64>("area.left")?, "item": r.optional::<String>("itens[0]")? }))));
    register_route(&mut ui, "dmApi.normal", |_, _| Ok(ApiResponse::json(&json!("normal"))));
    let mut api = json!({ "class": "ApiServer", "name": "apiServer", "port": 0, "base_path": "/api", "log": false });
    server.as_object().unwrap().iter().for_each(|(k, v)| api[k] = v.clone());
    let mut top = json!({ "name": "top", "kind": "integer" });
    param.as_object().unwrap().iter().for_each(|(k, v)| top[k] = v.clone());
    let mut legacy = json!({ "class": "ApiModule", "name": "legacy", "path": "/TSMECM", "children": [
        { "class": "ApiRoute", "name": "rotEco", "path": "/T07U/{id}", "handler": "eco", "access": "public", "params": [top] },
        { "class": "ApiRoute", "name": "rotPasta", "path": "/pasta/arquivos", "handler": "normal", "access": "public" },
        { "class": "ApiRoute", "name": "rotCampos", "path": "/campos", "handler": "campos", "access": "public", "params": [
            { "name": "area.left", "kind": "integer" }, { "name": "itens[0]" } ] } ] });
    module.as_object().unwrap().iter().for_each(|(k, v)| legacy[k] = v.clone());
    let other = json!({ "class": "ApiModule", "name": "other", "path": "/Outro", "children": [
        { "class": "ApiRoute", "name": "rotNormal", "path": "/Exato", "handler": "normal", "access": "public" } ] });
    let form = json!({ "class": "DataModule", "name": "dmApi", "children": [api, legacy, other] });
    aylis_json::load(&mut ui, &json!({ "aylis": 1, "root": form }).to_string(), None).unwrap();
    ui
}

#[test]
fn the_path_is_exact_unless_the_server_or_the_module_say_otherwise() {
    let mut ui = app(json!({}), json!({}), json!({}));
    let port = start(&mut ui).unwrap();
    assert_eq!(get(port, "/TSMECM/T07U/Ab").status, 200);
    assert_eq!(get(port, "/tsmecm/t07u/Ab").status, 404, "nasce exato");

    // No servidor: vale para todos os módulos, e o valor do {id} chega como veio.
    let mut ui = app(json!({ "case_insensitive_paths": true }), json!({}), json!({}));
    let port = start(&mut ui).unwrap();
    let r = get(port, "/tsmecm/t07u/AbC");
    assert_eq!((r.status, r.json()["id"].clone()), (200, json!("AbC")), "{}", r.body);
    assert_eq!(get(port, "/outro/exato").status, 200);
    // Um módulo pode ficar exato.
    let mut ui = app(json!({ "case_insensitive_paths": true }), json!({ "case_insensitive_paths": "no" }), json!({}));
    let port = start(&mut ui).unwrap();
    assert_eq!(get(port, "/tsmecm/t07u/1").status, 404);
    assert_eq!(get(port, "/outro/exato").status, 200);
    // Ou só um módulo deixa de diferenciar.
    let mut ui = app(json!({}), json!({ "case_insensitive_paths": "yes" }), json!({}));
    let port = start(&mut ui).unwrap();
    assert_eq!(get(port, "/TsMeCm/T07u/1").status, 200);
    assert_eq!(get(port, "/outro/exato").status, 404);
}

#[test]
fn two_routes_that_only_differ_by_case_are_refused_when_they_fold() {
    let route = |name: &str, path: &str| json!({ "class": "ApiRoute", "name": name, "path": path, "handler": "normal", "access": "public" });
    let module = |case: &str| json!({ "aylis": 1, "root": { "class": "DataModule", "name": "dm", "children": [
        { "class": "ApiModule", "name": "m", "path": "/x", "case_insensitive_paths": case, "children": [route("rotA", "/Lista"), route("rotB", "/lista")] }] } });
    let problems = |case: &str| model::check(&model::modules_in(&module(case))).into_iter().map(|p| p.message).collect::<Vec<_>>();
    assert!(problems("no").is_empty(), "exatas, são duas rotas: {:?}", problems("no"));
    assert!(problems("yes").iter().any(|p| p.contains("sem diferenciar maiúsculas")), "{:?}", problems("yes"));
    // Pelo servidor, a conferência com ele junto acusa o mesmo.
    let server = model::ServerInfo { case_insensitive_paths: true, ..Default::default() };
    let modules = model::with_server(Some(&server), model::modules_in(&module("inherit")));
    assert!(model::check(&modules).iter().any(|p| p.message.contains("sem diferenciar maiúsculas")));
}

#[test]
fn an_encoded_slash_finds_the_route_only_when_turned_on() {
    let mut ui = app(json!({}), json!({}), json!({}));
    let port = start(&mut ui).unwrap();
    assert_eq!(get(port, "/TSMECM/pasta%2Farquivos").status, 404, "nasce desligado");
    let mut ui = app(json!({ "decode_slashes": true }), json!({}), json!({}));
    let port = start(&mut ui).unwrap();
    assert_eq!(get(port, "/TSMECM/pasta%2Farquivos").status, 200);
    assert_eq!(get(port, "/TSMECM/pasta%2farquivos").status, 200);
    // No valor de um {parâmetro}, o %2F continua sendo parte do valor.
    let r = get(port, "/TSMECM/T07U/a%2Fb");
    assert_eq!((r.status, r.json()["id"].clone()), (200, json!("a/b")), "{}", r.body);
}

#[test]
fn the_parameter_name_can_ignore_case_by_server_module_or_parameter() {
    let top = |server: Value, module: Value, param: Value, query: &str| {
        let mut ui = app(server, module, param);
        let port = start(&mut ui).unwrap();
        let r = get(port, &format!("/TSMECM/T07U/1?{query}"));
        (r.status, r.json()["top"].clone())
    };
    // Exato: o TOP não é o top, e passa sem conferência.
    assert_eq!(top(json!({}), json!({}), json!({}), "top=x").0, 400);
    assert_eq!(top(json!({}), json!({}), json!({}), "TOP=x"), (200, Value::Null));
    // Pelo servidor, pelo módulo ou pelo parâmetro, o TOP é o top: conferido e entregue.
    assert_eq!(top(json!({ "case_insensitive_params": true }), json!({}), json!({}), "TOP=x").0, 400);
    assert_eq!(top(json!({ "case_insensitive_params": true }), json!({}), json!({}), "TOP=7"), (200, json!(7)));
    assert_eq!(top(json!({}), json!({ "case_insensitive_params": "yes" }), json!({}), "Top=8"), (200, json!(8)));
    assert_eq!(top(json!({}), json!({}), json!({ "case_insensitive": "yes" }), "tOp=9"), (200, json!(9)));
    // O parâmetro pode ficar exato num servidor que não diferencia.
    assert_eq!(top(json!({ "case_insensitive_params": true }), json!({}), json!({ "case_insensitive": "no" }), "TOP=9"), (200, Value::Null));
}

#[test]
fn form_names_with_dots_and_brackets() {
    let mut ui = app(json!({}), json!({}), json!({}));
    let port = start(&mut ui).unwrap();
    let r = get(port, "/TSMECM/campos?area.left=12&itens%5B0%5D=um");
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.json(), json!({ "left": 12, "item": "um" }));
    // Conferido como os outros.
    assert_eq!(get(port, "/TSMECM/campos?area.left=x").status, 400);

    // O campo do código troca o ponto e os colchetes por _.
    let field = |name: &str| model::field_of(name);
    assert_eq!([field("area.left"), field("itens[0]"), field("filtro[nome]"), field("Content-Type")], ["area_left", "itens_0", "filtro_nome", "content_type"]);
    // Dois nomes que dão o mesmo campo, e os que não valem.
    let route = |params: Value| model::Route { params: serde_json::from_value(params).unwrap(), ..Default::default() };
    let err = route(json!([{ "name": "area.left" }, { "name": "area_left" }])).checked_params("/x").unwrap_err();
    assert!(err.contains("mesmo campo"), "{err}");
    for bad in ["a..b", ".a", "a[", "a]", "a[[0]]", "a b", "a."] {
        assert!(route(json!([{ "name": bad }])).checked_params("/x").is_err(), "{bad}");
    }
    let header = route(json!([{ "name": "x.y", "place": "header" }])).checked_params("/x").unwrap_err();
    assert!(header.contains("só valem"), "{header}");
}

#[test]
fn one_route_answers_several_methods_with_one_handler() {
    let mut ui = new_ui();
    register_route(&mut ui, "dmApi.salvar", |_, ctx| Ok(ApiResponse::json(&json!(ctx.method()))));
    let route = |name: &str, path: &str, methods: Value| json!({ "class": "ApiRoute", "name": name, "path": path, "methods": methods, "handler": "salvar", "access": "public" });
    let form = json!({ "class": "DataModule", "name": "dmApi", "children": [
        { "class": "ApiServer", "name": "apiServer", "port": 0, "base_path": "/api", "log": false },
        { "class": "ApiModule", "name": "m", "path": "/x", "children": [route("rotSalvar", "/salvar", json!(["get", "post"])), route("rotTudo", "/tudo", json!("any"))] }] });
    aylis_json::load(&mut ui, &json!({ "aylis": 1, "root": form }).to_string(), None).unwrap();
    let port = start(&mut ui).unwrap();
    // O handler é um só, e o ctx.method() diz qual veio.
    assert_eq!(get(port, "/x/salvar").json(), json!("GET"));
    assert_eq!(send(port, "POST", "/x/salvar", &[], "").json(), json!("POST"));
    let put = send(port, "PUT", "/x/salvar", &[], "");
    assert_eq!(put.status, 405);
    for verb in ["GET", "POST", "PUT", "PATCH", "DELETE"] {
        assert_eq!(send(port, verb, "/x/tudo", &[], "").json(), json!(verb));
    }

    // O mesmo método no mesmo caminho, por dois componentes, é acusado; e sem nenhum método também.
    let layout = |a: Value, b: Value| json!({ "aylis": 1, "root": { "class": "DataModule", "name": "dm", "children": [
        { "class": "ApiModule", "name": "m", "path": "/x", "children": [route("rotA", "/a", a), route("rotB", "/a", b)] }] } });
    let problems = |a: Value, b: Value| model::check(&model::modules_in(&layout(a, b))).into_iter().map(|p| p.message).collect::<Vec<_>>();
    assert!(problems(json!(["get"]), json!(["post"])).is_empty(), "{:?}", problems(json!(["get"]), json!(["post"])));
    assert!(problems(json!(["get", "post"]), json!(["post"])).iter().any(|p| p.contains("POST")), "{:?}", problems(json!(["get", "post"]), json!(["post"])));
    assert!(problems(json!([]), json!(["post"])).iter().any(|p| p.contains("ao menos um método")));

    // No OpenAPI, uma operação por método, com nomes que não se repetem.
    let modules = model::modules_in(&layout(json!(["get", "put"]), json!(["post"])));
    let doc = aylis_api::openapi::document(&model::ServerInfo::default(), &modules, &[], "http://127.0.0.1");
    let ops = &doc["paths"]["/x/a"];
    assert!(ops["get"].is_object() && ops["put"].is_object() && ops["post"].is_object(), "{ops}");
    assert_ne!(ops["get"]["operationId"], ops["put"]["operationId"]);
}

#[test]
fn the_handler_waits_an_async_library_with_the_server_runtime() {
    let mut ui = new_ui();
    // O handler é síncrono; a biblioteca async (aqui, um sleep do tokio) espera na mesma thread.
    register_route(&mut ui, "dmApi.lento", |_, ctx| {
        let thread = format!("{:?}", std::thread::current().id());
        let after = ctx.block_on(async {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            format!("{:?}", std::thread::current().id())
        });
        Ok(ApiResponse::json(&json!(thread == after)))
    });
    let form = json!({ "class": "DataModule", "name": "dmApi", "children": [
        { "class": "ApiServer", "name": "apiServer", "port": 0, "base_path": "/api", "log": false },
        { "class": "ApiModule", "name": "m", "path": "/x", "children": [{ "class": "ApiRoute", "name": "rotLento", "path": "/lento", "handler": "lento", "access": "public" }] }] });
    aylis_json::load(&mut ui, &json!({ "aylis": 1, "root": form }).to_string(), None).unwrap();
    let port = start(&mut ui).unwrap();
    let r = get(port, "/x/lento");
    assert_eq!((r.status, r.json()), (200, json!(true)), "{}", r.body);
    // Fora do servidor também.
    assert_eq!(aylis_api::ApiContext::default().block_on(async { 7 }), 7);
}

#[test]
fn the_fields_of_an_object_are_checked_and_completed() {
    let mut ui = new_ui();
    register_route(&mut ui, "dmApi.pedir", |r, _| Ok(ApiResponse::json(&r.required::<Value>("pedido")?)));
    let pedido = json!({ "name": "pedido", "place": "body", "kind": "object", "required": true, "fields": [
        { "name": "cliente", "kind": "object", "required": true, "fields": [{ "name": "nome", "required": true, "max": "20" }] },
        { "name": "itens", "kind": "list", "min": "1", "fields": [
            { "name": "codigo", "kind": "integer", "required": true },
            { "name": "qtd", "kind": "integer", "min": "1", "default": "1" }] }] });
    let form = json!({ "class": "DataModule", "name": "dmApi", "children": [
        { "class": "ApiServer", "name": "apiServer", "port": 0, "base_path": "/api", "log": false },
        { "class": "ApiModule", "name": "m", "path": "/x", "children": [{ "class": "ApiRoute", "name": "rotPedir", "path": "/pedir", "methods": ["post"], "handler": "pedir", "access": "public", "params": [pedido] }] }] });
    aylis_json::load(&mut ui, &json!({ "aylis": 1, "root": form }).to_string(), None).unwrap();
    let port = start(&mut ui).unwrap();
    let post = |body: Value| send(port, "POST", "/x/pedir", &[], &body.to_string());
    // O que não veio ganha o padrão.
    let r = post(json!({ "pedido": { "cliente": { "nome": "Ana" }, "itens": [{ "codigo": 7 }, { "codigo": 8, "qtd": 3 }] } }));
    assert_eq!((r.status, r.json()), (200, json!({ "cliente": { "nome": "Ana" }, "itens": [{ "codigo": 7, "qtd": 1 }, { "codigo": 8, "qtd": 3 }] })), "{}", r.body);
    // Cada campo é conferido, e o erro diz qual.
    for (body, field) in [
        (json!({ "pedido": { "itens": [] } }), "pedido.cliente"),
        (json!({ "pedido": { "cliente": {} } }), "pedido.cliente.nome"),
        (json!({ "pedido": { "cliente": { "nome": "x".repeat(21) } } }), "pedido.cliente.nome"),
        (json!({ "pedido": { "cliente": { "nome": "a" }, "itens": [{ "codigo": 1 }, { "codigo": "dois" }] } }), "pedido.itens[1].codigo"),
        (json!({ "pedido": { "cliente": { "nome": "a" }, "itens": [{ "codigo": 1, "qtd": 0 }] } }), "pedido.itens[0].qtd"),
        (json!({ "pedido": { "cliente": { "nome": "a" }, "itens": [5] } }), "pedido.itens[0]"),
    ] {
        let r = post(body.clone());
        assert_eq!(r.status, 400, "{body}: {}", r.body);
        assert!(r.json()["errors"].as_array().unwrap().iter().any(|e| e["field"] == field), "{field}: {}", r.body);
    }
    // No cadastro: só num objeto ou numa lista do corpo, e um campo não é arquivo.
    let route = |params: Value| model::Route { methods: aylis_api::ApiMethods::POST, method: model::ApiMethod::Post, params: serde_json::from_value(params).unwrap(), ..Default::default() };
    assert!(route(json!([{ "name": "a", "fields": [{ "name": "b" }] }])).checked_params("/x").is_err());
    assert!(route(json!([{ "name": "a", "place": "body", "kind": "object", "fields": [{ "name": "f", "kind": "file" }] }])).checked_params("/x").is_err());
    assert!(route(json!([{ "name": "a", "place": "body", "kind": "object", "fields": [{ "name": "b" }, { "name": "B" }] }])).checked_params("/x").is_err());
    // No OpenAPI, o formato com os campos.
    let modules = model::modules_in(&json!({ "aylis": 1, "root": form }));
    let doc = aylis_api::openapi::document(&model::ServerInfo::default(), &modules, &[], "http://127.0.0.1");
    let schema = &doc["paths"]["/x/pedir"]["post"]["requestBody"]["content"]["application/json"]["schema"]["properties"]["pedido"];
    assert_eq!(schema["properties"]["cliente"]["required"], json!(["nome"]), "{schema}");
    assert_eq!(schema["properties"]["itens"]["items"]["properties"]["qtd"]["default"], json!(1), "{schema}");
}

#[test]
fn the_rules_between_the_parameters() {
    let mut ui = new_ui();
    register_route(&mut ui, "dmApi.achar", |_, _| Ok(ApiResponse::json(&json!("ok"))));
    let params = json!([{ "name": "cpf" }, { "name": "cnpj" }, { "name": "nome" }, { "name": "nascimento", "kind": "date" }, { "name": "pagina", "kind": "integer", "default": "1" }, { "name": "tamanho", "kind": "integer" }]);
    let rules = json!([
        { "kind": "one_of", "params": "cpf; cnpj; nome+nascimento" },
        { "kind": "all_or_none", "params": "pagina;tamanho", "message": "pagina e tamanho andam juntos" }]);
    let form = json!({ "class": "DataModule", "name": "dmApi", "children": [
        { "class": "ApiServer", "name": "apiServer", "port": 0, "base_path": "/api", "log": false },
        { "class": "ApiModule", "name": "m", "path": "/x", "children": [{ "class": "ApiRoute", "name": "rotAchar", "path": "/achar", "handler": "achar", "access": "public", "params": params, "rules": rules }] }] });
    aylis_json::load(&mut ui, &json!({ "aylis": 1, "root": form }).to_string(), None).unwrap();
    let port = start(&mut ui).unwrap();
    for (query, status, message) in [
        ("cpf=1", 200, ""),
        ("nome=Ana&nascimento=2000-01-02", 200, ""),
        // O padrão da pagina não conta como enviado.
        ("cnpj=2&pagina=3&tamanho=10", 200, ""),
        ("", 400, "exatamente um de: cpf, cnpj, nome + nascimento"),
        ("cpf=1&cnpj=2", 400, "exatamente um de"),
        ("nome=Ana", 400, "nome, nascimento vão juntos"),
        ("cpf=1&pagina=2", 400, "pagina e tamanho andam juntos"),
    ] {
        let r = get(port, &format!("/x/achar?{query}"));
        assert_eq!(r.status, status, "{query}: {}", r.body);
        assert!(r.body.contains(message), "{query}: {}", r.body);
    }
    // No cadastro: os nomes são da rota, sem repetir, e há o que combinar.
    let route = |rules: Value| model::Route { params: serde_json::from_value(params.clone()).unwrap(), rules: serde_json::from_value(rules).unwrap(), ..Default::default() };
    let checked = |rules: Value| { let r = route(rules); let p = r.checked_params("/x").unwrap(); r.checked_rules(&p).map(|_| ()) };
    assert!(checked(json!([{ "kind": "any_of", "params": "cpf;cnpj" }])).is_ok());
    for (rules, part) in [
        (json!([{ "kind": "one_of", "params": "cpf;rg" }]), "não tem o parâmetro 'rg'"),
        (json!([{ "kind": "one_of", "params": "cpf" }]), "ao menos dois"),
        (json!([{ "kind": "one_of", "params": "cpf;cpf+nome" }]), "duas vezes"),
        (json!([{ "kind": "xor", "params": "cpf;cnpj" }]), "tipo desconhecido"),
    ] {
        let err = checked(rules).unwrap_err();
        assert!(err.contains(part), "{err}");
    }
    // Na documentação, a regra aparece na rota.
    let modules = model::modules_in(&json!({ "aylis": 1, "root": form }));
    let doc = aylis_api::openapi::document(&model::ServerInfo::default(), &modules, &[], "http://127.0.0.1");
    let text = doc["paths"]["/x/achar"]["get"]["description"].as_str().unwrap_or_default().to_string();
    assert!(text.contains("exatamente um de: cpf, cnpj, nome + nascimento") && text.contains("andam juntos"), "{text}");
}

/// Pedido de um app: o corpo em formulário (`x-www-form-urlencoded` e `multipart/form-data`)
/// chega aos parâmetros de corpo como o JSON, e o `place: form` lê o corpo quando há um e, sem
/// ele, a query: a mesma rota em GET e em POST, como o servidor antigo.
#[test]
fn a_form_body_and_the_form_place() {
    let mut ui = new_ui();
    register_route(&mut ui, "dmApi.pedir", |r, ctx| Ok(ApiResponse::json(&json!({ "via": ctx.method(), "codigo": r.required::<i64>("codigo")?, "nome": r.optional::<String>("nome")? }))));
    let route = |name: &str, path: &str, methods: Value, place: &str| json!({ "class": "ApiRoute", "name": name, "path": path, "methods": methods, "handler": "pedir", "access": "public",
        "params": [{ "name": "codigo", "place": place, "kind": "integer", "required": true }, { "name": "nome", "place": place }] });
    let form = json!({ "class": "DataModule", "name": "dmApi", "children": [
        { "class": "ApiServer", "name": "apiServer", "port": 0, "base_path": "/api", "log": false },
        { "class": "ApiModule", "name": "m", "path": "/x", "children": [route("rotCorpo", "/corpo", json!(["post"]), "body"), route("rotForm", "/form", json!(["get", "post"]), "form")] }] });
    aylis_json::load(&mut ui, &json!({ "aylis": 1, "root": form }).to_string(), None).unwrap();
    let port = start(&mut ui).unwrap();
    let urlencoded = [("Content-Type", "application/x-www-form-urlencoded")];
    let multipart = [("Content-Type", "multipart/form-data; boundary=XyZ")];
    let parts = "--XyZ\r\nContent-Disposition: form-data; name=\"codigo\"\r\n\r\n7\r\n--XyZ\r\nContent-Disposition: form-data; name=\"nome\"\r\n\r\nJo\u{e3}o\r\n--XyZ--\r\n";

    // O corpo em formulário vale para o `place: body`, como o JSON.
    assert_eq!(send(port, "POST", "/x/corpo", &urlencoded, "codigo=7&nome=Jo%C3%A3o+S").json(), json!({ "via": "POST", "codigo": 7, "nome": "João S" }));
    assert_eq!(send(port, "POST", "/x/corpo", &multipart, parts).json(), json!({ "via": "POST", "codigo": 7, "nome": "João" }));
    assert_eq!(send(port, "POST", "/x/corpo", &[], r#"{"codigo": 7}"#).json(), json!({ "via": "POST", "codigo": 7, "nome": null }));
    // O tipo errado no formulário: 400 com o campo, como no JSON.
    let r = send(port, "POST", "/x/corpo", &urlencoded, "codigo=sete");
    assert_eq!((r.status, r.json()["errors"][0]["field"].clone()), (400, json!("codigo")), "{}", r.body);
    // Outro tipo de corpo continua recusado.
    assert_eq!(send(port, "POST", "/x/corpo", &[("Content-Type", "text/plain")], "codigo=7").status, 415);

    // `place: form`: o corpo quando há um; sem ele, a query.
    assert_eq!(get(port, "/x/form?codigo=3&nome=Ana").json(), json!({ "via": "GET", "codigo": 3, "nome": "Ana" }));
    assert_eq!(send(port, "POST", "/x/form", &urlencoded, "codigo=4").json(), json!({ "via": "POST", "codigo": 4, "nome": null }));
    assert_eq!(send(port, "POST", "/x/form?codigo=9", &[], "").json(), json!({ "via": "POST", "codigo": 9, "nome": null }), "POST sem corpo lê a query");
    assert_eq!(get(port, "/x/form").status, 400, "o obrigatório falta nos dois");

    // No OpenAPI, o `form` aparece na query com a marca do lugar.
    let doc = aylis_api::openapi::document(&model::ServerInfo::default(), &model::modules_in(&json!({ "aylis": 1, "root": form })), &[], "http://127.0.0.1");
    let param = &doc["paths"]["/x/form"]["get"]["parameters"][0];
    assert_eq!((param["in"].clone(), param["x-aylis-place"].clone()), (json!("query"), json!("form")), "{param}");
}

/// Pedido de um app: o `on_error_response` escreve as respostas de erro do próprio Aylis (a
/// validação, o 401, o 404, o 405) e os `Err` dos handlers no formato do app, com o tipo e a regra
/// que falhou; se ele falhar, vai o `problem+json`. Sem ele, nada muda.
#[test]
fn the_error_responses_in_the_format_of_the_app() {
    let build = |server: Value| {
        let mut ui = new_ui();
        register_route(&mut ui, "dmApi.pedir", |r, _| Ok(ApiResponse::json(&json!(r.required::<i64>("codigo")?))));
        register_route(&mut ui, "dmApi.recusar", |_, _| Err(aylis_api::ApiError::conflict("já existe")));
        aylis_api::register_error_response(&mut ui, "dmApi.formatar", |e, ctx| {
            if ctx.query().contains("quebra") {
                return Err(aylis_api::ApiError::internal("o formato quebrou"));
            }
            let fields: Vec<Value> = e.fields.iter().map(|f| json!({ "campo": f.field, "regra": f.rule })).collect();
            let body = json!({ "erro": { "codigo": e.status, "tipo": e.kind(), "texto": e.message, "do_app": e.from_handler, "campos": fields } });
            Ok(ApiResponse::json(&body).with_status(if e.kind() == "validation" { 422 } else { e.status }).with_header("x-formato", "app"))
        });
        let mut api = json!({ "class": "ApiServer", "name": "apiServer", "port": 0, "base_path": "/api", "log": false });
        server.as_object().unwrap().iter().for_each(|(k, v)| api[k] = v.clone());
        let route = |name: &str, path: &str, handler: &str, access: &str| json!({ "class": "ApiRoute", "name": name, "path": path, "methods": ["post"], "handler": handler, "access": access,
            "params": [{ "name": "codigo", "place": "body", "kind": "integer", "required": true, "min": "1" }] });
        let form = json!({ "class": "DataModule", "name": "dmApi", "children": [api,
            { "class": "ApiModule", "name": "m", "path": "/x", "children": [route("rotPedir", "/pedir", "pedir", "public"), route("rotRecusar", "/recusar", "recusar", "public"), route("rotFechada", "/fechada", "pedir", "authenticated")] }] });
        aylis_json::load(&mut ui, &json!({ "aylis": 1, "root": form }).to_string(), None).unwrap();
        let port = start(&mut ui).unwrap();
        (ui, port)
    };
    let (_ui, port) = build(json!({ "on_error_response": "formatar" }));

    // A validação: o tipo, cada campo com a regra, e o status que o app escolheu.
    let r = send(port, "POST", "/x/pedir", &[], r#"{"codigo": 0}"#);
    assert_eq!(r.status, 422, "{}", r.body);
    assert_eq!(r.json()["erro"]["tipo"], "validation");
    assert_eq!(r.json()["erro"]["campos"], json!([{ "campo": "codigo", "regra": "min" }]));
    assert!(r.head.to_ascii_lowercase().contains("x-formato: app"), "{}", r.head);
    assert_eq!(send(port, "POST", "/x/pedir", &[], "{}").json()["erro"]["campos"][0]["regra"], "required");
    assert_eq!(send(port, "POST", "/x/pedir", &[], r#"{"codigo": "x"}"#).json()["erro"]["campos"][0]["regra"], "kind");
    // O 404, o 405 (com o Allow, que é do protocolo) e o 401 (com o WWW-Authenticate).
    assert_eq!(send(port, "POST", "/x/nada", &[], "").json()["erro"]["tipo"], "not_found");
    let r = send(port, "GET", "/x/pedir", &[], "");
    assert_eq!((r.status, r.json()["erro"]["tipo"].clone()), (405, json!("method_not_allowed")));
    assert!(r.head.to_ascii_lowercase().contains("allow: post"), "{}", r.head);
    let r = send(port, "POST", "/x/fechada", &[], r#"{"codigo": 1}"#);
    assert_eq!((r.status, r.json()["erro"]["tipo"].clone()), (401, json!("unauthorized")));
    assert!(r.head.to_ascii_lowercase().contains("www-authenticate"), "{}", r.head);
    // O Err do handler passa pelo mesmo formato, marcado como do app.
    let r = send(port, "POST", "/x/recusar", &[], r#"{"codigo": 1}"#);
    assert_eq!((r.status, r.json()["erro"]["do_app"].clone(), r.json()["erro"]["texto"].clone()), (409, json!(true), json!("já existe")));
    // O que dá certo não passa por ele.
    assert_eq!(send(port, "POST", "/x/pedir", &[], r#"{"codigo": 5}"#).json(), json!(5));
    // Se o formato falha, vai o problem+json.
    let r = send(port, "POST", "/x/pedir?quebra=1", &[], r#"{"codigo": 0}"#);
    assert_eq!(r.status, 400);
    assert!(r.head.to_ascii_lowercase().contains("application/problem+json"), "{}", r.head);
    assert_eq!(r.json()["errors"][0]["field"], "codigo");

    // Sem ele, o problem+json de sempre.
    let (_ui, port) = build(json!({}));
    let r = send(port, "POST", "/x/pedir", &[], r#"{"codigo": 0}"#);
    assert_eq!((r.status, r.json()["errors"][0]["field"].clone()), (400, json!("codigo")));
    assert!(r.head.to_ascii_lowercase().contains("application/problem+json"));

    // O nome que não existe no código não liga o servidor.
    let mut ui = new_ui();
    let form = json!({ "class": "DataModule", "name": "dmApi", "children": [{ "class": "ApiServer", "name": "apiServer", "port": 0, "log": false, "on_error_response": "sumiu" }] });
    aylis_json::load(&mut ui, &json!({ "aylis": 1, "root": form }).to_string(), None).unwrap();
    assert!(start(&mut ui).unwrap_err().contains("on_error_response"));

    // No OpenAPI, o error_schema no lugar do problem+json.
    let server = model::ServerInfo { error_schema: r#"{"type": "object", "properties": {"erro": {"type": "object"}}}"#.into(), ..Default::default() };
    let modules = model::modules_in(&json!({ "aylis": 1, "root": { "class": "DataModule", "name": "dm", "children": [{ "class": "ApiModule", "name": "m", "path": "/x", "children": [{ "class": "ApiRoute", "name": "r", "path": "/a", "handler": "a", "access": "public", "params": [{ "name": "q" }] }] }] } }));
    let doc = aylis_api::openapi::document(&server, &modules, &[], "");
    assert!(doc["components"]["schemas"]["Problem"]["properties"]["erro"].is_object(), "{doc}");
    assert!(doc["paths"]["/x/a"]["get"]["responses"]["400"]["content"]["application/json"].is_object(), "{doc}");
    assert!(model::check_server(&model::ServerInfo { error_schema: "nada".into(), ..Default::default() }).iter().any(|p| p.message.contains("error_schema")));
}
