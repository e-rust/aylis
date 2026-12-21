//! O código das rotas da API em Rust: o pedido tipado de cada handler e o registro deles
//! (`generated/api.rs`) e, no fonte do DataModule, o esqueleto dos handlers novos.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use aylis_api::model::{self, CLOSE_SUFFIX, MESSAGE_SUFFIX, Module, Param, Route};
use aylis_api::{ApiRouteKind, ParamType};
use serde_json::Value;

use crate::bindings::{form_struct, pascal, rust_ident};
use crate::{Project, codegen};

/// Os módulos da API do projeto, na ordem dos forms. Só lê o texto dos forms que têm um.
pub fn modules(project: &Project) -> Vec<Module> {
    layouts(project).iter().flat_map(|(_, v)| model::modules_in(v)).collect()
}

/// O JSON de um form, se ele tiver algo da API.
pub fn api_layout(text: &str) -> Option<Value> {
    // A busca no texto antes de interpretar: num projeto grande, quase nenhum form tem.
    if !["\"ApiModule\"", "\"ApiServer\"", "\"ApiOpenId\"", "\"ApiFiles\"", "\"ApiTask\"", "\"ApiTable\""].iter().any(|class| text.contains(class)) {
        return None;
    }
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

/// Os forms do projeto com algo da API, e o JSON deles. Cada arquivo só é lido de novo quando a
/// marca dele muda: a verificação do projeto passa por aqui a cada Executar.
pub fn layouts(project: &Project) -> Vec<(&crate::FormEntry, Arc<Value>)> {
    type Seen = HashMap<PathBuf, (crate::FileStamp, Option<Arc<Value>>)>;
    static SEEN: Mutex<Option<Seen>> = Mutex::new(None);
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let seen = seen.get_or_insert_with(HashMap::new);
    project
        .forms
        .iter()
        .filter_map(|e| {
            let path = project.file(&e.file);
            let stamp = crate::FileStamp::read(&path)?;
            if let Some((_, layout)) = seen.get(&path).filter(|(s, _)| *s == stamp) {
                return Some((e, layout.clone()?));
            }
            let layout = api_layout(&std::fs::read_to_string(&path).ok()?).map(Arc::new);
            seen.insert(path, (stamp, layout.clone()));
            Some((e, layout?))
        })
        .collect()
}

/// O `auth_handler` de cada `ApiServer` do form: (componente, função).
fn auth_handlers(node: &Value, out: &mut Vec<(String, String)>) {
    server_handlers(node, "auth_handler", out);
}

/// O `on_error_response` de cada `ApiServer` do form: (componente, função).
fn error_handlers(node: &Value, out: &mut Vec<(String, String)>) {
    server_handlers(node, "on_error_response", out);
}

/// A função da propriedade `key` de cada `ApiServer` do form: (componente, função).
fn server_handlers(node: &Value, key: &str, out: &mut Vec<(String, String)>) {
    if node["class"] == "ApiServer" {
        if let Some(h) = node[key].as_str().map(str::trim).filter(|h| model::is_identifier(h)) {
            out.push((node["name"].as_str().unwrap_or_default().to_string(), h.to_string()));
        }
    }
    for child in node["children"].as_array().into_iter().flatten() {
        server_handlers(child, key, out);
    }
}

fn root(layout: &Value) -> &Value {
    layout.get("root").unwrap_or(layout)
}

/// A função de cada tarefa agendada do form: (componente, função).
pub(crate) fn task_handlers(layout: &Value) -> Vec<(String, String)> {
    model::tasks_in(layout).into_iter().map(|t| (t.name, t.handler.trim().to_string())).filter(|(_, h)| model::is_identifier(h)).collect()
}

/// A função que confere cada tabela do form antes de gravar: (componente, função).
pub(crate) fn table_handlers(modules: &[Module]) -> Vec<(String, String)> {
    modules.iter().flat_map(|m| model::tables_of(&m.routes)).flat_map(|t| t.handlers()).collect()
}

/// As funções que a API chama no fonte do form: (componente, função), das rotas, das tabelas, das
/// tarefas e dos servidores.
pub fn handlers_in(layout: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    auth_handlers(root(layout), &mut out);
    error_handlers(root(layout), &mut out);
    out.extend(task_handlers(layout));
    let modules = model::modules_in(layout);
    out.extend(table_handlers(&modules));
    for m in modules {
        out.extend(m.routes.into_iter().filter(|r| r.table.is_none() && model::is_identifier(&r.handler)).flat_map(|r| r.functions().into_iter().map(move |f| (r.name.clone(), f))));
    }
    out
}

/// O nome do pedido tipado de um handler (`obter` → `ObterRequest`).
pub fn request_type(handler: &str) -> String {
    format!("{}Request", pascal(handler))
}

/// Uma linha que cabe num comentário.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// O tipo de um objeto com campos: o do pedido e o nome do campo (`SalvarCliente`,
/// `SalvarClienteEndereco`).
fn object_type(owner: &str, p: &Param) -> String {
    format!("{owner}{}", pascal(&p.field()))
}


/// O tipo do campo; com campos, o tipo gerado para ele (`owner` é o tipo de quem o tem).
fn rust_type_in(p: &Param, owner: &str) -> String {
    let own = (!p.fields.is_empty()).then(|| object_type(owner, p));
    let ty = match p.kind {
        ParamType::List if own.is_some() => format!("Vec<{}>", own.clone().unwrap_or_default()),
        ParamType::Object if own.is_some() => own.clone().unwrap_or_default(),
        _ => rust_base_type(p).to_string(),
    };
    if p.always() { ty } else { format!("Option<{ty}>") }
}

/// Os tipos dos objetos com campos, um por objeto, com os de dentro também.
fn object_structs(owner: &str, params: &[Param], out: &mut String) {
    for p in params.iter().filter(|p| !p.fields.is_empty()) {
        let ty = object_type(owner, p);
        let mut fields = String::new();
        let mut reads = String::new();
        for f in &p.fields {
            let field = rust_ident(&f.field());
            if !f.description.is_empty() {
                fields.push_str(&format!("        /// {}\n", one_line(&f.description)));
            }
            fields.push_str(&format!("        pub {field}: {},\n", rust_type_in(f, &ty)));
            reads.push_str(&format!("                {field}: aylis::api::field_{}(object, \"{}\")?,\n", if f.always() { "required" } else { "optional" }, f.name));
        }
        out.push_str(&format!(
            "\n    /// O `{}` do pedido, com os campos já conferidos.\n    #[derive(Clone, Debug)]\n    pub struct {ty} {{\n{fields}    }}\n\n    \
             impl aylis::api::FromParam for {ty} {{\n        fn from_param(value: &aylis::json::serde_json::Value) -> Option<Self> {{\n            \
             let object = value.as_object()?;\n            Some(Self {{\n{reads}            }})\n        }}\n    }}\n",
            p.name
        ));
        object_structs(&ty, &p.fields, out);
    }
}

fn rust_base_type(p: &Param) -> &'static str {
    match p.kind {
        ParamType::Text => "String",
        ParamType::Integer => "i64",
        ParamType::Number => "f64",
        ParamType::Boolean => "bool",
        ParamType::Date => "aylis::core::Date",
        ParamType::List => "Vec<aylis::json::serde_json::Value>",
        ParamType::Object => "aylis::json::serde_json::Map<String, aylis::json::serde_json::Value>",
        ParamType::File => "aylis::api::ApiFile",
        ParamType::Files => "Vec<aylis::api::ApiFile>",
    }
}

