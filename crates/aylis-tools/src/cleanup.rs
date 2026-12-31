//! Limpeza da pasta `target`: o cargo nunca apaga o que compilou, e cada versão de
//! dependência, feature, alvo e projeto deixa a sua cópia (dezenas de GB com o tempo; só
//! trocar o `-p` de um `cargo test` muda as features unificadas e compila tudo de novo com
//! outro hash). Editar um fonte não deixa cópia: o hash não depende do conteúdo, e o arquivo
//! novo é gravado por cima.
//!
//! Cada unidade de compilação do cargo tem um hash de 16 dígitos repetido em
//! `.fingerprint/<pacote>-<hash>`, `deps/<crate>-<hash>.*`, `examples/<nome>-<hash>.*` e
//! `build/<pacote>-<hash>` (o nome muda: `aylis-ide` num, `aylis_ide` no outro; o hash é o
//! mesmo); do cargo 1.100 em diante, tudo fica em `build/<pacote>/<hash>` ([`crate::units`] conhece os
//! dois). Uma unidade sai de todos esses lugares de uma vez.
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
//! A atualização do Aylis não espera esses prazos (29/12): o que um projeto compilou com a versão
//! anterior sai na primeira limpeza depois que ele passa para a nova, compilado de novo ou não. Fica
//! o que outro projeto, numa versão antiga, ainda usa. Fora do índice, sai o que depende do Aylis e
//! é de antes da versão nova chegar à pasta ([`version_since`]).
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
//! Nenhuma regra tira o compilado na última hora, e cada perfil só é limpo com a trava dele
//! (`.cargo-lock`): as regras rodam com um cargo compilando (o `cargo check` do editor quase
//! sempre está), e só esperam quando alguém lê as unidades sem a trava (os testes e os doctests
//! de um `cargo test`; veja `Busy`).
//!
//! Com o disco abaixo de `min_free_gb` livres (`cleanup_min_free_gb` nas Opções; 0 desliga), a
//! limpeza automática não espera a hora: depois das regras acima, se ainda faltar espaço, saem
//! o que o índice não quer mais, o incremental antigo e, sem ninguém lendo as unidades fora da
//! trava, as unidades usadas há mais tempo, até o disco voltar ao mínimo (o usado na última
//! hora fica: é o que se está compilando).
//!
//! As pastas irmãs da compartilhada (`target-rel`, `target-pr1` ao lado de `target`), que o
//! cargo cria com um `CARGO_TARGET_DIR` próprio, saem inteiras: sem uso há `untracked_days`,
//! e, faltando espaço, antes de qualquer unidade da compartilhada, da usada há mais tempo
//! para a mais nova (a com um cargo compilando fica). A usada na última hora não sai inteira,
//! mas perde as unidades velhas como a compartilhada: antes ela era pulada, e uma pasta em uso
//! contínuo guardava tudo, até encher o disco (140 GB, 29/12). Faltando espaço, a limpeza roda
//! mesmo com outro cargo na máquina; e a IDE confere o disco de tempos em tempos, não só ao
//! abrir (o cargo chamado direto não passa pelo Aylis).
//!
//! Uma compilação do Aylis não falha por falta de espaço enquanto houver o que limpar: se o
//! disco acaba no meio dela, o que não está em uso sai e ela continua de onde parou
//! ([`make_room`], [`build_with_room`]).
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
use crate::units::{self, name_and_hash};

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
/// O mesmo mínimo como percentual do disco (0: só o mínimo em GB). Vale o maior dos dois.
pub const DEFAULT_MIN_FREE_PERCENT: u64 = 0;
/// O maior percentual aceito.
pub const MAX_FREE_PERCENT: u64 = 90;
/// O que foi usado há menos que isto não sai por falta de espaço (a compilação em curso).
pub(crate) const IN_USE: Duration = Duration::from_secs(3600);
/// Quanto liberar quando o disco acaba no meio de uma compilação, em GB: só o mínimo das Opções
/// acabaria de novo logo adiante.
const BUILD_ROOM_GB: u64 = 20;
/// Quantas vezes uma compilação que ficou sem espaço continua depois da limpeza.
pub(crate) const ROOM_ATTEMPTS: usize = 8;
/// Quanto esperar pelos testes de outra compilação, que leem as unidades que podem sair.
const READERS_WAIT: Duration = Duration::from_secs(20 * 60);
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
pub(crate) const INCREMENTAL_PER_CRATE: usize = 4;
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
/// a IDE ao abrir e a cada 10 minutos). Guarda a hora da última em `target/.aylis-cleanup`.
pub fn automatic(target: &Path) -> Option<Cleanup> {
    automatic_with(target, rust_activity(), &Policy::for_disk(target), free_space(target), SystemTime::now())
}

/// O [`automatic`] com quem usa a pasta, os prazos, o espaço livre do disco e "agora" dados
/// (os testes).
///
/// As regras (o substituído, as versões antigas, os dias) rodam com um cargo compilando na
/// máquina: cada perfil só com a trava dele, e o usado na última hora fica. Antes elas
/// esperavam a máquina parar, e com a IDE aberta o `cargo check` do editor roda quase sempre:
/// o substituído nunca saía (27 GB, 12/12). Só esperam quando alguém lê as unidades sem a trava
/// ([`Busy::Reading`]: os testes e os doctests de um `cargo test`).
///
/// Faltando espaço, roda mesmo assim e não espera a hora (com várias sessões compilando, o disco
/// chegou a zero com a limpeza esperando, 07/12), na ordem de [`free_up`].
fn automatic_with(target: &Path, busy: Busy, policy: &Policy, free: Option<u64>, now: SystemTime) -> Option<Cleanup> {
    if !target.is_dir() {
        return None;
    }
    let short = shortage(policy, free);
    let marker = target.join(".aylis-cleanup");
    let recent = std::fs::metadata(&marker)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| now.duration_since(t).ok())
        .is_some_and(|e| e < Duration::from_secs(3600));
    let rules = !recent && busy != Busy::Reading;
    // Faltando espaço, não espera a hora.
    if !rules && short == 0 {
        return None;
    }
    let mut r = Cleanup::default();
    if rules {
        mark(&marker, now);
        r += clean_with(target, policy, now);
        r += clean_coverage(target, policy, now);
        r += clean_sibling_units(target, policy, now, busy);
        r += clean_siblings(target, days_before(now, policy.untracked_days), u64::MAX, now);
    }
    if short > r.bytes {
        r += release(target, short - r.bytes, policy, now, busy);
    }
    r.low_space = short > 0;
    Some(r)
}

/// Solta `needed` bytes: as pastas irmãs (`target-*`) antes da compartilhada, que são cópias que
/// nenhum projeto indexa. Primeiro as sem uso na última hora, inteiras; depois, as unidades
/// velhas das que estão em uso; por fim, as da compartilhada.
fn release(target: &Path, needed: u64, policy: &Policy, now: SystemTime, busy: Busy) -> Cleanup {
    let mut r = clean_siblings(target, now, needed, now);
    let places = siblings(target).into_iter().map(|(dir, _)| dir).chain([target.to_path_buf()]);
    for dir in places {
        if r.bytes >= needed {
            break;
        }
        r += free_up(&dir, needed - r.bytes, policy, now, busy);
    }
    r
}

