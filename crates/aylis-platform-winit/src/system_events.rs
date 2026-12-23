//! O que o sistema conta ao app: dormir e voltar, o tema claro ou escuro, o movimento reduzido,
//! a rede, o "não perturbe" e o tempo sem uso (veja `aylis_core::system_state`).
//!
//! Tudo por aviso, sem intervalo: no Windows, o `WM_POWERBROADCAST` e o `WM_SETTINGCHANGE` que
//! chegam às janelas (o `win32::subclass` chama [`power`] e [`settings_changed`]) e o
//! `NetworkStatusChanged` da rede; o tema também pelo `ThemeChanged` do winit (Windows, macOS,
//! a web). Quem avisa de outra thread anota aqui e acorda o laço; o `idle_work` entrega ao `Ui`
//! ([`deliver`]).
//!
//! | | Windows | Linux | macOS | web | Android/iOS |
//! |---|---|---|---|---|---|
//! | dormir/voltar | sim | não | não | não | (o ciclo do app) |
//! | tema | sim | o portal (ao abrir) e o winit | o winit | sim | sim, por aviso |
//! | movimento reduzido | sim | não | não | sim | só no iOS |
//! | transparência reduzida | (na janela: `win32`) | não | não | não | só no iOS |
//! | rede | sim, por aviso | não | não | não | não |
//! | "não perturbe" | sim (ao ler) | não | não | não | não |
//! | tempo sem uso | sim | não | não | não | não |
//! | aparelhos (`on_devices_change`) | sim, por aviso | sim, por aviso (o uevent) | sim, por aviso (IOKit e Core Audio) | não | não |
//! | fim da sessão | sim (`session_end.rs`) | só o fim (logind) | sim (`NSWorkspaceWillPowerOffNotification`) | não | não |
//! | estado da sessão (bloqueio, conexão) | sim (WTS) | sim, por aviso (logind) | sim, por aviso (`mac_system.rs`) | não | não |
//!
//! Os aparelhos no Windows: o `WM_DEVICECHANGE` que chega às janelas (o `DBT_DEVNODES_CHANGED`
//! que todo programa recebe, e o `DBT_DEVICEARRIVAL`/`DBT_DEVICEREMOVECOMPLETE` de todas as
//! classes de interface, pedidas no `RegisterDeviceNotificationW`: o áudio, a câmera, o USB). No
//! Linux, o uevent do kernel (o soquete `NETLINK_KOBJECT_UEVENT`, o mesmo que o udev ouve, sem
//! depender da `libudev`): a entrada e a saída das classes que o app sente ([`uevent_counts`]).
//! A troca da saída ou da entrada de som padrão e os aparelhos de som virtuais e de rede não
//! passam por aí: no Linux vêm do servidor de som e, no Windows, do `IMMNotificationClient`
//! (`sound_devices.rs`), só com alguém ouvindo ([`Ui::watch_sound_devices`]).
//!
//! As rajadas (uma placa de som avisa cada parte) se juntam num só `on_devices_change` no
//! núcleo.

use std::sync::Mutex;

use aylis_core::platform::Appearance;
use aylis_core::{NetworkState, Poster, SystemEvent, Ui};

/// Os avisos de outras threads ainda não entregues, e quem acorda o laço.
static QUEUE: Mutex<Vec<SystemEvent>> = Mutex::new(Vec::new());
static WAKE: Mutex<Option<Poster>> = Mutex::new(None);
/// As configurações mudaram (o `WM_SETTINGCHANGE`): relê o tema, o movimento e o "não perturbe".
static SETTINGS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn push(event: SystemEvent) {
    if let Ok(mut q) = QUEUE.lock() {
        q.push(event);
    }
    wake();
}

fn wake() {
    if let Some(p) = WAKE.lock().ok().and_then(|w| w.clone()) {
        p.wake();
    }
}

