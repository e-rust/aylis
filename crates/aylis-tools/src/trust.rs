//! Projetos confiáveis: abrir um projeto de fora não pode executar nada dele (servidor de
//! linguagem, compilar, executar). A lista fica em `%USERPROFILE%\.aylis\trusted.json`
//! (`~/.aylis`); uma pasta confiável vale para tudo dentro dela (dá para confiar numa pasta-mãe
//! inteira). Os projetos criados na IDE entram sozinhos, e os exemplos que vêm com o aylis também.
//!
//! Fora do `AppData` de propósito, como as Opções ([`crate::settings`]): os processos que o Claude
//! Desktop abre veem uma cópia privada dele, e o projeto confiado na IDE continuava restrito para as
//! sessões. A lista de antes (`%LOCALAPPDATA%\aylis\trusted.json`) é somada uma vez por versão dela.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::{Value, json};

/// Outro arquivo no lugar da lista (os testes, para não mexer na do usuário).
pub const FILE_ENV: &str = "AYLIS_TRUSTED_FILE";

/// A lista e o que já foi trazido do lugar antigo (a data e o tamanho de cada versão dele: a cópia
/// privada do Claude e a do usuário têm o mesmo caminho).
#[derive(Default)]
struct List {
    folders: Vec<String>,
    imported: Vec<String>,
}

fn file() -> Option<PathBuf> {
    if let Some(file) = std::env::var_os(FILE_ENV) {
        return Some(file.into());
    }
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
    Some(PathBuf::from(home).join(".aylis").join("trusted.json"))
}

/// Onde a lista ficava até a 0.34.0.
fn old_file() -> Option<PathBuf> {
    if std::env::var_os(FILE_ENV).is_some() {
        return None;
    }
    Some(crate::dap::tools_dir()?.parent()?.join("trusted.json"))
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

fn parse(path: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// A lista em `file`, com a de `old` somada se essa versão dela ainda não entrou.
fn load(file: &Path, old: Option<&Path>) -> List {
    let saved = parse(file).unwrap_or_default();
    let mut list = List { folders: strings(&saved["folders"]), imported: strings(&saved["imported"]) };
    let Some(old) = old else { return list };
    let Ok(meta) = std::fs::metadata(old) else { return list };
    let stamp = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    let stamp = format!("{stamp}-{}", meta.len());
    if !list.imported.contains(&stamp) {
        for folder in strings(&parse(old).unwrap_or_default()) {
            if !list.folders.contains(&folder) {
                list.folders.push(folder);
            }
        }
        list.imported.push(stamp);
        let _ = save(file, &list);
    }
    list
}

fn save(path: &Path, list: &List) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(&json!({ "folders": list.folders, "imported": list.imported })).map_err(|e| e.to_string())?;
    // Inteiro de uma vez: a IDE e as sessões leem este arquivo ao mesmo tempo.
    let temp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    std::fs::write(&temp, text + "\n").and_then(|_| std::fs::rename(&temp, path)).map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        format!("{}: {e}", path.display())
    })
}

/// Muda a lista e grava.
fn change(edit: impl FnOnce(&mut Vec<String>)) -> Result<(), String> {
    let path = file().ok_or("sem pasta de dados do usuário")?;
    let mut list = load(&path, old_file().as_deref());
    let before = list.folders.clone();
    edit(&mut list.folders);
    if list.folders == before { Ok(()) } else { save(&path, &list) }
}

/// A recusa do MCP num projeto em modo restrito (a confiança é só do usuário, na IDE).
pub const RESTRICTED: &str = "o projeto está em modo restrito (não foi criado nem confiado nesta pasta; um projeto movido de pasta também conta como de fora): compilar, executar e publicar ficam desligados até o usuário confiar nele na IDE (o diálogo \"Confiar neste projeto?\" ou Projeto → Opções do projeto → Confiar neste projeto) ou no terminal dele (aylis-tool trust <projeto.aylisproj>). Peça isso ao usuário; o MCP não confirma.";