/// Os handlers de um form, uma vez cada, com a rota e os parâmetros. Uma rota com erro no cadastro
/// fica de fora: a verificação do projeto diz qual é.
pub(crate) fn routes_of(modules: &[Module]) -> Vec<(String, &Route, Vec<Param>)> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for m in modules {
        for r in m.routes.iter().filter(|r| r.table.is_none() && model::is_identifier(&r.handler)) {
            let path = m.full_path("", r);
            let Ok(params) = r.checked_params(&path) else { continue };
            if seen.insert(r.handler.clone()) {
                out.push((path, r, params));
            }
        }
    }
    out
}

/// Os tipos do Aylis vão pelo caminho completo: o pedido de um handler `api` é `ApiRequest`, e um
/// `use aylis::api::ApiRequest` no módulo colidia com ele (relatado por um app, 18/12).
fn request_struct(path: &str, route: &Route, params: &[Param]) -> String {
    let ty = request_type(&route.handler);
    let mut fields = String::new();
    let mut reads = String::new();
    for p in params {
        let field = rust_ident(&p.field());
        if !p.description.is_empty() {
            fields.push_str(&format!("        /// {}\n", one_line(&p.description)));
        }
        fields.push_str(&format!("        pub {field}: {},\n", rust_type_in(p, &ty)));
        reads.push_str(&format!("                {field}: request.{}(\"{}\")?,\n", if p.always() { "required" } else { "optional" }, p.name));
    }
    let unused = if params.is_empty() { "            let _ = request;\n" } else { "" };
    let mut objects = String::new();
    object_structs(&ty, params, &mut objects);
    objects + &format!(
        "\n    /// O pedido de `{} {path}`.\n    #[derive(Clone, Debug)]\n    pub struct {ty} {{\n{fields}    }}\n\n    impl {ty} {{\n        \
         pub fn from_request(request: &aylis::api::ApiRequest) -> Result<Self, aylis::api::ApiError> {{\n{unused}            Ok(Self {{\n{reads}            }})\n        }}\n    }}\n",
        route.verbs()
    )
}

