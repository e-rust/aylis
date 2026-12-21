//! Quem mais está usando o microfone: os outros programas que gravam de uma entrada de áudio
//! agora (a reunião que abriu, o gravador de voz), com o pid e o nome. É o `watch_others` do
//! [`Microphone`](crate::Microphone).
//!
//! No Linux, pelo protocolo do PulseAudio (o PipeWire atende pelo `pipewire-pulse`): as
//! gravações (`source outputs`) e o aviso de cada mudança (`subscribe`), sem consulta
//! periódica. Ficam de fora o próprio app, as gravações pausadas (`corked`: a chamada no mudo
//! do programa) e as do som de uma saída (`.monitor`: não é microfone).
//!
//! No Windows, pelo registro que alimenta o ícone do microfone na bandeja (o `ConsentStore` do
//! `CapabilityAccessManager`): o programa com o `LastUsedTimeStop` zerado está gravando, e o
//! aviso vem do `RegNotifyChangeKeyValue`, sem consulta periódica. O pid vem da lista de
//! processos pelo caminho do executável; a entrada que ele grava o Windows não diz (`device`
//! vazio). Nas outras plataformas, ainda não: o `on_error` diz.

/// Um programa usando o microfone.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct MicrophoneUser {
    /// O processo (0: o sistema não disse).
    pub pid: u32,
    /// O nome do programa, como ele se apresenta (`Firefox`, `Zoom`).
    pub name: String,
    /// O executável (`firefox`, `zoom`).
    pub binary: String,
    /// A entrada que ele grava (o nome amigável).
    pub device: String,
}

/// O formato da lista (`others` do `Microphone`).
pub const MICROPHONE_USER_RECORD: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "MicrophoneUser",
    fields: &[("pid", aylis_core::PropKind::Int), ("name", aylis_core::PropKind::String), ("binary", aylis_core::PropKind::String), ("device", aylis_core::PropKind::String)],
};

/// A lista em JSON, no formato do [`MICROPHONE_USER_RECORD`].
pub fn format_microphone_users(list: &[MicrophoneUser]) -> String {
    serde_json::to_string(list).unwrap_or_else(|_| "[]".into())
}

/// Os programas usando o microfone agora (sem o próprio app).
pub fn microphone_users() -> Result<Vec<MicrophoneUser>, String> {
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    return linux::Session::open().and_then(|mut s| s.users());
    #[cfg(windows)]
    return windows_store::users();
    #[allow(unreachable_code)]
    Err(aylis_core::messages::t("saber quem usa o microfone não existe neste sistema"))
}

/// Observa quem usa o microfone: `changed` (em outra thread) com a lista a cada mudança, e a
/// primeira logo ao começar. Soltar o valor para.
pub struct MicrophoneWatch {
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    stop: std::os::unix::net::UnixStream,
    #[cfg(windows)]
    stop: windows_store::Stop,
}

impl MicrophoneWatch {
    pub fn start(changed: Box<dyn Fn(Vec<MicrophoneUser>) + Send>) -> Result<Self, String> {
        #[cfg(all(target_os = "linux", not(target_os = "android")))]
        return linux::watch(changed).map(|stop| Self { stop });
        #[cfg(windows)]
        return windows_store::watch(changed).map(|stop| Self { stop });
        #[allow(unreachable_code)]
        {
            let _ = changed;
            Err(aylis_core::messages::t("saber quem usa o microfone não existe neste sistema"))
        }
    }
}

impl Drop for MicrophoneWatch {
    fn drop(&mut self) {
        // Fecha a conexão dos avisos: a leitura da thread volta com erro, e ela sai.
        #[cfg(all(target_os = "linux", not(target_os = "android")))]
        let _ = self.stop.shutdown(std::net::Shutdown::Both);
        // Acorda a thread pelo evento de parar.
        #[cfg(windows)]
        self.stop.signal();
    }
}

