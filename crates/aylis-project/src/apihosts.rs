//! As rotas da API nas outras linguagens: o servidor roda no `aylis-host` (ou no programa
//! publicado), e o código responde pelo protocolo. Aqui saem o pedido tipado de cada rota, o registro
//! das funções e o esqueleto das novas, num arquivo por DataModule (`src/api/`), separado do dos
//! eventos: as funções da API rodam em várias threads e não mexem nos componentes.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use aylis_api::model::{self, ApiRouteKind, Param, ParamType, Route};

use crate::apiclient::hosts::{self, MARK, free};
use crate::{FormEntry, Language, Project, codegen};

/// O que uma função da API recebe.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Route,
    /// Alguém ligou (WebSocket ou eventos).
    Open,
    /// A conexão acabou.
    Close,
    Message,
    Auth,
    Task,
    Table,
}

struct Function {
    name: String,
    shape: Shape,
    /// O pedido tipado (`DmClientesObterRequest`), nas das rotas.
    request: String,
    /// O que ela faz, para o comentário do esqueleto.
    about: String,
}

/// As funções de um DataModule.
struct Unit {
    form: String,
    /// O módulo (`painel_clientes`) e a classe (`DmClientes`) do form.
    module: String,
    class: String,
    functions: Vec<Function>,
    requests: Vec<Request>,
}

struct Request {
    name: String,
    label: String,
    params: Vec<Param>,
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn units(project: &Project) -> Vec<Unit> {
    let mut out = Vec::new();
    for (entry, layout) in crate::apigen::layouts(project) {
        let class = crate::hostlang::class_name(&entry.name);
        let (mut functions, mut requests, mut seen): (Vec<Function>, Vec<Request>, BTreeSet<String>) = Default::default();
        let modules = model::modules_in(&layout);
        for (path, r, params) in crate::apigen::routes_of(&modules) {
            let request = format!("{class}{}", crate::apigen::request_type(&r.handler));
            let label = format!("{} {path}", r.kind.label(r.method));
            let summary = if r.summary.trim().is_empty() { String::new() } else { format!(": {}", one_line(&r.summary)) };
            for (name, shape) in shapes(r) {
                let about = match (shape, r.kind) {
                    (Shape::Message, _) => format!("{label}: chegou uma mensagem. Um erro volta como mensagem, e a conexão continua."),
                    (Shape::Close, _) => format!("{label}: a conexão acabou."),
                    (_, ApiRouteKind::Request) => format!("{label}{summary}"),
                    _ => format!("{label}{summary}. Alguém ligou: ponha a conexão nos grupos dela (join) ou recuse com um erro."),
                };
                if seen.insert(name.clone()) {
                    functions.push(Function { name, shape, request: request.clone(), about });
                }
            }
            requests.push(Request { name: request, label, params });
        }
        let mut more = |list: Vec<(String, String)>, shape: Shape, about: &dyn Fn(&str) -> String| {
            for (component, name) in list {
                if seen.insert(name.clone()) {
                    functions.push(Function { name, shape, request: String::new(), about: about(&component) });
                }
            }
        };
        more(crate::apigen::auths_of(&layout), Shape::Auth, &|_| "Confere quem chama a API: devolve o usuário e as permissões dele, ou recusa.".into());
        more(crate::apigen::task_handlers(&layout), Shape::Task, &|c| format!("A tarefa agendada {c}. Com mais de uma cópia do programa, cada hora roda numa só."));
        more(crate::apigen::table_handlers(&modules), Shape::Table, &|c| format!("Antes de gravar cada registro da tabela {c}, na mesma transação: complete os valores (o new) ou recuse com um erro."));
        if !functions.is_empty() {
            out.push(Unit { form: entry.name.clone(), module: codegen::module_name(&entry.file), class, functions, requests });
        }
    }
    out
}

fn shapes(route: &Route) -> Vec<(String, Shape)> {
    let names = route.functions();
    if !route.kind.is_live() {
        return names.into_iter().map(|n| (n, Shape::Route)).collect();
    }
    names.into_iter().zip([Shape::Open, Shape::Message, Shape::Close]).collect()
}

/// O arquivo com as funções da API de um form, dentro da pasta do código (do usuário).
fn unit_file(language: Language, entry: &FormEntry) -> String {
    let (module, class) = (codegen::module_name(&entry.file), crate::hostlang::class_name(&entry.name));
    match language {
        // O Rust tem o arquivo do form ([`source`]).
        Language::Rust | Language::Python => format!("src/api/{module}.py"),
        Language::TypeScript => format!("src/api/{module}.ts"),
        Language::CSharp => format!("src/Api/{class}Api.cs"),
        Language::Java => format!("src/api/{class}Api.java"),
        Language::Go => format!("src/api/{module}.go"),
        // O `.obj` do Visual C++ leva só o nome do arquivo, e o do form já é o módulo.
        Language::Cpp => format!("src/api/api_{module}.cpp"),
        Language::Pascal => format!("src/api/api_{module}.pas"),
    }
}

/// Onde estão as funções da API de um form: no arquivo dele em Rust, no `src/api` nas outras.
pub fn source(project: &Project, entry: &FormEntry) -> PathBuf {
    if project.language == Language::Rust { codegen::entry_source(project, entry) } else { project.code_dir().join(unit_file(project.language, entry)) }
}

/// O começo da definição de uma função da API no fonte (para achar a linha dela).
pub fn marker(language: Language, name: &str) -> String {
    match language {
        Language::Rust => format!("fn {name}("),
        Language::Python => format!("def {name}("),
        Language::TypeScript => format!("function {name}("),
        Language::Go => format!(") {name}("),
        Language::Pascal => format!("{name}("),
        _ => format!(" {name}("),
    }
}

/// O arquivo e a linha de uma função da API, fora do Rust (nele, ela está no fonte do form).
pub fn location(project: &Project, form: &str, name: &str) -> Option<(PathBuf, usize)> {
    if project.language == Language::Rust || !crate::is_identifier(name) {
        return None;
    }
    let file = source(project, project.form(form)?);
    let text = std::fs::read_to_string(&file).ok()?;
    let mark = marker(project.language, name);
    // Em Pascal, o corpo vem depois da declaração.
    let at = if project.language == Language::Pascal { text.rfind(&mark) } else { text.find(&mark) }?;
    Some((file, text[..at].matches('\n').count() + 1))
}

/// Os arquivos refeitos a cada geração.
pub fn generated_files(language: Language) -> &'static [&'static str] {
    match language {
        Language::Rust => &[],
        Language::Python => &["src/api/requests.py", "src/api/__init__.py"],
        Language::TypeScript => &["src/api/requests.ts", "src/api/index.ts"],
        Language::CSharp => &["src/Api/Requests.cs", "src/Api/AllRoutes.cs"],
        Language::Java => &["src/api/Requests.java", "src/api/Routes.java"],
        Language::Go => &["src/api/requests.go", "src/api/routes.go"],
        Language::Cpp => &["src/api/requests.hpp", "src/api/routes.hpp"],
        Language::Pascal => &["src/api/apirequests.pas", "src/api/apiroutes.pas"],
    }
}

