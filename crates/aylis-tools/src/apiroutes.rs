//! As rotas da API de um projeto: a lista por módulo e um pedido de teste a uma delas. O
//! `aylis-tool routes` e a tela Rotas da IDE usam o mesmo.

use aylis_api::model::{self, Call, Module, Route, ServerInfo};
use aylis_project::Project;

/// O servidor do projeto (o do primeiro DataModule que tem um).
pub fn server(project: &Project) -> Option<ServerInfo> {
    aylis_project::apigen::layouts(project).iter().find_map(|(_, layout)| model::server_in(layout))
}

/// A resposta de um pedido de teste.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub elapsed_ms: u64,
}

/// O prazo de um pedido de teste.
#[cfg(not(target_arch = "wasm32"))]
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);
/// A maior resposta mostrada.
#[cfg(not(target_arch = "wasm32"))]
const MAX_BODY: u64 = 2 * 1024 * 1024;

/// Manda o pedido e espera a resposta (fora da thread da tela). Um status de erro é resposta, não
/// erro.
#[cfg(not(target_arch = "wasm32"))]
pub fn send(call: &Call) -> Result<Reply, String> {
    // Sem proxy: a API é deste computador. Sem seguir redirecionamento: a credencial iria junto.
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(TIMEOUT)).http_status_as_error(false).max_redirects(0).proxy(None).build().into();
    let mut request = ureq::http::Request::builder().method(call.method).uri(&call.url);
    for (name, value) in &call.headers {
        request = request.header(name, value);
    }
    let form = match call.form.as_slice() {
        [] => None,
        parts => Some(model::form_body(parts, |path| std::fs::read(path).map_err(|e| format!("{path}: {e}")))?),
    };
    if let Some((kind, _)) = &form {
        request = request.header("content-type", kind);
    }
    let start = std::time::Instant::now();
    let sent = match &call.body {
        _ if form.is_some() => agent.run(request.body(form.map(|(_, body)| body).unwrap_or_default()).map_err(|e| e.to_string())?),
        Some(body) => agent.run(request.body(body.clone()).map_err(|e| e.to_string())?),
        None => agent.run(request.body(()).map_err(|e| e.to_string())?),
    };
    let mut response = sent.map_err(|e| match e {
        ureq::Error::ConnectionFailed => refused(&call.url),
        ureq::Error::Io(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => refused(&call.url),
        e => format!("{}: {e}", call.url),
    })?;
    let headers = response.headers().iter().map(|(k, v)| (k.to_string(), String::from_utf8_lossy(v.as_bytes()).into_owned())).collect();
    let status = response.status().as_u16();
    let mut body = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(response.body_mut().as_reader(), MAX_BODY + 1), &mut body).map_err(|e| e.to_string())?;
    if body.len() as u64 > MAX_BODY {
        // Um arquivo grande: basta saber que veio.
        return Ok(Reply { status, headers, body: format!("(mais de {} MB)", MAX_BODY / 1024 / 1024), elapsed_ms: start.elapsed().as_millis() as u64 });
    }
    let body = String::from_utf8(body).unwrap_or_else(|e| format!("({} bytes que não são texto)", e.as_bytes().len()));
    Ok(Reply { status, headers, body: pretty(&body), elapsed_ms: start.elapsed().as_millis() as u64 })
}

#[cfg(not(target_arch = "wasm32"))]
fn refused(url: &str) -> String {
    format!("a API não respondeu em {url}: execute o projeto e tente de novo")
}

#[cfg(target_arch = "wasm32")]
pub fn send(_call: &Call) -> Result<Reply, String> {
    Err("o teste de rotas é da IDE do computador".into())
}

/// O JSON com recuo; outro texto, como veio.
#[cfg(not(target_arch = "wasm32"))]
fn pretty(body: &str) -> String {
    serde_json::from_str::<serde_json::Value>(body).ok().and_then(|v| serde_json::to_string_pretty(&v).ok()).unwrap_or_else(|| body.to_string())
}

/// A documentação (OpenAPI) das rotas, com o endereço do servidor.
pub fn document(server: &ServerInfo, modules: &[Module], providers: &[model::Provider]) -> serde_json::Value {
    aylis_api::openapi::document(server, modules, providers, &server.origin())
}

/// Grava a documentação: `.html` é a página, e qualquer outro, o OpenAPI em JSON.
pub fn save_document(document: &serde_json::Value, file: &std::path::Path) -> Result<(), String> {
    let html = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"));
    let text = if html { aylis_api::openapi::page(document) } else { serde_json::to_string_pretty(document).map_err(|e| e.to_string())? + "\n" };
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(file, text).map_err(|e| format!("{}: {e}", file.display()))
}

