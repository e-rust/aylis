//! Os monitores pelo winit e, no Windows, o nome do aparelho ("XB273K V5", pela configuração
//! de vídeo do sistema) e a área útil (sem a barra de tarefas; no X11, pelo `_NET_WORKAREA`). Nas
//! outras plataformas o nome é o do sistema e a área útil é o monitor inteiro.

#[cfg(not(windows))]
use aylis_core::monitors::VideoMode;
use aylis_core::monitors::{Monitor, VideoModes};
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;

/// O nome do sistema de um monitor (o que se guarda para reabrir nele); vazio se o monitor
/// sumiu.
pub(crate) fn device(handle: &MonitorHandle) -> String {
    if !valid(handle) {
        return String::new();
    }
    handle.name().unwrap_or_default()
}

/// O monitor ainda existe? No Windows, o identificador de um monitor desligado ou trocado deixa
/// de valer, e o `name`/`size` do winit 0.30 dão `unwrap` no erro: a IDE caiu assim em 08/11
/// ("Identificador de monitor inválido"), com o refresh dos monitores a cada 2 s. Pergunte
/// antes de chamar os dois.
pub(crate) fn valid(handle: &MonitorHandle) -> bool {
    #[cfg(windows)]
    return windows::work_area(handle).is_some();
    #[cfg(not(windows))]
    {
        let _ = handle;
        true
    }
}

/// O tamanho do monitor (zero se ele sumiu).
pub(crate) fn size(handle: &MonitorHandle) -> winit::dpi::PhysicalSize<u32> {
    if valid(handle) { handle.size() } else { winit::dpi::PhysicalSize::new(0, 0) }
}

/// Os monitores que o winit dá agora, e o principal: barato, e só na thread da tela.
pub(crate) type Handles = (Vec<MonitorHandle>, Option<MonitorHandle>);

pub(crate) fn handles(event_loop: &ActiveEventLoop) -> Handles {
    (event_loop.available_monitors().collect(), event_loop.primary_monitor())
}

/// A lista completa. Pergunta ao driver (os nomes, a taxa) e pode demorar: no Windows, depois da
/// primeira, vai numa thread própria ([`MonitorReader`]).
pub(crate) fn list((available, primary): Handles) -> Vec<Monitor> {
    slow_for_test();
    #[cfg(windows)]
    let names = windows::friendly_names();
    available
        .into_iter()
        .filter(valid)
        .map(|m| {
            let (p, s) = (m.position(), m.size());
            let device = device(&m);
            #[cfg(windows)]
            let (name, device_path) = match names.get(&device) {
                Some((name, path)) => (if name.is_empty() { device.clone() } else { name.clone() }, path.clone()),
                None => (device.clone(), String::new()),
            };
            #[cfg(not(windows))]
            let (name, device_path) = (device.clone(), device_path(&m));
            #[cfg(windows)]
            let work = windows::work_area(&m);
            #[cfg(all(target_os = "linux", not(target_os = "android")))]
            let work = crate::desktop::x11_work_area((p.x, p.y, s.width, s.height));
            #[cfg(not(any(windows, all(target_os = "linux", not(target_os = "android")))))]
            let work = None;
            let (work_x, work_y, work_width, work_height) = work.unwrap_or((p.x, p.y, s.width, s.height));
            #[cfg(windows)]
            let modes = {
                let device = device.clone();
                VideoModes::lazy(move || windows::video_modes(&device))
            };
            #[cfg(not(windows))]
            let modes = {
                let mut video: Vec<VideoMode> = m
                    .video_modes()
                    .map(|v| VideoMode { width: v.size().width, height: v.size().height, bit_depth: v.bit_depth(), refresh_hz: v.refresh_rate_millihertz() as f64 / 1000.0 })
                    .collect();
                video.dedup();
                VideoModes::from(video)
            };
            Monitor {
                name,
                primary: primary.as_ref() == Some(&m),
                device,
                device_path,
                x: p.x,
                y: p.y,
                width: s.width,
                height: s.height,
                work_x,
                work_y,
                work_width,
                work_height,
                scale: m.scale_factor(),
                refresh_hz: m.refresh_rate_millihertz().map_or(0.0, |mhz| mhz as f64 / 1000.0),
                modes,
            }
        })
        .collect()
}

