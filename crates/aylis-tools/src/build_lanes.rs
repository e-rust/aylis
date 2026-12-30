//! Duas compilações ao mesmo tempo: o cargo tranca a pasta de compilação inteira, e a segunda
//! esperava a primeira acabar. Com a pasta ocupada, a compilação vai para uma pasta ao lado
//! (`target-lane1`), que já nasce com o que o projeto usa do Aylis e das dependências.
//!
//! O que está pronto não é copiado: a pasta ao lado recebe um hard link, o mesmo arquivo com dois
//! nomes, sem ocupar mais disco. O cargo troca um arquivo que recompila em vez de gravar por cima, e
//! uma pasta não mexe na outra; o que ele grava no lugar (os `.d`, as impressões digitais) é copiado.
//! O que a compilação fez a mais do compartilhado volta para a pasta principal do mesmo jeito.
//!
//! O código do próprio projeto não vai junto: compila nas duas pastas. As pastas ao lado entram na
//! limpeza como as outras `target-*` ([`crate::cleanup`]). `build_lanes = off` no `tools.json` desliga.

use std::collections::HashSet;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::build_index::{self, Index};
use crate::cleanup::name_and_hash;

/// Quantas pastas ao lado: além delas, a compilação espera a vez, como antes.
const LANES: usize = 3;
/// Uma espera curta (o `cargo check` do editor) sai mais barata que compilar o projeto noutra pasta.
const PATIENCE: Duration = Duration::from_secs(3);
/// O arquivo que marca a pasta e, trancado, diz que ela está em uso.
pub(crate) const MARKER: &str = ".aylis-lane";
/// Dos arquivos de um build script, os menores que isto são copiados: ele pode gravar por cima.
const COPY_BELOW: u64 = 256 * 1024;

/// Uma pasta ao lado, reservada até sair do escopo.
pub(crate) struct Lane {
    pub dir: PathBuf,
    _claim: File,
}

fn lane_dir(shared: &Path, n: usize) -> PathBuf {
    let name = shared.file_name().unwrap_or_default().to_string_lossy();
    shared.with_file_name(format!("{name}-lane{n}"))
}

/// As pastas ao lado que existem (o executável de um projeto pode estar numa delas).
pub(crate) fn existing(shared: &Path) -> Vec<PathBuf> {
    (1..=LANES).map(|n| lane_dir(shared, n)).filter(|d| d.join(MARKER).is_file()).collect()
}

fn try_claim(dir: &Path) -> Option<File> {
    std::fs::create_dir_all(dir).ok()?;
    let file = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(dir.join(MARKER)).ok()?;
    file.try_lock().ok()?;
    // O último uso, para a limpeza: o que veio da principal guarda a data de lá.
    let _ = file.set_modified(SystemTime::now());
    Some(file)
}

/// A pasta ao lado está reservada por uma compilação.
pub(crate) fn claimed(dir: &Path) -> bool {
    let path = dir.join(MARKER);
    path.is_file() && std::fs::OpenOptions::new().read(true).write(true).open(path).is_ok_and(|f| f.try_lock().is_err())
}

/// Um cargo segura a trava do perfil.
fn locked(profile: &Path) -> bool {
    std::fs::OpenOptions::new().read(true).write(true).open(profile.join(".cargo-lock")).is_ok_and(|f| f.try_lock().is_err())
}

/// Os perfis que a compilação tranca, relativos à pasta: o do computador (os build scripts) e o do
/// alvo. `None`: um perfil que não é o `dev` nem o `release`.
fn profiles_of(args: &[&str]) -> Option<Vec<String>> {
    if args.iter().any(|a| a.starts_with("--profile") || a.starts_with("--target=") || a.starts_with("--target-dir")) {
        return None;
    }
    let profile = if args.contains(&"--release") { "release" } else { "debug" };
    let mut out = vec![profile.to_string()];
    if let Some(i) = args.iter().position(|a| *a == "--target") {
        out.push(format!("{}/{profile}", args.get(i + 1)?));
    }
    Some(out)
}

