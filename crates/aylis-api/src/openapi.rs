//! A documentação da API a partir do cadastro das rotas: o OpenAPI 3.0 (o formato do Swagger, do
//! Postman e dos geradores de cliente) e a página para ler e testar.
//!
//! Não depende do servidor: a IDE e o `aylis-tool` fazem o mesmo sem executar o programa.

use aylis_core::messages::{t, tf};
use aylis_core::{Date, PropEnum};
use serde_json::{Map, Value, json};

use crate::model::{self, ApiAccess, ApiAuth, ApiRepeat, ApiRouteKind, Module, Param, ParamPlace, ParamType, Provider, Route, ServerInfo};

const PAGE: &str = include_str!("../resources/docs.html");

/// O documento OpenAPI das rotas ligadas. `origin` é onde a API atende (`https://api.loja.com`);
/// vazio: no mesmo endereço do documento.
pub fn document(server: &ServerInfo, modules: &[Module], providers: &[Provider], origin: &str) -> Value {
    let mut paths = Map::new();
    let mut tags = Vec::new();
    let mut protected = false;
    let schemes = schemes(server, providers);
    let security: Vec<Value> = schemes.keys().map(|name| json!({ name: [] })).collect();
    for m in modules.iter().filter(|m| m.enabled && m.routes.iter().any(|r| r.enabled)) {
        let mut tag = json!({ "name": m.label() });
        if !m.description.trim().is_empty() {
            tag["description"] = m.description.trim().into();
        }
        if !tags.iter().any(|t: &Value| t["name"] == tag["name"]) {
            tags.push(tag);
        }
        for r in m.routes.iter().filter(|r| r.enabled) {
            let path = m.full_path(&server.base_path, r);
            // A rota com erro no cadastro não entra: a conferência o mostra.
            let Ok(params) = r.checked_params(&path) else { continue };
            let mut operation = operation(m, r, &params);
            if r.access == ApiAccess::Authenticated {
                protected = true;
                operation["security"] = security.clone().into();
            }
            paths.entry(path).or_insert_with(|| json!({}))[r.method.name()] = operation;
        }
    }
    let title = [server.title.trim(), server.name.trim(), "API"].into_iter().find(|t| !t.is_empty()).unwrap_or_default();
    let version = if server.version.trim().is_empty() { "1.0.0" } else { server.version.trim() };
    let mut info = json!({ "title": title, "version": version });
    if !server.description.trim().is_empty() {
        info["description"] = server.description.trim().into();
    }
    let mut out = json!({
        "openapi": "3.0.3",
        "info": info,
        "servers": [{ "url": if origin.is_empty() { "/" } else { origin } }],
        "tags": tags,
        "paths": paths,
        "components": { "schemas": { "Problem": problem_schema() } },
    });
    if protected && !schemes.is_empty() {
        out["components"]["securitySchemes"] = schemes.into();
    }
    // Os erros no formato do app (`on_error_response`): o schema dele, como `application/json`.
    if let Ok(custom @ Value::Object(_)) = serde_json::from_str::<Value>(server.error_schema.trim()) {
        out["components"]["schemas"]["Problem"] = custom;
        if let Some(paths) = out["paths"].as_object_mut() {
            for reply in paths.values_mut().filter_map(Value::as_object_mut).flat_map(|ops| ops.values_mut()).filter_map(|op| op["responses"].as_object_mut()).flat_map(|r| r.values_mut()) {
                if let Some(content) = reply["content"].as_object_mut()
                    && let Some(schema) = content.remove("application/problem+json")
                {
                    content.insert("application/json".into(), schema);
                }
            }
        }
    }
    out
}

/// Os jeitos de se identificar, um por modo do servidor e um por provedor.
fn schemes(server: &ServerInfo, providers: &[Provider]) -> Map<String, Value> {
    let mut out = Map::new();
    for mode in server.auth.modes() {
        let scheme = match mode {
            ApiAuth::Jwt => json!({ "type": "http", "scheme": "bearer", "bearerFormat": "JWT" }),
            ApiAuth::ApiKey => json!({ "type": "apiKey", "in": "header", "name": server.api_key_header }),
            ApiAuth::Basic => json!({ "type": "http", "scheme": "basic" }),
            ApiAuth::Custom => json!({ "type": "apiKey", "in": "header", "name": "Authorization" }),
        };
        out.insert(mode.name().to_string(), scheme);
    }
    for p in providers.iter().filter(|p| p.enabled) {
        let url = format!("{}/.well-known/openid-configuration", p.issuer.trim().trim_end_matches('/'));
        out.insert(p.name.clone(), json!({ "type": "openIdConnect", "openIdConnectUrl": url }));
    }
    out
}

