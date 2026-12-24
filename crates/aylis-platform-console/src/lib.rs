//! # aylis-platform-console
//!
//! O que o sistema faz com um programa sem janela (os projetos `console` e `service`):
//!
//! - o pedido de parar: Ctrl+C, Ctrl+Break e fechar o console no Windows; `SIGTERM`, `SIGINT`
//!   e `SIGHUP` no Linux e no macOS (o `systemctl stop` e o `launchctl` mandam o `SIGTERM`);
//! - no Windows, o serviço de verdade: o despachante do SCM (`StartServiceCtrlDispatcherW`), o
//!   tratador dos pedidos (parar, pausar, continuar, desligar) e dos avisos de sessão (quem entrou,
//!   saiu, bloqueou), o estado informado ao sistema,
//!   e o Log de Eventos ([`event_log`]), onde os erros dele aparecem.
//!
//! O laço do programa fica no crate `aylis` (`aylis::service`); aqui só a ponte com o sistema,
//! sem nada de janela nem de desenho.

/// Um pedido do sistema ao serviço.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceControl {
    /// Parar (o `sc stop`, o `systemctl stop`, Ctrl+C no console, o desligamento).
    Stop,
    /// Pausar (só no Windows, e só com o `allow_pause`).
    Pause,
    /// Continuar depois da pausa.
    Continue,
    /// Uma sessão de usuário mudou (só no Windows): o que houve e o número dela.
    Session(SessionChange, u32),
}

/// O que houve com uma sessão de usuário do Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionChange {
    /// O usuário entrou.
    Logon,
    /// O usuário saiu.
    Logoff,
    Lock,
    Unlock,
    /// A sessão passou para a tela deste computador (a troca de usuário traz uma e leva outra).
    ConsoleConnect,
    ConsoleDisconnect,
    /// A sessão foi aberta de outro computador (a Área de Trabalho Remota).
    RemoteConnect,
    RemoteDisconnect,
}

impl SessionChange {
    pub fn name(self) -> &'static str {
        match self {
            Self::Logon => "logon",
            Self::Logoff => "logoff",
            Self::Lock => "lock",
            Self::Unlock => "unlock",
            Self::ConsoleConnect => "console_connect",
            Self::ConsoleDisconnect => "console_disconnect",
            Self::RemoteConnect => "remote_connect",
            Self::RemoteDisconnect => "remote_disconnect",
        }
    }
}

/// O usuário de uma sessão do Windows (`EMPRESA\\ana`), vazio se ninguém entrou nela ou fora do
/// Windows.
pub fn session_user(session: u32) -> String {
    #[cfg(windows)]
    return windows::session_user(session);
    #[cfg(not(windows))]
    {
        let _ = session;
        String::new()
    }
}

/// Quem recebe os pedidos (chamado noutra thread: o `post` do `Ui` leva à da tela).
pub type ControlFn = std::sync::Arc<dyn Fn(ServiceControl) + Send + Sync>;

/// Chama `on_stop` quando o sistema pede para o programa de console parar: no Windows, Ctrl+C,
/// Ctrl+Break, fechar a janela do console, sair do usuário e desligar; no Linux e no macOS, os
/// sinais `SIGTERM`, `SIGINT` e `SIGHUP` (por uma thread que espera os sinais, sem tratador
/// assíncrono). Chame antes de criar outras threads: no Unix elas herdam o bloqueio dos sinais.
/// No celular e no navegador não faz nada.
pub fn on_stop_request(on_stop: ControlFn) {
    #[cfg(windows)]
    windows::on_console_stop(on_stop);
    #[cfg(all(unix, not(any(target_os = "android", target_os = "ios"))))]
    unix::on_signals(on_stop);
    #[cfg(not(any(windows, all(unix, not(any(target_os = "android", target_os = "ios"))))))]
    let _ = on_stop;
}

#[cfg(windows)]
pub mod event_log;

#[cfg(windows)]
pub use windows::{ServiceStatus, run_windows_service};