/// Grava o cliente em TypeScript da API, para um site ou um programa que não é do Aylis.
pub fn save_client(document: &serde_json::Value, name: &str, file: &std::path::Path) -> Result<(), String> {
    if !file.extension().is_some_and(|e| e.eq_ignore_ascii_case("ts")) {
        return Err("o cliente avulso sai em TypeScript (.ts); num projeto do Aylis, use Projeto → APIs usadas…".into());
    }
    let text = aylis_project::apiclient::typescript(&aylis_project::apiclient::Client::read(name, document));
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(file, text).map_err(|e| format!("{}: {e}", file.display()))
}

/// O `aylis-tool api-client`: as APIs que o projeto usa, e acrescentar, tirar e atualizar.
pub fn client_command(project: &mut Project, args: &[String]) -> Result<(), String> {
    use aylis_project::{apiclient, codegen};
    let after = |flag: &str| args.iter().position(|a| a == flag).map(|i| args.get(i + 1).map(String::as_str).unwrap_or_default());
    if let Some(source) = after("--add") {
        if source.is_empty() {
            return Err("diga a API: --add ../Loja/Loja.aylisproj (ou o OpenAPI em .json)".into());
        }
        let name = apiclient::add(project, after("--name").unwrap_or_default(), std::path::Path::new(source))?;
        project.save()?;
        codegen::generate(project)?;
        println!("{name}: {}", apiclient::document_file(project, &aylis_project::ApiClient { name: name.clone(), ..Default::default() }).display());
    } else if let Some(name) = after("--remove") {
        apiclient::remove(project, name)?;
        project.save()?;
        codegen::generate(project)?;
    } else if args.iter().any(|a| a == "--update") {
        codegen::generate(project)?;
    }
    for c in &project.api_clients {
        let client = apiclient::load(project, c)?;
        println!("\n{} ({}) ← {}", c.name, client.title, if c.source.is_empty() { "a documentação guardada" } else { &c.source });
        for g in &client.groups {
            for call in &g.calls {
                println!("  {:<40} {}", format!("{}.{}", g.name, call.name), call.label());
            }
        }
    }
    if project.api_clients.is_empty() {
        println!("O projeto não usa nenhuma API (--add <Api.aylisproj ou openapi.json>)");
    }
    Ok(())
}

/// A rota na página da documentação, que também a testa (o que uma rota que fica aberta pede).
pub fn docs_url(server: &ServerInfo, module: &Module, route: &Route) -> Result<String, String> {
    let path = aylis_api::openapi::page_path(server).ok_or("esta rota se testa na página da documentação, que está desligada no ApiServer (docs e docs_path)")?;
    Ok(format!("{}{path}#{}_{}", server.origin(), module.form, route.name))
}

/// O acesso de uma rota, para mostrar (`pública`, `autenticada`, `clientes.ler`).
pub fn access_text(route: &Route) -> String {
    match route.access {
        aylis_api::ApiAccess::Public => "pública".into(),
        aylis_api::ApiAccess::Authenticated if route.permissions().is_empty() => "autenticada".into(),
        aylis_api::ApiAccess::Authenticated => route.permissions().join(", "),
    }
}

/// O `aylis-tool routes`: a lista, com `--call`, um pedido, com `--openapi`, a documentação ou, com
/// `--client`, o cliente em TypeScript. Com `--import`, cadastra as rotas de um OpenAPI 3.
pub fn command(project: &mut Project, args: &[String]) -> Result<(), String> {
    if let Some(i) = args.iter().position(|a| a == "--import") {
        let file = args.get(i + 1).ok_or("diga a documentação: --import openapi.json")?;
        let done = aylis_project::apiimport::import(project, std::path::Path::new(file))?;
        println!("{} rotas em {}", done.routes, done.forms.join(", "));
        done.notes.iter().for_each(|n| println!("⚠ {n}"));
        return Ok(());
    }
    let project = &*project;
    let modules = aylis_project::apigen::modules(project);
    let server = server(project);
    let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1));
    if let Some(flag) = ["--openapi", "--client"].into_iter().find(|f| args.iter().any(|a| a == f)) {
        let file = after(flag).ok_or("diga o arquivo: --openapi api.json (ou .html, a página) ou --client loja.ts")?;
        let server = server.ok_or("o projeto não tem um ApiServer")?;
        let providers: Vec<_> = aylis_project::apigen::layouts(project).iter().flat_map(|(_, layout)| model::providers_in(layout)).collect();
        let (document, file_path) = (document(&server, &modules, &providers), std::path::Path::new(file));
        if flag == "--client" { save_client(&document, &project.package_name(), file_path)? } else { save_document(&document, file_path)? }
        println!("{file}");
        return Ok(());
    }
    let Some(wanted) = after("--call") else {
        let sites: Vec<_> = aylis_project::apigen::layouts(project).iter().flat_map(|(_, layout)| model::sites_in(layout)).collect();
        let tasks: Vec<_> = aylis_project::apigen::layouts(project).iter().flat_map(|(_, layout)| model::tasks_in(layout)).collect();
        print!("{}", list(&modules, &sites, &tasks, server.as_ref()));
        return Ok(());
    };
    let server = server.ok_or("o projeto não tem um ApiServer")?;
    let (module, route) = find(&modules, wanted).ok_or_else(|| format!("não achei a rota {wanted} (use <form>.<handler> ou <form>.<componente>)"))?;
    if route.kind.is_live() {
        return Err(format!("a rota {wanted} fica aberta ({}): teste-a na página da documentação ({}), com o programa ligado", route.kind.label(route.method), docs_url(&server, module, route)?));
    }
    let values: Vec<(String, String)> = args.iter().filter_map(|a| a.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let mode = match after("--auth") {
        Some(name) => <aylis_api::ApiAuth as aylis_core::PropEnum>::from_name(name).ok_or_else(|| format!("não conheço o modo {name} (jwt, api_key, basic, custom)"))?,
        None => server.default_mode(),
    };
    let call = model::call(&server, module, route, &values, mode, after("--credential").map_or("", String::as_str))?;
    let reply = send(&call)?;
    println!("{} {}\n{} ({} ms)\n{}", call.method, call.url, reply.status, reply.elapsed_ms, reply.body);
    Ok(())
}

