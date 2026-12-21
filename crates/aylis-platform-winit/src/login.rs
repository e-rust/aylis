//! Iniciar com o sistema ([`aylis_core::Ui::set_start_with_login`]): o app abre sozinho quando o
//! usuário entra. O mecanismo é do framework e a decisão é do app (uma opção nas preferências
//! dele); só o usuário atual, sem administrador.
//!
//! - **Windows:** o valor do app na chave `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`,
//!   com o caminho deste exe entre aspas. O nome do valor é o id do projeto, o mesmo que o
//!   instalador grava. Desligado pelo Gerenciador de Tarefas (o
//!   `Explorer\StartupApproved\Run`, com o primeiro byte ímpar), conta como desligado; ligar pelo
//!   app religa ali também.
//! - **Linux:** o `<app>.desktop` em `~/.config/autostart` (ou `$XDG_CONFIG_HOME/autostart`), o
//!   autostart do freedesktop que o GNOME, o KDE, o Cinnamon e o Xfce leem. O pacote com
//!   `publish.linux.autostart` instala o mesmo nome em `/etc/xdg/autostart` (todos os usuários):
//!   ele conta como ligado, e desligar grava no do usuário o `Hidden=true`, que o sobrepõe.
//! - **macOS:** o agente de login `~/Library/LaunchAgents/<app>.plist` (`RunAtLoad`), que o
//!   `launchd` abre no próximo login (conferir num Mac: `docs/testes-em-dispositivos.md`).
//! - **Celular e navegador:** não existe (o erro diz).
//!
//! O nome do app vem do projeto ([`set_app_identity`]); sem projeto, o nome do exe. Ligado quer
//! dizer que o registro aponta para este exe: o de uma cópia em outra pasta conta como
//! desligado, e ligar de novo passa a apontar para esta.
//!
//! Os argumentos ([`set_start_with_login_args`]) vão cada um inteiro, escapados para onde são
//! gravados, sem shell: as aspas e as barras do Windows (as regras do `CommandLineToArgvW`), as
//! aspas, as barras e o `%` do `Exec` do `.desktop`, e um `<string>` por argumento no
//! `ProgramArguments` do macOS.

use std::sync::Mutex;

/// O identificador do app (o nome do pacote) e o nome para as pessoas.
static IDENTITY: Mutex<Option<(String, String)>> = Mutex::new(None);

/// O app diz quem é (o `Application` e o `aylis-host` com o projeto, antes do `run`): o nome do
/// valor no registro, do `.desktop` e do agente de login. `id` só com letras, números, `.`,
/// `-` e `_` (o resto vira `-`).
pub fn set_app_identity(id: &str, name: &str) {
    let id = clean_id(id);
    if let Ok(mut identity) = IDENTITY.lock() {
        *identity = (!id.is_empty()).then(|| (id, name.trim().to_string()));
    }
}

/// O identificador só com letras, números, `.`, `-` e `_` (vira nome de arquivo e de valor).
fn clean_id(id: &str) -> String {
    let id: String = id.trim().chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '-' }).collect();
    id.trim_matches(|c| c == '-' || c == '.').to_string()
}

/// O identificador e o nome do app: os do projeto, ou o nome do exe.
#[cfg_attr(any(web, mobile), allow(dead_code))]
pub(crate) fn identity() -> (String, String) {
    if let Some(identity) = IDENTITY.lock().ok().and_then(|i| i.clone()) {
        return identity;
    }
    let stem = std::env::current_exe().ok().and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned())).unwrap_or_else(|| "app".into());
    (clean_id(&stem), stem)
}

/// O app abre sozinho quando o usuário entra no sistema (o registro aponta para este exe).
pub fn start_with_login() -> bool {
    #[cfg(not(any(web, mobile)))]
    {
        let Ok(exe) = std::env::current_exe() else { return false };
        return platform::registered(&identity().0, &exe.to_string_lossy());
    }
    #[allow(unreachable_code)]
    false
}

/// Liga (`true`) ou desliga a abertura do app com o login. Desligar o que não estava ligado
/// não é erro.
pub fn set_start_with_login(on: bool) -> Result<(), String> {
    set_start_with_login_args(on, &[])
}

