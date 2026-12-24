//! As páginas que uma API mostra (a documentação e as estatísticas): projetos web do Aylis em
//! `crates/aylis-api/pages`. O `aylis-tool api-pages` publica as prontas, que vão dentro do programa
//! da API, e cria a personalizada de um projeto: uma cópia para ele mudar, publicada nos `assets`.

use std::io::Write;
use std::path::{Path, PathBuf};

use aylis_api::model::{ApiPage, ServerInfo};
use aylis_project::Project;

use crate::process::{Control, Event};
use crate::publish::{self, Options, Published};
use crate::{Sink, Target};

/// A pasta do projeto da API com as páginas personalizadas.
const PAGES: &str = "pages";

/// O projeto de uma página pronta.
fn original(page: ApiPage) -> PathBuf {
    Path::new(&aylis_project::codegen::aylis_root()).join("crates/aylis-api/pages").join(page.project())
}

/// O `.aylisproj` da página personalizada de um projeto (existindo ou não).
pub fn project_file(project: &Project, page: ApiPage) -> PathBuf {
    project.dir().join(PAGES).join(page.project()).join(format!("{}.aylisproj", page.project()))
}

/// A pasta onde a personalizada é publicada, relativa ao projeto: a do `ApiServer`, ou a sugerida.
pub fn output(server: &ServerInfo, page: ApiPage) -> String {
    match server.page_folder(page).trim() {
        "" => format!("assets/{}", page.folder()),
        folder => folder.replace('\\', "/").trim_end_matches('/').to_string(),
    }
}

/// Copia o projeto da página para o projeto da API (`pages/ApiDocs`), se ainda não está lá.
pub fn customize(project: &Project, page: ApiPage) -> Result<Project, String> {
    let file = project_file(project, page);
    if file.is_file() {
        return Project::open(&file);
    }
    let dir = project.dir().join(PAGES).join(page.project());
    if dir.exists() {
        return Err(format!("{} já existe e não é o projeto da página", dir.display()));
    }
    let from = original(page);
    if !from.is_dir() {
        return Err(format!("falta o projeto da página em {}", from.display()));
    }
    copy(&from, &dir)?;
    let mut copied = Project::open(&file)?;
    // O Aylis da página é o do projeto; uma pasta relativa conta dois níveis a mais.
    copied.sdk = match project.sdk.trim() {
        "" | "local" | aylis_project::SDK_CRATES_IO => project.sdk.clone(),
        version if aylis_project::is_sdk_version(version) => version.to_string(),
        folder if Path::new(folder).is_absolute() => folder.to_string(),
        folder => format!("../../{folder}"),
    };
    copied.save()?;
    aylis_project::codegen::generate(&copied)?;
    Ok(copied)
}

/// Copia os fontes de um projeto: sem o que se refaz nele.
fn copy(from: &Path, to: &Path) -> Result<(), String> {
    let fail = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    std::fs::create_dir_all(to).map_err(|e| fail(to, e))?;
    for entry in std::fs::read_dir(from).map_err(|e| fail(from, e))?.flatten() {
        let (path, name) = (entry.path(), entry.file_name());
        if [".aylis", "dist", "target", "Cargo.lock"].iter().any(|n| name == *n) {
            continue;
        }
        if path.is_dir() {
            copy(&path, &to.join(&name))?;
        } else {
            std::fs::copy(&path, to.join(&name)).map_err(|e| fail(&path, e))?;
        }
    }
    Ok(())
}