/// Gera o `generated/api.rs` e os esqueletos dos handlers novos. `false`: o projeto não tem API
/// (e o `api.rs` de antes sai).
pub(crate) fn generate(project: &Project, classes: &[String], written: &mut Vec<PathBuf>) -> Result<bool, String> {
    let path = project.code_dir().join("generated/api.rs");
    if !classes.iter().any(|c| c == "ApiModule" || c == "ApiServer" || c == "ApiTask") {
        if path.is_file() {
            std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        return Ok(false);
    }
    let mut types = String::new();
    let mut register = String::new();
    for (entry, layout) in layouts(project) {
        let modules = model::modules_in(&layout);
        let routes = routes_of(&modules);
        let mut auths = Vec::new();
        auth_handlers(root(&layout), &mut auths);
        let mut errors = Vec::new();
        error_handlers(root(&layout), &mut errors);
        let (form, module, ty) = (&entry.name, codegen::module_name(&entry.file), form_struct(&entry.name));
        if !routes.is_empty() {
            let body: String = routes.iter().map(|(p, r, params)| request_struct(p, r, params)).collect();
            types.push_str(&format!("\n/// Os pedidos das rotas do {form}.\npub mod {module} {{\n{body}}}\n"));
        }
        for (_, r, _) in &routes {
            let h = &r.handler;
            if r.kind.is_live() {
                let request = format!("{module}::{}::from_request(request)?", request_type(h));
                let open = format!("|request, socket, ctx| super::{ty}::{h}({request}, socket, ctx)");
                register.push_str(&if r.kind == ApiRouteKind::Events {
                    format!("    aylis::api::register_events(ui, \"{form}.{h}\", {open});\n")
                } else {
                    format!(
                        "    aylis::api::register_socket(\n        ui,\n        \"{form}.{h}\",\n        {open},\n        \
                         |request, message, socket, ctx| super::{ty}::{h}{MESSAGE_SUFFIX}({request}, message, socket, ctx),\n        \
                         |request, socket, ctx| super::{ty}::{h}{CLOSE_SUFFIX}({request}, socket, ctx),\n    );\n"
                    )
                });
                continue;
            }
            register.push_str(&format!("    aylis::api::register_route(ui, \"{form}.{h}\", |request, ctx| super::{ty}::{h}({module}::{}::from_request(request)?, ctx));\n", request_type(h)));
        }
        for (_, h) in &auths {
            register.push_str(&format!("    aylis::api::register_auth(ui, \"{form}.{h}\", super::{ty}::{h});\n"));
        }
        for (_, h) in &errors {
            register.push_str(&format!("    aylis::api::register_error_response(ui, \"{form}.{h}\", super::{ty}::{h});\n"));
        }
        let tasks = task_handlers(&layout);
        for h in tasks.iter().map(|(_, h)| h).collect::<BTreeSet<_>>() {
            register.push_str(&format!("    aylis::api::register_task(ui, \"{form}.{h}\", super::{ty}::{h});\n"));
        }
        let tables = table_handlers(&modules);
        for h in tables.iter().map(|(_, h)| h).collect::<BTreeSet<_>>() {
            register.push_str(&format!("    aylis::api::register_table(ui, \"{form}.{h}\", super::{ty}::{h});\n"));
        }
        write_stubs(project, entry, &module, &ty, &routes, [&auths, &errors, &tasks, &tables], written)?;
    }
    if register.is_empty() {
        register.push_str("    let _ = ui;\n");
    }
    let text = format!(
        "//! As rotas da API: o pedido tipado de cada handler e o registro deles. Gerado pela IDE do\n\
         //! Aylis a cada \"Gerar código\": não edite.\n{types}\n\
         /// Liga os handlers das rotas aos nomes do cadastro.\npub fn register(ui: &mut aylis::prelude::Ui) {{\n{register}}}\n"
    );
    if codegen::write_changed(&path, &text)? {
        written.push(path);
    }
    Ok(true)
}

/// O que uma função de rota recebe além do pedido.
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Request,
    /// O começo e o fim de uma conexão que fica aberta.
    Socket,
    Message,
}