fn operation(m: &Module, r: &Route, params: &[Param]) -> Value {
    // Uma rota com vários métodos: a operação do primeiro tem o nome dela; as outras, o método junto
    // (os geradores de cliente usam o nome, e ele não se repete).
    let extra = if r.methods.methods().len() > 1 && r.method != r.methods.first() { format!("_{}", r.method.name()) } else { String::new() };
    let mut out = json!({ "tags": [m.label()], "operationId": format!("{}_{}{extra}", m.form, if r.table.is_some() { &r.handler } else { &r.name }), "responses": responses(r, params) });
    if !r.summary.trim().is_empty() {
        out["summary"] = r.summary.trim().into();
    }
    let notes = notes(r, params);
    let text = [r.description.trim(), notes.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n");
    if !text.is_empty() {
        out["description"] = text.into();
    }
    if r.deprecated {
        out["deprecated"] = true.into();
    }
    // O nome da função no cliente gerado.
    if model::is_identifier(&r.handler) {
        out["x-aylis-handler"] = format!("{}{extra}", r.handler).into();
    }
    // O OpenAPI não descreve uma conexão que fica aberta: a página sabe por aqui.
    if r.kind.is_live() {
        out["x-aylis-kind"] = r.kind.name().into();
    }
    let mut listed: Vec<Value> = params
        .iter()
        .filter(|p| p.place != ParamPlace::Body)
        .map(|p| {
            // O `form` vai como query (o OpenAPI não tem "corpo ou query"); a descrição diz.
            let place = if p.place == ParamPlace::Form { "query" } else { p.place.name() };
            let mut v = json!({ "name": p.name, "in": place, "required": p.required, "schema": schema(p) });
            if p.place == ParamPlace::Form {
                v["x-aylis-place"] = "form".into();
            }
            if !p.description.is_empty() {
                v["description"] = p.description.clone().into();
            }
            v
        })
        .collect();
    if matches!(r.repeat, ApiRepeat::Key | ApiRepeat::KeyRequired) {
        listed.push(json!({
            "name": "Idempotency-Key", "in": "header", "required": r.repeat == ApiRepeat::KeyRequired, "schema": { "type": "string", "maxLength": 255 },
            "description": t("Um código seu para este pedido: repetido com o mesmo código, ele não é feito de novo"),
        }));
    }
    if !listed.is_empty() {
        out["parameters"] = listed.into();
    }
    let body: Vec<&Param> = params.iter().filter(|p| p.place == ParamPlace::Body).collect();
    if r.stream_body {
        out["requestBody"] = json!({ "required": true, "content": { "application/octet-stream": { "schema": { "type": "string", "format": "binary" } } } });
    } else if !body.is_empty() {
        let required: Vec<&str> = body.iter().filter(|p| p.required).map(|p| p.name.as_str()).collect();
        let mut fields = Map::new();
        for p in &body {
            let mut s = schema(p);
            let about = [p.description.clone(), file_rules(p)].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n");
            if !about.is_empty() {
                s["description"] = about.into();
            }
            fields.insert(p.name.clone(), s);
        }
        let mut shape = json!({ "type": "object", "properties": fields });
        if !required.is_empty() {
            // Uma lista vazia não vale no OpenAPI 3.0.
            shape["required"] = required.clone().into();
        }
        if body.iter().any(|p| p.kind.is_file()) {
            out["requestBody"] = json!({ "required": !required.is_empty(), "content": { "multipart/form-data": { "schema": shape } } });
            return out;
        }
        let example: Map<String, Value> = body.iter().map(|p| (p.name.clone(), example(p))).collect();
        out["requestBody"] = json!({ "required": !required.is_empty(), "content": { "application/json": { "schema": shape, "example": example } } });
    }
    out
}

/// O que um campo de arquivo aceita, que o OpenAPI não tem como dizer.
fn file_rules(p: &Param) -> String {
    let mut out = Vec::new();
    if p.kind.is_file() && !p.values.is_empty() {
        out.push(tf("Extensões: {0}", &[&p.values.join(", ")]));
    }
    if let Some(max) = p.max.filter(|_| p.kind == ParamType::File) {
        out.push(tf("Até {0} bytes", &[&max]));
    }
    // Os dois espaços: a quebra de linha do Markdown.
    out.join("  \n")
}

/// O que o cadastro diz da rota e não tem lugar no OpenAPI.
/// O texto de uma regra entre os parâmetros, na língua de quem lê (a documentação e o 400).
pub(crate) fn rule_text(r: &model::Rule) -> String {
    let names = r.names();
    match r.kind {
        model::ApiRuleKind::OneOf => tf("exatamente um de: {0}", &[&names]),
        model::ApiRuleKind::AnyOf => tf("ao menos um de: {0}", &[&names]),
        model::ApiRuleKind::Exclusive => tf("no máximo um de: {0}", &[&names]),
        model::ApiRuleKind::AllOrNone => tf("todos ou nenhum de: {0}", &[&names]),
    }
}

fn notes(r: &Route, params: &[Param]) -> String {
    let mut out = Vec::new();
    match r.kind {
        ApiRouteKind::Request => {}
        ApiRouteKind::WebSocket => out.push(t("Um WebSocket (ws:// ou wss://): a conexão fica aberta, com mensagens nos dois sentidos")),
        ApiRouteKind::Events => out.push(t("Eventos (SSE): a conexão fica aberta, e o servidor manda cada aviso na hora")),
    }
    let permissions = r.permissions();
    if r.access == ApiAccess::Authenticated && !permissions.is_empty() {
        out.push(tf("Permissão: {0}", &[&permissions.join(", ")]));
    }
    if r.rate_limit > 0 {
        out.push(tf("Até {0} pedidos por minuto", &[&r.rate_limit]));
    }
    if r.max_concurrent > 0 {
        out.push(tf("Até {0} pedidos ao mesmo tempo", &[&r.max_concurrent]));
    }
    if !r.lock_by.trim().is_empty() {
        out.push(tf("Um pedido por vez para o mesmo valor: {0}", &[&r.lock_by.trim()]));
    }
    if r.cache_time > 0 {
        out.push(tf("A resposta pode ter até {0} segundos", &[&(f64::from(r.cache_time.saturating_add(r.cache_browser)) / 1000.0)]));
    }
    // As regras entre os parâmetros (o OpenAPI 3.0 não as descreve nos parâmetros).
    for rule in r.checked_rules(params).unwrap_or_default() {
        let text = if rule.message.trim().is_empty() { rule_text(&rule) } else { format!("{} ({})", rule_text(&rule), rule.message.trim()) };
        out.push(tf("Regra: {0}", &[&text]));
    }
    // Os dois espaços: a quebra de linha do Markdown.
    out.join("  \n")
}

/// As respostas descritas na rota e as que o próprio servidor dá.
fn responses(r: &Route, params: &[Param]) -> Value {
    let mut out = Map::new();
    for reply in &r.replies {
        let description = if reply.description.trim().is_empty() { status_text(reply.status) } else { reply.description.trim().to_string() };
        let mut v = json!({ "description": description });
        let example = reply.example.trim();
        if !example.is_empty() {
            v["content"] = match serde_json::from_str::<Value>(example) {
                Ok(json) => json!({ "application/json": { "schema": shape(&json), "example": json } }),
                Err(_) => json!({ "text/plain": { "schema": { "type": "string" }, "example": example } }),
            };
        }
        out.insert(reply.status.to_string(), v);
    }
    if !out.keys().any(|s| s.starts_with('2') || s.starts_with('3')) {
        let (status, mut v) = if r.kind == ApiRouteKind::WebSocket { (101, json!({})) } else { (200, json!({})) };
        v["description"] = status_text(status).into();
        if r.kind == ApiRouteKind::Events {
            v["content"] = json!({ "text/event-stream": { "schema": { "type": "string" } } });
        }
        out.entry(status.to_string()).or_insert(v);
    }
    // Numa rota que fica aberta, também o limite de conexões de cada usuário.
    let limited = r.rate_limit > 0 || r.max_concurrent > 0 || r.kind.is_live() && r.access == ApiAccess::Authenticated;
    let mut own = |status: u16, when: bool| {
        if when {
            out.entry(status.to_string()).or_insert_with(|| json!({ "description": status_text(i64::from(status)), "content": { "application/problem+json": { "schema": { "$ref": "#/components/schemas/Problem" } } } }));
        }
    };
    own(400, !params.is_empty() || r.repeat == ApiRepeat::KeyRequired);
    own(401, r.access == ApiAccess::Authenticated);
    own(403, r.access == ApiAccess::Authenticated && !r.permissions().is_empty());
    own(409, !r.lock_by.trim().is_empty() || r.repeat != ApiRepeat::Off);
    own(429, limited);
    out.into()
}

/// O que um status quer dizer.
fn status_text(status: i64) -> String {
    match status {
        101 => t("Conexão aberta"),
        201 => t("Criado"),
        204 => t("Deu certo, sem conteúdo"),
        200..300 => t("Deu certo"),
        400 => t("Parâmetros inválidos"),
        401 => t("Autenticação necessária"),
        403 => t("Sem permissão para esta operação"),
        404 => t("Não encontrado"),
        409 => t("Já há um pedido igual em andamento"),
        429 => t("Pedidos demais: tente de novo em um minuto"),
        500..600 => t("Erro interno do servidor"),
        other => other.to_string(),
    }
}

/// O erro que a API responde (`application/problem+json`).
fn problem_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "type": { "type": "string" },
            "title": { "type": "string" },
            "status": { "type": "integer" },
            "errors": { "type": "array", "items": { "type": "object", "properties": { "field": { "type": "string" }, "message": { "type": "string" } } } },
        },
    })
}

