//! O espaço que o Linux do WSL ocupa: a pasta de compilação dele (`~/.aylis-wsl/target`), que a
//! limpeza do Windows não alcança, e o disco virtual da distribuição (o `ext4.vhdx`).
//!
//! O disco virtual nasce no `C:` e só cresce: apagar dentro do Linux não devolve o espaço ao
//! Windows. Aqui chegou a 98 GB, 43 deles vazios, com a pasta de compilação já noutro disco
//! (30/12). Por isso são três passos, cada um com o seu comando:
//! - [`clean`]: tira o compilado que nenhum programa usa mais ([`automatic`] faz isso depois de uma
//!   compilação no WSL, no máximo uma vez por hora, sem acordar o WSL só para limpar);
//! - [`compact`]: devolve ao Windows o que ficou vazio no disco virtual;
//! - [`move_to`]: leva o disco virtual para outro disco (o da pasta de compilação).
//!
//! Os dois últimos pedem o WSL desligado: enquanto a máquina virtual vive, ela segura o arquivo,
//! mesmo com a distribuição encerrada. Quem chama avisa o usuário (o Docker também para).
//!
//! **O que sai.** A decisão é daqui, com a lista das unidades que o Linux manda; lá só se apaga, com
//! a trava do cargo. As compilações do WSL não passam pelo índice ([`crate::build_index`]), mas
//! cada unidade do cargo diz de quais outras depende. Então fica a compilação mais nova de cada
//! alvo (e uma alternativa recente) com tudo de que ela depende, por mais antigo que seja, e o resto
//! sai. Os dois formatos da pasta valem: `.fingerprint/<pacote>-<hash>` (até o cargo 1.99) e
//! `build/<pacote>/<hash>/fingerprint` (do 1.100 em diante).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::cleanup::{Cleanup, INCREMENTAL_PER_CRATE, IN_USE, Policy, free_space, superseded};
use crate::process::{Control, run_lines};
use crate::units::{is_hash, name_and_hash};

const GB: u64 = 1024 * 1024 * 1024;
/// O disco virtual menor que isto não vira aviso: uma distribuição com o Rust já ocupa uns 10 GB.
const HEAVY: u64 = 30 * GB;

/// O disco virtual de uma distribuição.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disk {
    pub distro: String,
    pub file: PathBuf,
    /// Quanto o arquivo ocupa no Windows.
    pub bytes: u64,
}

/// O disco virtual da distribuição, pelo registro do WSL (sem acordar o Linux).
pub fn disk(distro: &str) -> Option<Disk> {
    disk_of(&registry()?, distro)
}

/// O disco virtual da distribuição que o Aylis usa ([`crate::wsl::distro`]), também só pelo registro.
pub fn current() -> Option<Disk> {
    let registry = registry()?;
    let names = installed(&registry).into_iter().map(|(name, _)| name).filter(|n| !n.starts_with("docker-desktop")).collect::<Vec<_>>();
    let distro = std::env::var("AYLIS_WSL_DISTRO").ok().filter(|d| !d.is_empty()).or_else(|| crate::wsl::pick(&names))?;
    disk_of(&registry, &distro)
}