/// As funções do cadastro que servem de handler de rota num form (a primeira de cada rota).
pub(crate) fn functions(project: &Project, form: &str) -> Vec<String> {
    let units = units(project);
    let of = units.iter().find(|u| u.form.eq_ignore_ascii_case(form));
    of.into_iter().flat_map(|u| &u.functions).filter(|f| matches!(f.shape, Shape::Route | Shape::Open)).map(|f| f.name.clone()).collect()
}

/// Os pedidos citados no código de um form que são de rotas que saíram do cadastro: o projeto não
/// compila.
pub(crate) fn orphans(project: &Project, form: &str, text: &str) -> Vec<String> {
    let units = units(project);
    let class = crate::hostlang::class_name(form);
    let known: BTreeSet<&str> = units.iter().filter(|u| u.form == form).flat_map(|u| &u.requests).map(|r| r.name.as_str()).collect();
    let words = text.split(|c: char| !c.is_alphanumeric() && c != '_').map(|w| w.strip_prefix('T').filter(|r| r.starts_with(&class)).unwrap_or(w));
    let gone: BTreeSet<&str> = words.filter(|w| w.starts_with(&class) && w.ends_with("Request") && !known.contains(w)).collect();
    gone.into_iter().map(|w| format!("o pedido {w} é de uma rota que saiu do cadastro: apague a função que o usa ou ligue uma rota a ela")).collect()
}

/// O projeto tem funções da API no código: o registro dos forms chama o dela.
pub(crate) fn has_api(project: &Project) -> bool {
    project.language != Language::Rust && !units(project).is_empty()
}

/// Gera o pedido tipado, o registro e os esqueletos. Sem API, os gerados de antes saem.
pub(crate) fn generate(project: &Project, written: &mut Vec<PathBuf>) -> Result<(), String> {
    let language = project.language;
    if language == Language::Rust {
        return Ok(());
    }
    let dir = project.code_dir();
    let units = units(project);
    let files = generated_files(language);
    if units.is_empty() {
        for path in files.iter().map(|f| dir.join(f)) {
            if codegen::read(&path).is_some_and(|t| t.contains(MARK)) {
                std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            }
        }
        return Ok(());
    }
    if let Some((unit, f)) = all(&units).find(|(_, f)| free(f.name.clone(), words(language)) != f.name) {
        return Err(format!("{}: \"{}\" é uma palavra do {}: use outro nome no handler", unit.form, f.name, language.name()));
    }
    let (requests, routes) = match language {
        Language::Python => (python_requests(&units), python_routes(&units)),
        Language::TypeScript => (ts_requests(&units), ts_routes(&units)),
        Language::CSharp => (cs_requests(&units), cs_routes(&units)),
        Language::Java => (java_requests(&units), java_routes(&units)),
        Language::Go => (go_requests(&units), go_routes(&units)),
        Language::Cpp => (cpp_requests(&units), cpp_routes(&units)),
        _ => (pas_requests(&units), pas_routes(&units)),
    };
    for (file, text) in files.iter().zip([requests, routes]) {
        put(&dir.join(file), &text, written)?;
    }
    for unit in &units {
        let Some(entry) = project.form(&unit.form) else { continue };
        let path = dir.join(unit_file(language, entry));
        let text = with_stubs(language, unit, codegen::read(&path));
        put(&path, &text, written)?;
    }
    Ok(())
}

fn put(path: &Path, text: &str, written: &mut Vec<PathBuf>) -> Result<(), String> {
    if codegen::write_changed(path, text)? {
        written.push(path.to_path_buf());
    }
    Ok(())
}

fn words(language: Language) -> &'static str {
    match language {
        Language::Rust => "",
        Language::Python => hosts::PYTHON_WORDS,
        Language::TypeScript => "break case catch class const continue debugger default delete do else enum export extends false finally for function if import in instanceof new null return super switch this throw true try typeof var void while with let static yield await async",
        Language::CSharp => hosts::CSHARP_WORDS,
        Language::Java => hosts::JAVA_WORDS,
        Language::Go => hosts::GO_WORDS,
        Language::Cpp => hosts::CPP_WORDS,
        Language::Pascal => hosts::PASCAL_WORDS,
    }
}

// ---------------------------------------------------------------------------
// Os esqueletos

