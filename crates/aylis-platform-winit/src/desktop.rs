//! A área de trabalho fora das janelas do app ([`aylis_core::DesktopService`]): o mouse na tela,
//! o form sob um ponto, os "Efeitos de transparência", a imagem de um monitor, o Caps Lock e
//! o Num Lock, a sessão do usuário (bloqueada, conectada: Windows, Linux pelo logind e macOS),
//! o início com o sistema (`login.rs`) e a soltura da instância única.
//!
//! - **Windows:** tudo (`GetCursorPos`, a ordem real das janelas, o registro do tema, o GDI).
//! - **macOS:** o mouse e o Caps Lock pelo `NSEvent`; as janelas dos outros programas, a imagem
//!   de uma, o cursor do sistema e a sessão pelo `mac_system.rs` (o título e a imagem pedem a
//!   permissão de gravação da tela); a imagem do monitor ainda não.
//! - **Linux:** o X11 pela `libX11` carregada na hora (o mouse, o form sob um ponto, o
//!   Caps/Num Lock e a imagem do monitor); numa sessão Wayland o sistema não diz onde está o
//!   mouse (o XWayland só sabe dele sobre as janelas X) nem deixa capturar sem o portal: `None`
//!   e erro.
//! - **Celular e navegador:** o padrão (`None`; o Caps Lock da web vem da tecla, `web.rs`).
//!
//! As teclas modificadoras agora: Windows, X11 e macOS (no Wayland, a última entrada, pelo
//! núcleo). As janelas dos outros programas e a imagem de uma: o Windows
//! (`win_system_windows.rs`), o X11 (as listas do gerenciador de janelas, o `_NET_CLIENT_LIST`;
//! no Wayland, nenhuma) e o macOS (só as que estão na tela). A imagem de um cursor do sistema:
//! o Windows, o Linux (o tema do Xcursor, também no Wayland) e o macOS (o `NSCursor`). O
//! programa em primeiro plano em tela cheia e a escala do login: só o Windows.

#[cfg(not(any(web, mobile)))]
use aylis_core::{ComponentId, DesktopService, Image};

/// O serviço da área de trabalho deste sistema.
#[cfg(not(any(web, mobile)))]
pub(crate) struct Desktop;

/// Outro programa está em tela cheia na frente (`None`: o sistema não diz).
#[cfg(not(any(web, mobile)))]
pub(crate) fn foreground_fullscreen() -> Option<bool> {
    #[cfg(windows)]
    return Some(crate::win_system_windows::foreground_fullscreen());
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    return x11::foreground_fullscreen();
    #[allow(unreachable_code)]
    None
}

/// As janelas de topo dos outros programas (`None`: o sistema não diz).
#[cfg(not(any(web, mobile)))]
pub(crate) fn system_windows() -> Option<Vec<aylis_core::system_windows::SystemWindow>> {
    #[cfg(windows)]
    return Some(crate::win_system_windows::system_windows());
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    return x11::system_windows();
    #[cfg(target_os = "macos")]
    return Some(crate::mac_system::system_windows());
    #[allow(unreachable_code)]
    None
}

/// A imagem da janela `id`, na thread de quem chama (espera a janela do outro programa).
#[cfg(not(any(web, mobile)))]
pub(crate) fn capture_window(id: u64, max_width: u32) -> Result<Image, String> {
    #[cfg(windows)]
    return crate::win_system_windows::capture_window(id, max_width);
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    return x11::capture_window(id, max_width);
    #[cfg(target_os = "macos")]
    return crate::mac_system::capture_window(id, max_width);
}

/// O que espera pelo usuário (o UAC) ou por outro programa: numa thread, com a resposta a `done`.
#[cfg(not(any(web, mobile)))]
fn in_thread<T: Send + 'static>(name: &str, done: Box<dyn FnOnce(Result<T, String>) + Send>, work: impl FnOnce() -> Result<T, String> + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(move || done(work())) {
        aylis_core::stderr_line!("aylis: {name}: a thread não começou ({e})");
    }
}

#[cfg(not(any(web, mobile)))]
impl DesktopService for Desktop {
    fn idle_seconds(&self) -> Option<f64> {
        crate::system_events::idle_seconds()
    }

    fn do_not_disturb(&self) -> Option<bool> {
        crate::system_events::do_not_disturb()
    }

    #[cfg(windows)]
    fn drag_files(&mut self, form: aylis_core::ComponentId, files: &aylis_core::virtual_files::DraggedFiles, ended: Box<dyn FnOnce(bool) + Send>) -> Result<(), String> {
        let hwnd = crate::win32::hwnd(form).ok_or_else(|| aylis_core::messages::t("A janela do form ainda não existe."))?;
        ended(crate::win_drag_out::drag(hwnd, files)?);
        Ok(())
    }

    #[cfg(target_os = "macos")]
    fn drag_files(&mut self, _form: aylis_core::ComponentId, files: &aylis_core::virtual_files::DraggedFiles, ended: Box<dyn FnOnce(bool) + Send>) -> Result<(), String> {
        crate::mac_drag::drag(files, ended)
    }

    #[cfg(feature = "virtual-files")]
    fn virtual_files_support(&self) -> aylis_core::virtual_files::VirtualFilesSupport {
        #[cfg(target_os = "linux")]
        let (clipboard, drag) = (crate::virtual_files_linux::available(), false);
        #[cfg(not(target_os = "linux"))]
        let (clipboard, drag) = (true, true);
        aylis_core::virtual_files::VirtualFilesSupport { clipboard, drag }
    }

    #[cfg(feature = "virtual-files")]
    fn copy_virtual_files(&mut self, source: std::sync::Arc<dyn aylis_core::virtual_files::VirtualFileSource>) -> Result<(), String> {
        #[cfg(windows)]
        return crate::win_virtual_files::copy(source);
        #[cfg(target_os = "linux")]
        return crate::virtual_files_linux::copy(source);
        #[cfg(target_os = "macos")]
        return crate::mac_drag::copy(source);
    }

    fn lock_keys(&self) -> Option<aylis_core::LockKeys> {
        Some(lock_keys())
    }

    fn cursor_position(&self) -> Option<(i32, i32)> {
        #[cfg(windows)]
        return crate::win32::cursor_pos();
        #[cfg(target_os = "macos")]
        return mac::cursor_position();
        #[cfg(all(target_os = "linux", not(target_os = "android")))]
        return x11::cursor_position();
        #[allow(unreachable_code)]
        None
    }

    fn form_at(&self, x: i32, y: i32) -> Option<ComponentId> {
        #[cfg(windows)]
        return crate::win32::form_at(x, y);
        #[cfg(all(target_os = "linux", not(target_os = "android")))]
        return x11::form_at(x, y);
        #[allow(unreachable_code)]
        {
            let _ = (x, y);
            None
        }
    }

    fn transparency(&self) -> Option<bool> {
        #[cfg(windows)]
        return crate::win32::transparency_effects();
        #[allow(unreachable_code)]
        None
    }

    fn capture_monitor(&mut self, area: (i32, i32, u32, u32), max_width: u32, done: Box<dyn FnOnce(Result<Image, String>) + Send>) {
        // Numa thread: o GDI copia a tela inteira (4K leva dezenas de milissegundos).
        let spawned = std::thread::Builder::new().name("aylis-capture".into()).spawn(move || {
            #[cfg(windows)]
            let result = crate::win32::capture_screen(area, max_width);
            #[cfg(all(target_os = "linux", not(target_os = "android")))]
            let result = x11::capture(area, max_width);
            #[cfg(not(any(windows, all(target_os = "linux", not(target_os = "android")))))]
            let result: Result<Image, String> = {
                let _ = (area, max_width);
                Err(aylis_core::messages::t("A captura da tela não existe neste sistema."))
            };
            done(result);
        });
        if let Err(e) = spawned {
            aylis_core::stderr_line!("aylis: a captura da tela não começou ({e})");
        }
    }

    fn session_state(&self) -> Option<(bool, bool)> {
        #[cfg(windows)]
        return crate::win32::session_state();
        #[cfg(all(target_os = "linux", not(target_os = "android")))]
        return crate::linux_session::session_state();
        #[cfg(target_os = "macos")]
        return crate::mac_system::session_state();
        #[allow(unreachable_code)]
        None
    }

    fn start_with_login(&self) -> bool {
        crate::login::start_with_login()
    }

    fn set_start_with_login(&mut self, on: bool) -> Result<(), String> {
        crate::login::set_start_with_login(on)
    }
    fn set_start_with_login_args(&mut self, on: bool, args: &[String]) -> Result<(), String> {
        crate::login::set_start_with_login_args(on, args)
    }

    fn release_single_instance(&mut self) {
        crate::single_instance::release_single_instance();
    }

    fn is_elevated(&self) -> bool {
        crate::elevation::is_elevated()
    }

    fn run_elevated(&mut self, program: &str, args: &[String]) -> Result<(), String> {
        crate::elevation::run_elevated(std::path::Path::new(program), args)
    }

    fn run_elevated_wait(&mut self, program: &str, args: &[String], hidden: bool, done: Box<dyn FnOnce(Result<i32, String>) + Send>) {
        let (program, args) = (std::path::PathBuf::from(program), args.to_vec());
        in_thread("aylis-elevated", done, move || crate::elevation::run_elevated_wait(&program, &args, hidden));
    }

    fn firewall_status(&self) -> Option<aylis_core::firewall::FirewallStatus> {
        #[cfg(windows)]
        return crate::firewall::status();
        #[allow(unreachable_code)]
        None
    }

