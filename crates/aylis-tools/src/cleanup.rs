//! Limpeza da pasta `target`: o cargo nunca apaga o que compilou, e cada versão de
//! dependência, feature, alvo e projeto deixa a sua cópia (dezenas de GB com o tempo; só
//! trocar o `-p` de um `cargo test` muda as features unificadas e compila tudo de novo com
//! outro hash). Editar um fonte não deixa cópia: o hash não depende do conteúdo, e o arquivo
//! novo é gravado por cima.
//!
//! Cada unidade de compilação do cargo tem um hash de 16 dígitos repetido em
//! `.fingerprint/<pacote>-<hash>`, `deps/<crate>-<hash>.*`, `examples/<nome>-<hash>.*` e
//! `build/<pacote>-<hash>` (o nome muda: `aylis-ide` num, `aylis_ide` no outro; o hash é o
//! mesmo). Uma unidade sai de todos esses lugares de uma vez.
//!
//! As que um projeto compilou pelo aylis estão no índice ([`crate::build_index`]) e saem quando
//! nenhum projeto vivo precisa mais delas:
//! - as do próprio projeto (o código, os testes, os exemplos), `project_days` depois da última
//!   compilação que as usou (o `output.cleanup_days` do `.aylisproj` muda o prazo do projeto);
//! - as compartilhadas (o aylis, as dependências), `shared_days` depois do último projeto;
//! - nos dois casos, logo que o projeto passa a usar outra do mesmo alvo (uma versão nova do
//!   Rust ou da dependência), guardada uma alternativa recente; e as de um projeto apagado.
//!   Cada projeto guarda as suas: dois projetos com features diferentes do aylis não apagam a
//!   cópia um do outro.
//!
//! As que o índice não conhece (o cargo no terminal, no editor) seguem a regra de antes: saem
//! sem uso há `untracked_days`, ou substituídas, quando o mesmo alvo (pacote + lib/bin/teste)
//! tem uma compilação mais nova e esta não foi usada junto com ela nem é a alternativa usada
//! nas últimas 24 horas.
//!
//! O `incremental/` (nomes `<crate>-<base36>`, sem o hash) segue a regra de dias e de
//! substituição por crate. Se uma unidade apagada ainda for usada, o cargo vê que falta e
//! compila de novo.
//!
//! Com o disco abaixo de `min_free_gb` livres (`cleanup_min_free_gb` nas Opções; 0 desliga), a
//! limpeza automática não espera a hora: depois das regras acima, se ainda faltar espaço, saem
//! as unidades e o incremental usados há mais tempo, até o disco voltar ao mínimo (o usado na
//! última hora fica: é o que se está compilando).
//!
//! As pastas irmãs da compartilhada (`target-rel`, `target-pr1` ao lado de `target`), que o
//! cargo cria com um `CARGO_TARGET_DIR` próprio, saem inteiras: sem uso há `untracked_days`,
//! e, faltando espaço, antes de qualquer unidade da compartilhada, da usada há mais tempo
//! para a mais nova (a usada na última hora e a com um cargo compilando ficam). Faltando
//! espaço, a limpeza roda mesmo com outro cargo na máquina; e a IDE confere o disco de tempos
//! em tempos, não só ao abrir (o cargo chamado direto não passa pelo Aylis).
//!
//! A compilação com cobertura do Rust ([`crate::line_coverage`]) fica em `<target>/aylis-coverage`,
//! com o seu próprio índice (o `process::cargo` anota na pasta que recebe): sai o que nenhum
//! projeto vivo usou nos últimos [`COVERAGE_DAYS`] dias (decidido em 08/12), e, faltando espaço,
//! ela perde as unidades antes da compartilhada (é uma cópia, refeita no próximo "Executar com
//! cobertura"). As regras de fora do índice da compartilhada não entram nela.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::build_index::{self, Index};

/// Quanto foi apagado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cleanup {
    pub units: usize,
    pub bytes: u64,
    /// Foi por falta de espaço: o disco estava abaixo do mínimo das Opções.
    pub low_space: bool,
}

impl std::ops::AddAssign for Cleanup {
    fn add_assign(&mut self, r: Cleanup) {
        self.units += r.units;
        self.bytes += r.bytes;
        self.low_space |= r.low_space;
    }
}

/// Dias sem uso até a limpeza apagar uma unidade fora do índice que não foi substituída.
pub const DEFAULT_DAYS: u64 = 7;
/// Dias que o que é só de um projeto fica depois da última compilação dele.
pub const DEFAULT_PROJECT_DAYS: u64 = 14;
/// Dias que o compartilhado (o Aylis, as dependências) fica depois do último projeto que usou.
pub const DEFAULT_SHARED_DAYS: u64 = 30;
/// O espaço livre mínimo no disco da pasta de compilação, em GB: abaixo dele, a limpeza
/// apaga o usado há mais tempo até voltar a ele.
pub const DEFAULT_MIN_FREE_GB: u64 = 10;
/// O que foi usado há menos que isto não sai por falta de espaço (a compilação em curso).
const IN_USE: Duration = Duration::from_secs(3600);
const GB: u64 = 1024 * 1024 * 1024;
/// Uma unidade do índice que nenhum projeto quer mais ainda fica este tempo depois do último
/// uso no disco (o cargo de fora do aylis pode estar usando).
const ORPHAN: Duration = ALTERNATE;
/// Unidades do mesmo alvo usadas até este tempo antes da mais nova são da mesma compilação
/// (um crate com features diferentes para o build script e para o programa).
const SAME_BUILD: Duration = Duration::from_secs(15 * 60);
/// Uma alternativa (outro `-p`, outras features) fica por este tempo: alternar entre dois
/// comandos não recompila tudo a cada vez.
const ALTERNATE: Duration = Duration::from_secs(24 * 3600);
/// Quantas pastas do `incremental/` ficam por crate (lib, bin e teste da lib dividem o nome).
const INCREMENTAL_PER_CRATE: usize = 4;
/// A pasta da compilação com cobertura, dentro da compartilhada (`line_coverage`).
pub const COVERAGE_DIR: &str = "aylis-coverage";
/// Dias sem uso até a compilação com cobertura de um projeto sair.
pub const COVERAGE_DAYS: u64 = 7;

/// A pasta da compilação com cobertura da pasta de compilação `target`.
pub fn coverage_dir(target: &Path) -> PathBuf {
    target.join(COVERAGE_DIR)
}

/// O tamanho da pasta da cobertura (`None`: ela não existe), para o `aylis-tool clean`.
pub fn coverage_size(target: &Path) -> Option<u64> {
    let dir = coverage_dir(target);
    dir.is_dir().then(|| size(&dir))
}