/// Publica a página personalizada na pasta que a API serve. Só troca a que está lá quando a nova
/// compilou.
pub fn publish_custom(project: &Project, server: &ServerInfo, page: ApiPage, control: &Control, sink: Sink) -> Result<PathBuf, String> {
    let custom = Project::open(&project_file(project, page))?;
    let folder = output(server, page);
    let folder = aylis_api::model::asset_folder(&folder).ok_or_else(|| format!("a pasta da página fica nos assets do projeto: {folder}"))?;
    let out = project.dir().join(&folder);
    if out.exists() && !out.join("index.html").is_file() && std::fs::read_dir(&out).is_ok_and(|mut d| d.next().is_some()) {
        return Err(format!("{} tem outros arquivos: escolha outra pasta para a página", out.display()));
    }
    let made = build(&custom, control, sink)?;
    if out.exists() {
        std::fs::remove_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    }
    copy(&made.dir, &out)?;
    let _ = std::fs::remove_dir_all(&made.dir);
    Ok(out)
}

/// Publica para o navegador no `dist` do projeto da página.
fn build(page: &Project, control: &Control, sink: Sink) -> Result<Published, String> {
    let made = publish::publish(page, &Options::new(Target::Web), control, sink)?;
    // A API não usa o service worker: a página é sempre a do programa que está no ar.
    let html = std::fs::read_to_string(&made.main).map_err(|e| format!("{}: {e}", made.main.display()))?;
    let mut html = html.replace(publish::REGISTER_SERVICE_WORKER, "");
    if !html.contains("rel=\"icon\"") {
        // Sem dizer o ícone, o navegador pede o `/favicon.ico` à API, e o pedido entra nos números dela.
        html = html.replacen("<head>", "<head>\n  <link rel=\"icon\" href=\"data:,\">", 1);
    }
    std::fs::write(&made.main, html).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(made.dir.join("sw.js"));
    Ok(made)
}

/// Refaz uma página pronta em `crates/aylis-api/resources/pages`; devolve o tamanho compactado.
fn pack(page: ApiPage, control: &Control, sink: Sink) -> Result<usize, String> {
    let made = build(&Project::open(&original(page).join(format!("{}.aylisproj", page.project())))?, control, sink)?;
    let read = |p: &Path| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()));
    let mut html = std::fs::read_to_string(&made.main).map_err(|e| e.to_string())?;
    let out = Path::new(&aylis_project::codegen::aylis_root()).join("crates/aylis-api/resources/pages").join(page.folder());
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut total = 0;
    let mut write = |name: &str, bytes: &[u8]| -> Result<(), String> {
        // Sem data nem nome no cabeçalho: a mesma página dá o mesmo arquivo.
        let mut gz = flate2::GzBuilder::new().mtime(0).write(Vec::new(), flate2::Compression::best());
        let packed = gz.write_all(bytes).and_then(|_| gz.finish()).map_err(|e| e.to_string())?;
        total += packed.len();
        std::fs::write(out.join(format!("{name}.gz")), packed).map_err(|e| e.to_string())
    };
    // Os nomes fixos: quem diz que a página mudou é o ETag.
    let mut found = 0;
    for entry in std::fs::read_dir(made.dir.join("pkg")).map_err(|e| e.to_string())?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some((_, kind)) = name.rsplit_once('.') else { return Err(format!("a página pronta não leva pastas: pkg/{name}")) };
        if !["js", "wasm"].contains(&kind) {
            return Err(format!("a página pronta só leva o .js e o .wasm: {name}"));
        }
        html = html.replace(&format!("./pkg/{name}"), &format!("./app.{kind}"));
        write(&format!("app.{kind}"), &read(&entry.path())?)?;
        found += 1;
    }
    if found != 2 {
        return Err(format!("a página pronta tem um .js e um .wasm, e vieram {found} arquivos"));
    }
    write("index.html", html.as_bytes())?;
    Ok(total)
}

/// Liga a página no `ApiServer`: a pasta da personalizada e, nas estatísticas, o caminho.
fn connect(project: &Project, server: &ServerInfo, page: ApiPage) -> Result<(), String> {
    let entry = project.form(&server.form).ok_or_else(|| format!("o projeto não tem o form '{}'", server.form))?;
    let path = project.file(&entry.file);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut form: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: {e}", path.display()))?;
    let node = find(&mut form["root"], &server.name).ok_or_else(|| format!("{}: não achei o {}", path.display(), server.name))?;
    node.insert(page.property().into(), output(server, page).into());
    std::fs::write(&path, aylis_json::to_form_text(&form)).map_err(|e| format!("{}: {e}", path.display()))
}