/// A pasta ao lado para esta compilação, se a principal estiver ocupada. `None`: compila na principal.
pub(crate) fn choose(shared: &Path, args: &[&str], dir: &Path, cancelled: &dyn Fn() -> bool) -> Option<Lane> {
    if crate::settings::tool_text("build_lanes").trim() == "off" {
        return None;
    }
    let profiles = profiles_of(args)?;
    let started = Instant::now();
    while profiles.iter().any(|p| locked(&shared.join(p))) {
        if cancelled() {
            return None;
        }
        if started.elapsed() >= PATIENCE {
            return open(shared, &profiles, dir);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    None
}

fn open(shared: &Path, profiles: &[String], dir: &Path) -> Option<Lane> {
    let (lane, claim) = (1..=LANES).map(|n| lane_dir(shared, n)).find_map(|d| {
        let claim = try_claim(&d)?;
        (!profiles.iter().any(|p| locked(&d.join(p)))).then_some((d, claim))
    })?;
    let index = Index::load(shared);
    // O que este projeto usa; num projeto novo, o do que compilou por último.
    let entry = index.projects.get(&build_index::project_key(dir)).or_else(|| index.projects.values().max_by_key(|p| p.built));
    let units: HashSet<String> = entry.into_iter().flat_map(|p| &p.units).filter(|(_, u)| !u.own).map(|(h, _)| h.clone()).collect();
    for profile in profiles {
        link_units(&shared.join(profile), &lane.join(profile), &units);
    }
    Some(Lane { dir: lane, _claim: claim })
}

/// Devolve à principal o que a compilação na pasta ao lado fez do compartilhado, e anota lá que o
/// projeto o usa. Com a principal ainda ocupada, fica para a próxima.
pub(crate) fn give_back(shared: &Path, lane: &Lane, args: &[&str], dir: &Path, used: &build_index::Collector) {
    let units: Vec<_> = used.units().iter().filter(|(_, own, _)| !own).cloned().collect();
    build_index::record(shared, dir, &units, used.aylis());
    let hashes: HashSet<String> = units.into_iter().map(|(h, ..)| h).collect();
    for profile in profiles_of(args).unwrap_or_default() {
        let to = shared.join(&profile);
        let Some(_lock) = crate::cleanup::cargo_lock(&to) else { continue };
        // Só o que falta: o que está na principal pode ser mais novo que o daqui.
        let present = hashes_in(&to.join(".fingerprint"));
        link_units(&lane.dir.join(&profile), &to, &hashes.difference(&present).cloned().collect());
    }
}

fn entries(dir: &Path) -> impl Iterator<Item = (String, PathBuf)> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| (e.file_name().to_string_lossy().to_string(), e.path()))
}

fn hashes_in(dir: &Path) -> HashSet<String> {
    entries(dir).filter_map(|(n, _)| name_and_hash(&n).map(|(_, h)| h.to_string())).collect()
}

/// A data mais nova dos arquivos de uma impressão digital.
fn stamp(dir: &Path) -> Option<SystemTime> {
    entries(dir).filter_map(|(_, p)| std::fs::metadata(p).and_then(|m| m.modified()).ok()).max()
}

/// Liga as unidades `hashes` do perfil `from` no perfil `to`; devolve quantas. A que o destino já
/// tem, igual ou mais nova, fica como está.
///
/// Outro cargo pode estar gravando em `from`: a impressão digital é lida antes dos arquivos e
/// conferida depois, e a unidade que mudou no meio não entra. O que faltar o cargo compila.
fn link_units(from: &Path, to: &Path, hashes: &HashSet<String>) -> usize {
    let wanted = |name: &str| name_and_hash(name).map(|(_, h)| h.to_string()).filter(|h| hashes.contains(h));
    let mut old = HashSet::new();
    let mut take = Vec::new();
    for (name, path) in entries(&from.join(".fingerprint")) {
        let Some(hash) = wanted(&name) else { continue };
        let Some(stamp_from) = stamp(&path) else { continue };
        let there = to.join(".fingerprint").join(&name);
        if there.is_dir() {
            if stamp(&there).is_some_and(|t| t >= stamp_from) {
                continue;
            }
            old.insert(hash.clone());
        }
        take.push((hash, name, path, stamp_from));
    }
    if take.is_empty() {
        return 0;
    }
    if !old.is_empty() {
        crate::cleanup::delete_units(to, &old);
    }
    let taking: HashSet<&String> = take.iter().map(|(h, ..)| h).collect();
    let mut failed = HashSet::new();
    for folder in ["deps", "build"] {
        let _ = std::fs::create_dir_all(to.join(folder));
        for (name, path) in entries(&from.join(folder)) {
            let Some(hash) = wanted(&name).filter(|h| taking.contains(h)) else { continue };
            // Em `deps`, só o `.d` é regravado no lugar.
            let copy_below = if folder == "build" { COPY_BELOW } else { 0 };
            if place(&path, &to.join(folder).join(&name), copy_below).is_err() {
                failed.insert(hash);
            }
        }
    }
    let mut linked = 0;
    for (hash, name, path, stamp_from) in &take {
        // A impressão digital por último: sem ela, o cargo compila a unidade.
        if failed.contains(hash) || stamp(path) != Some(*stamp_from) {
            continue;
        }
        if place(path, &to.join(".fingerprint").join(name), u64::MAX).is_ok() {
            linked += 1;
        }
    }
    linked
}