#[cfg(all(unix, not(any(target_os = "android", target_os = "ios"))))]
mod unix {
    use super::{ControlFn, ServiceControl};

    pub(super) fn on_signals(on_stop: ControlFn) {
        // SAFETY: o `sigset_t` é zerado e montado pelas funções da libc antes do uso; o
        // `pthread_sigmask` só muda a máscara desta thread (as criadas depois herdam).
        let set = unsafe {
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            for sig in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
                libc::sigaddset(&mut set, sig);
            }
            libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
            set
        };
        let spawned = std::thread::Builder::new().name("aylis-signals".into()).spawn(move || {
            loop {
                let mut sig: libc::c_int = 0;
                // SAFETY: `set` é um conjunto válido (montado acima) e `sig` recebe o número.
                let r = unsafe { libc::sigwait(&set, &mut sig) };
                if r == 0 {
                    on_stop(ServiceControl::Stop);
                }
            }
        });
        if spawned.is_err() {
            eprintln!("Aylis: não consegui esperar os sinais de parar");
        }
    }
}

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::sync::{Mutex, OnceLock};

    use super::{ControlFn, ServiceControl, SessionChange};

    const SERVICE_WIN32_OWN_PROCESS: u32 = 0x10;
    const SERVICE_STOPPED: u32 = 1;
    const SERVICE_START_PENDING: u32 = 2;
    const SERVICE_STOP_PENDING: u32 = 3;
    const SERVICE_RUNNING: u32 = 4;
    const SERVICE_PAUSED: u32 = 7;
    const SERVICE_ACCEPT_STOP: u32 = 0x1;
    const SERVICE_ACCEPT_PAUSE_CONTINUE: u32 = 0x2;
    const SERVICE_ACCEPT_SHUTDOWN: u32 = 0x4;
    const SERVICE_ACCEPT_SESSIONCHANGE: u32 = 0x80;
    const SERVICE_CONTROL_STOP: u32 = 1;
    const SERVICE_CONTROL_PAUSE: u32 = 2;
    const SERVICE_CONTROL_CONTINUE: u32 = 3;
    const SERVICE_CONTROL_INTERROGATE: u32 = 4;
    const SERVICE_CONTROL_SHUTDOWN: u32 = 5;
    const SERVICE_CONTROL_SESSIONCHANGE: u32 = 14;
    const WTS_USER_NAME: i32 = 5;
    const WTS_DOMAIN_NAME: i32 = 7;
    const NO_ERROR: u32 = 0;
    const ERROR_CALL_NOT_IMPLEMENTED: u32 = 120;
    const ERROR_SERVICE_SPECIFIC_ERROR: u32 = 1066;
    /// O processo não foi iniciado pelo SCM (rodado à mão com `--service`).
    const ERROR_FAILED_SERVICE_CONTROLLER_CONNECT: i32 = 1063;

    #[repr(C)]
    struct ServiceTableEntry {
        name: *mut u16,
        proc_: Option<unsafe extern "system" fn(argc: u32, argv: *mut *mut u16)>,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct RawStatus {
        service_type: u32,
        current_state: u32,
        controls_accepted: u32,
        win32_exit_code: u32,
        service_specific_exit_code: u32,
        check_point: u32,
        wait_hint: u32,
    }

    /// O `WTSSESSION_NOTIFICATION`.
    #[repr(C)]
    struct SessionNotification {
        size: u32,
        session: u32,
    }

    type HandlerEx = unsafe extern "system" fn(control: u32, event_type: u32, event_data: *mut c_void, context: *mut c_void) -> u32;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn StartServiceCtrlDispatcherW(table: *const ServiceTableEntry) -> i32;
        fn RegisterServiceCtrlHandlerExW(name: *const u16, handler: Option<HandlerEx>, context: *mut c_void) -> isize;
        fn SetServiceStatus(handle: isize, status: *const RawStatus) -> i32;
    }

    #[link(name = "wtsapi32")]
    unsafe extern "system" {
        fn WTSQuerySessionInformationW(server: *mut c_void, session: u32, class: i32, buffer: *mut *mut u16, bytes: *mut u32) -> i32;
        fn WTSFreeMemory(memory: *mut c_void);
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(handler: Option<unsafe extern "system" fn(ctrl: u32) -> i32>, add: i32) -> i32;
        fn GetLastError() -> u32;
    }

    /// Quem recebe o Ctrl+C do console.
    static CONSOLE_STOP: OnceLock<ControlFn> = OnceLock::new();

    unsafe extern "system" fn console_handler(_ctrl: u32) -> i32 {
        match CONSOLE_STOP.get() {
            Some(f) => {
                f(ServiceControl::Stop);
                // Tratado: o programa para sozinho (o `on_stop` roda e o laço termina).
                1
            }
            None => 0,
        }
    }

    pub(super) fn on_console_stop(on_stop: ControlFn) {
        if CONSOLE_STOP.set(on_stop).is_ok() {
            // SAFETY: o tratador é uma função `extern "system"` estática que só lê o `OnceLock`.
            unsafe { SetConsoleCtrlHandler(Some(console_handler), 1) };
        }
    }

    /// O que o serviço informa ao sistema (o `SetServiceStatus`). Vale de qualquer thread.
    #[derive(Clone, Copy, Debug)]
    pub struct ServiceStatus {
        handle: isize,
    }

    // SAFETY: o `SERVICE_STATUS_HANDLE` é um número do SCM que vale de qualquer thread do
    // processo (a documentação do `SetServiceStatus` não restringe a thread).
    unsafe impl Send for ServiceStatus {}
    unsafe impl Sync for ServiceStatus {}

    impl ServiceStatus {
        fn set(&self, state: u32, accepted: u32, exit_code: u32) {
            let status = RawStatus {
                service_type: SERVICE_WIN32_OWN_PROCESS,
                current_state: state,
                controls_accepted: accepted,
                win32_exit_code: if exit_code == 0 { NO_ERROR } else { ERROR_SERVICE_SPECIFIC_ERROR },
                service_specific_exit_code: exit_code,
                check_point: 0,
                wait_hint: if matches!(state, SERVICE_START_PENDING | SERVICE_STOP_PENDING) { 30_000 } else { 0 },
            };
            // SAFETY: `handle` veio do `RegisterServiceCtrlHandlerExW` e `status` vive na chamada.
            unsafe { SetServiceStatus(self.handle, &status) };
        }

        fn accepted(allow_pause: bool) -> u32 {
            SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN | SERVICE_ACCEPT_SESSIONCHANGE | if allow_pause { SERVICE_ACCEPT_PAUSE_CONTINUE } else { 0 }
        }

        /// O serviço começou (depois do `on_start`).
        pub fn running(&self, allow_pause: bool) {
            self.set(SERVICE_RUNNING, Self::accepted(allow_pause), 0);
        }

        /// O serviço está pausado (depois do `on_pause`).
        pub fn paused(&self, allow_pause: bool) {
            self.set(SERVICE_PAUSED, Self::accepted(allow_pause), 0);
        }

        /// Parando (o `on_stop` rodando).
        pub fn stopping(&self) {
            self.set(SERVICE_STOP_PENDING, 0, 0);
        }

        /// Parou: `exit_code` 0 é normal; outro número, um erro do serviço (aparece no
        /// Visualizador de Eventos). Depois disto o processo termina.
        pub fn stopped(&self, exit_code: u32) {
            self.set(SERVICE_STOPPED, 0, exit_code);
        }
    }

    /// O corpo do serviço e quem recebe os pedidos, passados ao `ServiceMain` (que o SCM chama
    /// sem contexto).
    type Body = Box<dyn FnOnce(ServiceStatus, &dyn Fn(ControlFn)) + Send>;
    static BODY: Mutex<Option<Body>> = Mutex::new(None);
    static CONTROL: OnceLock<ControlFn> = OnceLock::new();

    /// O texto `class` de uma sessão.
    fn session_text(session: u32, class: i32) -> String {
        let (mut text, mut bytes) = (std::ptr::null_mut::<u16>(), 0u32);
        // SAFETY: os dois ponteiros são de variáveis desta função; o servidor nulo é este computador.
        if unsafe { WTSQuerySessionInformationW(std::ptr::null_mut(), session, class, &mut text, &mut bytes) } == 0 || text.is_null() {
            return String::new();
        }
        // SAFETY: o sistema devolveu `bytes` bytes de UTF-16 em `text`, que só é solto depois da cópia.
        let units = unsafe { std::slice::from_raw_parts(text, bytes as usize / 2) };
        let out = String::from_utf16_lossy(units.split(|&u| u == 0).next().unwrap_or_default());
        // SAFETY: `text` veio do `WTSQuerySessionInformationW` e não é mais usado.
        unsafe { WTSFreeMemory(text.cast()) };
        out
    }

    pub(super) fn session_user(session: u32) -> String {
        let user = session_text(session, WTS_USER_NAME);
        let domain = session_text(session, WTS_DOMAIN_NAME);
        if user.is_empty() || domain.is_empty() { user } else { format!("{domain}\\{user}") }
    }

    /// O `WTS_*` de um aviso de sessão; `None`: um que não interessa ao serviço.
    fn session_change(event: u32) -> Option<SessionChange> {
        Some(match event {
            1 => SessionChange::ConsoleConnect,
            2 => SessionChange::ConsoleDisconnect,
            3 => SessionChange::RemoteConnect,
            4 => SessionChange::RemoteDisconnect,
            5 => SessionChange::Logon,
            6 => SessionChange::Logoff,
            7 => SessionChange::Lock,
            8 => SessionChange::Unlock,
            _ => return None,
        })
    }

    unsafe extern "system" fn handler(control: u32, event_type: u32, data: *mut c_void, _context: *mut c_void) -> u32 {
        let request = match control {
            SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => ServiceControl::Stop,
            SERVICE_CONTROL_PAUSE => ServiceControl::Pause,
            SERVICE_CONTROL_CONTINUE => ServiceControl::Continue,
            SERVICE_CONTROL_INTERROGATE => return NO_ERROR,
            SERVICE_CONTROL_SESSIONCHANGE => {
                let Some(change) = session_change(event_type).filter(|_| !data.is_null()) else { return NO_ERROR };
                // SAFETY: neste pedido, `data` aponta para um `WTSSESSION_NOTIFICATION`, que vale até
                // o tratador voltar.
                let session = unsafe { (*data.cast::<SessionNotification>()).session };
                ServiceControl::Session(change, session)
            }
            _ => return ERROR_CALL_NOT_IMPLEMENTED,
        };
        if let Some(f) = CONTROL.get() {
            f(request);
        }
        NO_ERROR
    }

    unsafe extern "system" fn service_main(argc: u32, argv: *mut *mut u16) {
        let Some(body) = BODY.lock().ok().and_then(|mut b| b.take()) else { return };
        // O primeiro argumento é o nome com que o serviço foi registrado.
        if argc > 0 && !argv.is_null() {
            // SAFETY: o SCM passa `argc` ponteiros para textos terminados em zero, que valem até
            // esta função voltar.
            let name = unsafe {
                let text = *argv;
                (!text.is_null()).then(|| {
                    let len = (0..).take_while(|&i| *text.add(i) != 0).count();
                    String::from_utf16_lossy(std::slice::from_raw_parts(text, len))
                })
            };
            if let Some(name) = name {
                super::event_log::open(&name);
            }
        }
        // O nome é ignorado num serviço `SERVICE_WIN32_OWN_PROCESS`; vazio basta.
        let name = [0u16];
        // SAFETY: `name` termina em zero e vive na chamada; `handler` é uma função estática.
        let handle = unsafe { RegisterServiceCtrlHandlerExW(name.as_ptr(), Some(handler), std::ptr::null_mut()) };
        if handle == 0 {
            return;
        }
        let status = ServiceStatus { handle };
        status.set(SERVICE_START_PENDING, 0, 0);
        body(status, &|f| {
            let _ = CONTROL.set(f);
        });
    }

    /// Roda o programa como serviço do Windows: entrega ao SCM o `ServiceMain`, que chama `body`
    /// numa thread do sistema com o estado a informar e a função que liga quem recebe os
    /// pedidos. Volta quando o serviço informa `stopped`. Erro quando o processo não foi iniciado
    /// pelo SCM (rodado à mão com `--service`).
    pub fn run_windows_service(body: impl FnOnce(ServiceStatus, &dyn Fn(ControlFn)) + Send + 'static) -> Result<(), String> {
        if let Ok(mut b) = BODY.lock() {
            *b = Some(Box::new(body));
        }
        let mut name = [0u16];
        let table = [ServiceTableEntry { name: name.as_mut_ptr(), proc_: Some(service_main) }, ServiceTableEntry { name: std::ptr::null_mut(), proc_: None }];
        // SAFETY: a tabela termina na entrada nula e vive até o despachante voltar.
        if unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) } != 0 {
            return Ok(());
        }
        // SAFETY: sem argumentos; lê o erro desta thread.
        let code = unsafe { GetLastError() } as i32;
        Err(if code == ERROR_FAILED_SERVICE_CONTROLLER_CONNECT {
            "o --service é para o sistema iniciar o serviço; para testar, rode sem ele (como console)".into()
        } else {
            format!("o despachante de serviços do Windows falhou: {}", std::io::Error::from_raw_os_error(code))
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Os pedidos como o SCM os entrega ao tratador (sem instalar um serviço, que pede
        /// administrador).
        #[test]
        fn the_session_changes_reach_the_program() {
            let seen = std::sync::Arc::new(Mutex::new(Vec::new()));
            let log = seen.clone();
            let _ = CONTROL.set(std::sync::Arc::new(move |r| log.lock().unwrap().push(r)));
            let mut note = SessionNotification { size: 8, session: 3 };
            let data = (&raw mut note).cast::<c_void>();
            let call = |control, event, data| {
                // SAFETY: `data` é nulo ou aponta para `note`, viva até o fim do teste.
                unsafe { handler(control, event, data, std::ptr::null_mut()) }
            };
            for event in 1..=11 {
                assert_eq!(call(SERVICE_CONTROL_SESSIONCHANGE, event, data), NO_ERROR);
            }
            assert_eq!(call(SERVICE_CONTROL_SESSIONCHANGE, 7, std::ptr::null_mut()), NO_ERROR);
            assert_eq!(call(SERVICE_CONTROL_STOP, 0, std::ptr::null_mut()), NO_ERROR);
            let names: Vec<_> = seen.lock().unwrap().iter().filter_map(|r| if let ServiceControl::Session(c, 3) = r { Some(c.name()) } else { None }).collect();
            assert_eq!(names, ["console_connect", "console_disconnect", "remote_connect", "remote_disconnect", "logon", "logoff", "lock", "unlock"]);
            assert_eq!(seen.lock().unwrap().last(), Some(&ServiceControl::Stop));
            assert_eq!((ServiceStatus::accepted(false), ServiceStatus::accepted(true)), (0x85, 0x87));
        }

        #[test]
        fn the_user_of_a_session() {
            // A sessão 0 é a dos serviços: ninguém entra nela. Um número que não existe também não tem.
            assert_eq!(session_user(u32::MAX - 1), "");
            let mut session = 0u32;
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn ProcessIdToSessionId(process: u32, session: *mut u32) -> i32;
            }
            // SAFETY: `session` é desta função.
            assert_ne!(unsafe { ProcessIdToSessionId(std::process::id(), &mut session) }, 0);
            if session != 0 {
                let user = session_user(session).to_lowercase();
                assert!(user.ends_with(&std::env::var("USERNAME").unwrap_or_default().to_lowercase()), "o usuário desta sessão");
            }
        }
    }
}
