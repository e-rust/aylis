//! O que o Linux oferece pela sessão do usuário, pelo D-Bus (o mesmo `zbus` do UnifiedPush e do
//! MPRIS):
//!
//! - **manter acordado** (o `keep_awake` dos forms): o portal de inibição
//!   (`org.freedesktop.portal.Inhibit`: o suspender e, com `display`, o ocioso que apaga a tela);
//!   sem ele, para o `system`, o logind (`org.freedesktop.login1.Manager.Inhibit("sleep", ...,
//!   "block")` no barramento do sistema: só o suspender, a tela apaga como sempre) e, para o
//!   `display` ou sem o logind, o `org.freedesktop.ScreenSaver.Inhibit` (o ocioso: a tela e o
//!   suspender por ociosidade juntos). A ordem é a do [`inhibit_routes`]. O pedido vale enquanto
//!   a conexão (ou, no logind, o descritor) viver: fica numa thread própria, que também tira o
//!   pedido do caminho da tela (a chamada espera a resposta da sessão);
//! - **compartilhar** (o `share` do `AppLink`): o Linux não tem uma folha de compartilhar como a
//!   do Windows; os portais mais perto são o `OpenURI` com a escolha do app (`ask`), para um
//!   endereço ou um arquivo, e o `Email` (o programa de e-mail com o texto e os anexos);
//! - **o estado da sessão** (o `on_session_change` do `Screen`): o logind no barramento do
//!   sistema, a sessão gráfica deste processo (`GetSessionByPID`, ou a da tela do usuário),
//!   bloqueada pelo `LockedHint` e
//!   conectada pelo `Active`, seguida pelo `PropertiesChanged` ([`watch_session`]);
//! - **o desligamento** (o `on_session_end`): o `PrepareForShutdown` do logind.

use std::collections::HashMap;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};

use zbus::blocking::Connection;
use zbus::zvariant::{Fd, OwnedFd, OwnedObjectPath, Value};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const SCREENSAVER: &str = "org.freedesktop.ScreenSaver";
const LOGIN1: &str = "org.freedesktop.login1";
const LOGIN1_PATH: &str = "/org/freedesktop/login1";
const LOGIN1_MANAGER: &str = "org.freedesktop.login1.Manager";

// ---------------------------------------------------------------------------
// Manter acordado.

/// Os pedidos de `keep_awake` (0: nada, 1: o sistema, 2: o sistema e a tela) para a thread que
/// segura a inibição.
static KEEP_AWAKE: OnceLock<Mutex<Sender<u8>>> = OnceLock::new();

/// O `keep_awake` dos forms abertos (0: nada, 1: o sistema, 2: o sistema e a tela). Quem chama
/// só pede quando o nível muda.
pub(crate) fn keep_awake(level: u8) {
    let sender = KEEP_AWAKE.get_or_init(|| {
        let (tx, rx) = channel::<u8>();
        let _ = std::thread::Builder::new().name("aylis-keep-awake".into()).spawn(move || {
            let mut inhibitor = Inhibitor::default();
            while let Ok(level) = rx.recv() {
                // Vários pedidos seguidos: só o último vale.
                let level = rx.try_iter().last().unwrap_or(level);
                inhibitor.apply(level);
            }
        });
        Mutex::new(tx)
    });
    if let Ok(sender) = sender.lock() {
        let _ = sender.send(level);
    }
}

/// Por onde o pedido de manter acordado vai.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InhibitRoute {
    /// O portal de inibição (o suspender e, com `display`, o ocioso).
    Portal,
    /// O logind no barramento do sistema: só o suspender (`sleep`, `block`).
    Logind,
    /// O `org.freedesktop.ScreenSaver`: o ocioso (a tela e o suspender por ociosidade).
    ScreenSaver,
}

/// Os caminhos do `level` (0: nada, 1: o sistema, 2: o sistema e a tela), na ordem de tentar:
/// o portal sempre primeiro (faz exatamente o pedido); sem ele, o `system` vai ao logind, que
/// não segura a tela, e só então ao `ScreenSaver` (que segura a tela também: mais que o pedido,
/// melhor que nada); o `display` vai ao `ScreenSaver` e, sem ele, ao logind (ao menos o
/// suspender).
pub(crate) fn inhibit_routes(level: u8) -> &'static [InhibitRoute] {
    use InhibitRoute::*;
    match level {
        0 => &[],
        1 => &[Portal, Logind, ScreenSaver],
        _ => &[Portal, ScreenSaver, Logind],
    }
}