impl Shape {
    fn of(rest: &str) -> Self {
        match (rest.contains("ApiMessage"), rest.contains("ApiSocket")) {
            (true, _) => Self::Message,
            (_, true) => Self::Socket,
            _ => Self::Request,
        }
    }
}

/// As funções que uma rota chama e o que cada uma recebe.
fn shapes(route: &Route) -> Vec<(String, Shape)> {
    let first = if route.kind.is_live() { Shape::Socket } else { Shape::Request };
    route.functions().into_iter().zip([first, Shape::Message, Shape::Socket]).collect()
}

/// O cadastro ainda chama esta função, e do jeito que ela está escrita.
fn is_called(f: &RouteFn, kept: &[(String, &Route, Vec<Param>)]) -> bool {
    kept.iter().flat_map(|(_, r, _)| shapes(r)).any(|(name, shape)| name == f.name && shape == f.shape)
}

/// Uma função de rota no fonte do form: o nome, se ainda é o esqueleto e as linhas dela (com os
/// comentários de cima).
struct RouteFn {
    name: String,
    shape: Shape,
    untouched: bool,
    lines: std::ops::Range<usize>,
}

/// As funções do fonte que recebem um pedido do `generated/api.rs`.
fn route_functions(text: &str, module: &str) -> Vec<RouteFn> {
    let lines: Vec<&str> = text.lines().collect();
    let argument = format!("crate::generated::api::{module}::");
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let Some((name, rest)) = line.trim_start().strip_prefix("pub fn ").and_then(|l| l.split_once('(')) else { continue };
        if !rest.contains(&argument) {
            continue;
        }
        let body: Vec<&str> = lines[i + 1..].iter().take(3).map(|l| l.trim()).collect();
        let shape = Shape::of(rest);
        let unused = match shape {
            Shape::Request => "let _ = (req, ctx);",
            Shape::Socket => "let _ = (req, socket, ctx);",
            Shape::Message => "let _ = (req, message, socket, ctx);",
        };
        let untouched = body.len() == 3 && body[0] == unused && ["Err(ApiError::not_implemented())", "Ok(())"].contains(&body[1]) && body[2] == "}";
        let mut start = i;
        while start > 0 && lines[start - 1].trim_start().starts_with("///") {
            start -= 1;
        }
        if start > 0 && lines[start - 1].trim().is_empty() {
            start -= 1;
        }
        out.push(RouteFn { name: name.to_string(), shape, untouched, lines: start..(i + 4).min(lines.len()) });
    }
    out
}

/// As funções do fonte do form que servem de handler de rota (recebem um pedido da API). As outras
/// duas de uma rota WebSocket ficam de fora: a rota as acha pelo nome da primeira.
pub fn functions(project: &Project, form: &str) -> Vec<String> {
    let Some(entry) = project.form(form) else { return Vec::new() };
    let Ok(text) = std::fs::read_to_string(codegen::entry_source(project, entry)) else { return Vec::new() };
    let all = route_functions(&text, &codegen::module_name(&entry.file));
    let second = |f: &RouteFn| f.shape == Shape::Message || f.name.strip_suffix(CLOSE_SUFFIX).is_some_and(|first| all.iter().any(|o| o.name == first));
    all.iter().filter(|f| !second(f)).map(|f| f.name.clone()).collect()
}

