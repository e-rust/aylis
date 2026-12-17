//! O projeto novo com as escolhas do assistente (Arquivo → Novo projeto): as plataformas de
//! destino, o modelo, o tema, o renderizador de cada plataforma, o ícone, o nome e o id do
//! aplicativo e as permissões que ele vai pedir.

use std::path::{Path, PathBuf};

use crate::{Error, Language, Project, ProjectKind, RenderOptions};

/// As plataformas de destino: a chave gravada no `.aylisproj` (`platforms`) e o nome.
pub const TARGETS: [(&str, &str); 6] =
    [("windows", "Windows"), ("linux", "Linux"), ("macos", "macOS"), ("android", "Android"), ("ios", "iOS"), ("web", "Navegador (web)")];

/// O modelo de um console ou serviço que nasce com uma API (o `template`).
pub const API_TEMPLATE: &str = "API";

/// O que o assistente escolheu além do nome, da pasta e da linguagem.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewProjectOptions {
    /// O tipo do projeto (app, console, serviço, biblioteca). O console e o serviço ignoram o
    /// tema e as permissões (não têm janela), e o único modelo deles é o [`API_TEMPLATE`].
    pub kind: ProjectKind,
    /// Um dos [`crate::TEMPLATES`] (vazio = o primeiro, o Desktop).
    pub template: String,
    /// As chaves de [`TARGETS`]; vazio = todas.
    pub platforms: Vec<String>,
    /// `""` (claro) ou `"dark"`.
    pub theme: String,
    pub render: RenderOptions,
    /// O idioma do app (`pt-BR`).
    pub locale: String,
    /// Um PNG ou SVG: vai para `assets/images/` e vira o ícone do app.
    pub icon: Option<PathBuf>,
    /// O nome mostrado ao usuário (vazio = o do projeto).
    pub app_name: String,
    /// O identificador no Android e no iOS (`com.empresa.vendas`; vazio = `dev.aylis.<nome>`).
    pub identifier: String,
    /// As permissões (`camera`, `location`...; [`aylis_core::platform::Permission`]): o form
    /// principal ganha um `Permissions` com elas, que a publicação declara no Android e no iOS.
    pub permissions: Vec<String>,
    /// Grava o guia para agentes de IA (`AGENTS.md`, `CLAUDE.md` e `.mcp.json`; veja
    /// [`crate::agents`]). O assistente marca por padrão.
    pub agent_guide: bool,
    /// O `aylis-tool` que o `.mcp.json` chama (a IDE passa o que está ao lado dela; sem ele, o
    /// nome, pelo PATH).
    pub aylis_tool: Option<PathBuf>,
}

/// O id sugerido para o app a partir do nome (`Vendas Web` → `dev.aylis.vendasweb`).
pub fn suggested_identifier(name: &str) -> String {
    let clean: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).flat_map(char::to_lowercase).collect();
    let clean = if clean.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) { clean } else { format!("app{clean}") };
    format!("dev.aylis.{clean}")
}

