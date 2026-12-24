//! Os processos do computador: a lista ([`processes`]) e o [`ProcessWatcher`], que avisa quando
//! um programa abre (`on_start`) ou fecha (`on_exit`). Windows (o `CreateToolhelp32Snapshot`),
//! Linux (o `/proc`) e macOS (o `proc_listallpids`); no celular e no navegador a lista é vazia e
//! o componente existe e não liga.
//!
//! O sistema não avisa quando um processo nasce sem privilégio (no Windows, o WMI também olha a
//! lista de tempos em tempos; no Linux, o conector de processos pede root): o vigia compara a
//! lista a cada `interval` numa thread própria, e só enquanto ligado.

use aylis_core::{Component, EventArgs, EventCtx, MethodInfo, PropKind, PropValue, properties};

/// Um processo: o número, o do pai, o nome do executável e o caminho completo (vazio quando o
/// sistema não deixa ver, como os de outro usuário no Linux e os protegidos no Windows).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ProcessInfo {
    pub pid: u32,
    pub parent: u32,
    /// O nome do executável (`obs64.exe`, `zoom`).
    pub name: String,
    pub path: String,
}

/// O registro do [`ProcessInfo`].
pub const PROCESS_INFO: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "ProcessInfo",
    fields: &[("pid", PropKind::Int), ("parent", PropKind::Int), ("name", PropKind::String), ("path", PropKind::String)],
};

impl aylis_core::EventValue for ProcessInfo {
    const ARG: aylis_core::EventArg = aylis_core::EventArg::Value(PropKind::Record(&PROCESS_INFO));
    fn from_args(args: &EventArgs) -> Option<Self> {
        match args {
            EventArgs::Text(t) | EventArgs::Value(PropValue::String(t)) => serde_json::from_str(t).ok(),
            _ => None,
        }
    }
}

/// Os processos que estão rodando agora, com o caminho de cada um (o que o sistema deixar
/// ver). Vazio no celular e no navegador.
pub fn processes() -> Vec<ProcessInfo> {
    imp::list(true)
}

/// O nome bate com um dos `names` (sem diferenciar maiúsculas; `obs64` vale para `obs64.exe`).
/// Sem nomes, todos batem.
pub(crate) fn name_matches(name: &str, names: &[String]) -> bool {
    if names.is_empty() {
        return true;
    }
    let bare = |n: &str| {
        let n = n.trim().to_lowercase();
        n.strip_suffix(".exe").map(str::to_string).unwrap_or(n)
    };
    let name = bare(name);
    names.iter().any(|n| bare(n) == name)
}

/// O que mudou entre duas listas (pelo número e pelo nome: um número reaproveitado por outro
/// programa conta como um que fechou e outro que abriu).
pub(crate) fn diff(before: &[ProcessInfo], after: &[ProcessInfo]) -> (Vec<ProcessInfo>, Vec<ProcessInfo>) {
    let key = |p: &ProcessInfo| (p.pid, p.name.clone());
    let old: std::collections::HashSet<_> = before.iter().map(key).collect();
    let new: std::collections::HashSet<_> = after.iter().map(key).collect();
    let started = after.iter().filter(|p| !old.contains(&key(p))).cloned().collect();
    let exited = before.iter().filter(|p| !new.contains(&key(p))).cloned().collect();
    (started, exited)
}

/// Avisa quando um programa abre (`on_start`) ou fecha (`on_exit`), com o [`ProcessInfo`]. Só os
/// de `names` (os executáveis, como `["zoom", "teams", "obs64.exe"]`; vazio: todos).
/// `list()` devolve os que estão rodando (só os de `names`, se tiver).
///
/// Compara a lista a cada `interval` milissegundos numa thread própria, só enquanto `enabled` e
/// fora do designer; os que já rodavam quando ligou não avisam. No celular e no navegador o
/// componente existe e não liga.
pub struct ProcessWatcher {
    /// Os executáveis vigiados (sem diferenciar maiúsculas; o `.exe` é
    /// opcional). Vazio: todos.
    pub names: Vec<String>,
    /// De quanto em quanto tempo olha a lista, em milissegundos (no mínimo 100).
    pub interval: u32,
    /// Vigiando; desligado, a thread para.
    pub enabled: bool,
    applied: Option<(bool, Vec<String>, u32)>,
    designing: bool,
    watch: Option<Watch>,
}

impl Default for ProcessWatcher {
    fn default() -> Self {
        Self { names: Vec::new(), interval: 1000, enabled: true, applied: None, designing: false, watch: None }
    }
}

/// Os nomes preenchidos, sem os espaços em volta.
fn filled(names: &[String]) -> Vec<String> {
    names.iter().map(|n| n.trim()).filter(|n| !n.is_empty()).map(str::to_string).collect()
}

impl ProcessWatcher {
    /// Os processos rodando agora (só os de `names`, se tiver).
    pub fn list(&self) -> Vec<ProcessInfo> {
        let names = filled(&self.names);
        processes().into_iter().filter(|p| name_matches(&p.name, &names)).collect()
    }