/// A limpeza da pasta da cobertura pelo índice dela: sai o que nenhum projeto vivo usou nos
/// últimos [`COVERAGE_DAYS`] dias (o `output.cleanup_days` do `.aylisproj`, como no resto, vale
/// também aqui), o substituído e o de projeto apagado.
fn clean_coverage(target: &Path, policy: &Policy, now: SystemTime) -> Cleanup {
    let dir = coverage_dir(target);
    if !dir.is_dir() {
        return Cleanup::default();
    }
    let policy = Policy { untracked_days: COVERAGE_DAYS, project_days: COVERAGE_DAYS, shared_days: COVERAGE_DAYS, min_free_gb: policy.min_free_gb };
    clean_with(&dir, &policy, now)
}

/// A limpeza automática: no máximo uma vez por hora (o `aylis-tool` chama antes de compilar,
/// a IDE ao abrir). Guarda a hora da última em `target/.aylis-cleanup`.
pub fn automatic(target: &Path) -> Option<Cleanup> {
    automatic_unless(target, rust_running())
}

/// O [`automatic`] com a resposta de "tem cargo, rustc ou rustdoc rodando" (os testes passam).
/// Ocupado, não limpa nem marca a hora: tenta de novo na próxima vez.
fn automatic_unless(target: &Path, busy: bool) -> Option<Cleanup> {
    automatic_with(target, busy, &Policy::from_settings(), free_space(target), SystemTime::now())
}

/// O [`automatic`] com os prazos, o espaço livre do disco e "agora" dados (os testes).
///
/// Faltando espaço, roda mesmo com outro cargo trabalhando na máquina (com várias sessões
/// compilando, quase sempre há um, e o disco chegou a zero com a limpeza esperando, 07/12):
/// aí o "ocupado" é por pasta e por unidade (a trava do perfil e o usado na última hora), e
/// as regras de substituição, que podem tirar o recente, ficam para quando a máquina parar.
fn automatic_with(target: &Path, busy: bool, policy: &Policy, free: Option<u64>, now: SystemTime) -> Option<Cleanup> {
    if !target.is_dir() {
        return None;
    }
    // Faltando espaço, não espera a hora.
    let short = shortage(policy, free);
    if busy && short == 0 {
        return None;
    }
    let marker = target.join(".aylis-cleanup");
    let recent = std::fs::metadata(&marker)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|e| e < Duration::from_secs(3600));
    if recent && short == 0 {
        return None;
    }
    let mut r = Cleanup::default();
    if !busy {
        let _ = std::fs::write(&marker, b"");
        r += clean_with(target, policy, now);
        r += clean_coverage(target, policy, now);
        r += clean_sibling_units(target, policy, now);
        r += clean_siblings(target, days_before(now, policy.untracked_days), u64::MAX, now);
    }
    // As pastas irmãs (`target-*`) antes da compartilhada: são cópias que nenhum projeto indexa.
    if short > r.bytes {
        r += clean_siblings(target, now, short - r.bytes, now);
    }
    if short > r.bytes {
        r += free_up(target, short - r.bytes, now);
    }
    r.low_space = short > 0;
    Some(r)
}

/// As pastas de compilação irmãs da compartilhada (`F:\aylis\target-rel` ao lado de
/// `F:\aylis\target`): o cargo chamado com um `CARGO_TARGET_DIR` próprio (o release longe do
/// debug, um worktree na mesma versão, os checks de outra plataforma) as cria e ninguém apaga.
/// Só conta a que tem um perfil do cargo (`.fingerprint`); com o último uso de cada uma.
fn siblings(target: &Path) -> Vec<(PathBuf, SystemTime)> {
    let (Some(parent), Some(name)) = (target.parent(), target.file_name()) else { return Vec::new() };
    let prefix = format!("{}-", name.to_string_lossy());
    let mut out = Vec::new();
    for e in std::fs::read_dir(parent).into_iter().flatten().flatten() {
        let path = e.path();
        if !e.file_name().to_string_lossy().starts_with(&prefix) || !path.is_dir() {
            continue;
        }
        let found = profiles(&path);
        // O último uso: o que o cargo grava no perfil e nas pastas dele. A data das pastas não
        // serve: apagar algo dentro delas (uma limpeza) também a muda.
        // No perfil, só os arquivos (as subpastas são as que a limpeza esvazia).
        let used = found
            .iter()
            .flat_map(|p| [(p.clone(), true), (p.join(".fingerprint"), false), (p.join("deps"), false), (p.join("incremental"), false)])
            .flat_map(|(p, files_only)| std::fs::read_dir(p).into_iter().flatten().flatten().map(move |e| (e, files_only)))
            .filter_map(|(e, files_only)| e.metadata().ok().filter(|m| !(files_only && m.is_dir())).and_then(|m| m.modified().ok()))
            .max();
        if let Some(used) = used {
            out.push((path, used));
        }
    }
    out
}

/// As regras por unidade (a substituição, os dias, o incremental) também nas pastas irmãs: a
/// `target-rel` tinha 7.582 unidades para 1.063 alvos (75 cópias do `aylis-core`, uma por
/// versão, features ou `-p`; 169 GB, 07/12). A usada na última hora fica de fora: o cargo de
/// outra sessão pode estar nos testes, já sem a trava, lendo as bibliotecas.
fn clean_sibling_units(target: &Path, policy: &Policy, now: SystemTime) -> Cleanup {
    let mut r = Cleanup::default();
    for (dir, used) in siblings(target) {
        if now.duration_since(used).is_ok_and(|d| d > IN_USE) {
            r += clean_with(&dir, policy, now);
        }
    }
    r
}