/// O disco acabou no meio de uma compilação em `used`: solta o que não está em uso. Devolve se
/// vale continuar a compilação. Com os testes de outra compilação lendo as unidades que podem
/// sair, espera por eles. `say` recebe o que aconteceu, para a saída da compilação.
pub(crate) fn make_room(used: &Path, cancelled: &dyn Fn() -> bool, say: &mut dyn FnMut(String)) -> bool {
    let policy = Policy::for_disk(used);
    let shared = crate::shared_target_dir();
    // A pasta própria (`target-rel`) é limpa com as outras; uma fora do lugar delas, sozinha.
    let root = if used != shared && siblings(&shared).iter().any(|(dir, _)| dir == used) { shared } else { used.to_path_buf() };
    let started = std::time::Instant::now();
    let machine = Machine { busy: &rust_activity, free: &|| free_space(used), now: &SystemTime::now };
    make_room_with(&root, &policy, &machine, &mut || {
        let wait = !cancelled() && started.elapsed() < READERS_WAIT;
        if wait {
            std::thread::sleep(Duration::from_secs(5));
        }
        wait
    }, say)
}

/// O que o [`make_room`] pergunta à máquina (os testes dão as respostas).
struct Machine<'a> {
    busy: &'a dyn Fn() -> Busy,
    free: &'a dyn Fn() -> Option<u64>,
    now: &'a dyn Fn() -> SystemTime,
}

fn make_room_with(root: &Path, policy: &Policy, machine: &Machine, wait: &mut dyn FnMut() -> bool, say: &mut dyn FnMut(String)) -> bool {
    if shortage(policy, (machine.free)()) == 0 {
        return false;
    }
    let wanted = Policy { min_free_gb: policy.min_free_gb.max(BUILD_ROOM_GB), ..*policy };
    let mut told = false;
    loop {
        let busy = (machine.busy)();
        let r = release(root, shortage(&wanted, (machine.free)()), &wanted, (machine.now)(), busy);
        if r.bytes > 0 {
            say(format!("o disco encheu durante a compilação: a limpeza soltou {} MB do que não está em uso, e a compilação continua", r.bytes / (1024 * 1024)));
            return true;
        }
        if busy != Busy::Reading {
            say("o disco encheu durante a compilação, e não há mais nada sem uso para limpar na pasta de compilação: libere espaço no disco".into());
            return false;
        }
        if !told {
            say("o disco encheu durante a compilação: esperando os testes de outra compilação terminarem para limpar".into());
            told = true;
        }
        if !wait() {
            return false;
        }
    }
}

/// Roda um cargo que grava em `target` (`run` devolve o resultado e se compilou) e, se ele falhar
/// por falta de espaço, limpa o que não está em uso e continua.
pub(crate) fn build_with_room<T>(target: &Path, mut run: impl FnMut() -> (T, bool)) -> T {
    let mut attempt = 0;
    loop {
        let (out, built) = run();
        attempt += 1;
        if built || attempt >= ROOM_ATTEMPTS || !make_room(target, &|| false, &mut |m| eprintln!("⚠ {m}")) {
            return out;
        }
    }
}

/// Marca a hora da limpeza. Pela data, e não regravando o arquivo: no Windows, gravar 0 bytes
/// num arquivo vazio não muda a data, e a marca ficou em 22/11 (a limpeza rodava a cada chamada).
fn mark(marker: &Path, now: SystemTime) {
    if let Ok(f) = std::fs::OpenOptions::new().create(true).write(true).truncate(false).open(marker) {
        let _ = f.set_modified(now);
    }
}

/// O aviso de disco acabando, para a saída do `aylis-tool` (a IDE monta o dela, traduzido):
/// o que a limpeza soltou e o que está livre agora. `None`: não faltava espaço.
pub fn low_space_notice(target: &Path, r: &Cleanup) -> Option<String> {
    r.low_space.then(|| {
        format!(
            "pouco espaço no disco da pasta de compilação: a limpeza soltou {} MB; livres agora: {} GB (mínimo nas Opções: {} GB)",
            r.bytes / (1024 * 1024),
            free_space(target).map_or("?".to_string(), |f| format!("{:.1}", f as f64 / GB as f64)),
            Policy::for_disk(target).min_free_gb
        )
    })
}

/// As pastas de compilação irmãs da compartilhada (`F:\aylis\target-rel` ao lado de
/// `F:\aylis\target`): o cargo chamado com um `CARGO_TARGET_DIR` próprio (o release longe do
/// debug, um worktree na mesma versão, os checks de outra plataforma) as cria e ninguém apaga.
/// Só conta a que tem um perfil do cargo; com o último uso de cada uma.
fn siblings(target: &Path) -> Vec<(PathBuf, SystemTime)> {
    let (Some(parent), Some(name)) = (target.parent(), target.file_name()) else { return Vec::new() };
    let prefix = format!("{}-", name.to_string_lossy());
    let mut out = Vec::new();
    for e in std::fs::read_dir(parent).into_iter().flatten().flatten() {
        let path = e.path();
        // Uma pasta ao lado reservada por uma compilação (`build_lanes`) não se mexe.
        if !e.file_name().to_string_lossy().starts_with(&prefix) || !path.is_dir() || crate::build_lanes::claimed(&path) {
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
            // No formato novo, a data está dentro da pasta de cada unidade.
            .chain(found.iter().flat_map(|p| units::list(p)).filter(|u| u.folder().is_some()).filter_map(|u| newest(&u.fingerprint)))
            .max();
        // O que veio da compartilhada guarda a data de lá: o uso da pasta ao lado é o da marca.
        let lane = std::fs::metadata(path.join(crate::build_lanes::MARKER)).and_then(|m| m.modified()).ok();
        if let Some(used) = used.max(lane) {
            out.push((path, used));
        }
    }
    out
}

/// As regras por unidade (a substituição, os dias, o incremental) também nas pastas irmãs: a
/// `target-rel` tinha 7.582 unidades para 1.063 alvos (75 cópias do `aylis-core`, uma por
/// versão, features ou `-p`; 169 GB, 07/12). Com testes rodando na máquina, a usada na última
/// hora fica de fora: eles leem as bibliotecas já sem a trava. Sem testes, ela entra: o que ela
/// compilou na última hora fica, como em toda regra.
fn clean_sibling_units(target: &Path, policy: &Policy, now: SystemTime, busy: Busy) -> Cleanup {
    let mut r = Cleanup::default();
    for (dir, used) in siblings(target) {
        if busy != Busy::Reading || now.duration_since(used).is_ok_and(|d| d > IN_USE) {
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
        let units = profiles.iter().map(|p| units::list(p).len()).sum::<usize>();
        // O que saiu mesmo se o meio falhar (um arquivo aberto por outro programa).
        let before = freed(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        let bytes = before.saturating_sub(freed(&dir));
        if bytes > 0 {
            r += Cleanup { units, bytes, low_space: false };
        }
    }
    r
}

/// O disco de `target` está abaixo do mínimo livre das Opções: a limpeza não pode esperar.
pub fn short_of_space(target: &Path) -> bool {
    shortage(&Policy::for_disk(target), free_space(target)) > 0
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
    disk_space(path).map(|(free, _)| free)
}

/// O espaço livre e o tamanho do disco de `path`, em bytes.
fn disk_space(path: &Path) -> Option<(u64, u64)> {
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
                (full.starts_with(&mount) || format!("{full}/") == mount).then_some((mount.len(), d.available_space(), d.total_space()))
            })
            .max_by_key(|(len, ..)| *len)
            .map(|(_, free, total)| (free, total))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        None
    }
}