/// O pedido de inibição que a sessão aceitou.
enum Held {
    /// O `Request` do portal (sai com o `Close` dele).
    Portal(OwnedObjectPath),
    /// O descritor que o logind devolveu: a inibição vale enquanto ele estiver aberto (sai ao
    /// fechar, solto).
    Logind(OwnedFd),
    /// O cookie do `ScreenSaver`, no caminho que respondeu (sai com o `UnInhibit`).
    ScreenSaver(&'static str, u32),
}

/// As conexões com a sessão e com o sistema e o pedido de agora (a inibição cai com a conexão).
#[derive(Default)]
struct Inhibitor {
    conn: Option<Connection>,
    /// O barramento do sistema, só para o logind (aberto na primeira vez que precisa).
    system: Option<Connection>,
    held: Option<Held>,
}

impl Inhibitor {
    /// Troca o pedido pelo do `level`: o novo entra antes de o anterior sair (sem um instante
    /// sem inibição entre os dois).
    fn apply(&mut self, level: u8) {
        let previous = self.held.take();
        for &route in inhibit_routes(level) {
            self.held = self.try_route(route, level);
            if self.held.is_some() {
                break;
            }
        }
        if level > 0 && self.held.is_none() {
            aylis_core::stderr_line!("aylis: keep_awake: a sessão não aceitou o pedido (sem o portal de inibição, o logind nem o org.freedesktop.ScreenSaver)");
        }
        if let Some(previous) = previous {
            self.release(previous);
        }
    }

    fn try_route(&mut self, route: InhibitRoute, level: u8) -> Option<Held> {
        match route {
            InhibitRoute::Portal => portal_inhibit(self.session()?, level).map(Held::Portal),
            InhibitRoute::ScreenSaver => screensaver_inhibit(self.session()?).map(|(path, cookie)| Held::ScreenSaver(path, cookie)),
            InhibitRoute::Logind => {
                if self.system.is_none() {
                    self.system = Connection::system().ok();
                }
                logind_inhibit(self.system.as_ref()?).map(Held::Logind)
            }
        }
    }

    /// A conexão com a sessão (aberta na primeira vez que precisa).
    fn session(&mut self) -> Option<&Connection> {
        if self.conn.is_none() {
            self.conn = Connection::session().ok();
        }
        self.conn.as_ref()
    }

    fn release(&self, held: Held) {
        match held {
            // Fechar o descritor solta o logind (não precisa da conexão).
            Held::Logind(fd) => drop(fd),
            other => {
                if let Some(conn) = self.conn.as_ref() {
                    release(conn, other);
                }
            }
        }
    }
}

/// O texto que a sessão mostra ao lado do pedido (o GNOME e o KDE listam quem impede a
/// suspensão).
fn inhibit_reason() -> String {
    aylis_core::messages::t("O app pediu para o computador ficar acordado.")
}

/// O portal de inibição: 4 é o suspender; 8, o ocioso (a tela apagar, a proteção de tela).
fn portal_inhibit(conn: &Connection, level: u8) -> Option<OwnedObjectPath> {
    let flags: u32 = if level >= 2 { 4 | 8 } else { 4 };
    let mut options: HashMap<&str, Value> = HashMap::new();
    options.insert("reason", Value::from(inhibit_reason()));
    let reply = conn.call_method(Some(PORTAL), PORTAL_PATH, Some("org.freedesktop.portal.Inhibit"), "Inhibit", &("", flags, options)).ok()?;
    reply.body().deserialize::<OwnedObjectPath>().ok()
}

/// O `org.freedesktop.ScreenSaver` (os ambientes sem o portal; o caminho antigo `/ScreenSaver`
/// também). Inibe o ocioso: a tela não apaga e o suspender por ociosidade não vem (mais que o
/// `system` pede, que é o que há sem o portal).
fn screensaver_inhibit(conn: &Connection) -> Option<(&'static str, u32)> {
    let app = inhibit_who();
    let reason = inhibit_reason();
    for path in ["/org/freedesktop/ScreenSaver", "/ScreenSaver"] {
        let Ok(reply) = conn.call_method(Some(SCREENSAVER), path, Some(SCREENSAVER), "Inhibit", &(app.as_str(), reason.as_str())) else { continue };
        if let Ok(cookie) = reply.body().deserialize::<u32>() {
            return Some((path, cookie));
        }
    }
    None
}

/// O nome do app no pedido (o `systemd-inhibit --list` e a sessão mostram).
fn inhibit_who() -> String {
    std::env::current_exe().ok().and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned())).unwrap_or_else(|| "aylis".into())
}