/// Apaga inteiras as pastas irmãs sem uso desde `limit`, da usada há mais tempo para a mais
/// nova, até soltar `needed` bytes. A usada na última hora fica, e a que tem um cargo
/// compilando (a trava de um perfil) também.
fn clean_siblings(target: &Path, limit: SystemTime, needed: u64, now: SystemTime) -> Cleanup {
    let mut found = siblings(target);
    found.retain(|(_, used)| *used < limit && now.duration_since(*used).is_ok_and(|d| d > IN_USE));
    found.sort_by_key(|(_, used)| *used);
    let mut r = Cleanup::default();
    for (dir, _) in found {
        if r.bytes >= needed {
            break;
        }
        // Todas as travas soltas; as nossas são largadas antes de apagar (o Windows não apaga
        // um arquivo aberto).
        let profiles = profiles(&dir);
        let locks: Vec<_> = profiles.iter().map(|p| cargo_lock(p)).collect();
        if locks.iter().any(Option::is_none) {
            continue;
        }
        drop(locks);
        let units = profiles.iter().map(|p| std::fs::read_dir(p.join(".fingerprint")).map_or(0, |d| d.count())).sum::<usize>();
        // O que saiu mesmo se o meio falhar (um arquivo aberto por outro programa).
        let before = size(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        let bytes = before.saturating_sub(size(&dir));
        if bytes > 0 {
            r += Cleanup { units, bytes, low_space: false };
        }
    }
    r
}

/// Quantos bytes faltam para o disco ficar com o mínimo livre (0: está bem, ou desligado).
fn shortage(policy: &Policy, free: Option<u64>) -> u64 {
    match free {
        Some(free) if policy.min_free_gb > 0 => (policy.min_free_gb.saturating_mul(GB)).saturating_sub(free),
        _ => 0,
    }
}

/// O espaço livre no disco de `path` (o disco montado mais fundo que o contém).
pub fn free_space(path: &Path) -> Option<u64> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        // Comparando o texto (o `canonicalize` do Windows põe `\\?\` na frente).
        let norm = |p: &Path| {
            let s = p.to_string_lossy().replace('\\', "/");
            let s = s.strip_prefix("//?/").unwrap_or(&s).to_string();
            if cfg!(windows) { s.to_lowercase() } else { s }
        };
        let full = norm(&path.canonicalize().unwrap_or_else(|_| path.to_path_buf()));
        let disks = sysinfo::Disks::new_with_refreshed_list();
        disks
            .list()
            .iter()
            .filter_map(|d| {
                let mount = norm(d.mount_point());
                let mount = if mount.ends_with('/') { mount } else { format!("{mount}/") };
                (full.starts_with(&mount) || format!("{full}/") == mount).then_some((mount.len(), d.available_space()))
            })
            .max_by_key(|(len, _)| *len)
            .map(|(_, free)| free)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        None
    }
}

/// Apaga o usado há mais tempo (unidades de todos os perfis e pastas do incremental) até soltar
/// `needed` bytes; o usado na última hora fica.
fn free_up(target: &Path, needed: u64, now: SystemTime) -> Cleanup {
    enum Item {
        Unit(String),
        Incremental(PathBuf),
    }
    let mut r = Cleanup::default();
    // A cobertura primeiro: é uma cópia, refeita no próximo "Executar com cobertura".
    for profile in profiles(&coverage_dir(target)).into_iter().chain(profiles(target)) {
        let Some(_lock) = cargo_lock(&profile) else { continue };
        let mut items: Vec<(SystemTime, Item)> = Vec::new();
        for e in std::fs::read_dir(profile.join(".fingerprint")).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let (Some((_, hash)), Some(used)) = (name_and_hash(&name), newest(&e.path())) else { continue };
            items.push((used, Item::Unit(hash.to_string())));
        }
        for e in std::fs::read_dir(profile.join("incremental")).into_iter().flatten().flatten() {
            if let Some(used) = newest(&e.path()) {
                items.push((used, Item::Incremental(e.path())));
            }
        }
        items.retain(|(used, _)| now.duration_since(*used).is_ok_and(|d| d > IN_USE));
        items.sort_by_key(|(used, _)| *used);
        // Os perfis em ordem; cada um, do mais antigo para o mais novo.
        for (_, item) in items {
            if r.bytes >= needed {
                return r;
            }
            match item {
                Item::Unit(hash) => r += delete_units(&profile, &HashSet::from([hash])),
                Item::Incremental(path) => r.bytes += delete(&path),
            }
        }
    }
    r
}

/// Um cargo, rustc ou rustdoc rodando nesta máquina. A trava do perfil (`.cargo-lock`) só
/// protege enquanto o cargo compila: depois, nos binários de teste e nos doctests, ela já foi
/// solta e os `.rlib` ainda são lidos. Com a pasta de compilação única, uma compilação pelo
/// Aylis no meio de um `cargo test` apagava como "substituídas" as bibliotecas que os doctests
/// iam usar (a suíte do workspace perdia os crates, 12/11).
fn rust_running() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
        let mut system = System::new();
        system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
        let busy = |name: &str| {
            let name = name.to_ascii_lowercase();
            let name = name.strip_suffix(".exe").unwrap_or(&name);
            matches!(name, "cargo" | "rustc" | "rustdoc")
        };
        system.processes().values().any(|p| busy(&p.name().to_string_lossy()))
    }
    #[cfg(target_arch = "wasm32")]
    false
}

/// Os prazos da limpeza.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    /// O que não está no índice.
    pub untracked_days: u64,
    /// O que é só de um projeto (sem o `output.cleanup_days` dele).
    pub project_days: u64,
    /// O compartilhado entre projetos.
    pub shared_days: u64,
    /// O espaço livre mínimo no disco, em GB (0: sem limpeza por espaço).
    pub min_free_gb: u64,
}

impl Default for Policy {
    fn default() -> Self {
        Policy { untracked_days: DEFAULT_DAYS, project_days: DEFAULT_PROJECT_DAYS, shared_days: DEFAULT_SHARED_DAYS, min_free_gb: DEFAULT_MIN_FREE_GB }
    }
}

impl Policy {
    /// Os prazos das Opções da IDE (`cleanup_project_days`, `cleanup_shared_days`) e o mínimo
    /// livre (`cleanup_min_free_gb`).
    pub fn from_settings() -> Policy {
        let d = Policy::default();
        Policy {
            untracked_days: d.untracked_days,
            project_days: crate::settings::number("cleanup_project_days").unwrap_or(d.project_days),
            shared_days: crate::settings::number("cleanup_shared_days").unwrap_or(d.shared_days),
            min_free_gb: crate::settings::number("cleanup_min_free_gb").unwrap_or(d.min_free_gb),
        }
    }
}

/// Apaga o que não serve mais, em todos os perfis e alvos de `target`; `days` é o prazo do
/// que está fora do índice (os outros vêm das Opções).
/// Com o disco abaixo do mínimo, também solta o que falta, como a automática (as pastas
/// irmãs primeiro).
pub fn clean(target: &Path, days: u64) -> Cleanup {
    let now = SystemTime::now();
    let policy = Policy { untracked_days: days, ..Policy::from_settings() };
    let mut r = clean_with(target, &policy, now);
    r += clean_coverage(target, &policy, now);
    r += clean_sibling_units(target, &policy, now);
    r += clean_siblings(target, days_before(now, days), u64::MAX, now);
    let short = shortage(&policy, free_space(target));
    if short > 0 {
        r += clean_siblings(target, now, short, now);
        // O disco medido de novo: o que as irmãs soltaram já conta.
        let rest = shortage(&policy, free_space(target));
        if rest > 0 {
            r += free_up(target, rest, now);
        }
        r.low_space = true;
    }
    r
}

