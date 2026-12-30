//! As três versões do repositório do Aylis, cada uma com o número dela: o Aylis (os crates do crates.io,
//! que os apps usam), a IDE e o `aylis-tool` (com o MCP). `aylis-tool version` mostra, e
//! `aylis-tool version ide 0.35.0` muda. O que cada mudança publica: `docs/versoes.md`.

use std::path::{Path, PathBuf};

/// Uma das três partes com versão própria.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Core,
    Ide,
    Tool,
}

impl Part {
    pub const ALL: [Part; 3] = [Part::Core, Part::Ide, Part::Tool];

    pub fn name(self) -> &'static str {
        match self {
            Part::Core => "core",
            Part::Ide => "ide",
            Part::Tool => "tool",
        }
    }

    pub fn parse(name: &str) -> Option<Part> {
        Part::ALL.into_iter().find(|p| p.name() == name)
    }

    /// A tag da release. A da IDE é a de sempre: as IDEs já instaladas procuram a versão nova por ela, e
    /// as outras duas não parecem uma versão para elas ([`crate::updates::parse_version`]).
    pub fn tag(self, version: &str) -> String {
        match self {
            Part::Ide => format!("v{version}"),
            _ => format!("{}-v{version}", self.name()),
        }
    }

    /// Os `Cargo.toml` com a versão da parte.
    fn manifests(self, root: &Path) -> Vec<PathBuf> {
        let crates: &[&str] = match self {
            Part::Core => return vec![root.join("Cargo.toml")],
            Part::Ide => &["aylis-ide", "aylis-ide-web"],
            Part::Tool => &["aylis-tools", "aylis-designer", "aylis-migrate"],
        };
        crates.iter().map(|c| root.join("crates").join(c).join("Cargo.toml")).collect()
    }
}

/// A linha `version = "..."` do pacote (ou do workspace): as das dependências são `version.workspace` ou
/// ficam entre chaves.
fn version_line(text: &str) -> Option<(std::ops::Range<usize>, &str)> {
    let start = if text.starts_with("version = \"") { 0 } else { text.find("\nversion = \"")? + 1 } + "version = \"".len();
    let end = start + text[start..].find('"')?;
    Some((start..end, &text[start..end]))
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// A versão da parte no repositório em `root`.
pub fn get(root: &Path, part: Part) -> Result<String, String> {
    let path = part.manifests(root).remove(0);
    version_line(&read(&path)?).map(|(_, v)| v.to_string()).ok_or_else(|| format!("{}: sem a linha da versão", path.display()))
}

/// Muda a versão da parte e devolve os arquivos regravados. A do Aylis também está em cada dependência
/// entre os crates (`=x.y.z`): saem todos juntos.
pub fn set(root: &Path, part: Part, version: &str) -> Result<Vec<PathBuf>, String> {
    if !aylis_project::is_sdk_version(version) {
        return Err(format!("versão inválida: {version} (use x.y.z)"));
    }
    let old = get(root, part)?;
    let mut changed = Vec::new();
    let mut write = |path: PathBuf, before: &str, after: String| -> Result<(), String> {
        if before != after {
            std::fs::write(&path, after).map_err(|e| format!("{}: {e}", path.display()))?;
            changed.push(path);
        }
        Ok(())
    };
    for path in part.manifests(root) {
        let mut text = read(&path)?;
        let before = text.clone();
        let (range, _) = version_line(&text).ok_or_else(|| format!("{}: sem a linha da versão", path.display()))?;
        text.replace_range(range, version);
        write(path, &before, text)?;
    }
    if part == Part::Core {
        let crates = root.join("crates");
        for entry in std::fs::read_dir(&crates).map_err(|e| format!("{}: {e}", crates.display()))?.flatten() {
            let path = entry.path().join("Cargo.toml");
            let Ok(before) = std::fs::read_to_string(&path) else { continue };
            let after = before.replace(&format!("version = \"={old}\""), &format!("version = \"={version}\""));
            write(path, &before, after)?;
        }
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_part_changes_only_its_own_version() {
        let root = std::env::temp_dir().join(format!("aylis_versions_{}", std::process::id()));
        let file = |rel: &str, text: &str| {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        file("Cargo.toml", "[workspace.package]\nversion = \"0.1.0\"\n");
        file("crates/aylis/Cargo.toml", "[package]\nversion.workspace = true\n[dependencies]\naylis-core = { version = \"=0.1.0\", path = \"../aylis-core\" }\nx = { version = \"0.1.0\" }\n");
        for c in ["aylis-ide", "aylis-ide-web", "aylis-tools", "aylis-designer", "aylis-migrate"] {
            file(&format!("crates/{c}/Cargo.toml"), "[package]\nname = \"x\"\nversion = \"0.1.0\"\n[dependencies]\nserde = { version = \"1\" }\n");
        }
        assert_eq!(set(&root, Part::Ide, "0.2.0").unwrap().len(), 2);
        assert_eq!(set(&root, Part::Tool, "0.3.0").unwrap().len(), 3);
        assert_eq!(set(&root, Part::Core, "0.4.0").unwrap().len(), 2);
        assert_eq!(Part::ALL.map(|p| get(&root, p).unwrap()), ["0.4.0", "0.2.0", "0.3.0"]);
        let facade = std::fs::read_to_string(root.join("crates/aylis/Cargo.toml")).unwrap();
        assert!(facade.contains("\"=0.4.0\"") && facade.contains("x = { version = \"0.1.0\" }"), "{facade}");
        assert!(set(&root, Part::Ide, "0.2").is_err());
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A tag do Aylis e a do `aylis-tool` não viram aviso de versão nova da IDE, nem nas já instaladas.
    #[test]
    fn only_the_ide_tag_is_a_new_ide() {
        assert_eq!(Part::ALL.map(|p| crate::updates::is_newer(&p.tag("99.0.0"), "0.33.6")), [false, true, false]);
    }

    /// As dependências entre os crates do Aylis acompanham a versão dele.
    #[test]
    fn the_repository_has_the_three_versions() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for part in Part::ALL {
            assert!(aylis_project::is_sdk_version(&get(&root, part).unwrap()));
        }
        assert_eq!(get(&root, Part::Core).unwrap(), aylis_project::catalog::AYLIS_VERSION);
        assert_eq!(get(&root, Part::Tool).unwrap(), env!("CARGO_PKG_VERSION"));
    }
}