    #[cfg(windows)]
    fn firewall_allow(&mut self, public: bool, done: Box<dyn FnOnce(Result<aylis_core::firewall::FirewallStatus, String>) + Send>) {
        // SAFETY: só lê a janela ativa desta thread (a da tela), para o UAC abrir na frente dela.
        let owner = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow() }.0 as isize;
        in_thread("aylis-firewall", done, move || crate::firewall::allow(public, &crate::firewall_rule_name(), owner));
    }

    fn relaunch_elevated(&mut self, args: &[String]) -> Result<(), String> {
        crate::elevation::relaunch_elevated(args)
    }

    fn modifier_keys(&self) -> Option<aylis_core::Modifiers> {
        #[cfg(windows)]
        return Some(crate::win_system_windows::modifier_keys());
        #[cfg(target_os = "macos")]
        return Some(mac::modifier_keys());
        #[cfg(all(target_os = "linux", not(target_os = "android")))]
        return x11::modifier_keys();
        #[allow(unreachable_code)]
        None
    }

    fn foreground_fullscreen(&self) -> Option<bool> {
        foreground_fullscreen()
    }

    fn system_windows(&self) -> Option<Vec<aylis_core::system_windows::SystemWindow>> {
        system_windows()
    }

    fn capture_system_window(&mut self, id: u64, max_width: u32, done: Box<dyn FnOnce(Result<Image, String>) + Send>) {
        // Numa thread, como a do monitor: o `PrintWindow` espera a janela do outro programa.
        let spawned = std::thread::Builder::new().name("aylis-capture".into()).spawn(move || {
            let result = capture_window(id, max_width);
            #[cfg(not(any(windows, target_os = "macos", all(target_os = "linux", not(target_os = "android")))))]
            let result: Result<Image, String> = {
                let _ = (id, max_width);
                Err(aylis_core::messages::t("A captura da tela não existe neste sistema."))
            };
            done(result);
        });
        if let Err(e) = spawned {
            aylis_core::stderr_line!("aylis: a captura da janela não começou ({e})");
        }
    }

    fn system_cursor_image(&self, shape: aylis_core::CursorShape, size: u32) -> Option<aylis_core::system_windows::SystemCursorImage> {
        #[cfg(windows)]
        return crate::win_system_windows::cursor_image(shape, size);
        #[cfg(all(target_os = "linux", not(target_os = "android")))]
        return cursor_theme::image(shape, size);
        #[cfg(target_os = "macos")]
        return crate::mac_system::cursor_image(shape, size);
        #[allow(unreachable_code)]
        {
            let _ = (shape, size);
            None
        }
    }

    fn system_scale(&self) -> Option<f64> {
        #[cfg(windows)]
        return crate::win_system_windows::system_scale();
        // Os outros: a do monitor principal (o padrão do `Ui::system_scale`).
        #[allow(unreachable_code)]
        None
    }
}

/// O Caps Lock, o Num Lock e o Scroll Lock ligados agora (o `Modifiers` de cada tecla e do
/// mouse, e o `Ui::lock_keys`). No celular, desligados; no navegador, o que a última tecla disse
/// (`web.rs`); no Wayland, o do XWayland quando há `DISPLAY` (o winit não dá as travas do
/// `wl_keyboard`), e sem ele, desligados.
pub(crate) fn lock_keys() -> aylis_core::LockKeys {
    #[cfg(windows)]
    return crate::win32::lock_keys();
    #[cfg(target_os = "macos")]
    return aylis_core::LockKeys { caps_lock: mac::caps_lock(), ..Default::default() };
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    return x11::lock_keys().unwrap_or_default();
    #[cfg(web)]
    return crate::web::lock_keys();
    #[allow(unreachable_code)]
    aylis_core::LockKeys::default()
}

/// A janela nova do form no X11 (no Wayland, nada): o `form_at_screen` acha o form por ela.
#[cfg(all(target_os = "linux", not(target_os = "android")))]
pub(crate) fn track_x11_window(window: &winit::window::Window, form: ComponentId) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let id = match window.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Xlib(h)) => h.window as u64,
        Ok(RawWindowHandle::Xcb(h)) => u64::from(h.window.get()),
        _ => return,
    };
    x11::track(form, id);
}

/// O mouse na tela (pixels físicos) e se o botão principal está apertado, no X11 (no Wayland,
/// `None`: o cliente não sabe onde está o mouse fora das janelas dele). O arrasto da janela
/// pela barra de título: o gerenciador de janelas segura o mouse, e o botão apertado diz que o
/// arrasto continua.
#[cfg(all(target_os = "linux", not(target_os = "android")))]
pub(crate) fn x11_pointer() -> Option<(i32, i32, bool)> {
    x11::pointer()
}

/// O form do app cuja janela está à vista no ponto (pixels da tela), sem contar a janela de
/// `skip` (a que está sendo arrastada, que fica sob o mouse): a de baixo dela. Outro programa
/// por cima, ou nenhuma janela do app: `None`. Só no X11.
#[cfg(all(target_os = "linux", not(target_os = "android")))]
pub(crate) fn x11_form_below(x: i32, y: i32, skip: ComponentId) -> Option<ComponentId> {
    x11::form_below(x, y, skip)
}

/// O `window_opacity` da janela no X11 (o `_NET_WM_WINDOW_OPACITY`, que o compositor do
/// gerenciador de janelas aplica; 1 tira a propriedade). Fora do X11, nada.
#[cfg(all(target_os = "linux", not(target_os = "android")))]
pub(crate) fn set_x11_opacity(window: &winit::window::Window, opacity: f32) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let id = match window.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Xlib(h)) => h.window as u64,
        Ok(RawWindowHandle::Xcb(h)) => u64::from(h.window.get()),
        _ => return,
    };
    x11::set_opacity(id, opacity);
}

/// A dona da janela no X11 (o `WM_TRANSIENT_FOR`): o gerenciador de janelas a põe por cima da
/// dona e, na maioria, a esconde junto quando a dona minimiza (o mesmo efeito da dona no
/// Windows; quanto a dona manda depende do gerenciador). Sem dona, a propriedade sai. No
/// Wayland, nada: o winit não dá o `xdg_toplevel.set_parent` (limitação documentada no
/// `set_form_owner`).
#[cfg(all(target_os = "linux", not(target_os = "android")))]
pub(crate) fn set_x11_owner(window: &winit::window::Window, owner: Option<&winit::window::Window>) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let id = |w: &winit::window::Window| match w.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Xlib(h)) => Some(h.window as u64),
        Ok(RawWindowHandle::Xcb(h)) => Some(u64::from(h.window.get())),
        _ => None,
    };
    let Some(window) = id(window) else { return };
    x11::set_transient_for(window, owner.and_then(id));
}

/// A área útil do monitor `(x, y, largura, altura)` no X11: o `_NET_WORKAREA` (sem os painéis)
/// cortado no monitor. O `_NET_WORKAREA` é um retângulo só para todos os monitores: um painel
/// que só existe num deles também corta o mesmo lado dos outros. No Wayland, `None`.
#[cfg(all(target_os = "linux", not(target_os = "android")))]
pub(crate) fn x11_work_area(monitor: (i32, i32, u32, u32)) -> Option<(i32, i32, u32, u32)> {
    clip(monitor, x11::work_area()?)
}

/// O pedaço de `area` dentro de `monitor` (`None` se não se tocam).
#[cfg_attr(not(all(target_os = "linux", not(target_os = "android"))), allow(dead_code))]
fn clip(monitor: (i32, i32, u32, u32), area: (i32, i32, u32, u32)) -> Option<(i32, i32, u32, u32)> {
    let (x0, y0) = (monitor.0.max(area.0), monitor.1.max(area.1));
    let x1 = (monitor.0 + monitor.2 as i32).min(area.0 + area.2 as i32);
    let y1 = (monitor.1 + monitor.3 as i32).min(area.1 + area.3 as i32);
    (x1 > x0 && y1 > y0).then(|| (x0, y0, (x1 - x0) as u32, (y1 - y0) as u32))
}

/// As dicas da janela ao gerenciador do X11 (no Wayland, nada: lá não há como): fora da barra de
/// tarefas e do Alt+Tab, o tipo utilitário (as sobreposições) e sem tomar o foco.
#[cfg(all(target_os = "linux", not(target_os = "android")))]
pub(crate) fn set_x11_hints(window: &winit::window::Window, skip_taskbar: bool, utility: bool, no_activate: bool) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let id = match window.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Xlib(h)) => h.window as u64,
        Ok(RawWindowHandle::Xcb(h)) => u64::from(h.window.get()),
        _ => return,
    };
    x11::set_hints(id, skip_taskbar, utility, no_activate);
}

/// A forma da janela no X11 (`window_shape`): a região de entrada (o clique fora dela e nos furos
/// vai para a janela de trás) e, sem compositor (onde a janela transparente fica preta), também a
/// do desenho. `None` volta ao retângulo. Fora do X11, nada.
#[cfg(all(target_os = "linux", not(target_os = "android")))]
pub(crate) fn set_x11_shape(window: &winit::window::Window, rects: Option<&[(i32, i32, u32, u32)]>) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let id = match window.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Xlib(h)) => h.window as u64,
        Ok(RawWindowHandle::Xcb(h)) => u64::from(h.window.get()),
        _ => return,
    };
    x11::set_shape(id, rects);
}

/// A redução de uma área `width × height` para no máximo `max_width` de largura (0: inteira),
/// mantendo a proporção.
#[cfg_attr(not(any(windows, target_os = "macos", all(target_os = "linux", not(target_os = "android")))), allow(dead_code))]
pub(crate) fn scaled(width: u32, height: u32, max_width: u32) -> (u32, u32) {
    if max_width == 0 || width <= max_width || width == 0 {
        return (width.max(1), height.max(1));
    }
    let h = (u64::from(height) * u64::from(max_width) / u64::from(width)).max(1) as u32;
    (max_width, h)
}

#[cfg(target_os = "macos")]
mod mac {
    use objc2::runtime::AnyClass;
    use objc2::{msg_send, sel};
    use objc2_foundation::{NSPoint, NSRect};

    /// O mouse em pixels físicos, com a origem no canto de cima à esquerda do monitor principal
    /// (o `mouseLocation` é em pontos, com a origem embaixo).
    pub(super) fn cursor_position() -> Option<(i32, i32)> {
        let _ = sel!(mouseLocation);
        let event = AnyClass::get("NSEvent")?;
        let screen = AnyClass::get("NSScreen")?;
        // SAFETY: métodos de classe do AppKit sem argumentos, com os tipos de retorno da documentação;
        // o `mainScreen` pode ser nulo (sem monitor) e é conferido.
        unsafe {
            let p: NSPoint = msg_send![event, mouseLocation];
            let screens: *mut objc2::runtime::AnyObject = msg_send![screen, screens];
            if screens.is_null() {
                return None;
            }
            let first: *mut objc2::runtime::AnyObject = msg_send![screens, firstObject];
            if first.is_null() {
                return None;
            }
            let frame: NSRect = msg_send![first, frame];
            let scale: f64 = msg_send![first, backingScaleFactor];
            Some(((p.x * scale).round() as i32, ((frame.size.height - p.y) * scale).round() as i32))
        }
    }

    /// O Caps Lock ligado (`NSEventModifierFlagCapsLock`).
    pub(super) fn caps_lock() -> bool {
        let Some(event) = AnyClass::get("NSEvent") else { return false };
        // SAFETY: método de classe do AppKit, sem argumentos, que devolve um inteiro.
        let flags: usize = unsafe { msg_send![event, modifierFlags] };
        flags & (1 << 16) != 0
    }