/// O que o índice decide: as unidades que ficam e todas as que ele conhece.
#[derive(Default)]
struct Verdict {
    keep: HashSet<String>,
    known: HashSet<String>,
}

fn secs(t: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(t)
}

fn days_before(now: SystemTime, days: u64) -> SystemTime {
    now.checked_sub(Duration::from_secs(days.saturating_mul(24 * 3600))).unwrap_or(UNIX_EPOCH)
}

fn verdict(index: &Index, policy: &Policy, now: SystemTime) -> Verdict {
    let mut v = Verdict::default();
    for (dir, project) in &index.projects {
        v.known.extend(project.units.keys().cloned());
        if !build_index::alive(dir) {
            continue;
        }
        let own_days = build_index::project_days(dir).unwrap_or(policy.project_days);
        // Por alvo, dentro do projeto: a mais nova substitui as outras.
        let mut groups: HashMap<(bool, &str), Vec<(&String, SystemTime)>> = HashMap::new();
        for (hash, u) in &project.units {
            groups.entry((u.own, u.target.as_str())).or_default().push((hash, secs(u.used)));
        }
        for ((own, _), group) in groups {
            let limit = days_before(now, if own { own_days } else { policy.shared_days });
            let all: Vec<&String> = group.iter().map(|(h, _)| *h).collect();
            let out: HashSet<&String> = superseded(group, limit, now, usize::MAX).into_iter().collect();
            v.keep.extend(all.into_iter().filter(|h| !out.contains(h)).cloned());
        }
    }
    v
}

/// A limpeza com prazos e "agora" dados (os testes adiantam o relógio).
pub fn clean_with(target: &Path, policy: &Policy, now: SystemTime) -> Cleanup {
    // A trava do índice: uma compilação que terminar agora espera para anotar.
    let lock = build_index::lock(target);
    let mut index = Index::load(target);
    let v = verdict(&index, policy, now);
    let limit = days_before(now, policy.untracked_days);
    let mut total = Cleanup::default();
    let mut present = HashSet::new();
    let mut deleted = HashSet::new();
    for profile in profiles(target) {
        let r = clean_profile(&profile, limit, now, &v);
        total += r.cleanup;
        present.extend(r.present);
        deleted.extend(r.deleted);
    }
    // O índice só com o que ainda existe, de projetos que ainda existem.
    if lock.is_some() && !index.projects.is_empty() {
        let before = index.clone();
        index.projects.retain(|dir, _| build_index::alive(dir));
        for p in index.projects.values_mut() {
            p.units.retain(|h, _| present.contains(h) && !deleted.contains(h));
        }
        index.projects.retain(|_, p| !p.units.is_empty());
        if index != before {
            let _ = index.save(target);
        }
    }
    total
}

/// Apaga o que é só do projeto em `dir` (o que outro projeto vivo usa fica) e tira o projeto
/// do índice: o "Limpar a compilação deste projeto". Vale também para a compilação com
/// cobertura dele.
pub fn clean_project(target: &Path, dir: &Path) -> Cleanup {
    let mut total = clean_project_in(target, dir);
    let coverage = coverage_dir(target);
    if coverage.is_dir() {
        total += clean_project_in(&coverage, dir);
    }
    total
}

fn clean_project_in(target: &Path, dir: &Path) -> Cleanup {
    let Some(_lock) = build_index::lock(target) else { return Cleanup::default() };
    let mut index = Index::load(target);
    let Some(entry) = index.projects.remove(&build_index::project_key(dir)) else { return Cleanup::default() };
    let others = verdict(&index, &Policy::from_settings(), SystemTime::now());
    let stale: HashSet<String> = entry.units.into_iter().filter(|(h, u)| u.own && !others.keep.contains(h)).map(|(h, _)| h).collect();
    let mut total = Cleanup::default();
    for profile in profiles(target) {
        let Some(_cargo) = cargo_lock(&profile) else { continue };
        total += delete_units(&profile, &stale);
    }
    let _ = index.save(target);
    total
}

/// O tamanho da pasta de compilação (para a tela de opções).
pub fn size_of(target: &Path) -> u64 {
    size(target)
}

/// As pastas de perfil (`target/debug`, `target/x86_64-linux-android/release`...): as que
/// têm `.fingerprint`. Sem as da cobertura (`aylis-coverage/debug`), que têm índice e regra
/// próprios ([`clean_coverage`]).
fn profiles(target: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(target) else { return out };
    for e in entries.flatten() {
        let p = e.path();
        if !p.is_dir() || e.file_name() == COVERAGE_DIR {
            continue;
        }
        if p.join(".fingerprint").is_dir() {
            out.push(p);
        } else if let Ok(sub) = std::fs::read_dir(&p) {
            out.extend(sub.flatten().map(|s| s.path()).filter(|s| s.join(".fingerprint").is_dir()));
        }
    }
    out
}

/// O nome e o hash de `aylis_core-0123456789abcdef.rlib` ou `aylis-core-0123456789abcdef`.
pub(crate) fn name_and_hash(file: &str) -> Option<(&str, &str)> {
    let base = file.split('.').next()?;
    let (name, hash) = base.rsplit_once('-')?;
    (hash.len() == 16 && hash.chars().all(|c| c.is_ascii_hexdigit()) && !name.is_empty()).then_some((name, hash))
}

/// O alvo de uma unidade: o pacote e o tipo (`lib-aylis_core`, `test-integration-test-fps`,
/// `run-build-script-build-script-build`...), do arquivo que o cargo grava na pasta dela.
fn target_key(folder: &Path, package: &str) -> String {
    let kind = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| !n.ends_with(".json") && !n.starts_with("dep-") && n != "invoked.timestamp" && n != "output")
        .min()
        .unwrap_or_default();
    format!("{package}/{kind}")
}

/// A modificação mais nova dentro de uma pasta (um nível) ou do arquivo.
fn newest(p: &Path) -> Option<SystemTime> {
    let mut t = std::fs::metadata(p).and_then(|m| m.modified()).ok()?;
    if let Ok(entries) = std::fs::read_dir(p) {
        for e in entries.flatten() {
            if let Ok(m) = e.metadata().and_then(|m| m.modified()) {
                t = t.max(m);
            }
        }
    }
    Some(t)
}