/// O nome de handler de uma rota nova, pelo tipo, o método e o caminho dentro do módulo (`GET /{id}`
/// → `obter`, `POST /pedidos` → `criar_pedidos`), diferente dos `used`.
pub fn suggested_handler(kind: ApiRouteKind, method: aylis_api::ApiMethod, path: &str, used: &[String]) -> String {
    use aylis_api::ApiMethod::{Delete, Get, Patch, Post, Put};
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let verb = match method {
        _ if kind == ApiRouteKind::WebSocket => "conversar",
        _ if kind == ApiRouteKind::Events => "acompanhar",
        Get if parts.last().is_some_and(|p| p.starts_with('{')) => "obter",
        Get => "listar",
        Post => "criar",
        Put | Patch => "alterar",
        Delete => "excluir",
    };
    let word: String = parts.iter().rev().find(|p| !p.starts_with('{')).map_or(String::new(), |p| p.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect());
    let name = if word.is_empty() { verb.to_string() } else { format!("{verb}_{word}") };
    std::iter::once(name.clone()).chain((2..).map(|n| format!("{name}{n}"))).find(|n| !used.contains(n)).unwrap_or(name)
}

/// As funções escritas pelo usuário que o cadastro não chama mais, porque a rota saiu ou mudou de
/// tipo, e o projeto não compila: a função e o que fazer com ela.
pub fn orphans(project: &Project, entry: &crate::FormEntry, layout: &Value) -> Vec<(String, String)> {
    let Ok(text) = std::fs::read_to_string(codegen::entry_source(project, entry)) else { return Vec::new() };
    let modules = model::modules_in(layout);
    let kept = routes_of(&modules);
    route_functions(&text, &codegen::module_name(&entry.file)).into_iter().filter(|f| !f.untouched && !is_called(f, &kept)).map(|f| {
            let called = kept.iter().flat_map(|(_, r, _)| shapes(r)).find(|(name, _)| *name == f.name);
            let what = match called.map(|(_, shape)| shape) {
                None => format!("a função {} é de uma rota que saiu do cadastro: apague a função ou ligue uma rota a ela", f.name),
                Some(Shape::Request) => format!("a rota da função {} não fica mais aberta: a função recebe (req, ctx) e devolve Result<ApiResponse, ApiError>", f.name),
                Some(Shape::Socket) => format!("a rota da função {} agora fica aberta: a função recebe (req, socket: &ApiSocket, ctx) e devolve Result<(), ApiError>", f.name),
                Some(Shape::Message) => format!("a função {} recebe cada mensagem: (req, message: ApiMessage, socket: &ApiSocket, ctx), e devolve Result<(), ApiError>", f.name),
            };
            (f.name, what)
        })
        .collect()
}

/// Tira os esqueletos intocados das rotas que saíram do cadastro.
fn drop_unused(text: &str, module: &str, kept: &[(String, &Route, Vec<Param>)]) -> Option<String> {
    let gone: Vec<RouteFn> = route_functions(text, module).into_iter().filter(|f| f.untouched && !is_called(f, kept)).collect();
    if gone.is_empty() {
        return None;
    }
    Some(text.split_inclusive('\n').enumerate().filter(|(i, _)| !gone.iter().any(|f| f.lines.contains(i))).map(|(_, l)| l).collect())
}

