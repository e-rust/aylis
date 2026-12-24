//! O administrador ([`aylis_core::Ui::is_elevated`], [`aylis_core::Ui::relaunch_elevated`] e, sem
//! o `Ui`, [`crate::is_elevated`] e [`crate::relaunch_elevated`]): saber se o processo roda como
//! administrador e reabrir o app pedindo o administrador.
//!
//! - **Windows:** o token do processo (`TokenElevation`) e o `ShellExecuteExW` com o verbo
//!   `runas` (o UAC), com os argumentos separados e as aspas do `CommandLineToArgvW`
//!   ([`aylis_core::platform::windows_arguments`]). O mesmo caminho abre o instalador da
//!   atualização para todos (o `Updater`, pelo [`aylis_core::Ui::run_elevated`]).
//! - **Linux:** `is_elevated` é o root (o uid efetivo 0, do `/proc/self/status`); reabrir não
//!   existe (o `pkexec` pede uma política instalada para cada programa).
//! - **macOS:** `false` e erro (a conferir num Mac: o `AuthorizationExecuteWithPrivileges` saiu
//!   do sistema).

/// O processo roda como administrador.
pub(crate) fn is_elevated() -> bool {
    #[cfg(windows)]
    return windows_elevated();
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    return linux_root();
    #[allow(unreachable_code)]
    false
}

#[cfg(windows)]
fn windows_elevated() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    let mut token = HANDLE::default();
    let mut elevation = TOKEN_ELEVATION::default();
    let mut size = 0u32;
    // SAFETY: abre o token deste processo só para ler, lê o `TOKEN_ELEVATION` (do tamanho dele)
    // e fecha o token.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let read = GetTokenInformation(
            token,
            TokenElevation,
            Some((&mut elevation as *mut TOKEN_ELEVATION).cast()),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        );
        let _ = CloseHandle(token);
        read.is_ok() && elevation.TokenIsElevated != 0
    }
}

/// O uid efetivo é o 0 (a segunda coluna do `Uid:` do `/proc/self/status`).
#[cfg(all(target_os = "linux", not(target_os = "android")))]
fn linux_root() -> bool {
    std::fs::read_to_string("/proc/self/status").is_ok_and(|status| effective_uid_is_root(&status))
}

#[cfg_attr(not(all(target_os = "linux", not(target_os = "android"))), allow(dead_code))]
fn effective_uid_is_root(status: &str) -> bool {
    status.lines().find_map(|l| l.strip_prefix("Uid:")).and_then(|uids| uids.split_whitespace().nth(1)).is_some_and(|euid| euid == "0")
}

/// Abre `program` com `args` pedindo o administrador. `Ok` quando o usuário aceitou o UAC e o
/// programa abriu; recusado, o erro.
pub(crate) fn run_elevated(program: &std::path::Path, args: &[String]) -> Result<(), String> {
    #[cfg(windows)]
    return shell_elevated(program, args, false, false).map(|_| ());
    #[allow(unreachable_code)]
    {
        let _ = (program, args);
        Err(aylis_core::messages::t("Abrir como administrador não existe nesta plataforma."))
    }
}

/// Abre `program` como administrador, espera acabar e devolve o código de saída. Prende a thread
/// de quem chama. No Linux, o `pkexec` (que tem de estar instalado).
pub(crate) fn run_elevated_wait(program: &std::path::Path, args: &[String], hidden: bool) -> Result<i32, String> {
    #[cfg(windows)]
    return shell_elevated(program, args, hidden, true);
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    {
        let _ = hidden;
        let status = std::process::Command::new("pkexec").arg(program).args(args).status().map_err(|e| format!("pkexec: {e}"))?;
        return match status.code() {
            // O 126 é o diálogo fechado; o 127, a senha recusada (ou o programa que não existe).
            Some(126 | 127) => Err(aylis_core::messages::t("O administrador foi recusado.")),
            code => Ok(code.unwrap_or(-1)),
        };
    }
    #[allow(unreachable_code)]
    {
        let _ = (program, args, hidden);
        Err(aylis_core::messages::t("Abrir como administrador não existe nesta plataforma."))
    }
}

/// O `ShellExecuteExW` com o `runas`; com `wait`, o código de saída (sem, 0).
#[cfg(windows)]
fn shell_elevated(program: &std::path::Path, args: &[String], hidden: bool, wait: bool) -> Result<i32, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Foundation::ERROR_CANCELLED;
    use windows::Win32::UI::Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};
    use windows::core::{PCWSTR, w};
    let file: Vec<u16> = program.as_os_str().encode_wide().chain(Some(0)).collect();
    let params: Vec<u16> = aylis_core::platform::windows_arguments(args).encode_utf16().chain(Some(0)).collect();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: if wait { SEE_MASK_NOASYNC | SEE_MASK_NOCLOSEPROCESS } else { SEE_MASK_NOASYNC },
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: if hidden { SW_HIDE.0 } else { SW_SHOWNORMAL.0 },
        ..Default::default()
    };
    // SAFETY: as cadeias UTF-16 terminadas em zero vivem até o fim da chamada, e `info` tem o
    // tamanho certo.
    unsafe { ShellExecuteExW(&mut info) }.map_err(|e| {
        if e.code() == ERROR_CANCELLED.to_hresult() {
            aylis_core::messages::t("O administrador foi recusado.")
        } else {
            aylis_core::messages::tf("Não foi possível abrir como administrador: {0}", &[&e.message()])
        }
    })?;
    if !wait || info.hProcess.is_invalid() {
        return Ok(0);
    }
    let mut code = 0u32;
    // SAFETY: o identificador do processo veio da chamada (o `NOCLOSEPROCESS`), é só desta
    // função e é fechado aqui.
    unsafe {
        use windows::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
        WaitForSingleObject(info.hProcess, INFINITE);
        let read = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = windows::Win32::Foundation::CloseHandle(info.hProcess);
        read.map_err(|e| e.message())?;
    }
    Ok(code as i32)
}

/// Reabre este app como administrador com `args`. A instância única sai antes (a cópia nova
/// precisa ser a primeira; com a trava, ela entregaria os argumentos a esta e sairia) e volta se
/// o usuário recusar o UAC. Quem chama encerra este app quando dá certo.
pub(crate) fn relaunch_elevated(args: &[String]) -> Result<(), String> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map_err(|e| aylis_core::messages::tf("Não foi possível abrir como administrador: {0}", &[&e.to_string()]))?;
        crate::single_instance::release_single_instance();
        let result = run_elevated(&exe, args);
        if result.is_err() {
            crate::single_instance::reclaim_single_instance();
        }
        return result;
    }
    #[allow(unreachable_code)]
    {
        let _ = args;
        Err(aylis_core::messages::t("Abrir como administrador não existe nesta plataforma."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O root no Linux é o uid efetivo (a segunda coluna), não o real.
    #[test]
    fn the_effective_uid_decides_root() {
        assert!(effective_uid_is_root("Name:\tapp\nUid:\t1000\t0\t0\t0\nGid:\t1000\n"));
        assert!(!effective_uid_is_root("Uid:\t0\t1000\t1000\t1000\n"));
        assert!(!effective_uid_is_root("Name:\tapp\n"));
    }

    /// A função livre (`aylis::platform::is_elevated`, sem o `Ui`) responde o mesmo que o serviço
    /// do `Ui`, numa thread de trabalho também.
    #[test]
    fn the_free_function_answers_like_the_service_in_any_thread() {
        let here = crate::is_elevated();
        assert_eq!(here, is_elevated());
        assert_eq!(std::thread::spawn(crate::is_elevated).join().unwrap(), here);
    }
}