/// Como o [`set_start_with_login`], com os argumentos com que o sistema abre o app.
pub fn set_start_with_login_args(on: bool, args: &[String]) -> Result<(), String> {
    #[cfg(not(any(web, mobile)))]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let (id, name) = identity();
        let result = if on { platform::register(&id, &name, &exe.to_string_lossy(), args) } else { platform::unregister(&id) };
        return result.map_err(|e| aylis_core::messages::tf("Não foi possível gravar o início com o sistema: {0}", &[&e]));
    }
    #[allow(unreachable_code)]
    {
        let _ = (on, args);
        Err(aylis_core::messages::t("Iniciar com o sistema não existe nesta plataforma."))
    }
}

/// A linha de comando do Windows: o exe e cada argumento, com as aspas e as barras das regras do
/// `CommandLineToArgvW` (o que o programa recebe é o argumento como foi dado).
#[cfg_attr(not(windows), allow(dead_code))]
fn windows_command(exe: &str, args: &[String]) -> String {
    if args.is_empty() {
        return format!("\"{exe}\"");
    }
    format!("\"{exe}\" {}", aylis_core::platform::windows_arguments(args))
}

/// O `Exec` do `.desktop`: cada parte entre aspas, com `"`, `` ` ``, `$` e `\` escapados (a
/// regra das aspas) e depois as barras de novo (a regra dos textos do arquivo, que vem antes);
/// o `%` vira `%%` (senão seria um código de campo). Sem quebra de linha.
#[cfg_attr(not(all(unix, not(target_os = "macos"), not(any(web, mobile)))), allow(dead_code))]
fn desktop_exec(exe: &str, args: &[String]) -> String {
    let quote = |part: &str| {
        let inner: String = part
            .chars()
            .filter(|c| !matches!(c, '\n' | '\r'))
            .flat_map(|c| match c {
                '"' | '`' | '$' => vec!['\\', c],
                '\\' => vec!['\\', '\\', '\\', '\\'],
                '%' => vec!['%', '%'],
                c => vec![c],
            })
            .collect();
        format!("\"{inner}\"")
    };
    std::iter::once(exe).chain(args.iter().map(String::as_str)).map(quote).collect::<Vec<_>>().join(" ")
}

/// O agente de login do macOS: o exe e cada argumento num `<string>` do `ProgramArguments`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn launch_agent(id: &str, exe: &str, args: &[String]) -> String {
    let xml = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let strings: String = std::iter::once(exe).chain(args.iter().map(String::as_str)).map(|a| format!("\t\t<string>{}</string>\n", xml(a))).collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n\t<key>Label</key>\n\t<string>{}</string>\n\t<key>ProgramArguments</key>\n\t<array>\n{strings}\t</array>\n\t<key>RunAtLoad</key>\n\t<true/>\n</dict>\n</plist>\n",
        xml(id)
    )
}