/// Lê o estado de agora e liga os avisos (ao abrir o app).
pub(crate) fn start(ui: &mut Ui) {
    if let Ok(mut w) = WAKE.lock() {
        *w = Some(ui.poster());
    }
    if let Some(a) = appearance() {
        ui.system_event(SystemEvent::Appearance(a));
    }
    if let Some(on) = reduced_motion() {
        ui.system_event(SystemEvent::ReducedMotion(on));
    }
    #[cfg(target_os = "ios")]
    {
        ui.set_system_transparency(!crate::ios_system::reduced_transparency());
        crate::ios_system::watch();
    }
    if let Some(on) = do_not_disturb() {
        ui.system_event(SystemEvent::DoNotDisturb(on));
    }
    if let Some(n) = network() {
        ui.system_event(SystemEvent::Network(n));
    }
    watch_network();
    // Os aparelhos que entram e saem chegam por aviso (a janela pede no `win32::attach`; no
    // Linux, o uevent do kernel).
    #[cfg(windows)]
    ui.set_devices_notified(true);
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    if watch_devices_linux() {
        ui.set_devices_notified(true);
    }
    // macOS: a sessão, o desligamento, os monitores e os aparelhos (o IOKit e o Core Audio).
    #[cfg(target_os = "macos")]
    if crate::mac_system::watch(
        ui.poster(),
        || push(SystemEvent::Devices),
        || {
            crate::window_monitors::monitors_changed_by_system();
            wake();
        },
    ) {
        ui.set_devices_notified(true);
    }
    // O desligamento pelo logind: o `on_session_end` antes de a máquina desligar.
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    crate::linux_session::watch_shutdown(ui.poster());
    // Sair da conta: o gerenciador de sessão do GNOME e o `SIGTERM` do fim da sessão.
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    {
        crate::linux_session::watch_logout(ui.poster());
        crate::linux_session::watch_terminate(ui.poster());
    }
    // O bloqueio e a troca de usuário pelo logind: o `on_session_change` do `Screen`.
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    crate::linux_session::watch_session(ui.poster());
}

/// O aviso de som foi ligado (uma vez por processo).
#[cfg(any(windows, all(target_os = "linux", not(target_os = "android"))))]
static SOUND_WATCH: std::sync::Once = std::sync::Once::new();

/// Entrega ao `Ui` o que chegou desde a última volta do laço.
pub(crate) fn deliver(ui: &mut Ui) {
    // A troca da saída ou da entrada padrão e os aparelhos virtuais: só com alguém ouvindo.
    #[cfg(any(windows, all(target_os = "linux", not(target_os = "android"))))]
    if !SOUND_WATCH.is_completed() && ui.sound_devices_watched() {
        SOUND_WATCH.call_once(|| crate::sound_devices::watch(|| push(SystemEvent::Devices)));
    }
    if SETTINGS.swap(false, std::sync::atomic::Ordering::Relaxed) {
        if let Some(a) = appearance() {
            ui.system_event(SystemEvent::Appearance(a));
        }
        if let Some(on) = reduced_motion() {
            ui.system_event(SystemEvent::ReducedMotion(on));
        }
        #[cfg(target_os = "ios")]
        ui.set_system_transparency(!crate::ios_system::reduced_transparency());
        if let Some(on) = do_not_disturb() {
            ui.system_event(SystemEvent::DoNotDisturb(on));
        }
    }
    let events = QUEUE.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
    for e in events {
        ui.system_event(e);
    }
}

/// O tema do winit (o `ThemeChanged` e o da janela ao abrir).
pub(crate) fn theme(theme: winit::window::Theme) {
    push(SystemEvent::Appearance(match theme {
        winit::window::Theme::Dark => Appearance::Dark,
        winit::window::Theme::Light => Appearance::Light,
    }));
}

/// O sistema trocou entre o claro e o escuro com o app aberto (o Android e o iOS, de qualquer
/// thread).
#[cfg(mobile)]
pub(crate) fn appearance_changed(appearance: Appearance) {
    push(SystemEvent::Appearance(appearance));
}

/// O `WM_SETTINGCHANGE` (qualquer área: o tema, a animação, o modo de foco); no iOS, a
/// acessibilidade e a volta ao app.
#[cfg_attr(not(any(windows, target_os = "ios")), allow(dead_code))]
pub(crate) fn settings_changed() {
    SETTINGS.store(true, std::sync::atomic::Ordering::Relaxed);
    wake();
}