/// Acrescenta, no fim do `impl` do form, as funções que o cadastro cita e o código não tem.
fn write_stubs(project: &Project, entry: &crate::FormEntry, module: &str, ty: &str, routes: &[(String, &Route, Vec<Param>)], [auths, errors, tasks, tables]: [&[(String, String)]; 4], written: &mut Vec<PathBuf>) -> Result<(), String> {
    let path = codegen::entry_source(project, entry);
    let Some(mut text) = codegen::read(&path) else { return Ok(()) };
    let dropped = drop_unused(&text, module, routes);
    let changed = dropped.is_some();
    if let Some(t) = dropped {
        text = t;
    }
    let missing = |text: &str, h: &str| crate::sync::find_marker(text, &format!("fn {h}(")).is_none();
    let mut stubs = String::new();
    for (path, r, _) in routes {
        let request = format!("req: crate::generated::api::{module}::{}", request_type(&r.handler));
        let summary = if r.summary.trim().is_empty() { String::new() } else { format!(": {}", one_line(&r.summary)) };
        let label = r.verbs();
        for (n, (h, shape)) in shapes(r).into_iter().enumerate().filter(|(_, (h, _))| missing(&text, h)) {
            let about = match (r.kind, n) {
                (ApiRouteKind::Request, _) => format!("`{label} {path}`{summary}"),
                (ApiRouteKind::Events, _) => format!("`{label} {path}`{summary}. Alguém ligou: ponha a conexão nos grupos dela (`socket.join`) ou recuse com um erro."),
                (_, 0) => format!("`{label} {path}`{summary}. Alguém ligou: ponha a conexão nos grupos dela (`socket.join`) ou recuse com um erro."),
                (_, 1) => format!("`{label} {path}`: chegou uma mensagem. Um erro volta como mensagem, e a conexão continua."),
                _ => format!("`{label} {path}`: a conexão acabou."),
            };
            let (arguments, unused, result) = match shape {
                Shape::Request => ("", "(req, ctx)", "ApiResponse"),
                Shape::Socket => (", socket: &ApiSocket", "(req, socket, ctx)", "()"),
                Shape::Message => (", message: ApiMessage, socket: &ApiSocket", "(req, message, socket, ctx)", "()"),
            };
            let body = if n == 0 { "Err(ApiError::not_implemented())" } else { "Ok(())" };
            stubs.push_str(&format!("\n    /// {about}\n    pub fn {h}({request}{arguments}, ctx: &ApiContext) -> Result<{result}, ApiError> {{\n        let _ = {unused};\n        {body}\n    }}\n"));
        }
    }
    let mut seen = BTreeSet::new();
    for (_, h) in auths.iter().filter(|(_, h)| missing(&text, h) && seen.insert(h.clone())) {
        stubs.push_str(&format!(
            "\n    /// Confere quem chama a API: devolve o usuário e as permissões dele, ou recusa.\n    pub fn {h}(credentials: &ApiCredentials, ctx: &ApiContext) -> Result<ApiUser, ApiError> {{\n        let _ = (credentials, ctx);\n        Err(ApiError::unauthorized())\n    }}\n"
        ));
    }
    for (_, h) in errors.iter().filter(|(_, h)| missing(&text, h) && seen.insert(h.clone())) {
        stubs.push_str(&format!(
            "\n    /// As respostas de erro da API no formato do app: as do Aylis (os parâmetros com `error.fields`,\n    /// 401, 404...; `error.kind()` diz qual) e os `Err` dos handlers (`error.from_handler`).\n    pub fn {h}(error: &ApiError, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {{\n        let _ = ctx;\n        Ok(error.response())\n    }}\n"
        ));
    }
    for (name, h) in tasks.iter().filter(|(_, h)| missing(&text, h) && seen.insert(h.clone())) {
        stubs.push_str(&format!(
            "\n    /// A tarefa agendada `{name}`. Com mais de uma cópia do programa, cada hora roda numa só.\n    pub fn {h}(ctx: &ApiContext) -> Result<(), ApiError> {{\n        let _ = ctx;\n        Ok(())\n    }}\n"
        ));
    }
    for (name, h) in tables.iter().filter(|(_, h)| missing(&text, h) && seen.insert(h.clone())) {
        stubs.push_str(&format!(
            "\n    /// Roda antes de gravar cada registro da tabela `{name}`, na mesma transação: complete os valores\n    /// (`change.new`) ou recuse com um erro.\n    pub fn {h}(change: &mut ApiChange, db: &Db, ctx: &ApiContext) -> Result<(), ApiError> {{\n        let _ = (change, db, ctx);\n        Ok(())\n    }}\n"
        ));
    }
    if stubs.is_empty() && !changed {
        return Ok(());
    }
    if !stubs.is_empty() {
        let handlers: Vec<String> = routes.iter().flat_map(|(_, r, _)| r.functions()).collect();
        codegen::insert_in_impl(&mut text, ty, &handlers, stubs);
    }
    codegen::write(&path, &text)?;
    if !written.contains(&path) {
        written.push(path);
    }
    Ok(())
}