/// O arquivo do usuário com as funções que o cadastro cita e ele não tem.
fn with_stubs(language: Language, unit: &Unit, old: Option<String>) -> String {
    let mut text = old.unwrap_or_else(|| new_unit(language, unit));
    for f in &unit.functions {
        if crate::sync::find_marker(language, &text, &marker(language, &f.name)).is_some() {
            continue;
        }
        let stub = stub(language, unit, f);
        match language {
            Language::Python | Language::TypeScript | Language::Go => {
                if !text.ends_with('\n') {
                    text.push('\n');
                }
                text.push_str(&stub);
            }
            Language::CSharp | Language::Java => insert_last(&mut text, "}", &stub),
            Language::Cpp => insert_last(&mut text, "}  // namespace", &stub),
            _ => {
                // A declaração no fim da `interface`, a função no fim da unit.
                if let Some(at) = line_of(&text, "implementation") {
                    text.insert_str(at, &format!("{{ {} }}\n{}\n\n", f.about.replace(['{', '}'], "|"), pas_head(f)));
                }
                insert_last(&mut text, "end.", &format!("{stub}\n"));
            }
        }
    }
    text
}

/// O começo da linha que é só `word`.
fn line_of(text: &str, word: &str) -> Option<usize> {
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if line.trim().eq_ignore_ascii_case(word) {
            return Some(at);
        }
        at += line.len();
    }
    None
}

/// Põe `stub` antes da última linha que começa com `end`.
fn insert_last(text: &mut String, end: &str, stub: &str) {
    let at = text.rfind(&format!("\n{end}")).map_or(text.len(), |i| i + 1);
    let stub = if text[..at].ends_with("{\n") { stub.strip_prefix('\n').unwrap_or(stub) } else { stub };
    text.insert_str(at, stub);
}

const NOTE: [&str; 3] = [
    "o código é seu (a IDE só acrescenta as funções novas).",
    "Elas rodam em várias threads ao mesmo tempo e não mexem nos componentes: o banco, os tokens e as",
    "conexões vêm do ctx.",
];

fn new_unit(language: Language, unit: &Unit) -> String {
    let (form, class, module) = (&unit.form, &unit.class, &unit.module);
    let note = |start: &str, next: &str, end: &str| format!("{start}As funções da API do {form}: {}\n{next}{}\n{next}{}{end}\n", NOTE[0], NOTE[1], NOTE[2]);
    let slashes = || note("// ", "// ", "");
    match language {
        Language::Python => format!(
            "{}\nfrom aylis_client import (  # noqa: F401\n    ApiChange, ApiContext, ApiCredentials, ApiError, ApiMessage,\n    ApiResponse, ApiSocket, ApiUser,\n)\n\nfrom .requests import *  # noqa: F401,F403\n",
            note("\"\"\"", "", "\"\"\"")
        ),
        Language::TypeScript => format!(
            "{}\nimport {{ ApiError, ApiMessage, ApiResponse, ApiUser }} from \"../aylis.ts\";\nimport type {{ ApiChange, ApiContext, ApiCredentials, ApiSocket }} from \"../aylis.ts\";\nimport type * as requests from \"./requests.ts\";\nvoid ApiError, ApiMessage, ApiResponse, ApiUser;\n",
            slashes()
        ),
        Language::CSharp => format!("{}\nusing AylisClient;\n\nnamespace App.Api;\n\npublic static class {class}Api\n{{\n}}\n", slashes()),
        Language::Java => format!("{}\npackage api;\n\nimport dev.aylis.*;\n\npublic final class {class}Api {{\n}}\n", slashes()),
        Language::Go => format!("{}\npackage api\n\nimport \"aylis.dev/cliente/aylis\"\n\nvar _ = aylis.Log\n\n// {class} reúne as funções da API do {form}.\ntype {class} struct{{}}\n", slashes()),
        Language::Cpp => format!("{}\n#include \"routes.hpp\"\n\nnamespace api_{module} {{\n\n}}  // namespace api_{module}\n", slashes()),
        _ => format!("{}unit api_{module};\n\n{{$mode objfpc}}{{$H+}}\n\ninterface\n\nuses\n  SysUtils, fpjson, aylis, apirequests;\n\nimplementation\n\nend.\n", note("{ ", "  ", " }")),
    }
}

fn pas_head(f: &Function) -> String {
    let (name, req) = (&f.name, &f.request);
    match f.shape {
        Shape::Route => format!("function {name}(Req: T{req}; Ctx: TApiContext): TApiResponse;"),
        Shape::Open | Shape::Close => format!("procedure {name}(Req: T{req}; Socket: TApiSocket; Ctx: TApiContext);"),
        Shape::Message => format!("procedure {name}(Req: T{req}; Msg: TApiMessage; Socket: TApiSocket; Ctx: TApiContext);"),
        Shape::Auth => format!("function {name}(Credentials: TApiCredentials; Ctx: TApiContext): TApiUser;"),
        Shape::Task => format!("procedure {name}(Ctx: TApiContext);"),
        Shape::Table => format!("procedure {name}(Change: TApiChange; Ctx: TApiContext);"),
    }
}