/// O `WM_POWERBROADCAST`: dormir (`PBT_APMSUSPEND`) e voltar (`PBT_APMRESUMEAUTOMATIC`,
/// `PBT_APMRESUMESUSPEND`).
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn power(wparam: usize) {
    const PBT_APMSUSPEND: usize = 0x0004;
    const PBT_APMRESUMESUSPEND: usize = 0x0007;
    const PBT_APMRESUMEAUTOMATIC: usize = 0x0012;
    match wparam {
        PBT_APMSUSPEND => push(SystemEvent::Suspend),
        PBT_APMRESUMESUSPEND | PBT_APMRESUMEAUTOMATIC => push(SystemEvent::Resume),
        _ => {}
    }
}

/// O `WM_DEVICECHANGE`: um aparelho entrou ou saiu ([`device_changed`] decide).
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn device_change(wparam: usize) {
    if device_changed(wparam) {
        push(SystemEvent::Devices);
    }
}

/// Os avisos do `WM_DEVICECHANGE` que contam: a árvore de aparelhos mudou
/// (`DBT_DEVNODES_CHANGED`), um chegou (`DBT_DEVICEARRIVAL`) ou saiu de vez
/// (`DBT_DEVICEREMOVECOMPLETE`). As perguntas (`DBT_QUERYREMOVE`) e o resto, não.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn device_changed(wparam: usize) -> bool {
    const DBT_DEVNODES_CHANGED: usize = 0x0007;
    const DBT_DEVICEARRIVAL: usize = 0x8000;
    const DBT_DEVICEREMOVECOMPLETE: usize = 0x8004;
    matches!(wparam, DBT_DEVNODES_CHANGED | DBT_DEVICEARRIVAL | DBT_DEVICEREMOVECOMPLETE)
}

/// As classes de aparelho cujo uevent conta: o som, a câmera, a entrada (teclado, mouse, controle),
/// o USB, os discos, a rede e o Bluetooth.
const UEVENT_SUBSYSTEMS: [&str; 8] = ["sound", "video4linux", "input", "hidraw", "usb", "block", "net", "bluetooth"];

/// Um uevent do kernel (`add@/devices/...` e depois `CHAVE=valor`, separados por zero) que conta:
/// um aparelho entrou (`add`) ou saiu (`remove`) numa das [`UEVENT_SUBSYSTEMS`]. O resto (o
/// `change` da bateria a cada minuto, o `bind` dos drivers) não.
#[cfg_attr(not(all(target_os = "linux", not(target_os = "android"))), allow(dead_code))]
pub(crate) fn uevent_counts(message: &[u8]) -> bool {
    let mut action = None;
    let mut subsystem = None;
    for field in message.split(|b| *b == 0) {
        if let Some(v) = field.strip_prefix(b"ACTION=") {
            action = Some(v);
        } else if let Some(v) = field.strip_prefix(b"SUBSYSTEM=") {
            subsystem = Some(v);
        }
    }
    matches!(action, Some(b"add" | b"remove")) && subsystem.is_some_and(|s| UEVENT_SUBSYSTEMS.iter().any(|k| k.as_bytes() == s))
}