    /// O Shift, o Control, o Option e o Command apertados agora (os bits 17 a 20 do
    /// `modifierFlags`, que vale também com outro programa em primeiro plano).
    pub(super) fn modifier_keys() -> aylis_core::Modifiers {
        let Some(event) = AnyClass::get("NSEvent") else { return aylis_core::Modifiers::default() };
        // SAFETY: método de classe do AppKit, sem argumentos, que devolve um inteiro.
        let flags: usize = unsafe { msg_send![event, modifierFlags] };
        aylis_core::Modifiers { shift: flags & (1 << 17) != 0, ctrl: flags & (1 << 18) != 0, alt: flags & (1 << 19) != 0, meta: flags & (1 << 20) != 0, ..Default::default() }
    }
}

#[cfg(all(target_os = "linux", not(target_os = "android")))]
pub(crate) mod x11 {
    use std::sync::OnceLock;

    use x11_dl::xlib::{Display, Xlib};

    /// A `libX11` e uma conexão própria (o winit não empresta a dele), abertas uma vez. No
    /// Wayland sem `DISPLAY`, nada.
    struct X {
        lib: Xlib,
        display: usize,
    }

    // SAFETY: a conexão só é usada com o `XLockDisplay` das próprias chamadas abaixo, que vêm da
    // thread da tela e da thread da captura (o `XInitThreads` é chamado antes de abrir).
    unsafe impl Send for X {}
    unsafe impl Sync for X {}

    /// Os recursos do X dizem a escala (o `Xft.dpi`), que o winit usa antes de calcular a dele.
    pub(crate) fn has_xft_dpi() -> bool {
        let Some(x) = x() else { return false };
        // SAFETY: a conexão está aberta; o texto é do Xlib, vale enquanto ela existir e o nulo é
        // conferido.
        let resources = unsafe {
            let text = (x.lib.XResourceManagerString)(x.display as *mut Display);
            if text.is_null() {
                return false;
            }
            std::ffi::CStr::from_ptr(text).to_string_lossy()
        };
        resources.lines().any(|l| l.trim_start().starts_with("Xft.dpi"))
    }