/// A identidade do aparelho fora do Windows (o `device_path`): no macOS, o número do monitor
/// (`CGDirectDisplayID`, que se mantém enquanto o monitor fica ligado na mesma porta); no Linux,
/// o nome da saída (`DP-1`, que muda com a porta); no celular e no navegador, vazio.
#[cfg(not(windows))]
fn device_path(handle: &MonitorHandle) -> String {
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::MonitorHandleExtMacOS;
        return format!("cg:{}", handle.native_id());
    }
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    return handle.name().unwrap_or_default();
    #[allow(unreachable_code)]
    {
        let _ = handle;
        String::new()
    }
}

/// O índice do monitor na lista (pelo nome do sistema).
pub(crate) fn index_of(monitors: &[Monitor], handle: &MonitorHandle) -> Option<usize> {
    let device = device(handle);
    monitors.iter().position(|m| m.device == device)
}

/// O que o Windows diz dos monitores sem perguntar ao driver (o retângulo, a área útil, o principal,
/// o nome da saída e a escala): igual ao de antes e sem o aviso do sistema, não há o que reler.
#[cfg(windows)]
pub(crate) type Glance = Vec<(isize, [i32; 8], u32, [u16; 32], u64)>;

#[cfg(windows)]
pub(crate) fn glance(handles: &Handles) -> Glance {
    use winit::platform::windows::MonitorHandleExtWindows;
    handles.0.iter().filter_map(|m| windows::info(m).map(|(rects, flags, device)| (m.hmonitor(), rects, flags, device, m.scale_factor().to_bits()))).collect()
}

/// A leitura dos monitores numa thread própria, uma por vez: com o driver ocupado, cada pergunta
/// pode levar segundos (vistos 6 s, com seis monitores em duas placas), e a tela não espera.
#[cfg(windows)]
#[derive(Default)]
pub(crate) struct MonitorReader {
    running: Option<std::sync::mpsc::Receiver<Vec<Monitor>>>,
    since: Option<std::time::Instant>,
    /// O sistema avisou de outra mudança com a leitura em curso: lê de novo ao terminar.
    again: bool,
    seen: Glance,
}

#[cfg(windows)]
impl MonitorReader {
    /// O que foi visto na leitura feita na hora (a primeira).
    pub(crate) fn note(&mut self, seen: Glance) {
        self.seen = seen;
    }

    /// Precisa reler: o sistema avisou ou o que dá para ver barato mudou.
    pub(crate) fn changed(&self, now: &Glance, notice: bool) -> bool {
        notice || *now != self.seen
    }

    /// Começa a leitura; `wake` acorda o laço quando ela termina.
    pub(crate) fn start(&mut self, seen: Glance, read: impl FnOnce() -> Vec<Monitor> + Send + 'static, wake: impl FnOnce() + Send + 'static) {
        self.seen = seen;
        if self.running.is_some() {
            self.again = true;
            return;
        }
        let (send, receive) = std::sync::mpsc::channel();
        let spawned = std::thread::Builder::new().name("aylis-monitors".into()).spawn(move || {
            // O monitor desligado no meio da leitura derruba o winit (`unwrap`): sem resposta, a
            // lista de antes fica, e o aviso do sistema pede outra.
            if let Ok(list) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(read)) {
                let _ = send.send(list);
            }
            wake();
        });
        if spawned.is_ok() {
            (self.running, self.since) = (Some(receive), Some(std::time::Instant::now()));
        }
    }

    /// A lista lida, com o tempo que levou, e se é para ler de novo.
    pub(crate) fn finished(&mut self) -> Option<(Vec<Monitor>, std::time::Duration, bool)> {
        use std::sync::mpsc::TryRecvError;
        let list = match self.running.as_ref()?.try_recv() {
            Ok(list) => list,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Vec::new(),
        };
        self.running = None;
        let took = self.since.take().map(|t| t.elapsed()).unwrap_or_default();
        Some((list, took, std::mem::take(&mut self.again)))
    }
}

/// O sistema lento, para o teste `slow_monitor_read` (só nas compilações de depuração).
fn slow_for_test() {
    #[cfg(all(windows, debug_assertions))]
    if let Some(ms) = std::env::var("AYLIS_TEST_MONITOR_DELAY_MS").ok().and_then(|t| t.parse().ok()) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}

#[cfg(windows)]
mod windows {
    use std::collections::HashMap;

    use ::windows::Win32::Devices::Display::{
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO,
        DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME, DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes,
        QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
    };
    use ::windows::Win32::Foundation::ERROR_SUCCESS;
    use ::windows::Win32::Graphics::Gdi::{
        DEVMODEW, ENUM_DISPLAY_SETTINGS_FLAGS, ENUM_DISPLAY_SETTINGS_MODE, EnumDisplaySettingsExW, GetMonitorInfoW, HMONITOR, MONITORINFO, MONITORINFOEXW,
    };
    use ::windows::core::PCWSTR;
    use aylis_core::monitors::VideoMode;
    use winit::monitor::MonitorHandle;
    use winit::platform::windows::MonitorHandleExtWindows;

