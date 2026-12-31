//! O grupo de projetos pela linha de comando e pelo MCP (`aylis-tool group`): os dois mexem só no
//! arquivo `.aylisgroup` ([`aylis_project::group`]), como a IDE.

use std::path::Path;

use aylis_project::group::ProjectGroup;

pub const USAGE: &str = "uso: aylis-tool group <grupo.aylisgroup> [list | new | add <projeto> | remove <projeto> | up <projeto> | down <projeto> | rename <nome>]";

/// Faz `action` no grupo `file` e devolve como ele ficou.
pub fn command(file: &Path, action: &str, value: &str) -> Result<String, String> {
    if action == "new" {
        let group = ProjectGroup::new(std::path::absolute(file).map_err(|e| format!("{}: {e}", file.display()))?);
        if group.path.exists() {
            return Err(format!("{} já existe", group.path.display()));
        }
        group.save()?;
        return Ok(describe(&group));
    }
    let mut group = ProjectGroup::open(file)?;
    if action == "list" {
        return Ok(describe(&group));
    }
    if value.trim().is_empty() {
        return Err(USAGE.into());
    }
    let project = std::path::absolute(value).map_err(|e| format!("{value}: {e}"))?;
    let outside = || format!("{value} não está no grupo {}", group.name());
    match action {
        "add" => {
            // O caminho errado não entra na lista.
            aylis_project::Project::open(&project)?;
            group.add(&project)?;
        }
        "remove" if group.index_of(&project).is_none() => return Err(outside()),
        "remove" => {
            group.remove(&project);
        }
        "up" | "down" if group.index_of(&project).is_none() => return Err(outside()),
        "up" | "down" => {
            group.shift(&project, if action == "up" { -1 } else { 1 });
        }
        "rename" => group.rename(value)?,
        _ => return Err(USAGE.into()),
    }
    group.save()?;
    Ok(describe(&group))
}

fn describe(group: &ProjectGroup) -> String {
    let mut text = format!("{} ({} projeto(s))", group.path.display(), group.projects.len());
    for (i, p) in group.projects.iter().enumerate() {
        text.push_str(&format!("\n{}. {}{}", i + 1, p.display(), if p.is_file() { "" } else { "  (não encontrado)" }));
    }
    text
}

/// Faz `run` em cada projeto do grupo, na ordem. O erro de um não impede os outros; no fim, o erro diz
/// quais falharam.
pub fn each(file: &Path, mut run: impl FnMut(&Path) -> Result<(), String>) -> Result<(), String> {
    let group = ProjectGroup::open(file)?;
    let mut failed = Vec::new();
    for project in &group.projects {
        let name = project.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        println!("\n== {name}");
        if let Err(e) = run(project) {
            // Com `--json`, o erro já saiu no JSON e vem vazio.
            if !e.is_empty() {
                eprintln!("{e}");
            }
            failed.push(name);
        }
    }
    if failed.is_empty() { Ok(()) } else { Err(format!("{} de {} projeto(s) com erro: {}", failed.len(), group.projects.len(), failed.join(", "))) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_edits_only_the_list() {
        let dir = std::env::temp_dir().join(format!("aylis-group-command-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let new = |name: &str| aylis_project::new_project::create_with(&dir, name, &Default::default()).unwrap().path;
        let (a, b) = (new("Um"), new("Dois"));
        let file = dir.join("Loja.aylisgroup");
        command(&file, "new", "").unwrap();
        assert!(command(&file, "new", "").is_err(), "não grava por cima");
        command(&file, "add", &a.display().to_string()).unwrap();
        command(&file, "add", &b.display().to_string()).unwrap();
        assert!(command(&file, "add", &dir.join("Nada.aylisproj").display().to_string()).is_err());
        let text = command(&file, "up", &b.display().to_string()).unwrap();
        assert!(text.find("Dois.aylisproj") < text.find("Um.aylisproj"), "{text}");
        let mut seen = Vec::new();
        let failed = each(&file, |p| {
            seen.push(p.to_path_buf());
            if p.ends_with("Dois.aylisproj") { Err("x".into()) } else { Ok(()) }
        });
        assert_eq!(seen.len(), 2, "o erro do primeiro não para o segundo");
        assert!(failed.unwrap_err().contains("1 de 2"));
        command(&file, "remove", &a.display().to_string()).unwrap();
        assert!(command(&file, "remove", &a.display().to_string()).is_err());
        assert!(a.is_file(), "o projeto continua na pasta");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