/// O esqueleto de uma função nova.
fn stub(language: Language, unit: &Unit, f: &Function) -> String {
    let (name, req, about) = (&f.name, &f.request, &f.about);
    match language {
        Language::Python => {
            let (args, body) = match f.shape {
                Shape::Route => (format!("req: {req}, ctx: ApiContext"), "raise ApiError.not_implemented()"),
                Shape::Open => (format!("req: {req}, socket: ApiSocket, ctx: ApiContext"), "raise ApiError.not_implemented()"),
                Shape::Close => (format!("req: {req}, socket: ApiSocket, ctx: ApiContext"), "pass"),
                Shape::Message => (format!("req: {req}, message: ApiMessage, socket: ApiSocket, ctx: ApiContext"), "pass"),
                Shape::Auth => ("credentials: ApiCredentials, ctx: ApiContext".into(), "raise ApiError.unauthorized()"),
                Shape::Task => ("ctx: ApiContext".into(), "pass"),
                Shape::Table => ("change: ApiChange, ctx: ApiContext".into(), "pass"),
            };
            let back = if f.shape == Shape::Auth { " -> ApiUser" } else { "" };
            format!("\n\ndef {name}({args}){back}:\n    # {about}\n    {body}\n")
        }
        Language::TypeScript => {
            let req = format!("req: requests.{req}");
            let (args, used, back, body) = match f.shape {
                Shape::Route => (format!("{req}, ctx: ApiContext"), "req, ctx", "ApiResponse", "    throw ApiError.notImplemented();\n"),
                Shape::Open => (format!("{req}, socket: ApiSocket, ctx: ApiContext"), "req, socket, ctx", "void", "    throw ApiError.notImplemented();\n"),
                Shape::Close => (format!("{req}, socket: ApiSocket, ctx: ApiContext"), "req, socket, ctx", "void", ""),
                Shape::Message => (format!("{req}, message: ApiMessage, socket: ApiSocket, ctx: ApiContext"), "req, message, socket, ctx", "void", ""),
                Shape::Auth => ("credentials: ApiCredentials, ctx: ApiContext".into(), "credentials, ctx", "ApiUser", "    throw ApiError.unauthorized();\n"),
                Shape::Task => ("ctx: ApiContext".into(), "ctx", "void", ""),
                Shape::Table => ("change: ApiChange, ctx: ApiContext".into(), "change, ctx", "void", ""),
            };
            format!("\n/** {} */\nexport async function {name}({args}): Promise<{back}> {{\n    void {used};\n{body}}}\n", closed(about))
        }
        Language::CSharp | Language::Java => {
            let java = language == Language::Java;
            let req = if java { format!("Requests.{req} req") } else { format!("{req} req") };
            let (ctx, missing, refused) = if java { ("ApiContext ctx", "notImplemented", "unauthorized") } else { ("ApiContext ctx", "NotImplemented", "Unauthorized") };
            let throw = |what: &str| format!("        throw ApiError.{what}();\n");
            let (back, args, body) = match f.shape {
                Shape::Route => ("ApiResponse", format!("{req}, {ctx}"), throw(missing)),
                Shape::Open => ("void", format!("{req}, ApiSocket socket, {ctx}"), throw(missing)),
                Shape::Close => ("void", format!("{req}, ApiSocket socket, {ctx}"), String::new()),
                Shape::Message => ("void", format!("{req}, ApiMessage message, ApiSocket socket, {ctx}"), String::new()),
                Shape::Auth => ("ApiUser", format!("ApiCredentials credentials, {ctx}"), throw(refused)),
                Shape::Task => ("void", ctx.to_string(), String::new()),
                Shape::Table => ("void", format!("ApiChange change, {ctx}"), String::new()),
            };
            if java {
                format!("\n    /** {} */\n    public static {back} {name}({args}) throws Exception {{\n{body}    }}\n", closed(about))
            } else {
                format!("\n    /// <summary>{}</summary>\n    public static {back} {name}({args})\n    {{\n{body}    }}\n", xml(about))
            }
        }
        Language::Go => {
            let (class, ctx) = (&unit.class, "ctx *aylis.ApiContext");
            let (args, back, body) = match f.shape {
                Shape::Route => (format!("req {req}, {ctx}"), "(*aylis.ApiResponse, error)", "return nil, aylis.ApiNotImplemented()"),
                Shape::Open => (format!("req {req}, socket *aylis.ApiSocket, {ctx}"), "error", "return aylis.ApiNotImplemented()"),
                Shape::Close => (format!("req {req}, socket *aylis.ApiSocket, {ctx}"), "error", "return nil"),
                Shape::Message => (format!("req {req}, message aylis.ApiMessage, socket *aylis.ApiSocket, {ctx}"), "error", "return nil"),
                Shape::Auth => (format!("credentials aylis.ApiCredentials, {ctx}"), "(*aylis.ApiUser, error)", "return nil, aylis.ApiUnauthorized()"),
                Shape::Task => (ctx.to_string(), "error", "return nil"),
                Shape::Table => (format!("change *aylis.ApiChange, {ctx}"), "error", "return nil"),
            };
            format!("\n// {about}\nfunc ({class}) {name}({args}) {back} {{\n\t{body}\n}}\n")
        }
        Language::Cpp => {
            let body = match f.shape {
                Shape::Route | Shape::Open => "    throw aylis::ApiError::not_implemented();\n",
                Shape::Auth => "    throw aylis::ApiError::unauthorized();\n",
                _ => "",
            };
            format!("\n// {about}\n{} {{\n{}{body}}}\n", cpp_head(f), cpp_used(f.shape))
        }
        _ => {
            let body = match f.shape {
                Shape::Route | Shape::Open => "  raise EApiError.NotImplemented;\n",
                Shape::Auth => "  raise EApiError.Unauthorized;\n",
                _ => "",
            };
            let back = if matches!(f.shape, Shape::Route | Shape::Auth) { "  Result := nil;\n" } else { "" };
            format!("{}\nbegin\n{back}{body}end;\n", pas_head(f))
        }
    }
}

/// Um texto dentro de um `/** */`.
fn closed(text: &str) -> String {
    text.replace("*/", "* /")
}

/// Um texto dentro de um `<summary>`.
fn xml(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;")
}

// ---------------------------------------------------------------------------
// Os campos do pedido

/// O nome do leitor de cada tipo no `ApiValues` das linguagens, em minúsculas.
fn reader(kind: ParamType) -> &'static str {
    match kind {
        ParamType::Text => "text",
        ParamType::Integer => "integer",
        ParamType::Number => "number",
        ParamType::Boolean => "boolean",
        ParamType::Date => "date",
        ParamType::List => "list",
        ParamType::Object => "object",
        ParamType::File => "file",
        ParamType::Files => "files",
    }
}