fn find<'a>(node: &'a mut serde_json::Value, name: &str) -> Option<&'a mut serde_json::Map<String, serde_json::Value>> {
    if node["name"] == name {
        return node.as_object_mut();
    }
    node.get_mut("children")?.as_array_mut()?.iter_mut().find_map(|c| find(c, name))
}

/// O `aylis-tool api-pages`: sem projeto, refaz as prontas; com ele e a página (`docs`, `stats`),
/// cria a personalizada, se preciso, e a publica.
pub fn command(args: &[String]) -> Result<(), String> {
    let sink = &mut |e: Event| match e {
        Event::Step(text) => println!("{text}"),
        Event::Line(text, _) => eprintln!("{text}"),
        _ => {}
    };
    let control = Control::default();
    let page = |name: &String| ApiPage::ALL.into_iter().find(|p| p.folder() == name);
    let words: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    match words.as_slice() {
        [file, name] => {
            let page = page(name).ok_or_else(|| format!("não conheço a página {name} (docs, stats)"))?;
            let project = Project::open(Path::new(file.as_str()))?;
            let server = crate::apiroutes::server(&project).ok_or("o projeto não tem um ApiServer")?;
            let custom = customize(&project, page)?;
            println!("{}", custom.path.display());
            let out = publish_custom(&project, &server, page, &control, sink)?;
            connect(&project, &server, page)?;
            println!("{}", out.display());
            Ok(())
        }
        words if words.len() < 2 => {
            let chosen = match words.first() {
                Some(name) => vec![page(name).ok_or_else(|| format!("não conheço a página {name} (docs, stats)"))?],
                None => ApiPage::ALL.to_vec(),
            };
            for page in chosen {
                println!("{}: {} KB compactada", page.project(), pack(page, &control, sink)? / 1024);
            }
            Ok(())
        }
        _ => Err("uso: aylis-tool api-pages [docs|stats] (refaz as prontas) ou api-pages <projeto.aylisproj> <docs|stats> (a personalizada)".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_custom_page_is_a_project_inside_the_api() {
        let dir = std::env::temp_dir().join(format!("aylis_apipages_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let options = aylis_project::new_project::NewProjectOptions { kind: aylis_project::ProjectKind::Console, template: aylis_project::new_project::API_TEMPLATE.into(), ..Default::default() };
        let project = aylis_project::new_project::create_with(&dir, "Loja", &options).unwrap();
        let server = crate::apiroutes::server(&project).unwrap();
        for page in ApiPage::ALL {
            let custom = customize(&project, page).unwrap();
            assert_eq!(custom.path, project_file(&project, page));
            assert!(!custom.dir().join("dist").exists() && !custom.dir().join("rust/Cargo.lock").exists());
            // O que a pessoa mudou fica: a segunda vez só abre.
            let code = custom.dir().join("rust/src/lib.rs");
            std::fs::write(&code, "// mudado").unwrap();
            customize(&project, page).unwrap();
            assert_eq!(std::fs::read_to_string(&code).unwrap(), "// mudado");
            connect(&project, &server, page).unwrap();
        }
        let server = crate::apiroutes::server(&project).unwrap();
        assert_eq!((server.docs_page.as_str(), server.stats_page.as_str()), ("assets/docs", "assets/stats"));

        // Uma pasta com outros arquivos não é apagada para dar lugar à página.
        std::fs::create_dir_all(project.dir().join("assets/docs")).unwrap();
        std::fs::write(project.dir().join("assets/docs/manual.pdf"), "x").unwrap();
        let refused = publish_custom(&project, &server, ApiPage::Docs, &Control::default(), &mut |_| {}).unwrap_err();
        assert!(refused.contains("outros arquivos"), "{refused}");
        assert!(project.dir().join("assets/docs/manual.pdf").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