    fn x() -> Option<&'static X> {
        static X: OnceLock<Option<X>> = OnceLock::new();
        X.get_or_init(|| {
            if std::env::var_os("DISPLAY").is_none() {
                return None;
            }
            let lib = Xlib::open().ok()?;
            // SAFETY: abre a conexão padrão (`DISPLAY`); nulo é conferido.
            unsafe {
                (lib.XInitThreads)();
                let display = (lib.XOpenDisplay)(std::ptr::null());
                if display.is_null() {
                    return None;
                }
                // Uma janela de outro programa pode sumir no meio da leitura (o `BadWindow`), e o
                // tratador padrão do Xlib encerraria o processo: os erros desta conexão ficam
                // anotados pelo tratador do Aylis.
                crate::x_errors::own(&lib, display);
                Some(X { lib, display: display as usize })
            }
        })
        .as_ref()
    }

    pub(crate) fn with<T>(f: impl FnOnce(&Xlib, *mut Display) -> T) -> Option<T> {
        let x = x()?;
        let display = x.display as *mut Display;
        // SAFETY: a conexão vive até o fim do processo; o lock a protege entre as threads.
        unsafe {
            (x.lib.XLockDisplay)(display);
            let out = f(&x.lib, display);
            (x.lib.XUnlockDisplay)(display);
            Some(out)
        }
    }

    /// As janelas do app são Wayland ([`crate::wayland_session`]): o XWayland só sabe do mouse
    /// sobre as janelas X, e sobre as nativas (as do app também) a posição dele fica parada na
    /// última que viu. Lá, o mouse e o form sob um ponto ficam sem valor. O app forçado ao X11
    /// (`force_x11`) lê pelo X11: as janelas dele são X.
    pub(super) fn wayland_session() -> bool {
        crate::wayland_session()
    }

    /// A sessão é Wayland, com o app no X11 ou não: a raiz do XWayland não tem o que as janelas
    /// nativas mostram.
    pub(crate) fn wayland_desktop() -> bool {
        std::env::var_os("WAYLAND_DISPLAY").is_some_and(|d| !d.is_empty()) || std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t.eq_ignore_ascii_case("wayland"))
    }

    pub(super) fn cursor_position() -> Option<(i32, i32)> {
        if wayland_session() {
            return None;
        }
        with(|lib, display| {
            let (mut root, mut child) = (0, 0);
            let (mut rx, mut ry, mut wx, mut wy, mut mask) = (0, 0, 0, 0, 0);
            // SAFETY: a conexão é válida e os ponteiros são das variáveis acima.
            let ok = unsafe {
                let window = (lib.XDefaultRootWindow)(display);
                (lib.XQueryPointer)(display, window, &mut root, &mut child, &mut rx, &mut ry, &mut wx, &mut wy, &mut mask)
            };
            (ok != 0).then_some((rx, ry))
        })
        .flatten()
    }

    thread_local! {
        /// A janela X (o id do servidor) de cada form aberto no X11.
        static WINDOWS: std::cell::RefCell<Vec<(aylis_core::ComponentId, u64)>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    /// O mouse na tela e o botão principal (o `Button1Mask` do `XQueryPointer`).
    pub(super) fn pointer() -> Option<(i32, i32, bool)> {
        if wayland_session() {
            return None;
        }
        with(|lib, display| {
            let (mut root, mut child) = (0, 0);
            let (mut rx, mut ry, mut wx, mut wy, mut mask) = (0, 0, 0, 0, 0u32);
            // SAFETY: a conexão é válida e os ponteiros são das variáveis acima.
            let ok = unsafe {
                let window = (lib.XDefaultRootWindow)(display);
                (lib.XQueryPointer)(display, window, &mut root, &mut child, &mut rx, &mut ry, &mut wx, &mut wy, &mut mask)
            };
            (ok != 0).then_some((rx, ry, mask & x11_dl::xlib::Button1Mask != 0))
        })
        .flatten()
    }

    /// As filhas de `window`, de baixo para cima (a ordem do `XQueryTree`).
    ///
    /// # Safety
    /// `display` é a conexão aberta de [`with`].
    unsafe fn children(lib: &Xlib, display: *mut Display, window: x11_dl::xlib::Window) -> Vec<x11_dl::xlib::Window> {
        let (mut root, mut parent) = (0, 0);
        let mut list: *mut x11_dl::xlib::Window = std::ptr::null_mut();
        let mut count: std::os::raw::c_uint = 0;
        // SAFETY: a conexão é válida (quem chama garante); a lista que o servidor devolve é lida
        // e liberada com o `XFree`.
        unsafe {
            if (lib.XQueryTree)(display, window, &mut root, &mut parent, &mut list, &mut count) == 0 || list.is_null() {
                return Vec::new();
            }
            let out = std::slice::from_raw_parts(list, count as usize).to_vec();
            (lib.XFree)(list.cast());
            out
        }
    }

    /// A janela do app em `window` ou abaixo dela (a moldura do gerenciador envolve a janela do
    /// app), até 4 níveis.
    ///
    /// # Safety
    /// `display` é a conexão aberta de [`with`].
    unsafe fn ours_in(lib: &Xlib, display: *mut Display, window: x11_dl::xlib::Window, ours: &[(aylis_core::ComponentId, u64)], depth: u32) -> Option<aylis_core::ComponentId> {
        if let Some((form, _)) = ours.iter().find(|(_, w)| *w == window as u64) {
            return Some(*form);
        }
        if depth == 0 {
            return None;
        }
        // SAFETY: a mesma conexão.
        unsafe { children(lib, display, window) }.into_iter().find_map(|child| {
            // SAFETY: a mesma conexão.
            unsafe { ours_in(lib, display, child, ours, depth - 1) }
        })
    }

    /// Das janelas de cima da tela para baixo, a primeira à vista que contém o ponto, pulando
    /// a de `skip`: a do app (o form dela) ou, se for de outro programa, nenhuma.
    pub(super) fn form_below(x: i32, y: i32, skip: aylis_core::ComponentId) -> Option<aylis_core::ComponentId> {
        if wayland_session() {
            return None;
        }
        let ours = WINDOWS.with(|w| w.borrow().clone());
        if ours.iter().all(|(f, _)| *f == skip) {
            return None;
        }
        with(|lib, display| {
            // SAFETY: a conexão é válida; as janelas são só ids do servidor (uma que deixou de
            // existir faz o `XGetWindowAttributes` falhar, e ela é pulada).
            unsafe {
                let root = (lib.XDefaultRootWindow)(display);
                for top in children(lib, display, root).into_iter().rev() {
                    let mut a: x11_dl::xlib::XWindowAttributes = std::mem::zeroed();
                    if (lib.XGetWindowAttributes)(display, top, &mut a) == 0 || a.map_state != x11_dl::xlib::IsViewable {
                        continue;
                    }
                    let (w, h) = (a.width + 2 * a.border_width, a.height + 2 * a.border_width);
                    if x < a.x || y < a.y || x >= a.x + w || y >= a.y + h {
                        continue;
                    }
                    match ours_in(lib, display, top, &ours, 4) {
                        Some(form) if form == skip => continue,
                        found => return found,
                    }
                }
                None
            }
        })
        .flatten()
    }

    /// A opacidade da janela X (`_NET_WM_WINDOW_OPACITY`, CARDINAL de 32 bits: 0 a
    /// 0xFFFFFFFF); opaca, a propriedade sai (a janela volta a ser composta como as outras).
    pub(super) fn set_opacity(window: u64, opacity: f32) {
        with(|lib, display| {
            // SAFETY: a conexão é válida; o nome do átomo é um C string estático; o dado é um
            // `c_ulong` (o formato 32 do Xlib) que vive durante a chamada. Uma janela que deixou
            // de existir só gera um erro assíncrono do servidor.
            unsafe {
                let atom = (lib.XInternAtom)(display, c"_NET_WM_WINDOW_OPACITY".as_ptr(), x11_dl::xlib::False);
                let window = window as x11_dl::xlib::Window;
                if opacity >= 0.999 {
                    (lib.XDeleteProperty)(display, window, atom);
                } else {
                    let value: std::os::raw::c_ulong = (f64::from(opacity.clamp(0.0, 1.0)) * f64::from(u32::MAX)).round() as std::os::raw::c_ulong;
                    (lib.XChangeProperty)(display, window, atom, x11_dl::xlib::XA_CARDINAL, 32, x11_dl::xlib::PropModeReplace, (&value as *const std::os::raw::c_ulong).cast(), 1);
                }
                (lib.XFlush)(display);
            }
        });
    }

    /// A forma da janela pela XFixes: a região de entrada sempre; a do desenho (`ShapeBounding`)
    /// só sem compositor (com ele, o alfa da janela já mostra a forma com a borda suave, e o
    /// recorte serrilharia a borda). Sem a `libXfixes`, nada.
    pub(super) fn set_shape(window: u64, rects: Option<&[(i32, i32, u32, u32)]>) {
        static FIXES: OnceLock<Option<x11_dl::xfixes::Xlib>> = OnceLock::new();
        let Some(fixes) = FIXES.get_or_init(|| x11_dl::xfixes::Xlib::open().ok()).as_ref() else { return };
        const SHAPE_BOUNDING: i32 = 0;
        const SHAPE_INPUT: i32 = 2;
        with(|lib, display| {
            // SAFETY: a conexão é válida e travada pelo `with`; os retângulos vivem durante a
            // chamada; a região criada é apagada depois de aplicada (o servidor copia).
            unsafe {
                let window = window as x11_dl::xlib::Window;
                let mut event_base = 0;
                let mut error_base = 0;
                if (fixes.XFixesQueryExtension)(display, &mut event_base, &mut error_base) == 0 {
                    return;
                }
                // A região de entrada (`ShapeInput`) é da XFixes 5: sem negociar a versão, o
                // servidor recusa (BadValue).
                let (mut major, minor) = (5, 0);
                if (fixes.XFixesQueryVersion)(display, &mut major, &minor) == 0 || major < 5 {
                    return;
                }
                let screen = (lib.XDefaultScreen)(display);
                let name = std::ffi::CString::new(format!("_NET_WM_CM_S{screen}")).unwrap_or_default();
                let composited = (lib.XGetSelectionOwner)(display, (lib.XInternAtom)(display, name.as_ptr(), x11_dl::xlib::False)) != 0;
                match rects {
                    None => {
                        (fixes.XFixesSetWindowShapeRegion)(display, window, SHAPE_INPUT, 0, 0, 0);
                        (fixes.XFixesSetWindowShapeRegion)(display, window, SHAPE_BOUNDING, 0, 0, 0);
                    }
                    Some(rects) => {
                        let mut list: Vec<x11_dl::xlib::XRectangle> = rects
                            .iter()
                            .map(|&(x, y, w, h)| x11_dl::xlib::XRectangle { x: x.clamp(i16::MIN as i32, i16::MAX as i32) as i16, y: y.clamp(i16::MIN as i32, i16::MAX as i32) as i16, width: w.min(u16::MAX as u32) as u16, height: h.min(u16::MAX as u32) as u16 })
                            .collect();
                        let region = (fixes.XFixesCreateRegion)(display, list.as_mut_ptr(), list.len() as i32);
                        (fixes.XFixesSetWindowShapeRegion)(display, window, SHAPE_INPUT, 0, 0, region);
                        (fixes.XFixesSetWindowShapeRegion)(display, window, SHAPE_BOUNDING, 0, 0, if composited { 0 } else { region });
                        (fixes.XFixesDestroyRegion)(display, region);
                    }
                }
                (lib.XFlush)(display);
            }
        });
    }

    /// A janela ativa (`_NET_ACTIVE_WINDOW`) está em tela cheia (`_NET_WM_STATE_FULLSCREEN`): um
    /// jogo, um vídeo. No Wayland, `None` (o app não vê as outras janelas).
    pub(super) fn foreground_fullscreen() -> Option<bool> {
        if wayland_session() {
            return None;
        }
        with(|lib, display| {
            // SAFETY: a conexão é válida; as propriedades são copiadas por `numbers`.
            unsafe {
                let root = (lib.XDefaultRootWindow)(display);
                let active = *numbers(lib, display, root, atom(lib, display, c"_NET_ACTIVE_WINDOW")).first()?;
                if active == 0 {
                    return Some(false);
                }
                let full = atom(lib, display, c"_NET_WM_STATE_FULLSCREEN") as u64;
                let states = quiet(lib, display, || numbers(lib, display, active as x11_dl::xlib::Window, atom(lib, display, c"_NET_WM_STATE")));
                Some(states.contains(&full))
            }
        })
        .flatten()
    }

    /// A área útil da tela (`_NET_WORKAREA` da área de trabalho atual: sem os painéis), na
    /// área de trabalho inteira. No Wayland, `None`.
    pub(super) fn work_area() -> Option<(i32, i32, u32, u32)> {
        if wayland_session() {
            return None;
        }
        with(|lib, display| {
            // SAFETY: a conexão é válida; as propriedades são copiadas por `numbers`.
            unsafe {
                let root = (lib.XDefaultRootWindow)(display);
                let areas = numbers(lib, display, root, atom(lib, display, c"_NET_WORKAREA"));
                let current = numbers(lib, display, root, atom(lib, display, c"_NET_CURRENT_DESKTOP")).first().copied().unwrap_or(0) as usize;
                let a = areas.chunks_exact(4).nth(current).or_else(|| areas.chunks_exact(4).next())?;
                Some((a[0] as i32, a[1] as i32, a[2] as u32, a[3] as u32))
            }
        })
        .flatten()
    }

    /// As dicas da janela ao gerenciador (EWMH): fora da barra de tarefas e do Alt+Tab
    /// (`_NET_WM_STATE_SKIP_TASKBAR` e `_SKIP_PAGER`), o tipo utilitário (`_NET_WM_WINDOW_TYPE_UTILITY`)
    /// e sem tomar o foco (o `input` do `WM_HINTS` desligado e `_NET_WM_USER_TIME` 0). Na janela
    /// já à vista, o estado vai pelo pedido ao gerenciador (a propriedade direta ele ignora).
    pub(super) fn set_hints(window: u64, skip_taskbar: bool, utility: bool, no_activate: bool) {
        with(|lib, display| {
            // SAFETY: a conexão é válida; os dados vivem durante as chamadas; uma janela que
            // deixou de existir só gera um erro, anotado pelo tratador do Aylis.
            unsafe {
                let window = window as x11_dl::xlib::Window;
                let state = atom(lib, display, c"_NET_WM_STATE");
                let skips = [atom(lib, display, c"_NET_WM_STATE_SKIP_TASKBAR"), atom(lib, display, c"_NET_WM_STATE_SKIP_PAGER")];
                let mut attributes: x11_dl::xlib::XWindowAttributes = std::mem::zeroed();
                let mapped = (lib.XGetWindowAttributes)(display, window, &mut attributes) != 0 && attributes.map_state != x11_dl::xlib::IsUnmapped;
                if mapped {
                    let root = (lib.XDefaultRootWindow)(display);
                    let mut event: x11_dl::xlib::XEvent = std::mem::zeroed();
                    event.client_message.type_ = x11_dl::xlib::ClientMessage;
                    event.client_message.window = window;
                    event.client_message.message_type = state;
                    event.client_message.format = 32;
                    // 1: acrescenta, 0: tira; o 1 do fim diz que o pedido é de um app comum.
                    event.client_message.data.set_long(0, i64::from(skip_taskbar));
                    event.client_message.data.set_long(1, skips[0] as i64);
                    event.client_message.data.set_long(2, skips[1] as i64);
                    event.client_message.data.set_long(3, 1);
                    let mask = x11_dl::xlib::SubstructureRedirectMask | x11_dl::xlib::SubstructureNotifyMask;
                    (lib.XSendEvent)(display, root, x11_dl::xlib::False, mask, &mut event);
                } else {
                    let mut list: Vec<std::os::raw::c_ulong> = numbers(lib, display, window, state).into_iter().filter(|a| !skips.contains(&(*a as x11_dl::xlib::Atom))).map(|a| a as std::os::raw::c_ulong).collect();
                    if skip_taskbar {
                        list.extend(skips.iter().map(|&a| a as std::os::raw::c_ulong));
                    }
                    (lib.XChangeProperty)(display, window, state, x11_dl::xlib::XA_ATOM, 32, x11_dl::xlib::PropModeReplace, list.as_ptr().cast(), list.len() as i32);
                }
                let kind = atom(lib, display, c"_NET_WM_WINDOW_TYPE");
                let value = atom(lib, display, if utility { c"_NET_WM_WINDOW_TYPE_UTILITY" } else { c"_NET_WM_WINDOW_TYPE_NORMAL" }) as std::os::raw::c_ulong;
                (lib.XChangeProperty)(display, window, kind, x11_dl::xlib::XA_ATOM, 32, x11_dl::xlib::PropModeReplace, (&value as *const std::os::raw::c_ulong).cast(), 1);
                let hints = (lib.XGetWMHints)(display, window);
                let hints = if hints.is_null() { (lib.XAllocWMHints)() } else { hints };
                if !hints.is_null() {
                    (*hints).flags |= x11_dl::xlib::InputHint;
                    (*hints).input = i32::from(!no_activate);
                    (lib.XSetWMHints)(display, window, hints);
                    (lib.XFree)(hints.cast());
                }
                let user_time = atom(lib, display, c"_NET_WM_USER_TIME");
                if no_activate {
                    let zero: std::os::raw::c_ulong = 0;
                    (lib.XChangeProperty)(display, window, user_time, x11_dl::xlib::XA_CARDINAL, 32, x11_dl::xlib::PropModeReplace, (&zero as *const std::os::raw::c_ulong).cast(), 1);
                }
                (lib.XSync)(display, x11_dl::xlib::False);
                let _ = crate::x_errors::take(display);
            }
        });
    }

    /// O estado EWMH da janela (os átomos do `_NET_WM_STATE`), para os testes.
    #[cfg(test)]
    pub(super) fn states(window: u64) -> Vec<String> {
        with(|lib, display| {
            // SAFETY: a conexão é válida; os nomes devolvidos são liberados com o `XFree`.
            unsafe {
                numbers(lib, display, window as x11_dl::xlib::Window, atom(lib, display, c"_NET_WM_STATE"))
                    .into_iter()
                    .map(|a| {
                        let name = (lib.XGetAtomName)(display, a as x11_dl::xlib::Atom);
                        let text = std::ffi::CStr::from_ptr(name).to_string_lossy().into_owned();
                        (lib.XFree)(name.cast());
                        text
                    })
                    .collect()
            }
        })
        .unwrap_or_default()
    }

    /// O `WM_TRANSIENT_FOR` da janela: a dona, ou nenhuma (a propriedade sai).
    pub(super) fn set_transient_for(window: u64, owner: Option<u64>) {
        with(|lib, display| {
            // SAFETY: a conexão é válida; as janelas são ids do servidor (uma que deixou de
            // existir só gera um erro, anotado pelo tratador do Aylis).
            unsafe {
                let window = window as x11_dl::xlib::Window;
                match owner {
                    Some(owner) => {
                        (lib.XSetTransientForHint)(display, window, owner as x11_dl::xlib::Window);
                    }
                    None => {
                        (lib.XDeleteProperty)(display, window, x11_dl::xlib::XA_WM_TRANSIENT_FOR);
                    }
                }
                (lib.XSync)(display, x11_dl::xlib::False);
                let _ = crate::x_errors::take(display);
            }
        });
    }

    /// Guarda a janela X do form (a do winit; a anterior do mesmo form sai).
    pub(super) fn track(form: aylis_core::ComponentId, window: u64) {
        WINDOWS.with(|w| {
            let mut w = w.borrow_mut();
            w.retain(|(f, _)| *f != form);
            w.push((form, window));
        });
    }

    /// O form cuja janela está à vista no ponto (pixels da tela): desce da janela raiz pela
    /// filha mapeada que contém o ponto (o servidor dá a de cima, na ordem real), passando pela
    /// moldura do gerenciador, até achar uma janela do app. Minimizada não é mapeada, e outro
    /// programa por cima dá a janela dele: `None`.
    pub(super) fn form_at(x: i32, y: i32) -> Option<aylis_core::ComponentId> {
        if wayland_session() {
            return None;
        }
        let ours = WINDOWS.with(|w| w.borrow().clone());
        if ours.is_empty() {
            return None;
        }
        with(|lib, display| {
            // SAFETY: a conexão é válida; as janelas são só ids do servidor (uma que deixou de
            // existir faz o `XTranslateCoordinates` falhar, e a busca para).
            unsafe {
                let root = (lib.XDefaultRootWindow)(display);
                let mut current = root;
                for _ in 0..32 {
                    let (mut dx, mut dy, mut child) = (0, 0, 0);
                    if (lib.XTranslateCoordinates)(display, root, current, x, y, &mut dx, &mut dy, &mut child) == 0 || child == 0 {
                        return None;
                    }
                    if let Some((form, _)) = ours.iter().find(|(_, w)| *w == child as u64) {
                        return Some(*form);
                    }
                    current = child;
                }
                None
            }
        })
        .flatten()
    }

    /// O Caps Lock e o Num Lock (os bits do `LockMask` e do `Mod2Mask` do ponteiro) e o Scroll
    /// Lock (a luz 3 do teclado no `XGetKeyboardControl`: o Scroll Lock não é modificador no X).
    pub(super) fn lock_keys() -> Option<aylis_core::LockKeys> {
        with(|lib, display| {
            let (mut root, mut child) = (0, 0);
            let (mut rx, mut ry, mut wx, mut wy, mut mask) = (0, 0, 0, 0, 0u32);
            // SAFETY: idem; o `XKeyboardState` é preenchido pelo servidor.
            let (ok, leds) = unsafe {
                let window = (lib.XDefaultRootWindow)(display);
                let ok = (lib.XQueryPointer)(display, window, &mut root, &mut child, &mut rx, &mut ry, &mut wx, &mut wy, &mut mask);
                let mut keyboard: x11_dl::xlib::XKeyboardState = std::mem::zeroed();
                (lib.XGetKeyboardControl)(display, &mut keyboard);
                (ok, keyboard.led_mask)
            };
            (ok != 0).then_some(aylis_core::LockKeys {
                caps_lock: mask & x11_dl::xlib::LockMask != 0,
                num_lock: mask & x11_dl::xlib::Mod2Mask != 0,
                scroll_lock: leds & 4 != 0,
            })
        })
        .flatten()
    }

    /// O Shift, o Control, o Alt (`Mod1Mask`) e o Super (`Mod4Mask`) apertados agora, pela
    /// máscara do `XQueryPointer`. No Wayland, `None` (o XWayland só sabe das teclas com o foco
    /// numa janela X): vale a última entrada que o app recebeu.
    pub(super) fn modifier_keys() -> Option<aylis_core::Modifiers> {
        if wayland_session() {
            return None;
        }
        with(|lib, display| {
            let (mut root, mut child) = (0, 0);
            let (mut rx, mut ry, mut wx, mut wy, mut mask) = (0, 0, 0, 0, 0u32);
            // SAFETY: a conexão é válida e os ponteiros são das variáveis acima.
            let ok = unsafe {
                let window = (lib.XDefaultRootWindow)(display);
                (lib.XQueryPointer)(display, window, &mut root, &mut child, &mut rx, &mut ry, &mut wx, &mut wy, &mut mask)
            };
            (ok != 0).then_some(aylis_core::Modifiers {
                shift: mask & x11_dl::xlib::ShiftMask != 0,
                ctrl: mask & x11_dl::xlib::ControlMask != 0,
                alt: mask & x11_dl::xlib::Mod1Mask != 0,
                meta: mask & x11_dl::xlib::Mod4Mask != 0,
                ..Default::default()
            })
        })
        .flatten()
    }

    /// A área da tela pelo `XGetImage` da janela raiz, reduzida pelo ponto mais perto. No Wayland,
    /// pelo portal Screenshot: a raiz do XWayland não tem o que as janelas nativas mostram, e a
    /// imagem sairia preta como se a captura tivesse dado certo.
    pub(super) fn capture(area: (i32, i32, u32, u32), max_width: u32) -> Result<aylis_core::Image, String> {
        let failed = || aylis_core::messages::t("A captura da tela não existe neste sistema.");
        if wayland_desktop() {
            return crate::screenshot_portal::capture(area, max_width);
        }
        // SAFETY: a raiz da conexão aberta.
        with(|lib, display| unsafe { grab(lib, display, (lib.XDefaultRootWindow)(display), area, max_width) }).unwrap_or_else(|| Err(failed()))
    }

    /// A área `area` da janela `window` pelo `XGetImage`, reduzida pelo ponto mais perto (só o
    /// formato comum de 32 bits por pixel).
    ///
    /// # Safety
    /// `display` é a conexão aberta de [`with`], e `window` uma janela à vista nela.
    unsafe fn grab(lib: &Xlib, display: *mut Display, window: x11_dl::xlib::Window, area: (i32, i32, u32, u32), max_width: u32) -> Result<aylis_core::Image, String> {
        let failed = || aylis_core::messages::t("A captura da tela não existe neste sistema.");
        {
            let (x, y, width, height) = area;
            // SAFETY: a imagem é lida pelos campos dela e liberada com o `XDestroyImage`.
            unsafe {
                let image = (lib.XGetImage)(display, window, x, y, width, height, !0, x11_dl::xlib::ZPixmap);
                if image.is_null() {
                    return Err(failed());
                }
                let im = &*image;
                // Só o formato comum de 32 bits por pixel (BGRX); outro, o erro.
                let bits = im.bits_per_pixel;
                let (w, h) = super::scaled(width, height, max_width);
                let mut out = vec![0u8; w as usize * h as usize * 4];
                if bits == 32 {
                    for ty in 0..h {
                        let sy = (u64::from(ty) * u64::from(height) / u64::from(h)) as i32;
                        for tx in 0..w {
                            let sx = (u64::from(tx) * u64::from(width) / u64::from(w)) as i32;
                            let p = im.data.add(sy as usize * im.bytes_per_line as usize + sx as usize * 4) as *const u8;
                            let o = (ty as usize * w as usize + tx as usize) * 4;
                            out[o] = *p.add(2);
                            out[o + 1] = *p.add(1);
                            out[o + 2] = *p;
                            out[o + 3] = 255;
                        }
                    }
                }
                (lib.XDestroyImage)(image);
                if bits == 32 { Ok(aylis_core::Image::rgba(w, h, out)) } else { Err(failed()) }
            }
        }
    }

    // --- As janelas dos outros programas (o `Screen.system_windows`) -----------------------

    /// Roda `f` e espera as respostas do servidor (o `XSync`), descartando os erros da leitura:
    /// uma janela de outro programa que some no meio dá `BadWindow` e propriedade vazia, e o
    /// tratador do Aylis (`x_errors`) já os anota em vez de encerrar o processo.
    ///
    /// # Safety
    /// `display` é a conexão aberta de [`with`].
    unsafe fn quiet<T>(lib: &Xlib, display: *mut Display, f: impl FnOnce() -> T) -> T {
        // SAFETY: a conexão aberta.
        unsafe {
            let out = f();
            (lib.XSync)(display, x11_dl::xlib::False);
            let _ = crate::x_errors::take(display);
            out
        }
    }

    /// O átomo de um nome.
    ///
    /// # Safety
    /// `display` é a conexão aberta de [`with`].
    unsafe fn atom(lib: &Xlib, display: *mut Display, name: &std::ffi::CStr) -> x11_dl::xlib::Atom {
        // SAFETY: o nome é um texto C válido.
        unsafe { (lib.XInternAtom)(display, name.as_ptr(), x11_dl::xlib::False) }
    }

    /// Uma propriedade da janela, crua: o formato (8, 16 ou 32) e os itens. No formato 32, cada
    /// item é um `long` do C (8 bytes no Linux de 64 bits).
    ///
    /// # Safety
    /// `display` é a conexão aberta de [`with`].
    unsafe fn property(lib: &Xlib, display: *mut Display, window: x11_dl::xlib::Window, name: x11_dl::xlib::Atom) -> Option<(i32, Vec<u8>, usize)> {
        let (mut kind, mut format, mut count, mut after) = (0, 0, 0, 0);
        let mut data: *mut u8 = std::ptr::null_mut();
        // SAFETY: os ponteiros são das variáveis acima; o que o servidor devolve é copiado e
        // liberado com o `XFree`.
        unsafe {
            let ok = (lib.XGetWindowProperty)(display, window, name, 0, 1 << 16, x11_dl::xlib::False, 0, &mut kind, &mut format, &mut count, &mut after, &mut data);
            if ok != 0 || data.is_null() {
                return None;
            }
            let size = match format {
                8 => 1,
                16 => std::mem::size_of::<std::os::raw::c_short>(),
                32 => std::mem::size_of::<std::os::raw::c_ulong>(),
                _ => 0,
            };
            let bytes = std::slice::from_raw_parts(data, count as usize * size).to_vec();
            (lib.XFree)(data.cast());
            Some((format, bytes, count as usize))
        }
    }

    /// Uma propriedade de números (formato 32), como `u64`.
    ///
    /// # Safety
    /// `display` é a conexão aberta de [`with`].
    unsafe fn numbers(lib: &Xlib, display: *mut Display, window: x11_dl::xlib::Window, name: x11_dl::xlib::Atom) -> Vec<u64> {
        // SAFETY: a mesma conexão.
        match unsafe { property(lib, display, window, name) } {
            Some((32, bytes, _)) => bytes.chunks_exact(std::mem::size_of::<std::os::raw::c_ulong>()).map(|c| {
                let mut v = [0u8; 8];
                v[..c.len()].copy_from_slice(c);
                u64::from_ne_bytes(v)
            }).collect(),
            _ => Vec::new(),
        }
    }

    /// O título: o `_NET_WM_NAME` (UTF-8) ou o `WM_NAME` (Latin-1).
    ///
    /// # Safety
    /// `display` é a conexão aberta de [`with`].
    unsafe fn title(lib: &Xlib, display: *mut Display, window: x11_dl::xlib::Window) -> String {
        // SAFETY: a mesma conexão.
        unsafe {
            if let Some((8, bytes, _)) = property(lib, display, window, atom(lib, display, c"_NET_WM_NAME")) {
                if !bytes.is_empty() {
                    return String::from_utf8_lossy(&bytes).trim_end_matches('\0').to_string();
                }
            }
            match property(lib, display, window, x11_dl::xlib::XA_WM_NAME) {
                Some((8, bytes, _)) => bytes.iter().take_while(|b| **b != 0).map(|b| char::from(*b)).collect(),
                _ => String::new(),
            }
        }
    }

    /// A classe do `WM_CLASS` (`instância\0classe\0`): a segunda parte.
    unsafe fn wm_class(lib: &Xlib, display: *mut Display, window: x11_dl::xlib::Window) -> String {
        // SAFETY: a mesma conexão.
        match unsafe { property(lib, display, window, x11_dl::xlib::XA_WM_CLASS) } {
            Some((8, bytes, _)) => {
                let mut parts = bytes.split(|b| *b == 0).filter(|p| !p.is_empty());
                let instance = parts.next().unwrap_or_default();
                String::from_utf8_lossy(parts.next().unwrap_or(instance)).into_owned()
            }
            _ => String::new(),
        }
    }

    /// O nome do executável de um processo (`/proc/<pid>/exe`, ou o `comm` quando o sistema não
    /// deixa ler o link).
    fn process_name(pid: u32) -> String {
        if pid == 0 {
            return String::new();
        }
        if let Ok(exe) = std::fs::read_link(format!("/proc/{pid}/exe")) {
            if let Some(name) = exe.file_name() {
                return name.to_string_lossy().trim_end_matches(" (deleted)").to_string();
            }
        }
        std::fs::read_to_string(format!("/proc/{pid}/comm")).map(|c| c.trim().to_string()).unwrap_or_default()
    }

    /// As janelas de topo dos outros programas, de cima para baixo: as que o gerenciador de
    /// janelas lista (o `_NET_CLIENT_LIST_STACKING`, a barra de tarefas), do tipo normal, sem o
    /// `_NET_WM_STATE_SKIP_TASKBAR`, da área de trabalho virtual de agora, com título, fora as
    /// deste processo. A área é a da moldura (o `_NET_FRAME_EXTENTS`), sem a sombra das janelas
    /// do GTK (o `_GTK_FRAME_EXTENTS`). Na sessão Wayland, nenhuma: o sistema não mostra as
    /// janelas dos outros (as do XWayland seriam só uma parte).
    pub(super) fn system_windows() -> Option<Vec<aylis_core::system_windows::SystemWindow>> {
        if wayland_session() {
            return Some(Vec::new());
        }
        // SAFETY: a conexão aberta; as janelas são só ids do servidor, e uma que some no meio dá
        // erro (ignorado) e propriedade vazia.
        with(|lib, display| unsafe { quiet(lib, display, || list_windows(lib, display)) })
    }

    /// # Safety
    /// `display` é a conexão aberta de [`with`], com os erros ignorados ([`quiet`]).
    unsafe fn list_windows(lib: &Xlib, display: *mut Display) -> Vec<aylis_core::system_windows::SystemWindow> {
        use x11_dl::xlib::XWindowAttributes;
        let me = std::process::id();
        let mut out = Vec::new();
        // SAFETY: a conexão aberta (quem chama garante).
        unsafe {
            let root = (lib.XDefaultRootWindow)(display);
            let a = |name: &std::ffi::CStr| atom(lib, display, name);
            let mut clients = numbers(lib, display, root, a(c"_NET_CLIENT_LIST_STACKING"));
            if clients.is_empty() {
                clients = numbers(lib, display, root, a(c"_NET_CLIENT_LIST"));
            }
            let current = numbers(lib, display, root, a(c"_NET_CURRENT_DESKTOP")).first().copied();
            let (normal, skip, hidden) = (a(c"_NET_WM_WINDOW_TYPE_NORMAL"), a(c"_NET_WM_STATE_SKIP_TASKBAR"), a(c"_NET_WM_STATE_HIDDEN"));
            // Do topo para baixo (a lista do gerenciador vem de baixo para cima).
            for &id in clients.iter().rev() {
                let window = id as x11_dl::xlib::Window;
                let types = numbers(lib, display, window, a(c"_NET_WM_WINDOW_TYPE"));
                if !types.is_empty() && !types.contains(&normal) {
                    continue;
                }
                if types.is_empty() {
                    // Sem tipo, a janela de outra (um diálogo) não entra, como no Windows.
                    let mut owner = 0;
                    if (lib.XGetTransientForHint)(display, window, &mut owner) != 0 && owner != 0 {
                        continue;
                    }
                }
                let state = numbers(lib, display, window, a(c"_NET_WM_STATE"));
                if state.contains(&skip) {
                    continue;
                }
                // A de outra área de trabalho virtual fica fora (no Windows, a escondida pelo DWM);
                // 0xFFFFFFFF: a que aparece em todas.
                if let (Some(desk), Some(now)) = (numbers(lib, display, window, a(c"_NET_WM_DESKTOP")).first().copied(), current) {
                    if desk != 0xFFFF_FFFF && desk != now {
                        continue;
                    }
                }
                let pid = numbers(lib, display, window, a(c"_NET_WM_PID")).first().copied().unwrap_or(0) as u32;
                if pid == me {
                    continue;
                }
                let title = title(lib, display, window);
                if title.is_empty() {
                    continue;
                }
                let mut attrs: XWindowAttributes = std::mem::zeroed();
                if (lib.XGetWindowAttributes)(display, window, &mut attrs) == 0 {
                    continue;
                }
                let (mut x, mut y, mut child) = (0, 0, 0);
                (lib.XTranslateCoordinates)(display, window, root, 0, 0, &mut x, &mut y, &mut child);
                let (mut width, mut height) = (attrs.width, attrs.height);
                // A moldura do gerenciador em volta; a sombra do GTK (que fica dentro da janela)
                // sai. Os dois são (esquerda, direita, cima, baixo).
                let frame = numbers(lib, display, window, a(c"_NET_FRAME_EXTENTS"));
                let shadow = numbers(lib, display, window, a(c"_GTK_FRAME_EXTENTS"));
                let side = |v: &[u64], i: usize| v.get(i).copied().unwrap_or(0) as i32;
                // A área do cliente: a janela do app, sem a sombra que o GTK desenha dentro dela.
                let client =
                    (x + side(&shadow, 0), y + side(&shadow, 2), width - side(&shadow, 0) - side(&shadow, 1), height - side(&shadow, 2) - side(&shadow, 3));
                if frame.len() == 4 {
                    x -= side(&frame, 0);
                    y -= side(&frame, 2);
                    width += side(&frame, 0) + side(&frame, 1);
                    height += side(&frame, 2) + side(&frame, 3);
                }
                if shadow.len() == 4 {
                    x += side(&shadow, 0);
                    y += side(&shadow, 2);
                    width -= side(&shadow, 0) + side(&shadow, 1);
                    height -= side(&shadow, 2) + side(&shadow, 3);
                }
                out.push(aylis_core::system_windows::SystemWindow {
                    id,
                    title,
                    process: process_name(pid),
                    process_id: pid,
                    class: wm_class(lib, display, window),
                    x,
                    y,
                    width: width.max(0) as u32,
                    height: height.max(0) as u32,
                    client_x: client.0,
                    client_y: client.1,
                    client_width: client.2.max(0) as u32,
                    client_height: client.3.max(0) as u32,
                    minimized: state.contains(&hidden),
                });
            }
        }
        out
    }

    /// A imagem da janela `id` pelo `XGetImage` (a área dela, sem a moldura do gerenciador e sem
    /// a sombra do GTK), reduzida para no máximo `max_width` de largura. Coberta por outra
    /// janela, vem o conteúdo dela: com compositor, o `XGetImage` já lê o que ela desenhou; sem
    /// compositor, a janela passa a ser redirecionada pelo XComposite ([`redirect`]); minimizada,
    /// erro.
    pub(super) fn capture_window(id: u64, max_width: u32) -> Result<aylis_core::Image, String> {
        let failed = || aylis_core::messages::t("A captura da tela não deu certo.");
        if id == 0 || wayland_session() {
            return Err(failed());
        }
        with(|lib, display| {
            // SAFETY: a conexão aberta; a janela que não existe ou não está à vista dá erro
            // (ignorado) antes do `XGetImage`.
            unsafe {
                quiet(lib, display, || {
                    let window = id as x11_dl::xlib::Window;
                    let mut attrs: x11_dl::xlib::XWindowAttributes = std::mem::zeroed();
                    if (lib.XGetWindowAttributes)(display, window, &mut attrs) == 0 || attrs.map_state != x11_dl::xlib::IsViewable {
                        return Err(failed());
                    }
                    redirect(lib, display, window);
                    let shadow = numbers(lib, display, window, atom(lib, display, c"_GTK_FRAME_EXTENTS"));
                    let side = |i: usize| shadow.get(i).copied().unwrap_or(0) as i32;
                    let (x, y) = (side(0), side(2));
                    let width = (attrs.width - side(0) - side(1)).max(1) as u32;
                    let height = (attrs.height - side(2) - side(3)).max(1) as u32;
                    grab(lib, display, window, (x, y, width, height), max_width).map_err(|_| failed())
                })
            }
        })
        .unwrap_or_else(|| Err(failed()))
    }

    /// Sem compositor, a parte coberta de uma janela não existe em lugar nenhum: o
    /// `XCompositeRedirectWindow` (automático: o servidor continua mostrando a janela igual) dá a
    /// ela uma imagem própria, que o `XGetImage` lê inteira. A janela fica redirecionada até o
    /// app fechar (desfazer e refazer a cada captura perderia o desenho). Na primeira vez, espera
    /// o programa redesenhar (o servidor pede pelo `Expose`). Com compositor, ou sem a
    /// `libXcomposite`, nada.
    ///
    /// # Safety
    /// `display` é a conexão aberta de [`with`].
    unsafe fn redirect(lib: &Xlib, display: *mut Display, window: x11_dl::xlib::Window) {
        type RedirectWindow = unsafe extern "C" fn(*mut Display, x11_dl::xlib::Window, i32);
        static COMPOSITE: OnceLock<Option<(libloading::Library, RedirectWindow)>> = OnceLock::new();
        static DONE: std::sync::Mutex<Vec<x11_dl::xlib::Window>> = std::sync::Mutex::new(Vec::new());
        // SAFETY: a conexão aberta.
        unsafe {
            let screen = (lib.XDefaultScreen)(display);
            let name = std::ffi::CString::new(format!("_NET_WM_CM_S{screen}")).unwrap_or_default();
            if (lib.XGetSelectionOwner)(display, atom(lib, display, &name)) != 0 {
                return;
            }
        }
        let Ok(mut done) = DONE.lock() else { return };
        if done.contains(&window) {
            return;
        }
        let composite = COMPOSITE.get_or_init(|| {
            // SAFETY: a biblioteca do sistema, carregada uma vez e mantida até o fim.
            let library = ["libXcomposite.so.1", "libXcomposite.so"].iter().find_map(|n| unsafe { libloading::Library::new(n) }.ok())?;
            // SAFETY: a assinatura do `XCompositeRedirectWindow` da `Xcomposite.h`.
            let redirect = unsafe { library.get::<RedirectWindow>(b"XCompositeRedirectWindow\0") }.ok().map(|f| *f)?;
            Some((library, redirect))
        });
        let Some((_, redirect_window)) = composite else { return };
        // SAFETY: a conexão aberta; `CompositeRedirectAutomatic` = 0.
        unsafe {
            redirect_window(display, window, 0);
            (lib.XSync)(display, x11_dl::xlib::False);
        }
        done.push(window);
        std::thread::sleep(std::time::Duration::from_millis(150));
    }

    /// O tema e o tamanho de cursor do X (o `Xcursor.theme` e o `Xcursor.size` dos recursos),
    /// quando há conexão.
    pub(super) fn cursor_theme(xcursor: &x11_dl::xcursor::Xcursor) -> Option<(Option<String>, i32)> {
        with(|_, display| {
            // SAFETY: a conexão aberta; o texto do tema é do Xcursor (não é liberado aqui).
            unsafe {
                let theme = (xcursor.XcursorGetTheme)(display);
                let theme = (!theme.is_null()).then(|| std::ffi::CStr::from_ptr(theme).to_string_lossy().into_owned());
                (theme, (xcursor.XcursorGetDefaultSize)(display))
            }
        })
    }
}