    /// Está vigiando de verdade.
    pub fn active(&self) -> bool {
        self.watch.is_some()
    }

    fn set_active(&mut self, _: bool) {}

    fn wanted(&self) -> (bool, Vec<String>, u32) {
        (self.enabled, self.names.clone(), self.interval)
    }

    fn pending(&self) -> bool {
        !self.designing && self.applied.as_ref() != Some(&self.wanted())
    }

    fn sync(&mut self, ctx: &mut EventCtx<'_>) {
        if ctx.ui.design_mode() {
            self.designing = true;
            self.watch = None;
            return;
        }
        if !self.pending() {
            return;
        }
        let wanted = self.wanted();
        self.watch = None;
        if wanted.0 && imp::SUPPORTED {
            self.watch = Watch::start(filled(&wanted.1), wanted.2.max(100), ctx.id, ctx.ui.poster());
        }
        self.applied = Some(wanted);
    }
}

impl Component for ProcessWatcher {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "ProcessWatcher"
    }

    properties! {
        names: Vec<String> => "Behavior",
        interval: u32 => "Behavior",
        enabled: bool => "Behavior";
        events: on_start: ProcessInfo, on_exit: ProcessInfo;
        computed: active: bool => active / set_active
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if matches!(name, "names" | "interval" | "enabled") {
            self.sync(ctx);
        }
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[MethodInfo::new("list", &[], Some(PropKind::RecordList(&PROCESS_INFO)))];
        METHODS
    }

    fn invoke(&mut self, _ctx: &mut EventCtx<'_>, method: &str, _args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "list" => Ok(PropValue::String(serde_json::to_string(&self.list()).unwrap_or_default())),
            _ => Err(format!("ProcessWatcher não tem o método '{method}'")),
        }
    }
}

/// Uma volta só, para ligar o componente criado pelo Rust (como o `FolderWatcher`).
impl aylis_core::Timed for ProcessWatcher {
    fn timer_interval(&self) -> Option<f64> {
        self.pending().then_some(0.01)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        self.sync(ctx);
    }
}

/// A thread que compara a lista; para quando cai.
struct Watch {
    stop: std::sync::Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        let (flag, wake) = &*self.stop;
        if let Ok(mut f) = flag.lock() {
            *f = true;
        }
        wake.notify_all();
    }
}

impl Watch {
    #[cfg_attr(not(any(windows, target_os = "linux", target_os = "macos")), allow(unused_variables, unreachable_code))]
    fn start(names: Vec<String>, interval_ms: u32, id: aylis_core::ComponentId, poster: aylis_core::Poster) -> Option<Watch> {
        let stop = std::sync::Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
        let thread_stop = stop.clone();
        std::thread::Builder::new()
            .name("aylis-process-watcher".into())
            .spawn(move || {
                // Sem o caminho na comparação (abrir cada processo custa); só os novos ganham o dele.
                let wanted = |list: Vec<ProcessInfo>| list.into_iter().filter(|p| name_matches(&p.name, &names)).collect::<Vec<_>>();
                let mut before = wanted(imp::list(false));
                let (flag, wake) = &*thread_stop;
                loop {
                    {
                        let Ok(guard) = flag.lock() else { return };
                        let Ok((guard, _)) = wake.wait_timeout_while(guard, std::time::Duration::from_millis(interval_ms.into()), |stop| !*stop) else { return };
                        if *guard {
                            return;
                        }
                    }
                    let after = wanted(imp::list(false));
                    let (started, exited) = diff(&before, &after);
                    for (event, mut p) in exited.into_iter().map(|p| ("on_exit", p)).chain(started.into_iter().map(|p| ("on_start", p))) {
                        if event == "on_start" {
                            p.path = imp::path_of(p.pid);
                        } else if let Some(old) = before.iter().find(|b| b.pid == p.pid) {
                            p.path = old.path.clone();
                        }
                        let Ok(json) = serde_json::to_string(&p) else { continue };
                        poster.post_to(id, move |ui| {
                            ui.fire(id, event, &EventArgs::Text(json));
                        });
                    }
                    before = after;
                }
            })
            .ok()?;
        Some(Watch { stop })
    }
}

// ---------------------------------------------------------------------------
// Cada sistema

#[cfg(target_os = "linux")]
mod imp {
    use super::ProcessInfo;

    pub const SUPPORTED: bool = true;