/// O tipo do campo (o que sempre vem).
fn field_type(language: Language, kind: ParamType) -> &'static str {
    let at = match kind {
        ParamType::Text => 0,
        ParamType::Integer => 1,
        ParamType::Number => 2,
        ParamType::Boolean => 3,
        ParamType::Date => 4,
        ParamType::List => 5,
        ParamType::Object => 6,
        ParamType::File => 7,
        ParamType::Files => 8,
    };
    let names: [&str; 9] = match language {
        Language::Python => ["str", "int", "float", "bool", "datetime.date", "list", "dict", "ApiFile", "list"],
        Language::TypeScript => ["string", "number", "number", "boolean", "string", "Json[]", "{ [key: string]: Json }", "ApiFile", "ApiFile[]"],
        Language::CSharp => ["string", "long", "double", "bool", "DateOnly", "JsonArray", "JsonObject", "ApiFile", "List<ApiFile>"],
        Language::Java => ["String", "Long", "Double", "Boolean", "LocalDate", "List<Object>", "Map<String, Object>", "ApiFile", "List<ApiFile>"],
        Language::Go => ["string", "int64", "float64", "bool", "time.Time", "[]any", "map[string]any", "*aylis.ApiFile", "[]*aylis.ApiFile"],
        Language::Cpp => ["std::string", "long long", "double", "bool", "std::string", "aylis::Json", "aylis::Json", "aylis::ApiFile", "std::vector<aylis::ApiFile>"],
        _ => ["string", "Int64", "Double", "Boolean", "TDateTime", "TJSONArray", "TJSONObject", "TApiFile", "TApiFiles"],
    };
    names[at]
}

fn upper(name: &str) -> String {
    let mut c = name.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// O nome do campo na linguagem: `nome_completo`, ou `NomeCompleto` onde o público é maiúsculo.
fn field(language: Language, p: &Param) -> String {
    let name = p.field();
    match language {
        Language::CSharp | Language::Go => crate::bindings::pascal(&name),
        Language::Pascal => {
            let name = crate::bindings::pascal(&name);
            if hosts::PASCAL_WORDS.split_whitespace().any(|w| w.eq_ignore_ascii_case(&name)) { name + "_" } else { name }
        }
        // O construtor gerado recebe os `values`.
        Language::Cpp if name == "values" => "values_".into(),
        _ => free(name, words(language)),
    }
}

fn all(units: &[Unit]) -> impl Iterator<Item = (&Unit, &Function)> {
    units.iter().flat_map(|u| u.functions.iter().map(move |f| (u, f)))
}

fn requests(units: &[Unit]) -> impl Iterator<Item = &Request> {
    units.iter().flat_map(|u| &u.requests)
}

/// Como cada forma se registra: `onApiRoute`, `onApiSocket` (abrir e fechar), `onApiMessage`...
fn registrar(shape: Shape) -> &'static str {
    match shape {
        Shape::Route => "Route",
        Shape::Open | Shape::Close => "Socket",
        Shape::Message => "Message",
        Shape::Auth => "Auth",
        Shape::Task => "Task",
        Shape::Table => "Table",
    }
}

// ---------------------------------------------------------------------------
// Python

fn python_requests(units: &[Unit]) -> String {
    let lang = Language::Python;
    let mut t = format!("\"\"\"O pedido de cada rota, já conferido. {}\"\"\"\n\nimport datetime  # noqa: F401\nfrom typing import Optional  # noqa: F401\n\nfrom aylis_client import ApiFile, ApiValues  # noqa: F401\n", MARK.replace('"', "'"));
    for r in requests(units) {
        t.push_str(&format!("\n\nclass {}:\n    \"\"\"{}\"\"\"\n\n    def __init__(self, values: ApiValues):\n", r.name, r.label));
        for p in &r.params {
            if !p.description.is_empty() {
                t.push_str(&format!("        #: {}\n", one_line(&p.description)));
            }
            let ty = field_type(lang, p.kind);
            let ty = if p.always() || p.kind == ParamType::Files { ty.to_string() } else { format!("Optional[{ty}]") };
            let read = match p.kind {
                ParamType::Date | ParamType::File | ParamType::Files => reader(p.kind),
                _ => "get",
            };
            t.push_str(&format!("        self.{}: {ty} = values.{read}(\"{}\")\n", field(lang, p), p.name));
        }
        if r.params.is_empty() {
            t.push_str("        del values\n");
        }
    }
    t
}

fn python_routes(units: &[Unit]) -> String {
    let mut t = format!("\"\"\"O registro das funções da API. {}\"\"\"\n\nfrom . import requests\n", MARK.replace('"', "'"));
    for u in units {
        t.push_str(&format!("from . import {}\n", u.module));
    }
    t.push_str("\n\ndef register(aylis):\n    _ = requests\n");
    for (u, f) in all(units) {
        let call = format!("{}.{}", u.module, f.name);
        let call = match f.shape {
            Shape::Auth | Shape::Task | Shape::Table => call,
            Shape::Message => format!("lambda values, message, socket, ctx: {call}(requests.{}(values), message, socket, ctx)", f.request),
            Shape::Route => format!("lambda values, ctx: {call}(requests.{}(values), ctx)", f.request),
            _ => format!("lambda values, socket, ctx: {call}(requests.{}(values), socket, ctx)", f.request),
        };
        t.push_str(&format!("    aylis.on_api(\"{}.{}\", {call})\n", u.form, f.name));
    }
    t
}

// ---------------------------------------------------------------------------
// TypeScript

fn ts_requests(units: &[Unit]) -> String {
    let lang = Language::TypeScript;
    let mut t = format!("// O pedido de cada rota, já conferido. {MARK}\n\nimport type {{ ApiFile, ApiValues, Json }} from \"../aylis.ts\";\n");
    for r in requests(units) {
        let (mut fields, mut reads) = (String::new(), String::new());
        for p in &r.params {
            if !p.description.is_empty() {
                fields.push_str(&format!("    /** {} */\n", closed(&one_line(&p.description))));
            }
            let ty = field_type(lang, p.kind);
            let ty = if p.always() || p.kind == ParamType::Files { ty.to_string() } else { format!("{ty} | null") };
            fields.push_str(&format!("    readonly {}: {ty};\n", field(lang, p)));
            let read = match p.kind {
                ParamType::File if p.always() => format!("values.file(\"{}\")!", p.name),
                ParamType::File | ParamType::Files => format!("values.{}(\"{}\")", reader(p.kind), p.name),
                _ => format!("values.get(\"{}\") as {ty}", p.name),
            };
            reads.push_str(&format!("        this.{} = {read};\n", field(lang, p)));
        }
        if r.params.is_empty() {
            reads.push_str("        void values;\n");
        }
        t.push_str(&format!("\n/** {} */\nexport class {} {{\n{fields}\n    constructor(values: ApiValues) {{\n{reads}    }}\n}}\n", closed(&r.label), r.name));
    }
    t.push_str("\nexport type { ApiFile, Json };\n");
    t
}

