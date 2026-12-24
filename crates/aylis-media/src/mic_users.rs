//! Quem mais está usando o microfone: os outros programas que gravam de uma entrada de áudio
//! agora (a reunião que abriu, o gravador de voz), com o pid e o nome. É o `watch_others` do
//! [`Microphone`](crate::Microphone).
//!
//! No Linux, pelo protocolo do PulseAudio (o PipeWire atende pelo `pipewire-pulse`): as
//! gravações (`source outputs`) e o aviso de cada mudança (`subscribe`), sem consulta
//! periódica. Ficam de fora o próprio app, as gravações pausadas (`corked`: a chamada no mudo
//! do programa) e as do som de uma saída (`.monitor`: não é microfone).
//!
//! No Windows, pelas sessões de gravação de cada entrada (o WASAPI), lidas a cada segundo e só
//! enquanto alguém observa: dão o processo e o aparelho. O registro que alimenta o ícone da
//! bandeja (o `ConsentStore`) avisava sem consulta, mas há Windows 11 que deixou de atualizá-lo, e
//! ninguém aparecia (23/12). Nas outras plataformas, ainda não: o `on_error` diz.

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
    return sessions::users();
    #[allow(unreachable_code)]
    Err(aylis_core::messages::t("saber quem usa o microfone não existe neste sistema"))
}

/// Observa quem usa o microfone: `changed` (em outra thread) com a lista a cada mudança, e a
/// primeira logo ao começar. Soltar o valor para.
pub struct MicrophoneWatch {
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    stop: std::os::unix::net::UnixStream,
    /// Soltar o canal acorda a thread, e ela sai.
    #[cfg(windows)]
    _stop: sessions::Stop,
}

impl MicrophoneWatch {
    pub fn start(changed: Box<dyn Fn(Vec<MicrophoneUser>) + Send>) -> Result<Self, String> {
        #[cfg(all(target_os = "linux", not(target_os = "android")))]
        return linux::watch(changed).map(|stop| Self { stop });
        #[cfg(windows)]
        return sessions::watch(changed).map(|stop| Self { _stop: stop });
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
    }
}

#[cfg(windows)]
mod sessions {
    use std::time::Duration;

    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Media::Audio::{
        AudioSessionStateActive, DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, STGM_READ};
    use windows::core::Interface;

    use super::MicrophoneUser;

    /// De quanto em quanto tempo a lista é lida, só enquanto alguém observa.
    const EVERY: Duration = Duration::from_secs(1);

    /// O que acorda a thread para ela sair: soltar o canal.
    pub type Stop = std::sync::mpsc::Sender<()>;

    fn device_name(device: &IMMDevice) -> Option<String> {
        // SAFETY: chamadas COM num objeto vivo; o valor lido é solto pelo próprio `PROPVARIANT`.
        let name = unsafe { device.OpenPropertyStore(STGM_READ).and_then(|store| store.GetValue(&PKEY_Device_FriendlyName)) }.ok()?;
        Some(name.to_string()).filter(|n| !n.is_empty())
    }

    pub fn users() -> Result<Vec<MicrophoneUser>, String> {
        let mut active: Vec<(u32, String)> = Vec::new();
        // SAFETY: chamadas COM com parâmetros válidos, em objetos vivos até o fim do bloco. Na
        // thread da tela o COM já está em STA: o erro de modo é esperado e o COM vale.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let devices = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .and_then(|e| e.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE))
                .map_err(|e| e.message())?;
            for d in 0..devices.GetCount().unwrap_or(0) {
                let Ok(device) = devices.Item(d) else { continue };
                // A lista de sessões é uma foto: refeita a cada leitura.
                let Ok(sessions) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).and_then(|m| m.GetSessionEnumerator()) else { continue };
                for i in 0..sessions.GetCount().unwrap_or(0) {
                    let Ok(session) = sessions.GetSession(i) else { continue };
                    if session.GetState().ok() != Some(AudioSessionStateActive) {
                        continue;
                    }
                    let pid = session.cast::<IAudioSessionControl2>().and_then(|s| s.GetProcessId()).unwrap_or(0);
                    if pid != 0 && pid != std::process::id() {
                        active.push((pid, device_name(&device).unwrap_or_default()));
                    }
                }
            }
        }
        active.sort();
        active.dedup();
        if active.is_empty() {
            return Ok(Vec::new());
        }
        let me = std::env::current_exe().map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
        let processes = aylis_controls_system::processes();
        Ok(active
            .into_iter()
            .filter_map(|(pid, device)| {
                // O que acabou de sair deixa a sessão por um instante: sem processo, fica de fora.
                let process = processes.iter().find(|p| p.pid == pid)?;
                if process.path.to_lowercase() == me {
                    return None;
                }
                let binary = process.name.clone();
                let name = std::path::Path::new(&binary).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                Some(MicrophoneUser { pid, name, binary, device })
            })
            .collect())
    }

    pub fn watch(changed: Box<dyn Fn(Vec<MicrophoneUser>) + Send>) -> Result<Stop, String> {
        let (stop, stopped) = std::sync::mpsc::channel::<()>();
        std::thread::Builder::new()
            .name("aylis-mic-users".into())
            .spawn(move || {
                let mut last: Option<Vec<MicrophoneUser>> = None;
                loop {
                    // Um erro passageiro (o aparelho saiu no meio) não muda a lista.
                    if let Ok(now) = users() {
                        if last.as_ref() != Some(&now) {
                            changed(now.clone());
                            last = Some(now);
                        }
                    }
                    if stopped.recv_timeout(EVERY) != Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(stop)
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
