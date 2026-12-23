//! O aviso do sistema de som: a troca da saída ou da entrada padrão e os aparelhos virtuais e de
//! rede, que o aviso dos aparelhos físicos (`system_events.rs`) não conta. No Linux, pelo servidor
//! de som (o PulseAudio, ou o PipeWire pelo `pipewire-pulse`); no Windows, pelo
//! `IMMNotificationClient`. O volume não conta.
//!
//! Só liga com alguém ouvindo ([`aylis_core::Ui::watch_sound_devices`]).

#[cfg(target_os = "linux")]
pub(crate) use linux::watch;
#[cfg(windows)]
pub(crate) use win::watch;

#[cfg(target_os = "linux")]
mod linux {
    use std::ffi::CString;
    use std::io::BufReader;
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    use pulseaudio::protocol::{self, Command, Prop, Props, SubscriptionEventFacility as Facility, SubscriptionEventType as Type, SubscriptionMask};

    /// De quanto em quanto tempo a conexão perdida é refeita (o servidor reiniciou), e depois de
    /// [`QUICK_RETRIES`] sem resposta (não há servidor de som).
    const RETRY: Duration = Duration::from_secs(5);
    const SLOW_RETRY: Duration = Duration::from_secs(60);
    const QUICK_RETRIES: u32 = 12;

    /// Chama `changed` a cada aparelho de som que entra ou sai e a cada troca do padrão. O
    /// servidor que reinicia é ouvido de novo, e a volta também avisa (a lista pode ser outra).
    pub(crate) fn watch(changed: fn()) {
        let _ = std::thread::Builder::new().name("aylis-sound-devices".into()).spawn(move || {
            let (mut failures, mut again) = (0u32, false);
            loop {
                if let Ok((mut sock, version)) = subscribe() {
                    failures = 0;
                    if std::mem::replace(&mut again, true) {
                        changed();
                    }
                    while let Ok((_, message)) = protocol::read_command_message(&mut sock, version) {
                        if let Command::SubscribeEvent(e) = message
                            && counts(e.event_facility, e.event_type)
                        {
                            changed();
                        }
                    }
                }
                failures = failures.saturating_add(1);
                std::thread::sleep(if failures > QUICK_RETRIES { SLOW_RETRY } else { RETRY });
            }
        });
    }

    /// Conta o aparelho que entra ou sai e a mudança do servidor (a saída e a entrada padrão). O
    /// `Changed` do aparelho é o volume, o mudo e o estado, que vêm a toda hora.
    fn counts(facility: Facility, kind: Type) -> bool {
        match facility {
            Facility::Sink | Facility::Source => matches!(kind, Type::New | Type::Removed),
            Facility::Server => matches!(kind, Type::Changed),
            _ => false,
        }
    }

    /// Uma conexão com o servidor de som, inscrita nos avisos.
    fn subscribe() -> Result<(BufReader<UnixStream>, u16), Box<dyn std::error::Error>> {
        let path = pulseaudio::socket_path_from_env().ok_or("sem servidor de som")?;
        let stream = UnixStream::connect(path)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        let mut sock = BufReader::new(stream);
        let cookie = pulseaudio::cookie_path_from_env().and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
        let auth = protocol::AuthParams { version: protocol::MAX_VERSION, supports_shm: false, supports_memfd: false, cookie };
        protocol::write_command_message(sock.get_mut(), 0, &Command::Auth(auth), protocol::MAX_VERSION)?;
        let (_, reply) = protocol::read_reply_message::<protocol::AuthReply>(&mut sock, protocol::MAX_VERSION)?;
        let version = protocol::MAX_VERSION.min(reply.version);
        let mut props = Props::new();
        props.set(Prop::ApplicationName, CString::new("aylis")?);
        protocol::write_command_message(sock.get_mut(), 1, &Command::SetClientName(props), version)?;
        protocol::read_reply_message::<protocol::SetClientNameReply>(&mut sock, version)?;
        let mask = SubscriptionMask::SINK | SubscriptionMask::SOURCE | SubscriptionMask::SERVER;
        protocol::write_command_message(sock.get_mut(), 2, &Command::Subscribe(mask), version)?;
        protocol::read_ack_message(&mut sock)?;
        // Os avisos chegam quando chegam: sem prazo de leitura.
        sock.get_ref().set_read_timeout(None)?;
        Ok((sock, version))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_volume_does_not_count_and_the_default_does() {
            assert!(counts(Facility::Sink, Type::New) && counts(Facility::Source, Type::Removed));
            assert!(counts(Facility::Server, Type::Changed), "a saída ou a entrada padrão");
            assert!(!counts(Facility::Sink, Type::Changed) && !counts(Facility::Source, Type::Changed), "o volume");
            assert!(!counts(Facility::SinkInput, Type::New), "um programa que começou a tocar");
        }

        /// O servidor de som de verdade, com o `pactl`: uma saída virtual entra, vira a padrão, muda
        /// de volume e sai. `cargo test -- --ignored`, numa máquina com PulseAudio ou PipeWire (muda
        /// a saída padrão por um instante).
        #[test]
        #[ignore = "mexe no servidor de som da máquina"]
        fn the_real_server_reports_the_device_and_the_default() {
            use std::sync::atomic::{AtomicUsize, Ordering};
            static SEEN: AtomicUsize = AtomicUsize::new(0);
            let pactl = |args: &[&str]| {
                let out = std::process::Command::new("pactl").args(args).output().expect("o pactl");
                assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
                String::from_utf8_lossy(&out.stdout).trim().to_string()
            };
            let seen = || {
                std::thread::sleep(Duration::from_millis(700));
                SEEN.swap(0, Ordering::SeqCst)
            };
            let before = pactl(&["get-default-sink"]);
            watch(|| {
                SEEN.fetch_add(1, Ordering::SeqCst);
            });
            assert_eq!(seen(), 0, "a primeira conexão não é mudança");
            let module = pactl(&["load-module", "module-null-sink", "sink_name=aylis_test"]);
            let added = seen();
            // O próprio servidor pode adotar a saída nova como padrão: começa da outra.
            pactl(&["set-default-sink", &before]);
            seen();
            pactl(&["set-default-sink", "aylis_test"]);
            let default = seen();
            pactl(&["set-sink-volume", "aylis_test", "40%"]);
            let volume = seen();
            pactl(&["set-default-sink", &before]);
            seen();
            pactl(&["unload-module", &module]);
            let removed = seen();
            assert!(added > 0, "a saída que entrou");
            assert!(default > 0, "a troca do padrão");
            assert_eq!(volume, 0, "o volume não conta");
            assert!(removed > 0, "a saída que saiu");
        }
    }
}

