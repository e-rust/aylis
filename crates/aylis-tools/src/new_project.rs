//! O `new_project` do MCP: cria o projeto pelos argumentos da ferramenta, o confia nesta pasta e grava o
//! guia para agentes. A IDE abre o que saiu daqui; sem ela, quem abre é o `aylis-tool mcp`.

use std::path::Path;

use aylis_project::Project;
use serde_json::Value;

fn arg<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// Cria o projeto de `args` (`dir`, `name`, `kind`, `template`, `here`, `agent_guide`). `tool`: o
/// `aylis-tool` que o guia cita. Devolve o projeto e os avisos para o agente.
pub fn create(args: &Value, tool: Option<&Path>) -> Result<(Project, Vec<String>), String> {
    let dir = std::path::PathBuf::from(arg(args, "dir"));
    let kind = match arg(args, "kind") {
        "" => aylis_project::ProjectKind::App,
        k => aylis_project::ProjectKind::parse(k).ok_or_else(|| format!("tipo de projeto desconhecido: {k} (app, console, service ou library)"))?,
    };
    let api = match arg(args, "template") {
        "" => false,
        t if t.eq_ignore_ascii_case(aylis_project::new_project::API_TEMPLATE) => {
            aylis_project::new_project::check_api(kind)?;
            true
        }
        t => return Err(format!("modelo desconhecido: {t} (use api)")),
    };
    std::fs::create_dir_all(&dir).map_err(|e| format!("não consegui criar {}: {e}", dir.display()))?;
    // `here`: o projeto direto em `dir`, que pode já ter outras coisas (o app dentro de um
    // repositório); sem ele, numa pasta nova `dir/<nome>`.
    let here = args.get("here").and_then(Value::as_bool).unwrap_or(false);
    let mut project = if here { aylis_project::create_at_kind(&dir, arg(args, "name"), kind)? } else { aylis_project::create_kind(&dir, arg(args, "name"), kind)? };
    if api {
        aylis_project::new_project::add_api(&mut project)?;
    }
    // Criado aqui: confiável (um projeto que já existia não passa por este caminho).
    crate::trust::trust(&project.dir())?;
    // O guia para agentes, como no Novo projeto (marcado por padrão).
    let guide = if args.get("agent_guide").and_then(Value::as_bool).unwrap_or(true) {
        aylis_project::agents::write_guide(&project, tool)?
    } else {
        Vec::new()
    };
    let mut notes = vec!["Confiável nesta pasta: mover o projeto para outra pasta conta como projeto de fora (modo restrito até o usuário confiar). Para criar onde ele vai ficar, use `here`.".to_string()];
    if !guide.is_empty() {
        let names: Vec<String> = guide.iter().filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).collect();
        notes.push(format!("Guia para agentes gravado: {} (leia o AGENTS.md: as regras do código deste projeto).", names.join(", ")));
    }
    // O gancho que impede gravar direto nos arquivos que a IDE guarda (com o MCP ligado).
    if project.dir().join(".claude").join("settings.local.json").is_file() {
        notes.push("Criado .claude/settings.local.json: o gancho que impede o agente de gravar direto nos arquivos que a IDE guarda (fora do git, pelo .claude/.gitignore).".into());
    }
    Ok((project, notes))
}