/// A imagem de um cursor do sistema no Linux: a do tema do Xcursor (o mesmo que o winit usa), no
/// tamanho pedido. O tema: o `XCURSOR_THEME`, o dos recursos do X ou o `default`; o tamanho
/// natural: o `XCURSOR_SIZE`, o do X ou 24. Vale também no Wayland (os arquivos do tema são os
/// mesmos). Sem a `libXcursor`, ou sem a forma no tema, nada.
#[cfg(all(target_os = "linux", not(target_os = "android")))]
mod cursor_theme {
    use std::ffi::CString;
    use std::sync::OnceLock;

    use aylis_core::CursorShape;
    use aylis_core::system_windows::SystemCursorImage;
    use x11_dl::xcursor::Xcursor;

    /// Os nomes de cada forma no tema: o do CSS (os temas atuais) e os antigos do X.
    fn names(shape: CursorShape) -> &'static [&'static str] {
        match shape {
            CursorShape::Default => &["default", "left_ptr"],
            CursorShape::Pointer => &["pointer", "hand2", "hand1"],
            CursorShape::Text => &["text", "xterm"],
            CursorShape::Wait => &["wait", "watch"],
            CursorShape::Crosshair => &["crosshair", "cross"],
            CursorShape::Move => &["move", "fleur", "all-scroll"],
            CursorShape::NotAllowed => &["not-allowed", "crossed_circle", "forbidden"],
            CursorShape::ResizeHorizontal => &["ew-resize", "sb_h_double_arrow", "h_double_arrow"],
            CursorShape::ResizeVertical => &["ns-resize", "sb_v_double_arrow", "v_double_arrow"],
            CursorShape::ResizeNeSw => &["nesw-resize", "fd_double_arrow", "bottom_left_corner"],
            CursorShape::ResizeNwSe => &["nwse-resize", "bd_double_arrow", "bottom_right_corner"],
            CursorShape::Grab => &["grab", "openhand"],
            CursorShape::Grabbing => &["grabbing", "closedhand"],
            CursorShape::Progress => &["progress", "left_ptr_watch", "half-busy"],
            CursorShape::Help => &["help", "question_arrow", "left_ptr_help", "whats_this"],
            CursorShape::Pen => &["pencil"],
            CursorShape::None => &[],
        }
    }

    fn library() -> Option<&'static Xcursor> {
        static LIB: OnceLock<Option<Xcursor>> = OnceLock::new();
        LIB.get_or_init(|| Xcursor::open().ok()).as_ref()
    }

    pub(super) fn image(shape: CursorShape, size: u32) -> Option<SystemCursorImage> {
        let names = names(shape);
        if names.is_empty() {
            return None;
        }
        let lib = library()?;
        let (x_theme, x_size) = super::x11::cursor_theme(lib).unwrap_or((None, 0));
        let theme = std::env::var("XCURSOR_THEME").ok().filter(|t| !t.is_empty()).or(x_theme).unwrap_or_else(|| "default".into());
        let natural = std::env::var("XCURSOR_SIZE").ok().and_then(|s| s.parse::<i32>().ok()).filter(|s| *s > 0).unwrap_or(if x_size > 0 { x_size } else { 24 });
        let side = if size == 0 { natural as u32 } else { size.clamp(1, 256) };
        let theme = CString::new(theme).ok()?;
        for name in names {
            let Ok(cname) = CString::new(*name) else { continue };
            // SAFETY: os textos são C válidos; a imagem devolvida é lida pelos campos dela (os
            // pixels: `width × height` de 32 bits) e liberada com o `XcursorImageDestroy`.
            unsafe {
                let image = (lib.XcursorLibraryLoadImage)(cname.as_ptr(), theme.as_ptr(), side as i32);
                if image.is_null() {
                    continue;
                }
                let im = &*image;
                let (w, h) = (im.width, im.height);
                let argb = if im.pixels.is_null() || w == 0 || h == 0 { Vec::new() } else { std::slice::from_raw_parts(im.pixels, (w * h) as usize).to_vec() };
                let (hx, hy) = (im.xhot, im.yhot);
                (lib.XcursorImageDestroy)(image);
                if argb.is_empty() {
                    continue;
                }
                return Some(resized(&argb, w, h, hx, hy, side));
            }
        }
        None
    }

    /// Os pixels do Xcursor (ARGB pré-multiplicado, um `u32` por pixel) em RGBA sem
    /// pré-multiplicar, levados a `side × side` (o tema tem só alguns tamanhos, como 24, 32 e 48)
    /// pela média dos vizinhos, como o Windows faz com o cursor no tamanho pedido.
    pub(super) fn resized(argb: &[u32], w: u32, h: u32, hot_x: u32, hot_y: u32, side: u32) -> SystemCursorImage {
        let (tw, th) = if w == side && h == side { (w, h) } else { (side, ((u64::from(h) * u64::from(side)) / u64::from(w.max(1))).max(1) as u32) };
        let channel = |p: u32, shift: u32| ((p >> shift) & 0xFF) as f32;
        let mut rgba = Vec::with_capacity((tw * th * 4) as usize);
        for ty in 0..th {
            for tx in 0..tw {
                // O pedaço do original que cai neste pixel, com o peso de cada um (o filtro de
                // caixa: o certo para reduzir, e na ampliação vira o vizinho mais perto).
                let (x0, x1) = (tx as f32 * w as f32 / tw as f32, (tx + 1) as f32 * w as f32 / tw as f32);
                let (y0, y1) = (ty as f32 * h as f32 / th as f32, (ty + 1) as f32 * h as f32 / th as f32);
                let mut acc = [0f32; 4];
                let mut total = 0f32;
                let mut sy = y0.floor() as u32;
                while (sy as f32) < y1 && sy < h {
                    let wy = (y1.min(sy as f32 + 1.0) - y0.max(sy as f32)).max(0.0);
                    let mut sx = x0.floor() as u32;
                    while (sx as f32) < x1 && sx < w {
                        let wx = (x1.min(sx as f32 + 1.0) - x0.max(sx as f32)).max(0.0);
                        let p = argb[(sy * w + sx) as usize];
                        let weight = wx * wy;
                        acc[0] += channel(p, 16) * weight;
                        acc[1] += channel(p, 8) * weight;
                        acc[2] += channel(p, 0) * weight;
                        acc[3] += channel(p, 24) * weight;
                        total += weight;
                        sx += 1;
                    }
                    sy += 1;
                }
                let total = total.max(f32::EPSILON);
                let a = acc[3] / total;
                // Sem a pré-multiplicação: a cor dividida pelo alfa.
                let un = |c: f32| if a <= 0.0 { 0 } else { ((c / total) * 255.0 / a).round().clamp(0.0, 255.0) as u8 };
                rgba.extend_from_slice(&[un(acc[0]), un(acc[1]), un(acc[2]), a.round().clamp(0.0, 255.0) as u8]);
            }
        }
        let scale = |v: u32, from: u32, to: u32| ((u64::from(v) * u64::from(to)) / u64::from(from.max(1))).min(u64::from(to.saturating_sub(1))) as u32;
        SystemCursorImage { width: tw, height: th, hot_x: scale(hot_x, w, tw), hot_y: scale(hot_y, h, th), rgba }
    }
}