fn ts_routes(units: &[Unit]) -> String {
    let mut t = format!("// O registro das funções da API. {MARK}\n\nimport type {{ Aylis }} from \"../aylis.ts\";\nimport * as requests from \"./requests.ts\";\n");
    for u in units {
        t.push_str(&format!("import * as {0} from \"./{0}.ts\";\n", u.module));
    }
    t.push_str("\nexport function registerApi(aylis: Aylis) {\n    void requests;\n");
    for (u, f) in all(units) {
        let call = format!("{}.{}", u.module, f.name);
        let call = match f.shape {
            Shape::Auth | Shape::Task | Shape::Table => call,
            Shape::Message => format!("(values, message, socket, ctx) => {call}(new requests.{}(values), message, socket, ctx)", f.request),
            Shape::Route => format!("(values, ctx) => {call}(new requests.{}(values), ctx)", f.request),
            _ => format!("(values, socket, ctx) => {call}(new requests.{}(values), socket, ctx)", f.request),
        };
        t.push_str(&format!("    aylis.onApi{}(\"{}.{}\", {call});\n", registrar(f.shape), u.form, f.name));
    }
    t.push_str("}\n");
    t
}

// ---------------------------------------------------------------------------
// C#

fn cs_requests(units: &[Unit]) -> String {
    let lang = Language::CSharp;
    let mut t = format!("// O pedido de cada rota, já conferido. {MARK}\n\nusing System.Text.Json.Nodes;\nusing AylisClient;\n\nnamespace App.Api;\n");
    for r in requests(units) {
        let (mut fields, mut reads) = (String::new(), String::new());
        for p in &r.params {
            if !p.description.is_empty() {
                fields.push_str(&format!("    /// <summary>{}</summary>\n", xml(&one_line(&p.description))));
            }
            let (ty, name, read) = (field_type(lang, p.kind), field(lang, p), format!("values.{}(\"{}\")", upper(reader(p.kind)), p.name));
            let always = p.always() || p.kind == ParamType::Files;
            fields.push_str(&format!("    public {ty}{} {name} {{ get; }}\n", if always { "" } else { "?" }));
            reads.push_str(&format!("        {name} = {};\n", if always { read } else { format!("values.Has(\"{}\") ? {read} : null", p.name) }));
        }
        t.push_str(&format!("\n/// <summary>{}</summary>\npublic sealed class {1}\n{{\n{fields}\n    public {1}(ApiValues values)\n    {{\n{reads}    }}\n}}\n", xml(&r.label), r.name));
    }
    t
}

fn cs_routes(units: &[Unit]) -> String {
    let mut t = format!("// O registro das funções da API. {MARK}\n\nusing AylisClient;\n\nnamespace App.Api;\n\npublic static class AllRoutes\n{{\n    public static void Register(Aylis aylis)\n    {{\n");
    for (u, f) in all(units) {
        let call = format!("{}Api.{}", u.class, f.name);
        let call = match f.shape {
            Shape::Auth | Shape::Task | Shape::Table => call,
            Shape::Message => format!("(values, message, socket, ctx) => {call}(new {}(values), message, socket, ctx)", f.request),
            Shape::Route => format!("(values, ctx) => {call}(new {}(values), ctx)", f.request),
            _ => format!("(values, socket, ctx) => {call}(new {}(values), socket, ctx)", f.request),
        };
        t.push_str(&format!("        aylis.OnApi{}(\"{}.{}\", {call});\n", registrar(f.shape), u.form, f.name));
    }
    t.push_str("    }\n}\n");
    t
}

// ---------------------------------------------------------------------------
// Java

fn java_requests(units: &[Unit]) -> String {
    let lang = Language::Java;
    let mut t = format!(
        "// O pedido de cada rota, já conferido. {MARK}\n\npackage api;\n\nimport dev.aylis.ApiFile;\nimport dev.aylis.ApiValues;\nimport java.time.LocalDate;\nimport java.util.List;\nimport java.util.Map;\n\npublic final class Requests {{\n    private Requests() {{\n    }}\n"
    );
    for r in requests(units) {
        let (mut fields, mut reads) = (String::new(), String::new());
        for p in &r.params {
            let optional = if p.always() || p.kind == ParamType::Files { "" } else { " (null: não veio)" };
            if !p.description.is_empty() || !optional.is_empty() {
                fields.push_str(&format!("        /** {}{optional} */\n", closed(&one_line(&p.description))));
            }
            fields.push_str(&format!("        public final {} {};\n", field_type(lang, p.kind), field(lang, p)));
            reads.push_str(&format!("            {} = values.{}(\"{}\");\n", field(lang, p), if p.kind == ParamType::Boolean { "bool" } else { reader(p.kind) }, p.name));
        }
        t.push_str(&format!("\n    /** {} */\n    public static final class {1} {{\n{fields}\n        public {1}(ApiValues values) {{\n{reads}        }}\n    }}\n", closed(&r.label), r.name));
    }
    t.push_str("}\n");
    t
}

fn java_routes(units: &[Unit]) -> String {
    let mut t = format!("// O registro das funções da API. {MARK}\n\npackage api;\n\nimport dev.aylis.Aylis;\n\npublic final class Routes {{\n    private Routes() {{\n    }}\n\n    public static void register(Aylis aylis) {{\n");
    for (u, f) in all(units) {
        let call = format!("{}Api.{}", u.class, f.name);
        let call = match f.shape {
            Shape::Auth | Shape::Task | Shape::Table => format!("{}Api::{}", u.class, f.name),
            Shape::Message => format!("(values, message, socket, ctx) -> {call}(new Requests.{}(values), message, socket, ctx)", f.request),
            Shape::Route => format!("(values, ctx) -> {call}(new Requests.{}(values), ctx)", f.request),
            _ => format!("(values, socket, ctx) -> {call}(new Requests.{}(values), socket, ctx)", f.request),
        };
        t.push_str(&format!("        aylis.onApi{}(\"{}.{}\", {call});\n", registrar(f.shape), u.form, f.name));
    }
    t.push_str("    }\n}\n");
    t
}

