//! A atualização do app aberto de um AppImage (pedido de um app): o arquivo `.AppImage` inteiro,
//! o que a variável `APPIMAGE` aponta, baixado ao lado, conferido, executável e trocado. Num
//! arquivo próprio: a variável vale para o processo todo.

#![cfg(all(target_os = "linux", not(target_os = "android")))]

use aylis_providers::update::*;

#[test]
fn the_appimage_is_the_file_that_is_swapped() {
    let dir = std::env::temp_dir().join(format!("aylis_update_appimage_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let image = dir.join("Gravador-1.0.0-x86_64.AppImage");
    std::fs::write(&image, b"appimage velho").unwrap();
    assert!(appimage().is_none() || std::env::var_os("APPIMAGE").is_some());
    // SAFETY: o teste roda sozinho neste processo (o arquivo tem só ele), sem outras threads
    // lendo o ambiente.
    unsafe { std::env::set_var("APPIMAGE", &image) };
    assert!(supported(), "o AppImage se atualiza");
    assert_eq!(app_file().unwrap(), image);
    let downloaded = verify_downloaded(b"appimage novo", &sha256_hex(b"appimage novo"), &image).unwrap();
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(std::fs::metadata(&downloaded).unwrap().permissions().mode() & 0o777, 0o755, "executável");
    swap(&image, &downloaded).unwrap();
    assert_eq!(std::fs::read(&image).unwrap(), b"appimage novo");
    assert_eq!(std::fs::read(old_path(&image)).unwrap(), b"appimage velho");
    // Numa pasta sem gravação (fora do root, que grava em todas), o erro diz a pasta.
    // SAFETY: só lê o id do usuário.
    if unsafe { libc_geteuid() } != 0 {
        let locked = dir.join("travada");
        std::fs::create_dir_all(&locked).unwrap();
        let app = locked.join("App.AppImage");
        std::fs::write(&app, b"x").unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
        let error = verify_downloaded(b"y", &sha256_hex(b"y"), &app).unwrap_err();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(error.contains("travada"), "{error}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

unsafe extern "C" {
    #[link_name = "geteuid"]
    fn libc_geteuid() -> u32;
}