/// O caminho comparável: absoluto, sem o `\\?\` do Windows, barras normais e (no Windows)
/// em minúsculas.
fn key(dir: &Path) -> String {
    let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    let text = dir.to_string_lossy().trim_start_matches(r"\\?\").replace('\\', "/").trim_end_matches('/').to_string();
    if cfg!(windows) { text.to_lowercase() } else { text }
}

fn read() -> Vec<String> {
    file().map(|f| load(&f, old_file().as_deref()).folders).unwrap_or_default()
}

fn inside(dir: &str, parent: &str) -> bool {
    dir == parent || dir.strip_prefix(parent).is_some_and(|rest| rest.starts_with('/'))
}

/// A pasta (de um projeto) é confiável: está na lista (ou dentro de uma pasta da lista) ou é
/// um exemplo do próprio aylis.
pub fn is_trusted(dir: &Path) -> bool {
    let k = key(dir);
    let root = key(Path::new(&aylis_project::codegen::aylis_root()));
    inside(&k, &format!("{root}/examples")) || read().iter().any(|t| inside(&k, t))
}

/// Põe a pasta na lista.
pub fn trust(dir: &Path) -> Result<(), String> {
    let k = key(dir);
    change(|list| {
        if !list.iter().any(|t| inside(&k, t)) {
            list.push(k);
        }
    })
}

/// As pastas confiáveis (para a tela de opções).
pub fn list() -> Vec<String> {
    read()
}

/// Tira da lista as pastas que não existem mais (projetos apagados, pastas temporárias).
pub fn prune() {
    let _ = change(|list| list.retain(|t| Path::new(t).is_dir()));
}

/// Tira da lista a pasta `dir` (o caminho como no disco).
pub fn forget_dir(dir: &Path) {
    let _ = forget(&key(dir));
}

/// Tira uma pasta da lista.
pub fn forget(dir: &str) -> Result<(), String> {
    change(|list| list.retain(|t| t != dir))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O defeito de 30/12: a lista de cada lado (a do usuário e a cópia privada das sessões) era outra.
    /// As duas entram na nova, uma vez, e o que foi tirado dela não volta.
    #[test]
    fn the_old_lists_are_added_once_and_what_was_removed_stays_out() {
        let dir = std::env::temp_dir().join(format!("aylis_trust_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (new, user, private) = (dir.join("novo/trusted.json"), dir.join("a.json"), dir.join("b.json"));
        std::fs::write(&user, r#"["c:/loja"]"#).unwrap();
        std::fs::write(&private, r#"["c:/loja", "c:/agenda"]"#).unwrap();
        assert_eq!(load(&new, Some(&private)).folders, ["c:/loja", "c:/agenda"]);
        let mut list = load(&new, Some(&user));
        assert_eq!((list.folders.len(), list.imported.len()), (2, 2));
        list.folders.retain(|f| f != "c:/loja");
        save(&new, &list).unwrap();
        for old in [&user, &private] {
            assert_eq!(load(&new, Some(old)).folders, ["c:/agenda"], "o tirado não volta");
        }
        // Uma IDE anterior confiou noutro projeto: a versão nova do arquivo dela entra.
        std::fs::write(&user, r#"["c:/loja", "c:/estoque"]"#).unwrap();
        assert!(load(&new, Some(&user)).folders.contains(&"c:/estoque".to_string()));
        assert_eq!(load(&new, None).folders.len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn folders_contain_their_subfolders_only() {
        assert!(inside("c:/proj/loja", "c:/proj"));
        assert!(inside("c:/proj", "c:/proj"));
        assert!(!inside("c:/projetos", "c:/proj"));
        // Os exemplos do aylis são confiáveis sem estar na lista.
        let example = Path::new(&aylis_project::codegen::aylis_root()).join("examples").join("Paint");
        assert!(is_trusted(&example));
    }
}