fn registry() -> Option<String> {
    if !cfg!(windows) {
        return None;
    }
    let mut command = std::process::Command::new("reg");
    command.args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Lxss", "/s"]);
    let out = crate::env::output_within(crate::process::quiet(&mut command), crate::env::PROCESS_LIMIT).ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn disk_of(registry: &str, distro: &str) -> Option<Disk> {
    let (name, file) = installed(registry).into_iter().find(|(name, _)| name.eq_ignore_ascii_case(distro))?;
    let bytes = std::fs::metadata(&file).ok()?.len();
    Some(Disk { distro: name, file, bytes })
}

/// As distribuições e o arquivo do disco de cada uma, na saída do `reg query ... /s`.
fn installed(registry: &str) -> Vec<(String, PathBuf)> {
    let mut blocks: Vec<HashMap<&str, &str>> = Vec::new();
    for line in registry.lines() {
        if line.starts_with("HKEY_") {
            blocks.push(HashMap::new());
        } else if let Some(block) = blocks.last_mut() {
            // `    BasePath    REG_SZ    F:\wsl\Ubuntu 22`: o valor pode ter espaços.
            let mut parts = line.trim().splitn(3, "    ");
            if let (Some(name), Some(_), Some(value)) = (parts.next(), parts.next(), parts.next()) {
                block.insert(name, value.trim());
            }
        }
    }
    let disk = |b: &HashMap<&str, &str>| {
        let base = b.get("BasePath")?;
        let folder = Path::new(base.strip_prefix(r"\\?\").unwrap_or(base));
        Some((b.get("DistributionName")?.to_string(), folder.join(b.get("VhdFileName").unwrap_or(&"ext4.vhdx"))))
    };
    blocks.iter().filter_map(disk).collect()
}

/// Para onde o Aylis leva o disco: ao lado da pasta de compilação (`F:\aylis\target` →
/// `F:\aylis\wsl\Ubuntu-22.04`).
pub fn default_place(distro: &str) -> PathBuf {
    let target = crate::shared_target_dir();
    target.parent().unwrap_or(&target).join("wsl").join(distro)
}

/// O que dizer ao usuário sobre o disco virtual.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Advice {
    /// O disco virtual é grande e está fora do disco escolhido para as compilações.
    Move { disk: Disk, to: PathBuf },
    /// Falta espaço no disco em que ele está, e o que ficou vazio nele volta ao compactar.
    Compact { disk: Disk },
}

/// O aviso sobre um disco virtual, se houver.
pub fn advice(disk: Disk) -> Option<Advice> {
    let to = default_place(&disk.distro);
    let short = free_space(&disk.file).is_some_and(|f| f < Policy::for_disk(&disk.file).min_free_gb.saturating_mul(GB));
    advise(disk, to.clone(), free_space(to.ancestors().find(|p| p.exists()).unwrap_or(&to)), short)
}

fn advise(disk: Disk, to: PathBuf, free_there: Option<u64>, short_here: bool) -> Option<Advice> {
    if disk.bytes < HEAVY {
        return None;
    }
    if elsewhere(&disk, &to) && free_there.is_some_and(|f| f > disk.bytes + disk.bytes / 4) {
        return Some(Advice::Move { disk, to });
    }
    short_here.then_some(Advice::Compact { disk })
}

/// O disco virtual está noutro disco do Windows, e não no de `to`.
pub fn elsewhere(disk: &Disk, to: &Path) -> bool {
    drive(&disk.file) != drive(to)
}

/// A letra do disco (`C`).
fn drive(path: &Path) -> Option<char> {
    let text = path.to_string_lossy();
    let mut c = text.strip_prefix(r"\\?\").unwrap_or(&text).chars();
    let letter = c.next()?.to_ascii_uppercase();
    (c.next() == Some(':')).then_some(letter)
}

/// O aviso em texto, para as Mensagens de uma compilação e o `aylis-tool`.
pub fn notice(advice: &Advice) -> String {
    let gb = |b: u64| b.div_ceil(GB);
    match advice {
        Advice::Move { disk, to } => format!(
            "o disco virtual do {} ocupa {} GB em {}, fora do disco das compilações: Opções da IDE → Rust o leva para {} (ou aylis-tool wsl-disk --move)",
            disk.distro,
            gb(disk.bytes),
            disk.file.display(),
            to.display()
        ),
        Advice::Compact { disk } => format!(
            "pouco espaço no disco em que está o disco virtual do {} ({} GB em {}): Opções da IDE → Rust devolve o que ficou vazio nele (ou aylis-tool wsl-disk --compact)",
            disk.distro,
            gb(disk.bytes),
            disk.file.display()
        ),
    }
}

// ---------------------------------------------------------------------------
// A limpeza da pasta de compilação do Linux

/// Uma unidade de compilação do cargo.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Unit {
    profile: String,
    hash: String,
    /// O pacote e o tipo (`serde/lib-serde`).
    target: String,
    used: SystemTime,
    /// A impressão digital, como o cargo a grava e como as outras unidades a citam.
    print: String,
    deps: Vec<String>,
}

/// Uma pasta do `incremental/`: o perfil, o nome (`aylis_core-1abc`) e o último uso.
type Incremental = (String, String, SystemTime);

/// Lista os perfis, os arquivos das impressões digitais (a data e o conteúdo) e o incremental. Com
/// `$1` = `auto`, sai logo se a última limpeza tem menos de uma hora.
const LIST: &str = r#"cd "$HOME/.aylis-wsl/target" 2>/dev/null || exit 0
if [ "$1" = auto ]; then
  [ -n "$(find . -maxdepth 1 -name .aylis-cleanup -mmin -60)" ] && exit 0
fi
touch .aylis-cleanup
find . -mindepth 2 -maxdepth 3 -name .cargo-lock -printf '%P\n' | while read -r lock; do
  p=${lock%/.cargo-lock}
  find "$p/.fingerprint" "$p/build" -maxdepth 4 -type f \( -path '*/.fingerprint/*' -o -path '*/fingerprint/*' \) -printf 'T %T@ %p\n' 2>/dev/null
  find "$p/.fingerprint" "$p/build" -maxdepth 4 -type f \( -path '*/.fingerprint/*' -o -path '*/fingerprint/*' \) ! -name 'dep-*' ! -name 'output*' ! -name invoked.timestamp -print0 2>/dev/null | xargs -0 -r grep -H ''
  find "$p/incremental" -mindepth 1 -maxdepth 1 -printf 'I %T@ %p\n' 2>/dev/null
done
exit 0
"#;

/// Apaga o que vem na entrada (`<perfil> <hash>` ou `<perfil> i <pasta>`, até uma linha `fim`), com
/// a trava do perfil. Um cargo compilando, um teste ou um programa rodando de lá: não mexe. O
/// `fstrim` avisa o disco virtual do que ficou vazio, para o compactar devolver.
const DELETE: &str = r#"cd "$HOME/.aylis-wsl/target" || exit 1
before=$(du -sk . | cut -f1); units=0; last=; held=
if ls -l /proc/[0-9]*/exe 2>/dev/null | grep -qE "$PWD/|/(cargo|rustc|rustdoc)$"; then echo ocupada; exit 0; fi
while read -r profile kind name; do
  [ "$profile" = fim ] && break
  case "$profile/$kind$name" in *..*|/*|*[!A-Za-z0-9_./-]*) continue;; esac
  if [ "$profile" != "$last" ]; then
    last=$profile; held=
    exec 9>>"$profile/.cargo-lock" && flock -n 9 && held=1
  fi
  [ -n "$held" ] || continue
  if [ "$kind" = i ]; then
    [ -n "$name" ] && rm -rf "$profile/incremental/$name"
  elif [ ${#kind} = 16 ]; then
    rm -rf "$profile"/deps/*-"$kind" "$profile"/deps/*-"$kind".* "$profile"/examples/*-"$kind" "$profile"/examples/*-"$kind".* "$profile"/build/*-"$kind" "$profile"/build/*/"$kind" "$profile"/.fingerprint/*-"$kind"
    units=$((units+1))
  fi
done
exec 9>&-
find . -mindepth 3 -maxdepth 4 -type d -path '*/build/*' ! -path '*/build/*/*' -empty -delete 2>/dev/null
echo "$units $((before-$(du -sk . | cut -f1)))"
[ "$units" = 0 ] || fstrim / 2>/dev/null || sudo -n fstrim / 2>/dev/null
exit 0
"#;

/// Limpa a pasta de compilação do Linux na distribuição. `Err`: o WSL não respondeu ou há uma
/// compilação em andamento nele.
pub fn clean(distro: &str) -> Result<Cleanup, String> {
    clean_with(distro, false)
}

/// A limpeza depois de uma compilação no WSL, no máximo uma vez por hora.
pub fn automatic(distro: &str) -> Option<Cleanup> {
    clean_with(distro, true).ok().filter(|r| r.units > 0 || r.bytes > 0)
}

/// Depois de uma compilação no WSL: a limpeza e o aviso sobre o disco virtual.
pub(crate) fn after_build(distro: &str, sink: crate::process::Sink) {
    let mut say = |text: String| sink(crate::process::Event::Line(text, crate::process::LineKind::Tool));
    if let Some(r) = automatic(distro) {
        say(format!("a limpeza tirou {} MB que nenhum projeto usa mais da pasta de compilação do WSL", r.bytes / (1024 * 1024)));
    }
    if let Some(a) = disk(distro).and_then(advice) {
        say(format!("⚠ {}", notice(&a)));
    }
}

fn clean_with(distro: &str, auto: bool) -> Result<Cleanup, String> {
    let mut listing = String::new();
    let mut errors = String::new();
    let mut list = crate::wsl::bash(distro, LIST, &[if auto { "auto" } else { "agora" }]);
    let code = run_lines(&mut list, &Control::new(), |line, is_err| {
        let to = if is_err { &mut errors } else { &mut listing };
        to.push_str(&line);
        to.push('\n');
    })?;
    if code != Some(0) {
        return Err(format!("o WSL não listou a pasta de compilação: {}", errors.trim()));
    }
    let (units, incremental) = parse(&listing);
    let days = Policy::from_settings().shared_days;
    let orders = orders(&units, &incremental, days, SystemTime::now());
    if orders.is_empty() {
        return Ok(Cleanup::default());
    }
    let mut answer = None;
    let mut delete = crate::wsl::bash(distro, DELETE, &[]);
    crate::process::run_lines_with_input(&mut delete, &Control::new(), Some(&format!("{}\nfim", orders.join("\n"))), |line, is_err| {
        if !is_err && answer.is_none() {
            answer = Some(line);
        }
    })?;
    let answer = answer.unwrap_or_default();
    if answer == "ocupada" {
        return Err("há uma compilação ou um programa rodando no WSL: limpe quando ele terminar".into());
    }
    let (units, kb) = answer.split_once(' ').and_then(|(u, k)| Some((u.parse().ok()?, k.parse::<i64>().ok()?))).ok_or("o WSL não terminou a limpeza")?;
    Ok(Cleanup { units, bytes: kb.max(0) as u64 * 1024, low_space: false })
}

/// O que apagar, uma linha por item para o [`DELETE`].
fn orders(units: &[Unit], incremental: &[Incremental], days: u64, now: SystemTime) -> Vec<String> {
    let limit = now.checked_sub(Duration::from_secs(days.saturating_mul(24 * 3600))).unwrap_or(UNIX_EPOCH);
    let mut out: Vec<String> = stale(units, limit, now).into_iter().map(|u| format!("{} {}", u.profile, u.hash)).collect();
    let mut crates: HashMap<(&str, &str), Vec<(&Incremental, SystemTime)>> = HashMap::new();
    for i in incremental {
        if let Some((krate, _)) = i.1.rsplit_once('-') {
            crates.entry((&i.0, krate)).or_default().push((i, i.2));
        }
    }
    for group in crates.into_values() {
        out.extend(superseded(group, limit, now, INCREMENTAL_PER_CRATE).into_iter().filter(|i| old(i.2, now)).map(|i| format!("{} i {}", i.0, i.1)));
    }
    // Por perfil: cada um é trancado uma vez.
    out.sort();
    out
}

fn old(used: SystemTime, now: SystemTime) -> bool {
    now.duration_since(used).is_ok_and(|d| d > IN_USE)
}

/// As unidades que ninguém usa: nem a mais nova do alvo dela, nem dependência de uma que fica.
fn stale(units: &[Unit], limit: SystemTime, now: SystemTime) -> Vec<&Unit> {
    let mut targets: HashMap<(&str, &str), Vec<(usize, SystemTime)>> = HashMap::new();
    let mut by_print: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, u) in units.iter().enumerate() {
        targets.entry((&u.profile, &u.target)).or_default().push((i, u.used));
        by_print.entry(&u.print).or_default().push(i);
    }
    let gone: HashSet<usize> = targets.into_values().flat_map(|g| superseded(g, limit, now, usize::MAX)).collect();
    let mut keep: HashSet<usize> = (0..units.len()).filter(|i| !gone.contains(i) || !old(units[*i].used, now)).collect();
    let mut pending: Vec<usize> = keep.iter().copied().collect();
    while let Some(i) = pending.pop() {
        for dep in units[i].deps.iter().flat_map(|d| by_print.get(d.as_str()).into_iter().flatten()) {
            if keep.insert(*dep) {
                pending.push(*dep);
            }
        }
    }
    units.iter().enumerate().filter(|(i, _)| !keep.contains(i)).map(|(_, u)| u).collect()
}

/// O perfil, o pacote e o hash da pasta de uma impressão digital, nos dois formatos.
fn unit_folder(folder: &str) -> Option<(&str, &str, &str)> {
    if let Some((profile, name)) = folder.split_once("/.fingerprint/") {
        let (package, hash) = name_and_hash(name)?;
        return Some((profile, package, hash));
    }
    let (profile, rest) = folder.strip_suffix("/fingerprint")?.split_once("/build/")?;
    let (package, hash) = rest.split_once('/')?;
    is_hash(hash).then_some((profile, package, hash))
}

/// As unidades e o incremental da saída do [`LIST`].
fn parse(listing: &str) -> (Vec<Unit>, Vec<Incremental>) {
    let time = |t: &str| t.parse::<f64>().ok().filter(|t| *t >= 0.0 && t.is_finite()).map(|t| UNIX_EPOCH + Duration::from_secs_f64(t));
    let mut units: HashMap<&str, Unit> = HashMap::new();
    let mut incremental = Vec::new();
    for line in listing.lines() {
        if let Some((t, path)) = line.strip_prefix("I ").and_then(|l| l.split_once(' ')) {
            if let (Some(used), Some((profile, name))) = (time(t), path.split_once("/incremental/")) {
                incremental.push((profile.to_string(), name.to_string(), used));
            }
            continue;
        }
        let (path, content, used) = if let Some((t, path)) = line.strip_prefix("T ").and_then(|l| l.split_once(' ')) {
            (path, None, time(t))
        } else if let Some((path, content)) = line.split_once(':') {
            (path, Some(content), None)
        } else {
            continue;
        };
        let Some((folder, file)) = path.rsplit_once('/') else { continue };
        let Some((profile, package, hash)) = unit_folder(folder) else { continue };
        let unit = units.entry(folder).or_insert_with(|| Unit {
            profile: profile.to_string(),
            hash: hash.to_string(),
            target: String::new(),
            used: UNIX_EPOCH,
            print: String::new(),
            deps: Vec::new(),
        });
        if let Some(used) = used {
            unit.used = unit.used.max(used);
        }
        match content {
            Some(json) if file.ends_with(".json") => {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(json) {
                    // `[pacote, nome, pública, impressão]`: o número é o texto do outro arquivo, byte a byte.
                    unit.deps = v["deps"].as_array().into_iter().flatten().filter_map(|d| d[3].as_u64()).map(print_of).collect();
                }
            }
            Some(print) => {
                unit.target = format!("{package}/{file}");
                unit.print = print.trim().to_string();
            }
            None => {}
        }
    }
    // Sem a impressão (uma compilação que falhou no meio), a unidade conta pelo hash dela.
    let mut units: Vec<Unit> = units.into_values().collect();
    for u in units.iter_mut().filter(|u| u.target.is_empty()) {
        u.target = u.hash.clone();
    }
    (units, incremental)
}

/// O número de uma impressão digital como o cargo o grava em arquivo.
fn print_of(n: u64) -> String {
    n.to_le_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

// ---------------------------------------------------------------------------
// O disco virtual

/// Desliga o WSL inteiro (a máquina virtual segura o arquivo do disco), se nada compila em nenhuma
/// distribuição ligada.
fn shut_down() -> Result<(), String> {
    const COMPILING: &str = "ls -l /proc/[0-9]*/exe 2>/dev/null | grep -qE '/(cargo|rustc|rustdoc)$' && echo sim";
    let distros = crate::wsl::running();
    let busy = distros.iter().filter(|d| !d.starts_with("docker-desktop")).find(|d| crate::wsl::shell_output(d, COMPILING).is_some_and(|o| o.contains("sim")));
    if let Some(d) = busy {
        return Err(format!("há uma compilação em andamento no {d}: tente quando ela terminar"));
    }
    crate::wsl::manage(&["--shutdown"])
}

/// Devolve ao Windows o espaço vazio do disco virtual. Desliga o WSL. Devolve o disco antes e depois.
pub fn compact(distro: &str) -> Result<(u64, u64), String> {
    let before = disk(distro).ok_or_else(|| format!("não achei o disco virtual do {distro}"))?;
    // O que foi apagado dentro do Linux só conta como vazio depois do `fstrim`.
    crate::wsl::manage(&["-d", distro, "-u", "root", "--exec", "sh", "-c", "PATH=$PATH:/usr/sbin:/sbin fstrim /"])?;
    shut_down()?;
    compact_file(&before.file)?;
    Ok((before.bytes, std::fs::metadata(&before.file).map_or(before.bytes, |m| m.len())))
}

/// Leva o disco virtual para a pasta `to`. Desliga o WSL. O WSL copia o arquivo inteiro e só então
/// passa a usar o novo (minutos, num disco grande).
pub fn move_to(distro: &str, to: &Path) -> Result<Disk, String> {
    let now = disk(distro).ok_or_else(|| format!("não achei o disco virtual do {distro}"))?;
    if now.file.parent() == Some(to) {
        return Err(format!("o disco virtual já está em {}", to.display()));
    }
    if to.join(now.file.file_name().unwrap_or_default()).exists() {
        return Err(format!("já há um disco virtual em {}", to.display()));
    }
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    if elsewhere(&now, to) {
        let free = free_space(to).unwrap_or(0);
        if free < now.bytes + GB {
            return Err(format!("o disco virtual tem {} GB, e só há {} GB livres em {}", now.bytes.div_ceil(GB), free / GB, to.display()));
        }
    }
    shut_down()?;
    crate::wsl::manage(&["--manage", distro, "--move", &to.display().to_string()])?;
    disk(distro).filter(|d| d.file.parent() == Some(to)).ok_or_else(|| "o WSL terminou sem mudar o disco virtual de lugar (atualize-o: wsl --update)".into())
}

/// Compacta um disco virtual que ninguém usa. Não pede administrador, ao contrário do `diskpart` e
/// do `Optimize-VHD`.
#[cfg(windows)]
fn compact_file(file: &Path) -> Result<(), String> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);
    #[repr(C)]
    struct StorageType {
        device: u32,
        vendor: Guid,
    }
    #[link(name = "virtdisk")]
    unsafe extern "system" {
        fn OpenVirtualDisk(kind: *const StorageType, path: *const u16, access: u32, flags: u32, parameters: *const c_void, handle: *mut *mut c_void) -> u32;
        fn CompactVirtualDisk(handle: *mut c_void, flags: u32, parameters: *const c_void, overlapped: *mut c_void) -> u32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CloseHandle(handle: isize) -> i32;
    }
    /// `VIRTUAL_STORAGE_TYPE_DEVICE_VHDX`.
    const VHDX: u32 = 3;
    /// `VIRTUAL_DISK_ACCESS_METAOPS`.
    const METAOPS: u32 = 0x0020_0000;
    /// `VIRTUAL_STORAGE_TYPE_VENDOR_MICROSOFT`.
    const MICROSOFT: Guid = Guid(0xEC98_4AEC, 0xA0F9, 0x47e9, [0x90, 0x1F, 0x71, 0x41, 0x5A, 0x66, 0x34, 0x5B]);

    let kind = StorageType { device: VHDX, vendor: MICROSOFT };
    let path: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
    let mut handle = std::ptr::null_mut();
    let failed = |code: u32| format!("não consegui compactar {}: {}", file.display(), std::io::Error::from_raw_os_error(code as i32));
    // SAFETY: `kind` e `path` (terminado em zero) vivem até o fim da chamada, e os parâmetros nulos
    // são os padrões da API.
    let code = unsafe { OpenVirtualDisk(&kind, path.as_ptr(), METAOPS, 0, std::ptr::null(), &mut handle) };
    if code != 0 {
        return Err(failed(code));
    }
    // SAFETY: `handle` é o que acabou de abrir; sem `OVERLAPPED`, a chamada só volta no fim.
    let code = unsafe { CompactVirtualDisk(handle, 0, std::ptr::null(), std::ptr::null_mut()) };
    // SAFETY: fechado uma vez só, e não é usado depois.
    unsafe { CloseHandle(handle as isize) };
    if code == 0 { Ok(()) } else { Err(failed(code)) }
}

