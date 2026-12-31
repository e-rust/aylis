//! O grupo de projetos (`.aylisgroup`): os projetos que se trabalham juntos (o app, a API dele,
//! uma biblioteca), na ordem em que aparecem.
//!
//! O arquivo só tem a lista. O que é de cada projeto continua no `.aylisproj` dele, e tirar um
//! projeto do grupo não apaga nada. Os caminhos são relativos à pasta do grupo (a pasta inteira pode
//! mudar de lugar), com `/` em todos os sistemas.

use std::path::{Component, Path, PathBuf};

use crate::{EXTENSION, Error, FORMAT_VERSION};

/// A extensão do arquivo do grupo.
pub const GROUP_EXTENSION: &str = "aylisgroup";

/// O que o arquivo guarda.
#[derive(serde::Serialize, serde::Deserialize)]
struct Stored {
    aylis: u32,
    #[serde(default)]
    projects: Vec<String>,
}

/// Um grupo aberto: o arquivo e os projetos dele, com o caminho completo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProjectGroup {
    pub path: PathBuf,
    pub projects: Vec<PathBuf>,
}

/// O caminho é de um grupo (pela extensão)?
pub fn is_group(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(GROUP_EXTENSION))
}

/// O caminho sem `.` nem `..`, sem ir ao disco (o projeto pode não existir mais).
fn clean(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir if out.file_name().is_some() => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// O mesmo arquivo? No Windows e no macOS a caixa não conta.
fn same(a: &Path, b: &Path) -> bool {
    let (a, b) = (clean(a), clean(b));
    a == b || cfg!(any(windows, target_os = "macos")) && a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

/// `target` a partir da pasta `base`, com `/`; em outra unidade, o caminho completo.
fn relative(base: &Path, target: &Path) -> String {
    let (base, target) = (clean(base), clean(target));
    let (from, to): (Vec<_>, Vec<_>) = (base.components().collect(), target.components().collect());
    let equal = |a: &Component, b: &Component| same(Path::new(a), Path::new(b));
    let common = from.iter().zip(&to).take_while(|(a, b)| equal(a, b)).count();
    if common == 0 {
        return target.to_string_lossy().replace('\\', "/");
    }
    let up = std::iter::repeat_n("..".to_string(), from.len() - common);
    let down = to[common..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned());
    up.chain(down).collect::<Vec<_>>().join("/")
}

impl ProjectGroup {
    /// Um grupo novo, ainda sem projetos nem arquivo (o [`ProjectGroup::save`] grava).
    pub fn new(path: impl Into<PathBuf>) -> Self {
        let mut path = path.into();
        if !is_group(&path) {
            path = PathBuf::from(format!("{}.{GROUP_EXTENSION}", path.display()));
        }
        Self { path: clean(&path), projects: Vec::new() }
    }

    pub fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = clean(&std::path::absolute(path.as_ref()).unwrap_or_else(|_| path.as_ref().to_path_buf()));
        let text = std::fs::read_to_string(&path).map_err(|e| format!("não consegui ler {}: {e}", path.display()))?;
        let stored: Stored = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: {e}", path.display()))?;
        if stored.aylis > FORMAT_VERSION {
            return Err(format!("{}: formato {} é mais novo que este Aylis (que lê o {FORMAT_VERSION}): atualize o Aylis", path.display(), stored.aylis));
        }
        let mut group = Self { path, projects: Vec::new() };
        let dir = group.dir();
        for file in stored.projects {
            let project = clean(&dir.join(file));
            // Repetido no arquivo (uma junção de alterações do git, por exemplo): vale um só.
            if group.index_of(&project).is_none() {
                group.projects.push(project);
            }
        }
        Ok(group)
    }

    pub fn save(&self) -> Result<(), Error> {
        let dir = self.dir();
        let stored = Stored { aylis: FORMAT_VERSION, projects: self.projects.iter().map(|p| relative(&dir, p)).collect() };
        let text = serde_json::to_string_pretty(&stored).map_err(|e| e.to_string())? + "\n";
        if std::fs::read_to_string(&self.path).ok().as_deref() == Some(text.as_str()) {
            return Ok(());
        }
        std::fs::write(&self.path, text).map_err(|e| format!("não consegui gravar {}: {e}", self.path.display()))
    }

    /// O nome que aparece: o do arquivo.
    pub fn name(&self) -> String {
        self.path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }

    pub fn dir(&self) -> PathBuf {
        self.path.parent().map(Path::to_path_buf).unwrap_or_default()
    }

    pub fn index_of(&self, project: &Path) -> Option<usize> {
        self.projects.iter().position(|p| same(p, project))
    }

    /// Acrescenta no fim. O que já está no grupo fica onde está.
    pub fn add(&mut self, project: &Path) -> Result<usize, Error> {
        if !project.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION)) {
            return Err(format!("{} não é um projeto do Aylis (.{EXTENSION})", project.display()));
        }
        let project = clean(&std::path::absolute(project).unwrap_or_else(|_| project.to_path_buf()));
        if let Some(i) = self.index_of(&project) {
            return Ok(i);
        }
        self.projects.push(project);
        Ok(self.projects.len() - 1)
    }

    /// Tira do grupo (os arquivos do projeto ficam). `false`: não estava nele.
    pub fn remove(&mut self, project: &Path) -> bool {
        let index = self.index_of(project);
        if let Some(i) = index {
            self.projects.remove(i);
        }
        index.is_some()
    }

    /// Sobe (`-1`) ou desce (`1`) o projeto na lista. `false`: já está na ponta ou fora do grupo.
    pub fn shift(&mut self, project: &Path, by: isize) -> bool {
        let Some(from) = self.index_of(project) else { return false };
        let Some(to) = from.checked_add_signed(by).filter(|&to| to < self.projects.len() && to != from) else { return false };
        let item = self.projects.remove(from);
        self.projects.insert(to, item);
        true
    }

    /// Grava com outro nome, na mesma pasta, e apaga o arquivo antigo.
    pub fn rename(&mut self, name: &str) -> Result<(), Error> {
        let name = name.trim();
        if name.is_empty() || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) || name.starts_with('.') {
            return Err(format!("nome de grupo inválido: \"{name}\""));
        }
        let new = self.dir().join(format!("{name}.{GROUP_EXTENSION}"));
        if new == self.path {
            return Ok(());
        }
        // Só a caixa mudou: no Windows é o mesmo arquivo, e não um que já existe.
        if new.exists() && !same(&new, &self.path) {
            return Err(format!("{} já existe", new.display()));
        }
        if self.path.exists() {
            std::fs::rename(&self.path, &new).map_err(|e| format!("não consegui renomear {}: {e}", self.path.display()))?;
        }
        self.path = new;
        self.save()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aylis-group-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_file_keeps_the_order_and_relative_paths() {
        let dir = folder("file");
        let mut group = ProjectGroup::new(dir.join("work").join("Loja"));
        std::fs::create_dir_all(group.dir()).unwrap();
        group.add(&dir.join("work/App/App.aylisproj")).unwrap();
        group.add(&dir.join("Api/Api.aylisproj")).unwrap();
        assert!(group.add(&dir.join("Api/leia.md")).is_err());
        // O mesmo, escrito de outro jeito, não entra duas vezes.
        assert_eq!(group.add(&dir.join("work/../Api/Api.aylisproj")).unwrap(), 1);
        group.save().unwrap();
        let text = std::fs::read_to_string(dir.join("work/Loja.aylisgroup")).unwrap();
        assert!(text.contains("\"App/App.aylisproj\"") && text.contains("\"../Api/Api.aylisproj\""), "{text}");
        let again = ProjectGroup::open(dir.join("work/Loja.aylisgroup")).unwrap();
        assert_eq!(again.name(), "Loja");
        assert_eq!(again.projects, group.projects);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn projects_move_and_leave() {
        let dir = folder("move");
        let mut group = ProjectGroup::new(dir.join("G.aylisgroup"));
        let files: Vec<PathBuf> = ["A", "B", "C"].iter().map(|n| dir.join(format!("{n}/{n}.aylisproj"))).collect();
        for f in &files {
            group.add(f).unwrap();
        }
        assert!(!group.shift(&files[0], -1) && !group.shift(&files[2], 1));
        assert!(group.shift(&files[2], -1));
        assert_eq!(group.projects.iter().map(|p| p.file_stem().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>(), ["A", "C", "B"]);
        assert!(group.remove(&files[0]) && !group.remove(&files[0]));
        assert_eq!(group.projects.len(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn renaming_moves_the_file() {
        let dir = folder("rename");
        let mut group = ProjectGroup::new(dir.join("Antes.aylisgroup"));
        group.save().unwrap();
        ProjectGroup::new(dir.join("Outro.aylisgroup")).save().unwrap();
        assert!(group.rename("Outro").is_err() && group.rename("a/b").is_err() && group.rename(" ").is_err());
        group.rename("Depois").unwrap();
        assert!(dir.join("Depois.aylisgroup").exists() && !dir.join("Antes.aylisgroup").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_newer_format_is_refused() {
        let dir = folder("newer");
        std::fs::write(dir.join("N.aylisgroup"), "{\"aylis\": 99, \"projects\": []}").unwrap();
        assert!(ProjectGroup::open(dir.join("N.aylisgroup")).unwrap_err().contains("mais novo"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