/// Confere o id do app: partes com letras, números e `_`, separadas por ponto, cada uma
/// começando por letra (a regra do Android; o iOS aceita isso também).
pub fn check_identifier(id: &str) -> Result<(), Error> {
    let parts: Vec<&str> = id.split('.').collect();
    let ok = parts.len() >= 2
        && parts.iter().all(|p| p.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
    if ok { Ok(()) } else { Err(format!("'{id}' não serve como id do aplicativo (ex.: com.empresa.vendas)")) }
}

/// Cria o projeto (como [`crate::create`]) e aplica as escolhas do assistente.
pub fn create_with(location: &Path, name: &str, language: Language, options: &NewProjectOptions) -> Result<Project, Error> {
    if !options.identifier.is_empty() {
        check_identifier(&options.identifier)?;
    }
    let api = options.kind.is_console() && options.template.eq_ignore_ascii_case(API_TEMPLATE);
    if api {
        check_api(options.kind)?;
    }
    let mut project = crate::create_kind(location, name, language, options.kind)?;
    if api {
        add_api(&mut project)?;
    }
    // O modelo é o tamanho do form e as plataformas: só para quem tem janela.
    if options.kind.has_forms() {
        let template = if options.template.is_empty() { crate::TEMPLATES[0].name } else { options.template.as_str() };
        crate::apply_template(&mut project, template)?;
    } else {
        // Sem janela: só o desktop (o celular e o navegador não rodam console nem serviço).
        project.platforms = ["windows", "linux", "macos"].map(String::from).to_vec();
    }
    project.render = Some(options.render);
    if !options.locale.is_empty() {
        project.locale = options.locale.clone();
    }
    // O modelo pode trazer o tema dele; o assistente só troca quando foi escolhido o escuro.
    if options.theme == "dark" && project.theme.is_empty() {
        project.theme = "dark".into();
    }
    // As plataformas marcadas no assistente (sem nenhuma, as do modelo).
    if !options.platforms.is_empty() {
        let all = TARGETS.iter().all(|(k, _)| options.platforms.iter().any(|p| p == k));
        project.platforms = if all { Vec::new() } else { options.platforms.clone() };
    }
    project.publish.app_name = if options.app_name.trim() == name { String::new() } else { options.app_name.trim().to_string() };
    project.publish.identifier = if options.identifier == suggested_identifier(name) { String::new() } else { options.identifier.clone() };
    if let Some(icon) = &options.icon {
        let file = icon.file_name().ok_or_else(|| format!("ícone sem nome: {}", icon.display()))?;
        let target = project.dir().join("assets/images").join(file);
        std::fs::copy(icon, &target).map_err(|e| format!("não consegui copiar o ícone {}: {e}", icon.display()))?;
        project.publish.icon = format!("assets/images/{}", file.to_string_lossy());
    }
    if !options.permissions.is_empty() && options.kind.has_forms() {
        add_permissions(&project, &options.permissions)?;
    }
    project.save()?;
    crate::codegen::sync_cargo(&project)?;
    if options.agent_guide {
        crate::agents::write_guide(&project, options.aylis_tool.as_deref())?;
    }
    Ok(project)
}

/// O modelo API serve para o tipo e a linguagem?
pub fn check_api(kind: crate::ProjectKind) -> Result<(), Error> {
    if !kind.is_console() {
        return Err("o modelo API é para projetos console ou serviço".into());
    }
    Ok(())
}

/// A API de partida: o `ApiServer` no DataModule principal e um módulo, no DataModule dele, com uma
/// rota pública (assim liga sem configurar o segredo). O handler nasce vazio, como os outros.
pub fn add_api(project: &mut Project) -> Result<(), Error> {
    let server = serde_json::json!({ "class": "ApiServer", "name": "apiServer", "active": true, "base_path": "/api" });
    add_children(project, &project.main_form.clone(), vec![server])?;
    project.add_data_module("dmStatus")?;
    let module = serde_json::json!({ "class": "ApiModule", "name": "modStatus", "title": "Status", "path": "/status", "children": [
        { "class": "ApiRoute", "name": "rotConsultar", "access": "public", "handler": "consultar", "summary": "Diz se a API está no ar" }
    ] });
    add_children(project, "dmStatus", vec![module])?;
    project.refresh_form("dmStatus");
    project.save()?;
    crate::codegen::generate(project)?;
    Ok(())
}

/// Acrescenta componentes na raiz de um form gravado.
pub(crate) fn add_children(project: &Project, form: &str, nodes: Vec<serde_json::Value>) -> Result<(), Error> {
    let entry = project.form(form).ok_or_else(|| format!("o projeto não tem o form '{form}'"))?;
    let path = project.file(&entry.file);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("não consegui ler {}: {e}", path.display()))?;
    let mut json: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: {e}", path.display()))?;
    let root = json.get_mut("root").and_then(|r| r.as_object_mut()).ok_or_else(|| format!("{}: sem o form", path.display()))?;
    if let Some(children) = root.entry("children").or_insert_with(|| serde_json::json!([])).as_array_mut() {
        children.extend(nodes);
    }
    let text = serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?;
    std::fs::write(&path, text + "\n").map_err(|e| format!("não consegui gravar {}: {e}", path.display()))
}

