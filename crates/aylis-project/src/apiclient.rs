//! O cliente das APIs que o projeto usa (`api_clients` do `.aylisproj`): uma função tipada por rota,
//! na linguagem do projeto. Em Rust e em TypeScript, `generated/clients/<nome>`; nas outras
//! ([`hosts`]), `src/clients`, onde o compilador de cada uma acha os fontes.
//!
//! A fonte é a documentação OpenAPI da API, guardada no projeto em `apis/<nome>.json`. Com o projeto
//! da API por perto, ela é refeita a cada "Gerar código"; sem ele (outro computador, o servidor de
//! compilação), vale a guardada. Serve também para uma API que não é do Aylis.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use aylis_api::model::{self, is_identifier};
use serde_json::Value;

use crate::bindings::{pascal, rust_ident};
use crate::{ApiClient, Language, Project, codegen};

pub(crate) mod hosts;

/// Onde a documentação guardada fica no projeto.
pub fn document_file(project: &Project, client: &ApiClient) -> PathBuf {
    project.file(&format!("apis/{}.json", client.name))
}

/// O documento OpenAPI das rotas de um projeto.
pub fn document_of(api: &Project) -> Result<Value, String> {
    let layouts = crate::apigen::layouts(api);
    let server = layouts.iter().find_map(|(_, l)| model::server_in(l)).ok_or_else(|| format!("{} não tem uma API (um ApiServer)", api.name))?;
    let modules = crate::apigen::modules(api);
    let providers: Vec<_> = layouts.iter().flat_map(|(_, l)| model::providers_in(l)).collect();
    Ok(aylis_api::openapi::document(&server, &modules, &providers, &server.origin()))
}

/// Lê a documentação de uma fonte: o `.aylisproj` da API ou um OpenAPI em JSON.
pub(crate) fn read_source(path: &Path) -> Result<Value, String> {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("aylisproj")) {
        return document_of(&Project::open(path)?);
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let document: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: não é um JSON: {e}", path.display()))?;
    if !document["openapi"].as_str().is_some_and(|v| v.starts_with("3.")) || !document["paths"].is_object() {
        return Err(format!("{} não é uma documentação OpenAPI 3", path.display()));
    }
    Ok(document)
}

/// A fonte de um cliente no disco; `None`: só há a documentação guardada.
fn source_path(project: &Project, client: &ApiClient) -> Option<PathBuf> {
    let source = client.source.trim();
    (!source.is_empty()).then(|| project.dir().join(source))
}

/// Refaz a documentação guardada dos clientes que têm a fonte por perto.
pub fn refresh(project: &Project) -> Result<Vec<PathBuf>, String> {
    let mut written = Vec::new();
    for client in &project.api_clients {
        check_name(&client.name)?;
        let Some(source) = source_path(project, client).filter(|p| p.is_file()) else { continue };
        let document = read_source(&source)?;
        let file = document_file(project, client);
        if codegen::write_changed(&file, &(serde_json::to_string_pretty(&document).map_err(|e| e.to_string())? + "\n"))? {
            written.push(file);
        }
    }
    Ok(written)
}

fn check_name(name: &str) -> Result<(), String> {
    let ok = is_identifier(name) && name.chars().all(|c| !c.is_ascii_uppercase()) && name != "mod" && rust_ident(name) == name;
    if ok { Ok(()) } else { Err(format!("nome de API inválido: '{name}' (letras minúsculas, números e _)")) }
}

/// Acrescenta uma API ao projeto (sem gravar o `.aylisproj`). `name` vazio: o do projeto ou do
/// arquivo. Devolve o nome.
pub fn add(project: &mut Project, name: &str, source: &Path) -> Result<String, String> {
    let document = read_source(source)?;
    let own = match name.trim() {
        "" => source.file_stem().map(|s| snake(&s.to_string_lossy())).unwrap_or_default(),
        n => n.to_string(),
    };
    check_name(&own)?;
    if project.api_clients.iter().any(|c| c.name == own) {
        return Err(format!("o projeto já usa uma API com o nome {own}"));
    }
    let client = ApiClient { name: own.clone(), source: relative(&project.dir(), source) };
    codegen::write(&document_file(project, &client), &(serde_json::to_string_pretty(&document).map_err(|e| e.to_string())? + "\n"))?;
    project.api_clients.push(client);
    Ok(own)
}

/// Tira uma API do projeto, com a documentação guardada (sem gravar o `.aylisproj`).
pub fn remove(project: &mut Project, name: &str) -> Result<(), String> {
    let at = project.api_clients.iter().position(|c| c.name == name).ok_or_else(|| format!("o projeto não usa uma API com o nome {name}"))?;
    let client = project.api_clients.remove(at);
    match std::fs::remove_file(document_file(project, &client)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", document_file(project, &client).display())),
        _ => Ok(()),
    }
}

/// `to` a partir da pasta `from`, com `/`: o projeto vai para outro computador. Noutra unidade, o
/// caminho inteiro.
fn relative(from: &Path, to: &Path) -> String {
    let full = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let (from, to) = (full(from), full(to));
    let (a, b): (Vec<_>, Vec<_>) = (from.components().collect(), to.components().collect());
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if same == 0 {
        return to.display().to_string();
    }
    let up = std::iter::repeat_n("..".to_string(), a.len() - same);
    up.chain(b[same..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned())).collect::<Vec<_>>().join("/")
}

/// O cliente lido da documentação guardada.
pub fn load(project: &Project, client: &ApiClient) -> Result<Client, String> {
    let file = document_file(project, client);
    if !file.is_file() {
        return Err(format!("falta a documentação da API {} ({}): abra Projeto → APIs usadas… e clique em Atualizar, com o projeto da API neste computador", client.name, file.display()));
    }
    Ok(Client::read(&client.name, &read_source(&file)?))
}

/// O que cada API usada precisa: a feature do `WebSocketClient` quando há uma rota WebSocket.
pub(crate) fn features(project: &Project) -> Vec<&'static str> {
    if project.api_clients.is_empty() {
        return Vec::new();
    }
    let sockets = project.api_clients.iter().filter_map(|c| load(project, c).ok()).any(|c| c.groups.iter().flat_map(|g| &g.calls).any(|c| c.kind == Kind::WebSocket));
    if sockets { vec!["http", "websocket"] } else { vec!["http"] }
}

/// O cliente na linguagem: o arquivo, dentro da pasta do código, e o texto.
fn render(client: &Client, language: Language) -> (String, String) {
    let (name, api) = (&client.name, pascal(&client.name));
    match language {
        Language::Rust => (format!("generated/clients/{name}.rs"), rust(client)),
        Language::TypeScript => (format!("generated/clients/{name}.ts"), typescript(client)),
        Language::Python => (format!("src/clients/{name}.py"), hosts::python(client)),
        Language::CSharp => (format!("src/Clients/{api}.cs"), hosts::csharp(client)),
        Language::Java => (format!("src/clients/{api}.java"), hosts::java(client)),
        Language::Go => (format!("src/clients/{name}/{name}.go"), hosts::go(client)),
        Language::Cpp => (format!("src/clients/{name}.hpp"), hosts::cpp(client)),
        Language::Pascal => (format!("src/clients/{}.pas", hosts::pascal_unit(name)), hosts::free_pascal(client)),
    }
}

