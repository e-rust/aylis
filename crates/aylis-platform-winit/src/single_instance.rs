//! Uma instância só do app (o `single_instance` do projeto): a segunda abertura entrega os
//! argumentos à primeira, que vem para a frente (`Ui::fire_second_instance`, o
//! `on_second_instance` do `ApplicationEvents`), e sai.
//!
//! - **Quem é a primeira:** no Windows, um mutex com nome (`Global\aylis-single-...`), por
//!   usuário (`user`: o nome leva o usuário) ou da máquina (`machine`); no Linux e no macOS, um
//!   arquivo travado (`flock`) na pasta do usuário ou em `/tmp`.
//! - **O canal dos argumentos:** só do mesmo usuário. No Windows, um pipe local
//!   (`\\.\pipe\aylis-single-...`) que recusa outra máquina e só aceita o mesmo usuário (e o
//!   sistema), em qualquer nível de integridade: o mutex e o pipe nascem com uma DACL própria (o
//!   SID do usuário) e o rótulo médio, e a cópia comum entrega os argumentos à cópia aberta como
//!   administrador (conferência manual, com o UAC); no Linux e no macOS,
//!   um socket na pasta do usuário (`XDG_RUNTIME_DIR`, ou `/tmp/aylis-<usuário>` com permissão
//!   só dele). Os argumentos vêm de outro processo: o app valida o que usa.
//! - **No celular e no navegador** não há (o sistema já abre uma só).
//!
//! A instância de outro usuário (`machine`) não recebe os argumentos: a segunda abertura só sai,
//! com o aviso no stderr.
//!
//! A segunda abertura repassa os argumentos da linha de comando, ou a lista que o app deu
//! ([`aylis_core::platform::send_to_first_instance`]); a primeira recebe a lista no
//! `on_second_instance` antes de vir para a frente, e o handler pode recusar a janela.
//!
//! O projeto pode dar o nome exato da trava (`single_instance_name`: o mesmo de um programa
//! anterior, para os dois não rodarem juntos), fazer a segunda abertura sair calada
//! (`single_instance_second = quiet`: sem entregar nada e sem trazer a primeira) e soltar a trava
//! antes de relançar a si mesmo ([`release_single_instance`]).

use std::io::{Read, Write};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use aylis_core::{SecondInstance, SingleInstance};

/// O maior pedido aceito (os argumentos de uma abertura).
const MAX_MESSAGE: u64 = 64 * 1024;

/// Para onde vão os argumentos que chegam: o `Poster` do `Ui` (depois do `run`) ou, antes dele,
/// a fila.
static INBOX: Mutex<(Option<aylis_core::Poster>, Vec<Arrival>)> = Mutex::new((None, Vec::new()));

/// O que chega de outra abertura: os argumentos e o token de ativação dela (no Wayland).
type Arrival = (Vec<String>, Option<String>);

/// A marca do token de ativação no começo do pedido (antes dos argumentos): caracteres de
/// controle com que uma linha de comando não começa; o token termina no primeiro NUL.
const TOKEN_MARK: &str = "\u{1}aylis-activation-token\u{1}";

/// O canal servido por este processo (para a soltura acordar quem espera nele).
static SERVED: Mutex<Option<u64>> = Mutex::new(None);

/// A trava foi solta ([`release_single_instance`]): o canal para de receber.
static RELEASED: AtomicBool = AtomicBool::new(false);

/// A thread do canal já fechou depois da soltura.
static STOPPED: AtomicBool = AtomicBool::new(false);

/// A trava deste processo (o nome, o modo, se é o nome do projeto, o canal e o que a segunda
/// abertura faz), para travar de novo se o reabrir como administrador for recusado
/// ([`reclaim_single_instance`]).
static CLAIM: Mutex<Option<(String, SingleInstance, bool, u64, SecondInstance)>> = Mutex::new(None);

/// O maior nome de trava aceito (o do mutex do Windows vai até 260).
const MAX_NAME: usize = 200;

/// Na abertura, antes da janela: `true`, este processo segue (é a primeira instância, ou
/// `off`); `false`, outra instância recebeu os argumentos (ou é de outro usuário) e este deve
/// sair sem abrir nada. `app_id` separa um app do outro (o identificador do pacote).
pub fn claim_single_instance(mode: SingleInstance, app_id: &str) -> bool {
    claim_single_instance_with(mode, app_id, "", SecondInstance::Forward)
}

