//! Onde o cargo guarda cada unidade de compilação, nos dois formatos da pasta. Só este módulo conhece
//! os caminhos: a limpeza, o índice e as pastas ao lado perguntam aqui.
//!
//! - Até o cargo 1.99, a unidade fica espalhada, com o hash no nome: `.fingerprint/<pacote>-<hash>`,
//!   `deps/<crate>-<hash>.*`, `examples/<nome>-<hash>.*` e `build/<pacote>-<hash>`.
//! - Do 1.100 em diante, numa pasta só: `build/<pacote>/<hash>`, com `fingerprint/`, `out/` e, na
//!   execução de um build script, `run/`.
//!
//! Depois de atualizar o Rust, a mesma pasta tem os dois.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Uma unidade no disco.
#[derive(Clone, Debug)]
pub(crate) struct Unit {
    pub package: String,
    pub hash: String,
    /// A pasta da impressão digital: sem ela, o cargo compila a unidade de novo.
    pub fingerprint: PathBuf,
}

impl Unit {
    /// A pasta com a unidade inteira (só no formato novo).
    pub fn folder(&self) -> Option<&Path> {
        self.fingerprint.parent().filter(|_| self.fingerprint.file_name().is_some_and(|n| n == "fingerprint"))
    }
}

fn entries(dir: &Path) -> impl Iterator<Item = (String, PathBuf)> + use<> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| (e.file_name().to_string_lossy().to_string(), e.path()))
}

pub(crate) fn is_hash(text: &str) -> bool {
    text.len() == 16 && text.chars().all(|c| c.is_ascii_hexdigit())
}

/// O nome e o hash de `aylis_core-0123456789abcdef.rlib` ou `aylis-core-0123456789abcdef`.
pub(crate) fn name_and_hash(file: &str) -> Option<(&str, &str)> {
    let base = file.split('.').next()?;
    let (name, hash) = base.rsplit_once('-')?;
    (is_hash(hash) && !name.is_empty()).then_some((name, hash))
}

/// A pasta é a de um perfil do cargo (`target/debug`).
pub(crate) fn is_profile(dir: &Path) -> bool {
    dir.join(".fingerprint").is_dir() || (dir.join(".cargo-lock").is_file() && dir.join("build").is_dir())
}

/// As unidades de um perfil.
pub(crate) fn list(profile: &Path) -> Vec<Unit> {
    let mut out: Vec<Unit> = entries(&profile.join(".fingerprint"))
        .filter_map(|(name, fingerprint)| name_and_hash(&name).map(|(p, h)| Unit { package: p.into(), hash: h.into(), fingerprint }))
        .collect();
    // A pasta com hash no nome é de um build script do formato antigo.
    for (package, dir) in entries(&profile.join("build")).filter(|(name, _)| name_and_hash(name).is_none()) {
        out.extend(entries(&dir).filter(|(hash, _)| is_hash(hash)).filter_map(|(hash, unit)| {
            let fingerprint = unit.join("fingerprint");
            fingerprint.is_dir().then(|| Unit { package: package.clone(), hash, fingerprint })
        }));
    }
    out
}

/// O que cada unidade de `hashes` tem no perfil além da impressão digital.
pub(crate) fn files(profile: &Path, hashes: &HashSet<String>) -> HashMap<String, Vec<PathBuf>> {
    let mut out: HashMap<String, Vec<PathBuf>> = HashMap::new();
    for folder in ["deps", "examples", "build"] {
        for (name, path) in entries(&profile.join(folder)) {
            if let Some((_, h)) = name_and_hash(&name).filter(|(_, h)| hashes.contains(*h)) {
                out.entry(h.to_string()).or_default().push(path);
            }
        }
    }
    for unit in list(profile).iter().filter(|u| hashes.contains(&u.hash)) {
        for part in unit.folder().into_iter().flat_map(|f| ["out", "run"].map(|p| f.join(p))) {
            out.entry(unit.hash.clone()).or_default().extend(entries(&part).map(|(_, p)| p));
        }
    }
    out
}

/// As unidades de `cargo check` do perfil: as que só têm `.rmeta` (e o `.d`). O alvo e o nome da
/// impressão digital são os mesmos do build (`lib-aylis_core`).
pub(crate) fn checks(profile: &Path) -> HashSet<String> {
    let (mut meta, mut full) = (HashSet::new(), HashSet::new());
    let mut note = |hash: &str, name: &str| {
        match name.rsplit('.').next() {
            Some("rmeta") => meta.insert(hash.to_string()),
            Some("d") => false,
            _ => full.insert(hash.to_string()),
        };
    };
    for (name, _) in entries(&profile.join("deps")) {
        if let Some((_, hash)) = name_and_hash(&name) {
            note(hash, &name);
        }
    }
    for unit in list(profile) {
        for (name, _) in unit.folder().into_iter().flat_map(|f| entries(&f.join("out"))) {
            note(&unit.hash, &name);
        }
    }
    meta.retain(|h| !full.contains(h));
    meta
}

