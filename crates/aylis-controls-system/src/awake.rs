//! O computador acordado sem janela: [`keep_awake`] e o `ApplicationEvents.keep_awake`, para o
//! console, o serviço e o app escondido na bandeja (o form aberto tem o `keep_awake` dele).
//!
//! - **Windows:** o pedido de energia do sistema (`PowerCreateRequest`), com o motivo, que aparece
//!   no `powercfg /requests`. Não depende da thread que pediu.
//! - **Linux:** o `systemd-inhibit`, e no **macOS** o `caffeinate`, abertos como programa auxiliar:
//!   o pedido acaba com o app, também quando ele é derrubado.
//! - No celular e no navegador, o erro.

use aylis_core::PropEnum;

/// O que se pede para o sistema não desligar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeepAwake {
    /// Nada: o sistema apaga a tela e dorme como de costume (o padrão).
    #[default]
    Off,
    /// O computador não dorme, mas a tela pode apagar (um download, um processamento).
    System,
    /// Nem o computador dorme nem a tela apaga (um painel, uma tela de parede, um vídeo).
    Display,
}

impl PropEnum for KeepAwake {
    const NAMES: &'static [&'static str] = &["off", "system", "display"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Off, Self::System, Self::Display].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// O pedido em vigor; ao cair, o sistema volta ao normal.
pub struct AwakeGuard {
    _request: imp::Request,
}

/// Pede ao sistema para não dormir (nem apagar a tela, com `Display`), com o motivo que ele
/// mostra a quem perguntar. Vale enquanto o que volta existir; `Off` não pede nada e devolve
/// `None`.
pub fn keep_awake(level: KeepAwake, reason: &str) -> Result<Option<AwakeGuard>, String> {
    if level == KeepAwake::Off {
        return Ok(None);
    }
    imp::request(level == KeepAwake::Display, reason).map(|r| Some(AwakeGuard { _request: r }))
}

/// Acende a tela que já apagou por falta de uso, sem mexer no cursor nem apertar nada (o
/// [`keep_awake`] só impede de apagar). No Windows, conta como um movimento do mouse, e vai para a área
/// de trabalho da thread que chama; no macOS, pelo `caffeinate`; no Linux, pelo GNOME (Wayland e X11) ou,
/// no X11, pelo `xset`. Nos outros, o erro.
pub fn wake_display() -> Result<(), String> {
    imp::wake_display()
}

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput};
    use windows::Win32::System::Power::{POWER_REQUEST_TYPE, PowerCreateRequest, PowerRequestDisplayRequired, PowerRequestSystemRequired, PowerSetRequest};
    use windows::Win32::System::Threading::{POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0};
    use windows::core::PWSTR;

    /// O `POWER_REQUEST_CONTEXT_VERSION` do Windows.
    const VERSION: u32 = 0;

    pub struct Request(HANDLE);

    // SAFETY: o identificador vale em qualquer thread do processo.
    unsafe impl Send for Request {}

    impl Drop for Request {
        fn drop(&mut self) {
            // SAFETY: o identificador é só deste objeto; fechar desfaz os pedidos dele.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    pub fn wake_display() -> Result<(), String> {
        // Um movimento de zero pixel: conta como uso.
        let nudge = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: MOUSEEVENTF_MOVE, ..Default::default() } } };
        // SAFETY: um evento nosso, com o tamanho do `INPUT`.
        if unsafe { SendInput(&[nudge], size_of::<INPUT>() as i32) } == 1 { Ok(()) } else { Err(windows::core::Error::from_thread().message()) }
    }

    pub fn request(display: bool, reason: &str) -> Result<Request, String> {
        let mut text: Vec<u16> = reason.encode_utf16().chain(Some(0)).collect();
        let context = REASON_CONTEXT {
            Version: VERSION,
            Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
            Reason: REASON_CONTEXT_0 { SimpleReasonString: PWSTR(text.as_mut_ptr()) },
        };
        let kinds: &[POWER_REQUEST_TYPE] = if display { &[PowerRequestSystemRequired, PowerRequestDisplayRequired] } else { &[PowerRequestSystemRequired] };
        // SAFETY: o contexto e o texto terminado em zero vivem até o fim da chamada (o sistema
        // copia), e o identificador é fechado pelo `Request`.
        unsafe {
            let request = Request(PowerCreateRequest(&context).map_err(|e| e.message())?);
            for &kind in kinds {
                PowerSetRequest(request.0, kind).map_err(|e| e.message())?;
            }
            Ok(request)
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod imp {
    pub struct Request {
        _helper: crate::HelperChild,
    }

    /// Roda o programa e espera; o erro leva o que ele disse.
    fn run(program: &str, args: &[&str]) -> Result<(), String> {
        let out = std::process::Command::new(program).args(args).stdin(std::process::Stdio::null()).output().map_err(|e| format!("{program}: {e}"))?;
        if out.status.success() { Ok(()) } else { Err(format!("{program}: {} ({})", String::from_utf8_lossy(&out.stderr).trim(), out.status)) }
    }

    #[cfg(target_os = "macos")]
    pub fn wake_display() -> Result<(), String> {
        // O `-u` declara que o usuário está usando o computador, e isso acende a tela.
        run("/usr/bin/caffeinate", &["-u", "-t", "1"])
    }

    #[cfg(target_os = "linux")]
    pub fn wake_display() -> Result<(), String> {
        // O Mutter guarda o estado das telas: 0 é ligada.
        const MUTTER: &str = "org.gnome.Mutter.DisplayConfig";
        let gnome = run("busctl", &["--user", "set-property", MUTTER, "/org/gnome/Mutter/DisplayConfig", MUTTER, "PowerSaveMode", "i", "0"]);
        if gnome.is_ok() || std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_none() {
            return gnome;
        }
        run("xset", &["dpms", "force", "on"])
    }

    pub fn request(display: bool, reason: &str) -> Result<Request, String> {
        use std::process::{Command, Stdio};
        #[cfg(target_os = "macos")]
        let mut command = {
            let _ = reason;
            let mut c = Command::new("/usr/bin/caffeinate");
            // O `-w`: sai com o app, mesmo derrubado.
            c.arg(if display { "-di" } else { "-i" }).args(["-w", &std::process::id().to_string()]);
            c
        };
        #[cfg(target_os = "linux")]
        let mut command = {
            let what = if display { "--what=sleep:idle" } else { "--what=sleep" };
            let mut c = Command::new("systemd-inhibit");
            c.arg(what).arg(format!("--why={reason}")).args(["--mode=block", "sleep", "infinity"]);
            c
        };
        let name = command.get_program().to_string_lossy().into_owned();
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
        let mut helper = crate::spawn_helper(command).map_err(|e| format!("{name}: {e}"))?;
        // A recusa chega logo: o programa acaba com o motivo na saída de erros.
        std::thread::sleep(std::time::Duration::from_millis(150));
        if let Ok(Some(status)) = helper.try_wait() {
            let mut text = String::new();
            if let Some(mut e) = helper.child().stderr.take() {
                let _ = std::io::Read::read_to_string(&mut e, &mut text);
            }
            return Err(format!("{name}: {} ({status})", text.trim()));
        }
        Ok(Request { _helper: helper })
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod imp {
    pub struct Request;

    pub fn request(_display: bool, _reason: &str) -> Result<Request, String> {
        Err(aylis_core::messages::t("Manter acordado sem uma janela não existe nesta plataforma."))
    }

    pub fn wake_display() -> Result<(), String> {
        Err(aylis_core::messages::t("Acender a tela não existe nesta plataforma."))
    }
}