/// Põe `from` (arquivo ou pasta) em `to`: hard link, ou cópia com a mesma data para o `.d` e o
/// arquivo menor que `copy_below`. As datas são o que o cargo compara.
fn place(from: &Path, to: &Path, copy_below: u64) -> std::io::Result<()> {
    let meta = std::fs::metadata(from)?;
    if meta.is_dir() {
        std::fs::create_dir_all(to)?;
        for (name, path) in entries(from) {
            place(&path, &to.join(name), copy_below)?;
        }
        return Ok(());
    }
    if to.exists() {
        std::fs::remove_file(to)?;
    }
    if from.extension().is_some_and(|e| e == "d") || meta.len() < copy_below {
        std::fs::copy(from, to)?;
        std::fs::File::options().write(true).open(to)?.set_modified(meta.modified()?)
    } else {
        std::fs::hard_link(from, to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profiles_follow_the_arguments() {
        assert_eq!(profiles_of(&["build", "--bin", "app"]).unwrap(), ["debug"]);
        assert_eq!(profiles_of(&["build", "--release", "--target", "wasm32-unknown-unknown"]).unwrap(), ["release", "wasm32-unknown-unknown/release"]);
        assert_eq!(profiles_of(&["build", "--profile", "dist"]), None);
    }

    /// Os links dividem o arquivo, as cópias não; a unidade mais nova do destino fica, a mais
    /// velha é trocada, e a de fora da lista não vai.
    #[test]
    fn linked_units_share_the_file_and_the_rest_is_copied() {
        let base = std::env::temp_dir().join(format!("aylis_lanes_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (from, to) = (base.join("target/debug"), base.join("target-lane1/debug"));
        let (a, b) = ("00000000000000a1", "00000000000000b1");
        let make = |profile: &Path, hash: &str, text: &str, at: SystemTime| {
            for (file, text) in [
                (format!(".fingerprint/k-{hash}/lib-k"), "fp"),
                (format!("deps/libk-{hash}.rlib"), text),
                (format!("deps/k-{hash}.d"), "d"),
                (format!("build/k-{hash}/out/small.rs"), "small"),
            ] {
                let p = profile.join(file);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(&p, text).unwrap();
                File::options().write(true).open(&p).unwrap().set_modified(at).unwrap();
            }
        };
        let now = SystemTime::now();
        let ago = |s: u64| now - Duration::from_secs(s);
        make(&from, a, "one", ago(100));
        make(&from, b, "other", ago(100));
        let only_a = HashSet::from([a.to_string()]);
        assert_eq!(link_units(&from, &to, &only_a), 1);
        assert!(!to.join(format!("deps/libk-{b}.rlib")).exists());
        let time = |p: PathBuf| std::fs::metadata(p).unwrap().modified().unwrap();
        for f in [format!("deps/k-{a}.d"), format!(".fingerprint/k-{a}/lib-k"), format!("build/k-{a}/out/small.rs")] {
            assert_eq!(time(to.join(&f)), time(from.join(&f)), "{f}: a data é a mesma");
            std::fs::write(to.join(&f), "changed").unwrap();
            assert_ne!(std::fs::read_to_string(from.join(&f)).unwrap(), "changed", "{f}: é cópia");
        }
        let lib = format!("deps/libk-{a}.rlib");
        assert_eq!(crate::cleanup::links(&to.join(&lib)), 2, "a biblioteca é a mesma, sem ocupar mais disco");
        // A do destino é mais nova (acabou de ser gravada): fica.
        assert_eq!(link_units(&from, &to, &only_a), 0);
        // A da origem foi recompilada: troca, com um arquivo novo.
        std::fs::remove_file(from.join(&lib)).unwrap();
        make(&from, a, "two", now + Duration::from_secs(100));
        assert_eq!(std::fs::read_to_string(to.join(&lib)).unwrap(), "one");
        assert_eq!(link_units(&from, &to, &only_a), 1);
        assert_eq!(std::fs::read_to_string(to.join(&lib)).unwrap(), "two");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A pasta reservada não entra na limpeza, e outra compilação escolhe a seguinte.
    #[test]
    fn a_claimed_lane_is_left_alone() {
        let base = std::env::temp_dir().join(format!("aylis_lanes_claim_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let shared = base.join("target");
        std::fs::create_dir_all(shared.join("debug/.fingerprint")).unwrap();
        let app = base.join("app");
        let first = open(&shared, &["debug".into()], &app).unwrap();
        let second = open(&shared, &["debug".into()], &app).unwrap();
        assert!(first.dir.ends_with("target-lane1") && second.dir.ends_with("target-lane2"));
        assert!(claimed(&first.dir));
        let dir = first.dir.clone();
        drop(first);
        assert!(!claimed(&dir) && claimed(&second.dir));
        assert_eq!(existing(&shared).len(), 2);
        drop(second);
        let _ = std::fs::remove_dir_all(&base);
    }
}