/// O hash da unidade de um arquivo da pasta de compilação: no nome dele, no da pasta (o build script:
/// `build/<pacote>-<hash>/out`) ou, no formato novo, no caminho (`build/<pacote>/<hash>/out/app.exe`).
pub(crate) fn hash_of(file: &Path) -> Option<String> {
    let names: Vec<String> = file.ancestors().take(4).filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).collect();
    let named = names.iter().take(2).find_map(|n| name_and_hash(n).map(|(_, h)| h.to_string()));
    // `<hash>/out/arquivo` ou, para uma pasta, `<hash>/out`.
    named.or_else(|| (1..names.len()).find(|&i| is_hash(&names[i]) && names[i - 1] == "out").map(|i| names[i].clone()))
}

/// A pasta com os executáveis do perfil (`target/debug`) quando `exe` é um teste do cargo: ele roda em
/// `deps` ou, do 1.100 em diante, em `build/<pacote>/<hash>/out`. `None`: um executável comum.
fn profile_of_test(exe: &Path) -> Option<&Path> {
    let dir = exe.parent()?;
    if dir.ends_with("deps") {
        return dir.parent();
    }
    let hash = dir.parent().filter(|_| dir.ends_with("out"))?;
    let build = hash.parent()?.parent().filter(|b| b.ends_with("build"))?;
    is_hash(&hash.file_name()?.to_string_lossy()).then(|| build.parent())?
}

/// A [`profile_of_test`] deste processo: os testes procuram ali o que o cargo compilou.
pub fn test_profile_dir() -> Option<PathBuf> {
    profile_of_test(&std::env::current_exe().ok()?).map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_executable_is_known_in_both_layouts() {
        let of = |p: &str| profile_of_test(Path::new(p)).map(|p| p.to_string_lossy().replace('\\', "/"));
        assert_eq!(of("t/debug/deps/ide-0123456789abcdef.exe").as_deref(), Some("t/debug"));
        assert_eq!(of("t/debug/build/aylis-ide/0123456789abcdef/out/ide-0123456789abcdef.exe").as_deref(), Some("t/debug"));
        for common in ["t/debug/aylis-ide.exe", "C:/Aylis/aylis-ide.exe", "t/debug/build/app/out/app.exe", "app.exe"] {
            assert_eq!(of(common), None, "{common}");
        }
        assert!(test_profile_dir().is_some(), "este é um teste");
    }

    #[test]
    fn the_hash_is_found_in_both_layouts() {
        let h = "0123456789abcdef";
        let of = |p: String| hash_of(Path::new(&p));
        for path in ["t/debug/deps/app-H.exe", "t/debug/build/app-H/build-script-build.exe", "t/debug/build/app-H/out", "t/debug/build/app/H/out/app.exe", "t/debug/build/app/H/out/libapp-H.rlib", "t/debug/build/app/H/out"] {
            assert_eq!(of(path.replace('H', h)).as_deref(), Some(h), "{path}");
        }
        assert_eq!(of("t/debug/app.exe".into()), None);
        assert_eq!(of(format!("t/{h}/app.exe")), None, "uma pasta qualquer com 16 dígitos");
    }

    #[test]
    fn a_profile_with_both_layouts_lists_both() {
        let profile = std::env::temp_dir().join(format!("aylis_units_{}", std::process::id())).join("debug");
        let _ = std::fs::remove_dir_all(&profile);
        let (a, b, c) = ("00000000000000aa", "00000000000000bb", "00000000000000cc");
        for file in [
            format!(".fingerprint/velho-{a}/lib-velho"),
            format!("deps/libvelho-{a}.rlib"),
            format!("build/velho-{a}/out/x.rs"),
            format!("build/novo/{b}/fingerprint/lib-novo"),
            format!("build/novo/{b}/out/libnovo-{b}.rlib"),
            format!("build/novo/{b}/out/libnovo-{b}.rmeta"),
            format!("build/novo/{c}/fingerprint/lib-novo"),
            format!("build/novo/{c}/out/libnovo-{c}.rmeta"),
        ] {
            let p = profile.join(file);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "x").unwrap();
        }
        let mut found: Vec<(String, String, bool)> = list(&profile).into_iter().map(|u| (u.package.clone(), u.hash.clone(), u.folder().is_some())).collect();
        found.sort();
        assert_eq!(found, [("novo".into(), b.into(), true), ("novo".into(), c.into(), true), ("velho".to_string(), a.to_string(), false)]);
        assert_eq!(checks(&profile), HashSet::from([c.to_string()]));
        let files = files(&profile, &HashSet::from([a.to_string(), b.to_string()]));
        assert_eq!((files.len(), files[a].len(), files[b].len()), (2, 2, 2), "{files:?}");
        // O perfil só com o formato novo é o que tem a trava do cargo.
        std::fs::remove_dir_all(profile.join(".fingerprint")).unwrap();
        assert!(!is_profile(&profile));
        std::fs::write(profile.join(".cargo-lock"), "").unwrap();
        assert!(is_profile(&profile) && !is_profile(&profile.join("build")));
        let _ = std::fs::remove_dir_all(profile.parent().unwrap());
    }
}