/// O logind (`systemd-logind`, ou o `elogind`): `Inhibit("sleep", quem, por quê, "block")`
/// devolve um descritor, e o suspender fica bloqueado enquanto ele estiver aberto. Um usuário
/// na sessão ativa pode pedir sem senha (a regra padrão do polkit para o `block` do `sleep`).
fn logind_inhibit(system: &Connection) -> Option<OwnedFd> {
    let (who, why) = (inhibit_who(), inhibit_reason());
    let reply = system.call_method(Some(LOGIN1), LOGIN1_PATH, Some(LOGIN1_MANAGER), "Inhibit", &("sleep", who.as_str(), why.as_str(), "block")).ok()?;
    // O `OwnedFd` é uma cópia do descritor (o da mensagem fecha com ela).
    reply.body().deserialize::<OwnedFd>().ok()
}

fn release(conn: &Connection, held: Held) {
    match held {
        Held::Portal(handle) => {
            let _ = conn.call_method(Some(PORTAL), handle.as_str(), Some("org.freedesktop.portal.Request"), "Close", &());
        }
        Held::ScreenSaver(path, cookie) => {
            let _ = conn.call_method(Some(SCREENSAVER), path, Some(SCREENSAVER), "UnInhibit", &(cookie,));
        }
        Held::Logind(fd) => drop(fd),
    }
}

// ---------------------------------------------------------------------------
// Compartilhar.

/// Como o texto e os arquivos vão para o portal (separado para o teste).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ShareRoute {
    /// Só um endereço: o `OpenURI` com a escolha do app.
    Uri(String),
    /// Só um arquivo: o `OpenFile` com a escolha do app.
    File(String),
    /// O resto (texto, vários arquivos, texto com arquivos): o `Email`.
    Email,
}

/// O caminho do pedido: um endereço sozinho (`https://...`, `mailto:...`) vai para o app que o
/// usuário escolher; um arquivo sozinho, idem; o resto, para o e-mail.
pub(crate) fn share_route(text: &str, files: &[String]) -> ShareRoute {
    let text = text.trim();
    match files {
        [] if is_uri(text) => ShareRoute::Uri(text.to_string()),
        [file] if text.is_empty() => ShareRoute::File(file.clone()),
        _ => ShareRoute::Email,
    }
}