/// Como [`claim_single_instance`], com o nome da trava e o que a segunda abertura faz.
///
/// - `name`: o nome exato da trava (o `single_instance_name` do projeto); vazio, o gerado do
///   `app_id`. No Windows é o nome do mutex, como está: com `Global\` vale entre as sessões
///   (o de um programa anterior que use o mesmo nome impede os dois juntos), sem prefixo vale só
///   na sessão. No Linux e no macOS, o nome do arquivo travado (`/` e `\` viram `-`).
/// - `second`: `Forward` entrega os argumentos à primeira (que vem para a frente); `Quiet` sai
///   calada, sem entregar nada (e a primeira nem abre o canal).
pub fn claim_single_instance_with(mode: SingleInstance, app_id: &str, name: &str, second: SecondInstance) -> bool {
    if mode == SingleInstance::Off {
        return true;
    }
    let user = user_name();
    let name = name.trim();
    let (lock_name, channel) = if name.is_empty() {
        let app = hash(app_id.trim().to_lowercase().as_bytes());
        let channel = hash(format!("{app_id}|{user}").to_lowercase().as_bytes());
        let lock = match mode {
            SingleInstance::Machine => format!("aylis-single-{app:016x}"),
            _ => format!("aylis-single-{channel:016x}"),
        };
        (lock, channel)
    } else {
        // O nome do projeto vale como está (só sem o que não cabe num nome de trava).
        let clean: String = name.chars().filter(|c| !c.is_control()).take(MAX_NAME).collect();
        (clean, hash(format!("{name}|{user}").to_lowercase().as_bytes()))
    };
    RELEASED.store(false, Ordering::SeqCst);
    STOPPED.store(false, Ordering::SeqCst);
    if platform::lock(&lock_name, mode, !name.is_empty()) {
        if let Ok(mut claim) = CLAIM.lock() {
            *claim = Some((lock_name, mode, !name.is_empty(), channel, second));
        }
        if second == SecondInstance::Forward {
            platform::serve(channel);
            if let Ok(mut served) = SERVED.lock() {
                *served = Some(channel);
            }
        }
        return true;
    }
    if second == SecondInstance::Quiet {
        return false;
    }
    // A lista que o app escolheu (`send_to_first_instance`), ou a da linha de comando.
    let args: Vec<String> = aylis_core::platform::first_instance_args().unwrap_or_else(|| std::env::args().skip(1).collect());
    if platform::forward(channel, &args) {
        forward_links(&args);
        return false;
    }
    aylis_core::stderr_line!("aylis: o app já está aberto (por outro usuário desta máquina, ou por outro programa com a mesma trava); esta abertura sai");
    false
}

/// Os links (`meuapp://...`) da segunda abertura vão também pelo canal dos links, para o
/// `on_link` dos `UrlScheme` da primeira: a segunda sai aqui, antes de chegar à entrega dos
/// links do começo da janela. Sem um `UrlScheme` ligado na primeira, ninguém recebe (e não se
/// espera). Os mesmos argumentos já foram pelo canal da instância única (`on_second_instance`).
fn forward_links(args: &[String]) -> bool {
    let links: Vec<String> = args.iter().filter(|a| a.contains("://")).cloned().collect();
    if links.is_empty() {
        return false;
    }
    #[cfg(windows)]
    return crate::url_scheme::forward(&links);
    #[cfg(target_os = "linux")]
    return crate::url_scheme_linux::forward(&links);
    #[cfg(not(any(windows, target_os = "linux")))]
    false
}

/// Solta a trava da instância única antes de o app relançar a si mesmo (a atualização que
/// troca o exe e abre o novo): a trava e o canal dos argumentos saem, e a próxima abertura
/// passa a ser a primeira. Esta instância continua rodando, sem receber as outras aberturas.
/// Sem a trava, não faz nada.
pub fn release_single_instance() {
    if RELEASED.swap(true, Ordering::SeqCst) {
        return;
    }
    platform::unlock();
    let served = SERVED.lock().ok().and_then(|mut s| s.take());
    if let Some(channel) = served {
        platform::stop_serving(channel);
    }
}

/// Trava de novo depois de uma soltura que não levou a outra abertura (o reabrir como
/// administrador recusado no UAC): a trava e o canal voltam como estavam. Sem trava antes, ou
/// com outra abertura já com ela (que abriu no meio), não faz nada.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn reclaim_single_instance() {
    let Some((lock_name, mode, exact, channel, second)) = CLAIM.lock().ok().and_then(|c| c.clone()) else { return };
    if !RELEASED.load(Ordering::SeqCst) {
        return;
    }
    RELEASED.store(false, Ordering::SeqCst);
    STOPPED.store(false, Ordering::SeqCst);
    if !platform::lock(&lock_name, mode, exact) {
        // Outra abertura ficou com a trava enquanto estava solta: ela é a primeira agora.
        RELEASED.store(true, Ordering::SeqCst);
        return;
    }
    if second == SecondInstance::Forward {
        platform::serve(channel);
        if let Ok(mut served) = SERVED.lock() {
            *served = Some(channel);
        }
    }
}

/// O `Ui` passa a receber os argumentos (o `run` chama ao começar): os que chegaram antes
/// saem agora.
pub(crate) fn attach(poster: aylis_core::Poster) {
    let Ok(mut inbox) = INBOX.lock() else { return };
    for (args, token) in std::mem::take(&mut inbox.1) {
        poster.post(move |ui| ui.fire_second_instance_with_token(args, token));
    }
    inbox.0 = Some(poster);
}

/// Chegaram os argumentos de outra abertura.
fn deliver(text: &str) {
    let (args, token) = decode_message(text);
    let Ok(mut inbox) = INBOX.lock() else { return };
    match &inbox.0 {
        Some(poster) => poster.post(move |ui| ui.fire_second_instance_with_token(args, token)),
        None => inbox.1.push((args, token)),
    }
}

/// O usuário deste processo (o nome do canal e da trava `user`).
fn user_name() -> String {
    std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default()
}

/// FNV-1a: o mesmo número nas duas aberturas (o `DefaultHasher` pode mudar entre versões).
fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

/// Os argumentos como vão pelo canal: separados por NUL (que um argumento não tem).
fn encode(args: &[String]) -> String {
    args.join("\0")
}

/// O pedido inteiro: o token de ativação desta abertura, quando há ([`TOKEN_MARK`], o token e
/// um NUL), e os argumentos.
#[cfg_attr(windows, allow(dead_code))]
fn encode_message(args: &[String], token: Option<&str>) -> String {
    match token.map(str::trim).filter(|t| !t.is_empty() && !t.contains('\0')) {
        Some(token) => format!("{TOKEN_MARK}{token}\0{}", encode(args)),
        None => encode(args),
    }
}