#[cfg(not(windows))]
fn compact_file(_file: &Path) -> Result<(), String> {
    Err("só no Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    const REGISTRY: &str = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Lxss\r\n    DefaultDistribution    REG_SZ    {1}\r\n\r\nHKEY_CURRENT_USER\\Software\\X\\Lxss\\{1}\r\n    State    REG_DWORD    0x1\r\n    DistributionName    REG_SZ    Ubuntu\r\n    BasePath    REG_SZ    \\\\?\\C:\\Users\\a b\\Local    dados\\LocalState\r\n\r\nHKEY_CURRENT_USER\\Software\\X\\Lxss\\{2}\r\n    DistributionName    REG_SZ    Ubuntu-22.04\r\n    BasePath    REG_SZ    F:\\aylis\\wsl\\Ubuntu-22.04\r\n    VhdFileName    REG_SZ    disco.vhdx\r\n";

    #[test]
    fn the_disk_file_comes_from_the_registry() {
        assert_eq!(
            installed(REGISTRY),
            [
                ("Ubuntu".to_string(), Path::new("C:\\Users\\a b\\Local    dados\\LocalState").join("ext4.vhdx")),
                ("Ubuntu-22.04".to_string(), Path::new("F:\\aylis\\wsl\\Ubuntu-22.04").join("disco.vhdx")),
            ]
        );
    }

    #[test]
    fn the_advice_moves_first_and_compacts_when_it_cannot() {
        let disk = |file: &str, gb: u64| Disk { distro: "U".into(), file: file.into(), bytes: gb * GB };
        let to = PathBuf::from("F:\\aylis\\wsl\\U");
        let heavy = disk("C:\\w\\ext4.vhdx", 98);
        assert_eq!(advise(heavy.clone(), to.clone(), Some(300 * GB), false), Some(Advice::Move { disk: heavy.clone(), to: to.clone() }));
        // Sem lugar lá: só avisa se falta espaço aqui.
        assert_eq!(advise(heavy.clone(), to.clone(), Some(100 * GB), false), None);
        assert_eq!(advise(heavy.clone(), to.clone(), Some(100 * GB), true), Some(Advice::Compact { disk: heavy }));
        // Já no disco das compilações, ou pequeno: nada a dizer.
        assert_eq!(advise(disk("f:\\x\\ext4.vhdx", 98), to.clone(), Some(300 * GB), false), None);
        assert_eq!(advise(disk("C:\\w\\ext4.vhdx", 12), to, Some(300 * GB), true), None);
    }

    fn at(day: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_000_000 + day * 24 * 3600)
    }

    fn unit(target: &str, n: u64, day: u64, deps: &[u64]) -> Unit {
        Unit { profile: "release".into(), hash: format!("{n:016x}"), target: target.into(), used: at(day), print: print_of(n), deps: deps.iter().map(|d| print_of(*d)).collect() }
    }

    fn stale_hashes(units: &[Unit], today: u64) -> Vec<u64> {
        let mut out: Vec<u64> = stale(units, at(today - 30), at(today)).iter().map(|u| u64::from_str_radix(&u.hash, 16).unwrap()).collect();
        out.sort();
        out
    }

    /// Dois apps com o Aylis em features diferentes: cada um guarda o seu, e a dependência antiga
    /// que um deles ainda usa não sai pela idade.
    #[test]
    fn what_a_kept_program_uses_stays_however_old() {
        let units = [
            unit("serde/lib-serde", 1, 0, &[]),
            unit("serde/lib-serde", 2, 2, &[]), // de ninguém
            unit("aylis/lib-aylis", 10, 40, &[1]),
            unit("aylis/lib-aylis", 11, 48, &[1]),
            unit("aylis/lib-aylis", 12, 30, &[2]), // de uma versão anterior
            unit("a/bin-a", 20, 40, &[10]),
            unit("b/bin-b", 21, 48, &[11]),
            unit("b/bin-b", 22, 30, &[12]),
        ];
        assert_eq!(stale_hashes(&units, 50), [2, 12, 22]);
        // O app sem compilar há mais de 30 dias solta o que era só dele.
        assert_eq!(stale_hashes(&units, 71), [2, 10, 12, 20, 22]);
    }

    /// O compilado na última hora fica, com o que ele usa.
    #[test]
    fn a_build_in_progress_is_left_alone() {
        let mut units = [unit("a/lib-a", 1, 40, &[]), unit("a/lib-a", 2, 40, &[]), unit("d/lib-d", 3, 31, &[]), unit("d/lib-d", 4, 35, &[])];
        units[0].deps = vec![print_of(3)];
        units[0].used = at(40) - Duration::from_secs(1800);
        assert_eq!(stale_hashes(&units, 40), [] as [u64; 0]);
    }

    #[test]
    fn both_cargo_layouts_are_read() {
        let new = "debug/build/serde/ee44f1a6b41d8fe7/fingerprint";
        let old = "x86_64-unknown-linux-gnu/release/.fingerprint/aylis-core-1f7648682393ff1b";
        let listing = format!(
            "T 100.5 {new}/lib-serde\nT 90 {new}/invoked.timestamp\n{new}/lib-serde:ef71f7e2f3bd3a74\n{new}/lib-serde.json:{{\"deps\":[[4317026264776742383,\"serde_derive\",false,1]]}}\nT 200 {old}/lib-aylis_core\n{old}/lib-aylis_core:0100000000000000\nI 300 debug/incremental/noobs-1abc\nlixo\n"
        );
        let (mut units, incremental) = parse(&listing);
        units.sort_by_key(|u| u.used);
        assert_eq!(units.len(), 2);
        assert_eq!((units[0].profile.as_str(), units[0].hash.as_str(), units[0].target.as_str()), ("debug", "ee44f1a6b41d8fe7", "serde/lib-serde"));
        assert_eq!(units[0].used, UNIX_EPOCH + Duration::from_millis(100_500));
        assert_eq!((units[1].profile.as_str(), units[1].target.as_str()), ("x86_64-unknown-linux-gnu/release", "aylis-core/lib-aylis_core"));
        // A dependência da primeira é a segunda.
        assert_eq!(units[0].deps, [units[1].print.clone()]);
        assert_eq!(incremental, [("debug".to_string(), "noobs-1abc".to_string(), UNIX_EPOCH + Duration::from_secs(300))]);
    }

    /// Os roteiros de verdade, numa pasta falsa do Linux: sai o que foi pedido nos dois formatos, e
    /// ficam o perfil com um cargo compilando, os nomes com `..` e tudo, com um programa rodando de lá.
    #[test]
    fn the_linux_side_deletes_only_what_it_is_told() {
        let Some(distro) = crate::wsl::distro().filter(|d| crate::wsl::shell_output(d, "command -v flock").is_some()) else {
            eprintln!("sem o WSL: pulado");
            return;
        };
        let home = format!("/tmp/aylis_wsl_disk_{}", std::process::id());
        let (a, b) = ("00000000000000aa", "00000000000000bb");
        let setup = format!(
            "export HOME={home}; T=$HOME/.aylis-wsl/target; mkdir -p $T; cd $T
for p in debug release arm/release; do mkdir -p $p/build/novo/{a}/fingerprint $p/build/novo/{a}/out $p/build/dois/{b}/out $p/.fingerprint/velho-{a} $p/build/velho-{a}/out $p/deps $p/incremental/app-1; touch $p/.cargo-lock $p/build/novo/{a}/fingerprint/lib-novo $p/.fingerprint/velho-{a}/lib-velho $p/deps/libvelho-{a}.rlib $p/deps/libfica-{b}.rlib; done
touch $HOME/fora\n"
        );
        let run = |script: String, input: Option<String>| {
            let mut lines = Vec::new();
            let mut command = crate::wsl::bash(&distro, &script, &["agora"]);
            crate::process::run_lines_with_input(&mut command, &Control::new(), input.as_deref(), |l, _| lines.push(l)).unwrap();
            lines
        };
        let all = |home: &str| run(format!("cd {home}; find . -type f | sort"), None);
        let listed = run(format!("{setup}{LIST}"), None).join("\n");
        assert_eq!(parse(&listed).0.len(), 6, "{listed}");
        assert_eq!(parse(&listed).1.len(), 3, "{listed}");
        let orders = format!("arm/release {a}\ndebug {a}\ndebug i app-1\ndebug i ../../../../fora\n../.. {a}\nrelease {a}\nfim");
        // Um programa rodando da pasta: nada sai.
        let before = all(&home);
        let busy = format!("export HOME={home}; cp /bin/sleep $HOME/.aylis-wsl/target/debug/app; $HOME/.aylis-wsl/target/debug/app 20 >/dev/null 2>&1 & P=$!; sleep 0.3; export HOME={home}\n({DELETE})\nkill $P; rm $HOME/.aylis-wsl/target/debug/app");
        assert_eq!(run(busy, Some(orders.clone())), ["ocupada"]);
        assert_eq!(all(&home), before);
        // Com um cargo segurando a trava do `release`, só ele fica.
        let held = format!("export HOME={home}; exec 8>>$HOME/.aylis-wsl/target/release/.cargo-lock; flock 8\n{DELETE}");
        let answer = run(held, Some(orders));
        let after = all(&home).join("\n");
        let _ = run(format!("rm -rf {home}"), None);
        assert!(answer[0].starts_with("2 "), "{answer:?}");
        for profile in ["debug", "arm/release"] {
            assert!(!after.contains(&format!("target/{profile}/.fingerprint")) && !after.contains(&format!("target/{profile}/build")), "{after}");
            assert!(after.contains(&format!("target/{profile}/deps/libfica-{b}.rlib")) && !after.contains(&format!("target/{profile}/deps/libvelho")), "{after}");
        }
        assert!(after.contains(&format!("target/release/deps/libvelho-{a}.rlib")) && after.contains("./fora"), "{after}");
    }
}