/// O tipo e os limites de um parâmetro.
fn schema(p: &Param) -> Value {
    let mut out = match p.kind {
        ParamType::Text => json!({ "type": "string" }),
        ParamType::Integer => json!({ "type": "integer", "format": "int64" }),
        ParamType::Number => json!({ "type": "number" }),
        ParamType::Boolean => json!({ "type": "boolean" }),
        ParamType::Date => json!({ "type": "string", "format": "date" }),
        ParamType::List => json!({ "type": "array", "items": if p.place == ParamPlace::Query { json!({ "type": "string" }) } else { json!({}) } }),
        ParamType::Object => json!({ "type": "object" }),
        ParamType::File => json!({ "type": "string", "format": "binary" }),
        ParamType::Files => json!({ "type": "array", "items": { "type": "string", "format": "binary" } }),
    };
    // Os limites são números inteiros quando o tipo é; o `1.0` não vale num `minLength`.
    let number = |v: f64| if v.fract() == 0.0 && v.abs() < 9e15 { json!(v as i64) } else { json!(v) };
    let names = match p.kind {
        ParamType::Text => Some(("minLength", "maxLength")),
        ParamType::List | ParamType::Files => Some(("minItems", "maxItems")),
        ParamType::Integer | ParamType::Number => Some(("minimum", "maximum")),
        // O OpenAPI não tem limite de data.
        _ => None,
    };
    if let Some((min, max)) = names {
        for (name, value) in [(min, p.min), (max, p.max)] {
            if let Some(v) = value {
                out[name] = number(v);
            }
        }
    }
    if !p.values.is_empty() && !p.kind.is_file() {
        let values: Vec<Value> = p.values.iter().map(|v| if matches!(p.kind, ParamType::Integer | ParamType::Number) { serde_json::from_str(v).unwrap_or_else(|_| json!(v)) } else { json!(v) }).collect();
        if p.kind == ParamType::List {
            out["items"]["enum"] = values.into();
        } else {
            out["enum"] = values.into();
        }
    }
    if let Some(v) = &p.default {
        out["default"] = v.clone();
    }
    // Os campos do objeto (ou de cada objeto da lista), com os mesmos limites.
    if !p.fields.is_empty() {
        let mut object = json!({ "type": "object", "properties": p.fields.iter().map(|f| {
            let mut s = schema(f);
            if !f.description.is_empty() {
                s["description"] = f.description.clone().into();
            }
            (f.name.clone(), s)
        }).collect::<Map<_, _>>() });
        let required: Vec<&str> = p.fields.iter().filter(|f| f.required).map(|f| f.name.as_str()).collect();
        if !required.is_empty() {
            object["required"] = json!(required);
        }
        if p.kind == ParamType::List {
            out["items"] = object;
        } else {
            out["type"] = "object".into();
            out["properties"] = object["properties"].take();
            if !required.is_empty() {
                out["required"] = json!(required);
            }
        }
    }
    out
}