/// Ouve os uevents do kernel numa thread (o soquete `NETLINK_KOBJECT_UEVENT`, grupo 1: o que o
/// kernel manda, que qualquer processo pode ouvir). Falso se o soquete não abriu (um contêiner
/// sem netlink): o app fica sem o aviso, como antes.
#[cfg(all(target_os = "linux", not(target_os = "android")))]
fn watch_devices_linux() -> bool {
    // SAFETY: o soquete é criado e ligado com a estrutura zerada e preenchida aqui; em caso de
    // erro, fechado.
    let fd = unsafe {
        let fd = libc::socket(libc::AF_NETLINK, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, libc::NETLINK_KOBJECT_UEVENT);
        if fd < 0 {
            return false;
        }
        let mut addr: libc::sockaddr_nl = std::mem::zeroed();
        addr.nl_family = libc::AF_NETLINK as libc::sa_family_t;
        addr.nl_groups = 1;
        if libc::bind(fd, (&raw const addr).cast(), std::mem::size_of::<libc::sockaddr_nl>() as libc::socklen_t) < 0 {
            libc::close(fd);
            return false;
        }
        fd
    };
    let spawned = std::thread::Builder::new().name("aylis-devices".into()).spawn(move || {
        let mut buffer = vec![0u8; 16 * 1024];
        loop {
            // SAFETY: lê no vetor vivo, até o tamanho dele.
            let n = unsafe { libc::recv(fd, buffer.as_mut_ptr().cast(), buffer.len(), 0) };
            if n < 0 {
                match std::io::Error::last_os_error().raw_os_error() {
                    Some(libc::EINTR) => continue,
                    // A fila encheu (uma rajada grande): alguma coisa mudou.
                    Some(libc::ENOBUFS) => {
                        push(SystemEvent::Devices);
                        continue;
                    }
                    _ => break,
                }
            }
            if uevent_counts(&buffer[..n as usize]) {
                push(SystemEvent::Devices);
            }
        }
    });
    if spawned.is_err() {
        // SAFETY: o soquete aberto acima, que nenhuma thread usa.
        unsafe { libc::close(fd) };
        return false;
    }
    true
}

/// Pede à janela `hwnd` os avisos de chegada e saída de todas as classes de interface (o áudio,
/// a câmera, o USB): sem o pedido, só o `DBT_DEVNODES_CHANGED` chega. O pedido sai com a janela.
#[cfg(windows)]
pub(crate) fn watch_devices(hwnd: isize) {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::WindowsAndMessaging::{
        DBT_DEVTYP_DEVICEINTERFACE, DEV_BROADCAST_DEVICEINTERFACE_W, DEVICE_NOTIFY_ALL_INTERFACE_CLASSES, DEVICE_NOTIFY_WINDOW_HANDLE, RegisterDeviceNotificationW,
    };
    let filter = DEV_BROADCAST_DEVICEINTERFACE_W {
        dbcc_size: std::mem::size_of::<DEV_BROADCAST_DEVICEINTERFACE_W>() as u32,
        dbcc_devicetype: DBT_DEVTYP_DEVICEINTERFACE.0,
        ..Default::default()
    };
    // SAFETY: a janela é do app; o filtro vive até o fim da chamada (o sistema copia).
    let _ = unsafe { RegisterDeviceNotificationW(HANDLE(hwnd as *mut _), (&filter as *const DEV_BROADCAST_DEVICEINTERFACE_W).cast(), DEVICE_NOTIFY_WINDOW_HANDLE | DEVICE_NOTIFY_ALL_INTERFACE_CLASSES) };
}

// ---------------------------------------------------------------------------
// Windows

/// O tema dos apps (`AppsUseLightTheme` no registro: 0 é escuro).
#[cfg(windows)]
pub(crate) fn appearance() -> Option<Appearance> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::w;
    let mut value = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: lê um DWORD do registro do usuário para `value`, com o tamanho dele em `size`.
    let found = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    found.is_ok().then_some(if value == 0 { Appearance::Dark } else { Appearance::Light })
}

/// As "Animações no Windows" desligadas (o `SPI_GETCLIENTAREAANIMATION`): movimento reduzido.
#[cfg(windows)]
pub(crate) fn reduced_motion() -> Option<bool> {
    use windows::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW};
    let mut on = windows::core::BOOL::from(true);
    // SAFETY: o `SPI_GETCLIENTAREAANIMATION` escreve um `BOOL` em `on`, que vive até o fim.
    let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    ok.is_ok().then_some(!on.as_bool())
}

/// O "não perturbe": a apresentação, o jogo em tela cheia, o horário silencioso e o "ocupado"
/// (o `SHQueryUserNotificationState`).
#[cfg(windows)]
pub(crate) fn do_not_disturb() -> Option<bool> {
    use windows::Win32::UI::Shell::{QUNS_ACCEPTS_NOTIFICATIONS, QUNS_APP, SHQueryUserNotificationState};
    // SAFETY: a função só devolve o estado de agora.
    let state = unsafe { SHQueryUserNotificationState() }.ok()?;
    Some(state != QUNS_ACCEPTS_NOTIFICATIONS && state != QUNS_APP)
}

