//! Cadastra as rotas de uma documentação OpenAPI 3 num projeto de API: um DataModule com um
//! `ApiModule` por grupo, cada rota com os parâmetros, as respostas e a descrição. O código continua
//! do usuário: cada handler nasce vazio, como o de uma rota nova.

use std::path::Path;

use aylis_api::model::{self, ApiParam, ApiReply, Module, Route};
use serde_json::{Map, Value, json};

use crate::Project;
use crate::apiclient::{Types, is_form, is_json, kind_of, one_line, read_source, snake, unique};
use crate::bindings::pascal;
use crate::new_project::add_children;

/// O que a importação fez.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Imported {
    /// Os DataModules criados.
    pub forms: Vec<String>,
    pub routes: usize,
    /// O que ficou de fora ou pede uma conferência, com o motivo.
    pub notes: Vec<String>,
}

/// Um DataModule a criar.
struct Planned {
    form: String,
    module: Value,
}

/// Importa a documentação (um OpenAPI 3 em JSON) para o projeto, que precisa já ter um `ApiServer`.
/// Grava os forms, o `.aylisproj` e o código gerado.
pub fn import(project: &mut Project, source: &Path) -> Result<Imported, String> {
    let server = crate::apigen::layouts(project).iter().find_map(|(_, l)| model::server_in(l)).ok_or_else(|| format!("{} não tem uma API (um ApiServer)", project.name))?;
    let document = read_source(source)?;
    let existing = crate::apigen::modules(project);
    let taken: Vec<String> = project.forms.iter().map(|f| f.name.clone()).collect();
    let (planned, done) = plan(&document, &server.base_path, &existing, taken);
    if planned.is_empty() {
        return Err(std::iter::once("nenhuma rota para importar".to_string()).chain(done.notes).collect::<Vec<_>>().join("\n"));
    }
    for p in planned {
        project.add_data_module(&p.form)?;
        add_children(project, &p.form, vec![p.module])?;
        project.refresh_form(&p.form);
    }
    project.save()?;
    crate::codegen::generate(project)?;
    Ok(done)
}

/// Uma operação lida, com o caminho já sem a base da API.
struct Found<'a> {
    path: String,
    method: &'static str,
    item: &'a Value,
    operation: &'a Value,
}