/// O Linux: o cursor do tema sempre; as janelas, a captura e o cursor de verdade só numa sessão
/// X11 com outros programas abertos (a VM Mint, `--ignored`).
#[cfg(all(test, target_os = "linux"))]
mod linux_tests {
    use aylis_core::{CursorShape, DesktopService};

    /// Relatado por um app: no Wayland, a captura do monitor pelo X11 voltava preta pelo
    /// XWayland, como se tivesse dado certo. Lá, ela vai pelo portal Screenshot; sem o portal
    /// (o WSLg), o erro documentado. Com o portal, o sistema pergunta: pula. Fora do Wayland, pula.
    #[test]
    fn the_monitor_capture_on_wayland_goes_through_the_portal() {
        if !super::x11::wayland_desktop() {
            eprintln!("[aylis-skip] aviso: a sessão não é Wayland; teste pulado");
            return;
        }
        let portal = std::process::Command::new("busctl").args(["--user", "status", "org.freedesktop.portal.Desktop"]).output().is_ok_and(|o| o.status.success());
        if portal {
            eprintln!("[aylis-skip] aviso: com o portal, o sistema pergunta ao usuário; teste pulado");
            return;
        }
        let error = super::x11::capture((0, 0, 64, 64), 0).unwrap_err();
        assert_eq!(error, aylis_core::messages::t("A captura da tela não existe neste sistema."));
    }