#[cfg(windows)]
mod windows_store {
    use super::MicrophoneUser;
    use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, KEY_READ, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME, RegCloseKey, RegEnumKeyExW, RegNotifyChangeKeyValue, RegOpenKeyExW, RegQueryValueExW};
    use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects};
    use windows::core::{HSTRING, PCWSTR, PWSTR};

    const BASE: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";

    /// Uma chave aberta, fechada ao sair.
    struct Key(HKEY);

    impl Drop for Key {
        fn drop(&mut self) {
            // SAFETY: a chave foi aberta pelo `RegOpenKeyExW` e é fechada uma vez.
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }

    fn open(parent: HKEY, path: &str, notify: bool) -> Option<Key> {
        let mut key = HKEY::default();
        let access = if notify { KEY_READ | KEY_NOTIFY } else { KEY_READ };
        // SAFETY: o caminho vive durante a chamada; a chave sai no `key`.
        (unsafe { RegOpenKeyExW(parent, &HSTRING::from(path), None, access, &mut key) } == ERROR_SUCCESS).then_some(Key(key))
    }

    fn subkeys(key: &Key) -> Vec<String> {
        let mut out = Vec::new();
        let mut buffer = [0u16; 1024];
        for index in 0.. {
            let mut len = buffer.len() as u32;
            // SAFETY: o nome cabe no buffer (o tamanho vai e volta no `len`).
            let r = unsafe { RegEnumKeyExW(key.0, index, Some(PWSTR(buffer.as_mut_ptr())), &mut len, None, None, None, None) };
            if r != ERROR_SUCCESS {
                break;
            }
            out.push(String::from_utf16_lossy(&buffer[..len as usize]));
        }
        out
    }

    fn qword(key: &Key, name: &str) -> Option<u64> {
        let mut value = 0u64;
        let mut size = 8u32;
        // SAFETY: o valor cabe nos 8 bytes do `u64` (o tamanho vai e volta no `size`).
        let r = unsafe { RegQueryValueExW(key.0, &HSTRING::from(name), None, None, Some((&mut value as *mut u64).cast()), Some(&mut size)) };
        (r == ERROR_SUCCESS && size == 8).then_some(value)
    }

    /// Começou a usar e ainda não parou.
    fn in_use(key: &Key) -> bool {
        qword(key, "LastUsedTimeStart").is_some_and(|t| t != 0) && qword(key, "LastUsedTimeStop") == Some(0)
    }

    pub fn users() -> Result<Vec<MicrophoneUser>, String> {
        let root = open(HKEY_CURRENT_USER, BASE, false).ok_or_else(|| aylis_core::messages::t("saber quem usa o microfone não existe neste sistema"))?;
        Ok(read(&root))
    }

    fn read(root: &Key) -> Vec<MicrophoneUser> {
        let me = std::env::current_exe().ok().map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
        let mut processes: Option<Vec<aylis_controls_system::ProcessInfo>> = None;
        let list = |processes: &mut Option<Vec<_>>| processes.get_or_insert_with(aylis_controls_system::processes).clone();
        let mut out = Vec::new();
        for name in subkeys(root) {
            let Some(key) = open(root.0, &name, false) else { continue };
            if name.eq_ignore_ascii_case("NonPackaged") {
                for program in subkeys(&key) {
                    let Some(sub) = open(key.0, &program, false) else { continue };
                    if !in_use(&sub) {
                        continue;
                    }
                    let path = program.replace('#', "\\");
                    if path.to_lowercase() == me {
                        continue;
                    }
                    let file = std::path::Path::new(&path);
                    let binary = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let pid = list(&mut processes).iter().find(|p| p.path.eq_ignore_ascii_case(&path)).map_or(0, |p| p.pid);
                    let shown = file.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    out.push(MicrophoneUser { pid, name: shown, binary, device: String::new() });
                }
            } else if in_use(&key) {
                // Um app da loja: o nome da família (`Microsoft.WindowsSoundRecorder_8wekyb3d8bbwe`).
                let package = name.split('_').next().unwrap_or(&name).to_string();
                let marker = format!("\\windowsapps\\{}_", package.to_lowercase());
                let found = list(&mut processes).into_iter().find(|p| p.path.to_lowercase().contains(&marker));
                let shown = package.rsplit('.').next().unwrap_or(&package).to_string();
                out.push(MicrophoneUser { pid: found.as_ref().map_or(0, |p| p.pid), name: shown, binary: found.map(|p| p.name).unwrap_or(package), device: String::new() });
            }
        }
        out
    }

    /// O evento que acorda a thread para ela sair.
    pub struct Stop(isize);

    impl Stop {
        pub fn signal(&self) {
            // SAFETY: o evento é da thread, que o fecha só depois de acordar por ele.
            unsafe {
                let _ = SetEvent(HANDLE(self.0 as *mut _));
            }
        }
    }

    pub fn watch(changed: Box<dyn Fn(Vec<MicrophoneUser>) + Send>) -> Result<Stop, String> {
        let unsupported = || aylis_core::messages::t("saber quem usa o microfone não existe neste sistema");
        open(HKEY_CURRENT_USER, BASE, true).ok_or_else(unsupported)?;
        // SAFETY: eventos sem nome, de reinício automático.
        let (quit, wake) = unsafe { (CreateEventW(None, false, false, PCWSTR::null()), CreateEventW(None, false, false, PCWSTR::null())) };
        let (Ok(quit), Ok(wake)) = (quit, wake) else { return Err(unsupported()) };
        let (quit_raw, wake_raw) = (quit.0 as isize, wake.0 as isize);
        std::thread::Builder::new()
            .name("aylis-mic-users".into())
            .spawn(move || {
                let (quit, wake) = (HANDLE(quit_raw as *mut _), HANDLE(wake_raw as *mut _));
                let mut last: Option<Vec<MicrophoneUser>> = None;
                if let Some(root) = open(HKEY_CURRENT_USER, BASE, true) {
                    loop {
                        // O aviso pedido antes de ler: a mudança no meio da leitura não se perde.
                        // SAFETY: a chave e o evento vivem enquanto a thread espera.
                        let armed = unsafe { RegNotifyChangeKeyValue(root.0, true, REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_CHANGE_NAME, Some(wake), true) } == ERROR_SUCCESS;
                        let now = read(&root);
                        if last.as_ref() != Some(&now) {
                            changed(now.clone());
                            last = Some(now);
                        }
                        if !armed {
                            break;
                        }
                        // SAFETY: os dois eventos são desta thread.
                        let r = unsafe { WaitForMultipleObjects(&[quit, wake], false, INFINITE) };
                        if r == WAIT_OBJECT_0 {
                            break;
                        }
                    }
                }
                // SAFETY: os eventos são fechados uma vez, pela thread que os usa.
                unsafe {
                    let _ = CloseHandle(wake);
                    let _ = CloseHandle(quit);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Stop(quit_raw))
    }
}

#[cfg(all(target_os = "linux", not(target_os = "android")))]
mod linux {
    use std::ffi::CString;
    use std::io::BufReader;
    use std::os::unix::net::UnixStream;

    use pulseaudio::protocol::{self, Command, Prop, Props};

    use super::MicrophoneUser;

    /// Uma conexão autenticada com o servidor de som.
    pub(super) struct Session {
        sock: BufReader<UnixStream>,
        version: u16,
        seq: u32,
    }

    impl Session {
        pub(super) fn open() -> Result<Self, String> {
            let path = pulseaudio::socket_path_from_env().ok_or_else(|| aylis_core::messages::t("o servidor de som não respondeu"))?;
            let stream = UnixStream::connect(path).map_err(|e| e.to_string())?;
            stream.set_read_timeout(Some(std::time::Duration::from_secs(5))).map_err(|e| e.to_string())?;
            let mut sock = BufReader::new(stream);
            let cookie = pulseaudio::cookie_path_from_env().and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
            let auth = protocol::AuthParams { version: protocol::MAX_VERSION, supports_shm: false, supports_memfd: false, cookie };
            protocol::write_command_message(sock.get_mut(), 0, &Command::Auth(auth), protocol::MAX_VERSION).map_err(|e| e.to_string())?;
            let (_, reply) = protocol::read_reply_message::<protocol::AuthReply>(&mut sock, protocol::MAX_VERSION).map_err(|e| e.to_string())?;
            let version = protocol::MAX_VERSION.min(reply.version);
            let mut props = Props::new();
            props.set(Prop::ApplicationName, CString::new("aylis").unwrap_or_default());
            protocol::write_command_message(sock.get_mut(), 1, &Command::SetClientName(props), version).map_err(|e| e.to_string())?;
            protocol::read_reply_message::<protocol::SetClientNameReply>(&mut sock, version).map_err(|e| e.to_string())?;
            Ok(Self { sock, version, seq: 2 })
        }

        fn ask<R: protocol::CommandReply>(&mut self, command: Command) -> Result<R, String> {
            self.seq += 1;
            protocol::write_command_message(self.sock.get_mut(), self.seq, &command, self.version).map_err(|e| e.to_string())?;
            protocol::read_reply_message::<R>(&mut self.sock, self.version).map(|(_, r)| r).map_err(|e| e.to_string())
        }

        /// As gravações de agora, sem as do app, as pausadas e as do som de uma saída.
        pub(super) fn users(&mut self) -> Result<Vec<MicrophoneUser>, String> {
            let sources: protocol::SourceInfoList = self.ask(Command::GetSourceInfoList)?;
            let outputs: protocol::SourceOutputInfoList = self.ask(Command::GetSourceOutputInfoList)?;
            // O processo fica no cliente da gravação (no PipeWire, a gravação não traz o pid).
            let clients: protocol::ClientInfoList = if outputs.is_empty() { Vec::new() } else { self.ask(Command::GetClientInfoList)? };
            let own = std::process::id();
            let mut list = Vec::new();
            for o in outputs {
                let Some(source) = sources.iter().find(|s| s.index == o.source_index) else { continue };
                if o.corked || source.name.to_bytes().ends_with(b".monitor") {
                    continue;
                }
                let client = o.client_index.and_then(|c| clients.iter().find(|i| i.index == c)).map(|c| &c.props);
                // Da gravação; o que ela não traz, do cliente.
                let read = |prop: Prop| text(&o.props, prop).or_else(|| client.and_then(|p| text(p, prop))).filter(|t| !t.is_empty());
                let pid = read(Prop::ApplicationProcessId).and_then(|p| p.parse().ok()).unwrap_or(0);
                if pid == own {
                    continue;
                }
                list.push(MicrophoneUser {
                    pid,
                    name: read(Prop::ApplicationName).unwrap_or_default(),
                    binary: read(Prop::ApplicationProcessBinary).unwrap_or_default(),
                    device: source.description.as_ref().map(|d| d.to_string_lossy().into_owned()).unwrap_or_else(|| source.name.to_string_lossy().into_owned()),
                });
            }
            list.sort_by(|a, b| (a.pid, &a.name).cmp(&(b.pid, &b.name)));
            list.dedup();
            Ok(list)
        }
    }

    /// Um valor de texto das propriedades (vêm terminados em zero).
    fn text(props: &Props, prop: Prop) -> Option<String> {
        let bytes = props.get(prop)?;
        let bytes = bytes.strip_suffix(&[0]).unwrap_or(bytes);
        Some(String::from_utf8_lossy(bytes).into_owned())
    }

    /// Duas conexões: uma recebe os avisos de mudança das gravações, a outra pergunta a lista.
    /// Devolve a dos avisos (fechá-la encerra a thread).
    pub(super) fn watch(changed: Box<dyn Fn(Vec<MicrophoneUser>) + Send>) -> Result<UnixStream, String> {
        let mut events = Session::open()?;
        let mut query = Session::open()?;
        events.seq += 1;
        protocol::write_command_message(events.sock.get_mut(), events.seq, &Command::Subscribe(protocol::SubscriptionMask::SOURCE_OUTPUT), events.version).map_err(|e| e.to_string())?;
        protocol::read_ack_message(&mut events.sock).map_err(|e| e.to_string())?;
        // Os avisos chegam quando chegam: sem prazo de leitura nesta conexão.
        events.sock.get_ref().set_read_timeout(None).map_err(|e| e.to_string())?;
        let stop = events.sock.get_ref().try_clone().map_err(|e| e.to_string())?;
        let first = query.users()?;
        std::thread::Builder::new()
            .name("aylis-mic-users".into())
            .spawn(move || {
                let mut last = first;
                changed(last.clone());
                while let Ok((_, message)) = protocol::read_command_message(&mut events.sock, events.version) {
                    if !matches!(message, Command::SubscribeEvent(_)) {
                        continue;
                    }
                    let Ok(now) = query.users() else { break };
                    if now != last {
                        last = now.clone();
                        changed(now);
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(stop)
    }
}