    fn text(chars: &[u16]) -> String {
        let end = chars.iter().position(|&c| c == 0).unwrap_or(chars.len());
        String::from_utf16_lossy(&chars[..end])
    }

    /// O nome e o caminho do aparelho de cada monitor ligado (`\\.\DISPLAY1` → "XB273K V5" e
    /// `\\?\DISPLAY#ACR0A7F#...`, a identidade que sobrevive à troca de porta).
    pub(super) fn friendly_names() -> HashMap<String, (String, String)> {
        let mut names = HashMap::new();
        // SAFETY: os buffers têm o tamanho que o próprio sistema informou; os pacotes de
        // pergunta levam o tamanho e o tipo certos no cabeçalho.
        unsafe {
            let (mut paths, mut modes) = (0u32, 0u32);
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes) != ERROR_SUCCESS {
                return names;
            }
            let mut path_info = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
            let mut mode_info = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
            if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut paths, path_info.as_mut_ptr(), &mut modes, mode_info.as_mut_ptr(), None) != ERROR_SUCCESS {
                return names;
            }
            for path in &path_info[..paths as usize] {
                let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
                source.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                    size: std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                    adapterId: path.sourceInfo.adapterId,
                    id: path.sourceInfo.id,
                };
                let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
                target.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                    size: std::mem::size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                    adapterId: path.targetInfo.adapterId,
                    id: path.targetInfo.id,
                };
                if DisplayConfigGetDeviceInfo(&mut source.header) == 0 && DisplayConfigGetDeviceInfo(&mut target.header) == 0 {
                    names.insert(text(&source.viewGdiDeviceName), (text(&target.monitorFriendlyDeviceName), text(&target.monitorDevicePath)));
                }
            }
        }
        names
    }

    /// Os retângulos (o inteiro e a área útil), as marcas e o nome da saída.
    pub(super) fn info(handle: &MonitorHandle) -> Option<([i32; 8], u32, [u16; 32])> {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        // SAFETY: o `cbSize` diz ao sistema que a estrutura é a estendida, que começa pela comum.
        let ok = unsafe { GetMonitorInfoW(HMONITOR(handle.hmonitor() as *mut _), (&raw mut info).cast()) }.as_bool();
        let (r, w) = (info.monitorInfo.rcMonitor, info.monitorInfo.rcWork);
        ok.then_some(([r.left, r.top, r.right, r.bottom, w.left, w.top, w.right, w.bottom], info.monitorInfo.dwFlags, info.szDevice))
    }

    /// Os modos de vídeo da saída `device`, do menor para o maior, sem repetidos.
    pub(super) fn video_modes(device: &str) -> Vec<VideoMode> {
        let name: Vec<u16> = device.encode_utf16().chain([0]).collect();
        let mut found = std::collections::BTreeSet::new();
        for index in 0.. {
            let mut mode = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
            // SAFETY: o nome termina em zero, e o `dmSize` diz o tamanho da estrutura.
            if !unsafe { EnumDisplaySettingsExW(PCWSTR(name.as_ptr()), ENUM_DISPLAY_SETTINGS_MODE(index), &mut mode, ENUM_DISPLAY_SETTINGS_FLAGS(0)) }.as_bool() {
                break;
            }
            found.insert((mode.dmPelsWidth, mode.dmPelsHeight, mode.dmBitsPerPel, mode.dmDisplayFrequency));
        }
        found.into_iter().map(|(width, height, bits, hz)| VideoMode { width, height, bit_depth: bits as u16, refresh_hz: hz as f64 }).collect()
    }

    /// A área útil do monitor (sem a barra de tarefas), em pixels físicos.
    pub(super) fn work_area(handle: &MonitorHandle) -> Option<(i32, i32, u32, u32)> {
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        // SAFETY: o HMONITOR vem do próprio winit e o `cbSize` diz o tamanho da estrutura.
        let ok = unsafe { GetMonitorInfoW(HMONITOR(handle.hmonitor() as *mut _), &mut info) }.as_bool();
        let r = info.rcWork;
        ok.then(|| (r.left, r.top, (r.right - r.left).max(0) as u32, (r.bottom - r.top).max(0) as u32))
    }
}