fn size(p: &Path) -> u64 {
    match std::fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => std::fs::read_dir(p).map(|r| r.flatten().map(|e| size(&e.path())).sum()).unwrap_or(0),
        Ok(m) => m.len(),
        Err(_) => 0,
    }
}

fn delete(p: &Path) -> u64 {
    let bytes = size(p);
    let ok = if p.is_dir() { std::fs::remove_dir_all(p).is_ok() } else { std::fs::remove_file(p).is_ok() };
    if ok { bytes } else { 0 }
}

/// Dos itens de um grupo (`(chave, último uso)`), os que saem: os sem uso desde `limit` e
/// os substituídos (fica a mais nova, as da mesma compilação que ela e uma alternativa
/// recente; no máximo `max`).
fn superseded<K: Clone>(mut group: Vec<(K, SystemTime)>, limit: SystemTime, now: SystemTime, max: usize) -> Vec<K> {
    group.sort_by(|a, b| b.1.cmp(&a.1));
    let Some(&(_, latest)) = group.first() else { return Vec::new() };
    let mut took_alternate = false;
    let mut kept = 0;
    let mut out = Vec::new();
    for (k, used) in group {
        let together = latest.duration_since(used).is_ok_and(|d| d <= SAME_BUILD);
        let recent = now.duration_since(used).map_or(true, |d| d <= ALTERNATE);
        let keep = used >= limit
            && kept < max
            && (together || (recent && !took_alternate && {
                took_alternate = true;
                true
            }));
        if keep {
            kept += 1;
        } else {
            out.push(k);
        }
    }
    out
}

/// A trava do cargo no perfil, se nenhum cargo estiver compilando nele. Um cargo compilando
/// segura a trava: apagar no meio deixaria uma unidade apontando para uma dependência que
/// sumiu (E0460). Com a trava na mão, o cargo que começar agora espera a limpeza acabar.
fn cargo_lock(profile: &Path) -> Option<std::fs::File> {
    let lock = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(profile.join(".cargo-lock")).ok()?;
    lock.try_lock().ok()?;
    Some(lock)
}

/// Apaga as unidades `stale` do perfil, de todas as pastas.
fn delete_units(profile: &Path, stale: &HashSet<String>) -> Cleanup {
    let mut r = Cleanup::default();
    if stale.is_empty() {
        return r;
    }
    // A impressão digital por último: se algo falhar no meio, o cargo ainda vê a unidade
    // incompleta e compila de novo.
    for folder in ["deps", "examples", "build", ".fingerprint"] {
        for e in std::fs::read_dir(profile.join(folder)).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name_and_hash(&name).is_some_and(|(_, h)| stale.contains(h)) {
                r.bytes += delete(&e.path());
                if folder == ".fingerprint" {
                    r.units += 1;
                }
            }
        }
    }
    r
}

/// O resultado de um perfil: o que saiu e os hashes que havia nele.
struct ProfileCleanup {
    cleanup: Cleanup,
    present: HashSet<String>,
    deleted: HashSet<String>,
}