/// Há quantos segundos ninguém mexe no computador (o `GetLastInputInfo`).
#[cfg(windows)]
pub(crate) fn idle_seconds() -> Option<f64> {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: `info` tem o `cbSize` certo e vive até o fim; o `GetTickCount` só lê o relógio.
    unsafe {
        if !GetLastInputInfo(&mut info).as_bool() {
            return None;
        }
        Some(f64::from(GetTickCount().wrapping_sub(info.dwTime)) / 1000.0)
    }
}

/// A rede de agora (a conexão com a internet do Windows).
#[cfg(windows)]
pub(crate) fn network() -> Option<NetworkState> {
    use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};
    let Ok(profile) = NetworkInformation::GetInternetConnectionProfile() else { return Some(NetworkState::None) };
    let level = profile.GetNetworkConnectivityLevel().ok()?;
    Some(if level == NetworkConnectivityLevel::InternetAccess {
        NetworkState::Internet
    } else if level == NetworkConnectivityLevel::None {
        NetworkState::None
    } else {
        NetworkState::Local
    })
}

/// O aviso da rede (o `NetworkStatusChanged`, numa thread do sistema): relê e anota.
#[cfg(windows)]
fn watch_network() {
    use windows::Networking::Connectivity::{NetworkInformation, NetworkStatusChangedEventHandler};
    static WATCHING: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    WATCHING.get_or_init(|| {
        let handler = NetworkStatusChangedEventHandler::new(|_| {
            if let Some(n) = network() {
                push(SystemEvent::Network(n));
            }
            Ok(())
        });
        // O registro vale até o app acabar (o token não é desfeito).
        let _ = NetworkInformation::NetworkStatusChanged(&handler);
    });
}

// ---------------------------------------------------------------------------
// Linux: o tema pelo portal (ao abrir); o resto não informa.