/// Põe no form principal um `Permissions` (`prmApp`) com a lista: a publicação declara as
/// permissões dele, e o app pede com `frmX.prmApp.request_all()`.
fn add_permissions(project: &Project, permissions: &[String]) -> Result<(), Error> {
    let list: Vec<&str> = permissions.iter().map(String::as_str).filter(|p| aylis_core::platform::Permission::parse(p).is_some()).collect();
    if list.is_empty() {
        return Ok(());
    }
    add_children(project, &project.main_form, vec![serde_json::json!({ "class": "Permissions", "name": "prmApp", "permissions": list.join(";") })])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wizard_choices_go_to_the_project() {
        let dir = std::env::temp_dir().join(format!("aylis-novo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let icon = dir.join("logo.png");
        std::fs::write(&icon, b"\x89PNG\r\n\x1a\n").unwrap();
        let options = NewProjectOptions {
            platforms: vec!["windows".into(), "android".into()],
            theme: "dark".into(),
            locale: "pt-BR".into(),
            icon: Some(icon),
            app_name: "Vendas da Loja".into(),
            identifier: "com.loja.vendas".into(),
            permissions: vec!["camera".into(), "location".into(), "nada".into()],
            ..Default::default()
        };
        let project = create_with(&dir, "Vendas", Language::Rust, &options).unwrap();
        let again = Project::open(&project.path).unwrap();
        assert_eq!(again.platforms, ["windows", "android"]);
        assert_eq!(again.theme, "dark");
        assert_eq!(again.publish.app_name, "Vendas da Loja");
        assert_eq!(again.publish.identifier, "com.loja.vendas");
        assert_eq!(again.publish.icon, "assets/images/logo.png");
        assert!(again.dir().join("assets/images/logo.png").is_file());
        let form = again.read_form(&again.main_form).unwrap();
        assert!(form.contains("\"Permissions\"") && form.contains("camera;location"), "{form}");
        // Sem plataformas marcadas, as do modelo (o primeiro, o Desktop); o id sugerido não grava.
        let plain = create_with(&dir, "Outro", Language::Rust, &NewProjectOptions { identifier: suggested_identifier("Outro"), ..Default::default() }).unwrap();
        assert_eq!(plain.platforms, ["windows", "linux", "macos"]);
        assert!(plain.publish.identifier.is_empty());
        assert!(create_with(&dir, "Errado", Language::Rust, &NewProjectOptions { identifier: "sem ponto".into(), ..Default::default() }).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Os modelos Desktop, Smartphone e Web: em branco, com as plataformas, o tamanho do form
    /// e (no Smartphone) o aparelho com a moldura.
    #[test]
    fn the_templates_configure_the_blank_project() {
        let dir = std::env::temp_dir().join(format!("aylis-modelos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (template, platforms, width, device) in [("Desktop", vec!["windows", "linux", "macos"], 1024.0, ""), ("Smartphone", vec!["android", "ios"], 412.0, "Pixel 8"), ("Web", vec!["web"], 1280.0, "")] {
            let options = NewProjectOptions { template: template.into(), ..Default::default() };
            let project = create_with(&dir, template, Language::Rust, &options).unwrap();
            let again = Project::open(&project.path).unwrap();
            assert_eq!(again.platforms, platforms, "{template}");
            assert_eq!(again.device, device, "{template}");
            assert!(device.is_empty() || aylis_core::devices::parse(&again.device).is_some(), "o aparelho existe");
            let form: serde_json::Value = serde_json::from_str(&again.read_form(&again.main_form).unwrap()).unwrap();
            assert_eq!(form["root"]["width"].as_f64(), Some(width), "{template}");
            assert_eq!(form["root"]["children"].as_array().map_or(0, Vec::len), 0, "em branco");
        }
        assert!(crate::template("Landing page").is_none(), "o Landing page saiu dos modelos");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// O site dos assets: a pasta que falta é um erro antes de publicar, e não ao ligar o servidor.
    #[test]
    fn the_site_of_an_api_needs_its_folder() {
        let dir = std::env::temp_dir().join(format!("aylis-api-site-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let options = NewProjectOptions { kind: ProjectKind::Service, template: API_TEMPLATE.into(), ..Default::default() };
        let project = create_with(&dir, "Loja", Language::Rust, &options).unwrap();
        let form = project.dir().join("forms/status.json");
        let mut layout: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&form).unwrap()).unwrap();
        layout["root"]["children"].as_array_mut().unwrap().push(serde_json::json!({ "class": "ApiFiles", "name": "siteApp", "source": "project", "folder": "assets/site" }));
        std::fs::write(&form, layout.to_string()).unwrap();
        let missing = || crate::check::project(&project, None, false).iter().any(|i| i.error && i.message.contains("dmStatus.siteApp") && i.message.contains("assets/site"));
        assert!(missing());
        std::fs::create_dir_all(project.dir().join("assets/site")).unwrap();
        assert!(!missing());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// O modelo API nas outras linguagens: o esqueleto da rota num arquivo só dela, achado pela IDE, e o
    /// código do usuário fica como está.
    #[test]
    fn the_api_template_in_the_other_languages() {
        let dir = std::env::temp_dir().join(format!("aylis-api-linguas-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for language in Language::ALL.into_iter().filter(|l| *l != Language::Rust) {
            let options = NewProjectOptions { kind: ProjectKind::Service, template: API_TEMPLATE.into(), ..Default::default() };
            let project = create_with(&dir, &format!("Loja{language:?}"), language, &options).unwrap();
            let errors = || crate::check::project(&project, None, false).into_iter().filter(|i| i.error).collect::<Vec<_>>();
            assert_eq!(errors(), [], "{}", language.name());
            let (file, line) = crate::apihosts::location(&project, "dmStatus", "consultar").unwrap_or_else(|| panic!("{}: sem o esqueleto", language.name()));
            let text = std::fs::read_to_string(&file).unwrap();
            assert!(text.lines().nth(line - 1).unwrap().contains("consultar"), "{}: {text}", language.name());
            // Salvar só o form (o F12) também acrescenta a função de uma rota nova, sem mexer no resto.
            let mine = format!("{text}\n\n");
            std::fs::write(&file, &mine).unwrap();
            let form = project.dir().join("forms/status.json");
            let layout = std::fs::read_to_string(&form).unwrap();
            std::fs::write(&form, layout.replace("\"consultar\"", "\"consultar\", \"rate_limit\": 5")).unwrap();
            crate::codegen::generate_form(&project, "dmStatus").unwrap();
            assert_eq!(std::fs::read_to_string(&file).unwrap(), mine, "{}", language.name());
            std::fs::write(&form, layout.replace("\"consultar\"", "\"situacao\"")).unwrap();
            crate::codegen::generate_form(&project, "dmStatus").unwrap();
            assert!(crate::apihosts::location(&project, "dmStatus", "situacao").is_some(), "{}: {}", language.name(), std::fs::read_to_string(&file).unwrap());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// O modelo API: o servidor, o módulo com a rota, o pedido tipado e o handler no fonte do
    /// DataModule; gerar de novo não mexe no que o usuário escreveu.
    #[test]
    fn the_api_template() {
        let dir = std::env::temp_dir().join(format!("aylis-api-novo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let options = NewProjectOptions { kind: ProjectKind::Service, template: API_TEMPLATE.into(), ..Default::default() };
        let project = create_with(&dir, "Loja", Language::Rust, &options).unwrap();
        let read = |p: &str| std::fs::read_to_string(project.dir().join(p)).unwrap();
        assert!(read("rust/Cargo.toml").contains("\"api\""), "{}", read("rust/Cargo.toml"));
        assert!(!read("rust/Cargo.toml").contains("\"ui\""), "sem a parte visual");
        let api = read("rust/generated/api.rs");
        assert!(api.contains("pub struct ConsultarRequest") && api.contains("register_route(ui, \"dmStatus.consultar\""), "{api}");
        let source = project.dir().join("rust/src/forms/status.rs");
        let text = std::fs::read_to_string(&source).unwrap_or_else(|_| panic!("{:?}", std::fs::read_dir(source.parent().unwrap()).unwrap().flatten().map(|e| e.path()).collect::<Vec<_>>()));
        assert!(text.contains("pub fn consultar(req: crate::generated::api::"), "{text}");
        let mine = text.replace("Err(ApiError::not_implemented())", "Ok(ApiResponse::text(\"no ar\"))");
        std::fs::write(&source, &mine).unwrap();
        crate::codegen::generate(&project).unwrap();
        assert_eq!(std::fs::read_to_string(&source).unwrap(), mine);
        assert!(crate::check::project(&project, None, false).iter().all(|i| !i.error));
        std::fs::write(&source, mine.replace("fn consultar", "fn outro")).unwrap();
        assert!(crate::check::project(&project, None, false).iter().any(|i| i.error && i.message.contains("consultar")));
        // A rota saiu do cadastro: o esqueleto intocado sai com ela; a função que o usuário
        // escreveu fica, com o aviso.
        let form = project.dir().join("forms/status.json");
        let layout = std::fs::read_to_string(&form).unwrap();
        std::fs::write(&form, layout.replace("\"consultar\"", "\"ler\"")).unwrap();
        for (code, kept) in [(&text, false), (&mine, true)] {
            std::fs::write(&source, code).unwrap();
            crate::codegen::generate(&project).unwrap();
            let after = std::fs::read_to_string(&source).unwrap();
            assert!(after.contains("pub fn ler("), "{after}");
            assert_eq!(after.contains("pub fn consultar("), kept, "{after}");
            assert_eq!(crate::check::project(&project, None, false).iter().any(|i| i.message.contains("consultar")), kept);
        }
        // Trocar o tipo da rota refaz os esqueletos intocados; o que o usuário escreveu fica, com o aviso.
        let kind = |kind: &str| std::fs::write(&form, layout.replace("\"class\": \"ApiRoute\",", &format!("\"class\": \"ApiRoute\", \"kind\": \"{kind}\","))).unwrap();
        let generated = || {
            crate::codegen::generate(&project).unwrap();
            (std::fs::read_to_string(&source).unwrap(), read("rust/generated/api.rs"))
        };
        std::fs::write(&source, &text).unwrap();
        kind("websocket");
        let (code, api) = generated();
        for has in ["pub fn consultar(req:", "pub fn consultar_message(req:", "message: ApiMessage, socket: &ApiSocket, ctx: &ApiContext) -> Result<(), ApiError>", "pub fn consultar_close(req:"] {
            assert!(code.contains(has), "{has}: {code}");
        }
        assert!(api.contains("register_socket(") && code.matches("pub fn consultar").count() == 3, "{api}\n{code}");
        assert!(crate::check::project(&project, None, false).iter().all(|i| !i.error));
        assert_eq!(generated().0, code, "gerar de novo não muda nada");
        assert_eq!(crate::apigen::functions(&project, "dmStatus"), ["consultar"], "só a primeira se escolhe na rota");
        kind("events");
        let (code, api) = generated();
        assert!(api.contains("register_events(") && code.matches("pub fn consultar").count() == 1 && code.contains("socket: &ApiSocket"), "{api}\n{code}");
        std::fs::write(&source, code.replace("Err(ApiError::not_implemented())", "Ok(())").replace("let _ = (req, socket, ctx);", "socket.join(\"todos\");")).unwrap();
        kind("request");
        assert!(generated().0.contains("socket.join"));
        assert!(crate::check::project(&project, None, false).iter().any(|i| i.error && i.message.contains("não fica mais aberta")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn identifiers() {
        assert_eq!(suggested_identifier("Vendas Web"), "dev.aylis.vendasweb");
        assert_eq!(suggested_identifier("3D"), "dev.aylis.app3d");
        assert!(check_identifier("com.empresa.vendas").is_ok());
        assert!(check_identifier("com.1empresa").is_err() && check_identifier("vendas").is_err() && check_identifier("com.em-presa").is_err());
    }
}