/// Um valor que a rota aceita, para começar a testar.
fn example(p: &Param) -> Value {
    if let Some(v) = &p.default {
        return v.clone();
    }
    let min = p.min.unwrap_or(0.0);
    let first = p.values.first();
    match p.kind {
        ParamType::Integer => first.and_then(|v| v.parse::<i64>().ok()).map_or_else(|| json!(min.ceil() as i64), |v| json!(v)),
        ParamType::Number => first.and_then(|v| v.parse::<f64>().ok()).map_or_else(|| json!(min), |v| json!(v)),
        ParamType::Boolean => json!(false),
        ParamType::Date => json!(p.min.or(p.max).and_then(|d| Date::from_days(d as i64)).map_or_else(|| "2026-01-31".to_string(), |d| d.to_string())),
        ParamType::Text => first.map_or_else(|| json!("a".repeat(min.clamp(0.0, 200.0) as usize)), |v| json!(v)),
        ParamType::List | ParamType::Files if p.fields.is_empty() => json!([]),
        ParamType::File => json!(""),
        ParamType::Object if p.fields.is_empty() => json!({}),
        // Um objeto com os obrigatórios, para o exemplo já passar na conferência.
        _ => {
            let object: Map<String, Value> = p.fields.iter().filter(|f| f.required || f.default.is_some()).map(|f| (f.name.clone(), example(f))).collect();
            if p.kind == ParamType::List { json!([object]) } else { Value::Object(object) }
        }
    }
}