fn plan(document: &Value, base: &str, existing: &[Module], mut taken: Vec<String>) -> (Vec<Planned>, Imported) {
    let mut done = Imported::default();
    let base = model::join_path(&[base]);
    let base = base.trim_end_matches('/');
    let types = Types::new(document);
    let mut grouped: Vec<(String, Vec<Found<'_>>)> = Vec::new();
    for (path, item) in document["paths"].as_object().into_iter().flatten() {
        for (key, operation) in item.as_object().into_iter().flatten().filter(|(_, o)| o.is_object()) {
            let Some(method) = ["get", "post", "put", "patch", "delete"].into_iter().find(|m| m == key) else {
                done.notes.push(format!("{} {path}: este método fica de fora", key.to_uppercase()));
                continue;
            };
            let inside = path.strip_prefix(base).filter(|r| r.is_empty() || r.starts_with('/')).unwrap_or(path);
            let tag = operation["tags"][0].as_str().unwrap_or("API").to_string();
            let found = Found { path: inside.to_string(), method, item, operation };
            match grouped.iter_mut().find(|(t, _)| *t == tag) {
                Some((_, list)) => list.push(found),
                None => grouped.push((tag, vec![found])),
            }
        }
    }
    // As rotas que o projeto já tem: importar de novo só traz as novas.
    let same = |path: &str| path.split('/').filter(|p| !p.is_empty()).map(|p| if p.starts_with('{') { "{}" } else { p }).collect::<Vec<_>>().join("/");
    let mut known: Vec<(String, String)> = existing.iter().flat_map(|m| m.routes.iter().map(|r| (aylis_core::PropEnum::name(r.method).to_string(), same(&m.full_path("", r))))).collect();
    let secure = document["security"].as_array();
    let (mut unsaid, mut planned) = (0, Vec::new());
    for (title, list) in grouped {
        let common = common_path(&list);
        let mut routes = Vec::new();
        let (mut handlers, mut names) = (Vec::new(), Vec::new());
        for found in &list {
            let at = format!("{} {}", found.method.to_uppercase(), found.path);
            let key = (found.method.to_string(), same(&found.path));
            if known.contains(&key) {
                done.notes.push(format!("{at}: o projeto já tem esta rota"));
                continue;
            }
            if let Err(e) = model::path_params(&found.path) {
                done.notes.push(format!("{at}: {e}"));
                continue;
            }
            let security = found.operation["security"].as_array().or(secure);
            // Só o que a documentação diz ser aberto nasce aberto (a do Aylis diz assim: sem `security`).
            let ours = security.is_none() && found.operation["x-aylis-handler"].is_string();
            let public = ours || security.is_some_and(|s| s.is_empty() || s.iter().any(|r| r.as_object().is_some_and(Map::is_empty)));
            unsaid += usize::from(security.is_none() && !ours);
            let handler = unique(function_name(found), &mut handlers);
            let mut node = read_route(&types, found, &at, &mut done.notes);
            node["name"] = unique(format!("rot{}", pascal(&handler)), &mut names).into();
            node["handler"] = handler.into();
            node["methods"] = serde_json::json!([found.method]);
            node["path"] = found.path[common.len()..].into();
            if public {
                node["access"] = "public".into();
            } else {
                let scopes: Vec<&str> = security.into_iter().flatten().take(1).flat_map(|r| r.as_object().into_iter().flat_map(Map::values)).filter_map(Value::as_array).flatten().filter_map(Value::as_str).collect();
                if !scopes.is_empty() {
                    node["permission"] = scopes.join(";").into();
                }
            }
            known.push(key);
            routes.push(node);
        }
        if routes.is_empty() {
            continue;
        }
        done.routes += routes.len();
        let name = pascal(&snake(&title));
        let form = std::iter::once(format!("dm{name}")).chain((2..).map(|n| format!("dm{name}{n}"))).find(|f| !taken.iter().any(|t| t.eq_ignore_ascii_case(f))).unwrap_or_default();
        taken.push(form.clone());
        let mut module = json!({ "class": "ApiModule", "name": format!("mod{name}"), "title": one_line(&title), "children": routes });
        if !common.is_empty() {
            module["path"] = common.into();
        }
        let about = document["tags"].as_array().into_iter().flatten().find(|t| t["name"] == title.as_str()).and_then(|t| t["description"].as_str());
        if let Some(about) = about.filter(|t| !t.trim().is_empty()) {
            module["description"] = about.trim().into();
        }
        done.forms.push(form.clone());
        planned.push(Planned { form, module });
    }
    if unsaid > 0 {
        done.notes.push(format!("{unsaid} rota(s) sem dizer quem pode chamar: ficaram só para quem entrou (access)"));
    }
    let address = document["servers"][0]["url"].as_str().unwrap_or_default();
    let address = address.split_once("://").map_or(address, |(_, rest)| rest.find('/').map_or("", |i| &rest[i..])).trim_end_matches('/');
    if !address.is_empty() && address != base {
        done.notes.push(format!("a documentação atende em {address}: para os mesmos endereços, ponha-o no base_path do ApiServer"));
    }
    (planned, done)
}

/// O começo do caminho que todas as rotas do grupo têm, sem parâmetros: o do módulo.
fn common_path(list: &[Found<'_>]) -> String {
    let parts = |path: &str| path.split('/').filter(|p| !p.is_empty()).take_while(|p| !p.starts_with('{')).map(str::to_string).collect::<Vec<_>>();
    let mut common = list.first().map(|f| parts(&f.path)).unwrap_or_default();
    for found in list {
        let own = parts(&found.path);
        common.truncate(common.iter().zip(&own).take_while(|(a, b)| a == b).count());
    }
    let text: String = common.iter().map(|p| format!("/{p}")).collect();
    // Com uma barra a mais no meio, o corte não bateria.
    if list.iter().all(|f| f.path.starts_with(&text)) { text } else { String::new() }
}

/// O nome da função: o do Aylis, o `operationId` ou o método com o caminho.
fn function_name(found: &Found<'_>) -> String {
    let own = found.operation["x-aylis-handler"].as_str().or(found.operation["operationId"].as_str());
    let name = own.map_or_else(|| snake(&format!("{} {}", found.method, found.path)), snake);
    if crate::bindings::rust_ident(&name) == name && name != "self" { name } else { format!("{name}_rota") }
}

fn texts(value: &Value) -> String {
    value.as_str().unwrap_or_default().trim().to_string()
}

fn read_route(types: &Types<'_>, found: &Found<'_>, at: &str, notes: &mut Vec<String>) -> Value {
    let operation = found.operation;
    let mut out = json!({ "class": "ApiRoute" });
    for (name, value) in [("summary", one_line(&texts(&operation["summary"]))), ("description", texts(&operation["description"]))] {
        if !value.is_empty() {
            out[name] = value.into();
        }
    }
    if operation["deprecated"] == true {
        out["deprecated"] = true.into();
    }
    if let Some(kind @ ("websocket" | "events")) = operation["x-aylis-kind"].as_str() {
        out["kind"] = kind.into();
    }
    let mut asked: Vec<ApiParam> = Vec::new();
    let own: Vec<Value> = list_of(&operation["parameters"]).map(|p| types.resolve(p)).collect();
    let shared: Vec<Value> = list_of(&found.item["parameters"]).map(|p| types.resolve(p)).filter(|p| !own.iter().any(|o| o["name"] == p["name"] && o["in"] == p["in"])).collect();
    for p in shared.iter().chain(&own) {
        let (name, place) = (texts(&p["name"]), texts(&p["in"]));
        // Estes a documentação manda ignorar: quem cuida deles é o servidor.
        let ours = ["accept", "content-type", "authorization", "idempotency-key"].contains(&name.to_lowercase().as_str());
        if place == "cookie" {
            notes.push(format!("{at}: o cookie {name} fica de fora"));
        } else if !(place == "header" && ours) {
            asked.push(read_param(types, &name, &place, &p["schema"], p["required"] == true, &texts(&p["description"])));
        }
    }
    let body = types.resolve(&operation["requestBody"]);
    let content = body["content"].as_object();
    if let Some((kind, content)) = content.and_then(|c| c.iter().find(|(k, _)| is_json(k)).or_else(|| c.iter().find(|(k, _)| is_form(k))).or_else(|| c.iter().next())) {
        let fields = types.fields(&content["schema"]);
        if !is_json(kind) && !is_form(kind) {
            out["stream_body"] = true.into();
        } else if fields.is_empty() {
            notes.push(format!("{at}: o corpo não é um objeto com campos; leia-o inteiro no handler"));
        }
        for (name, schema, required) in fields.into_iter().filter(|_| is_json(kind) || is_form(kind)) {
            asked.push(read_param(types, &name, "body", &schema, required, &texts(&types.resolve(&schema)["description"])));
        }
    }
    let mut route = Route { method: aylis_core::PropEnum::from_name(found.method).unwrap_or_default(), ..Default::default() };
    for param in asked {
        let name = param.name.clone();
        let plain = ApiParam { default: String::new(), min: String::new(), max: String::new(), values: String::new(), ..param.clone() };
        // O que o cadastro não aceita sai: primeiro os limites e o padrão, depois o parâmetro.
        let mut error = String::new();
        let mut kept = false;
        for (i, option) in [param, plain].into_iter().enumerate() {
            route.params.push(option);
            match route.checked_params(&found.path) {
                Ok(_) => {
                    if i > 0 {
                        notes.push(format!("{at}: {error} (o limite e o padrão ficaram de fora)"));
                    }
                    kept = true;
                    break;
                }
                Err(e) => {
                    route.params.pop();
                    error = e;
                }
            }
        }
        if !kept {
            notes.push(format!("{at}: o parâmetro {name} ficou de fora: {error}"));
        }
    }
    if !route.params.is_empty() {
        out["params"] = compact(&route.params);
    }
    let replies: Vec<ApiReply> = operation["responses"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(status, r)| {
            let r = types.resolve(r);
            let problem = r["content"].as_object().is_some_and(|c| c.keys().any(|k| k.contains("problem+json")));
            // Os erros do próprio servidor ele já documenta.
            let status = status.parse().ok().filter(|_| !problem)?;
            Some(ApiReply { status, description: texts(&r["description"]), example: example_of(types, &r) })
        })
        .collect();
    if !replies.is_empty() {
        out["replies"] = compact(&replies);
    }
    out
}

fn list_of(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

/// A lista sem os campos vazios, como a IDE a grava.
fn compact<T: serde::Serialize>(list: &[T]) -> Value {
    let mut value = serde_json::to_value(list).unwrap_or_default();
    for item in value.as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
        item.retain(|_, v| *v != "" && *v != false);
    }
    value
}

fn read_param(types: &Types<'_>, name: &str, place: &str, schema: &Value, required: bool, about: &str) -> ApiParam {
    let schema = types.resolve(schema);
    let items = types.resolve(&schema["items"]);
    let is_file = |s: &Value| s["format"] == "binary" || (s["contentMediaType"].is_string() && s["contentEncoding"].is_null());
    let (kind, limits) = match kind_of(&schema) {
        "string" if is_file(&schema) && place == "body" => ("file", ["", ""]),
        "string" if schema["format"] == "date" => ("date", ["", ""]),
        "string" => ("text", ["minLength", "maxLength"]),
        "integer" => ("integer", ["minimum", "maximum"]),
        "number" => ("number", ["minimum", "maximum"]),
        "boolean" => ("boolean", ["", ""]),
        "array" if is_file(&items) && place == "body" => ("files", ["minItems", "maxItems"]),
        "array" if matches!(place, "query" | "body") => ("list", ["minItems", "maxItems"]),
        _ if place == "body" => ("object", ["", ""]),
        _ => ("text", ["", ""]),
    };
    let plain = |v: &Value| match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let choices = if kind == "list" { &items["enum"] } else { &schema["enum"] };
    let values: Vec<String> = list_of(choices).filter(|v| !v.is_null()).map(plain).collect();
    let values = if values.iter().any(|v| v.contains(';')) { String::new() } else { values.join(";") };
    ApiParam {
        name: name.to_string(),
        place: if place == "path" || (place == "query" && !kind.starts_with("file")) { String::new() } else { place.to_string() },
        kind: if kind == "text" { String::new() } else { kind.to_string() },
        required: required && place != "path",
        default: plain(&schema["default"]),
        min: plain(&schema[limits[0]]),
        max: plain(&schema[limits[1]]),
        values,
        description: about.to_string(),
        ..Default::default()
    }
}

/// Um corpo de exemplo da resposta: o da documentação ou um montado pelo formato.
fn example_of(types: &Types<'_>, reply: &Value) -> String {
    let Some((_, content)) = reply["content"].as_object().and_then(|c| c.iter().find(|(k, _)| is_json(k))) else { return String::new() };
    let given = [&content["example"], &types.resolve(&content["schema"])["example"]].into_iter().find(|v| !v.is_null()).cloned();
    let given = given.or_else(|| content["examples"].as_object()?.values().next().map(|e| types.resolve(e)["value"].clone()).filter(|v| !v.is_null()));
    let value = given.unwrap_or_else(|| sample(types, &content["schema"], 0));
    if value.is_null() { String::new() } else { serde_json::to_string(&value).unwrap_or_default() }
}

fn sample(types: &Types<'_>, schema: &Value, depth: usize) -> Value {
    let schema = types.resolve(schema);
    for own in [&schema["example"], &schema["default"], &schema["enum"][0]] {
        if !own.is_null() {
            return own.clone();
        }
    }
    // Um tipo que aponta para ele mesmo não tem fim.
    if depth > 4 {
        return Value::Null;
    }
    match kind_of(&schema) {
        "string" => match schema["format"].as_str() {
            Some("date") => json!("2026-01-31"),
            Some("date-time") => json!("2026-01-31T10:30:00Z"),
            _ => json!("texto"),
        },
        "integer" => json!(1),
        "number" => json!(1.5),
        "boolean" => json!(true),
        "array" => json!([sample(types, &schema["items"], depth + 1)]),
        _ => {
            let fields: Map<String, Value> = types.fields(&schema).into_iter().map(|(name, s, _)| { let v = sample(types, &s, depth + 1); (name, v) }).collect();
            if fields.is_empty() { Value::Null } else { fields.into() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::new_project::{NewProjectOptions, create_with};
    use crate::{Language, ProjectKind};

    /// Uma documentação de fora vira rotas que o cadastro aceita; a do próprio Aylis volta igual.
    #[test]
    fn a_document_becomes_modules_and_routes() {
        let dir = std::env::temp_dir().join(format!("aylis-api-import-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let options = NewProjectOptions { kind: ProjectKind::Service, template: crate::new_project::API_TEMPLATE.into(), ..Default::default() };
        let mut project = create_with(&dir, "Loja", Language::Rust, &options).unwrap();
        let file = dir.join("pets.json");
        let pet = json!({ "type": "object", "required": ["nome"], "properties": { "id": { "type": "integer" }, "nome": { "type": "string", "maxLength": 60 }, "especie": { "type": "string", "enum": ["gato", "cao"] }, "filhos": { "type": "array", "items": { "$ref": "#/components/schemas/Pet" } } } });
        let document = json!({ "openapi": "3.0.3", "info": { "title": "Pets", "version": "1" }, "servers": [{ "url": "https://pets.exemplo.com/v1" }],
            "tags": [{ "name": "Animais de estimação", "description": "Os bichos" }], "components": { "schemas": { "Pet": pet } }, "security": [{ "oauth": ["pets.ler", "pets.gravar"] }],
            "paths": {
                "/pets": {
                    "get": { "tags": ["Animais de estimação"], "operationId": "listPets", "summary": "Lista", "security": [], "parameters": [
                        { "name": "limit", "in": "query", "schema": { "type": "integer", "minimum": 1, "maximum": 50, "default": 20 } },
                        { "name": "tag", "in": "query", "schema": { "type": "array", "items": { "type": "string" } } },
                        { "name": "filter[nome]", "in": "query", "schema": { "type": "string" } },
                        { "name": "Accept", "in": "header", "schema": { "type": "string" } }],
                        "responses": { "200": { "description": "A lista", "content": { "application/json": { "schema": { "type": "array", "items": { "$ref": "#/components/schemas/Pet" } } } } }, "default": { "description": "Erro" } } },
                    "post": { "tags": ["Animais de estimação"], "operationId": "new", "requestBody": { "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Pet" } } } }, "responses": { "201": { "description": "Criado" } } },
                    "options": { "responses": {} } },
                "/pets/{petId}/foto": {
                    "parameters": [{ "name": "petId", "in": "path", "required": true, "schema": { "type": "integer" } }],
                    "put": { "tags": ["Animais de estimação"], "requestBody": { "content": { "image/png": {} } }, "responses": {} } },
                "/pets/{id}.json": { "get": { "responses": {} } } } });
        std::fs::write(&file, document.to_string()).unwrap();
        let done = import(&mut project, &file).unwrap();
        assert_eq!((done.forms.as_slice(), done.routes), (["dmAnimaisDeEstimacao".to_string()].as_slice(), 3), "{done:?}");
        for part in ["OPTIONS", "{id}.json", "/v1"] {
            assert!(done.notes.iter().any(|n| n.contains(part)), "{part}: {:?}", done.notes);
        }
        let project = Project::open(&project.path).unwrap();
        let modules = crate::apigen::modules(&project);
        let m = modules.iter().find(|m| m.form == "dmAnimaisDeEstimacao").unwrap();
        assert_eq!((m.path.as_str(), m.title.as_str(), m.description.as_str()), ("/pets", "Animais de estimação", "Os bichos"));
        let [list, create, photo] = m.routes.as_slice() else { panic!("{:?}", m.routes) };
        assert_eq!((list.handler.as_str(), list.access, list.params.len(), list.params[0].default.as_str()), ("list_pets", aylis_api::ApiAccess::Public, 3, "20"));
        // O nome com colchetes entra como veio (o campo no código é filter_nome).
        assert_eq!((list.params[2].name.as_str(), aylis_api::model::field_of(&list.params[2].name)), ("filter[nome]", "filter_nome".to_string()));
        assert!(list.replies.len() == 1 && list.replies[0].example.contains("\"especie\":\"gato\""), "{:?}", list.replies);
        assert_eq!((create.access, create.permission.as_str(), create.params.len(), create.params[1].required), (aylis_api::ApiAccess::Authenticated, "pets.ler;pets.gravar", 4, true));
        assert_eq!((photo.path.as_str(), photo.stream_body), ("/{petId}/foto", true));
        let issues: Vec<_> = crate::check::project(&project, None, false).into_iter().filter(|i| i.error).collect();
        assert!(issues.is_empty(), "{issues:?}");
        let source = std::fs::read_to_string(project.dir().join(format!("rust/src/{}.rs", project.form("dmAnimaisDeEstimacao").unwrap().file.trim_end_matches(".json")))).unwrap();
        assert!(source.contains("pub fn list_pets("), "{source}");

        // A documentação do projeto, noutro: as mesmas rotas. De novo no mesmo: nada a trazer.
        let own = dir.join("loja.json");
        std::fs::write(&own, crate::apiclient::document_of(&project).unwrap().to_string()).unwrap();
        let mut other = create_with(&dir, "Outra", Language::Rust, &options).unwrap();
        let done = import(&mut other, &own).unwrap();
        assert_eq!(done.routes, 3, "a de status já existia: {done:?}");
        let again = crate::apigen::modules(&other);
        let copy = again.iter().find(|m| m.form == "dmAnimaisDeEstimacao").unwrap();
        for (a, b) in m.routes.iter().zip(&copy.routes) {
            assert_eq!((&a.handler, &a.path, &a.params, a.access, a.stream_body), (&b.handler, &b.path, &b.params, b.access, b.stream_body));
        }
        assert!(import(&mut other, &own).unwrap_err().contains("já tem"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