    /// A dona no X11: o `WM_TRANSIENT_FOR` posto e tirado numa janela de verdade (duas janelas
    /// simples na conexão do Aylis, sem o winit), e uma janela que não existe não derruba o
    /// processo (o erro fica com o tratador do Aylis).
    #[test]
    #[ignore = "precisa de um servidor X (a VM Mint)"]
    fn the_owner_becomes_the_transient_for_hint() {
        let ids = super::x11::with(|lib, display| {
            // SAFETY: a conexão aberta; as duas janelas são criadas e destruídas aqui.
            unsafe {
                let root = (lib.XDefaultRootWindow)(display);
                let a = (lib.XCreateSimpleWindow)(display, root, 0, 0, 100, 100, 0, 0, 0);
                let b = (lib.XCreateSimpleWindow)(display, root, 0, 0, 100, 100, 0, 0, 0);
                (lib.XSync)(display, x11_dl::xlib::False);
                (a, b)
            }
        })
        .expect("o servidor X");
        let hint = || {
            super::x11::with(|lib, display| {
                let mut owner = 0;
                // SAFETY: a conexão aberta e a janela criada acima.
                let ok = unsafe { (lib.XGetTransientForHint)(display, ids.1, &mut owner) };
                (ok != 0).then_some(owner)
            })
            .flatten()
        };
        super::x11::set_transient_for(ids.1 as u64, Some(ids.0 as u64));
        assert_eq!(hint(), Some(ids.0), "a dona posta");
        super::x11::set_transient_for(ids.1 as u64, None);
        assert_eq!(hint(), None, "sem dona, a propriedade sai");
        // Uma janela que não existe: o erro é do servidor, e o processo segue.
        super::x11::set_transient_for(0x7fff_fff0, Some(ids.0 as u64));
        super::x11::with(|lib, display| {
            // SAFETY: as janelas criadas acima.
            unsafe {
                (lib.XDestroyWindow)(display, ids.0);
                (lib.XDestroyWindow)(display, ids.1);
                (lib.XSync)(display, x11_dl::xlib::False);
            }
        });
    }

