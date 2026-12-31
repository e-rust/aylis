//! O `LinkService` do desktop e do navegador (o componente `AppLink`): abrir endereços no
//! programa padrão e outros programas. O Android tem o dele, pela `AylisActivity`
//! (`android_device`), e o iOS, pelo `UIApplication` (`ios_system`).

use aylis_core::platform::LinkService;

/// Windows, macOS e Linux: o programa padrão do sistema para cada endereço.
#[cfg(not(any(web, mobile)))]
pub(crate) struct DesktopLinks;

#[cfg(not(any(web, mobile)))]
impl LinkService for DesktopLinks {
    fn open_url(&mut self, url: &str) -> Result<(), String> {
        open(url, false)
    }

    fn open_app(&mut self, app: &str) -> Result<(), String> {
        open(app, true)
    }

    // Windows: a folha "Compartilhar" do sistema. Linux: os portais mais perto dela (o
    // `OpenURI` com a escolha do app, o `Email`: `linux_session`). macOS: o menu de compartilhar.
    #[cfg(windows)]
    fn share(&mut self, text: &str, files: &[String]) -> Result<(), String> {
        crate::share_windows::share(text, files)
    }

    #[cfg(target_os = "linux")]
    fn share(&mut self, text: &str, files: &[String]) -> Result<(), String> {
        crate::linux_session::share(text, files)
    }

    #[cfg(target_os = "macos")]
    fn share(&mut self, text: &str, files: &[String]) -> Result<(), String> {
        crate::mac_window::share(text, files)
    }

    fn reveal(&mut self, path: &str) -> Result<(), String> {
        reveal_in_folder(path)
    }

    // A mesma função que o app usa numa thread de trabalho (`aylis::platform::move_to_trash`).
    fn move_to_trash(&mut self, paths: &[String]) -> Result<(), String> {
        crate::move_to_trash(paths).map_err(String::from)
    }

    #[cfg(windows)]
    fn can_register_schemes(&self) -> bool {
        true
    }

    #[cfg(windows)]
    fn register_scheme(&mut self, scheme: &str, description: &str) -> Result<(), String> {
        crate::url_scheme::register(&aylis_core::platform::check_scheme(scheme)?, description)
    }

    #[cfg(windows)]
    fn unregister_scheme(&mut self, scheme: &str) -> Result<(), String> {
        crate::url_scheme::unregister(&aylis_core::platform::check_scheme(scheme)?)
    }

    #[cfg(windows)]
    fn scheme_registered(&mut self, scheme: &str) -> bool {
        aylis_core::platform::check_scheme(scheme).is_ok_and(|s| crate::url_scheme::registered(&s))
    }

    #[cfg(windows)]
    fn scheme_taken(&mut self, scheme: &str) -> bool {
        aylis_core::platform::check_scheme(scheme).is_ok_and(|s| crate::url_scheme::taken(&s))
    }

    #[cfg(windows)]
    fn receive_links(&mut self, on_link: Box<dyn Fn(String) + Send>) {
        crate::url_scheme::receive(on_link);
    }

    // Linux: o `.desktop` do usuário e o socket local (decidido em 14/11).
    #[cfg(target_os = "linux")]
    fn can_register_schemes(&self) -> bool {
        true
    }

    #[cfg(target_os = "linux")]
    fn register_scheme(&mut self, scheme: &str, description: &str) -> Result<(), String> {
        crate::url_scheme_linux::register(&aylis_core::platform::check_scheme(scheme)?, description)
    }

    #[cfg(target_os = "linux")]
    fn unregister_scheme(&mut self, scheme: &str) -> Result<(), String> {
        crate::url_scheme_linux::unregister(&aylis_core::platform::check_scheme(scheme)?)
    }

    #[cfg(target_os = "linux")]
    fn scheme_registered(&mut self, scheme: &str) -> bool {
        aylis_core::platform::check_scheme(scheme).is_ok_and(|s| crate::url_scheme_linux::registered(&s))
    }

    #[cfg(target_os = "linux")]
    fn scheme_taken(&mut self, scheme: &str) -> bool {
        aylis_core::platform::check_scheme(scheme).is_ok_and(|s| crate::url_scheme_linux::taken(&s))
    }

    #[cfg(target_os = "linux")]
    fn receive_links(&mut self, on_link: Box<dyn Fn(String) + Send>) {
        crate::url_scheme_linux::receive(on_link);
    }
}

/// O link que abriu o app pela linha de comando (o `deep_links` registrado no sistema passa o
/// endereço como argumento): vai para o `on_link` do `AppLink`.
#[cfg(not(any(web, mobile)))]
/// No Windows, com outra cópia do app aberta recebendo links (um `UrlScheme` ativo), os
/// links vão para ela e esta cópia fecha antes de abrir janela.
pub(crate) fn command_line_links() {
    let links: Vec<String> = std::env::args().skip(1).filter(|a| a.contains("://")).collect();
    #[cfg(windows)]
    if !links.is_empty() && crate::url_scheme::forward(&links) {
        std::process::exit(0);
    }
    #[cfg(target_os = "linux")]
    if !links.is_empty() && crate::url_scheme_linux::forward(&links) {
        std::process::exit(0);
    }
    for arg in links {
        aylis_core::platform::push_startup_link(arg.clone());
        aylis_core::platform::push_incoming(aylis_core::platform::Incoming::Link(arg));
    }
}

/// Abre a pasta de `path` no gerenciador de arquivos, com ele selecionado ("mostrar na pasta";
/// o `AppLink.reveal`, também sem o `Ui`): o Explorer, o Finder ou o `FileManager1` do Linux.
#[cfg(not(any(web, mobile)))]
pub fn reveal_in_folder(path: &str) -> Result<(), String> {
    let full = std::path::absolute(path).map_err(|e| format!("{path}: {e}"))?;
    if !full.exists() {
        return Err(aylis_core::messages::tf("{0}: não encontrado", &[&path]));
    }
    reveal(&full)
}