#[cfg(windows)]
mod win {
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::Media::Audio::{DEVICE_STATE, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Impl, MMDeviceEnumerator};
    use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
    use windows_core::PCWSTR;

    /// Recebe os avisos do Windows, numa thread dele.
    #[windows_core::implement(IMMNotificationClient)]
    struct Client(fn());

    impl IMMNotificationClient_Impl for Client_Impl {
        fn OnDeviceStateChanged(&self, _id: &PCWSTR, _state: DEVICE_STATE) -> windows_core::Result<()> {
            (self.0)();
            Ok(())
        }

        fn OnDeviceAdded(&self, _id: &PCWSTR) -> windows_core::Result<()> {
            (self.0)();
            Ok(())
        }

        fn OnDeviceRemoved(&self, _id: &PCWSTR) -> windows_core::Result<()> {
            (self.0)();
            Ok(())
        }

        fn OnDefaultDeviceChanged(&self, _flow: EDataFlow, _role: ERole, _id: &PCWSTR) -> windows_core::Result<()> {
            (self.0)();
            Ok(())
        }

        /// As propriedades (o nome, o formato, o nível) não contam.
        fn OnPropertyValueChanged(&self, _id: &PCWSTR, _key: &PROPERTYKEY) -> windows_core::Result<()> {
            Ok(())
        }
    }

    /// Chama `changed` a cada aparelho de som que entra, sai ou muda de estado e a cada troca do
    /// padrão, até o fim do processo.
    pub(crate) fn watch(changed: fn()) {
        // Numa thread própria, no apartamento multithread, que fica viva parada: o registro vale
        // enquanto o enumerador existir, e a thread da tela não espera o serviço de áudio.
        let _ = std::thread::Builder::new().name("aylis-sound-devices".into()).spawn(move || {
            let client: IMMNotificationClient = Client(changed).into();
            let kept = register(&client);
            while kept.is_ok() {
                std::thread::park();
            }
        });
    }

    /// Pede os avisos ao Windows; eles param quando o enumerador devolvido sai.
    fn register(client: &IMMNotificationClient) -> windows_core::Result<IMMDeviceEnumerator> {
        // SAFETY: chamadas COM com parâmetros válidos, na thread que inicia o COM; quem chama
        // mantém o cliente e o enumerador vivos.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            enumerator.RegisterEndpointNotificationCallback(client)?;
            Ok(enumerator)
        }
    }

    #[cfg(test)]
    mod tests {
        use std::sync::atomic::{AtomicUsize, Ordering};

        use super::*;
        use windows::Win32::Media::Audio::{eConsole, eRender};

        /// O Windows aceita o registro, e a troca do padrão chega (chamada aqui pela interface COM,
        /// como o Windows faz: o teste não troca a saída da máquina); a propriedade, não.
        #[test]
        fn the_windows_client_registers_and_reports_the_default() {
            static SEEN: AtomicUsize = AtomicUsize::new(0);
            let client: IMMNotificationClient = Client(|| {
                SEEN.fetch_add(1, Ordering::SeqCst);
            })
            .into();
            let enumerator = register(&client).expect("o registro");
            let before = SEEN.load(Ordering::SeqCst);
            // SAFETY: o id é um texto terminado em zero, vivo durante a chamada.
            unsafe {
                client.OnDefaultDeviceChanged(eRender, eConsole, windows_core::w!("x")).unwrap();
                assert!(SEEN.load(Ordering::SeqCst) > before);
                enumerator.UnregisterEndpointNotificationCallback(&client).unwrap();
                let quiet = SEEN.load(Ordering::SeqCst);
                client.OnPropertyValueChanged(windows_core::w!("x"), PROPERTYKEY::default()).unwrap();
                assert_eq!(SEEN.load(Ordering::SeqCst), quiet, "o nome e o nível não contam");
            }
        }
    }
}