/// O formato de um exemplo em JSON.
fn shape(value: &Value) -> Value {
    match value {
        Value::Null => json!({ "nullable": true }),
        Value::Bool(_) => json!({ "type": "boolean" }),
        Value::Number(n) => json!({ "type": if n.is_f64() { "number" } else { "integer" } }),
        Value::String(_) => json!({ "type": "string" }),
        Value::Array(items) => json!({ "type": "array", "items": items.iter().map(shape).reduce(merge).unwrap_or_else(|| json!({})) }),
        Value::Object(fields) if fields.is_empty() => json!({ "type": "object" }),
        Value::Object(fields) => json!({
            "type": "object",
            "properties": fields.iter().map(|(k, v)| (k.clone(), shape(v))).collect::<Map<_, _>>(),
            "required": fields.keys().collect::<Vec<_>>(),
        }),
    }
}

/// O formato que serve aos dois itens de uma lista: o campo que falta num deles ou vem `null` é
/// opcional.
fn merge(a: Value, b: Value) -> Value {
    if a == b {
        return a;
    }
    let only_null = |v: &Value| v["nullable"] == true && v.get("type").is_none();
    let nullable = a["nullable"] == true || b["nullable"] == true;
    let mut out = match (a["type"].as_str(), b["type"].as_str()) {
        _ if only_null(&a) => b,
        _ if only_null(&b) => a,
        (Some("object"), Some("object")) => {
            let mut fields = a["properties"].as_object().cloned().unwrap_or_default();
            for (k, v) in b["properties"].as_object().into_iter().flatten() {
                let merged = match fields.get(k) {
                    Some(old) => merge(old.clone(), v.clone()),
                    None => v.clone(),
                };
                fields.insert(k.clone(), merged);
            }
            let both: Vec<&Value> = a["required"].as_array().into_iter().flatten().filter(|k| b["required"].as_array().is_some_and(|r| r.contains(k))).collect();
            let mut out = json!({ "type": "object", "properties": fields });
            if !both.is_empty() {
                out["required"] = json!(both);
            }
            out
        }
        (Some("array"), Some("array")) if a["items"] == json!({}) => b,
        (Some("array"), Some("array")) if b["items"] == json!({}) => a,
        (Some("array"), Some("array")) => json!({ "type": "array", "items": merge(a["items"].clone(), b["items"].clone()) }),
        (Some("integer" | "number"), Some("integer" | "number")) => json!({ "type": "number" }),
        (x, y) if x.is_some() && x == y => a,
        _ => json!({}),
    };
    if nullable {
        out["nullable"] = true.into();
    }
    out
}