#[cfg(windows)]
mod platform {
    use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegGetValueW, RegSetValueExW,
    };
    use windows::core::{HSTRING, PCWSTR};

    const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    /// Onde o Gerenciador de Tarefas (a aba Aplicativos de inicialização) e as Configurações
    /// guardam o ligado/desligado de cada valor do `Run`, sem mexer nele.
    pub(super) const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";

    /// O valor do `StartupApproved`: o primeiro byte par (0x02, 0x06) é ligado; ímpar (0x03,
    /// 0x07: o Gerenciador de Tarefas desligou, com a hora nos 8 bytes seguintes), desligado.
    /// Sem o valor, ligado (o Windows só grava quando alguém mexe).
    pub(super) fn approved_flag(bytes: Option<&[u8]>) -> bool {
        bytes.and_then(|b| b.first()).is_none_or(|first| first & 1 == 0)
    }

    /// Os bytes do valor `id` na chave `key` (do usuário), se há.
    fn binary(key: &str, id: &str) -> Option<Vec<u8>> {
        use windows::Win32::System::Registry::RRF_RT_REG_BINARY;
        let (path, name) = (HSTRING::from(key), HSTRING::from(id));
        let mut size = 0u32;
        // SAFETY: a primeira chamada só mede; a segunda escreve em `buffer`, do tamanho medido.
        unsafe {
            RegGetValueW(HKEY_CURRENT_USER, &path, &name, RRF_RT_REG_BINARY, None, None, Some(&mut size)).ok().ok()?;
            let mut buffer = vec![0u8; size as usize];
            RegGetValueW(HKEY_CURRENT_USER, &path, &name, RRF_RT_REG_BINARY, None, Some(buffer.as_mut_ptr().cast()), Some(&mut size)).ok().ok()?;
            buffer.truncate(size as usize);
            Some(buffer)
        }
    }

    /// O início de `id` não foi desligado pelo Gerenciador de Tarefas (na chave `key`).
    pub(super) fn approved_in(key: &str, id: &str) -> bool {
        approved_flag(binary(key, id).as_deref())
    }

    /// Religa o início de `id` desligado pelo Gerenciador de Tarefas (grava 0x02 e zeros, como o
    /// próprio Windows ao religar). Sem o valor, não grava nada (já vale como ligado).
    pub(super) fn approve_in(key: &str, id: &str) -> Result<(), String> {
        use windows::Win32::System::Registry::REG_BINARY;
        if approved_in(key, id) {
            return Ok(());
        }
        let mut handle = HKEY::default();
        let on = [2u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        // SAFETY: abre (ou cria) a chave do usuário, grava os 12 bytes de `on` e a fecha.
        unsafe {
            RegCreateKeyExW(HKEY_CURRENT_USER, &HSTRING::from(key), None, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut handle, None)
                .ok()
                .map_err(|e| e.message())?;
            let result = RegSetValueExW(handle, &HSTRING::from(id), None, REG_BINARY, Some(&on)).ok().map_err(|e| e.message());
            let _ = RegCloseKey(handle);
            result
        }
    }

    /// Apaga o valor `id` da chave `key` do usuário (sem a chave ou o valor, nada).
    pub(super) fn delete_value(key: &str, id: &str) {
        let mut handle = HKEY::default();
        // SAFETY: abre a chave do usuário (se existe), apaga o valor e a fecha.
        unsafe {
            use windows::Win32::System::Registry::RegOpenKeyExW;
            if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(key), None, KEY_SET_VALUE, &mut handle).is_ok() {
                let _ = RegDeleteValueW(handle, &HSTRING::from(id));
                let _ = RegCloseKey(handle);
            }
        }
    }

    /// O comando gravado: o caminho do exe entre aspas (com espaço no caminho, sem aspas o
    /// Windows tentaria abrir só o começo) e os argumentos.
    pub(super) fn register(id: &str, _name: &str, exe: &str, args: &[String]) -> Result<(), String> {
        let mut key = HKEY::default();
        let wide: Vec<u16> = super::windows_command(exe, args).encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: chamadas do registro com ponteiros válidos durante a chamada; a chave é fechada
        // no fim. Os bytes são os do `wide`, que vive até o fim do bloco.
        unsafe {
            RegCreateKeyExW(HKEY_CURRENT_USER, &HSTRING::from(RUN), None, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut key, None)
                .ok()
                .map_err(|e| e.message())?;
            let bytes = std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2);
            let result = RegSetValueExW(key, &HSTRING::from(id), None, REG_SZ, Some(bytes)).ok().map_err(|e| e.message());
            let _ = RegCloseKey(key);
            result?;
        }
        // Desligado no Gerenciador de Tarefas: ligar pelo app religa ali também.
        approve_in(APPROVED, id)
    }

    pub(super) fn unregister(id: &str) -> Result<(), String> {
        let mut key = HKEY::default();
        // SAFETY: abre a chave `Run` do usuário para apagar o valor do app e a fecha no fim.
        unsafe {
            RegCreateKeyExW(HKEY_CURRENT_USER, &HSTRING::from(RUN), None, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut key, None)
                .ok()
                .map_err(|e| e.message())?;
            let deleted = RegDeleteValueW(key, &HSTRING::from(id));
            let _ = RegCloseKey(key);
            delete_value(APPROVED, id);
            if deleted == ERROR_FILE_NOT_FOUND { Ok(()) } else { deleted.ok().map_err(|e| e.message()) }
        }
    }

    /// O valor do app na chave `Run` (`None`: não há).
    fn value(id: &str) -> Option<String> {
        let (path, name) = (HSTRING::from(RUN), HSTRING::from(id));
        let mut size = 0u32;
        // SAFETY: a primeira chamada só mede; a segunda escreve em `buffer`, do tamanho medido.
        unsafe {
            RegGetValueW(HKEY_CURRENT_USER, &path, &name, RRF_RT_REG_SZ, None, None, Some(&mut size)).ok().ok()?;
            let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
            RegGetValueW(HKEY_CURRENT_USER, &path, &name, RRF_RT_REG_SZ, None, Some(buffer.as_mut_ptr().cast()), Some(&mut size)).ok().ok()?;
            let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
            Some(String::from_utf16_lossy(&buffer[..len]))
        }
    }

    /// O exe da linha gravada (entre aspas, ou até o primeiro espaço): os argumentos não contam.
    /// Desligado no Gerenciador de Tarefas (o `StartupApproved`), não abre: conta como desligado.
    pub(super) fn registered(id: &str, exe: &str) -> bool {
        approved_in(APPROVED, id) && value(id).is_some_and(|v| {
            let v = v.trim();
            let program = match v.strip_prefix('"') {
                Some(rest) => rest.split('"').next().unwrap_or_default(),
                None => v.split(' ').next().unwrap_or_default(),
            };
            program.eq_ignore_ascii_case(exe)
        })
    }
}