/// Solta `needed` bytes por falta de espaço, nesta ordem, cada etapa com a trava do perfil e sem
/// o usado na última hora (a cobertura antes da compartilhada em cada uma: é uma cópia, refeita
/// no próximo "Executar com cobertura"):
/// 1. as unidades que o índice não quer mais (versões antigas, projetos apagados);
/// 2. o `incremental` antigo (só o rustc o lê, compilando, com a trava);
/// 3. só sem ninguém lendo as unidades fora da trava ([`Busy::Reading`]), as unidades usadas
///    há mais tempo. Uma unidade em dia não é regravada (a data dela é a da última compilação),
///    então "usada há mais de uma hora" não quer dizer que ninguém a use: com um `cargo test`
///    nos testes ou nos doctests, já sem a trava, ela sumia no meio (os `.rlib` dos erros 2 e
///    1006 e o LNK1120, 12/12).
fn free_up(target: &Path, needed: u64, policy: &Policy, now: SystemTime, busy: Busy) -> Cleanup {
    let coverage = coverage_dir(target);
    let coverage_policy = Policy { untracked_days: COVERAGE_DAYS, project_days: COVERAGE_DAYS, shared_days: COVERAGE_DAYS, min_free_gb: policy.min_free_gb };
    let mut places: Vec<(PathBuf, std::rc::Rc<Verdict>)> = Vec::new();
    for (dir, policy) in [(coverage.as_path(), &coverage_policy), (target, policy)] {
        let v = std::rc::Rc::new(verdict(&Index::load(dir), policy, now));
        places.extend(profiles(dir).into_iter().map(|p| (p, v.clone())));
    }
    let old = |used: SystemTime| now.duration_since(used).is_ok_and(|d| d > IN_USE);
    let mut r = Cleanup::default();
    for stage in [Stage::Unwanted, Stage::Incremental, Stage::Oldest] {
        if stage == Stage::Oldest && busy == Busy::Reading {
            break;
        }
        for (profile, v) in &places {
            if r.bytes >= needed {
                return r;
            }
            let Some(_lock) = cargo_lock(profile) else { continue };
            let found: Vec<(PathBuf, Option<String>)> = match stage {
                Stage::Incremental => std::fs::read_dir(profile.join("incremental")).into_iter().flatten().flatten().map(|e| (e.path(), None)).collect(),
                Stage::Unwanted | Stage::Oldest => units::list(profile)
                    .into_iter()
                    .filter(|u| stage == Stage::Oldest || (v.known.contains(&u.hash) && !v.keep.contains(&u.hash)))
                    .map(|u| (u.fingerprint, Some(u.hash)))
                    .collect(),
            };
            let mut items: Vec<(SystemTime, PathBuf, Option<String>)> =
                found.into_iter().filter_map(|(path, hash)| newest(&path).filter(|u| old(*u)).map(|used| (used, path, hash))).collect();
            items.sort_by_key(|(used, ..)| *used);
            for (_, path, hash) in items {
                if r.bytes >= needed {
                    return r;
                }
                match hash {
                    Some(hash) => r += delete_units(profile, &HashSet::from([hash])),
                    None => r.bytes += delete(&path),
                }
            }
        }
    }
    r
}

/// As etapas do [`free_up`].
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Unwanted,
    Incremental,
    Oldest,
}

/// Quem usa as unidades da pasta de compilação agora.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Busy {
    /// Nenhuma ferramenta do Rust rodando.
    Idle,
    /// Só compilando (`cargo build`, `check`, `clippy`, o rustc): o cargo segura a trava do
    /// perfil enquanto decide o que está em dia e compila (conferido no cargo 1.99: as três
    /// travas, `.cargo-lock`, `.cargo-build-lock` e `.cargo-artifact-lock`), e o que sai com a
    /// trava na mão ele vê que falta e compila de novo.
    Building,
    /// Alguém lê as unidades sem a trava: o `cargo test` (ele a solta depois de compilar e roda
    /// os testes e os doctests com os `.rlib` e os `.exe` de `deps`), o rustdoc, um executável
    /// de teste rodando (`<nome>-<hash>.exe`, também pelo `aylis-tool test-all`).
    Reading,
}

/// O que as ferramentas do Rust desta máquina estão fazendo (veja [`Busy`]). Com a pasta de
/// compilação única, uma limpeza no meio de um `cargo test` apagava as bibliotecas que os
/// doctests iam usar (12/11); o rust-analyzer só conta pelos cargo que ele chama.
fn rust_activity() -> Busy {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
        let mut system = System::new();
        system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
        let me = sysinfo::get_current_pid().ok();
        let mut busy = Busy::Idle;
        // Os que dependem da linha de comando (o cargo, o aylis-tool): lida só deles, que é cara.
        let mut ask = Vec::new();
        for (pid, p) in system.processes() {
            if Some(*pid) == me {
                continue;
            }
            match process_kind(&p.name().to_string_lossy()) {
                ProcessKind::Reader => return Busy::Reading,
                ProcessKind::Builder => busy = Busy::Building,
                ProcessKind::Cargo => {
                    busy = Busy::Building;
                    ask.push((*pid, true));
                }
                ProcessKind::AylisTool => ask.push((*pid, false)),
                ProcessKind::Other => {}
            }
        }
        if ask.is_empty() {
            return busy;
        }
        let pids: Vec<_> = ask.iter().map(|(pid, _)| *pid).collect();
        system.refresh_processes_specifics(ProcessesToUpdate::Some(&pids), false, ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always));
        for (pid, cargo) in ask {
            let args: Vec<String> = system.process(pid).map(|p| p.cmd().iter().map(|a| a.to_string_lossy().to_string()).collect()).unwrap_or_default();
            // Um cargo cuja linha não se lê (de outro usuário): pode estar nos testes.
            if (cargo && args.is_empty()) || reads_units(&args, cargo) {
                return Busy::Reading;
            }
        }
        busy
    }
    #[cfg(target_arch = "wasm32")]
    Busy::Idle
}