/// A documentação num arquivo só, para ler, mandar a alguém ou imprimir. A que testa as rotas é a página
/// que a API serve ([`ServerInfo::docs_path`]).
pub fn page(document: &Value) -> String {
    let texts: Map<String, Value> = [
        ("search", t("Procurar uma rota")),
        ("parameters", t("Parâmetros")),
        ("body", t("Corpo")),
        ("responses", t("Respostas")),
        ("required", t("obrigatório")),
        ("deprecated", t("Em desuso")),
        ("protected", t("Pede autenticação")),
        ("public", t("Pública")),
        ("nothing", t("Nenhuma rota encontrada")),
        ("default", t("padrão")),
        ("file", t("Arquivo")),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.into()))
    .collect();
    let data = json!({ "spec": document, "text": texts });
    let title = document["info"]["title"].as_str().unwrap_or_default();
    // O `<` escapado: nenhum texto do cadastro fecha o `<script>` e vira código.
    PAGE.replacen("{{title}}", &escape(title), 1).replacen("{{data}}", &data.to_string().replace('<', "\\u003c"), 1)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// O caminho da página (`/docs`); `None`: o servidor não a mostra.
pub fn page_path(server: &ServerInfo) -> Option<String> {
    server.page_path(model::ApiPage::Docs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ApiMethod, ApiParam, ApiReply};

    fn param(name: &str, place: &str, kind: &str) -> ApiParam {
        ApiParam { name: name.into(), place: place.into(), kind: kind.into(), ..Default::default() }
    }

    fn modules() -> Vec<Module> {
        let limits = |p: ApiParam, min: &str, max: &str| ApiParam { min: min.into(), max: max.into(), required: true, ..p };
        let create = Route {
            name: "rotCriar".into(),
            method: ApiMethod::Post,
            handler: "criar".into(),
            summary: "Cria </script><script>alert(1)</script>".into(),
            description: "Com detalhes.".into(),
            permission: "clientes.gravar".into(),
            params: vec![limits(param("nome", "body", ""), "3", "60"), param("nascimento", "body", "date"), ApiParam { values: "a;b".into(), ..param("tipo", "body", "") }],
            replies: vec![
                ApiReply { status: 201, description: "O cliente".into(), example: r#"{"id": 1, "nome": "Ana", "tags": ["x"]}"#.into() },
                ApiReply { status: 409, description: String::new(), example: "texto".into() },
            ],
            repeat: ApiRepeat::KeyRequired,
            rate_limit: 10,
            enabled: true,
            ..Default::default()
        };
        let read = Route { name: "rotObter".into(), path: "/{id}".into(), handler: "obter".into(), access: ApiAccess::Public, deprecated: true, params: vec![limits(param("id", "", "integer"), "1", "")], enabled: true, ..Default::default() };
        let off = Route { name: "rotOff".into(), path: "/off".into(), enabled: false, ..Default::default() };
        vec![Module { form: "dm".into(), name: "mod".into(), title: "Clientes".into(), path: "/clientes".into(), description: "O cadastro".into(), enabled: true, routes: vec![create, read, off], ..Default::default() }]
    }

    #[test]
    fn the_items_of_an_example_tell_what_is_optional() {
        let got = shape(&json!([{ "a": 1, "b": null, "c": [] }, { "a": 1.5, "b": "x", "c": ["y"], "d": true }]));
        assert_eq!(
            got["items"],
            json!({ "type": "object", "required": ["a", "b", "c"], "properties": { "a": { "type": "number" }, "b": { "type": "string", "nullable": true }, "c": { "type": "array", "items": { "type": "string" } }, "d": { "type": "boolean" } } })
        );
    }

    #[test]
    fn the_routes_as_an_openapi_document() {
        let server = ServerInfo { base_path: "/api".into(), title: "Loja".into(), auth: crate::ApiAuthModes::parse("jwt,api_key").unwrap(), api_key_header: "X-Api-Key".into(), ..Default::default() };
        let doc = document(&server, &modules(), &[], "");
        assert_eq!((doc["openapi"].as_str(), doc["info"]["title"].as_str(), doc["paths"].as_object().unwrap().len()), (Some("3.0.3"), Some("Loja"), 2));
        let create = &doc["paths"]["/api/clientes"]["post"];
        let body = &create["requestBody"]["content"]["application/json"];
        assert_eq!(body["schema"]["required"], json!(["nome"]));
        assert_eq!(body["schema"]["properties"]["nome"], json!({ "type": "string", "minLength": 3, "maxLength": 60 }));
        assert_eq!(body["schema"]["properties"]["tipo"]["enum"], json!(["a", "b"]));
        assert_eq!(body["example"], json!({ "nome": "aaa", "nascimento": "2026-01-31", "tipo": "a" }));
        assert_eq!(create["responses"]["201"]["content"]["application/json"]["schema"]["properties"]["tags"], json!({ "type": "array", "items": { "type": "string" } }));
        assert_eq!(create["responses"].as_object().unwrap().keys().collect::<Vec<_>>().len(), 6, "201, 400, 401, 403, 409 e 429: {create}");
        assert_eq!(create["security"], json!([{ "jwt": [] }, { "api_key": [] }]));
        assert!(create["description"].as_str().unwrap().contains("clientes.gravar"));
        assert_eq!(create["parameters"][0]["name"], "Idempotency-Key");
        let read = &doc["paths"]["/api/clientes/{id}"]["get"];
        assert_eq!((read["deprecated"].clone(), read["security"].is_null(), read["parameters"][0]["schema"]["minimum"].clone()), (json!(true), true, json!(1)));
        assert_eq!(doc["components"]["securitySchemes"]["api_key"]["name"], "X-Api-Key");
        // Os operationId não se repetem: os geradores de cliente os usam como nome.
        assert_ne!(create["operationId"], read["operationId"]);
    }

    #[test]
    fn the_routes_that_stay_open() {
        let mut modules = modules();
        let module = modules.iter_mut().find(|m| m.routes.iter().any(|r| r.method == crate::ApiMethod::Get)).unwrap();
        let route = module.routes.iter_mut().find(|r| r.method == crate::ApiMethod::Get).unwrap();
        (route.kind, route.replies) = (ApiRouteKind::WebSocket, Vec::new());
        let read = |modules: &[Module]| document(&ServerInfo { base_path: "/api".into(), ..Default::default() }, modules, &[], "")["paths"]["/api/clientes/{id}"]["get"].clone();
        let op = read(&modules);
        assert_eq!((op["x-aylis-kind"].as_str(), op["responses"]["101"].is_object(), op["responses"]["200"].is_null()), (Some("websocket"), true, true), "{op}");
        modules.iter_mut().flat_map(|m| &mut m.routes).filter(|r| r.kind.is_live()).for_each(|r| r.kind = ApiRouteKind::Events);
        let op = read(&modules);
        assert!(op["x-aylis-kind"] == "events" && op["responses"]["200"]["content"]["text/event-stream"].is_object(), "{op}");
    }

    #[test]
    fn a_text_of_the_register_never_becomes_code() {
        let doc = document(&ServerInfo { title: "<img src=x>\"".into(), ..Default::default() }, &modules(), &[], "");
        let html = page(&doc);
        assert!(html.contains("&lt;img src=x&gt;&quot;") && !html.contains("<img"));
        assert!(!html.contains("alert(1)</script>"), "o texto não fecha o script");
        assert_eq!(html.matches("<script").count(), 2, "os dados e o código");
        assert!(!html.contains("{{") && html.contains("createElement"));
        // Tudo entra como texto, nunca como HTML; e nada vem de fora.
        for bad in ["innerHTML", "insertAdjacentHTML", "document.write", "eval(", "localStorage"] {
            assert!(!PAGE.contains(bad), "{bad}");
        }
        assert!(!PAGE.contains("https://") && !PAGE.contains("//cdn"));
    }
}