/// Um endereço só (sem espaço nem quebra de linha), com esquema.
fn is_uri(text: &str) -> bool {
    let Some((scheme, rest)) = text.split_once(':') else { return false };
    !rest.is_empty()
        && !text.chars().any(char::is_whitespace)
        && scheme.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// O `share` do `AppLink` no Linux, pelos portais (veja o começo do arquivo). A chamada volta
/// quando o portal aceitou o pedido; o que o usuário faz no diálogo não volta.
pub(crate) fn share(text: &str, files: &[String]) -> Result<(), String> {
    if text.trim().is_empty() && files.is_empty() {
        return Err(aylis_core::messages::t("nada para compartilhar"));
    }
    // Os arquivos têm de existir (o portal recebe o arquivo aberto).
    if let Some(missing) = files.iter().find(|f| !std::path::Path::new(f).is_file()) {
        return Err(format!("{missing}: {}", aylis_core::messages::t("arquivo não encontrado")));
    }
    let conn = Connection::session().map_err(|e| format!("D-Bus: {e}"))?;
    let ask = || {
        let mut options: HashMap<&str, Value> = HashMap::new();
        options.insert("ask", Value::from(true));
        options
    };
    let failed = |e: zbus::Error| format!("{}: {e}", aylis_core::messages::t("o portal de compartilhar recusou o pedido"));
    match share_route(text, files) {
        ShareRoute::Uri(uri) => conn.call_method(Some(PORTAL), PORTAL_PATH, Some("org.freedesktop.portal.OpenURI"), "OpenURI", &("", uri.as_str(), ask())).map(|_| ()).map_err(failed),
        ShareRoute::File(path) => {
            let file = std::fs::File::open(&path).map_err(|e| format!("{path}: {e}"))?;
            conn.call_method(Some(PORTAL), PORTAL_PATH, Some("org.freedesktop.portal.OpenURI"), "OpenFile", &("", Fd::from(&file), ask())).map(|_| ()).map_err(failed)
        }
        ShareRoute::Email => {
            let opened = files.iter().map(|f| std::fs::File::open(f).map_err(|e| format!("{f}: {e}"))).collect::<Result<Vec<_>, _>>()?;
            let mut options: HashMap<&str, Value> = HashMap::new();
            if !text.trim().is_empty() {
                options.insert("body", Value::from(text.to_string()));
            }
            if !opened.is_empty() {
                let fds: Vec<Fd> = opened.iter().map(Fd::from).collect();
                options.insert("attachment_fds", Value::from(fds));
            }
            let sent = conn.call_method(Some(PORTAL), PORTAL_PATH, Some("org.freedesktop.portal.Email"), "ComposeEmail", &("", options));
            match sent {
                Ok(_) => Ok(()),
                // Sem o portal de e-mail, o texto sozinho ainda vai pelo `mailto:` (o programa de
                // e-mail padrão).
                Err(_) if files.is_empty() => {
                    let uri = format!("mailto:?body={}", percent_encode(text.trim()));
                    conn.call_method(Some(PORTAL), PORTAL_PATH, Some("org.freedesktop.portal.OpenURI"), "OpenURI", &("", uri.as_str(), HashMap::<&str, Value>::new())).map(|_| ()).map_err(failed)
                }
                Err(e) => Err(failed(e)),
            }
        }
    }
}

/// O texto num endereço (`mailto:?body=`): fica o que não precisa de escape (RFC 3986).
fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// O fim da sessão.

/// Quanto o desligamento espera o `on_session_end` (o logind dá até o `InhibitDelayMaxSec`,
/// 5 s por padrão).
const SHUTDOWN_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// O desligamento pelo logind: o app segura o desligamento com um pedido `delay` (o descritor do
/// `Inhibit("shutdown", ..., "delay")`) e, quando o `PrepareForShutdown(true)` chega, roda o
/// `on_session_end` na thread da tela ([`aylis_core::Ui::session_end`]) e solta o pedido (ou
/// depois do prazo). Cancelado (o `PrepareForShutdown(false)`), pede de novo. Numa thread
/// própria, parada esperando o sinal (sem intervalo). Sem o logind (um contêiner, sem o
/// barramento do sistema), não dispara. O `on_session_ending` não existe aqui: o logind não
/// pergunta (só o pedido `block`, fixo, seguraria; a decisão dinâmica não cabe).
pub(crate) fn watch_shutdown(poster: aylis_core::Poster) {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    let _ = std::thread::Builder::new().name("aylis-shutdown".into()).spawn(move || {
        let Ok(system) = Connection::system() else { return };
        let Ok(proxy) = zbus::blocking::Proxy::new(&system, LOGIN1, LOGIN1_PATH, LOGIN1_MANAGER) else { return };
        let Ok(signals) = proxy.receive_signal("PrepareForShutdown") else { return };
        let mut delay = shutdown_delay(&system);
        for message in signals {
            let Ok(starting) = message.body().deserialize::<bool>() else { continue };
            if !starting {
                // Cancelado: o pedido para o próximo.
                if delay.is_none() {
                    delay = shutdown_delay(&system);
                }
                continue;
            }
            let (done, wait) = channel::<()>();
            poster.post(move |ui| {
                ui.session_end();
                let _ = done.send(());
            });
            let _ = wait.recv_timeout(SHUTDOWN_WAIT);
            drop(delay.take());
        }
    });
}

// ---------------------------------------------------------------------------
// O estado da sessão (o `on_session_change` do `Screen`).

const LOGIN1_SESSION: &str = "org.freedesktop.login1.Session";

/// O último estado lido da sessão: bloqueada e conectada (`None`: sem o logind, ou o processo
/// fora de uma sessão dele).
static SESSION_STATE: Mutex<Option<(bool, bool)>> = Mutex::new(None);

/// A sessão do usuário agora, como a última leitura do logind a viu (o
/// [`watch_session`] mantém em dia).
pub(crate) fn session_state() -> Option<(bool, bool)> {
    *SESSION_STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// O estado de uma sessão do logind: bloqueada pelo `LockedHint` (o que a tela de bloqueio do
/// GNOME, do KDE e do `loginctl lock-session` põem) e conectada pelo `Active` (a sessão é a que
/// está na tela: trocar de usuário a desliga, como a sessão remota que sai no Windows).
fn read_session(system: &Connection, path: &str) -> Option<(bool, bool)> {
    let proxy = zbus::blocking::Proxy::new(system, LOGIN1, path.to_string(), LOGIN1_SESSION).ok()?;
    let locked = proxy.get_property::<bool>("LockedHint").ok()?;
    let active = proxy.get_property::<bool>("Active").ok()?;
    Some((locked, active))
}

/// A sessão do logind deste processo: a do pid, se é gráfica; senão (um app aberto pelo SSH com
/// o `DISPLAY`, ou por um serviço do usuário), a sessão na tela do usuário (o `Display` dele).
fn session_path(system: &Connection) -> Option<String> {
    let manager = |method: &str| {
        system
            .call_method(Some(LOGIN1), LOGIN1_PATH, Some(LOGIN1_MANAGER), method, &(std::process::id(),))
            .ok()
            .and_then(|reply| reply.body().deserialize::<OwnedObjectPath>().ok())
            .map(|p| p.to_string())
    };
    let graphical = |path: &str| {
        zbus::blocking::Proxy::new(system, LOGIN1, path.to_string(), LOGIN1_SESSION)
            .ok()
            .and_then(|p| p.get_property::<String>("Type").ok())
            .is_some_and(|t| matches!(t.as_str(), "x11" | "wayland" | "mir"))
    };
    let by_pid = manager("GetSessionByPID");
    if let Some(path) = by_pid.as_deref().filter(|p| graphical(p)) {
        return Some(path.to_string());
    }
    let display = manager("GetUserByPID").and_then(|user| {
        let proxy = zbus::blocking::Proxy::new(system, LOGIN1, user, "org.freedesktop.login1.User").ok()?;
        let (_, path) = proxy.get_property::<(String, OwnedObjectPath)>("Display").ok()?;
        // Sem sessão na tela, o logind dá o caminho `/`.
        (path.as_str() != "/").then(|| path.to_string())
    });
    display.or(by_pid)
}

/// Lê o estado da sessão e segue o `PropertiesChanged` dela numa thread: cada mudança vai ao
/// `Ui` (o `on_session_change` do `Screen`). Sem o logind, nada (o estado fica `None`, como
/// antes).
pub(crate) fn watch_session(poster: aylis_core::Poster) {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    let _ = std::thread::Builder::new().name("aylis-session".into()).spawn(move || {
        let Ok(system) = Connection::system() else { return };
        let Some(path) = session_path(&system) else { return };
        let Ok(properties) = zbus::blocking::Proxy::new(&system, LOGIN1, path.clone(), "org.freedesktop.DBus.Properties") else { return };
        // Assinado antes de ler: uma mudança entre a leitura e a assinatura não se perde.
        let Ok(signals) = properties.receive_signal("PropertiesChanged") else { return };
        let publish = |state: (bool, bool)| {
            let mut last = SESSION_STATE.lock().unwrap_or_else(|e| e.into_inner());
            if *last != Some(state) {
                *last = Some(state);
                poster.post(move |ui| ui.set_system_session(state.0, state.1));
            }
        };
        if let Some(state) = read_session(&system, &path) {
            publish(state);
        }
        for _ in signals {
            // O sinal traz só o que mudou (e às vezes só o nome): o estado é relido inteiro.
            if let Some(state) = read_session(&system, &path) {
                publish(state);
            }
        }
    });
}

/// O pedido `delay` do desligamento (o descritor; fechar solta).
fn shutdown_delay(system: &Connection) -> Option<OwnedFd> {
    let who = inhibit_who();
    let why = aylis_core::messages::t("O app grava o que falta antes de desligar.");
    let reply = system.call_method(Some(LOGIN1), LOGIN1_PATH, Some(LOGIN1_MANAGER), "Inhibit", &("shutdown", who.as_str(), why.as_str(), "delay")).ok()?;
    reply.body().deserialize::<OwnedFd>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O bloqueio da sessão na tela chega pelo logind: `loginctl lock-session` faz o bloqueador
    /// pôr o `LockedHint`, e o `PropertiesChanged` avisa. Precisa de uma sessão gráfica aberta
    /// (as VMs de Linux; pelo SSH a sessão do processo não é a da tela, e a da tela é achada pelo
    /// usuário).
    #[test]
    #[ignore = "precisa de uma sessão gráfica com bloqueador (as VMs de Linux)"]
    fn the_lock_of_the_session_on_screen_arrives() {
        let system = Connection::system().expect("o barramento do sistema");
        let path = session_path(&system).expect("a sessão gráfica do usuário");
        let (locked, active) = read_session(&system, &path).expect("o estado da sessão");
        assert!(active && !locked, "a sessão na tela, desbloqueada, no começo");
        let properties = zbus::blocking::Proxy::new(&system, LOGIN1, path.clone(), "org.freedesktop.DBus.Properties").unwrap();
        let signals = properties.receive_signal("PropertiesChanged").unwrap();
        let id = path.rsplit('/').next().unwrap().to_string();
        let lock = std::process::Command::new("loginctl").args(["lock-session", &id]).status().expect("o loginctl");
        assert!(lock.success());
        // O aviso chega numa thread (o iterador espera): até 10 s pelo bloqueio.
        let (tx, rx) = channel();
        let (thread_system, thread_path) = (system.clone(), path.clone());
        std::thread::spawn(move || {
            for _ in signals {
                if read_session(&thread_system, &thread_path).is_some_and(|s| s.0) {
                    let _ = tx.send(());
                    return;
                }
            }
        });
        let arrived = rx.recv_timeout(std::time::Duration::from_secs(10)).is_ok();
        let _ = std::process::Command::new("loginctl").args(["unlock-session", &id]).status();
        assert!(arrived, "o LockedHint não chegou em 10 s");
    }

    #[test]
    fn the_share_goes_by_the_closest_portal() {
        assert_eq!(share_route(" https://aylis.dev/x?a=1 ", &[]), ShareRoute::Uri("https://aylis.dev/x?a=1".into()));
        assert_eq!(share_route("mailto:a@b.c", &[]), ShareRoute::Uri("mailto:a@b.c".into()));
        assert_eq!(share_route("", &["/tmp/a.pdf".into()]), ShareRoute::File("/tmp/a.pdf".into()));
        // Texto que não é só um endereço, vários arquivos, texto com arquivo: o e-mail.
        assert_eq!(share_route("veja https://aylis.dev", &[]), ShareRoute::Email);
        assert_eq!(share_route("Pedido 42", &[]), ShareRoute::Email);
        assert_eq!(share_route("", &["/tmp/a".into(), "/tmp/b".into()]), ShareRoute::Email);
        assert_eq!(share_route("https://aylis.dev", &["/tmp/a".into()]), ShareRoute::Email);
        assert_eq!(share_route("C:", &[]), ShareRoute::Email);
    }

    #[test]
    fn keep_awake_tries_the_portal_then_logind_for_system_and_the_screensaver_for_display() {
        use InhibitRoute::*;
        assert!(inhibit_routes(0).is_empty(), "nada a segurar");
        // `system`: sem o portal, o logind (só o suspender; a tela apaga) antes do ScreenSaver.
        assert_eq!(inhibit_routes(1), [Portal, Logind, ScreenSaver]);
        // `display`: o ScreenSaver segura a tela; sem ele, ao menos o suspender pelo logind.
        assert_eq!(inhibit_routes(2), [Portal, ScreenSaver, Logind]);
        assert_eq!(inhibit_routes(7), inhibit_routes(2));
        // O primeiro que a sessão aceita é o que vale (como no `Inhibitor::apply`).
        let first = |level: u8, works: &[InhibitRoute]| inhibit_routes(level).iter().copied().find(|r| works.contains(r));
        assert_eq!(first(1, &[Logind, ScreenSaver]), Some(Logind), "sem o portal, o system não apaga a tela");
        assert_eq!(first(1, &[ScreenSaver]), Some(ScreenSaver), "sem o logind (um contêiner), o ScreenSaver");
        assert_eq!(first(2, &[Logind, ScreenSaver]), Some(ScreenSaver));
        assert_eq!(first(2, &[Logind]), Some(Logind));
        assert_eq!(first(1, &[Portal, Logind]), Some(Portal));
        assert_eq!(first(1, &[]), None);
    }

    #[test]
    fn the_mail_body_is_escaped() {
        assert_eq!(percent_encode("Olá, mundo & cia\n2"), "Ol%C3%A1%2C%20mundo%20%26%20cia%0A2");
    }

    /// O pedido ao portal de verdade (precisa da sessão D-Bus): o nível sobe, troca e sai sem
    /// travar a tela. Só confere que a thread recebe e que nada cai; o efeito se vê no
    /// `gnome-session-inhibit --list` (ou `systemd-inhibit --list`, pelo portal).
    #[test]
    fn keep_awake_requests_do_not_block() {
        let started = std::time::Instant::now();
        keep_awake(2);
        keep_awake(1);
        keep_awake(0);
        assert!(started.elapsed() < std::time::Duration::from_millis(200), "o pedido vai para a thread");
    }
}