#[cfg(all(unix, not(any(web, mobile))))]
mod platform {
    use std::path::PathBuf;

    /// Onde fica o arquivo do app: o `.desktop` do autostart (Linux) ou o agente de login
    /// (macOS).
    fn file(id: &str) -> Option<PathBuf> {
        let home = std::env::var_os("HOME").map(PathBuf::from)?;
        #[cfg(target_os = "macos")]
        return Some(home.join("Library/LaunchAgents").join(format!("{id}.plist")));
        #[cfg(not(target_os = "macos"))]
        {
            let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".config"));
            Some(config.join("autostart").join(format!("{id}.desktop")))
        }
    }

    /// O texto do arquivo, apontando para `exe` com os argumentos.
    pub(super) fn contents(id: &str, name: &str, exe: &str, args: &[String]) -> String {
        #[cfg(target_os = "macos")]
        {
            let _ = name;
            super::launch_agent(id, exe, args)
        }
        #[cfg(not(target_os = "macos"))]
        {
            // O nome numa linha só.
            let name = if name.is_empty() { id } else { name };
            let name: String = name.chars().filter(|c| !c.is_control()).collect();
            format!("[Desktop Entry]\nType=Application\nName={name}\nExec={}\nX-GNOME-Autostart-enabled=true\n", super::desktop_exec(exe, args))
        }
    }

    pub(super) fn register(id: &str, name: &str, exe: &str, args: &[String]) -> Result<(), String> {
        let path = file(id).ok_or("sem HOME")?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(&path, contents(id, name, exe, args)).map_err(|e| e.to_string())
    }

    pub(super) fn unregister(id: &str) -> Result<(), String> {
        let Some(path) = file(id) else { return Ok(()) };
        // O do sistema (o pacote instalou para todos) só sai para este usuário pelo dele, com o
        // `Hidden=true` (a especificação do autostart).
        if system_entry(id).is_some() {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            return std::fs::write(&path, "[Desktop Entry]\nType=Application\nHidden=true\n").map_err(|e| e.to_string());
        }
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        }
    }

    /// O `.desktop` do autostart instalado pelo pacote para todos os usuários (nas pastas do
    /// `XDG_CONFIG_DIRS`; sem ela, `/etc/xdg`), ligado.
    #[cfg(not(target_os = "macos"))]
    fn system_entry(id: &str) -> Option<PathBuf> {
        let dirs = std::env::var("XDG_CONFIG_DIRS").ok().filter(|d| !d.trim().is_empty()).unwrap_or_else(|| "/etc/xdg".into());
        dirs.split(':')
            .filter(|d| d.starts_with('/'))
            .map(|d| PathBuf::from(d).join("autostart").join(format!("{id}.desktop")))
            .find(|p| std::fs::read_to_string(p).is_ok_and(|t| !hidden(&t)))
    }

    #[cfg(target_os = "macos")]
    fn system_entry(_id: &str) -> Option<PathBuf> {
        None
    }

    /// O `.desktop` desligado (`Hidden=true`, ou o `X-GNOME-Autostart-enabled=false` do GNOME).
    fn hidden(text: &str) -> bool {
        text.lines().map(str::trim).any(|l| l.eq_ignore_ascii_case("Hidden=true") || l.eq_ignore_ascii_case("X-GNOME-Autostart-enabled=false"))
    }

    /// A linha que diz o exe no arquivo: o começo do `Exec=` (Linux) ou o primeiro `<string>`
    /// do programa (macOS). O nome do app e os argumentos podem ter mudado desde a gravação; o
    /// exe é o que conta.
    fn exe_line(id: &str, exe: &str) -> String {
        let text = contents(id, "", exe, &[]);
        let wanted = |l: &&str| if cfg!(target_os = "macos") { l.trim().starts_with("<string>") && !l.contains(id) } else { l.starts_with("Exec=") };
        text.lines().find(wanted).unwrap_or_default().trim().to_string()
    }

    pub(super) fn registered(id: &str, exe: &str) -> bool {
        let Some(text) = file(id).and_then(|p| std::fs::read_to_string(p).ok()) else { return system_entry(id).is_some() };
        if !cfg!(target_os = "macos") && hidden(&text) {
            return false;
        }
        let line = exe_line(id, exe);
        if line.is_empty() {
            return false;
        }
        if cfg!(target_os = "macos") {
            return text.lines().any(|t| t.trim() == line);
        }
        text.lines().any(|t| t.trim() == line || t.trim().strip_prefix(line.as_str()).is_some_and(|rest| rest.starts_with(' ')))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A identidade do app é do processo: os testes que gravam rodam um por vez.
    static SERIAL: Mutex<()> = Mutex::new(());

    /// Liga, confere, desliga: o registro do usuário (ou o arquivo) com um nome único, apagado no
    /// fim. Desligar o que não está ligado não é erro.
    #[test]
    fn the_start_with_login_is_saved_read_back_and_removed() {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let id = format!("dev.aylis.login-test-{}", std::process::id());
        set_app_identity(&id, "Teste do login");
        assert!(!start_with_login(), "nasce desligado");
        set_start_with_login(true).unwrap();
        assert!(start_with_login(), "ligado aponta para este exe");
        set_start_with_login(true).unwrap();
        set_start_with_login(false).unwrap();
        assert!(!start_with_login(), "desligado");
        set_start_with_login(false).unwrap();
    }

    /// O pacote instalou o autostart para todos (pedido de um app de gravação): conta como
    /// ligado, desligar grava o `Hidden=true` do usuário, e ligar de novo volta a valer.
    #[cfg(all(target_os = "linux", not(mobile)))]
    #[test]
    fn the_system_autostart_counts_and_the_user_turns_it_off() {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("aylis-autostart-{}", std::process::id()));
        let (system, user) = (root.join("xdg"), root.join("config"));
        std::fs::create_dir_all(system.join("autostart")).unwrap();
        let id = "dev.aylis.system-autostart";
        std::fs::write(system.join("autostart").join(format!("{id}.desktop")), "[Desktop Entry]\nType=Application\nExec=/usr/bin/app\n").unwrap();
        let (old_dirs, old_home) = (std::env::var_os("XDG_CONFIG_DIRS"), std::env::var_os("XDG_CONFIG_HOME"));
        // SAFETY: os testes que leem estas variáveis seguram o `SERIAL`.
        unsafe {
            std::env::set_var("XDG_CONFIG_DIRS", &system);
            std::env::set_var("XDG_CONFIG_HOME", &user);
        }
        set_app_identity(id, "Gravador");
        let on = start_with_login();
        set_start_with_login(false).unwrap();
        let off = start_with_login();
        let user_file = std::fs::read_to_string(user.join("autostart").join(format!("{id}.desktop"))).unwrap_or_default();
        set_start_with_login(true).unwrap();
        let again = start_with_login();
        // SAFETY: como acima.
        unsafe {
            match old_dirs {
                Some(v) => std::env::set_var("XDG_CONFIG_DIRS", v),
                None => std::env::remove_var("XDG_CONFIG_DIRS"),
            }
            match old_home {
                Some(v) => std::env::set_var("XDG_CONFIG_HOME", v),
                None => std::env::remove_var("XDG_CONFIG_HOME"),
            }
        }
        let _ = std::fs::remove_dir_all(&root);
        assert!(on, "o do sistema conta como ligado");
        assert!(!off && user_file.contains("Hidden=true"), "desligado pelo usuário: {user_file}");
        assert!(again, "ligado de novo");
    }

    /// Os argumentos vão inteiros: no Windows, o `CommandLineToArgvW` devolve cada um como foi
    /// dado (com espaço, aspas, barras no fim); no `.desktop`, aspas, barras e `%` escapados; no
    /// macOS, um `<string>` por argumento.
    #[test]
    fn the_login_arguments_are_escaped_where_they_are_saved() {
        let args: Vec<String> = ["--minimizado", "C:\\pasta com espaço\\", "diz \"oi\"", "", "50%", "a\\\\\"b"].map(String::from).to_vec();
        let line = windows_command(r"C:\Program Files\App\app.exe", &args);
        #[cfg(windows)]
        {
            use windows::Win32::UI::Shell::CommandLineToArgvW;
            let wide = windows::core::HSTRING::from(line.as_str());
            let mut count = 0;
            // SAFETY: o texto termina em zero; a lista devolvida é lida e liberada com o `LocalFree`.
            let back: Vec<String> = unsafe {
                let list = CommandLineToArgvW(windows::core::PCWSTR(wide.as_ptr()), &mut count);
                let items = (0..count as usize).map(|i| (*list.add(i)).to_string().unwrap_or_default()).collect();
                let _ = windows::Win32::Foundation::LocalFree(Some(windows::Win32::Foundation::HLOCAL(list.cast())));
                items
            };
            assert_eq!(back[0], r"C:\Program Files\App\app.exe");
            assert_eq!(back[1..], args[..], "{line}");
        }
        assert!(line.starts_with("\"C:\\Program Files\\App\\app.exe\" --minimizado \"C:\\pasta com espaço\\\\\""), "{line}");
        let exec = desktop_exec("/opt/meu app/app", &["--x".into(), "50%".into(), "$HOME \"a\"".into(), "c:\\d".into()]);
        assert_eq!(exec, r#""/opt/meu app/app" "--x" "50%%" "\$HOME \"a\"" "c:\\\\d""#);
        let plist = launch_agent("dev.app", "/Applications/App.app/Contents/MacOS/app", &["--a".into(), "<b>".into()]);
        assert!(plist.contains("<string>/Applications/App.app/Contents/MacOS/app</string>\n\t\t<string>--a</string>\n\t\t<string>&lt;b&gt;</string>"), "{plist}");
    }

    /// Ligado com argumentos ainda conta como ligado (o exe é o que conta).
    #[test]
    fn the_start_with_login_with_arguments_still_points_to_this_exe() {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let id = format!("dev.aylis.login-args-{}", std::process::id());
        set_app_identity(&id, "Teste do login com argumentos");
        set_start_with_login_args(true, &["--minimizado".into(), "com espaço".into()]).unwrap();
        assert!(start_with_login());
        set_start_with_login(false).unwrap();
        assert!(!start_with_login());
    }

    /// O ligado/desligado do Gerenciador de Tarefas (o `StartupApproved`), numa chave de teste
    /// própria (nunca a do usuário), apagada no fim: 0x02/0x06 ligado, 0x03/0x07 desligado, sem o
    /// valor ligado; religar grava 0x02 e zeros.
    #[cfg(windows)]
    #[test]
    fn the_task_manager_switch_is_read_and_turned_back_on() {
        use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_BINARY, REG_OPTION_NON_VOLATILE, RegCloseKey, RegCreateKeyExW, RegDeleteKeyW, RegSetValueExW};
        use windows::core::{HSTRING, PCWSTR};
        let key = format!("Software\\aylis-test\\StartupApproved-{}", std::process::id());
        let id = "dev.aylis.approved-test";
        let write = |bytes: &[u8]| {
            let mut handle = HKEY::default();
            // SAFETY: cria a chave de teste do usuário, grava os bytes e a fecha.
            unsafe {
                RegCreateKeyExW(HKEY_CURRENT_USER, &HSTRING::from(key.as_str()), None, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut handle, None).ok().unwrap();
                RegSetValueExW(handle, &HSTRING::from(id), None, REG_BINARY, Some(bytes)).ok().unwrap();
                let _ = RegCloseKey(handle);
            }
        };
        let off_by_task_manager = [3u8, 0, 0, 0, 0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x01];
        assert!(platform::approved_in(&key, id), "sem o valor: ligado");
        write(&off_by_task_manager);
        assert!(!platform::approved_in(&key, id), "0x03: desligado");
        write(&[7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert!(!platform::approved_in(&key, id), "0x07: desligado");
        write(&[6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert!(platform::approved_in(&key, id), "0x06: ligado");
        write(&off_by_task_manager);
        platform::approve_in(&key, id).unwrap();
        assert!(platform::approved_in(&key, id), "religado");
        platform::delete_value(&key, id);
        assert!(platform::approved_in(&key, id), "apagado: ligado");
        // SAFETY: apaga só a chave de teste criada aqui (e a de cima, se ficou vazia).
        unsafe {
            let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &HSTRING::from(key.as_str()));
            let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &HSTRING::from("Software\\aylis-test"));
        }
        assert!(platform::approved_flag(None));
        assert!(platform::approved_flag(Some(&[2])));
        assert!(!platform::approved_flag(Some(&[3])));
    }

    #[test]
    fn the_identity_keeps_only_safe_characters() {
        let id = clean_id("  ../meu app/../x\\y  ");
        assert!(id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')), "{id}");
        assert!(!id.starts_with('.'), "{id}");
        assert_eq!(clean_id("dev.aylis.app"), "dev.aylis.app");
    }
}