// ---------------------------------------------------------------------------
// Go

fn go_requests(units: &[Unit]) -> String {
    let lang = Language::Go;
    let dates = requests(units).flat_map(|r| &r.params).any(|p| p.kind == ParamType::Date);
    let mut t = format!("// O pedido de cada rota, já conferido. {MARK}\n\npackage api\n\nimport (\n\t\"aylis.dev/cliente/aylis\"\n{})\n\nvar _ = aylis.Log\n", if dates { "\t\"time\"\n" } else { "" });
    for r in requests(units) {
        let (mut fields, mut reads) = (String::new(), String::new());
        for p in &r.params {
            let (ty, name, read) = (field_type(lang, p.kind), field(lang, p), upper(reader(p.kind)));
            if !p.description.is_empty() {
                fields.push_str(&format!("\t// {}\n", one_line(&p.description)));
            }
            // As listas, os mapas e os arquivos já podem ficar sem valor (nil).
            let pointer = !p.always() && !matches!(p.kind, ParamType::List | ParamType::Object | ParamType::File | ParamType::Files);
            fields.push_str(&format!("\t{name} {}{ty}\n", if pointer { "*" } else { "" }));
            reads.push_str(&if pointer { format!("\t\t{name}: aylis.ApiOptional(values, \"{}\", values.{read}),\n", p.name) } else { format!("\t\t{name}: values.{read}(\"{}\"),\n", p.name) });
        }
        t.push_str(&format!("\n// {0}: {1}\ntype {0} struct {{\n{fields}}}\n\nfunc new{0}(values *aylis.ApiValues) {0} {{\n\treturn {0}{{\n{reads}\t}}\n}}\n", r.name, r.label));
    }
    t
}

fn go_routes(units: &[Unit]) -> String {
    let mut t = format!("// O registro das funções da API. {MARK}\n\npackage api\n\nimport \"aylis.dev/cliente/aylis\"\n\n// Register registra as funções da API.\nfunc Register(app *aylis.Aylis) {{\n");
    for (u, f) in all(units) {
        let (call, ctx) = (format!("{}{{}}.{}", u.class, f.name), "ctx *aylis.ApiContext");
        let call = match f.shape {
            Shape::Auth | Shape::Task | Shape::Table => call,
            Shape::Message => format!("func(values *aylis.ApiValues, message aylis.ApiMessage, socket *aylis.ApiSocket, {ctx}) error {{\n\t\treturn {call}(new{}(values), message, socket, ctx)\n\t}}", f.request),
            Shape::Route => format!("func(values *aylis.ApiValues, {ctx}) (*aylis.ApiResponse, error) {{ return {call}(new{}(values), ctx) }}", f.request),
            _ => format!("func(values *aylis.ApiValues, socket *aylis.ApiSocket, {ctx}) error {{\n\t\treturn {call}(new{}(values), socket, ctx)\n\t}}", f.request),
        };
        t.push_str(&format!("\tapp.OnApi{}(\"{}.{}\", {call})\n", registrar(f.shape), u.form, f.name));
    }
    t.push_str("}\n");
    t
}

// ---------------------------------------------------------------------------
// C++

fn cpp_head(f: &Function) -> String {
    let (name, ctx) = (&f.name, "aylis::ApiContext& ctx");
    let req = format!("const api::{}& req", f.request);
    match f.shape {
        Shape::Route => format!("aylis::ApiResponse {name}({req}, {ctx})"),
        Shape::Open | Shape::Close => format!("void {name}({req}, aylis::ApiSocket& socket, {ctx})"),
        Shape::Message => format!("void {name}({req}, const aylis::ApiMessage& message, aylis::ApiSocket& socket, {ctx})"),
        Shape::Auth => format!("aylis::ApiUser {name}(const aylis::ApiCredentials& credentials, {ctx})"),
        Shape::Task => format!("void {name}({ctx})"),
        Shape::Table => format!("void {name}(aylis::ApiChange& change, {ctx})"),
    }
}

fn cpp_used(shape: Shape) -> String {
    let names: &[&str] = match shape {
        Shape::Route => &["req", "ctx"],
        Shape::Open | Shape::Close => &["req", "socket", "ctx"],
        Shape::Message => &["req", "message", "socket", "ctx"],
        Shape::Auth => &["credentials", "ctx"],
        Shape::Task => &["ctx"],
        Shape::Table => &["change", "ctx"],
    };
    names.iter().map(|n| format!("    (void){n};\n")).collect()
}

fn cpp_requests(units: &[Unit]) -> String {
    let lang = Language::Cpp;
    let mut t = format!("// O pedido de cada rota, já conferido. {MARK}\n\n#pragma once\n\n#include <optional>\n#include <string>\n#include <vector>\n\n#include \"../aylis.hpp\"\n\nnamespace api {{\n");
    for r in requests(units) {
        let (mut fields, mut reads) = (String::new(), Vec::new());
        for p in &r.params {
            let (ty, name) = (field_type(lang, p.kind), field(lang, p));
            if !p.description.is_empty() {
                fields.push_str(&format!("    // {}\n", one_line(&p.description)));
            }
            let optional = !p.always() && p.kind != ParamType::Files;
            fields.push_str(&if optional { format!("    std::optional<{ty}> {name};\n") } else { format!("    {ty} {name};\n") });
            reads.push(if optional { format!("{name}(values.optional(\"{}\", &aylis::ApiValues::{}))", p.name, reader(p.kind)) } else { format!("{name}(values.{}(\"{}\"))", reader(p.kind), p.name) });
        }
        let reads = if reads.is_empty() { " { (void)values; }".to_string() } else { format!("\n        : {} {{}}", reads.join(",\n          ")) };
        t.push_str(&format!("\n// {}\nstruct {1} {{\n{fields}\n    explicit {1}(const aylis::ApiValues& values){reads}\n}};\n", r.label, r.name));
    }
    t.push_str("\n}  // namespace api\n");
    t
}

