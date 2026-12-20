//! A Lixeira sem o `Ui`: [`move_to_trash`] serve numa thread de trabalho (apagar gravações,
//! juntar arquivos), onde tentar de novo enquanto outro programa segura o arquivo não trava a
//! tela. O `AppLink.move_to_trash` (o caminho do protocolo e das outras linguagens) usa a mesma.

use std::path::Path;

/// Por que um caminho não foi para a Lixeira.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrashError {
    /// Outro programa (ou outra thread do app) segura o arquivo: vale tentar de novo daqui a
    /// pouco. Só o Windows recusa assim; o Linux e o macOS mandam o arquivo aberto.
    InUse { path: String },
    /// O caminho não existe.
    NotFound { path: String },
    /// O sistema recusou por outro motivo (permissão, disco, a raiz de um disco).
    Failed { path: String, message: String },
    /// Sem Lixeira aqui: o celular, o navegador ou o app sem a feature `trash`.
    Unsupported(String),
}

impl TrashError {
    /// O arquivo está em uso: tentar de novo pode dar certo.
    pub fn is_in_use(&self) -> bool {
        matches!(self, TrashError::InUse { .. })
    }
}

impl std::fmt::Display for TrashError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use aylis_core::messages::t;
        let text = match self {
            TrashError::InUse { path } => t("em uso por outro programa: {path}").replace("{path}", path),
            TrashError::NotFound { path } => t("não existe: {path}").replace("{path}", path),
            TrashError::Failed { path, message } => t("não foi para a Lixeira: {path} ({error})").replace("{path}", path).replace("{error}", message),
            TrashError::Unsupported(message) => message.clone(),
        };
        f.write_str(&text)
    }
}

impl std::error::Error for TrashError {}

impl From<TrashError> for String {
    fn from(error: TrashError) -> String {
        error.to_string()
    }
}

/// Manda `paths` (arquivos ou pastas) para a Lixeira, um por vez, e para no primeiro que falhar
/// (os anteriores já foram). Não precisa do `Ui`: serve em qualquer thread. No Windows, a thread
/// não pode ter o COM ligado em modo multithread (a recusa vem como `Failed`).
#[cfg(all(feature = "trash", any(windows, target_os = "macos", target_os = "linux")))]
pub fn move_to_trash<P: AsRef<Path>>(paths: &[P]) -> Result<(), TrashError> {
    for path in paths {
        let path = path.as_ref();
        let shown = path.display().to_string();
        if !path.exists() {
            return Err(TrashError::NotFound { path: shown });
        }
        // O `trash` entra em pânico se a thread já tem o COM em outro modo: vira erro.
        let result = std::panic::catch_unwind(|| trash::delete(path)).unwrap_or_else(|_| Err(trash::Error::Unknown { description: "o COM desta thread está em outro modo".into() }));
        if let Err(error) = result {
            // O Windows só diz que a operação foi abortada: procura o arquivo preso.
            if let Some(locked) = locked_file(path) {
                return Err(TrashError::InUse { path: locked.display().to_string() });
            }
            return Err(TrashError::Failed { path: shown, message: error.to_string() });
        }
    }
    Ok(())
}

#[cfg(not(all(feature = "trash", any(windows, target_os = "macos", target_os = "linux"))))]
pub fn move_to_trash<P: AsRef<Path>>(paths: &[P]) -> Result<(), TrashError> {
    let _ = paths;
    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    let message = aylis_core::messages::t("a Lixeira precisa da feature `trash` do aylis");
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    let message = aylis_core::messages::t("a Lixeira não existe aqui");
    Err(TrashError::Unsupported(message))
}