/// Separa o token de ativação (se veio) dos argumentos. Sem a marca, o pedido é só a lista.
fn decode_message(text: &str) -> Arrival {
    let (token, rest) = match text.strip_prefix(TOKEN_MARK) {
        Some(tail) => match tail.split_once('\0') {
            Some((token, rest)) => (Some(token.to_string()), rest),
            None => (Some(tail.to_string()), ""),
        },
        None => (None, text),
    };
    let args = if rest.is_empty() { Vec::new() } else { rest.split('\0').map(str::to_string).collect() };
    (args, token.filter(|t| !t.trim().is_empty()))
}

/// O token de ativação com que esta abertura começou (no Wayland, o `XDG_ACTIVATION_TOKEN`:
/// quem abriu o app deu o direito de ativar uma janela), para a primeira vir para a frente com
/// ele. Fora do Linux, nenhum.
#[cfg_attr(not(all(target_os = "linux", not(target_os = "android"))), allow(dead_code))]
fn own_activation_token() -> Option<String> {
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    return std::env::var("XDG_ACTIVATION_TOKEN").ok().filter(|t| !t.trim().is_empty());
    #[allow(unreachable_code)]
    None
}

/// Lê um pedido do canal (até o limite).
fn read_message(mut stream: impl Read) -> String {
    let mut bytes = Vec::new();
    let _ = (&mut stream).take(MAX_MESSAGE).read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(windows)]
