//! A memória do computador e o que o próprio processo usa de memória e de CPU (o
//! `ApplicationEvents.resource_usage`): para o app avisar antes de faltar memória, mostrar o
//! próprio consumo ou diminuir a qualidade quando a máquina está ocupada.

use aylis_core::PropKind;

/// O registro do [`ResourceUsage`].
pub const RESOURCE_USAGE_RECORD: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "ResourceUsage",
    fields: &[
        ("memory_total", PropKind::Float),
        ("memory_available", PropKind::Float),
        ("process_memory", PropKind::Float),
        ("process_cpu", PropKind::Float),
        ("cpu_count", PropKind::Int),
        ("system_cpu", PropKind::Float),
    ],
};

/// A memória (em bytes) e a CPU: `memory_available` é o que ainda dá para usar sem o sistema
/// apertar (0 no macOS, que não diz); `process_memory`, a memória do processo na RAM (o working
/// set do Windows, o residente no Linux e no macOS); `process_cpu`, quanto da CPU da máquina
/// inteira o processo usou desde a consulta anterior (0 a 100; a primeira consulta dá 0);
/// `system_cpu`, quanto dela todos os programas usaram nesse tempo (-1 onde o sistema não diz).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ResourceUsage {
    pub memory_total: u64,
    pub memory_available: u64,
    pub process_memory: u64,
    pub process_cpu: f64,
    pub cpu_count: u32,
    pub system_cpu: f64,
}

impl ResourceUsage {
    /// Em JSON, como o `invoke` devolve.
    pub fn to_json(&self) -> String {
        format!(
            "{{\"memory_total\":{},\"memory_available\":{},\"process_memory\":{},\"process_cpu\":{:.1},\"cpu_count\":{},\"system_cpu\":{:.1}}}",
            self.memory_total, self.memory_available, self.process_memory, self.process_cpu, self.cpu_count, self.system_cpu
        )
    }
}

/// A consulta anterior: o instante e o tempo de CPU do processo até ali.
static LAST: std::sync::Mutex<Option<(std::time::Instant, std::time::Duration)>> = std::sync::Mutex::new(None);

/// A memória e a CPU agora. No navegador e no celular, o que o sistema disser (zeros onde não diz).
pub fn resource_usage() -> ResourceUsage {
    let cpu_count = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
    let (memory_total, memory_available) = imp::memory();
    let process_memory = imp::process_memory();
    let process_cpu = match imp::cpu_time() {
        Some(cpu) => {
            let now = std::time::Instant::now();
            let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
            let previous = last.replace((now, cpu));
            match previous {
                Some((since, before)) => {
                    let wall = now.saturating_duration_since(since).as_secs_f64() * f64::from(cpu_count);
                    if wall > 0.0 { (cpu.saturating_sub(before).as_secs_f64() / wall * 100.0).clamp(0.0, 100.0) } else { 0.0 }
                }
                None => 0.0,
            }
        }
        None => 0.0,
    };
    ResourceUsage { memory_total, memory_available, process_memory, process_cpu, cpu_count, system_cpu: system_cpu() }
}

/// A consulta anterior da máquina: o tempo ocupado e o total de todos os núcleos.
static LAST_SYSTEM: std::sync::Mutex<Option<(u64, u64)>> = std::sync::Mutex::new(None);

/// Quanto da CPU da máquina todos os programas usaram desde a consulta anterior.
fn system_cpu() -> f64 {
    let Some(now) = imp::system_times() else { return -1.0 };
    match LAST_SYSTEM.lock().unwrap_or_else(|e| e.into_inner()).replace(now) {
        Some(before) => busy_share(before, now),
        None => 0.0,
    }
}

/// O ocupado sobre o total entre duas leituras, de 0 a 100.
fn busy_share(before: (u64, u64), now: (u64, u64)) -> f64 {
    let total = now.1.saturating_sub(before.1);
    if total == 0 { 0.0 } else { (now.0.saturating_sub(before.0) as f64 / total as f64 * 100.0).clamp(0.0, 100.0) }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::time::Duration;

    /// O `/proc/meminfo` (em kB).
    pub fn memory() -> (u64, u64) {
        let text = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let field = |name: &str| text.lines().find_map(|l| l.strip_prefix(name)?.trim().strip_suffix("kB")?.trim().parse::<u64>().ok()).unwrap_or(0) * 1024;
        (field("MemTotal:"), field("MemAvailable:"))
    }

    /// O `VmRSS` do `/proc/self/status`.
    pub fn process_memory() -> u64 {
        let text = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        text.lines().find_map(|l| l.strip_prefix("VmRSS:")?.trim().strip_suffix("kB")?.trim().parse::<u64>().ok()).unwrap_or(0) * 1024
    }

    /// O `utime` e o `stime` do `/proc/self/stat` (todas as threads; o `schedstat` conta só a
    /// principal), em tiques de 1/100 s (o `USER_HZ` do Linux).
    pub fn cpu_time() -> Option<Duration> {
        let text = std::fs::read_to_string("/proc/self/stat").ok()?;
        // Depois do nome entre parênteses (que pode ter espaços): o estado é o campo 3, e o
        // `utime` e o `stime`, os 14 e 15.
        let mut fields = text.get(text.rfind(')')? + 1..)?.split_whitespace();
        let utime: u64 = fields.nth(11)?.parse().ok()?;
        let stime: u64 = fields.next()?.parse().ok()?;
        Some(Duration::from_millis((utime + stime) * 10))
    }

    /// A linha `cpu` do `/proc/stat`: (ocupado, total). O parado é o `idle` com o `iowait`; o
    /// `guest` já está dentro do `user`.
    pub fn system_times() -> Option<(u64, u64)> {
        let text = std::fs::read_to_string("/proc/stat").ok()?;
        let times: Vec<u64> = text.lines().next()?.strip_prefix("cpu ")?.split_whitespace().take(8).filter_map(|n| n.parse().ok()).collect();
        let total: u64 = times.iter().sum();
        Some((total.checked_sub(times.get(3)? + times.get(4)?)?, total))
    }
}