/// O que um processo é para a limpeza, pelo nome.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
#[derive(Debug, PartialEq, Eq)]
enum ProcessKind {
    Reader,
    Builder,
    /// O cargo (o do rustup também se chama assim): depende do subcomando.
    Cargo,
    /// O `aylis-tool`: só o `test-all` roda executáveis de teste.
    AylisTool,
    Other,
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn process_kind(name: &str) -> ProcessKind {
    let name = name.to_ascii_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    match name {
        "rustdoc" | "cargo-nextest" | "cargo-llvm-cov" | "cargo-miri" => ProcessKind::Reader,
        "rustc" | "clippy-driver" | "cargo-clippy" => ProcessKind::Builder,
        "cargo" => ProcessKind::Cargo,
        "aylis-tool" => ProcessKind::AylisTool,
        // Um executável de teste de `deps` (`aylis_core-0123456789abcdef.exe`).
        _ if name_and_hash(name).is_some() => ProcessKind::Reader,
        _ => ProcessKind::Other,
    }
}

/// A linha de comando de um cargo (ou do `aylis-tool`) que lê unidades sem a trava do perfil.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn reads_units(args: &[String], cargo: bool) -> bool {
    let before_end = args.iter().skip(1).take_while(|a| *a != "--");
    if cargo {
        before_end.map(String::as_str).any(|a| matches!(a, "test" | "t" | "bench" | "doc" | "rustdoc" | "miri" | "nextest" | "llvm-cov"))
    } else {
        before_end.map(String::as_str).any(|a| a == "test-all")
    }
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

/// O percentual do disco de `total` bytes em GB, para cima. No máximo [`MAX_FREE_PERCENT`]: um
/// mínimo que o disco nunca alcança apagaria toda compilação a cada limpeza.
fn percent_gb(percent: u64, total: Option<u64>) -> u64 {
    total.map_or(0, |t| (u128::from(t) * u128::from(percent.min(MAX_FREE_PERCENT))).div_ceil(100 * u128::from(GB)) as u64)
}

impl Policy {
    /// Os prazos das Opções da IDE (`cleanup_project_days`, `cleanup_shared_days`) e o mínimo
    /// livre (`cleanup_min_free_gb`).
    ///
    /// O mínimo em GB já é o que vale no disco de `path`: o maior entre ele e o percentual
    /// (`cleanup_min_free_percent`).
    pub fn for_disk(path: &Path) -> Policy {
        let policy = Policy::from_settings();
        let percent = crate::settings::number("cleanup_min_free_percent").unwrap_or(DEFAULT_MIN_FREE_PERCENT);
        let total = if percent > 0 { disk_space(path).map(|(_, total)| total) } else { None };
        Policy { min_free_gb: policy.min_free_gb.max(percent_gb(percent, total)), ..policy }
    }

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
    let policy = Policy { untracked_days: days, ..Policy::for_disk(target) };
    let mut r = clean_with(target, &policy, now);
    r += clean_coverage(target, &policy, now);
    let busy = rust_activity();
    r += clean_sibling_units(target, &policy, now, busy);
    r += clean_siblings(target, days_before(now, days), u64::MAX, now);
    let short = shortage(&policy, free_space(target));
    if short > 0 {
        r += release(target, short, &policy, now, busy);
        r.low_space = true;
    }
    r
}

/// O que o índice decide: as unidades que ficam e todas as que ele conhece.
#[derive(Default)]
struct Verdict {
    keep: HashSet<String>,
    known: HashSet<String>,
    /// De quando o projeto estava noutra versão do Aylis. Destas, as que o usam não servem mais e saem
    /// já; as bibliotecas externas, que a versão nova reaproveita, seguem os prazos.
    outdated: HashSet<String>,
    /// Desde quando a pasta está na versão do Aylis de agora, para o que o índice não conhece.
    since: Option<SystemTime>,
}

/// O arquivo da pasta de compilação com a versão do Aylis; a data dele é a de quando ela chegou.
const VERSION_FILE: &str = ".aylis-version";

/// Desde quando `target` está na versão `version` do Aylis; anota se ela é mais nova que a anotada
/// (uma IDE antiga na mesma máquina não volta atrás).
fn version_since(target: &Path, version: &str, now: SystemTime) -> Option<SystemTime> {
    let file = target.join(VERSION_FILE);
    let noted = std::fs::read_to_string(&file).ok();
    if noted.as_deref().is_none_or(|n| crate::updates::is_newer(version, n)) {
        std::fs::write(&file, version).ok()?;
        std::fs::File::options().write(true).open(&file).and_then(|f| f.set_modified(now)).ok()?;
        return Some(now);
    }
    std::fs::metadata(&file).and_then(|m| m.modified()).ok()
}

/// A unidade é do Aylis ou o usa: a impressão digital lista as dependências pelo nome.
fn uses_aylis(folder: &Path, package: &str) -> bool {
    package.starts_with("aylis")
        || std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .any(|e| std::fs::read_to_string(e.path()).is_ok_and(|t| t.contains("\"aylis")))
}

fn secs(t: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(t)
}

fn days_before(now: SystemTime, days: u64) -> SystemTime {
    now.checked_sub(Duration::from_secs(days.saturating_mul(24 * 3600))).unwrap_or(UNIX_EPOCH)
}

fn verdict(index: &Index, policy: &Policy, now: SystemTime) -> Verdict {
    let mut v = Verdict::default();
    let mut current = HashSet::new();
    for (dir, project) in &index.projects {
        v.known.extend(project.units.keys().cloned());
        if !build_index::alive(dir) {
            continue;
        }
        let left = build_index::left_its_aylis(dir, project);
        let (old, now_used): (Vec<_>, Vec<_>) = project.units.iter().partition(|(_, u)| left || u.used < project.aylis_since);
        v.outdated.extend(old.into_iter().map(|(h, _)| h.clone()));
        current.extend(now_used.into_iter().map(|(h, _)| h));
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
    // O que outro projeto usa na versão em que ele está fica.
    v.outdated.retain(|h| !current.contains(h));
    v
}

/// A limpeza com prazos e "agora" dados (os testes adiantam o relógio).
pub fn clean_with(target: &Path, policy: &Policy, now: SystemTime) -> Cleanup {
    // A trava do índice: uma compilação que terminar agora espera para anotar.
    let lock = build_index::lock(target);
    let mut index = Index::load(target);
    let v = Verdict { since: version_since(target, aylis_project::catalog::AYLIS_VERSION, now), ..verdict(&index, policy, now) };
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

/// As pastas de perfil (`target/debug`, `target/x86_64-linux-android/release`...). Sem as da cobertura (`aylis-coverage/debug`), que têm índice e regra
/// próprios ([`clean_coverage`]).
pub(crate) fn profiles(target: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(target) else { return out };
    for e in entries.flatten() {
        let p = e.path();
        if !p.is_dir() || e.file_name() == COVERAGE_DIR {
            continue;
        }
        if units::is_profile(&p) {
            out.push(p);
        } else if let Ok(sub) = std::fs::read_dir(&p) {
            out.extend(sub.flatten().map(|s| s.path()).filter(|s| units::is_profile(s)));
        }
    }
    out
}

/// O alvo de uma unidade: o pacote e o tipo (`lib-aylis_core`, `test-integration-test-fps`,
/// `run-build-script-build-script-build`...), do arquivo que o cargo grava na pasta dela.
fn target_key(folder: &Path, package: &str) -> String {
    let kind = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| !n.ends_with(".json") && !n.starts_with("dep-") && n != "invoked.timestamp" && !n.starts_with("output"))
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

/// Quanto o disco ganha ao apagar `p`: um arquivo com hard links (o `.exe` do cargo, o que uma
/// pasta ao lado divide com a compartilhada) conta a parte de cada um, não o tamanho em cada lugar.
fn freed(p: &Path) -> u64 {
    match std::fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => std::fs::read_dir(p).map(|r| r.flatten().map(|e| freed(&e.path())).sum()).unwrap_or(0),
        Ok(m) => m.len() / links(p),
        Err(_) => 0,
    }
}

/// Quantos nomes o arquivo tem no disco.
pub(crate) fn links(p: &Path) -> u64 {
    #[cfg(windows)]
    let n = winapi_util::Handle::from_path_any(p).and_then(|h| winapi_util::file::information(&h)).map_or(1, |i| i.number_of_links());
    #[cfg(unix)]
    let n = std::fs::metadata(p).map_or(1, |m| std::os::unix::fs::MetadataExt::nlink(&m));
    #[cfg(not(any(windows, unix)))]
    let n = {
        let _ = p;
        1
    };
    n.max(1)
}

fn delete(p: &Path) -> u64 {
    let bytes = freed(p);
    let ok = if p.is_dir() { std::fs::remove_dir_all(p).is_ok() } else { std::fs::remove_file(p).is_ok() };
    if ok { bytes } else { 0 }
}

/// Dos itens de um grupo (`(chave, último uso)`), os que saem: os sem uso desde `limit` e
/// os substituídos (fica a mais nova, as da mesma compilação que ela e uma alternativa
/// recente; no máximo `max`).
pub(crate) fn superseded<K: Clone>(mut group: Vec<(K, SystemTime)>, limit: SystemTime, now: SystemTime, max: usize) -> Vec<K> {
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
pub(crate) fn cargo_lock(profile: &Path) -> Option<std::fs::File> {
    let lock = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(profile.join(".cargo-lock")).ok()?;
    lock.try_lock().ok()?;
    Some(lock)
}

/// Apaga as unidades `stale` do perfil, de todas as pastas.
///
/// Uma unidade sai inteira ou fica: primeiro o que pode estar aberto (o `.exe` de um teste
/// rodando, a `.dll` de um proc-macro carregada pelo rust-analyzer, o `.pdb` no depurador), e
/// se algo não sai, o resto fica. Antes o resto saía, com a impressão digital: o cargo compilava
/// de novo e não conseguia gravar por cima do arquivo preso. A impressão digital vai por último:
/// se faltar uma saída com ela no lugar, o cargo vê que falta e compila de novo.
pub(crate) fn delete_units(profile: &Path, stale: &HashSet<String>) -> Cleanup {
    let mut r = Cleanup::default();
    if stale.is_empty() {
        return r;
    }
    let mut files = units::files(profile, stale);
    // O que pode estar aberto primeiro (`false` vem antes).
    let not_loadable = |p: &PathBuf| {
        let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        !matches!(ext.as_str(), "exe" | "dll" | "so" | "dylib" | "pdb")
    };
    for unit in units::list(profile).into_iter().filter(|u| stale.contains(&u.hash)) {
        let mut paths = files.remove(&unit.hash).unwrap_or_default();
        paths.sort_by_key(not_loadable);
        let mut whole = true;
        for p in paths {
            let bytes = freed(&p);
            if remove(&p) {
                r.bytes += bytes;
            } else {
                whole = false;
                break;
            }
        }
        if whole {
            // No formato novo, a pasta da unidade, e a do pacote quando era a última dele.
            r.bytes += delete(unit.folder().unwrap_or(&unit.fingerprint));
            if let Some(package) = unit.folder().and_then(Path::parent) {
                let _ = std::fs::remove_dir(package);
            }
            r.units += 1;
        }
    }
    r
}

fn remove(p: &Path) -> bool {
    if p.is_dir() { std::fs::remove_dir_all(p).is_ok() } else { std::fs::remove_file(p).is_ok() }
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
    let mut used_at = HashMap::new();
    let checks = units::checks(profile);
    for units::Unit { package, hash, fingerprint } in units::list(profile) {
        let (package, hash) = (package.as_str(), hash.as_str());
        present.insert(hash.to_string());
        let Some(used) = newest(&fingerprint) else { continue };
        used_at.insert(hash.to_string(), (used, fingerprint.clone()));
        if v.outdated.contains(hash) && uses_aylis(&fingerprint, package) {
            stale.insert(hash.to_string());
            continue;
        }
        if v.keep.contains(hash) {
            continue;
        }
        if v.known.contains(hash) {
            if now.duration_since(used).is_ok_and(|d| d > ORPHAN) {
                stale.insert(hash.to_string());
            }
            continue;
        }
        if v.since.is_some_and(|since| used < since) && uses_aylis(&fingerprint, package) {
            stale.insert(hash.to_string());
            continue;
        }
        // O `cargo check` (o do editor, o rust-analyzer) e o build do mesmo alvo vivem juntos:
        // não se substituem (antes, um tirava o outro a cada limpeza, e tudo compilava de novo).
        let mut key = target_key(&fingerprint, package);
        if checks.contains(hash) {
            key.push_str(" (check)");
        }
        targets.entry(key).or_default().push((hash.to_string(), used));
    }
    let mut r = ProfileCleanup { cleanup: Cleanup::default(), present, deleted: HashSet::new() };
    let Some(_lock) = cargo_lock(profile) else { return r };
    stale.extend(targets.into_values().flat_map(|g| superseded(g, limit, now, usize::MAX)));
    // O compilado na última hora fica: é o que um cargo de agora (com a trava solta entre um
    // e outro) acabou de fazer.
    stale.retain(|h| used_at.get(h).is_none_or(|(used, _)| now.duration_since(*used).is_ok_and(|d| d > IN_USE)));
    r.cleanup = delete_units(profile, &stale);
    // Só o que saiu mesmo (uma unidade com um arquivo preso fica inteira).
    r.deleted = stale.into_iter().filter(|h| used_at.get(h).is_none_or(|(_, fp)| !fp.exists())).collect();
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
            if newest(&folder).is_some_and(|used| now.duration_since(used).is_ok_and(|d| d > IN_USE)) {
                r.cleanup.bytes += delete(&folder);
            }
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

    /// A unidade no formato do cargo 1.100 (`build/<pacote>/<hash>`).
    fn unit_in_folder(profile: &Path, package: &str, hash: &str, kind: &str) {
        let dir = profile.join("build").join(package).join(hash);
        for (file, size) in [("fingerprint/invoked.timestamp".to_string(), 0), (format!("fingerprint/{kind}"), 0), (format!("out/lib{package}-{hash}.rlib"), 100), (format!("out/{package}.pdb"), 100)] {
            std::fs::create_dir_all(dir.join(&file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), vec![0u8; size]).unwrap();
        }
        std::fs::write(profile.join(".cargo-lock"), b"").unwrap();
    }

    /// Todas as regras na pasta do cargo 1.100, com o que sobrou do cargo anterior ao lado: a troca de
    /// formato deixava a pasta crescer sem limite, porque a limpeza não achava nada nela.
    #[test]
    fn the_folder_of_the_new_cargo_is_cleaned_too() {
        let base = std::env::temp_dir().join(format!("aylis_cleanup_layout_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let target = base.join("target");
        let profile = target.join("debug");
        let (old, a, b, c) = ("00000000000000a0", "00000000000000a1", "00000000000000a2", "00000000000000a3");
        unit(&profile, "core", old, "lib-core", "core");
        unit_in_folder(&profile, "core", a, "lib-core");
        unit_in_folder(&profile, "outro", b, "lib-outro");
        let exists = |p: &Path, h: &str| units::list(p).iter().any(|u| u.hash == h);
        let day = Duration::from_secs(24 * 3600);
        let real = SystemTime::now();
        // A pasta não muda de data por aqui: os novos vão para a frente, e o relógio também.
        for unit in units::list(&profile).iter().filter(|u| u.hash != old) {
            for e in std::fs::read_dir(&unit.fingerprint).unwrap().flatten() {
                std::fs::File::options().write(true).open(e.path()).unwrap().set_modified(real + 2 * day).unwrap();
            }
        }
        assert_eq!(profiles(&target), vec![profile.clone()]);
        // O do cargo anterior, substituído pelo do mesmo alvo no formato novo, sai; o resto está no prazo.
        let r = plain(&profile, real - 2 * day, real + 5 * day);
        assert_eq!(r.units, 1, "o do formato antigo");
        assert!(!exists(&profile, old) && exists(&profile, a) && exists(&profile, b));

        // Sem uso há mais que o prazo: sai a unidade inteira, com a pasta do pacote.
        assert_eq!(plain(&profile, real + 10 * day, real + 20 * day).units, 2);
        assert!(!profile.join("build").join("core").exists() && !profile.join("build").join("outro").exists());

        // Faltando espaço: a usada há mais tempo.
        unit_in_folder(&profile, "core", a, "lib-core");
        let now = real + 2 * Duration::from_secs(3600);
        let r = free_up(&target, 1, &Policy::default(), now, Busy::Idle);
        assert_eq!((r.units, r.bytes), (1, 200));

        // A pasta irmã, inteira, e só depois de uma hora sem uso.
        let sibling = base.join("target-rel");
        unit_in_folder(&sibling.join("release"), "core", c, "lib-core");
        let found = siblings(&target);
        assert_eq!(found.len(), 1);
        assert_eq!(clean_siblings(&target, now, u64::MAX, SystemTime::now()).units, 0, "em uso");
        assert_eq!(clean_siblings(&target, now + day, u64::MAX, now + day).units, 1);
        assert!(!sibling.exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// No formato novo, também: com um arquivo preso, a unidade fica inteira.
    #[cfg(windows)]
    #[test]
    fn a_unit_folder_with_a_file_in_use_stays_whole() {
        use std::os::windows::fs::OpenOptionsExt;
        let target = std::env::temp_dir().join(format!("aylis_cleanup_open_new_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let (profile, hash) = (target.join("debug"), "00000000000000f8");
        unit_in_folder(&profile, "macros", hash, "lib-macros");
        let out = profile.join("build").join("macros").join(hash).join("out");
        let dll = out.join("macros.dll");
        std::fs::write(&dll, b"x").unwrap();
        std::fs::remove_file(out.join("macros.pdb")).unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&dll).unwrap();
        let stale = HashSet::from([hash.to_string()]);
        assert_eq!(delete_units(&profile, &stale).units, 0);
        assert!(out.join(format!("libmacros-{hash}.rlib")).exists() && units::list(&profile).len() == 1);
        drop(held);
        assert_eq!(delete_units(&profile, &stale).units, 1);
        assert!(!profile.join("build").join("macros").exists());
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

    /// Com alguém lendo as unidades sem a trava (um `cargo test` nos testes ou nos doctests), a
    /// limpeza automática espera e nem marca a hora; só compilando, ela roda.
    #[test]
    fn the_automatic_cleanup_waits_while_tests_read_the_units() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_busy_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        std::fs::create_dir_all(target.join("debug")).unwrap();
        let (policy, now) = (Policy::default(), SystemTime::now());
        assert_eq!(automatic_with(&target, Busy::Reading, &policy, Some(50 * GB), now), None);
        assert!(!target.join(".aylis-cleanup").exists(), "ocupado: a hora não é marcada");
        assert!(automatic_with(&target, Busy::Building, &policy, Some(50 * GB), now).is_some());
        assert!(target.join(".aylis-cleanup").exists());
        // Este próprio teste roda sob o `cargo test` (que define `CARGO`) ou o `aylis-tool
        // test-all`: os dois leem as unidades sem a trava.
        if std::env::var_os("CARGO").is_some() {
            assert_eq!(rust_activity(), Busy::Reading);
        }
        let _ = std::fs::remove_dir_all(&target);
    }

    /// A marca da hora muda de data a cada limpeza: no Windows, regravar o arquivo vazio não
    /// mudava, e a limpeza rodava a cada chamada (a marca de `F:\aylis\target` era de 22/11).
    #[test]
    fn the_hour_mark_moves_forward() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_mark_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        std::fs::create_dir_all(target.join("debug")).unwrap();
        let now = SystemTime::now();
        let marker = target.join(".aylis-cleanup");
        std::fs::write(&marker, b"").unwrap();
        std::fs::File::options().write(true).open(&marker).unwrap().set_modified(now - Duration::from_secs(2 * 3600)).unwrap();
        let policy = Policy::default();
        assert!(automatic_with(&target, Busy::Idle, &policy, Some(50 * GB), now).is_some(), "a última foi há 2 horas");
        assert_eq!(automatic_with(&target, Busy::Idle, &policy, Some(50 * GB), now), None, "na mesma hora, não de novo");
        let _ = std::fs::remove_dir_all(&target);
    }

    /// A data `at` em todos os arquivos de uma unidade (a impressão digital e `deps`).
    fn touch_unit(profile: &Path, hash: &str, at: SystemTime) {
        let set = |p: &Path| std::fs::File::options().write(true).open(p).unwrap().set_modified(at).unwrap();
        for e in std::fs::read_dir(profile.join(".fingerprint")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(hash)) {
            std::fs::read_dir(e.path()).unwrap().flatten().for_each(|f| set(&f.path()));
        }
        for e in std::fs::read_dir(profile.join("deps")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains(hash)) {
            set(&e.path());
        }
    }

    /// Uma pasta do incremental com um arquivo de data `at`.
    fn incremental(profile: &Path, name: &str, at: SystemTime) -> PathBuf {
        let dir = profile.join("incremental").join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("query-cache.bin"), vec![0u8; 100]).unwrap();
        std::fs::File::options().write(true).open(dir.join("query-cache.bin")).unwrap().set_modified(at).unwrap();
        dir
    }

    /// Com um cargo só compilando (o `cargo check` do editor, que quase sempre está rodando com a
    /// IDE aberta), as regras rodam: a versão antiga sai; o compilado na última hora fica, mesmo
    /// substituído.
    #[test]
    fn the_rules_run_while_an_editor_check_builds() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_building_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let profile = target.join("debug");
        let (old, x, y, z) = ("00000000000000b0", "00000000000000b1", "00000000000000b2", "00000000000000b3");
        for h in [old, x, y, z] {
            unit(&profile, "core", h, "lib-core", "core");
        }
        // No futuro (a data das pastas é a de agora): "agora" é daqui a 60 horas.
        let real = SystemTime::now();
        let now = real + Duration::from_secs(60 * 3600);
        let min = |m: u64| now - Duration::from_secs(m * 60);
        touch_unit(&profile, old, min(59 * 60));
        touch_unit(&profile, x, min(40));
        touch_unit(&profile, y, min(30));
        touch_unit(&profile, z, min(0));
        let r = automatic_with(&target, Busy::Building, &Policy::default(), Some(50 * GB), now).expect("roda com o cargo compilando");
        assert_eq!(r.units, 1, "{r:?}");
        let exists = |h: &str| profile.join(".fingerprint").join(format!("core-{h}")).exists();
        assert!(!exists(old), "a versão antiga sai");
        assert!(exists(x) && exists(y) && exists(z), "o compilado na última hora fica");
        let _ = std::fs::remove_dir_all(&target);
    }

    /// Faltando espaço com um `cargo test` nos testes (já sem a trava): saem o que o índice não
    /// quer mais e o incremental antigo; uma unidade em dia, mesmo velha, fica (o teste pode
    /// ligá-la). Só compilando, ela sai também.
    #[test]
    fn a_short_disk_never_takes_a_unit_a_running_test_can_read() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_readers_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let profile = target.join("debug");
        let project = target.join("projetos").join("app");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join("Cargo.toml"), b"[package]").unwrap();
        let (loose, unwanted, wanted) = ("00000000000000d0", "00000000000000d1", "00000000000000d2");
        unit(&profile, "solto", loose, "lib-solto", "solto");
        unit(&profile, "k", unwanted, "lib-k", "k");
        unit(&profile, "k", wanted, "lib-k", "k");
        let real = SystemTime::now();
        let now = real + Duration::from_secs(6 * 3600);
        let hours_ago = |h: u64| now - Duration::from_secs(h * 3600);
        touch_unit(&profile, loose, hours_ago(5));
        touch_unit(&profile, unwanted, hours_ago(5));
        touch_unit(&profile, wanted, now);
        let old_incremental = incremental(&profile, "k-0aaa", hours_ago(5));
        let new_incremental = incremental(&profile, "k-0bbb", now);
        // O projeto passou para a `wanted` há dois dias (outra versão): a `unwanted` sobrou.
        let mut index = Index::default();
        let mut entry = ProjectEntry { built: at(now), ..Default::default() };
        entry.units.insert(unwanted.into(), UnitUse { used: at(hours_ago(50)), own: false, target: "debug/k/lib/k".into() });
        entry.units.insert(wanted.into(), UnitUse { used: at(now), own: false, target: "debug/k/lib/k".into() });
        index.projects.insert(build_index::project_key(&project), entry);
        index.save(&target).unwrap();
        let exists = |h: &str| std::fs::read_dir(profile.join(".fingerprint")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(h));
        let policy = Policy { min_free_gb: 10, ..Policy::default() };

        let r = automatic_with(&target, Busy::Reading, &policy, Some(0), now).unwrap();
        assert!(r.low_space && r.units == 1, "{r:?}");
        assert!(!exists(unwanted) && !old_incremental.exists(), "o que o índice não quer e o incremental antigo saem");
        assert!(exists(loose), "a unidade fora do índice fica: o teste em andamento pode ligá-la");
        assert!(exists(wanted) && new_incremental.exists(), "o recente fica");

        // Só compilando: a usada há mais tempo sai também.
        automatic_with(&target, Busy::Building, &policy, Some(0), now).unwrap();
        assert!(!exists(loose) && exists(wanted));
        let _ = std::fs::remove_dir_all(&target);
    }

    /// O `cargo check` (só `.rmeta`) e o build do mesmo alvo não se substituem: o build de 30
    /// horas atrás fica ao lado do check de agora; a versão antiga do build sai.
    #[test]
    fn a_check_does_not_replace_the_build_of_the_same_target() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_check_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let profile = target.join("debug");
        let (old, build, check) = ("00000000000000e5", "00000000000000e6", "00000000000000e7");
        unit(&profile, "core", old, "lib-core", "core");
        unit(&profile, "core", build, "lib-core", "core");
        // O check: a impressão digital igual, e em `deps` só o `.rmeta` e o `.d`.
        let fp = profile.join(".fingerprint").join(format!("core-{check}"));
        std::fs::create_dir_all(&fp).unwrap();
        for f in ["invoked.timestamp", "lib-core", "lib-core.json"] {
            std::fs::write(fp.join(f), b"").unwrap();
        }
        std::fs::write(profile.join("deps").join(format!("libcore-{check}.rmeta")), vec![0u8; 100]).unwrap();
        std::fs::write(profile.join("deps").join(format!("core-{check}.d")), b"").unwrap();
        assert_eq!(units::checks(&profile), HashSet::from([check.to_string()]));
        let real = SystemTime::now();
        let now = real + Duration::from_secs(60 * 3600);
        let hours_ago = |h: u64| now - Duration::from_secs(h * 3600);
        touch_unit(&profile, old, hours_ago(59));
        touch_unit(&profile, build, hours_ago(30));
        touch_unit(&profile, check, hours_ago(2));
        let r = plain(&profile, days_before(now, 7), now);
        assert_eq!(r.units, 1, "{r:?}");
        let exists = |h: &str| profile.join(".fingerprint").join(format!("core-{h}")).exists();
        assert!(!exists(old) && exists(build) && exists(check));
        let _ = std::fs::remove_dir_all(&target);
    }

    /// Uma unidade com um arquivo preso (a `.dll` de um proc-macro carregada pelo rust-analyzer,
    /// o `.exe` de um teste rodando) fica inteira: sem o resto, o cargo compilaria de novo e não
    /// conseguiria gravar por cima do arquivo preso.
    #[cfg(windows)]
    #[test]
    fn a_unit_with_a_file_in_use_stays_whole() {
        use std::os::windows::fs::OpenOptionsExt;
        let target = std::env::temp_dir().join(format!("aylis_cleanup_open_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let profile = target.join("debug");
        let hash = "00000000000000f9";
        unit(&profile, "macros", hash, "lib-macros", "macros");
        let dll = profile.join("deps").join(format!("macros-{hash}.dll"));
        std::fs::write(&dll, vec![0u8; 100]).unwrap();
        // Aberta sem dividir com quem apaga, como uma biblioteca carregada.
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&dll).unwrap();
        let r = delete_units(&profile, &HashSet::from([hash.to_string()]));
        assert_eq!(r.units, 0, "{r:?}");
        assert!(profile.join(".fingerprint").join(format!("macros-{hash}")).exists());
        assert!(profile.join("deps").join(format!("libmacros-{hash}.rlib")).exists(), "o resto fica");
        drop(held);
        assert_eq!(delete_units(&profile, &HashSet::from([hash.to_string()])).units, 1);
        assert!(!dll.exists());
        let _ = std::fs::remove_dir_all(&target);
    }

    /// Quem lê as unidades sem a trava, pelo nome do processo e pela linha de comando.
    #[test]
    fn the_processes_that_read_units_are_recognized() {
        assert_eq!(process_kind("rustdoc.exe"), ProcessKind::Reader);
        assert_eq!(process_kind("aylis_core-0123456789abcdef.exe"), ProcessKind::Reader, "um executável de teste");
        assert_eq!(process_kind("rustc"), ProcessKind::Builder);
        assert_eq!(process_kind("CARGO.EXE"), ProcessKind::Cargo);
        assert_eq!(process_kind("aylis-tool.exe"), ProcessKind::AylisTool);
        assert_eq!(process_kind("rust-analyzer.exe"), ProcessKind::Other, "conta pelos cargo que chama");
        let args = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert!(reads_units(&args("cargo +1.99.0 test --workspace --no-run"), true));
        assert!(reads_units(&args("C:\\x\\cargo.exe --config a=b t -p core"), true));
        assert!(!reads_units(&args("cargo check --workspace --message-format=json"), true));
        assert!(!reads_units(&args("cargo run -- test"), true), "depois do --, é do programa");
        assert!(reads_units(&args("aylis-tool test-all --jobs 2"), false));
        assert!(!reads_units(&args("aylis-tool mcp"), false));
    }

    /// A versão nova do Aylis: sai logo o que o projeto compilou com a anterior, mesmo sem compilar
    /// de novo; fica o do projeto preso à versão antiga. Fora do índice, sai o que usa o Aylis e é de
    /// antes dela.
    #[test]
    fn a_new_aylis_version_drops_what_the_old_one_built() {
        let base = std::env::temp_dir().join(format!("aylis_cleanup_version_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let target = base.join("target");
        let profile = target.join("debug");
        let write = |path: &str, text: &str| {
            let p = base.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        write("sdk/Cargo.toml", "[workspace.package]\nversion = \"0.34.0\"\n");
        write("sdk/crates/aylis/Cargo.toml", "[package]\nname = \"aylis\"\nversion.workspace = true\n");
        let lock = |v: &str| format!("[[package]]\nname = \"aylis\"\nversion = \"{v}\"\n");
        // O `moved` usa a pasta do Aylis, já atualizada; o `rebuilt` já compilou com a nova; o
        // `pinned` ficou na 0.33.6 do crates.io.
        write("moved/Cargo.toml", "[dependencies]\naylis = { path = \"../sdk/crates/aylis\" }\n");
        write("moved/Cargo.lock", &lock("0.33.6"));
        write("rebuilt/Cargo.toml", "[dependencies]\naylis = { path = \"../sdk/crates/aylis\" }\n");
        write("pinned/Cargo.toml", "[dependencies]\naylis = \"=0.33.6\"\n");
        write("pinned/Cargo.lock", &lock("0.33.6"));
        let units = ["00000000000000a1", "00000000000000a2", "00000000000000a3", "00000000000000a4", "00000000000000a5", "00000000000000a6", "00000000000000a7"];
        let [moved, before, after, pinned, loose, other, reused] = units;
        for h in units {
            unit(&profile, if h == other || h == reused { "serde" } else { "aylis-core" }, h, if h == reused { "lib-r" } else { "lib-k" }, "k");
        }
        let now = SystemTime::now() + Duration::from_secs(3 * 3600);
        let hours_ago = |h: u64| now - Duration::from_secs(h * 3600);
        for h in units {
            touch_unit(&profile, h, hours_ago(2));
        }
        let mut index = Index::default();
        let mut project = |name: &str, aylis: &str, since: SystemTime, units: &[(&str, SystemTime)]| {
            let units = units.iter().map(|(h, used)| (h.to_string(), UnitUse { used: at(*used), own: false, target: format!("debug/k/{name}/{h}") })).collect();
            index.projects.insert(build_index::project_key(&base.join(name)), ProjectEntry { built: at(now), units, aylis: aylis.into(), aylis_since: at(since) });
        };
        project("moved", "", hours_ago(100), &[(moved, hours_ago(2)), (pinned, hours_ago(2)), (reused, hours_ago(2))]);
        project("rebuilt", "0.34.0", hours_ago(2), &[(before, hours_ago(3)), (after, hours_ago(2))]);
        project("pinned", "0.33.6", hours_ago(100), &[(pinned, hours_ago(2))]);
        index.save(&target).unwrap();
        clean_with(&target, &Policy::default(), now);
        let left = |h: &str| std::fs::read_dir(profile.join(".fingerprint")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(h));
        assert_eq!(units.map(left), [false, false, true, true, false, true, true], "{units:?} ({loose} é do Aylis e solta; {other} e {reused} não são do Aylis)");
        // A mesma versão de novo, ou uma IDE mais antiga: a data não muda.
        let later = now + Duration::from_secs(3600);
        assert_eq!(at(version_since(&target, "0.1.0", later).unwrap()), at(now));
        assert_eq!(at(version_since(&target, "99.0.0", later).unwrap()), at(later));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O mínimo em percentual vira GB pelo tamanho do disco, para cima e com um teto.
    #[test]
    fn the_free_percentage_follows_the_size_of_the_disk() {
        assert_eq!(percent_gb(0, Some(1000 * GB)), 0);
        assert_eq!(percent_gb(10, Some(932 * GB)), 94);
        assert_eq!(percent_gb(15, Some(200 * GB)), 30);
        assert_eq!(percent_gb(100, Some(100 * GB)), MAX_FREE_PERCENT);
        assert_eq!(percent_gb(10, None), 0, "disco desconhecido: só o mínimo em GB");
        let (free, total) = disk_space(&std::env::temp_dir()).unwrap();
        assert!(free <= total && total > 0);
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
        let r = automatic_with(&target, Busy::Idle, &policy, Some(50 * GB), now).unwrap();
        assert_eq!((r.units, r.low_space), (0, false));
        // Na mesma hora, com espaço, não roda de novo.
        assert_eq!(automatic_with(&target, Busy::Idle, &policy, Some(50 * GB), now), None);
        // Desligado (0): nem com o disco cheio.
        assert_eq!(automatic_with(&target, Busy::Idle, &Policy { min_free_gb: 0, ..policy }, Some(0), now), None);

        // Faltando 1 byte: sai só a mais antiga.
        let r = automatic_with(&target, Busy::Idle, &policy, Some(10 * GB - 1), now).unwrap();
        assert!(r.low_space && r.units == 1, "{r:?}");
        assert!(!exists(older) && exists(old) && exists(fresh));
        // Faltando muito: sai a outra antiga, e a em uso fica.
        let r = automatic_with(&target, Busy::Idle, &policy, Some(0), now).unwrap();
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
        // A em uso tem uma unidade de agora e uma velha.
        let busy = base.join("target-now").join("debug");
        unit(&busy, "old", "00000000000000f4", "lib-old", "old");
        touch_unit(&busy, "00000000000000f3", now);
        let policy = Policy { min_free_gb: 10, ..Policy::default() };
        let gone = |name: &str| !base.join(name).exists();

        // Com espaço e um `cargo test` rodando os testes: nada.
        assert_eq!(automatic_with(&target, Busy::Reading, &policy, Some(50 * GB), now), None);
        // Faltando 1 byte, com outro cargo compilando: sai só a usada há mais tempo.
        let r = automatic_with(&target, Busy::Building, &policy, Some(10 * GB - 1), now).unwrap();
        assert!(r.low_space && r.units == 1 && r.bytes > 0, "{r:?}");
        assert!(gone("target-rel") && !gone("target-pr") && !gone("target-now"));
        // Faltando muito: a outra irmã velha, e depois as unidades velhas da compartilhada; a
        // irmã usada na última hora e a pasta que não é de compilação ficam.
        automatic_with(&target, Busy::Building, &policy, Some(0), now).unwrap();
        assert!(gone("target-pr") && !gone("target-now") && !gone("target-notes"));
        let has = |h: &str| std::fs::read_dir(busy.join(".fingerprint")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(h));
        assert!(has("00000000000000f3") && !has("00000000000000f4"), "a em uso perde a unidade velha e guarda a de agora");
        assert!(!target.join("debug").join("deps").join("libshared-00000000000000f0.rlib").exists(), "depois das irmãs, a compartilhada");

        // Sem faltar espaço: a irmã sai depois dos dias (aqui, 8 dias depois).
        assert_eq!(clean_siblings(&target, days_before(now, 7), u64::MAX, now).units, 0, "ainda não");
        let later = now + Duration::from_secs(8 * 24 * 3600);
        assert_eq!(clean_siblings(&target, days_before(later, 7), u64::MAX, later).units, 1);
        assert!(gone("target-now") && !gone("target-notes"));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Numa pasta irmã, a compilação substituída sai como na compartilhada, sem esperar faltar
    /// espaço, também na usada na última hora; com testes rodando na máquina, essa fica inteira.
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
        let has = |profile: &Path, h: &str| profile.join(".fingerprint").join(format!("core-{h}")).exists();
        assert_eq!(clean_sibling_units(&target, &Policy::default(), now, Busy::Reading).units, 1);
        assert!(!has(&old_profile, old) && has(&old_profile, new));
        assert!(has(&busy_profile, old) && has(&busy_profile, new), "com testes rodando, a em uso fica como está");
        let r = automatic_with(&target, Busy::Idle, &Policy::default(), Some(50 * GB), now).unwrap();
        assert_eq!(r.units, 1, "{r:?}");
        assert!(!has(&busy_profile, old) && has(&busy_profile, new));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O disco acabou no meio da compilação: sai o que não está em uso, e ela continua. Com os
    /// testes de outra compilação lendo as unidades, espera por eles. Sem nada para limpar, ou
    /// numa falha com espaço no disco, não tenta de novo.
    #[test]
    fn a_build_that_filled_the_disk_goes_on_after_a_cleanup() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_room_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let profile = target.join("debug");
        let (old, fresh) = ("00000000000000b8", "00000000000000b9");
        unit(&profile, "velho", old, "lib-velho", "velho");
        unit(&profile, "novo", fresh, "lib-novo", "novo");
        let now = SystemTime::now() + Duration::from_secs(5 * 3600);
        touch_unit(&profile, fresh, now);
        let has = |h: &str| std::fs::read_dir(profile.join(".fingerprint")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(h));
        let policy = Policy { min_free_gb: 10, ..Policy::default() };
        let mut said = Vec::new();

        // A falha foi do código: havia espaço.
        assert!(!make_room_with(&target, &policy, &Machine { busy: &|| Busy::Idle, free: &|| Some(50 * GB), now: &|| now }, &mut || false, &mut |m| said.push(m)));
        assert!(said.is_empty() && has(old));

        // Os testes de outra compilação acabam na 2ª espera; aí a velha sai, e a em uso fica.
        let waits = std::cell::Cell::new(0);
        let busy = || if waits.get() < 2 { Busy::Reading } else { Busy::Idle };
        let full = Machine { busy: &busy, free: &|| Some(0), now: &|| now };
        let mut wait = || {
            assert!(has(old), "nada sai enquanto os testes leem");
            waits.set(waits.get() + 1);
            true
        };
        assert!(make_room_with(&target, &policy, &full, &mut wait, &mut |m| said.push(m)));
        assert_eq!(waits.get(), 2);
        assert!(said.len() == 2 && said[0].contains("esperando") && said[1].contains("continua"), "{said:?}");
        assert!(!has(old) && has(fresh));

        // Só sobrou o que está em uso: não tenta de novo, e o aviso diz o que fazer.
        assert!(!make_room_with(&target, &policy, &full, &mut || false, &mut |m| said.push(m)));
        assert!(has(fresh) && said.pop().unwrap().contains("libere espaço"));
        let _ = std::fs::remove_dir_all(&target);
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