    /// Pedido de um app de gravação: sem compositor, a foto de uma janela coberta traz o conteúdo
    /// dela (o XComposite), não o da janela de cima. Uma vermelha coberta por uma azul; a foto da
    /// vermelha sai vermelha. Rode num servidor sem compositor: `Xvfb :99 &` e `DISPLAY=:99`.
    #[test]
    #[ignore = "precisa de um servidor X sem compositor (o Xvfb)"]
    fn a_covered_window_is_captured_with_its_own_content() {
        let (red, blue) = super::x11::with(|lib, display| {
            // SAFETY: a conexão aberta; as duas janelas são criadas e destruídas aqui.
            unsafe {
                let root = (lib.XDefaultRootWindow)(display);
                let red = (lib.XCreateSimpleWindow)(display, root, 10, 10, 200, 150, 0, 0, 0xFF_00_00);
                let blue = (lib.XCreateSimpleWindow)(display, root, 0, 0, 400, 300, 0, 0, 0x00_00_FF);
                (lib.XMapWindow)(display, red);
                (lib.XMapRaised)(display, blue);
                (lib.XSync)(display, x11_dl::xlib::False);
                (red, blue)
            }
        })
        .expect("o servidor X");
        std::thread::sleep(std::time::Duration::from_millis(200));
        let image = super::x11::capture_window(red as u64, 400).expect("a captura");
        let aylis_core::ImageSource::Rgba { width, height, pixels } = image.source() else { panic!("a captura sai em RGBA") };
        let middle = ((height / 2 * width + width / 2) * 4) as usize;
        let pixel = &pixels[middle..middle + 3];
        eprintln!("{width}x{height}, o meio: {pixel:?}");
        assert_eq!((*width, *height), (200, 150));
        assert!(pixel[0] > 200 && pixel[2] < 50, "o vermelho da janela coberta, não o azul de cima: {pixel:?}");
        super::x11::with(|lib, display| {
            // SAFETY: as janelas criadas acima.
            unsafe {
                (lib.XDestroyWindow)(display, red);
                (lib.XDestroyWindow)(display, blue);
                (lib.XSync)(display, x11_dl::xlib::False);
            }
        });
    }

    /// A área útil do X11 é uma só para todos os monitores: cada monitor fica com o pedaço dela.
    #[test]
    fn the_work_area_is_clipped_to_each_monitor() {
        // Dois monitores de 1920 × 1080 lado a lado; o painel de cima (32 px) e o da esquerda
        // (64 px, só no primeiro).
        let area = (64, 32, 3776, 1048);
        assert_eq!(super::clip((0, 0, 1920, 1080), area), Some((64, 32, 1856, 1048)));
        assert_eq!(super::clip((1920, 0, 1920, 1080), area), Some((1920, 32, 1920, 1048)));
        assert_eq!(super::clip((0, 2000, 100, 100), area), None);
    }

    /// Pedido de um app com sobreposições no X11: fora da barra de tarefas, utilitária e sem
    /// tomar o foco, numa janela ainda escondida (a propriedade direta) e depois de volta.
    #[test]
    #[ignore = "precisa de um servidor X (a VM Mint)"]
    fn the_overlay_hints_reach_the_window_manager() {
        let window = super::x11::with(|lib, display| {
            // SAFETY: a conexão aberta; a janela é criada e destruída aqui.
            unsafe {
                let w = (lib.XCreateSimpleWindow)(display, (lib.XDefaultRootWindow)(display), 0, 0, 100, 100, 0, 0, 0);
                (lib.XSync)(display, x11_dl::xlib::False);
                w
            }
        })
        .expect("o servidor X");
        let input = || {
            super::x11::with(|lib, display| {
                // SAFETY: a conexão aberta e a janela criada acima; as dicas são liberadas aqui.
                unsafe {
                    let h = (lib.XGetWMHints)(display, window);
                    let input = !h.is_null() && (*h).input != 0;
                    if !h.is_null() {
                        (lib.XFree)(h.cast());
                    }
                    input
                }
            })
            .unwrap_or(true)
        };
        super::x11::set_hints(window as u64, true, true, true);
        let states = super::x11::states(window as u64);
        assert!(states.iter().any(|s| s == "_NET_WM_STATE_SKIP_TASKBAR") && states.iter().any(|s| s == "_NET_WM_STATE_SKIP_PAGER"), "{states:?}");
        assert!(!input(), "sem tomar o foco");
        super::x11::set_hints(window as u64, false, false, false);
        assert!(super::x11::states(window as u64).is_empty(), "de volta à barra");
        assert!(input(), "toma o foco de novo");
        super::x11::with(|lib, display| {
            // SAFETY: a janela criada acima.
            unsafe {
                (lib.XDestroyWindow)(display, window);
                (lib.XSync)(display, x11_dl::xlib::False);
            }
        });
    }

    #[test]
    fn the_theme_cursor_is_resized_and_unpremultiplied() {
        // 2 × 2 de branco com metade do alfa (pré-multiplicado: 0x80 em tudo), a ponta em (1, 1).
        let half = 0x8080_8080u32;
        let same = super::cursor_theme::resized(&[half; 4], 2, 2, 1, 1, 2);
        assert_eq!((same.width, same.height, same.hot_x, same.hot_y), (2, 2, 1, 1));
        assert_eq!(&same.rgba[..4], &[255, 255, 255, 128], "sem a pré-multiplicação");
        // Metade opaca e metade transparente, reduzida a 1 pixel: a média, e a ponta no pixel.
        let red = 0xFFFF_0000u32;
        let one = super::cursor_theme::resized(&[red, 0, red, 0], 2, 2, 1, 1, 1);
        assert_eq!((one.width, one.height, one.hot_x, one.hot_y), (1, 1, 0, 0));
        assert_eq!(one.rgba, vec![255, 0, 0, 128]);
    }

    #[test]
    #[ignore = "precisa de uma sessão X11 com outros programas abertos (a VM Mint)"]
    fn the_windows_and_the_cursor_of_the_session() {
        let desktop = super::Desktop;
        let windows = desktop.system_windows().expect("o X11 responde");
        for w in &windows {
            eprintln!("{} {:?} {} ({}) {}x{}+{}+{} min={}", w.id, w.title, w.process, w.process_id, w.width, w.height, w.x, w.y, w.minimized);
        }
        assert!(!windows.is_empty(), "abra outro programa na sessão");
        assert!(windows.iter().all(|w| w.process_id != std::process::id() && !w.title.is_empty()));
        let shown = windows.iter().find(|w| !w.minimized).expect("uma janela à vista");
        let image = super::x11::capture_window(shown.id, 320).expect("a captura");
        let aylis_core::ImageSource::Rgba { width: w, height: h, .. } = image.source() else { panic!("a captura sai em RGBA") };
        let (w, h) = (*w, *h);
        eprintln!("captura de {:?}: {w}x{h}", shown.title);
        assert!(w > 0 && w <= 320 && h > 0);
        assert!(super::x11::capture_window(1, 320).is_err(), "janela que não existe: erro, sem derrubar o processo");
        for shape in [CursorShape::Default, CursorShape::Pointer, CursorShape::Text, CursorShape::Wait, CursorShape::ResizeNwSe, CursorShape::Grab] {
            let cursor = desktop.system_cursor_image(shape, 32).unwrap_or_else(|| panic!("{shape:?} no tema"));
            eprintln!("{shape:?}: {}x{} ponta ({}, {})", cursor.width, cursor.height, cursor.hot_x, cursor.hot_y);
            assert_eq!(cursor.width, 32);
            assert!(cursor.hot_x < 32 && cursor.hot_y < cursor.height);
            assert!(cursor.rgba.chunks_exact(4).any(|p| p[3] == 255), "{shape:?} tem pixel opaco");
        }
        assert!(desktop.system_cursor_image(CursorShape::None, 32).is_none());
    }
}