/// O primeiro arquivo de `path` (ele mesmo ou, numa pasta, um de dentro) que outro processo
/// abriu sem deixar apagar. Só roda depois de uma falha, então percorrer a pasta não pesa.
#[cfg(all(feature = "trash", windows))]
fn locked_file(path: &Path) -> Option<std::path::PathBuf> {
    if is_locked(path) {
        return Some(path.to_path_buf());
    }
    if path.is_dir() {
        for entry in std::fs::read_dir(path).ok()?.flatten() {
            if let Some(found) = locked_file(&entry.path()) {
                return Some(found);
            }
        }
    }
    None
}

#[cfg(all(feature = "trash", not(windows), any(target_os = "macos", target_os = "linux")))]
fn locked_file(_path: &Path) -> Option<std::path::PathBuf> {
    None
}

/// Abrir pedindo o direito de apagar e deixando os outros lerem, escreverem e apagarem: a
/// violação de compartilhamento (32) ou de trava (33) diz que alguém segura o arquivo.
#[cfg(all(feature = "trash", windows))]
pub(crate) fn is_locked(path: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE: u32 = 0x0001_0000;
    const SHARE_ALL: u32 = 0x1 | 0x2 | 0x4;
    const BACKUP_SEMANTICS: u32 = 0x0200_0000;
    match std::fs::OpenOptions::new().access_mode(DELETE).share_mode(SHARE_ALL).custom_flags(BACKUP_SEMANTICS).open(path) {
        Ok(_) => false,
        Err(e) => matches!(e.raw_os_error(), Some(32) | Some(33)),
    }
}

#[cfg(all(test, feature = "trash", any(windows, target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("aylis-trash-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// O caminho que não existe volta como `NotFound`, sem tocar na Lixeira.
    #[test]
    fn a_missing_path_is_not_found() {
        let missing = temp_dir("missing").join("nao-existe.txt");
        let error = move_to_trash(&[&missing]).unwrap_err();
        assert!(matches!(&error, TrashError::NotFound { path } if path.ends_with("nao-existe.txt")), "{error:?}");
        assert!(!error.is_in_use());
    }

    /// O arquivo aberto por outro sem deixar apagar é visto como preso, e solto depois.
    #[cfg(windows)]
    #[test]
    fn a_file_held_without_delete_sharing_is_locked() {
        use std::os::windows::fs::OpenOptionsExt;
        let file = temp_dir("locked").join("gravacao.mp4");
        std::fs::write(&file, "x").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0x1).open(&file).unwrap();
        assert!(is_locked(&file));
        assert_eq!(locked_file(file.parent().unwrap()).as_deref(), Some(file.as_path()));
        drop(held);
        assert!(!is_locked(&file));
        assert!(locked_file(file.parent().unwrap()).is_none());
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    /// A Lixeira de verdade numa thread de trabalho: com um arquivo da pasta preso, `InUse` com
    /// ele; solto, a pasta vai. Ignorado por padrão (deixa a pasta na Lixeira do usuário):
    /// `cargo test -p aylis-platform-winit --features trash --lib trash_bin -- --ignored`.
    #[test]
    #[ignore]
    fn a_worker_thread_retries_until_the_file_is_released() {
        let dir = temp_dir("worker");
        let file = dir.join("gravacao.mp4");
        std::fs::write(&file, "x").unwrap();
        #[cfg(windows)]
        let held = {
            use std::os::windows::fs::OpenOptionsExt;
            std::fs::OpenOptions::new().read(true).share_mode(0x1).open(&file).unwrap()
        };
        let worker = {
            let dir = dir.clone();
            std::thread::spawn(move || move_to_trash(&[&dir]))
        };
        let first = worker.join().unwrap();
        #[cfg(windows)]
        {
            assert!(matches!(&first, Err(TrashError::InUse { path }) if path.ends_with("gravacao.mp4")), "{first:?}");
            assert!(dir.exists());
            drop(held);
            let dir2 = dir.clone();
            std::thread::spawn(move || move_to_trash(&[&dir2])).join().unwrap().unwrap();
        }
        #[cfg(not(windows))]
        first.unwrap();
        assert!(!dir.exists());
    }
}