/// Windows: o `SHOpenFolderAndSelectItems` (a janela do Explorer que já mostra a pasta é
/// reaproveitada, com o arquivo selecionado).
#[cfg(windows)]
fn reveal(path: &std::path::Path) -> Result<(), String> {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    use windows::Win32::UI::Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems};
    use windows::core::HSTRING;
    // SAFETY: o COM da thread (já iniciado pela janela, ou iniciado aqui); o item é criado pelo
    // `ILCreateFromPathW`, conferido e liberado uma vez.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let item = ILCreateFromPathW(&HSTRING::from(path.as_os_str()));
        if item.is_null() {
            return Err(format!("{}: o Explorer não achou", path.display()));
        }
        let result = SHOpenFolderAndSelectItems(item, None, 0);
        ILFree(Some(item));
        result.map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// macOS: o Finder, pelo `open -R`.
#[cfg(target_os = "macos")]
fn reveal(path: &std::path::Path) -> Result<(), String> {
    std::process::Command::new("open").arg("-R").arg(path).spawn().map(|_| ()).map_err(|e| format!("{}: {e}", path.display()))
}

/// Linux: o `org.freedesktop.FileManager1.ShowItems` (Nautilus, Dolphin, Nemo, Thunar...), com
/// o arquivo selecionado; sem ele, a pasta aberta no programa padrão.
#[cfg(target_os = "linux")]
fn reveal(path: &std::path::Path) -> Result<(), String> {
    let uri = aylis_core::clipboard::file_uri(&path.to_string_lossy());
    // Sem token de ativação: no Wayland o GNOME pode abrir a janela atrás (o pedido não traz
    // um evento de entrada para pedir o token ao compositor).
    let shown = zbus::blocking::Connection::session().ok().is_some_and(|conn| {
        conn.call_method(Some("org.freedesktop.FileManager1"), "/org/freedesktop/FileManager1", Some("org.freedesktop.FileManager1"), "ShowItems", &(vec![uri.as_str()], "")).is_ok()
    });
    if shown {
        return Ok(());
    }
    let folder = if path.is_dir() { path } else { path.parent().unwrap_or(path) };
    open(&folder.to_string_lossy(), false)
}

/// O `ShellExecuteW` abre endereços, documentos e programas registrados (`app`: o nome sem
/// caminho também vale, pelo App Paths do registro).
#[cfg(windows)]
fn open(target: &str, _app: bool) -> Result<(), String> {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{HSTRING, w};
    let result = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(target), None, None, SW_SHOWNORMAL) };
    // Acima de 32 deu certo (a convenção do ShellExecute).
    if result.0 as isize > 32 { Ok(()) } else { Err(format!("{target}: não abriu (código {})", result.0 as isize)) }
}

#[cfg(all(not(windows), not(any(web, mobile))))]
fn open(target: &str, app: bool) -> Result<(), String> {
    let mut command = if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        if app {
            c.arg("-a");
        }
        c.arg(target);
        c
    } else if app {
        std::process::Command::new(target)
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(target);
        c
    };
    command.spawn().map(|_| ()).map_err(|e| format!("{target}: {e}"))
}

/// Navegador: o endereço relativo (outra página do mesmo site) abre na mesma aba; o de fora,
/// noutra. Compartilhar usa o `navigator.share` (celular e alguns desktops).
#[cfg(web)]
pub(crate) struct WebLinks;

#[cfg(web)]
impl LinkService for WebLinks {
    fn open_url(&mut self, url: &str) -> Result<(), String> {
        let window = web_sys::window().ok_or("sem window")?;
        let outside = url.contains(':');
        let result = if outside { window.open_with_url_and_target(url, "_blank").map(|_| ()) } else { window.location().assign(url) };
        result.map_err(|e| format!("{url}: {e:?}"))
    }

    fn share(&mut self, text: &str, files: &[String]) -> Result<(), String> {
        if !files.is_empty() {
            return Err("o navegador compartilha só texto por aqui".into());
        }
        let navigator = web_sys::window().ok_or("sem window")?.navigator();
        let share = js_sys::Reflect::get(&navigator, &"share".into()).map_err(|_| "sem navigator.share")?;
        let share: js_sys::Function = share.dyn_into().map_err(|_| "este navegador não compartilha (navigator.share)")?;
        let data = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&data, &"text".into(), &text.into());
        share.call1(&navigator, &data).map(|_| ()).map_err(|e| format!("{e:?}"))
    }
}

#[cfg(web)]
use wasm_bindgen::JsCast;

#[cfg(all(test, feature = "trash", not(any(web, mobile))))]
mod tests {
    use super::*;

    /// A Lixeira de verdade: o arquivo sai da pasta, e o que não existe dá o erro com o caminho.
    /// Ignorado por padrão (deixa um arquivo na Lixeira do usuário): `cargo test -p
    /// aylis-platform-winit --features trash --lib links -- --ignored`.
    #[test]
    #[ignore]
    fn files_go_to_the_trash() {
        let dir = std::env::temp_dir().join(format!("aylis-trash-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("apagar.txt");
        std::fs::write(&file, "teste").unwrap();
        let missing = dir.join("nao-existe.txt");
        let mut links = DesktopLinks;
        links.move_to_trash(&[file.display().to_string()]).unwrap();
        assert!(!file.exists());
        let error = links.move_to_trash(&[missing.display().to_string()]).unwrap_err();
        assert!(error.contains("nao-existe.txt"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