#[cfg(windows)]
mod imp {
    use std::time::Duration;
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes, GetSystemTimes};

    pub fn memory() -> (u64, u64) {
        let mut status = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        // SAFETY: a estrutura tem o tamanho dito no `dwLength`.
        if unsafe { GlobalMemoryStatusEx(&mut status) }.is_ok() { (status.ullTotalPhys, status.ullAvailPhys) } else { (0, 0) }
    }

    pub fn process_memory() -> u64 {
        let mut counters = PROCESS_MEMORY_COUNTERS::default();
        let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        // SAFETY: o processo atual (pseudo-identificador) e a estrutura do tamanho dito.
        if unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) }.is_ok() { counters.WorkingSetSize as u64 } else { 0 }
    }

    pub fn cpu_time() -> Option<Duration> {
        let (mut created, mut exited, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        // SAFETY: o processo atual e quatro estruturas locais.
        unsafe { GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user) }.ok()?;
        let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
        // Em unidades de 100 ns.
        Some(Duration::from_nanos((ticks(kernel) + ticks(user)) * 100))
    }

    /// O `GetSystemTimes`: (ocupado, total). O tempo do núcleo já conta o parado.
    pub fn system_times() -> Option<(u64, u64)> {
        let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        // SAFETY: três estruturas locais.
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
        let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
        let total = ticks(kernel) + ticks(user);
        Some((total.checked_sub(ticks(idle))?, total))
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::time::Duration;

    /// O `hw.memsize`; o disponível o macOS não diz por aqui.
    pub fn memory() -> (u64, u64) {
        let mut total = 0u64;
        let mut size = std::mem::size_of::<u64>();
        // SAFETY: o nome termina em zero e o valor cabe no `u64`.
        let ok = unsafe { libc::sysctlbyname(c"hw.memsize".as_ptr(), (&mut total as *mut u64).cast(), &mut size, std::ptr::null_mut(), 0) } == 0;
        (if ok { total } else { 0 }, 0)
    }

    pub fn process_memory() -> u64 {
        // SAFETY: estrutura C só de números, válida zerada.
        let mut info: libc::proc_taskinfo = unsafe { std::mem::zeroed() };
        let size = std::mem::size_of::<libc::proc_taskinfo>() as libc::c_int;
        // SAFETY: o próprio processo e o buffer do tamanho da estrutura.
        let n = unsafe { libc::proc_pidinfo(std::process::id() as libc::c_int, libc::PROC_PIDTASKINFO, 0, (&mut info as *mut libc::proc_taskinfo).cast(), size) };
        if n == size { info.pti_resident_size } else { 0 }
    }

    /// O `getrusage`: o tempo de usuário e de sistema.
    pub fn cpu_time() -> Option<Duration> {
        let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
        // SAFETY: a estrutura local.
        if unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) } != 0 {
            return None;
        }
        let time = |t: libc::timeval| Duration::from_secs(t.tv_sec as u64) + Duration::from_micros(t.tv_usec as u64);
        Some(time(usage.ru_utime) + time(usage.ru_stime))
    }

    /// O `HOST_CPU_LOAD_INFO` do Mach: (ocupado, total), em tiques.
    #[allow(deprecated)]
    pub fn system_times() -> Option<(u64, u64)> {
        let mut info = libc::host_cpu_load_info { cpu_ticks: [0; libc::CPU_STATE_MAX as usize] };
        let mut count = libc::HOST_CPU_LOAD_INFO_COUNT;
        // SAFETY: a estrutura local tem o tamanho dito no `count`; a porta do computador vale
        // pelo processo inteiro.
        let ok = unsafe { libc::host_statistics64(libc::mach_host_self(), libc::HOST_CPU_LOAD_INFO, (&raw mut info).cast(), &mut count) };
        let total: u64 = info.cpu_ticks.iter().map(|&t| u64::from(t)).sum();
        (ok == libc::KERN_SUCCESS).then(|| (total - u64::from(info.cpu_ticks[libc::CPU_STATE_IDLE as usize]), total))
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod imp {
    pub fn memory() -> (u64, u64) {
        (0, 0)
    }

    pub fn process_memory() -> u64 {
        0
    }

    pub fn cpu_time() -> Option<std::time::Duration> {
        None
    }

    pub fn system_times() -> Option<(u64, u64)> {
        None
    }
}
