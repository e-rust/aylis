//! Os projetos de serviço (`kind: service`): o console ([`crate::console`]) com o ciclo de
//! serviço do sistema, avisado pelo componente `ServiceEvents` do DataModule (`on_start`,
//! `on_stop`, `on_pause`, `on_continue` e, no Windows, o `on_session_change`).
//!
//! ```ignore
//! fn main() -> Result<(), aylis::Error> {
//!     aylis::service::run(meu_servico::app)
//! }
//! ```
//!
//! O mesmo executável:
//!
//! - **sem argumentos** roda como console (o Executar da IDE, para depurar): `on_start` ao
//!   começar e `on_stop` com Ctrl+C (ou o `SIGTERM`); no Linux e no macOS é assim que o systemd e
//!   o launchd o rodam;
//! - **`--service`** (Windows): o serviço de verdade, iniciado pelo SCM (é o que o `--install`
//!   registra);
//! - **`--install`** registra o serviço no sistema com o nome, o nome mostrado, a descrição e o
//!   início do `service` do projeto (precisa de administrador: no Windows o `sc create`; no Linux
//!   a unidade em `/etc/systemd/system` e o `systemctl enable`; no macOS o `.plist` em
//!   `/Library/LaunchDaemons` e o `launchctl`); **`--uninstall`** para e tira. No Linux, com o
//!   `scope: user` do projeto, o serviço é do usuário que o registra, sem o root: a unidade em
//!   `~/.config/systemd/user` e o `systemctl --user`.
//!
//! O programa termina depois do `on_stop` (o laço não acaba sozinho, como o console). Se ele
//! fechar por conta própria (`ui.request_close()`), o `on_stop` roda também, uma vez só.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use aylis_core::{ComponentId, EventArgs, Poster, Ui};
use aylis_platform_console::{ControlFn, ServiceControl};

use crate::{Application, Error};

/// Roda o serviço: `app` cria o programa (o `app()` gerado). Veja o [módulo](crate::service).
pub fn run(app: fn() -> Result<Application, Error>) -> Result<(), Error> {
    run_with(app, app)
}

/// O [`run`] com o que cria o programa para registrar (`project`: só lê o projeto) e para rodar
/// (`serving`).
fn run_with(project: fn() -> Result<Application, Error>, serving: impl Fn() -> Result<Application, Error> + Send + 'static) -> Result<(), Error> {
    let app = project;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    if has("--install") {
        let app = app()?;
        let exe = std::env::current_exe()?;
        println!("{}", install(&app.project, &exe)?);
        return Ok(());
    }
    if has("--uninstall") {
        let app = app()?;
        println!("{}", uninstall(&app.project)?);
        return Ok(());
    }
    #[cfg(windows)]
    if has("--service") {
        return run_windows(serving);
    }
    run_foreground(serving)
}

/// Os `ServiceEvents` do programa.
fn service_events(ui: &Ui) -> Vec<ComponentId> {
    ui.components().filter(|&c| ui.class_name(c) == Some("ServiceEvents")).collect()
}

/// Algum `ServiceEvents` aceita pausar.
fn allows_pause(ui: &Ui) -> bool {
    service_events(ui).into_iter().any(|c| ui.get_prop(c, "allow_pause").ok().and_then(|v| v.to_bool().ok()).unwrap_or(false))
}

fn fire_all(ui: &mut Ui, event: &str) {
    for c in service_events(ui) {
        ui.fire(c, event, &EventArgs::None);
    }
    ui.process_events();
}

/// O que o serviço informa ao sistema (só o SCM do Windows ouve; no console, nada).
#[derive(Clone, Copy, Default)]
struct Status {
    #[cfg(windows)]
    scm: Option<aylis_platform_console::ServiceStatus>,
}

impl Status {
    fn running(&self, _allow_pause: bool) {
        #[cfg(windows)]
        if let Some(s) = self.scm {
            s.running(_allow_pause);
        }
    }

    fn paused(&self, _allow_pause: bool) {
        #[cfg(windows)]
        if let Some(s) = self.scm {
            s.paused(_allow_pause);
        }
    }

    fn stopping(&self) {
        #[cfg(windows)]
        if let Some(s) = self.scm {
            s.stopping();
        }
    }

    /// Só o serviço do Windows informa o fim (o systemd e o launchd veem o processo sair).
    #[cfg(windows)]
    fn stopped(&self, code: u32) {
        if let Some(s) = self.scm {
            s.stopped(code);
        }
    }
}