    /// O `/proc/<pid>`: o pai e o nome curto no `stat`; o executável no `exe` (só os do mesmo
    /// usuário) ou no primeiro argumento.
    pub fn list(with_path: bool) -> Vec<ProcessInfo> {
        let Ok(dir) = std::fs::read_dir("/proc") else { return Vec::new() };
        dir.flatten()
            .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
            .filter_map(|pid| {
                let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
                let (comm, rest) = parse_stat(&stat)?;
                let parent = rest.split_whitespace().nth(1)?.parse().ok()?;
                let path = path_of(pid);
                // O `comm` corta em 15 letras: o nome vem do executável quando dá.
                let name = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty()).unwrap_or(comm);
                Some(ProcessInfo { pid, parent, name, path: if with_path { path } else { String::new() } })
            })
            .collect()
    }

    /// O nome entre parênteses (pode ter espaço e parêntese) e o resto do `stat`.
    pub(super) fn parse_stat(stat: &str) -> Option<(String, &str)> {
        let open = stat.find('(')?;
        let close = stat.rfind(')')?;
        Some((stat.get(open + 1..close)?.to_string(), stat.get(close + 1..)?))
    }

    pub fn path_of(pid: u32) -> String {
        if let Ok(exe) = std::fs::read_link(format!("/proc/{pid}/exe")) {
            let text = exe.to_string_lossy();
            return text.strip_suffix(" (deleted)").unwrap_or(&text).to_string();
        }
        // De outro usuário: o primeiro argumento, se for um caminho.
        std::fs::read(format!("/proc/{pid}/cmdline"))
            .ok()
            .and_then(|c| c.split(|&b| b == 0).next().map(|a| String::from_utf8_lossy(a).into_owned()))
            .filter(|a| a.starts_with('/'))
            .unwrap_or_default()
    }
}

#[cfg(windows)]
mod imp {
    use super::ProcessInfo;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    use windows::core::PWSTR;

    pub const SUPPORTED: bool = true;

    pub fn list(with_path: bool) -> Vec<ProcessInfo> {
        let mut out = Vec::new();
        // SAFETY: a foto da lista é do sistema e é fechada no fim; a entrada tem o tamanho dito
        // no `dwSize`.
        unsafe {
            let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
            let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut ok = Process32FirstW(snapshot, &mut entry).is_ok();
            while ok {
                let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                let pid = entry.th32ProcessID;
                let path = if with_path { path_of(pid) } else { String::new() };
                out.push(ProcessInfo { pid, parent: entry.th32ParentProcessID, name, path });
                ok = Process32NextW(snapshot, &mut entry).is_ok();
            }
            let _ = CloseHandle(snapshot);
        }
        out
    }

    pub fn path_of(pid: u32) -> String {
        if pid == 0 {
            return String::new();
        }
        // SAFETY: o processo é aberto só para consulta e fechado logo; o texto cabe no buffer
        // (o tamanho vai e volta no `size`).
        unsafe {
            let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
            let mut buffer = [0u16; 1024];
            let mut size = buffer.len() as u32;
            let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut size).is_ok();
            let _ = CloseHandle(process);
            if ok { String::from_utf16_lossy(&buffer[..size as usize]) } else { String::new() }
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::ProcessInfo;

    pub const SUPPORTED: bool = true;

    pub fn list(with_path: bool) -> Vec<ProcessInfo> {
        // SAFETY: a primeira chamada diz quantos; a segunda enche o buffer daquele tamanho.
        let pids = unsafe {
            let count = libc::proc_listallpids(std::ptr::null_mut(), 0);
            if count <= 0 {
                return Vec::new();
            }
            let mut pids = vec![0 as libc::c_int; count as usize + 64];
            let n = libc::proc_listallpids(pids.as_mut_ptr().cast(), (pids.len() * std::mem::size_of::<libc::c_int>()) as libc::c_int);
            pids.truncate(n.max(0) as usize);
            pids
        };
        pids.into_iter()
            .filter(|&pid| pid > 0)
            .filter_map(|pid| {
                // SAFETY: estrutura C só de números, válida zerada.
                let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
                let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
                // SAFETY: o buffer é do tamanho da estrutura pedida.
                if unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&mut info as *mut libc::proc_bsdinfo).cast(), size) } != size {
                    return None;
                }
                let path = path_of(pid as u32);
                let short = {
                    let raw = if info.pbi_name[0] != 0 { &info.pbi_name[..] } else { &info.pbi_comm[..] };
                    let bytes: Vec<u8> = raw.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect();
                    String::from_utf8_lossy(&bytes).into_owned()
                };
                let name = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty()).unwrap_or(short);
                Some(ProcessInfo { pid: pid as u32, parent: info.pbi_ppid, name, path: if with_path { path } else { String::new() } })
            })
            .collect()
    }

    pub fn path_of(pid: u32) -> String {
        let mut buffer = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        // SAFETY: o buffer tem o tamanho dito.
        let n = unsafe { libc::proc_pidpath(pid as libc::c_int, buffer.as_mut_ptr().cast(), buffer.len() as u32) };
        if n <= 0 {
            return String::new();
        }
        String::from_utf8_lossy(&buffer[..n as usize]).into_owned()
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod imp {
    use super::ProcessInfo;

    pub const SUPPORTED: bool = false;

    pub fn list(_with_path: bool) -> Vec<ProcessInfo> {
        Vec::new()
    }

    pub fn path_of(_pid: u32) -> String {
        String::new()
    }
}