/// Gera os clientes na linguagem do projeto. `false`: não há nenhum (e os de antes saem).
pub(crate) fn generate(project: &Project, written: &mut Vec<PathBuf>) -> Result<bool, String> {
    let code = project.code_dir();
    let mut kept: Vec<PathBuf> = Vec::new();
    for client in &project.api_clients {
        check_name(&client.name)?;
        let (file, text) = render(&load(project, client)?, project.language);
        kept.push(code.join(file));
        if codegen::write_changed(&kept[kept.len() - 1], &text)? {
            written.push(kept[kept.len() - 1].clone());
        }
    }
    if project.language == Language::Rust && !kept.is_empty() {
        let mut text = String::from("//! Os clientes das APIs que o projeto usa. Gerado pela IDE do Aylis: não edite.\n");
        for c in &project.api_clients {
            text.push_str(&format!("\npub mod {0};\npub use {0}::{1};\n", c.name, pascal(&c.name)));
        }
        let path = code.join("generated/clients/mod.rs");
        if codegen::write_changed(&path, &text)? {
            written.push(path.clone());
        }
        kept.push(path);
    }
    // Os das APIs que saíram do projeto. Em `src/` pode haver arquivo do usuário: só sai o que tem a
    // marca da geração.
    let dir = code.join(match project.language {
        Language::Rust | Language::TypeScript => "generated/clients",
        Language::CSharp => "src/Clients",
        _ => "src/clients",
    });
    let mut files = Vec::new();
    let mut stack = vec![dir.clone()];
    while let Some(at) = stack.pop() {
        for entry in std::fs::read_dir(&at).into_iter().flatten().flatten() {
            if entry.file_type().is_ok_and(|t| t.is_dir()) { stack.push(entry.path()) } else { files.push(entry.path()) }
        }
    }
    for old in files.into_iter().filter(|f| !kept.contains(f)) {
        let ours = dir.starts_with(code.join("generated")) || std::fs::read_to_string(&old).is_ok_and(|t| t.lines().take(4).any(|l| l.contains(hosts::MARK)));
        if ours {
            std::fs::remove_file(&old).map_err(|e| format!("{}: {e}", old.display()))?;
            // A pasta do pacote (Go), se ficou vazia.
            if let Some(parent) = old.parent().filter(|p| *p != dir) {
                let _ = std::fs::remove_dir(parent);
            }
        }
    }
    Ok(!project.api_clients.is_empty())
}

/// Um exemplo de uso na linguagem do projeto, para copiar.
pub fn sample(client: &Client, language: Language) -> String {
    let api = pascal(&client.name);
    let first = client.groups.iter().flat_map(|g| g.calls.iter().map(move |c| (g, c))).find(|(_, c)| c.kind == Kind::Request);
    match language {
        Language::TypeScript => {
            let call = first.map(|(g, c)| format!("\nconst resposta = await api.{}.{}({});", camel(&g.name), camel(&c.name), if c.inputs() == 0 { "" } else { "{ /* os parâmetros */ }" })).unwrap_or_default();
            format!("import {{ {api} }} from \"../../generated/clients/{}.ts\";\n\nconst api = new {api}(\"{}\");\napi.signIn(token);{call}\n", client.name, client.origin)
        }
        Language::Python | Language::CSharp | Language::Java | Language::Go | Language::Cpp | Language::Pascal => host_sample(client, language, first),
        Language::Rust => {
            let call = first
                .map(|(g, c)| {
                    let request = if c.inputs() == 0 { String::new() } else { format!(", clients::{}::{}::{} {{ {} }}", client.name, rust_ident(&g.name), c.request_type(), if c.has_default() { "..Default::default()" } else { "/* os campos */" }) };
                    let request = if c.body == Body::Bytes { format!("{request}, bytes") } else { request };
                    format!(
                        "\napi.{}().{}(ui{request}).then(ui, self.form.id, |ui, resposta| match resposta {{\n    Ok(resposta) => {{ /* use a resposta */ }}\n    Err(erro) => {{ aylis::prelude::show_message(ui, &erro.message); }},\n}});",
                        rust_ident(&g.name),
                        rust_ident(&c.name)
                    )
                })
                .unwrap_or_default();
            format!("// No form: um HttpClient (httpApi) com base_url = {}\nuse crate::generated::clients;\n\nlet api = clients::{api}::new(self.httpApi.id);\napi.sign_in(ui, &token);{call}\n", client.origin)
        }
    }
}

/// O exemplo das linguagens do protocolo: a função espera a resposta, e a recusa é um erro.
fn host_sample(client: &Client, language: Language, first: Option<(&Group, &Operation)>) -> String {
    let (name, api) = (&client.name, pascal(&client.name));
    // Os obrigatórios, pelo nome.
    let given = |case: fn(&str) -> String, c: &Operation| {
        let mut list: Vec<String> = c.params.iter().filter(|p| p.required).map(|p| case(&p.field)).collect();
        list.extend((c.body == Body::Bytes).then(|| case("content")));
        list
    };
    let same = |n: &str| n.to_string();
    let call = |case: fn(&str) -> String, args: fn(&str) -> String, options: Option<String>| {
        first.map(|(g, c)| {
            let mut list = given(args, c);
            list.extend(options.clone().filter(|_| c.params.iter().any(|p| !p.required)).map(|o| o.replace("{type}", &format!("{}{}Options", pascal(&g.name), pascal(&c.name)))));
            (case(&g.name), case(&c.name), list.join(", "), c.reply != Reply::Done)
        })
    };
    let at = format!("No form: um HttpClient (httpApi) com base_url = {}", client.origin);
    match language {
        Language::Python => {
            let run = call(same, same, None).map(|(g, f, a, r)| format!("\n    {}api.{g}.{f}({a})", if r { "resposta = " } else { "" })).unwrap_or_else(|| "\n    pass".into());
            format!("# {at}\nfrom aylis_client import ApiFault\nfrom clients.{name} import {api}\n\napi = {api}(frmX.httpApi)\napi.sign_in(token)\ntry:{run}\nexcept ApiFault as erro:\n    aylis.message_dlg(erro.message, \"error\")\n")
        }
        Language::CSharp => {
            let run = call(pascal, camel, None).map(|(g, f, a, r)| format!("\n    {}api.{}.{f}({a});", if r { "var resposta = " } else { "" }, if g == api { format!("{g}Routes") } else { g })).unwrap_or_default();
            format!("// {at}\nusing App.Clients;\n\nvar api = new {api}(FrmX.httpApi);\napi.SignIn(token);\ntry\n{{{run}\n}}\ncatch (ApiFault erro)\n{{\n    aylis.MessageDlg(erro.Message, \"error\");\n}}\n")
        }
        Language::Java => {
            let run = call(camel, camel, None).map(|(g, f, a, r)| format!("\n    {}api.{g}.{f}({a});", if r { "var resposta = " } else { "" })).unwrap_or_default();
            format!("// {at}\nimport clients.{api};\nimport dev.aylis.ApiFault;\n\nvar api = new {api}(frmX.httpApi);\napi.signIn(token);\ntry {{{run}\n}} catch (ApiFault erro) {{\n    aylis.messageDlg(erro.getMessage(), \"error\");\n}}\n")
        }
        Language::Go => {
            let run = call(pascal, camel, Some(format!("{name}.{{type}}{{}}"))).map(|(g, f, a, r)| format!("\n{}err := api.{g}.{f}({a})\nif err != nil {{\n\tapp.MessageDlg(err.Error(), \"error\")\n}}", if r { "resposta, " } else { "" })).unwrap_or_default();
            format!("// {at}\nimport \"app/src/clients/{name}\"\n\napi := {name}.New(app, frmX.httpApi)\napi.SignIn(token){run}\n")
        }
        Language::Cpp => {
            let run = call(same, same, None).map(|(g, f, a, r)| format!("\n    {}api.{g}.{f}({a});", if r { "auto resposta = " } else { "" })).unwrap_or_default();
            format!("// {at}\n#include \"../clients/{name}.hpp\"\n\nclients::{name}::{api} api(frmX->httpApi);\napi.sign_in(token);\ntry {{{run}\n}} catch (const aylis::ApiFault& erro) {{\n    app.message_dlg(erro.what(), \"error\");\n}}\n")
        }
        _ => {
            let run = call(pascal, pascal, None).map(|(g, f, a, r)| format!("\n  {}Api.{g}.{f}{};", if r { "Resposta := " } else { "" }, if a.is_empty() { a } else { format!("({a})") })).unwrap_or_default();
            format!("// {at}\nuses {};\n\nvar\n  Api: T{api};\n\nApi := {api}Api(httpApi);\nApi.SignIn(Token);\ntry{run}\nexcept\n  on Erro: EApiFault do\n    Aylis.MessageDlg(Erro.Message, 'error', ['ok']);\nend;\n", hosts::pascal_unit(name))
        }
    }
}