thread_local! {
    /// O estado a informar ao sistema, na thread do programa (o SCM no Windows).
    static STATUS: std::cell::Cell<Status> = std::cell::Cell::new(Status::default());
    /// O `on_stop` já rodou (parar duas vezes, o Ctrl+C e o `stop`, roda uma vez só).
    static STOPPED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// O serviço pede para parar (um erro que não deixa continuar, o fim do trabalho): o `on_stop`
/// roda e o programa termina, como no pedido do sistema. Vale também no console.
pub fn stop(ui: &mut Ui) {
    ui.poster().post(|ui| control(ui, ServiceControl::Stop));
}

/// Um pedido do sistema, na thread do programa.
fn control(ui: &mut Ui, request: ServiceControl) {
    // Parar duas vezes (o Ctrl+C e o `stop`) roda o `on_stop` uma vez só.
    if STOPPED.with(|s| s.get()) || ui.close_requested() {
        return;
    }
    let status = STATUS.with(|s| s.get());
    let allow_pause = allows_pause(ui);
    match request {
        ServiceControl::Stop => {
            stop_now(ui, status);
            ui.request_close();
        }
        ServiceControl::Pause if allow_pause => {
            fire_all(ui, "on_pause");
            status.paused(allow_pause);
        }
        ServiceControl::Session(change, session) => {
            let args = EventArgs::Text(serde_json::json!({ "change": change.name(), "session": session, "user": aylis_platform_console::session_user(session) }).to_string());
            for c in service_events(ui) {
                ui.fire(c, "on_session_change", &args);
            }
            ui.process_events();
        }
        ServiceControl::Continue if allow_pause => {
            fire_all(ui, "on_continue");
            status.running(allow_pause);
        }
        _ => {}
    }
}

/// O `on_stop`, uma vez só.
fn stop_now(ui: &mut Ui, status: Status) {
    if STOPPED.with(|s| s.replace(true)) {
        return;
    }
    status.stopping();
    fire_all(ui, "on_stop");
}

/// Liga os pedidos que chegam de outra thread ao programa: antes de ele existir, só anota o de
/// parar (vale quando ele ficar pronto).
#[derive(Clone, Default)]
struct Router {
    poster: Arc<Mutex<Option<Poster>>>,
    early_stop: Arc<AtomicBool>,
}

impl Router {
    fn control_fn(&self) -> ControlFn {
        let r = self.clone();
        Arc::new(move |request| {
            let target = r.poster.lock().ok().and_then(|p| p.clone());
            match target {
                Some(poster) => poster.post(move |ui| control(ui, request)),
                None if request == ServiceControl::Stop => r.early_stop.store(true, Ordering::SeqCst),
                None => {}
            }
        })
    }

    fn ready(&self, ui: &Ui) {
        if let Ok(mut p) = self.poster.lock() {
            *p = Some(ui.poster());
        }
        if self.early_stop.load(Ordering::SeqCst) {
            ui.poster().post(|ui| control(ui, ServiceControl::Stop));
        }
    }
}

/// Cria o programa, dispara o `on_start` e roda o laço até o `on_stop`. Devolve o código de
/// saída (0, ou 1 quando o `on_start` recusou).
fn serve(app: Application, router: &Router, status: Status) -> u32 {
    let mut ui = app.into_console();
    serve_ui(&mut ui, router, status)
}

/// O [`serve`] num `Ui` já montado (os DataModules do início criados).
fn serve_ui(ui: &mut Ui, router: &Router, status: Status) -> u32 {
    STATUS.with(|s| s.set(status));
    STOPPED.with(|s| s.set(false));
    crate::console::mark_console();
    let errors = crate::console::errors_to_stderr(ui);
    let before = errors.get();
    fire_all(ui, "on_start");
    if errors.get() > before {
        aylis_core::stderr_line!("o on_start recusou: o serviço não começa");
        ui.fire_terminate();
        return 1;
    }
    status.running(allows_pause(ui));
    router.ready(ui);
    crate::console::run_loop(ui, false);
    // Fechou por conta própria (o `request_close`): o `on_stop` também.
    stop_now(ui, status);
    ui.process_events();
    ui.fire_terminate();
    0
}

/// Como console (o Executar da IDE) ou como o systemd e o launchd rodam: o pedido de parar é o
/// Ctrl+C ou o `SIGTERM`.
fn run_foreground(app: impl Fn() -> Result<Application, Error>) -> Result<(), Error> {
    let router = Router::default();
    // Antes de criar o programa: no Unix, as threads dele herdam o bloqueio dos sinais.
    aylis_platform_console::on_stop_request(router.control_fn());
    match serve(app()?, &router, Status::default()) {
        0 => Ok(()),
        code => Err(format!("o serviço terminou com o código {code}").into()),
    }
}

/// O serviço do Windows: o SCM chama o `ServiceMain` numa thread dele, que cria o programa e
/// roda o laço até o pedido de parar.
#[cfg(windows)]
fn run_windows(app: impl Fn() -> Result<Application, Error> + Send + 'static) -> Result<(), Error> {
    aylis_platform_console::run_windows_service(move |scm, set_control| {
        // O stderr de um serviço não vai a lugar nenhum: os erros vão para o Log de Eventos.
        aylis_core::set_line_sink(aylis_platform_console::event_log::write);
        aylis_platform_console::event_log::log_panics();
        let router = Router::default();
        set_control(router.control_fn());
        let status = Status { scm: Some(scm) };
        let code = match app() {
            Ok(app) => serve(app, &router, status),
            Err(e) => {
                aylis_core::stderr_line!("o serviço não começou: {e}");
                1
            }
        };
        status.stopped(code);
    })
    .map_err(Into::into)
}

/// Registra o serviço no sistema (o `--install`). Devolve o que fez.
pub fn install(project: &aylis_project::Project, exe: &std::path::Path) -> Result<String, Error> {
    let name = project.service_name();
    if !aylis_project::valid_service_name(&name) {
        return Err(format!("'{name}' não serve como nome de serviço (letras, números, '-', '_' e '.')").into());
    }
    install_on_system(project, &name, exe)
}

/// Para e tira o serviço do sistema (o `--uninstall`).
pub fn uninstall(project: &aylis_project::Project) -> Result<String, Error> {
    let name = project.service_name();
    if !aylis_project::valid_service_name(&name) {
        return Err(format!("'{name}' não serve como nome de serviço").into());
    }
    uninstall_on_system(project, &name)
}

/// Roda um programa do sistema com os argumentos separados (sem shell) e devolve o erro com a
/// saída dele.
#[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
fn system(program: &str, args: &[&str]) -> Result<(), Error> {
    let out = std::process::Command::new(program).args(args).output().map_err(|e| format!("não consegui rodar {program}: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    Err(format!("{program} {} falhou: {}", args.join(" "), text.trim()).into())
}

#[cfg(windows)]
fn install_on_system(project: &aylis_project::Project, name: &str, exe: &std::path::Path) -> Result<String, Error> {
    let start = match project.service.start {
        aylis_project::ServiceStart::Auto => "auto",
        aylis_project::ServiceStart::Manual => "demand",
    };
    let bin = format!("\"{}\" --service", exe.display());
    system("sc.exe", &["create", name, "binPath=", &bin, "start=", start, "DisplayName=", project.service_display_name()])?;
    // Sem o registro, os erros são gravados do mesmo jeito, só que com um aviso do Visualizador
    // antes do texto.
    let _ = aylis_platform_console::event_log::register(name);
    if !project.service.description.trim().is_empty() {
        system("sc.exe", &["description", name, project.service.description.trim()])?;
    }
    // Com início automático, já começa (como o `enable --now` do systemd; os instaladores contam
    // com isso).
    if project.service.start == aylis_project::ServiceStart::Auto {
        system("sc.exe", &["start", name])?;
        return Ok(format!("serviço '{name}' registrado e iniciado"));
    }
    Ok(format!("serviço '{name}' registrado ({start}); para começar: sc start {name}"))
}

#[cfg(windows)]
fn uninstall_on_system(_project: &aylis_project::Project, name: &str) -> Result<String, Error> {
    // Parado ou não, segue para tirar.
    let _ = system("sc.exe", &["stop", name]);
    system("sc.exe", &["delete", name])?;
    aylis_platform_console::event_log::unregister(name);
    Ok(format!("serviço '{name}' removido"))
}

/// Onde fica a unidade do systemd, e os argumentos do `systemctl` antes do comando.
#[cfg(all(target_os = "linux", not(target_os = "android")))]
fn systemd_place(project: &aylis_project::Project) -> Result<(std::path::PathBuf, &'static [&'static str]), Error> {
    if project.service.scope == aylis_project::ServiceScope::System {
        return Ok(("/etc/systemd/system".into(), &[]));
    }
    if std::env::var_os("SUDO_USER").is_some() {
        return Err("este serviço é do usuário, e não do computador: rode sem o sudo".into());
    }
    let absolute = |name: &str| std::env::var_os(name).map(std::path::PathBuf::from).filter(|p| p.is_absolute());
    let config = absolute("XDG_CONFIG_HOME").or_else(|| absolute("HOME").map(|h| h.join(".config"))).ok_or("não achei a pasta do usuário (o HOME)")?;
    Ok((config.join("systemd/user"), &["--user"]))
}

#[cfg(all(target_os = "linux", not(target_os = "android")))]
fn systemctl(scope: &[&str], args: &[&str]) -> Result<(), Error> {
    system("systemctl", &[scope, args].concat())
}

#[cfg(all(target_os = "linux", not(target_os = "android")))]
fn install_on_system(project: &aylis_project::Project, name: &str, exe: &std::path::Path) -> Result<String, Error> {
    let (dir, scope) = systemd_place(project)?;
    let user = !scope.is_empty();
    let unit = dir.join(format!("{name}.service"));
    let hint = if user { "" } else { " (rode como root: sudo)" };
    let fault = |e: std::io::Error| format!("não consegui gravar {}{hint}: {e}", unit.display());
    if user {
        std::fs::create_dir_all(&dir).map_err(fault)?;
    }
    std::fs::write(&unit, aylis_project::service::systemd_unit(project, &exe.display().to_string())).map_err(fault)?;
    systemctl(scope, &["daemon-reload"])?;
    let mut done = if project.service.start == aylis_project::ServiceStart::Auto {
        systemctl(scope, &["enable", "--now", name])?;
        format!("serviço '{name}' registrado e iniciado ({})", unit.display())
    } else {
        format!("serviço '{name}' registrado ({}); para começar: systemctl {}start {name}", unit.display(), if user { "--user " } else { "" })
    };
    if user {
        done.push_str("\nEle começa quando você entra e para quando você sai; para rodar também sem ninguém: loginctl enable-linger");
    }
    Ok(done)
}

#[cfg(all(target_os = "linux", not(target_os = "android")))]
fn uninstall_on_system(project: &aylis_project::Project, name: &str) -> Result<String, Error> {
    let (dir, scope) = systemd_place(project)?;
    let _ = systemctl(scope, &["disable", "--now", name]);
    let unit = dir.join(format!("{name}.service"));
    if unit.exists() {
        let hint = if scope.is_empty() { " (rode como root: sudo)" } else { "" };
        std::fs::remove_file(&unit).map_err(|e| format!("não consegui apagar {}{hint}: {e}", unit.display()))?;
    }
    systemctl(scope, &["daemon-reload"])?;
    Ok(format!("serviço '{name}' removido"))
}

#[cfg(target_os = "macos")]
fn install_on_system(project: &aylis_project::Project, name: &str, exe: &std::path::Path) -> Result<String, Error> {
    let plist = std::path::Path::new("/Library/LaunchDaemons").join(format!("{name}.plist"));
    std::fs::write(&plist, aylis_project::service::launchd_plist(project, &exe.display().to_string()))
        .map_err(|e| format!("não consegui gravar {} (rode como root: sudo): {e}", plist.display()))?;
    system("launchctl", &["bootstrap", "system", &plist.display().to_string()])?;
    Ok(format!("serviço '{name}' registrado ({})", plist.display()))
}

#[cfg(target_os = "macos")]
fn uninstall_on_system(_project: &aylis_project::Project, name: &str) -> Result<String, Error> {
    let _ = system("launchctl", &["bootout", &format!("system/{name}")]);
    let plist = std::path::Path::new("/Library/LaunchDaemons").join(format!("{name}.plist"));
    if plist.exists() {
        std::fs::remove_file(&plist).map_err(|e| format!("não consegui apagar {} (rode como root: sudo): {e}", plist.display()))?;
    }
    Ok(format!("serviço '{name}' removido"))
}

#[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))]
fn install_on_system(_project: &aylis_project::Project, _name: &str, _exe: &std::path::Path) -> Result<String, Error> {
    Err("serviços do sistema só no Windows, no Linux e no macOS".into())
}

#[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))]
fn uninstall_on_system(_project: &aylis_project::Project, _name: &str) -> Result<String, Error> {
    Err("serviços do sistema só no Windows, no Linux e no macOS".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use aylis_controls_system::{ServiceEvents, ServiceSession, ServiceSessionChange};
    use aylis_core::EventValue;

    /// O aviso de sessão do sistema chega ao `on_session_change`, com o registro tipado.
    #[test]
    fn a_session_change_reaches_the_service_events() {
        let mut ui = Ui::new();
        let id = ui.add_root(ServiceEvents::default());
        let seen: std::rc::Rc<std::cell::RefCell<Vec<ServiceSession>>> = Default::default();
        let log = seen.clone();
        ui.on(id, "on_session_change", move |_, _, args| log.borrow_mut().extend(ServiceSession::from_args(args)));
        let router = Router::default();
        router.ready(&ui);
        let send = router.control_fn();
        // Um número de sessão que não existe: sem usuário.
        use aylis_platform_console::SessionChange as Change;
        let all = [Change::Logon, Change::Logoff, Change::Lock, Change::Unlock, Change::ConsoleConnect, Change::ConsoleDisconnect, Change::RemoteConnect, Change::RemoteDisconnect];
        std::thread::spawn(move || all.into_iter().for_each(|c| send(ServiceControl::Session(c, 987_654)))).join().unwrap();
        ui.process_posted();
        use ServiceSessionChange::*;
        let expected = [Logon, Logoff, Lock, Unlock, ConsoleConnect, ConsoleDisconnect, RemoteConnect, RemoteDisconnect];
        assert_eq!(*seen.borrow(), expected.map(|change| ServiceSession { change, session: 987_654, user: String::new() }));
    }
}