fn clean_profile(profile: &Path, limit: SystemTime, now: SystemTime, v: &Verdict) -> ProfileCleanup {
    // As unidades por alvo: as do índice já estão decididas; as outras, pela regra de dias e
    // de substituição.
    let mut targets: HashMap<String, Vec<(String, SystemTime)>> = HashMap::new();
    let mut present = HashSet::new();
    let mut stale = HashSet::new();
    for e in std::fs::read_dir(profile.join(".fingerprint")).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some((package, hash)) = name_and_hash(&name) else { continue };
        present.insert(hash.to_string());
        let Some(used) = newest(&e.path()) else { continue };
        if v.keep.contains(hash) {
            continue;
        }
        if v.known.contains(hash) {
            if now.duration_since(used).is_ok_and(|d| d > ORPHAN) {
                stale.insert(hash.to_string());
            }
            continue;
        }
        targets.entry(target_key(&e.path(), package)).or_default().push((hash.to_string(), used));
    }
    let mut r = ProfileCleanup { cleanup: Cleanup::default(), present, deleted: HashSet::new() };
    let Some(_lock) = cargo_lock(profile) else { return r };
    stale.extend(targets.into_values().flat_map(|g| superseded(g, limit, now, usize::MAX)));
    r.cleanup = delete_units(profile, &stale);
    r.deleted = stale;
    // O incremental: por crate, as pastas mais novas.
    let mut crates: HashMap<String, Vec<(PathBuf, SystemTime)>> = HashMap::new();
    for e in std::fs::read_dir(profile.join("incremental")).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some((krate, _)) = name.rsplit_once('-') else { continue };
        let Some(used) = newest(&e.path()) else { continue };
        crates.entry(krate.to_string()).or_default().push((e.path(), used));
    }
    for group in crates.into_values() {
        for folder in superseded(group, limit, now, INCREMENTAL_PER_CRATE) {
            r.cleanup.bytes += delete(&folder);
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build_index::{ProjectEntry, UnitUse};

    /// A regra sem índice.
    fn plain(profile: &Path, limit: SystemTime, now: SystemTime) -> Cleanup {
        clean_profile(profile, limit, now, &Verdict::default()).cleanup
    }

    fn at(t: SystemTime) -> u64 {
        t.duration_since(UNIX_EPOCH).unwrap().as_secs()
    }

    #[test]
    fn the_index_separates_garbage_from_project_and_shared_units() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_index_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let profile = target.join("debug");
        let (a, b) = (target.join("projetos").join("a"), target.join("projetos").join("b"));
        for dir in [&a, &b] {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join("Cargo.toml"), b"[package]").unwrap();
        }
        let (shared, own, old_own, dead_own, untracked) = ("00000000000000c1", "00000000000000a1", "00000000000000a0", "00000000000000b1", "00000000000000d1");
        unit(&profile, "aylis-core", shared, "lib-aylis_core", "aylis_core");
        unit(&profile, "app", own, "bin-app", "app");
        unit(&profile, "app", old_own, "bin-app", "app");
        unit(&profile, "outro", dead_own, "bin-outro", "outro");
        unit(&profile, "solto", untracked, "lib-solto", "solto");
        // Daqui a 2 dias (os arquivos no disco parecem sem uso há 2 dias).
        let later = SystemTime::now() + Duration::from_secs(2 * 24 * 3600);
        let hour = Duration::from_secs(3600);
        let use_ = |used: SystemTime, own: bool, target: &str| UnitUse { used: at(used), own, target: target.into() };
        let mut index = Index::default();
        let mut pa = ProjectEntry { built: at(later - hour), ..Default::default() };
        pa.units.insert(shared.into(), use_(later - hour, false, "debug/aylis-core/lib/aylis_core"));
        pa.units.insert(own.into(), use_(later - hour, true, "debug/app/bin/app"));
        // A compilação anterior do mesmo alvo (outra versão do Rust, por exemplo).
        pa.units.insert(old_own.into(), use_(later - 30 * hour, true, "debug/app/bin/app"));
        index.projects.insert(build_index::project_key(&a), pa);
        let mut pb = ProjectEntry { built: at(later - hour), ..Default::default() };
        pb.units.insert(shared.into(), use_(later - hour, false, "debug/aylis-core/lib/aylis_core"));
        pb.units.insert(dead_own.into(), use_(later - hour, true, "debug/outro/bin/outro"));
        index.projects.insert(build_index::project_key(&b), pb);
        index.save(&target).unwrap();
        // O projeto B foi apagado.
        std::fs::remove_file(b.join("Cargo.toml")).unwrap();

        let r = clean_with(&target, &Policy::default(), later);
        assert_eq!(r.units, 2, "a compilação substituída de A e o que era só de B");
        let exists = |h: &str| std::fs::read_dir(profile.join(".fingerprint")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(h));
        assert!(!exists(old_own) && !exists(dead_own));
        assert!(exists(shared) && exists(own), "o que A usa fica");
        assert!(exists(untracked), "fora do índice, 2 dias ainda não são 7");
        let index = Index::load(&target);
        assert_eq!(index.projects.len(), 1, "o projeto apagado sai do índice");
        assert!(!index.projects[&build_index::project_key(&a)].units.contains_key(old_own));

        // A com prazo de 1 dia no .aylisproj: 2 dias depois, o dele sai e o compartilhado fica.
        std::fs::write(a.join("a.aylisproj"), br#"{ "output": { "cleanup_days": 1 } }"#).unwrap();
        let r = clean_with(&target, &Policy::default(), later + 2 * 24 * hour);
        assert_eq!(r.units, 1);
        assert!(!exists(own) && exists(shared));

        // Limpar o projeto: sai o que é só dele (aqui, nada mais) e ele sai do índice.
        clean_project(&target, &a);
        assert!(Index::load(&target).projects.is_empty());
        assert!(exists(shared), "o compartilhado não é do projeto");
        let _ = std::fs::remove_dir_all(&target);
    }

    #[test]
    fn unit_names() {
        let h = "0123456789abcdef";
        assert_eq!(name_and_hash(&format!("libaylis_core-{h}.rlib")), Some(("libaylis_core", h)));
        assert_eq!(name_and_hash(&format!("aylis-core-{h}")), Some(("aylis-core", h)));
        assert_eq!(name_and_hash(&format!("editores-{h}.pdb")), Some(("editores", h)));
        assert_eq!(name_and_hash("aylis-ide.exe"), None);
        assert_eq!(name_and_hash("aylis_ide-010btv3xgs82q"), None);
    }

    fn unit(profile: &Path, package: &str, hash: &str, kind: &str, crate_: &str) {
        let fp = profile.join(".fingerprint").join(format!("{package}-{hash}"));
        std::fs::create_dir_all(&fp).unwrap();
        std::fs::write(fp.join("invoked.timestamp"), b"").unwrap();
        std::fs::write(fp.join(kind), b"").unwrap();
        std::fs::write(fp.join(format!("{kind}.json")), b"").unwrap();
        std::fs::create_dir_all(profile.join("deps")).unwrap();
        std::fs::write(profile.join("deps").join(format!("lib{crate_}-{hash}.rlib")), vec![0u8; 100]).unwrap();
        std::fs::write(profile.join("deps").join(format!("{crate_}-{hash}.pdb")), vec![0u8; 100]).unwrap();
    }

    #[test]
    fn removes_stale_units_everywhere() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let profile = target.join("debug");
        let (a, b) = ("0000000000000001", "0000000000000002");
        unit(&profile, "meu-crate", a, "lib-meu_crate", "meu_crate");
        unit(&profile, "outro", b, "lib-outro", "outro");
        std::fs::create_dir_all(profile.join("incremental").join("meu_crate-abc123")).unwrap();
        std::fs::write(profile.join("app.exe"), b"x").unwrap();
        // "Agora" daqui a 10 dias: as duas parecem velhas para 7 dias...
        let later = SystemTime::now() + Duration::from_secs(10 * 24 * 3600);
        let r = plain(&profile, later - Duration::from_secs(7 * 24 * 3600), later);
        assert_eq!(r.units, 2);
        assert!(r.bytes >= 400);
        assert!(!profile.join("deps").join(format!("libmeu_crate-{a}.rlib")).exists(), "o nome com _ do deps também sai");
        assert!(!profile.join(".fingerprint").join(format!("outro-{b}")).exists());
        assert!(!profile.join("incremental").join("meu_crate-abc123").exists());
        assert!(profile.join("app.exe").exists(), "o executável final fica");
        // ...e hoje nada é apagado.
        unit(&profile, "outro", b, "lib-outro", "outro");
        let now = SystemTime::now();
        assert_eq!(plain(&profile, now - Duration::from_secs(3600), now).units, 0);
        assert_eq!(profiles(&target), vec![profile]);
        let _ = std::fs::remove_dir_all(&target);
    }

    #[test]
    fn nothing_is_deleted_while_cargo_is_building() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_lock_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let profile = target.join("debug");
        unit(&profile, "old", "0000000000000003", "lib-old", "old");
        // O cargo compilando: a trava do perfil está com ele.
        let cargo = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(profile.join(".cargo-lock")).unwrap();
        cargo.lock().unwrap();
        let later = SystemTime::now() + Duration::from_secs(10 * 24 * 3600);
        assert_eq!(plain(&profile, later - Duration::from_secs(7 * 24 * 3600), later), Cleanup::default());
        assert!(profile.join("deps").join("libold-0000000000000003.rlib").exists());
        // Terminou: agora sai.
        drop(cargo);
        assert_eq!(plain(&profile, later - Duration::from_secs(7 * 24 * 3600), later).units, 1);
        let _ = std::fs::remove_dir_all(&target);
    }

    /// Com um cargo, rustc ou rustdoc rodando (um `cargo test` nos doctests, já sem a trava),
    /// a limpeza automática espera e nem marca a hora: na próxima vez ela roda.
    #[test]
    fn the_automatic_cleanup_waits_while_rust_tools_run() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_busy_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        std::fs::create_dir_all(target.join("debug")).unwrap();
        assert_eq!(automatic_unless(&target, true), None);
        assert!(!target.join(".aylis-cleanup").exists(), "ocupado: a hora não é marcada");
        assert!(automatic_unless(&target, false).is_some());
        assert!(target.join(".aylis-cleanup").exists());
        // Este próprio teste, rodado pelo `cargo test` (que define `CARGO`), está sob o cargo:
        // a máquina está ocupada. Pelo `aylis-tool test-all`, o pai é o `aylis-tool`.
        if std::env::var_os("CARGO").is_some() {
            assert!(rust_running());
        }
        let _ = std::fs::remove_dir_all(&target);
    }

    /// Com o disco abaixo do mínimo livre, a limpeza não espera a hora e apaga o usado há mais
    /// tempo até soltar o que falta (mesmo o que as regras de dias guardariam); o usado na
    /// última hora fica. Com espaço, ou com o mínimo em 0, nada além das regras.
    #[test]
    fn a_disk_short_of_space_loses_the_oldest_units_first() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_space_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let profile = target.join("debug");
        let (older, old, fresh) = ("00000000000000e0", "00000000000000e1", "00000000000000e2");
        unit(&profile, "velho", older, "lib-velho", "velho");
        unit(&profile, "medio", old, "lib-medio", "medio");
        unit(&profile, "novo", fresh, "lib-novo", "novo");
        // O uso de cada uma pelos arquivos da impressão digital, no futuro (a data da pasta é a
        // de agora e não muda no Windows): "agora" é daqui a 5 horas.
        let real = SystemTime::now();
        let used = |hash: &str, package: &str, hours: u64| {
            for e in std::fs::read_dir(profile.join(".fingerprint").join(format!("{package}-{hash}"))).unwrap().flatten() {
                std::fs::File::options().write(true).open(e.path()).unwrap().set_modified(real + Duration::from_secs(hours * 3600)).unwrap();
            }
        };
        used(older, "velho", 1);
        used(old, "medio", 2);
        used(fresh, "novo", 5);
        let now = real + Duration::from_secs(5 * 3600);
        let exists = |h: &str| std::fs::read_dir(profile.join(".fingerprint")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(h));
        let policy = Policy { min_free_gb: 10, ..Policy::default() };

        // Com espaço: as regras de dias guardam tudo (é tudo recente).
        let r = automatic_with(&target, false, &policy, Some(50 * GB), now).unwrap();
        assert_eq!((r.units, r.low_space), (0, false));
        // Na mesma hora, com espaço, não roda de novo.
        assert_eq!(automatic_with(&target, false, &policy, Some(50 * GB), now), None);
        // Desligado (0): nem com o disco cheio.
        assert_eq!(automatic_with(&target, false, &Policy { min_free_gb: 0, ..policy }, Some(0), now), None);

        // Faltando 1 byte: sai só a mais antiga.
        let r = automatic_with(&target, false, &policy, Some(10 * GB - 1), now).unwrap();
        assert!(r.low_space && r.units == 1, "{r:?}");
        assert!(!exists(older) && exists(old) && exists(fresh));
        // Faltando muito: sai a outra antiga, e a em uso fica.
        let r = automatic_with(&target, false, &policy, Some(0), now).unwrap();
        assert_eq!(r.units, 1);
        assert!(!exists(old) && exists(fresh), "a usada na última hora fica");
        let _ = std::fs::remove_dir_all(&target);
    }

    /// As pastas `target-*` ao lado da compartilhada (o cargo com um `CARGO_TARGET_DIR`
    /// próprio): faltando espaço, saem inteiras antes de qualquer unidade da compartilhada, da
    /// usada há mais tempo para a mais nova, mesmo com outro cargo rodando na máquina; a usada
    /// na última hora fica. Sem faltar, só saem depois dos dias, e só com a máquina parada.
    #[test]
    fn sibling_target_folders_go_first_when_the_disk_is_short() {
        let base = std::env::temp_dir().join(format!("aylis_cleanup_siblings_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let target = base.join("target");
        unit(&target.join("debug"), "shared", "00000000000000f0", "lib-shared", "shared");
        unit(&base.join("target-rel").join("release"), "rel", "00000000000000f1", "lib-rel", "rel");
        unit(&base.join("target-pr").join("debug"), "pr", "00000000000000f2", "lib-pr", "pr");
        unit(&base.join("target-now").join("debug"), "now", "00000000000000f3", "lib-now", "now");
        // Sem perfil do cargo: não é pasta de compilação, nunca sai.
        std::fs::create_dir_all(base.join("target-notes")).unwrap();
        std::fs::write(base.join("target-notes").join("leia.txt"), b"x").unwrap();
        // O uso pelos arquivos de `deps` (no futuro: a data das pastas não muda no Windows).
        let real = SystemTime::now();
        let used = |sibling: &str, profile: &str, hours: u64| {
            for e in std::fs::read_dir(base.join(sibling).join(profile).join("deps")).unwrap().flatten() {
                std::fs::File::options().write(true).open(e.path()).unwrap().set_modified(real + Duration::from_secs(hours * 3600)).unwrap();
            }
        };
        used("target-pr", "debug", 2);
        used("target-now", "debug", 5);
        let now = real + Duration::from_secs(5 * 3600);
        let policy = Policy { min_free_gb: 10, ..Policy::default() };
        let gone = |name: &str| !base.join(name).exists();

        // Com espaço e outro cargo rodando: nada.
        assert_eq!(automatic_with(&target, true, &policy, Some(50 * GB), now), None);
        // Faltando 1 byte, com outro cargo rodando: sai só a usada há mais tempo.
        let r = automatic_with(&target, true, &policy, Some(10 * GB - 1), now).unwrap();
        assert!(r.low_space && r.units == 1 && r.bytes > 0, "{r:?}");
        assert!(gone("target-rel") && !gone("target-pr") && !gone("target-now"));
        // Faltando muito: a outra irmã velha, e depois as unidades velhas da compartilhada; a
        // irmã usada na última hora e a pasta que não é de compilação ficam.
        automatic_with(&target, true, &policy, Some(0), now).unwrap();
        assert!(gone("target-pr") && !gone("target-now") && !gone("target-notes"));
        assert!(!target.join("debug").join("deps").join("libshared-00000000000000f0.rlib").exists(), "depois das irmãs, a compartilhada");

        // Sem faltar espaço: a irmã sai depois dos dias (aqui, 8 dias depois).
        assert_eq!(clean_siblings(&target, days_before(now, 7), u64::MAX, now).units, 0, "ainda não");
        let later = now + Duration::from_secs(8 * 24 * 3600);
        assert_eq!(clean_siblings(&target, days_before(later, 7), u64::MAX, later).units, 1);
        assert!(gone("target-now") && !gone("target-notes"));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Numa pasta irmã, a compilação substituída sai como na compartilhada, sem esperar faltar
    /// espaço; a irmã usada na última hora fica inteira.
    #[test]
    fn sibling_target_folders_lose_their_superseded_units() {
        let base = std::env::temp_dir().join(format!("aylis_cleanup_sibling_units_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let target = base.join("target");
        std::fs::create_dir_all(target.join("debug")).unwrap();
        let (old_profile, busy_profile) = (base.join("target-rel").join("debug"), base.join("target-now").join("debug"));
        let (old, new) = ("00000000000000a8", "00000000000000a9");
        for profile in [&old_profile, &busy_profile] {
            unit(profile, "core", old, "lib-core", "core");
            unit(profile, "core", new, "lib-core", "core");
        }
        // A nova compilada 50 horas depois da velha (outra versão): a velha foi substituída.
        let real = SystemTime::now();
        let touch = |dir: PathBuf, hours: u64| {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                std::fs::File::options().write(true).open(e.path()).unwrap().set_modified(real + Duration::from_secs(hours * 3600)).unwrap();
            }
        };
        touch(old_profile.join(".fingerprint").join(format!("core-{new}")), 50);
        touch(old_profile.join("deps"), 50);
        touch(busy_profile.join(".fingerprint").join(format!("core-{new}")), 52);
        touch(busy_profile.join("deps"), 52);
        let now = real + Duration::from_secs(52 * 3600);
        let r = automatic_with(&target, false, &Policy::default(), Some(50 * GB), now).unwrap();
        assert_eq!(r.units, 1, "{r:?}");
        let has = |profile: &Path, h: &str| profile.join(".fingerprint").join(format!("core-{h}")).exists();
        assert!(!has(&old_profile, old) && has(&old_profile, new));
        assert!(has(&busy_profile, old) && has(&busy_profile, new), "a irmã em uso fica como está");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A compilação com cobertura (`<target>/aylis-coverage`, com o índice dela): fica enquanto
    /// o projeto a usou nos últimos 7 dias, sai depois, e o "Limpar a compilação deste projeto"
    /// tira a dele; as regras da compartilhada não a veem como perfil dela.
    #[test]
    fn the_coverage_build_leaves_after_seven_days_without_use() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_coverage_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let coverage = coverage_dir(&target);
        let profile = coverage.join("debug");
        let app = target.join("projetos").join("app");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(app.join("Cargo.toml"), b"[package]").unwrap();
        unit(&target.join("debug"), "core", "00000000000000c0", "lib-core", "core");
        let (own, shared) = ("00000000000000c8", "00000000000000c9");
        let index_with_units = || {
            unit(&profile, "app", own, "bin-app", "app");
            unit(&profile, "aylis-core", shared, "lib-aylis_core", "aylis_core");
            let mut index = Index::default();
            let used = at(SystemTime::now());
            let mut entry = ProjectEntry { built: used, ..Default::default() };
            entry.units.insert(own.into(), UnitUse { used, own: true, target: "debug/app/bin/app".into() });
            entry.units.insert(shared.into(), UnitUse { used, own: false, target: "debug/aylis-core/lib/aylis_core".into() });
            index.projects.insert(build_index::project_key(&app), entry);
            index.save(&coverage).unwrap();
        };
        index_with_units();
        let exists = |h: &str| std::fs::read_dir(profile.join(".fingerprint")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(h));
        assert_eq!(profiles(&target), vec![target.join("debug")], "a cobertura não é perfil da compartilhada");
        assert!(coverage_size(&target).is_some_and(|b| b >= 400));
        assert_eq!(coverage_size(&target.join("nao-existe")), None);

        let day = Duration::from_secs(24 * 3600);
        let now = SystemTime::now();
        assert_eq!(clean_coverage(&target, &Policy::default(), now + 6 * day).units, 0, "usada há 6 dias: fica");
        assert!(exists(own) && exists(shared));
        assert_eq!(clean_coverage(&target, &Policy::default(), now + 8 * day).units, 2, "8 dias sem uso: sai");
        assert!(!exists(own) && !exists(shared));
        assert!(Index::load(&coverage).projects.is_empty(), "e o projeto sai do índice dela");

        // O "Limpar a compilação deste projeto" também limpa a cobertura dele (o compartilhado
        // fica, como na pasta de sempre).
        index_with_units();
        clean_project(&target, &app);
        assert!(!exists(own) && exists(shared));
        assert!(Index::load(&coverage).projects.is_empty());
        let _ = std::fs::remove_dir_all(&target);
    }

    /// O espaço livre do disco da pasta (o da pasta temporária existe em qualquer máquina).
    #[test]
    fn the_free_space_of_a_folder_is_found() {
        let free = free_space(&std::env::temp_dir());
        assert!(free.is_some_and(|f| f > 0), "{free:?}");
    }

    #[test]
    fn a_newer_build_of_the_same_target_replaces_the_old_one() {
        let t = |h: u64| SystemTime::now() - Duration::from_secs(h * 3600);
        let limit = t(7 * 24);
        // Mais nova, uma da mesma compilação, uma alternativa de ontem e duas antigas.
        let group = vec![("latest", t(0)), ("same_build", t(0) - Duration::from_secs(60)), ("alternate", t(5)), ("old", t(30)), ("other", t(6))];
        let mut removed = superseded(group, limit, SystemTime::now(), usize::MAX);
        removed.sort();
        assert_eq!(removed, ["old", "other"]);
        // Testes diferentes do mesmo pacote são alvos diferentes: não se substituem.
        let dir = std::env::temp_dir().join(format!("aylis_cleanup_target_{}", std::process::id()));
        let (x, y) = (dir.join("x"), dir.join("y"));
        for (p, kind) in [(&x, "test-integration-test-fps"), (&y, "test-integration-test-valores")] {
            std::fs::create_dir_all(p).unwrap();
            std::fs::write(p.join(kind), b"").unwrap();
            std::fs::write(p.join(format!("dep-{kind}")), b"").unwrap();
            std::fs::write(p.join("invoked.timestamp"), b"").unwrap();
        }
        assert_eq!(target_key(&x, "aylis-core"), "aylis-core/test-integration-test-fps");
        assert_ne!(target_key(&x, "aylis-core"), target_key(&y, "aylis-core"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
