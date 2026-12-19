//! A pasta dos projetos que os testes compilam com o cargo de verdade.
//!
//! Fixa (`<target>/tmp/aylis-tools/<nome>`) e nunca apagada no fim: com o número do processo no
//! nome, cada rodada criava um projeto novo, o anterior ficava "apagado" no índice da pasta de
//! compilação, e a limpeza do `test-all` tirava as unidades dele (o Aylis inteiro com o perfil
//! otimizado dos projetos de fora), que voltavam a compilar em toda rodada. Com a pasta fixa, o
//! projeto continua vivo e só o código dele recompila. O `Cargo.lock` do repositório vai junto,
//! para as dependências terem as mesmas versões em todas as rodadas.

use std::fs::File;
use std::path::{Path, PathBuf};

/// A pasta de um projeto de teste, só deste teste enquanto existir (outra rodada ao mesmo tempo,
/// de outra sessão, espera a trava).
pub struct FixedDir {
    pub path: PathBuf,
    _lock: File,
}

/// A pasta `name`, esvaziada (o projeto é criado de novo; o que ele compilou fica na pasta de
/// compilação) e travada até o fim do teste.
pub fn fixed_dir(name: &str) -> FixedDir {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join("aylis-tools");
    std::fs::create_dir_all(&base).unwrap();
    let lock = File::create(base.join(format!("{name}.lock"))).unwrap();
    lock.lock().unwrap();
    let path = base.join(name);
    if path.exists() {
        std::fs::remove_dir_all(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    }
    std::fs::create_dir_all(&path).unwrap();
    FixedDir { path, _lock: lock }
}

/// O `Cargo.lock` do repositório na pasta do código do projeto (antes de compilar).
pub fn workspace_lock(code: &Path) {
    let lock = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock");
    std::fs::copy(lock, code.join("Cargo.lock")).unwrap();
}
