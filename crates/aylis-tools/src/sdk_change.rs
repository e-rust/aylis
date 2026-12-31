//! O projeto que passa para outra cópia do Aylis pelo mesmo caminho: a junção `.aylis/sdk` muda de
//! alvo, e o cargo, que só compara o caminho e as datas dos fontes, dá os crates do Aylis por
//! compilados quando os da outra cópia são mais antigos que a compilação anterior. O projeto então
//! não achava o que só a outra cópia tem (18/12).
//!
//! Antes de compilar, o que foi compilado através da junção antes de ela apontar para a cópia de
//! agora perde a unidade na pasta de compilação, e o cargo a refaz. A data que vale é a do `.d`, que
//! só o rustc grava (a impressão digital o cargo toca a cada uso).

use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::units;

/// Que alvo cada junção tinha na última conferência, dentro da pasta de compilação: sem mudança, a
/// pasta não é percorrida.
const FILE: &str = ".aylis-links.json";

/// O caminho sem `.` e `..`, sem resolver a junção (o cargo escreve o caminho assim).
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// O caminho para comparar com o texto de um `.d`.
fn comparable(text: &str) -> String {
    let text = text.replace("\\ ", " ").replace('\\', "/");
    if cfg!(windows) { text.to_lowercase() } else { text }
}

/// A junção pela qual o projeto em `dir` chega ao Aylis, e a data dela. `None`: ele vem do
/// crates.io ou de uma pasta de verdade.
fn link_of(dir: &Path) -> Option<(PathBuf, SystemTime)> {
    let dir = std::path::absolute(dir).ok()?;
    let doc: toml_edit::DocumentMut = std::fs::read_to_string(dir.join("Cargo.toml")).ok()?.parse().ok()?;
    let path = doc.get("dependencies")?.get("aylis")?.get("path")?.as_str()?;
    let krate = lexical(&dir.join(path));
    // `<junção>/crates/aylis`: um link acima do projeto vale para ele inteiro e não troca o Aylis.
    krate.ancestors().skip(1).take(2).find_map(|p| {
        std::fs::read_link(p).ok()?;
        Some((p.to_path_buf(), std::fs::symlink_metadata(p).ok()?.modified().ok()?))
    })
}

/// O que identifica o alvo atual da junção.
fn state(link: &Path, since: SystemTime) -> String {
    let target = link.canonicalize().unwrap_or_default();
    format!("{} {}", since.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos()), target.display())
}

fn load(target: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(target.join(FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Os `.d` de uma unidade (na pasta dela, no caso de um build script do formato antigo).
fn dep_files(files: &[PathBuf]) -> Vec<PathBuf> {
    let is_d = |p: &Path| p.extension().is_some_and(|e| e == "d");
    let mut out: Vec<PathBuf> = files.iter().filter(|p| is_d(p)).cloned().collect();
    for dir in files.iter().filter(|p| p.is_dir()) {
        out.extend(std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| is_d(p)));
    }
    out
}

/// As unidades do perfil compiladas pela junção antes de `since`.
fn stale(profile: &Path, link: &Path, since: SystemTime) -> HashSet<String> {
    let through = comparable(&format!("{}/", link.display()));
    let all: HashSet<String> = units::list(profile).into_iter().map(|u| u.hash).collect();
    let old = |d: &PathBuf| std::fs::metadata(d).and_then(|m| m.modified()).is_ok_and(|t| t < since);
    let uses = |d: &PathBuf| std::fs::read(d).is_ok_and(|t| comparable(&String::from_utf8_lossy(&t)).contains(&through));
    units::files(profile, &all).into_iter().filter(|(_, files)| dep_files(files).iter().any(|d| old(d) && uses(d))).map(|(hash, _)| hash).collect()
}

/// Confere a junção do projeto em `dir` antes de compilar em `target`; devolve quantas unidades
/// saíram. `shared` é a pasta principal, quando `target` é uma ao lado dela: o que veio da principal
/// pode ainda ser do Aylis anterior.
pub(crate) fn prepare(target: &Path, shared: &Path, dir: &Path) -> usize {
    let Some((link, since)) = link_of(dir) else { return 0 };
    let (key, now) = (link.display().to_string(), state(&link, since));
    let current = |folder: &Path| load(folder).get(&key) == Some(&now);
    if current(target) && (target == shared || current(shared)) {
        return 0;
    }
    // Sem esperar a trava do cargo: estas unidades são só deste projeto, e outro cargo que esteja
    // compilando não as lê.
    let mut removed = 0;
    let mut left = false;
    for profile in crate::cleanup::profiles(target) {
        let stale = stale(&profile, &link, since);
        crate::cleanup::delete_units(&profile, &stale);
        let kept = units::list(&profile).iter().filter(|u| stale.contains(&u.hash)).count();
        // Um arquivo preso (a `.dll` aberta por outro programa): confere de novo na próxima.
        left |= kept > 0;
        removed += stale.len() - kept;
    }
    if !left {
        if let Some(_lock) = crate::build_index::lock(target) {
            let mut links = load(target);
            links.retain(|link, _| std::fs::symlink_metadata(link).is_ok());
            links.insert(key, now);
            let tmp = target.join(format!("{FILE}.tmp"));
            let _ = std::fs::write(&tmp, serde_json::to_string_pretty(&links).unwrap_or_default() + "\n").and_then(|_| std::fs::rename(&tmp, target.join(FILE)));
        }
    }
    removed
}