mod platform {
    use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_PIPE_CONNECTED, GetLastError, HANDLE, WIN32_ERROR};
    use windows::Win32::Security::{
        ACCESS_ALLOWED_ACE, ACE_FLAGS, ACL, ACL_REVISION, AddAccessAllowedAce, AddMandatoryAce, CreateWellKnownSid, GetLengthSid, GetTokenInformation, InitializeAcl,
        InitializeSecurityDescriptor, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, SECURITY_DESCRIPTOR, SECURITY_MAX_SID_SIZE, SetSecurityDescriptorDacl,
        SetSecurityDescriptorSacl, TOKEN_QUERY, TOKEN_USER, TokenUser, WELL_KNOWN_SID_TYPE, WinLocalSystemSid, WinMediumLabelSid,
    };
    use windows::Win32::System::SystemServices::{SECURITY_DESCRIPTOR_REVISION, SYSTEM_MANDATORY_LABEL_NO_WRITE_UP};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND};
    use windows::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::core::HSTRING;

    use super::*;

    fn pipe_name(channel: u64) -> String {
        format!(r"\\.\pipe\aylis-single-{channel:016x}")
    }

    /// A segurança da trava e do canal: só o mesmo usuário (o SID do token) e o sistema, em
    /// qualquer nível de integridade. Sem ela, a segurança padrão do token de quem cria vale, e
    /// a cópia elevada (o "Executar como administrador") criava a trava e o pipe com os
    /// administradores de dono e o rótulo alto: a cópia comum do mesmo usuário não abria o pipe
    /// (acesso negado) e saía sem entregar os argumentos. O rótulo médio "sem escrita para cima"
    /// deixa a cópia comum (média) escrever, e mantém de fora os processos de integridade baixa
    /// (as caixas de areia). Os outros usuários continuam sem acesso (a trava `machine` deles
    /// segue valendo: acesso negado conta como "já aberta").
    pub(super) struct OwnerOnly {
        descriptor: Box<SECURITY_DESCRIPTOR>,
        // As listas e os SIDs para onde o descritor aponta (vivem com ele).
        _dacl: Vec<u64>,
        _sacl: Vec<u64>,
        /// O SID com acesso (os testes conferem).
        #[cfg_attr(not(test), allow(dead_code))]
        pub(super) user: Vec<u8>,
        _system: Vec<u8>,
        _label: Vec<u8>,
    }

    impl OwnerOnly {
        /// O descritor para o usuário deste processo (`None`: o token não respondeu; vale a
        /// segurança padrão).
        pub(super) fn new() -> Option<Self> {
            Self::for_user(current_user()?)
        }

        /// O descritor que dá acesso a `user` (um SID em bytes) e ao sistema.
        pub(super) fn for_user(mut user: Vec<u8>) -> Option<Self> {
            let mut system = well_known(WinLocalSystemSid)?;
            let mut label = well_known(WinMediumLabelSid)?;
            let ace = std::mem::size_of::<ACCESS_ALLOWED_ACE>() - std::mem::size_of::<u32>();
            let dacl_size = std::mem::size_of::<ACL>() + 2 * ace + user.len() + system.len();
            let sacl_size = std::mem::size_of::<ACL>() + ace + label.len();
            // Em `u64`: a lista pede o alinhamento de 4 bytes.
            let mut dacl = vec![0u64; dacl_size.div_ceil(8)];
            let mut sacl = vec![0u64; sacl_size.div_ceil(8)];
            let mut descriptor = Box::new(SECURITY_DESCRIPTOR::default());
            // SAFETY: as listas têm o tamanho calculado para as entradas (o cabeçalho e os SIDs);
            // os SIDs, as listas e o descritor ficam no `OwnerOnly`, que vive enquanto o
            // descritor é usado (e o `Box`/`Vec` não mudam de lugar ao mover a struct).
            unsafe {
                let dacl_ptr = dacl.as_mut_ptr().cast::<ACL>();
                let sacl_ptr = sacl.as_mut_ptr().cast::<ACL>();
                InitializeAcl(dacl_ptr, (dacl.len() * 8) as u32, ACL_REVISION).ok()?;
                AddAccessAllowedAce(dacl_ptr, ACL_REVISION, GENERIC_ALL, PSID(user.as_mut_ptr().cast())).ok()?;
                AddAccessAllowedAce(dacl_ptr, ACL_REVISION, GENERIC_ALL, PSID(system.as_mut_ptr().cast())).ok()?;
                InitializeAcl(sacl_ptr, (sacl.len() * 8) as u32, ACL_REVISION).ok()?;
                AddMandatoryAce(sacl_ptr, ACL_REVISION, ACE_FLAGS(0), SYSTEM_MANDATORY_LABEL_NO_WRITE_UP, PSID(label.as_mut_ptr().cast())).ok()?;
                let sd = PSECURITY_DESCRIPTOR((&mut *descriptor as *mut SECURITY_DESCRIPTOR).cast());
                InitializeSecurityDescriptor(sd, SECURITY_DESCRIPTOR_REVISION).ok()?;
                SetSecurityDescriptorDacl(sd, true, Some(dacl_ptr), false).ok()?;
                SetSecurityDescriptorSacl(sd, true, Some(sacl_ptr), false).ok()?;
            }
            Some(OwnerOnly { descriptor, _dacl: dacl, _sacl: sacl, user, _system: system, _label: label })
        }

        /// Os atributos para o `CreateMutexW` e o `CreateNamedPipeW` (valem enquanto `self`).
        pub(super) fn attributes(&self) -> SECURITY_ATTRIBUTES {
            SECURITY_ATTRIBUTES {
                nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: (&*self.descriptor as *const SECURITY_DESCRIPTOR).cast_mut().cast(),
                bInheritHandle: false.into(),
            }
        }

        /// O descritor, para conferir (os testes).
        #[cfg(test)]
        pub(super) fn descriptor(&self) -> PSECURITY_DESCRIPTOR {
            PSECURITY_DESCRIPTOR((&*self.descriptor as *const SECURITY_DESCRIPTOR).cast_mut().cast())
        }
    }

    /// O `GENERIC_ALL` (todo acesso ao objeto).
    const GENERIC_ALL: u32 = 0x1000_0000;

    /// O SID do usuário deste processo, em bytes (o `TokenUser` do token).
    pub(super) fn current_user() -> Option<Vec<u8>> {
        let mut token = HANDLE::default();
        // SAFETY: abre o token deste processo só para ler, lê o `TOKEN_USER` num buffer do
        // tamanho medido, copia o SID e fecha o token.
        unsafe {
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
            let mut size = 0u32;
            let _ = GetTokenInformation(token, TokenUser, None, 0, &mut size);
            let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
            let read = GetTokenInformation(token, TokenUser, Some(buffer.as_mut_ptr().cast()), (buffer.len() * 8) as u32, &mut size);
            let _ = windows::Win32::Foundation::CloseHandle(token);
            read.ok()?;
            let info = &*(buffer.as_ptr().cast::<TOKEN_USER>());
            let sid = info.User.Sid;
            let len = GetLengthSid(sid) as usize;
            Some(std::slice::from_raw_parts(sid.0.cast::<u8>(), len).to_vec())
        }
    }

    /// Um SID conhecido (o sistema, o rótulo médio), em bytes.
    pub(super) fn well_known(kind: WELL_KNOWN_SID_TYPE) -> Option<Vec<u8>> {
        let mut buffer = vec![0u8; SECURITY_MAX_SID_SIZE as usize];
        let mut size = buffer.len() as u32;
        // SAFETY: o buffer tem o tamanho máximo de um SID, informado em `size`.
        unsafe { CreateWellKnownSid(kind, None, Some(PSID(buffer.as_mut_ptr().cast())), &mut size).ok()? };
        buffer.truncate(size as usize);
        Some(buffer)
    }

    /// Quem é a primeira pelo que o `CreateMutexW` respondeu: criou agora (sem
    /// `ERROR_ALREADY_EXISTS`), esta. Já existia, ou não deu para abrir (acesso negado: a cópia
    /// do mesmo usuário em outro nível de integridade com a segurança antiga, a de outro usuário
    /// com `machine`, outro programa com o mesmo nome), a outra está aberta.
    pub(super) fn mutex_claimed(result: Result<(), WIN32_ERROR>, last_error: WIN32_ERROR) -> bool {
        match result {
            Ok(()) => last_error != ERROR_ALREADY_EXISTS,
            Err(e) if e == ERROR_ACCESS_DENIED => false,
            Err(_) => false,
        }
    }

    /// O handle do mutex deste processo (aberto até o fim, ou até a soltura).
    static MUTEX: std::sync::Mutex<Option<usize>> = std::sync::Mutex::new(None);

    /// O mutex com nome: o primeiro a criar fica com ele até o processo acabar. No `Global\`,
    /// vale entre as sessões (o RDP e o console do mesmo usuário, ou de todos com `machine`).
    /// `exact`: o nome do projeto, como está (com ou sem o `Global\`).
    pub(super) fn lock(name: &str, _mode: SingleInstance, exact: bool) -> bool {
        let full = if exact { name.to_string() } else { format!(r"Global\{name}") };
        let security = OwnerOnly::new();
        let attributes = security.as_ref().map(OwnerOnly::attributes);
        // SAFETY: cria (ou abre) o mutex com os atributos acima, que vivem até o fim da chamada; o
        // handle fica aberto de propósito até o fim do processo (ou até o `unlock`), e o da
        // segunda abertura também, que logo sai.
        unsafe {
            let created = CreateMutexW(attributes.as_ref().map(|a| a as *const SECURITY_ATTRIBUTES), false, &HSTRING::from(full));
            let last = GetLastError();
            let result = created.as_ref().map(|_| ()).map_err(|e| WIN32_ERROR::from_error(e).unwrap_or(last));
            let claimed = mutex_claimed(result, last);
            if let (true, Ok(handle)) = (claimed, created) {
                if let Ok(mut m) = MUTEX.lock() {
                    *m = Some(handle.0 as usize);
                }
            }
            claimed
        }
    }

    /// Fecha o mutex: com o último handle fechado, o nome fica livre para a próxima abertura.
    pub(super) fn unlock() {
        let handle = MUTEX.lock().ok().and_then(|mut m| m.take());
        if let Some(handle) = handle {
            // SAFETY: o handle é o do mutex criado no `lock`, fechado uma vez só (saiu do `MUTEX`).
            let _ = unsafe { windows::Win32::Foundation::CloseHandle(HANDLE(handle as *mut _)) };
        }
    }

    /// Acorda a thread do canal (parada no `ConnectNamedPipe`) para ela fechar o pipe e sair: a
    /// próxima abertura cria o pipe dela como o primeiro.
    pub(super) fn stop_serving(channel: u64) {
        let _ = std::fs::OpenOptions::new().write(true).open(pipe_name(channel));
        // Espera a thread fechar o pipe (até 1 s): quem relança logo depois já acha o nome livre.
        for _ in 0..50 {
            if super::STOPPED.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    fn create(name: &HSTRING, first: bool) -> Option<HANDLE> {
        let open = if first { PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE } else { PIPE_ACCESS_INBOUND };
        // Só o mesmo usuário (em qualquer nível de integridade) e o sistema escrevem
        // ([`OwnerOnly`]); sem o descritor, a segurança padrão.
        let security = OwnerOnly::new();
        let attributes = security.as_ref().map(OwnerOnly::attributes);
        // SAFETY: cria o pipe com um nome válido; quem recebe o handle fecha. Os atributos e o
        // descritor vivem até o fim da chamada.
        let handle = unsafe {
            CreateNamedPipeW(
                name,
                open,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                0,
                MAX_MESSAGE as u32,
                0,
                attributes.as_ref().map(|a| a as *const SECURITY_ATTRIBUTES),
            )
        };
        (!handle.is_invalid()).then_some(handle)
    }

    /// Espera as outras aberturas numa thread (parada no `ConnectNamedPipe`). A primeira
    /// instância do pipe nasce aqui, antes de a thread começar: a segunda abertura logo depois já
    /// acha o pipe.
    pub(super) fn serve(channel: u64) {
        let name = HSTRING::from(pipe_name(channel));
        let Some(first) = create(&name, true) else { return };
        let first = first.0 as usize;
        let _ = std::thread::Builder::new().name("aylis-single-instance".into()).spawn(move || {
            let mut current = HANDLE(first as *mut _);
            loop {
                // SAFETY: o handle é um pipe criado aqui e ainda aberto.
                let connected = unsafe { ConnectNamedPipe(current, None) };
                let connected = connected.is_ok() || connected.is_err_and(|e| e.code() == ERROR_PIPE_CONNECTED.to_hresult());
                // Solta (`release_single_instance`): fecha o pipe sem abrir o próximo.
                if super::RELEASED.load(Ordering::SeqCst) {
                    // SAFETY: o handle é o pipe criado aqui, fechado uma vez só.
                    let _ = unsafe { windows::Win32::Foundation::CloseHandle(current) };
                    super::STOPPED.store(true, Ordering::SeqCst);
                    return;
                }
                let Some(next) = create(&name, false) else { return };
                // SAFETY: o `File` fica dono do handle do pipe (e fecha ao sair do escopo).
                let file = unsafe { <std::fs::File as std::os::windows::io::FromRawHandle>::from_raw_handle(current.0) };
                current = next;
                if connected {
                    deliver(&read_message(file));
                }
            }
        });
    }

    /// Entrega os argumentos à primeira instância (que pode estar subindo: espera o pipe até 3 s).
    pub(super) fn forward(channel: u64, args: &[String]) -> bool {
        let name = pipe_name(channel);
        for _ in 0..60 {
            match std::fs::OpenOptions::new().write(true).open(&name) {
                Ok(mut pipe) => {
                    // A primeira pode vir para a frente (o Windows só deixa quem está em primeiro plano).
                    // SAFETY: sem ponteiros; só libera o primeiro plano para outro processo.
                    unsafe {
                        let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(windows::Win32::UI::WindowsAndMessaging::ASFW_ANY);
                    }
                    return pipe.write_all(encode(args).as_bytes()).is_ok();
                }
                // Ocupado (231) ou ainda não criado (2): espera um pouco.
                Err(e) if matches!(e.raw_os_error(), Some(231 | 2)) => std::thread::sleep(std::time::Duration::from_millis(50)),
                // Sem acesso (5): o pipe é de outro usuário.
                Err(_) => return false,
            }
        }
        false
    }
}

#[cfg(unix)]
mod platform {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;

    use super::*;

    /// A pasta do usuário: o `XDG_RUNTIME_DIR` (só dele) ou `/tmp/aylis-<usuário>`, criada só
    /// para ele (0700).
    fn user_dir() -> PathBuf {
        if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|d| d.is_dir()) {
            return dir;
        }
        let dir = std::env::temp_dir().join(format!("aylis-{}", user_name()));
        let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir);
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
        dir
    }

    fn socket(channel: u64) -> PathBuf {
        user_dir().join(format!("aylis-single-{channel:016x}.sock"))
    }

    /// O arquivo travado deste processo (até o fim, ou até a soltura).
    static LOCKED: std::sync::Mutex<Option<std::fs::File>> = std::sync::Mutex::new(None);

    /// O arquivo travado até o fim do processo: na pasta do usuário (`user`) ou em `/tmp`
    /// (`machine`, para todos). O nome do projeto (`exact`) sem as barras.
    pub(super) fn lock(name: &str, mode: SingleInstance, exact: bool) -> bool {
        let dir = if mode == SingleInstance::Machine { std::env::temp_dir() } else { user_dir() };
        let name = if exact { name.replace(['/', '\\'], "-") } else { name.to_string() };
        let Ok(file) = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join(format!("{name}.lock"))) else {
            // Sem como travar (o arquivo é de outro usuário, sem escrita): a outra está aberta.
            return false;
        };
        if mode == SingleInstance::Machine {
            let _ = file.set_permissions(std::fs::Permissions::from_mode(0o666));
        }
        match file.try_lock() {
            Ok(()) => {
                // Fica aberto (e travado) até o processo acabar, ou até o `unlock`.
                if let Ok(mut l) = LOCKED.lock() {
                    *l = Some(file);
                }
                true
            }
            Err(_) => false,
        }
    }

    /// Fecha o arquivo travado: a trava sai com ele.
    pub(super) fn unlock() {
        let file = LOCKED.lock().ok().and_then(|mut l| l.take());
        drop(file);
    }

    /// Acorda a thread do canal (parada no `accept`) para ela sair, e tira o socket do disco: a
    /// próxima abertura cria o dela.
    pub(super) fn stop_serving(channel: u64) {
        let path = socket(channel);
        let _ = UnixStream::connect(&path);
        let _ = std::fs::remove_file(&path);
    }

    pub(super) fn serve(channel: u64) {
        let path = socket(channel);
        // O socket de uma abertura que caiu fica no disco: a trava acima diz que não há outra.
        let _ = std::fs::remove_file(&path);
        let Ok(listener) = UnixListener::bind(&path) else { return };
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        let _ = std::thread::Builder::new().name("aylis-single-instance".into()).spawn(move || {
            for stream in listener.incoming().flatten() {
                // Solta (`release_single_instance`): o socket fecha com a thread.
                if super::RELEASED.load(Ordering::SeqCst) {
                    super::STOPPED.store(true, Ordering::SeqCst);
                    return;
                }
                deliver(&read_message(stream));
            }
        });
    }

    pub(super) fn forward(channel: u64, args: &[String]) -> bool {
        let path = socket(channel);
        for _ in 0..60 {
            match UnixStream::connect(&path) {
                // No Wayland, o token desta abertura vai junto: a primeira usa para vir para a
                // frente (sem ele, o compositor só marca a janela).
                Ok(mut stream) => return stream.write_all(encode_message(args, own_activation_token().as_deref()).as_bytes()).is_ok(),
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arguments_go_through_the_channel_as_they_are() {
        let args = vec!["--abrir".to_string(), String::new(), "C:\\pasta; com ponto e vírgula\\a b.txt".to_string()];
        let text = encode(&args);
        let back: Vec<String> = text.split('\0').map(str::to_string).collect();
        assert_eq!(back, args);
        assert_eq!(hash(b"app|user"), hash(b"app|user"));
        assert_ne!(hash(b"app|user"), hash(b"app|outro"));
        // Sem token, o pedido é só a lista (como antes).
        assert_eq!(encode_message(&args, None), text);
        assert_eq!(decode_message(&text), (args.clone(), None));
    }

    /// O token de ativação da segunda abertura (Wayland) vai à frente dos argumentos e volta
    /// separado; os argumentos chegam inteiros, mesmo a lista vazia.
    #[test]
    fn the_activation_token_goes_with_the_arguments() {
        let args = vec!["--abrir".to_string(), "a b.txt".to_string()];
        let text = encode_message(&args, Some("gnome-shell/aylis/1234_TIME5678"));
        assert_eq!(decode_message(&text), (args, Some("gnome-shell/aylis/1234_TIME5678".to_string())));
        assert_eq!(decode_message(&encode_message(&[], Some("t"))), (Vec::new(), Some("t".to_string())));
        // Token vazio (ou com NUL) não vai.
        assert_eq!(encode_message(&["x".to_string()], Some("  ")), "x");
        assert_eq!(encode_message(&["x".to_string()], Some("a\0b")), "x");
        assert_eq!(decode_message("x"), (vec!["x".to_string()], None));
    }

    /// A trava e o canal com a segurança própria: o SID do usuário deste processo e o do sistema
    /// na DACL, com acesso total; outro SID (o "Todos", o de outro usuário) fora; e o rótulo
    /// médio "sem escrita para cima" no SACL (a cópia comum escreve no pipe da cópia elevada).
    /// A conferência com uma cópia elevada de verdade é manual (pede o UAC).
    #[cfg(windows)]
    #[test]
    fn the_lock_security_lets_only_the_same_user_in_at_any_integrity_level() {
        use windows::Win32::Security::{ACCESS_ALLOWED_ACE, ACL, EqualSid, GetAce, GetSecurityDescriptorDacl, GetSecurityDescriptorSacl, PSID, WinLocalSystemSid, WinMediumLabelSid, WinWorldSid};
        use windows::Win32::System::SystemServices::{ACCESS_ALLOWED_ACE_TYPE, SYSTEM_MANDATORY_LABEL_ACE_TYPE, SYSTEM_MANDATORY_LABEL_NO_WRITE_UP};
        let security = platform::OwnerOnly::new().expect("o descritor do usuário");
        let mut user = platform::current_user().unwrap();
        assert_eq!(security.user, user);
        let system = platform::well_known(WinLocalSystemSid).unwrap();
        let everyone = platform::well_known(WinWorldSid).unwrap();
        let medium = platform::well_known(WinMediumLabelSid).unwrap();
        // As entradas de uma lista: (tipo, máscara, SID em bytes).
        let entries = |list: *mut ACL| -> Vec<(u32, u32, Vec<u8>)> {
            // SAFETY: a lista é a do descritor vivo; cada entrada tem o SID logo depois da máscara.
            unsafe {
                (0..u32::from((*list).AceCount))
                    .map(|i| {
                        let mut ace = std::ptr::null_mut();
                        GetAce(list, i, &mut ace).unwrap();
                        let ace = &*(ace as *const ACCESS_ALLOWED_ACE);
                        let sid = PSID((&ace.SidStart as *const u32).cast_mut().cast());
                        let len = windows::Win32::Security::GetLengthSid(sid) as usize;
                        (u32::from(ace.Header.AceType), ace.Mask, std::slice::from_raw_parts(sid.0.cast::<u8>(), len).to_vec())
                    })
                    .collect()
            }
        };
        let (mut present, mut defaulted) = (windows::core::BOOL(0), windows::core::BOOL(0));
        let mut dacl: *mut ACL = std::ptr::null_mut();
        let mut sacl: *mut ACL = std::ptr::null_mut();
        // SAFETY: lê as listas do descritor vivo (`security`).
        unsafe {
            GetSecurityDescriptorDacl(security.descriptor(), &mut present, &mut dacl, &mut defaulted).unwrap();
            assert!(present.as_bool() && !dacl.is_null(), "com DACL própria (sem ela, todos teriam acesso)");
            GetSecurityDescriptorSacl(security.descriptor(), &mut present, &mut sacl, &mut defaulted).unwrap();
            assert!(present.as_bool() && !sacl.is_null());
        }
        let allowed = entries(dacl);
        assert!(allowed.iter().all(|(kind, mask, _)| *kind == ACCESS_ALLOWED_ACE_TYPE && *mask == 0x1000_0000), "{allowed:?}");
        let sids: Vec<&Vec<u8>> = allowed.iter().map(|(_, _, sid)| sid).collect();
        assert!(sids.contains(&&user), "o usuário deste processo");
        assert!(sids.contains(&&system), "o sistema");
        assert!(!sids.contains(&&everyone), "o \"Todos\" fora");
        assert_eq!(sids.len(), 2, "ninguém mais");
        // Um SID de outro usuário (o mesmo domínio, outro número no fim) não está; o `EqualSid`
        // do sistema concorda com a comparação dos bytes.
        let mut other = user.clone();
        *other.last_mut().unwrap() ^= 0x5A;
        assert!(!sids.contains(&&other));
        // SAFETY: os dois SIDs são válidos, em bytes que vivem até o fim da chamada.
        unsafe {
            assert!(EqualSid(PSID(user.as_mut_ptr().cast()), PSID(user.clone().as_mut_ptr().cast())).is_ok());
            assert!(EqualSid(PSID(user.as_mut_ptr().cast()), PSID(other.clone().as_mut_ptr().cast())).is_err());
        }
        let labels = entries(sacl);
        assert_eq!(labels.len(), 1, "{labels:?}");
        assert_eq!(labels[0].0, SYSTEM_MANDATORY_LABEL_ACE_TYPE);
        assert_eq!(labels[0].1, SYSTEM_MANDATORY_LABEL_NO_WRITE_UP);
        assert_eq!(labels[0].2, medium, "o rótulo médio");
        // O descritor de outro usuário dá acesso a ele, não a este.
        let theirs = platform::OwnerOnly::for_user(other.clone()).unwrap();
        assert_eq!(theirs.user, other);
        assert_ne!(theirs.user, user);
    }

    /// Acesso negado ao abrir o mutex conta como "já aberta" (a segunda abertura avisa e sai),
    /// como o nome que já existia; só o criado agora é a primeira.
    #[cfg(windows)]
    #[test]
    fn access_denied_on_the_mutex_means_it_is_already_open() {
        use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_INVALID_NAME, ERROR_SUCCESS};
        assert!(platform::mutex_claimed(Ok(()), ERROR_SUCCESS), "criado agora");
        assert!(!platform::mutex_claimed(Ok(()), ERROR_ALREADY_EXISTS), "já existia");
        assert!(!platform::mutex_claimed(Err(ERROR_ACCESS_DENIED), ERROR_ACCESS_DENIED), "acesso negado: a outra está aberta");
        assert!(!platform::mutex_claimed(Err(ERROR_INVALID_NAME), ERROR_INVALID_NAME));
    }

    /// O identificador do app nos dois processos do teste abaixo (único por rodada).
    const APP_ENV: &str = "AYLIS_SINGLE_INSTANCE_TEST_APP";

    /// A trava é uma por processo (a soltura para o canal de quem travou): os testes que travam
    /// rodam um por vez.
    static SERIAL: Mutex<()> = Mutex::new(());

    /// A segunda abertura de verdade, noutro processo (este mesmo executável de teste, rodando só
    /// o `second_instance_helper`): ela entrega os argumentos e sai; a primeira recebe pelo
    /// `Ui`, sem janela.
    #[test]
    fn the_second_instance_hands_its_arguments_to_the_first() {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let app = format!("dev.aylis.single-test-{}", std::process::id());
        assert!(claim_single_instance(SingleInstance::User, &app), "a primeira abertura segue");
        let mut ui = aylis_core::Ui::new();
        attach(ui.poster());
        // Um `UrlScheme` ligado na primeira: o link da segunda chega no canal dos links (o
        // `on_link`), além do `on_second_instance`.
        #[cfg(windows)]
        let links = {
            let (tx, rx) = std::sync::mpsc::channel::<String>();
            let tx = Mutex::new(tx);
            crate::url_scheme::receive(Box::new(move |url| {
                let _ = tx.lock().map(|t| t.send(url));
            }));
            // A thread do canal dos links cria o pipe dela.
            std::thread::sleep(std::time::Duration::from_millis(200));
            rx
        };
        let exe = std::env::current_exe().unwrap();
        let status = std::process::Command::new(exe)
            .args(["--exact", "single_instance::tests::second_instance_helper", "--ignored", "--nocapture", "--test-threads=1", "testeaylis://pedido/42"])
            .env(APP_ENV, &app)
            .status()
            .unwrap();
        assert!(status.success(), "a segunda abertura falhou: {status}");
        let started = std::time::Instant::now();
        while ui.second_instance_args().is_empty() && started.elapsed().as_secs() < 10 {
            ui.process_posted();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        // O executável de teste recebe os argumentos do filtro: eles chegam inteiros, na ordem.
        let args = ui.second_instance_args().to_vec();
        assert!(args.iter().any(|a| a == "single_instance::tests::second_instance_helper"), "{args:?}");
        assert!(args.iter().any(|a| a == "--test-threads=1"), "{args:?}");
        #[cfg(windows)]
        assert_eq!(links.recv_timeout(std::time::Duration::from_secs(10)).as_deref(), Ok("testeaylis://pedido/42"), "o link chega no canal dos links");
    }

    #[test]
    #[ignore = "a segunda abertura do teste acima, noutro processo"]
    fn second_instance_helper() {
        let Ok(app) = std::env::var(APP_ENV) else { return };
        assert!(!claim_single_instance(SingleInstance::User, &app), "com a primeira aberta, a segunda não segue");
    }

    /// A segunda abertura repassa a lista que o app deu (`send_to_first_instance`), no lugar da
    /// linha de comando, cada item inteiro.
    #[test]
    fn the_second_instance_can_send_another_list() {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let app = format!("dev.aylis.single-send-{}", std::process::id());
        assert!(claim_single_instance(SingleInstance::User, &app), "a primeira abertura segue");
        let mut ui = aylis_core::Ui::new();
        attach(ui.poster());
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "single_instance::tests::send_list_helper", "--ignored", "--nocapture", "--test-threads=1"])
            .env(APP_ENV, &app)
            .status()
            .unwrap();
        assert!(status.success(), "a segunda abertura falhou: {status}");
        let started = std::time::Instant::now();
        while ui.second_instance_args().is_empty() && started.elapsed().as_secs() < 10 {
            ui.process_posted();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(ui.second_instance_args(), ["abrir".to_string(), "pedido; 42".to_string()]);
    }

    #[test]
    #[ignore = "a segunda abertura do teste acima, noutro processo"]
    fn send_list_helper() {
        let Ok(app) = std::env::var(APP_ENV) else { return };
        aylis_core::platform::send_to_first_instance(vec!["abrir".into(), "pedido; 42".into()]);
        assert!(!claim_single_instance(SingleInstance::User, &app));
    }

    /// A trava com o nome do projeto, o que a outra abertura espera dela.
    const NAME_ENV: &str = "AYLIS_SINGLE_INSTANCE_TEST_NAME";
    const EXPECT_ENV: &str = "AYLIS_SINGLE_INSTANCE_TEST_EXPECT";

    /// Roda o `named_instance_helper` noutro processo: ele tenta a trava `name` calado e confere
    /// se seguiu como `expect` diz.
    fn other_opening(name: &str, expect: bool) -> std::time::Duration {
        let started = std::time::Instant::now();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "single_instance::tests::named_instance_helper", "--ignored", "--nocapture", "--test-threads=1"])
            .env(NAME_ENV, name)
            .env(EXPECT_ENV, if expect { "1" } else { "0" })
            .status()
            .unwrap();
        assert!(status.success(), "a outra abertura não fez o esperado ({expect}): {status}");
        started.elapsed()
    }

    /// O nome da trava escolhido pelo projeto, a segunda abertura calada e a soltura: com a
    /// trava, a outra abertura sai (sem esperar o canal, que a calada nem abre); solta, a outra
    /// passa a ser a primeira. Um teste só, porque a trava é do processo.
    #[test]
    fn the_named_lock_keeps_the_quiet_second_out_until_it_is_released() {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let name = format!("dev.aylis.single-named-{}", std::process::id());
        assert!(claim_single_instance_with(SingleInstance::User, "outro.app", &name, SecondInstance::Quiet), "a primeira segue");
        let took = other_opening(&name, false);
        // A calada não espera o canal (a que entrega espera até 3 s).
        assert!(took < std::time::Duration::from_secs(20), "{took:?}");
        release_single_instance();
        other_opening(&name, true);
    }

    #[test]
    #[ignore = "a outra abertura do teste acima, noutro processo"]
    fn named_instance_helper() {
        let (Ok(name), Ok(expect)) = (std::env::var(NAME_ENV), std::env::var(EXPECT_ENV)) else { return };
        let claimed = claim_single_instance_with(SingleInstance::User, "outro.app", &name, SecondInstance::Quiet);
        assert_eq!(claimed, expect == "1");
    }
}