#[cfg(all(target_os = "linux", not(target_os = "android")))]
pub(crate) fn appearance() -> Option<Appearance> {
    let connection = zbus::blocking::Connection::session().ok()?;
    let reply = connection
        .call_method(Some("org.freedesktop.portal.Desktop"), "/org/freedesktop/portal/desktop", Some("org.freedesktop.portal.Settings"), "ReadOne", &("org.freedesktop.appearance", "color-scheme"))
        .ok()?;
    let value: zbus::zvariant::OwnedValue = reply.body().deserialize().ok()?;
    let scheme = u32::try_from(value).ok()?;
    // 1: prefere escuro; 2: prefere claro; 0: sem preferência.
    match scheme {
        1 => Some(Appearance::Dark),
        2 => Some(Appearance::Light),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Navegador: o `prefers-color-scheme` e o `prefers-reduced-motion`.

#[cfg(web)]
fn media(query: &str) -> Option<bool> {
    web_sys::window()?.match_media(query).ok().flatten().map(|m| m.matches())
}

#[cfg(web)]
pub(crate) fn appearance() -> Option<Appearance> {
    media("(prefers-color-scheme: dark)").map(|dark| if dark { Appearance::Dark } else { Appearance::Light })
}

#[cfg(web)]
pub(crate) fn reduced_motion() -> Option<bool> {
    media("(prefers-reduced-motion: reduce)")
}

// ---------------------------------------------------------------------------
// Celular: o Android pela `AylisActivity` (o `uiMode`), o iOS pelo UIKit.

#[cfg(target_os = "android")]
pub(crate) fn appearance() -> Option<Appearance> {
    crate::android_device::appearance()
}

#[cfg(target_os = "ios")]
pub(crate) use crate::ios_system::appearance;

#[cfg(target_os = "ios")]
pub(crate) fn reduced_motion() -> Option<bool> {
    Some(crate::ios_system::reduced_motion())
}

// ---------------------------------------------------------------------------
// O que cada sistema não informa.

#[cfg(target_os = "macos")]
pub(crate) fn appearance() -> Option<Appearance> {
    None
}

#[cfg(not(any(windows, web, target_os = "ios")))]
pub(crate) fn reduced_motion() -> Option<bool> {
    None
}

#[cfg(not(windows))]
pub(crate) fn do_not_disturb() -> Option<bool> {
    None
}

#[cfg(not(windows))]
#[allow(dead_code)]
pub(crate) fn idle_seconds() -> Option<f64> {
    None
}

#[cfg(not(windows))]
pub(crate) fn network() -> Option<NetworkState> {
    None
}

#[cfg(not(windows))]
fn watch_network() {}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// O Windows informa o tema, a animação, o "não perturbe", o tempo sem uso e a rede.
    #[test]
    fn windows_reports_the_system_state() {
        assert!(appearance().is_some(), "o tema dos apps");
        assert_eq!(Some(crate::system_appearance()), appearance(), "a pública lê o mesmo");
        assert!(reduced_motion().is_some(), "as animações do Windows");
        assert!(do_not_disturb().is_some(), "o estado das notificações");
        assert!(idle_seconds().is_some_and(|s| s >= 0.0), "o tempo sem uso");
        assert!(network().is_some(), "a rede");
    }

    /// Os avisos de aparelho que contam viram o evento do núcleo (a rajada se junta lá); as
    /// perguntas do sistema, não.
    #[test]
    fn the_device_messages_become_one_kind_of_event() {
        assert!(device_changed(0x0007), "DBT_DEVNODES_CHANGED");
        assert!(device_changed(0x8000), "DBT_DEVICEARRIVAL");
        assert!(device_changed(0x8004), "DBT_DEVICEREMOVECOMPLETE");
        assert!(!device_changed(0x8001), "DBT_DEVICEQUERYREMOVE");
        assert!(!device_changed(0x0018), "DBT_CONFIGCHANGED");
    }

    /// Dormir e voltar viram os eventos do núcleo.
    #[test]
    fn the_power_messages_become_suspend_and_resume() {
        QUEUE.lock().unwrap().clear();
        power(0x0004);
        power(0x0012);
        power(0x000A);
        assert_eq!(*QUEUE.lock().unwrap(), [SystemEvent::Suspend, SystemEvent::Resume]);
        QUEUE.lock().unwrap().clear();
    }
}

/// O uevent vale no Windows e no Linux (a regra não depende do sistema).
#[cfg(test)]
mod uevent_tests {
    use super::uevent_counts;

    #[test]
    fn the_device_uevents_that_count() {
        // Como o kernel manda: `ação@caminho` e os campos, separados por zero.
        let uevent = |action: &str, subsystem: &str| format!("{action}@/devices/x\0ACTION={action}\0DEVPATH=/devices/x\0SUBSYSTEM={subsystem}\0SEQNUM=1\0").into_bytes();
        assert!(uevent_counts(&uevent("add", "sound")), "placa de som entrou");
        assert!(uevent_counts(&uevent("remove", "video4linux")), "câmera saiu");
        assert!(uevent_counts(&uevent("add", "usb")), "USB");
        assert!(!uevent_counts(&uevent("change", "power_supply")), "a bateria a cada minuto");
        assert!(!uevent_counts(&uevent("bind", "usb")), "o driver ligado");
        assert!(!uevent_counts(&uevent("add", "power_supply")), "classe que não conta");
        assert!(!uevent_counts(b"libudev\0garbage"), "mensagem de outro formato");
    }
}

/// O uevent de verdade: o `udevadm trigger` (com sudo sem senha, a VM) faz o kernel reenviar o
/// `add` dos aparelhos de som, e o aviso chega.
#[cfg(all(test, target_os = "linux"))]
mod linux_device_tests {
    #[test]
    #[ignore = "precisa de netlink e de sudo sem senha (as VMs de Linux)"]
    fn a_device_that_comes_in_reaches_the_app() {
        assert!(super::watch_devices_linux(), "o soquete do uevent abriu");
        super::QUEUE.lock().unwrap().clear();
        let status = std::process::Command::new("sudo").args(["-n", "udevadm", "trigger", "--subsystem-match=sound", "--action=add"]).status().expect("o udevadm");
        assert!(status.success(), "o udevadm trigger");
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(5) {
            if super::QUEUE.lock().unwrap().contains(&aylis_core::SystemEvent::Devices) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("o aviso do aparelho não chegou em 5 s");
    }
}