/// A rota pelo `form.handler` ou `form.componente`.
pub fn find<'a>(modules: &'a [Module], name: &str) -> Option<(&'a Module, &'a Route)> {
    let (form, item) = name.split_once('.')?;
    modules.iter().filter(|m| m.form == form).flat_map(|m| m.routes.iter().map(move |r| (m, r))).find(|(_, r)| r.handler == item || r.name == item)
}

/// Quando uma tarefa agendada roda (`5 min; 03:00`).
pub fn task_time(task: &model::Task) -> String {
    let every = match task.every / 1000 {
        0 => None,
        s if s % 86_400 == 0 => Some(format!("{} d", s / 86_400)),
        s if s % 3600 == 0 => Some(format!("{} h", s / 3600)),
        s if s % 60 == 0 => Some(format!("{} min", s / 60)),
        s => Some(format!("{s} s")),
    };
    every.into_iter().chain(task.at.split(';').map(|t| t.trim().to_string()).filter(|t| !t.is_empty())).collect::<Vec<_>>().join("; ")
}

/// As rotas por módulo, os sites e as tarefas, com os problemas do cadastro no fim.
pub fn list(modules: &[Module], sites: &[model::Site], tasks: &[model::Task], server: Option<&ServerInfo>) -> String {
    let base = server.map_or("", |s| s.base_path.as_str());
    let mut out = String::new();
    if let Some(s) = server {
        out.push_str(&format!("{}{}\n", s.origin(), model::join_path(&[base]).trim_end_matches('/')));
    }
    for m in modules {
        out.push_str(&format!("\n{} ({}){}\n", m.label(), m.form, if m.enabled { "" } else { " [desligado]" }));
        for r in m.routes.iter().filter(|r| r.is_first_method()) {
            let handler = if r.handler.is_empty() { "(sem handler)".to_string() } else { format!("{}.{}", m.form, r.handler) };
            out.push_str(&format!("  {:<7}{:<40} {:<24} {handler}{}\n", r.verbs(), m.full_path(base, r), access_text(r), if r.enabled { "" } else { " [desligada]" }));
        }
    }
    if !sites.is_empty() {
        out.push_str("\nSites\n");
    }
    for s in sites {
        let files = if s.source == aylis_api::ApiFilesSource::Memory { "(na memória)" } else { s.folder.as_str() };
        out.push_str(&format!("  {:<7}{:<40} {:<24} {}.{}{}\n", "SITE", s.full_path(), files, s.form, s.name, if s.enabled { "" } else { " [desligado]" }));
    }
    if !tasks.is_empty() {
        out.push_str("\nTarefas agendadas\n");
    }
    for t in tasks {
        let handler = if t.handler.is_empty() { "(sem handler)".to_string() } else { format!("{}.{}", t.form, t.handler) };
        out.push_str(&format!("  {:<7}{:<40} {:<24} {handler}{}\n", "TAREFA", t.name, task_time(t), if t.enabled { "" } else { " [desligada]" }));
    }
    for p in model::check(&model::with_server(server, modules.to_vec())).into_iter().chain(model::check_sites(sites)).chain(model::check_tasks(tasks)).chain(server.into_iter().flat_map(model::check_server)) {
        out.push_str(&format!("\n⚠ {}.{}: {}", p.form, p.component, p.message));
    }
    out.trim_end().to_string() + "\n"
}