// ---------------------------------------------------------------------------
// A leitura do OpenAPI

/// Uma API: as rotas por grupo.
#[derive(Clone, Debug, Default)]
pub struct Client {
    pub name: String,
    pub title: String,
    /// Onde ela atende, segundo a documentação.
    pub origin: String,
    pub groups: Vec<Group>,
    /// O cabeçalho da chave de API, se ela aceita uma.
    pub key_header: Option<String>,
    pub basic: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Group {
    pub name: String,
    pub title: String,
    pub calls: Vec<Operation>,
    types: Vec<TypeDef>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Request,
    WebSocket,
    Events,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Body {
    #[default]
    None,
    /// Os campos são parâmetros da função.
    Fields,
    /// Um valor só (uma lista, por exemplo), no campo `body`.
    Whole,
    /// Os campos de um formulário (`multipart/form-data`), com os arquivos.
    Form,
    Bytes,
}

#[derive(Clone, Debug, Default, PartialEq)]
enum Reply {
    /// Só diz se deu certo.
    Done,
    Json(Ty),
    /// Um arquivo, ou algo que a documentação não descreve.
    #[default]
    Raw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Path,
    Query,
    Header,
    Body,
}

/// Uma rota.
#[derive(Clone, Debug, Default)]
pub struct Operation {
    pub name: String,
    pub kind: Kind,
    pub method: &'static str,
    pub path: String,
    summary: String,
    deprecated: bool,
    params: Vec<Input>,
    body: Body,
    content_type: String,
    reply: Reply,
}

impl Operation {
    fn inputs(&self) -> usize {
        self.params.len()
    }

    /// O pedido tem um valor padrão: uma data obrigatória não tem.
    fn has_default(&self) -> bool {
        self.params.iter().all(|p| !p.required || p.ty != Ty::Date)
    }

    fn request_type(&self) -> String {
        format!("{}Request", pascal(&self.name))
    }

    /// `GET /api/pedidos` ou `WS /api/conversa`.
    pub fn label(&self) -> String {
        let what = match self.kind {
            Kind::Request => self.method,
            Kind::WebSocket => "WS",
            Kind::Events => "SSE",
        };
        format!("{what} {}", self.path)
    }
}

#[derive(Clone, Debug)]
struct Input {
    /// O nome na API e o no código.
    wire: String,
    field: String,
    place: Place,
    ty: Ty,
    required: bool,
    about: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
enum Ty {
    Text,
    Int,
    Float,
    Bool,
    Date,
    #[default]
    Any,
    /// Um arquivo de um formulário.
    File,
    List(Box<Ty>),
    Named(String),
}

impl Ty {
    fn is_file(&self) -> bool {
        match self {
            Ty::File => true,
            Ty::List(of) => of.is_file(),
            _ => false,
        }
    }

    /// Fora de um formulário, um arquivo é um texto do JSON.
    fn without_file(self) -> Ty {
        match self {
            Ty::File => Ty::Text,
            Ty::List(of) => Ty::List(Box::new(of.without_file())),
            other => other,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Field {
    wire: String,
    ident: String,
    ty: Ty,
    optional: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum TypeDef {
    Struct(String, Vec<Field>),
    /// O mesmo formato de um tipo já escrito.
    Alias(String, String),
}

/// `Contas e usuários` → `contas_e_usuarios`, `listarTodos` → `listar_todos`.
pub(crate) fn snake(text: &str) -> String {
    let mut out = String::new();
    let mut lower = false;
    for c in text.chars() {
        let plain = match c.to_lowercase().next().unwrap_or(c) {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            other => other,
        };
        if c.is_uppercase() && lower {
            out.push('_');
        }
        lower = c.is_lowercase() || c.is_ascii_digit();
        if plain.is_ascii_alphanumeric() {
            out.push(plain);
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    let out = out.trim_matches('_');
    match out.chars().next() {
        None => "item".into(),
        Some(c) if c.is_ascii_digit() => format!("n{out}"),
        _ => out.to_string(),
    }
}

fn camel(name: &str) -> String {
    let p = pascal(name);
    p[..1].to_lowercase() + &p[1..]
}

/// `wanted`, ou ele com um número se já foi usado.
pub(crate) fn unique(wanted: String, used: &mut Vec<String>) -> String {
    let name = if used.contains(&wanted) { (2..).map(|n| format!("{wanted}{n}")).find(|n| !used.contains(n)).unwrap_or_default() } else { wanted };
    used.push(name.clone());
    name
}

pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").replace("*/", "* /")
}

/// Os tipos de um grupo enquanto ele é lido.
pub(crate) struct Types<'a> {
    document: &'a Value,
    defs: Vec<TypeDef>,
    used: Vec<String>,
    /// Os esquemas com nome (`$ref`) já escritos.
    refs: BTreeMap<String, Ty>,
}

impl<'a> Types<'a> {
    pub(crate) fn new(document: &'a Value) -> Self {
        Types { document, defs: Vec::new(), used: ["Routes", "String", "Vec", "Option", "Result", "Ok", "Err", "Some", "None"].map(String::from).to_vec(), refs: BTreeMap::new() }
    }

    /// O esquema de um `$ref` (só do próprio documento).
    fn target(&self, reference: &str) -> Option<Value> {
        self.document.pointer(reference.strip_prefix('#')?).cloned()
    }

    pub(crate) fn resolve(&self, schema: &Value) -> Value {
        let mut at = schema.clone();
        // Um `$ref` para outro `$ref`, sem dar voltas.
        for _ in 0..8 {
            match at["$ref"].as_str().and_then(|r| self.target(r)) {
                Some(next) => at = next,
                None => break,
            }
        }
        at
    }

    /// O tipo de um esquema; `name` é o do tipo novo, se ele for um objeto.
    fn ty(&mut self, schema: &Value, name: &str) -> Ty {
        if let Some(reference) = schema["$ref"].as_str() {
            if let Some(known) = self.refs.get(reference) {
                return known.clone();
            }
            // Enquanto é lido, quem aponta para ele mesmo fica com o JSON.
            self.refs.insert(reference.to_string(), Ty::Any);
            let own = pascal(&snake(reference.rsplit('/').next().unwrap_or(name)));
            let found = self.target(reference).map_or(Ty::Any, |s| self.ty(&s, &own));
            self.refs.insert(reference.to_string(), found.clone());
            return found;
        }
        match kind_of(schema) {
            "string" if schema["format"] == "date" => Ty::Date,
            "string" if schema["format"] == "binary" || (schema["contentMediaType"].is_string() && schema["contentEncoding"].is_null()) => Ty::File,
            "string" => Ty::Text,
            "integer" => Ty::Int,
            "number" => Ty::Float,
            "boolean" => Ty::Bool,
            "array" => Ty::List(Box::new(self.ty(&schema["items"], name))),
            _ => {
                let fields = self.fields(schema);
                if fields.is_empty() { Ty::Any } else { self.object(fields, name) }
            }
        }
    }

    /// Os campos de um objeto: (nome, esquema, obrigatório), também os de um `allOf`.
    pub(crate) fn fields(&self, schema: &Value) -> Vec<(String, Value, bool)> {
        let schema = self.resolve(schema);
        let mut out: Vec<(String, Value, bool)> = Vec::new();
        let required = |k: &str| schema["required"].as_array().is_some_and(|r| r.iter().any(|v| v == k));
        for part in schema["allOf"].as_array().into_iter().flatten() {
            for (k, v, r) in self.fields(part) {
                out.retain(|(o, ..)| *o != k);
                out.push((k.clone(), v, r || required(&k)));
            }
        }
        for (k, v) in schema["properties"].as_object().into_iter().flatten() {
            out.retain(|(o, ..)| o != k);
            out.push((k.clone(), v.clone(), required(k)));
        }
        out
    }

    fn object(&mut self, fields: Vec<(String, Value, bool)>, name: &str) -> Ty {
        // O nome é reservado antes dos tipos de dentro.
        let name = unique(name.to_string(), &mut self.used);
        let mut idents = Vec::new();
        let fields: Vec<Field> = fields
            .into_iter()
            .map(|(wire, schema, required)| {
                let ident = unique(snake(&wire), &mut idents);
                let ty = match self.ty(&schema, &format!("{name}{}", pascal(&ident))) {
                    // A data de uma resposta fica como a API mandou.
                    Ty::Date => Ty::Text,
                    ty => ty.without_file(),
                };
                Field { wire, ident, ty, optional: !required || nullable(&schema) }
            })
            .collect();
        let same = self.defs.iter().find_map(|d| match d {
            TypeDef::Struct(n, f) if *f == fields => Some(n.clone()),
            _ => None,
        });
        self.defs.push(match same {
            Some(other) => TypeDef::Alias(name.clone(), other),
            None => TypeDef::Struct(name.clone(), fields),
        });
        Ty::Named(name)
    }
}

/// O `type` do esquema (no 3.1 ele pode ser uma lista, com `null`).
pub(crate) fn kind_of(schema: &Value) -> &str {
    match &schema["type"] {
        Value::Array(kinds) => {
            let mut kinds = kinds.iter().filter_map(Value::as_str).filter(|k| *k != "null");
            match (kinds.next(), kinds.next()) {
                (Some(only), None) => only,
                _ => "",
            }
        }
        other => other.as_str().unwrap_or_default(),
    }
}

fn nullable(schema: &Value) -> bool {
    schema["nullable"] == true || schema["type"].as_array().is_some_and(|k| k.iter().any(|v| v == "null"))
}

const METHODS: [(&str, &str); 5] = [("get", "GET"), ("post", "POST"), ("put", "PUT"), ("patch", "PATCH"), ("delete", "DELETE")];

impl Client {
    /// Lê o documento OpenAPI 3. O que ele não diz com clareza fica como JSON livre.
    pub fn read(name: &str, document: &Value) -> Client {
        let mut out = Client {
            name: name.to_string(),
            title: one_line(document["info"]["title"].as_str().unwrap_or(name)),
            origin: document["servers"][0]["url"].as_str().filter(|u| u.contains("://")).unwrap_or("https://api.exemplo.com").trim_end_matches('/').to_string(),
            ..Default::default()
        };
        for scheme in document["components"]["securitySchemes"].as_object().into_iter().flat_map(|s| s.values()) {
            match (scheme["type"].as_str(), scheme["scheme"].as_str()) {
                (Some("http"), Some(s)) if s.eq_ignore_ascii_case("basic") => out.basic = true,
                (Some("apiKey"), _) if scheme["in"] == "header" => out.key_header = scheme["name"].as_str().filter(|n| !n.eq_ignore_ascii_case("authorization")).map(str::to_string).or(out.key_header.take()),
                _ => {}
            }
        }
        // As rotas na ordem do documento, por grupo (a etiqueta: no Aylis, o módulo).
        let mut grouped: Vec<(String, Vec<(String, &'static str, &Value, &Value)>)> = Vec::new();
        for (path, item) in document["paths"].as_object().into_iter().flatten() {
            for (key, verb) in METHODS {
                let operation = &item[key];
                if !operation.is_object() {
                    continue;
                }
                let tag = operation["tags"][0].as_str().unwrap_or("rotas").to_string();
                let found = (path.clone(), verb, item, operation);
                match grouped.iter_mut().find(|(t, _)| *t == tag) {
                    Some((_, list)) => list.push(found),
                    None => grouped.push((tag, vec![found])),
                }
            }
        }
        // Os nomes que a classe da API já usa.
        let mut groups = ["new", "http", "sign_in", "sign_out", "sign_in_with_key", "sign_in_with_password", "base", "credential"].map(String::from).to_vec();
        for (title, list) in grouped {
            let mut types = Types::new(document);
            let mut names = vec!["new".to_string(), "api".to_string()];
            let calls = list.into_iter().map(|(path, verb, item, operation)| read_operation(&mut types, &mut names, path, verb, item, operation)).collect();
            out.groups.push(Group { name: unique(snake(&title), &mut groups), title: one_line(&title), calls, types: types.defs });
        }
        out
    }

    /// Quantas funções o cliente tem.
    pub fn count(&self) -> usize {
        self.groups.iter().map(|g| g.calls.len()).sum()
    }
}

fn read_operation(types: &mut Types, names: &mut Vec<String>, path: String, method: &'static str, item: &Value, operation: &Value) -> Operation {
    let wanted = operation["x-aylis-handler"].as_str().or(operation["operationId"].as_str()).map_or_else(|| snake(&format!("{method} {path}").to_lowercase()), snake);
    let mut out = Operation {
        name: unique(wanted, names),
        kind: match operation["x-aylis-kind"].as_str() {
            Some("websocket") => Kind::WebSocket,
            Some("events") => Kind::Events,
            _ => Kind::Request,
        },
        method,
        path,
        summary: one_line(operation["summary"].as_str().unwrap_or_default()),
        deprecated: operation["deprecated"] == true,
        ..Default::default()
    };
    // O do corpo em bytes é um argumento à parte.
    let mut fields = Vec::new();
    let base = pascal(&out.name);
    let shared = item["parameters"].as_array().into_iter().flatten();
    let own: Vec<Value> = operation["parameters"].as_array().into_iter().flatten().map(|p| types.resolve(p)).collect();
    let shared: Vec<Value> = shared.map(|p| types.resolve(p)).filter(|p| !own.iter().any(|o| o["name"] == p["name"] && o["in"] == p["in"])).collect();
    for p in shared.iter().chain(&own) {
        let place = match p["in"].as_str() {
            Some("path") => Place::Path,
            Some("query") => Place::Query,
            Some("header") => Place::Header,
            _ => continue,
        };
        let Some(wire) = p["name"].as_str() else { continue };
        let ty = match types.ty(&types.resolve(&p["schema"]), &format!("{base}{}", pascal(&snake(wire)))) {
            Ty::List(of) if place == Place::Query => Ty::List(Box::new(match *of {
                simple @ (Ty::Int | Ty::Float | Ty::Bool) => simple,
                _ => Ty::Text,
            })),
            simple @ (Ty::Text | Ty::Int | Ty::Float | Ty::Bool | Ty::Date) => simple,
            _ => Ty::Text,
        };
        out.params.push(Input { wire: wire.to_string(), field: unique(snake(wire), &mut fields), place, ty, required: place == Place::Path || p["required"] == true, about: about(p, &p["schema"]) });
    }
    let body = types.resolve(&operation["requestBody"]);
    if let Some((kind, content)) = body["content"].as_object().and_then(|c| c.iter().find(|(k, _)| is_json(k)).or_else(|| c.iter().find(|(k, _)| is_form(k))).or_else(|| c.iter().next())) {
        let required = types.fields(&content["schema"]);
        let form = is_form(kind) && !required.is_empty();
        if !is_json(kind) && !form {
            out.body = Body::Bytes;
            out.content_type = if kind.contains('*') { "application/octet-stream".into() } else { kind.clone() };
        } else if required.is_empty() {
            out.body = Body::Whole;
            let ty = types.ty(&content["schema"], &format!("{base}Body")).without_file();
            out.params.push(Input { wire: String::new(), field: unique("body".into(), &mut fields), place: Place::Body, ty, required: true, about: "O corpo do pedido".into() });
        } else {
            out.body = if form { Body::Form } else { Body::Fields };
            for (wire, schema, required) in required {
                let field = unique(snake(&wire), &mut fields);
                let ty = types.ty(&schema, &format!("{base}{}", pascal(&field)));
                let ty = if form { ty } else { ty.without_file() };
                out.params.push(Input { wire, field, place: Place::Body, ty, required: required && !nullable(&schema), about: about(&schema, &schema) });
            }
        }
    }
    let replies: Vec<(&String, Value)> = operation["responses"].as_object().into_iter().flatten().filter(|(s, _)| s.starts_with('2')).map(|(s, r)| (s, types.resolve(r))).collect();
    let json = replies.iter().find_map(|(_, r)| r["content"].as_object()?.iter().find(|(k, _)| is_json(k)).map(|(_, c)| c["schema"].clone()));
    out.reply = match json {
        Some(schema) => Reply::Json(types.ty(&schema, &format!("{base}Reply")).without_file()),
        None if !replies.is_empty() && replies.iter().all(|(s, _)| *s == "204") => Reply::Done,
        None => Reply::Raw,
    };
    if let Reply::Json(ty @ Ty::Date) = &mut out.reply {
        *ty = Ty::Text;
    }
    out
}

pub(crate) fn is_json(content_type: &str) -> bool {
    let kind = content_type.split(';').next().unwrap_or_default().trim();
    kind.eq_ignore_ascii_case("application/json") || kind.ends_with("+json")
}

pub(crate) fn is_form(content_type: &str) -> bool {
    content_type.split(';').next().unwrap_or_default().trim().eq_ignore_ascii_case("multipart/form-data")
}

/// A descrição do campo, com os valores aceitos e o padrão.
fn about(described: &Value, schema: &Value) -> String {
    let mut out = one_line(described["description"].as_str().unwrap_or_default());
    let mut note = |text: String| {
        if !out.is_empty() && !out.ends_with(['.', '!', '?']) {
            out.push('.');
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&text);
    };
    if let Some(values) = schema["enum"].as_array() {
        note(format!("Aceita: {}.", values.iter().map(|v| v.as_str().map_or_else(|| v.to_string(), one_line)).collect::<Vec<_>>().join(", ")));
    }
    if let Some(v) = schema.get("default") {
        note(format!("Padrão: {}.", one_line(&v.as_str().map_or_else(|| v.to_string(), str::to_string))));
    }
    out
}

// ---------------------------------------------------------------------------
// Rust

fn rust_type(ty: &Ty) -> String {
    match ty {
        Ty::Text => "String".into(),
        Ty::Int => "i64".into(),
        Ty::Float => "f64".into(),
        Ty::Bool => "bool".into(),
        Ty::Date => "aylis::core::Date".into(),
        Ty::Any => "Value".into(),
        Ty::File => "api_client::ApiUpload".into(),
        Ty::List(of) => format!("Vec<{}>", rust_type(of)),
        Ty::Named(n) => n.clone(),
    }
}

fn doc(indent: &str, text: &str) -> String {
    if text.is_empty() { String::new() } else { format!("{indent}/// {text}\n") }
}

fn rust(client: &Client) -> String {
    let api = pascal(&client.name);
    let mut accessors = String::new();
    let mut modules = String::new();
    for g in &client.groups {
        let name = rust_ident(&g.name);
        accessors.push_str(&format!("\n{}    pub fn {name}(self) -> {name}::Routes {{\n        {name}::Routes {{ http: self.http }}\n    }}\n", doc("    ", &g.title)));
        modules.push_str(&rust_group(client, g));
    }
    if let Some(key) = &client.key_header {
        accessors.push_str(&format!("\n    /// Manda a chave de API em todos os pedidos.\n    pub fn sign_in_with_key(self, ui: &mut Ui, key: &str) {{\n        api_client::set_header(ui, self.http, {key:?}, Some(key.to_string()));\n    }}\n"));
    }
    if client.basic {
        accessors.push_str("\n    /// Manda o usuário e a senha em todos os pedidos.\n    pub fn sign_in_with_password(self, ui: &mut Ui, user: &str, password: &str) {\n        api_client::set_header(ui, self.http, \"Authorization\", Some(api_client::basic(user, password)));\n    }\n");
    }
    let forget_key = client.key_header.as_ref().map_or(String::new(), |k| format!("        api_client::set_header(ui, self.http, {k:?}, None);\n"));
    format!(
        "//! {title}: o cliente da API, com uma função por rota. Gerado pela IDE do Aylis a cada \"Gerar\n//! código\", de `apis/{name}.json`: não edite.\n\
         #![allow(dead_code)]\n\n\
         use aylis::api_client;\nuse aylis::prelude::{{ComponentId, Ui}};\n\n\
         /// Onde a API atende, segundo a documentação dela.\npub const ORIGIN: &str = {origin:?};\n\n\
         /// {title}. Os pedidos vão pelo `HttpClient` do form, com o `base_url` e os limites dele.\n\
         #[derive(Clone, Copy, Debug)]\npub struct {api} {{\n    http: ComponentId,\n}}\n\n\
         impl {api} {{\n    \
         /// `http`: o `HttpClient` do form (`self.httpApi.id`).\n    \
         pub fn new(http: ComponentId) -> Self {{\n        Self {{ http }}\n    }}\n\n    \
         /// Manda o token em todos os pedidos deste `HttpClient`.\n    \
         pub fn sign_in(self, ui: &mut Ui, token: &str) {{\n        api_client::set_header(ui, self.http, \"Authorization\", Some(format!(\"Bearer {{token}}\")));\n    }}\n\n    \
         /// Esquece a credencial.\n    \
         pub fn sign_out(self, ui: &mut Ui) {{\n        api_client::set_header(ui, self.http, \"Authorization\", None);\n{forget_key}    }}\n{accessors}}}\n{modules}",
        title = client.title,
        name = client.name,
        origin = client.origin,
    )
}

fn rust_group(client: &Client, group: &Group) -> String {
    let mut body = String::new();
    let mut routes = String::new();
    for c in &group.calls {
        if c.inputs() > 0 {
            let fields: String = c
                .params
                .iter()
                .map(|p| {
                    let ty = rust_type(&p.ty);
                    format!("{}        pub {}: {},\n", doc("        ", &p.about), rust_ident(&p.field), if p.required { ty } else { format!("Option<{ty}>") })
                })
                .collect();
            body.push_str(&format!("\n    /// O pedido de `{}`.\n    #[derive(Clone, Debug, {}PartialEq)]\n    pub struct {} {{\n{fields}    }}\n", c.label(), if c.has_default() { "Default, " } else { "" }, c.request_type()));
        }
        routes.push_str(&rust_call(client, c, !group.calls.iter().any(|o| o.name == format!("{}_to", c.name))));
    }
    for d in &group.types {
        match d {
            TypeDef::Alias(name, other) => body.push_str(&format!("\n    pub type {name} = {other};\n")),
            TypeDef::Struct(name, fields) => {
                let fields: String = fields
                    .iter()
                    .map(|f| {
                        let ty = rust_type(&f.ty);
                        let mut with = Vec::new();
                        if f.wire != f.ident {
                            with.push(format!("rename = {:?}", f.wire));
                        }
                        with.push(if f.optional { "skip_serializing_if = \"Option::is_none\"".into() } else { "deserialize_with = \"api_client::or_default\"".to_string() });
                        format!("        #[serde({})]\n        pub {}: {},\n", with.join(", "), rust_ident(&f.ident), if f.optional { format!("Option<{ty}>") } else { ty })
                    })
                    .collect();
                body.push_str(&format!("\n    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]\n    #[serde(crate = \"aylis::api_client::serde\", default)]\n    pub struct {name} {{\n{fields}    }}\n"));
            }
        }
    }
    format!(
        "\n{}pub mod {} {{\n    #![allow(unused_imports)]\n\n    \
         use aylis::api_client::serde::{{Deserialize, Serialize}};\n    use aylis::api_client::serde_json::Value;\n    use aylis::api_client::{{self, ApiCall, ApiCallBuilder, ApiFault}};\n    use aylis::prelude::{{ComponentId, HttpResponse, Ui}};\n\n    \
         #[derive(Clone, Copy, Debug)]\n    pub struct Routes {{\n        pub(super) http: ComponentId,\n    }}\n\n    impl Routes {{{}    }}\n{body}}}\n",
        doc("", &group.title),
        rust_ident(&group.name),
        if routes.is_empty() { String::new() } else { routes },
    )
}

/// `save`: cabe também a função que grava a resposta num arquivo.
fn rust_call(client: &Client, c: &Operation, save: bool) -> String {
    let about = format!("\n{}        /// `{}`\n{}", if c.summary.is_empty() { String::new() } else { format!("        /// {}\n        ///\n", c.summary) }, c.label(), if c.deprecated { "        #[deprecated]\n" } else { "" });
    let name = rust_ident(&c.name);
    let mut build = format!("ApiCallBuilder::new({:?}, {:?})", c.method, c.path);
    for p in &c.params {
        let (field, date) = (rust_ident(&p.field), p.ty == Ty::Date);
        let some = if p.required { format!("Some(&request.{field})") } else { format!("request.{field}.as_ref()") };
        build.push_str(&match (p.place, &p.ty) {
            (Place::Path, _) => format!("\n                .path({:?}, &request.{field})", p.wire),
            (Place::Query, Ty::List(_)) => format!("\n                .query_list({:?}, {})", p.wire, if p.required { format!("Some(&request.{field})") } else { format!("request.{field}.as_deref()") }),
            (Place::Query, _) => format!("\n                .query({:?}, {some})", p.wire),
            (Place::Header, _) => format!("\n                .header({:?}, {some})", p.wire),
            (Place::Body, _) if c.body == Body::Whole => format!("\n                .json(&request.{field})"),
            (Place::Body, Ty::File) => format!("\n                .file({:?}, {some})", p.wire),
            (Place::Body, ty) if ty.is_file() => format!("\n                .files({:?}, {})", p.wire, if p.required { format!("&request.{field}") } else { format!("request.{field}.as_deref().unwrap_or_default()") }),
            (Place::Body, _) if date && p.required => format!("\n                .field({:?}, &request.{field}.to_string())", p.wire),
            (Place::Body, _) if date => format!("\n                .field({:?}, &request.{field}.map(|d| d.to_string()))", p.wire),
            (Place::Body, _) => format!("\n                .field({:?}, &request.{field})", p.wire),
        });
    }
    let mut arguments = if c.inputs() == 0 { String::new() } else { format!(", request: {}", c.request_type()) };
    if c.body == Body::Form {
        build.push_str("\n                .form()");
    }
    if c.body == Body::Bytes {
        arguments.push_str(", body: Vec<u8>");
        build.push_str(&format!("\n                .bytes({:?}, body)", c.content_type));
    }
    if c.kind == Kind::WebSocket {
        return format!(
            "{about}        ///\n        /// Liga o `WebSocketClient` `socket` (`self.wsConversa.id`) nesta rota: as mensagens chegam no\n        /// `on_message` dele.\n        pub fn {name}(self, ui: &mut Ui, socket: ComponentId{arguments}) -> Result<(), ApiFault> {{\n            {build}\n                .connect(ui, self.http, socket, {:?})\n        }}\n",
            client.key_header.as_deref()
        );
    }
    if c.kind == Kind::Events {
        return format!(
            "{about}        ///\n        /// Liga o `EventStreamClient` `events` (`self.evtAvisos.id`) nesta rota: os eventos chegam no\n        /// `on_event` dele, e ele volta sozinho se a conexão cair.\n        pub fn {name}(self, ui: &mut Ui, events: ComponentId{arguments}) -> Result<(), ApiFault> {{\n            {build}\n                .listen(ui, self.http, events)\n        }}\n"
        );
    }
    let (result, end) = match &c.reply {
        Reply::Done => ("()".to_string(), "done"),
        Reply::Json(ty) => (rust_type(ty), "reply"),
        Reply::Raw => ("HttpResponse".to_string(), "raw"),
    };
    let mut out = format!("{about}        pub fn {name}(self, ui: &Ui{arguments}) -> ApiCall<{result}> {{\n            {build}\n                .{end}(ui, self.http)\n        }}\n");
    if save && c.reply == Reply::Raw && c.method == "GET" {
        out.push_str(&format!(
            "{about}        ///\n        /// Grava a resposta em `file`, aos poucos, sem guardá-la na memória.\n        pub fn {}_to(self, ui: &Ui{arguments}, file: impl Into<std::path::PathBuf>) -> ApiCall<std::path::PathBuf> {{\n            {build}\n                .save(ui, self.http, file.into())\n        }}\n",
            c.name
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// TypeScript

const TYPESCRIPT: &str = include_str!("../resources/api-client.ts");

fn ts_type(ty: &Ty) -> String {
    match ty {
        Ty::Text | Ty::Date => "string".into(),
        Ty::Int | Ty::Float => "number".into(),
        Ty::Bool => "boolean".into(),
        Ty::Any => "unknown".into(),
        Ty::File => "Blob".into(),
        Ty::List(of) => format!("{}[]", ts_type(of)),
        Ty::Named(n) => n.clone(),
    }
}

/// Um texto do TypeScript (o mesmo escape do JSON).
fn ts_text(text: &str) -> String {
    Value::from(text).to_string()
}

fn ts_key(name: &str) -> String {
    if is_identifier(name) { name.to_string() } else { ts_text(name) }
}

fn ts_doc(indent: &str, lines: &[&str]) -> String {
    let lines: Vec<&&str> = lines.iter().filter(|l| !l.is_empty()).collect();
    if lines.is_empty() { String::new() } else { format!("{indent}/** {} */\n", lines.iter().map(|l| l.to_string()).collect::<Vec<_>>().join(" · ")) }
}

/// O cliente em TypeScript: um arquivo só, sem dependências (o navegador, o Node, o Bun, o Deno).
pub fn typescript(client: &Client) -> String {
    let api = pascal(&client.name);
    let mut fields = String::new();
    let mut rest = String::new();
    // Um arquivo só: o tipo leva o nome do grupo na frente (dois módulos podem ter um `listar`).
    for g in &client.groups {
        let prefix = pascal(&g.name);
        fields.push_str(&format!("{}  readonly {} = new {prefix}Routes(this);\n", ts_doc("  ", &[&g.title]), camel(&g.name)));
        rest.push_str(&ts_group(g, &prefix));
    }
    let key = client.key_header.as_ref().map_or(String::new(), |k| format!("\n  /** Manda a chave de API em todos os pedidos. */\n  signInWithKey(key: string): void {{\n    this.credential = {{ header: {}, value: key, protocols: [\"api-key\", encodeURIComponent(key)] }};\n  }}\n", ts_text(k)));
    TYPESCRIPT
        .replace("{{title}}", &client.title)
        .replace("{{name}}", &client.name)
        .replace("{{api}}", &api)
        .replace("\"{{origin}}\"", &ts_text(&client.origin))
        .replace("  // {{groups}}\n", &fields)
        .replace("  // {{key}}\n", &key)
        + &rest
}

fn ts_group(group: &Group, prefix: &str) -> String {
    let named = |ty: &Ty| -> String {
        fn rename(ty: &Ty, prefix: &str) -> Ty {
            match ty {
                Ty::Named(n) => Ty::Named(format!("{prefix}{n}")),
                Ty::List(of) => Ty::List(Box::new(rename(of, prefix))),
                other => other.clone(),
            }
        }
        ts_type(&rename(ty, prefix))
    };
    let mut types = String::new();
    let mut routes = String::new();
    for c in &group.calls {
        let request = format!("{prefix}{}", c.request_type());
        if c.inputs() > 0 {
            let fields: String = c.params.iter().map(|p| format!("{}  {}{}: {};\n", ts_doc("  ", &[&p.about]), p.field, if p.required { "" } else { "?" }, named(&p.ty))).collect();
            types.push_str(&format!("\n/** O pedido de `{}`. */\nexport interface {request} {{\n{fields}}}\n", c.label()));
        }
        // Sem nada obrigatório, o pedido pode ficar de fora.
        let optional = c.params.iter().all(|p| !p.required);
        let mut arguments: Vec<String> = Vec::new();
        if c.inputs() > 0 {
            arguments.push(if optional && c.body != Body::Bytes { format!("request: {request} = {{}}") } else { format!("request: {request}") });
        }
        if c.body == Body::Bytes {
            arguments.push("body: BodyInit".into());
        }
        let list = |place: Place| -> String { c.params.iter().filter(|p| p.place == place).map(|p| format!("{}: request.{}", ts_key(&p.wire), p.field)).collect::<Vec<_>>().join(", ") };
        let mut parts = Vec::new();
        for (key, place) in [("path", Place::Path), ("query", Place::Query), ("headers", Place::Header)] {
            let values = list(place);
            if !values.is_empty() {
                parts.push(format!("{key}: {{ {values} }}"));
            }
        }
        match c.body {
            Body::Fields => parts.push(format!("json: {{ {} }}", list(Place::Body))),
            Body::Form => parts.push(format!("form: {{ {} }}", list(Place::Body))),
            Body::Whole => parts.push(format!("json: request.{}", c.params.last().map_or("body", |p| p.field.as_str()))),
            Body::Bytes => parts.push(format!("body, type: {}", ts_text(&c.content_type))),
            Body::None => {}
        }
        let parts = if parts.is_empty() { "{}".to_string() } else { format!("{{ {} }}", parts.join(", ")) };
        let label = format!("`{}`", c.label());
        let about = ts_doc("  ", &[&c.summary, &label, if c.deprecated { "@deprecated" } else { "" }]);
        let name = camel(&c.name);
        routes.push_str(&match c.kind {
            Kind::WebSocket => format!("\n{about}  {name}({}): WebSocket {{\n    return this.api.openSocket({}, {parts});\n  }}\n", arguments.join(", "), ts_text(&c.path)),
            Kind::Events => {
                arguments.insert(usize::from(c.inputs() > 0 && !optional), "each: (event: ApiEvent) => void".into());
                arguments.push("signal?: AbortSignal".into());
                format!("\n{about}  {name}({}): Promise<void> {{\n    return this.api.readEvents({}, {parts}, each, signal);\n  }}\n", arguments.join(", "), ts_text(&c.path))
            }
            Kind::Request => {
                let (result, end) = match &c.reply {
                    Reply::Done => ("void".to_string(), "fetchDone"),
                    Reply::Json(ty) => (named(ty), "fetchJson"),
                    Reply::Raw => ("Response".to_string(), "fetchRaw"),
                };
                format!("\n{about}  {name}({}): Promise<{result}> {{\n    return this.api.{end}({}, {}, {parts});\n  }}\n", arguments.join(", "), ts_text(c.method), ts_text(&c.path))
            }
        });
    }
    for d in &group.types {
        match d {
            TypeDef::Alias(name, other) => types.push_str(&format!("\nexport type {prefix}{name} = {prefix}{other};\n")),
            TypeDef::Struct(name, fields) => {
                let fields: String = fields.iter().map(|f| format!("  {}{}: {}{};\n", ts_key(&f.wire), if f.optional { "?" } else { "" }, named(&f.ty), if f.optional { " | null" } else { "" })).collect();
                types.push_str(&format!("\nexport interface {prefix}{name} {{\n{fields}}}\n"));
            }
        }
    }
    format!("\n{}export class {prefix}Routes {{\n  private readonly api: ApiBase;\n\n  constructor(api: ApiBase) {{\n    this.api = api;\n  }}\n{routes}}}\n{types}", ts_doc("", &[&group.title]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Uma API que não é do Aylis: `$ref` (um deles para ele mesmo), `allOf`, campo opcional, nome que é
    /// palavra do Rust, parâmetro do caminho fora da operação e duas operações com o mesmo nome.
    fn foreign() -> Value {
        json!({
            "openapi": "3.1.0",
            "info": { "title": "Loja */ de\nfora" },
            "servers": [{ "url": "https://api.loja.com/" }],
            "components": {
                "securitySchemes": { "k": { "type": "apiKey", "in": "header", "name": "X-Key" }, "b": { "type": "http", "scheme": "basic" } },
                "schemas": {
                    "Base": { "type": "object", "required": ["id"], "properties": { "id": { "type": "integer" } } },
                    "Pedido": { "allOf": [{ "$ref": "#/components/schemas/Base" }, { "type": "object", "properties": {
                        "type": { "type": "string" }, "valorTotal": { "type": ["number", "null"] }, "pai": { "$ref": "#/components/schemas/Pedido" },
                    } }] },
                },
            },
            "paths": {
                "/pedidos/{id}": {
                    "parameters": [{ "name": "id", "in": "path", "schema": { "type": "integer" } }],
                    "get": { "tags": ["Pedidos e itens"], "operationId": "getPedido", "responses": { "200": { "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Pedido" } } } } } },
                    "put": { "tags": ["Pedidos e itens"], "operationId": "getPedido", "requestBody": { "content": { "application/json": { "schema": { "type": "array", "items": { "type": "string" } } } } }, "responses": { "204": {} } },
                },
                "/pedidos": { "get": {
                    "tags": ["Pedidos e itens"],
                    "parameters": [{ "name": "desde", "in": "query", "required": true, "schema": { "type": "string", "format": "date" } }, { "name": "tag", "in": "query", "schema": { "type": "array", "items": { "type": "string" } } }, { "name": "X-Loja", "in": "header", "schema": { "type": "integer" } }],
                    "responses": { "200": { "content": { "application/json": { "schema": { "type": "array", "items": { "$ref": "#/components/schemas/Pedido" } } } } } },
                } },
            },
        })
    }

    fn has(text: &str, parts: &[&str]) {
        for p in parts {
            assert!(text.contains(p), "sem {p:?} em:\n{text}");
        }
    }

    #[test]
    fn a_foreign_api_becomes_typed_functions() {
        let client = Client::read("loja", &foreign());
        assert_eq!((client.origin.as_str(), client.groups[0].name.as_str(), client.count()), ("https://api.loja.com", "pedidos_e_itens", 3));
        let code = rust(&client);
        has(&code, &[
            "pub fn get_pedido(self, ui: &Ui, request: GetPedidoRequest) -> ApiCall<Pedido>",
            "pub fn get_pedido2(self, ui: &Ui, request: GetPedido2Request) -> ApiCall<()>",
            "pub fn get_pedidos(self, ui: &Ui, request: GetPedidosRequest) -> ApiCall<Vec<Pedido>>",
            "pub body: Vec<String>",
            ".json(&request.body)",
            "pub desde: aylis::core::Date",
            ".query_list(\"tag\", request.tag.as_deref())",
            ".header(\"X-Loja\", request.x_loja.as_ref())",
            "pub r#type: Option<String>",
            "rename = \"valorTotal\"",
            "pub pai: Option<Value>",
            "pub fn sign_in_with_key",
            "pub fn sign_in_with_password",
        ]);
        assert!(!code.contains("Default, PartialEq)]\n    pub struct GetPedidosRequest"), "uma data não tem valor padrão");
        let code = typescript(&client);
        has(&code, &["readonly pedidosEItens = new PedidosEItensRoutes(this);", "Promise<PedidosEItensPedido[]>", "valorTotal?: number | null;", "\"X-Loja\": request.x_loja", "signInWithKey"]);
        assert!(!code.contains("{{") && !code.contains("*/ de"), "o título não fecha o comentário");
    }

    #[test]
    fn the_client_follows_the_api_and_survives_without_it() {
        let dir = std::env::temp_dir().join(format!("aylis_api_client_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("servidor")).unwrap();
        let source = dir.join("servidor/api.json");
        std::fs::write(&source, foreign().to_string()).unwrap();
        let mut app = crate::new_project::create_with(&dir.join("app"), "App", Language::Rust, &Default::default()).unwrap();

        assert!(add(&mut app, "Loja Nova", &source).is_err(), "o nome vira código");
        assert_eq!(add(&mut app, "loja", &source).unwrap(), "loja");
        assert!(add(&mut app, "loja", &source).is_err(), "repetido");
        assert!(!app.api_clients[0].source.contains(':') && app.api_clients[0].source.ends_with("servidor/api.json"), "{}", app.api_clients[0].source);
        codegen::generate(&app).unwrap();
        let code = app.code_dir().join("generated/clients/loja.rs");
        assert!(std::fs::read_to_string(&code).unwrap().contains("fn get_pedidos("));
        has(&std::fs::read_to_string(app.code_dir().join("generated/mod.rs")).unwrap(), &["pub mod clients;"]);
        has(&std::fs::read_to_string(app.code_dir().join("Cargo.toml")).unwrap(), &["\"http\""]);

        // A API mudou: o código acompanha.
        let mut changed = foreign();
        changed["paths"].as_object_mut().unwrap().remove("/pedidos");
        std::fs::write(&source, changed.to_string()).unwrap();
        codegen::generate(&app).unwrap();
        assert!(!std::fs::read_to_string(&code).unwrap().contains("fn get_pedidos("));

        // Sem a API por perto, vale a documentação guardada.
        std::fs::remove_dir_all(dir.join("servidor")).unwrap();
        std::fs::remove_file(&code).unwrap();
        codegen::generate(&app).unwrap();
        assert!(code.is_file() && crate::check::project(&app, None, false).iter().all(|i| !i.message.contains("API")));

        remove(&mut app, "loja").unwrap();
        codegen::generate(&app).unwrap();
        assert!(!code.exists() && !app.file("apis/loja.json").exists());
        assert!(!std::fs::read_to_string(app.code_dir().join("generated/mod.rs")).unwrap().contains("clients"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Uma rota do Aylis com os campos de um objeto: o cliente gerado do OpenAPI dela tem um tipo por
    /// objeto, com os de dentro também.
    #[test]
    fn the_fields_of_an_object_become_types_in_the_client() {
        let dir = std::env::temp_dir().join(format!("aylis_api_client_fields_{}", std::process::id()));
        let api = crate::apihosts::tests::with_fields(&dir, Language::Rust);
        let client = Client::read("status", &document_of(&api).unwrap());
        let code = rust(&client);
        has(&code, &["pub cliente: ConsultarPedidoCliente,", "pub itens: Option<Vec<ConsultarPedidoItens>>,", "pub nome_completo: String,", "pub qtd: Option<i64>,", "pub pedido: ConsultarPedido,"]);
        has(&typescript(&client), &["cliente: StatusConsultarPedidoCliente;", "itens?: StatusConsultarPedidoItens[] | null;"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// O cliente das outras linguagens fica junto do código do usuário: gera, some com a API e nunca
    /// toca num arquivo dele.
    #[test]
    fn the_clients_of_the_other_languages() {
        let dir = std::env::temp_dir().join(format!("aylis_api_hosts_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("api.json");
        std::fs::write(&source, foreign().to_string()).unwrap();
        for (language, file, parts) in [
            (Language::Python, "src/clients/loja.py", ["def get_pedidos(self, desde", "class Loja"]),
            (Language::CSharp, "src/Clients/Loja.cs", ["GetPedidos(", "class Loja"]),
            (Language::Java, "src/clients/Loja.java", ["getPedidos(", "class Loja"]),
            (Language::Go, "src/clients/loja/loja.go", ["GetPedidos(", "package loja"]),
            (Language::Cpp, "src/clients/loja.hpp", ["get_pedidos(", "namespace loja {"]),
            (Language::Pascal, "src/clients/api_loja.pas", ["GetPedidos", "unit api_loja;"]),
        ] {
            let mut app = crate::new_project::create_with(&dir.join(format!("{language:?}")), "App", language, &Default::default()).unwrap();
            add(&mut app, "loja", &source).unwrap();
            codegen::generate(&app).unwrap();
            let code = app.code_dir().join(file);
            let text = std::fs::read_to_string(&code).unwrap_or_else(|e| panic!("{language:?}: {}: {e}", code.display()));
            has(&text, &parts);
            has(&text, &[hosts::MARK]);
            assert!(!text.contains("*/ de") && !text.contains("\nfora"), "{language:?}: o título não sai do comentário");
            assert!(crate::check::project(&app, None, false).iter().all(|i| !i.message.contains("API")), "{language:?}");

            let mine = code.with_file_name(format!("meu{}", code.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap()));
            std::fs::write(&mine, "do usuario").unwrap();
            remove(&mut app, "loja").unwrap();
            codegen::generate(&app).unwrap();
            assert!(!code.exists(), "{language:?}: o cliente sai com a API");
            assert_eq!(std::fs::read_to_string(&mine).unwrap(), "do usuario", "{language:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