fn cpp_routes(units: &[Unit]) -> String {
    let mut t = format!("// As funções da API e o registro delas. {MARK}\n\n#pragma once\n\n#include \"requests.hpp\"\n\n");
    for u in units {
        t.push_str(&format!("namespace api_{} {{\n", u.module));
        u.functions.iter().for_each(|f| t.push_str(&format!("{};\n", cpp_head(f))));
        t.push_str(&format!("}}  // namespace api_{}\n\n", u.module));
    }
    t.push_str("inline void register_api(aylis::Aylis& app) {\n");
    for (u, f) in all(units) {
        let call = format!("api_{}::{}", u.module, f.name);
        let (v, ctx) = ("const aylis::ApiValues& values", "aylis::ApiContext& ctx");
        let req = format!("api::{}(values)", f.request);
        let call = match f.shape {
            Shape::Auth | Shape::Task | Shape::Table => call,
            Shape::Message => format!("[]({v}, const aylis::ApiMessage& message, aylis::ApiSocket& socket, {ctx}) {{ {call}({req}, message, socket, ctx); }}"),
            Shape::Route => format!("[]({v}, {ctx}) {{ return {call}({req}, ctx); }}"),
            _ => format!("[]({v}, aylis::ApiSocket& socket, {ctx}) {{ {call}({req}, socket, ctx); }}"),
        };
        t.push_str(&format!("    app.on_api_{}(\"{}.{}\", {call});\n", registrar(f.shape).to_lowercase(), u.form, f.name));
    }
    t.push_str("}\n");
    t
}

// ---------------------------------------------------------------------------
// Free Pascal

fn pas_requests(units: &[Unit]) -> String {
    let lang = Language::Pascal;
    let (mut types, mut bodies) = (String::new(), String::new());
    for r in requests(units) {
        let (mut fields, mut reads) = (String::new(), String::new());
        for p in &r.params {
            let (ty, name) = (field_type(lang, p.kind), field(lang, p));
            // Um opcional simples é um Variant (Null: não veio); os outros, nil.
            let variant = !p.always() && !matches!(p.kind, ParamType::List | ParamType::Object | ParamType::File | ParamType::Files);
            if !p.description.is_empty() {
                fields.push_str(&format!("    {{ {} }}\n", one_line(&p.description).replace(['{', '}'], "|")));
            }
            fields.push_str(&format!("    {name}: {};\n", if variant { "Variant" } else { ty }));
            let read = match (variant, p.kind) {
                (true, ParamType::Date) => "OptionalDate".to_string(),
                (true, _) => "Optional".to_string(),
                _ => format!("As{}", upper(reader(p.kind))),
            };
            reads.push_str(&format!("  {name} := Values.{read}('{}');\n", p.name));
        }
        types.push_str(&format!("\n  {{ {} }}\n  T{} = class\n{fields}    constructor Create(Values: TApiValues);\n  end;\n", r.label.replace(['{', '}'], "|"), r.name));
        bodies.push_str(&format!("constructor T{}.Create(Values: TApiValues);\nbegin\n{reads}end;\n\n", r.name));
    }
    let types = if types.is_empty() { String::new() } else { format!("\ntype{types}") };
    format!("{{ O pedido de cada rota, já conferido. {MARK} }}\nunit apirequests;\n\n{{$mode objfpc}}{{$H+}}\n\ninterface\n\nuses\n  Variants, fpjson, aylis;\n{types}\nimplementation\n\n{bodies}end.\n")
}

fn pas_routes(units: &[Unit]) -> String {
    let (mut bodies, mut registers) = (String::new(), String::new());
    for (u, f) in all(units) {
        // Dois DataModules podem ter funções com o mesmo nome.
        let (call, own) = (format!("api_{}.{}", u.module, f.name), format!("{}_{}", u.class, f.name));
        registers.push_str(&format!("  Aylis.OnApi{}('{}.{}', @{});\n", registrar(f.shape), u.form, f.name, if f.request.is_empty() { &call } else { &own }));
        if f.request.is_empty() {
            continue;
        }
        let (head, args) = match f.shape {
            Shape::Route => (format!("function {own}(Values: TApiValues; Ctx: TApiContext): TApiResponse;"), "Req, Ctx"),
            Shape::Message => (format!("procedure {own}(Values: TApiValues; Msg: TApiMessage; Socket: TApiSocket; Ctx: TApiContext);"), "Req, Msg, Socket, Ctx"),
            _ => (format!("procedure {own}(Values: TApiValues; Socket: TApiSocket; Ctx: TApiContext);"), "Req, Socket, Ctx"),
        };
        let result = if f.shape == Shape::Route { "Result := " } else { "" };
        bodies.push_str(&format!("{head}\nvar\n  Req: T{0};\nbegin\n  Req := T{0}.Create(Values);\n  try\n    {result}{call}({args});\n  finally\n    Req.Free;\n  end;\nend;\n\n", f.request));
    }
    let uses: Vec<String> = units.iter().map(|u| format!("api_{}", u.module)).collect();
    format!("{{ O registro das funções da API. {MARK} }}\nunit apiroutes;\n\n{{$mode objfpc}}{{$H+}}\n\ninterface\n\nuses\n  aylis;\n\nprocedure RegisterApi(Aylis: TAylis);\n\nimplementation\n\nuses\n  apirequests, {};\n\n{bodies}procedure RegisterApi(Aylis: TAylis);\nbegin\n{registers}end;\n\nend.\n", uses.join(", "))
}
