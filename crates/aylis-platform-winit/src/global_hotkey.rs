//! Os atalhos globais (o `GlobalHotkey`): valem com o app fora de foco.
//!
//! - **Windows:** uma thread de mensagens do Aylis, criada no primeiro registro. O
//!   `RegisterHotKey` vai para a fila dela (sem janela) e o `WM_HOTKEY` chama o aviso, que
//!   volta à tela pelo `Poster`. Com `swallow`, no lugar do `RegisterHotKey`, o gancho
//!   `WH_KEYBOARD_LL` (instalado só enquanto houver um atalho assim) engole só aquela
//!   combinação, a descida e a subida da tecla: ela não chega a nenhum outro programa. Com Alt ou
//!   Win na combinação, uma tecla neutra (a `0xE8`, sem uso) vai junto, para o soltar do Alt não
//!   abrir o menu da janela em foco nem o do Win abrir o Iniciar.
//! - **Linux (X11):** o `XGrabKey` na janela raiz, numa conexão própria (com as variações do Caps
//!   Lock e do Num Lock); uma thread lê os `KeyPress`. O atalho que outro programa já prendeu dá
//!   erro (o `BadAccess`, anotado pelo tratador de erros do Aylis, o `x_errors`).
//! - **Linux (Wayland):** o portal `org.freedesktop.portal.GlobalShortcuts` (D-Bus), numa
//!   thread por atalho: o sistema pergunta ao usuário e a tecla é a que ele confirmar (o atalho do
//!   app vira só a sugestão). A resposta de cada pedido é assinada antes de pedir (o portal pode
//!   responder antes de a chamada voltar), e o que falhar depois do pedido vai ao `on_error`. A
//!   conferir numa máquina com Wayland (o GNOME 48 e o KDE 6 têm o portal).
//! - **macOS:** o `RegisterEventHotKey` do Carbon (o mesmo dos apps de atalho do Mac, sem pedir a
//!   permissão de acessibilidade), com um tratador do `kEventHotKeyPressed` na fila do app. O
//!   Ctrl é o Control e o Win é o Command. O atalho que outro programa já registrou dá erro.
//! - **Celular e navegador:** sem suporte (erro).

use aylis_core::keys::{GlobalHotkeyService, NoGlobalHotkeys};
use aylis_core::{Modifiers, Ui};

/// Põe o serviço da plataforma (e registra os atalhos dos forms carregados antes).
pub(crate) fn install(ui: &mut Ui) {
    if ui.services().global_hotkeys.is_some() {
        return;
    }
    ui.install_global_hotkeys(service());
}

#[allow(unreachable_code)]
fn service() -> Box<dyn GlobalHotkeyService> {
    #[cfg(windows)]
    return Box::new(win::WinHotkeys);
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    return Box::new(linux::LinuxHotkeys);
    #[cfg(target_os = "macos")]
    return Box::new(mac::MacHotkeys);
    Box::new(NoGlobalHotkeys("atalho global sem suporte nesta plataforma"))
}

/// O texto do erro de "já usado".
#[cfg_attr(not(any(windows, target_os = "macos", all(target_os = "linux", not(target_os = "android")))), allow(dead_code))]
fn already_used() -> String {
    aylis_core::messages::t("o atalho já é usado por outro programa")
}

#[cfg_attr(not(any(windows, target_os = "macos", all(target_os = "linux", not(target_os = "android")))), allow(dead_code))]
fn unsupported_key() -> String {
    aylis_core::messages::t("tecla sem suporte em atalho global")
}

#[cfg_attr(not(windows), allow(dead_code))]
fn same_modifiers(a: Modifiers, b: Modifiers) -> bool {
    a.ctrl == b.ctrl && a.alt == b.alt && a.shift == b.shift && a.meta == b.meta
}

#[cfg(windows)]
mod win {
    use std::any::Any;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::sync::mpsc::{Sender, channel};
    use std::sync::{Arc, Mutex, OnceLock};

    use aylis_core::keys::GlobalHotkeyService;
    use aylis_core::{Key, Modifiers};
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetMessageW, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_INJECTED, LLKHF_UP, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW,
        SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_APP, WM_HOTKEY,
    };

    /// O aviso de que há pedidos na fila da thread.
    const WM_WAKE: u32 = WM_APP + 0x4A;
    /// A tecla neutra que vai junto quando o Alt ou o Win está na combinação engolida.
    const MASK_KEY: u16 = 0xE8;

    type Pressed = Arc<dyn Fn() + Send + Sync>;

    enum Command {
        Register { id: i32, modifiers: Modifiers, vk: u16, swallow: bool, pressed: Pressed, answer: Sender<Result<(), String>> },
        Unregister(i32),
    }

    /// A thread dos atalhos: o id dela (para o `PostThreadMessageW`) e a fila de pedidos.
    struct Worker {
        thread: u32,
        commands: Arc<Mutex<Vec<Command>>>,
    }

    static WORKER: OnceLock<Option<Worker>> = OnceLock::new();
    static NEXT_ID: AtomicI32 = AtomicI32::new(1);

    struct Entry {
        modifiers: Modifiers,
        vk: u16,
        swallow: bool,
        pressed: Pressed,
        /// A tecla engolida está descida (a repetição não avisa de novo; a subida é engolida).
        down: bool,
    }

    thread_local! {
        /// Os atalhos (só a thread dos atalhos mexe; o gancho roda nela).
        static ENTRIES: RefCell<HashMap<i32, Entry>> = RefCell::new(HashMap::new());
        static HOOK: RefCell<Option<HHOOK>> = const { RefCell::new(None) };
    }

    fn worker() -> Option<&'static Worker> {
        WORKER
            .get_or_init(|| {
                let commands: Arc<Mutex<Vec<Command>>> = Arc::default();
                let queue = commands.clone();
                let (ready, thread) = channel();
                std::thread::Builder::new()
                    .name("aylis-hotkeys".into())
                    .spawn(move || {
                        let mut msg = MSG::default();
                        // SAFETY: cria a fila de mensagens desta thread antes de avisar o id dela.
                        unsafe {
                            let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                            let _ = ready.send(GetCurrentThreadId());
                        }
                        // SAFETY: o laço de mensagens desta thread (o `WM_HOTKEY` e o gancho chegam aqui).
                        while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
                            match msg.message {
                                WM_HOTKEY => {
                                    let pressed = ENTRIES.with(|e| e.borrow().get(&(msg.wParam.0 as i32)).map(|e| e.pressed.clone()));
                                    if let Some(pressed) = pressed {
                                        pressed();
                                    }
                                }
                                WM_WAKE => {
                                    let commands = std::mem::take(&mut *queue.lock().unwrap_or_else(|e| e.into_inner()));
                                    commands.into_iter().for_each(run);
                                }
                                _ => {}
                            }
                        }
                    })
                    .ok()?;
                let thread = thread.recv().ok()?;
                Some(Worker { thread, commands })
            })
            .as_ref()
    }

    fn send(command: Command) -> bool {
        let Some(w) = worker() else { return false };
        w.commands.lock().unwrap_or_else(|e| e.into_inner()).push(command);
        // SAFETY: só põe um aviso na fila da thread dos atalhos.
        unsafe { PostThreadMessageW(w.thread, WM_WAKE, WPARAM(0), LPARAM(0)) }.is_ok()
    }

    /// Roda um pedido na thread dos atalhos.
    fn run(command: Command) {
        match command {
            Command::Register { id, modifiers, vk, swallow, pressed, answer } => {
                let result = if swallow {
                    let taken = ENTRIES.with(|e| e.borrow().values().any(|x| x.swallow && x.vk == vk && super::same_modifiers(x.modifiers, modifiers)));
                    if taken {
                        Err(super::already_used())
                    } else {
                        set_hook(true);
                        Ok(())
                    }
                } else {
                    let mut flags = MOD_NOREPEAT;
                    if modifiers.ctrl {
                        flags |= MOD_CONTROL;
                    }
                    if modifiers.alt {
                        flags |= MOD_ALT;
                    }
                    if modifiers.shift {
                        flags |= MOD_SHIFT;
                    }
                    if modifiers.meta {
                        flags |= MOD_WIN;
                    }
                    // SAFETY: registra na fila desta thread (sem janela); o id é só nosso.
                    unsafe { RegisterHotKey(None, id, flags, vk as u32) }.map_err(|e| {
                        // ERROR_HOTKEY_ALREADY_REGISTERED (1409).
                        if e.code().0 as u32 & 0xFFFF == 1409 { super::already_used() } else { e.message() }
                    })
                };
                if result.is_ok() {
                    ENTRIES.with(|e| e.borrow_mut().insert(id, Entry { modifiers, vk, swallow, pressed, down: false }));
                }
                let _ = answer.send(result);
            }
            Command::Unregister(id) => {
                let entry = ENTRIES.with(|e| e.borrow_mut().remove(&id));
                if let Some(entry) = entry {
                    if !entry.swallow {
                        // SAFETY: o atalho que esta thread registrou.
                        let _ = unsafe { UnregisterHotKey(None, id) };
                    }
                }
                let any_swallow = ENTRIES.with(|e| e.borrow().values().any(|x| x.swallow));
                set_hook(any_swallow);
            }
        }
    }

    /// Instala ou tira o gancho de teclado (só enquanto houver atalho com `swallow`).
    fn set_hook(on: bool) {
        HOOK.with(|h| {
            let mut h = h.borrow_mut();
            match (on, *h) {
                (true, None) => {
                    // SAFETY: o gancho de baixo nível é global (thread 0) e roda nesta thread, que
                    // tem o laço de mensagens; o módulo é o do executável.
                    *h = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), GetModuleHandleW(None).ok().map(Into::into), 0) }.ok();
                }
                (false, Some(hook)) => {
                    // SAFETY: o gancho que esta thread instalou.
                    let _ = unsafe { UnhookWindowsHookEx(hook) };
                    *h = None;
                }
                _ => {}
            }
        });
    }

    /// Os modificadores apertados agora.
    fn modifiers_now() -> Modifiers {
        // SAFETY: só lê o estado das teclas.
        let down = |vk: VIRTUAL_KEY| unsafe { GetAsyncKeyState(vk.0 as i32) } < 0;
        Modifiers { ctrl: down(VK_CONTROL), alt: down(VK_MENU), shift: down(VK_SHIFT), meta: down(VK_LWIN) || down(VK_RWIN), ..Default::default() }
    }

    /// A tecla neutra (descida e subida), para o Alt e o Win soltos depois não abrirem menus.
    fn send_mask_key() {
        let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(MASK_KEY), wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
        };
        let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
        // SAFETY: entradas de teclado montadas aqui, com o tamanho certo.
        unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    }

    unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 {
            // SAFETY: no `HC_ACTION` o `lParam` do gancho de baixo nível é um `KBDLLHOOKSTRUCT`.
            let k = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
            let injected = k.flags.0 & LLKHF_INJECTED.0 != 0;
            let up = k.flags.0 & LLKHF_UP.0 != 0;
            if !injected {
                let vk = k.vkCode as u16;
                // O aviso sai fora do empréstimo da tabela (ele só põe na fila da tela).
                let mut fire: Option<(Pressed, bool)> = None;
                let swallowed = ENTRIES.with(|e| {
                    let mut e = e.borrow_mut();
                    let mods = if up { Modifiers::default() } else { modifiers_now() };
                    for entry in e.values_mut().filter(|x| x.swallow && x.vk == vk) {
                        if up {
                            if entry.down {
                                entry.down = false;
                                return true;
                            }
                        } else if super::same_modifiers(entry.modifiers, mods) {
                            if !entry.down {
                                entry.down = true;
                                fire = Some((entry.pressed.clone(), entry.modifiers.alt || entry.modifiers.meta));
                            }
                            return true;
                        }
                    }
                    false
                });
                if let Some((pressed, mask)) = fire {
                    if mask {
                        send_mask_key();
                    }
                    pressed();
                }
                if swallowed {
                    return LRESULT(1);
                }
            }
        }
        // SAFETY: repassa ao próximo gancho com os mesmos argumentos.
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }

    /// O código virtual da tecla (`None`: sem equivalente).
    pub(super) fn virtual_key(key: Key) -> Option<u16> {
        Some(match key {
            Key::F(n @ 1..=24) => VK_F1.0 + n as u16 - 1,
            Key::Char(c) if c.is_ascii_alphanumeric() => c.to_ascii_uppercase() as u16,
            Key::Char(c) => {
                let mut buf = [0u16; 2];
                let units = c.encode_utf16(&mut buf);
                if units.len() != 1 {
                    return None;
                }
                // SAFETY: só consulta o layout do teclado de agora.
                let scan = unsafe { VkKeyScanW(units[0]) };
                if scan == -1 {
                    return None;
                }
                (scan as u16) & 0xFF
            }
            Key::Enter => VK_RETURN.0,
            Key::Tab => VK_TAB.0,
            Key::Escape => VK_ESCAPE.0,
            Key::Backspace => VK_BACK.0,
            Key::Delete => VK_DELETE.0,
            Key::Insert => VK_INSERT.0,
            Key::Home => VK_HOME.0,
            Key::End => VK_END.0,
            Key::PageUp => VK_PRIOR.0,
            Key::PageDown => VK_NEXT.0,
            Key::Left => VK_LEFT.0,
            Key::Right => VK_RIGHT.0,
            Key::Up => VK_UP.0,
            Key::Down => VK_DOWN.0,
            Key::Space => VK_SPACE.0,
            Key::ContextMenu => VK_APPS.0,
            Key::PrintScreen => VK_SNAPSHOT.0,
            Key::Pause => VK_PAUSE.0,
            Key::ScrollLock => VK_SCROLL.0,
            Key::NumLock => VK_NUMLOCK.0,
            // Com o NumLock desligado, os algarismos do teclado numérico são as setas e o Home:
            // o atalho só vale com ele ligado (como no Windows).
            Key::Numpad(n @ 0..=9) => VK_NUMPAD0.0 + n as u16,
            Key::NumpadAdd => VK_ADD.0,
            Key::NumpadSubtract => VK_SUBTRACT.0,
            Key::NumpadMultiply => VK_MULTIPLY.0,
            Key::NumpadDivide => VK_DIVIDE.0,
            Key::NumpadDecimal => VK_DECIMAL.0,
            // O `RegisterHotKey` não separa os dois Enter.
            Key::NumpadEnter => VK_RETURN.0,
            Key::MediaPlayPause => VK_MEDIA_PLAY_PAUSE.0,
            Key::MediaStop => VK_MEDIA_STOP.0,
            Key::MediaNext => VK_MEDIA_NEXT_TRACK.0,
            Key::MediaPrevious => VK_MEDIA_PREV_TRACK.0,
            Key::VolumeUp => VK_VOLUME_UP.0,
            Key::VolumeDown => VK_VOLUME_DOWN.0,
            Key::VolumeMute => VK_VOLUME_MUTE.0,
            _ => return None,
        })
    }

    /// O código virtual com os modificadores: o Ctrl+Pause chega como `VK_CANCEL` (o Break),
    /// e não como `VK_PAUSE`, então o atalho com Ctrl e Pause registra o `VK_CANCEL`.
    pub(super) fn virtual_key_with(modifiers: Modifiers, key: Key) -> Option<u16> {
        match key {
            Key::Pause if modifiers.ctrl => Some(VK_CANCEL.0),
            _ => virtual_key(key),
        }
    }

    /// O registro: soltá-lo desregistra (na thread dos atalhos).
    struct Registration(i32);

    impl Drop for Registration {
        fn drop(&mut self) {
            send(Command::Unregister(self.0));
        }
    }

    pub(super) struct WinHotkeys;

    impl GlobalHotkeyService for WinHotkeys {
        fn register(&mut self, modifiers: Modifiers, key: Key, swallow: bool, pressed: Box<dyn Fn() + Send + Sync>, _failed: Box<dyn Fn(String) + Send + Sync>) -> Result<Box<dyn Any>, String> {
            // O Windows responde na hora: nada recusa depois.
            let vk = virtual_key_with(modifiers, key).ok_or_else(super::unsupported_key)?;
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed) & 0xBFFF;
            let (answer, result) = channel();
            if !send(Command::Register { id, modifiers, vk, swallow, pressed: Arc::from(pressed), answer }) {
                return Err(aylis_core::messages::t("atalho global sem suporte nesta plataforma"));
            }
            result.recv().map_err(|e| e.to_string())??;
            Ok(Box::new(Registration(id)))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// O Windows registra o atalho improvável e recusa o mesmo uma segunda vez (o próprio
        /// processo já tem); soltar o primeiro libera.
        #[test]
        fn the_same_hotkey_twice_is_refused_by_windows() {
            let mods = Modifiers { ctrl: true, alt: true, shift: true, ..Default::default() };
            let first = WinHotkeys.register(mods, Key::F(24), false, Box::new(|| {}), Box::new(|_| {})).expect("o primeiro registro");
            let second = WinHotkeys.register(mods, Key::F(24), false, Box::new(|| {}), Box::new(|_| {}));
            assert_eq!(second.err(), Some(super::super::already_used()));
            drop(first);
            // O desregistro vai pela fila da thread: o próximo registro vem depois dele.
            let third = WinHotkeys.register(mods, Key::F(24), false, Box::new(|| {}), Box::new(|_| {}));
            assert!(third.is_ok(), "{:?}", third.err());
        }

        /// Com `swallow`, o gancho guarda a combinação; a mesma duas vezes é recusada pelo Aylis.
        #[test]
        fn the_same_swallowed_hotkey_twice_is_refused() {
            let mods = Modifiers { ctrl: true, alt: true, shift: true, ..Default::default() };
            let first = WinHotkeys.register(mods, Key::F(23), true, Box::new(|| {}), Box::new(|_| {})).expect("o primeiro registro");
            assert!(WinHotkeys.register(mods, Key::F(23), true, Box::new(|| {}), Box::new(|_| {})).is_err());
            drop(first);
        }

        #[test]
        fn keys_map_to_virtual_keys() {
            assert_eq!(virtual_key(Key::F(9)), Some(VK_F9.0));
            assert_eq!(virtual_key(Key::Char('k')), Some(b'K' as u16));
            assert_eq!(virtual_key(Key::Char('5')), Some(b'5' as u16));
            assert_eq!(virtual_key(Key::Space), Some(VK_SPACE.0));
            assert_eq!(virtual_key(Key::PrintScreen), Some(VK_SNAPSHOT.0));
            assert_eq!(virtual_key(Key::F(25)), None);
            // As de um gravador de tela (relatado por um app: Pause/Break e Ctrl+Shift+Pause).
            assert_eq!(virtual_key(Key::Pause), Some(VK_PAUSE.0));
            let ctrl_shift = Modifiers { ctrl: true, shift: true, ..Default::default() };
            assert_eq!(virtual_key_with(ctrl_shift, Key::Pause), Some(VK_CANCEL.0));
            assert_eq!(virtual_key_with(Modifiers { shift: true, ..Default::default() }, Key::Pause), Some(VK_PAUSE.0));
            assert_eq!(virtual_key(Key::ScrollLock), Some(VK_SCROLL.0));
            assert_eq!(virtual_key(Key::Numpad(7)), Some(VK_NUMPAD7.0));
            assert_eq!(virtual_key(Key::Numpad(10)), None);
            assert_eq!(virtual_key(Key::NumpadAdd), Some(VK_ADD.0));
            assert_eq!(virtual_key(Key::MediaPlayPause), Some(VK_MEDIA_PLAY_PAUSE.0));
            assert_eq!(virtual_key(Key::VolumeMute), Some(VK_VOLUME_MUTE.0));
        }
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::any::Any;
    use std::ffi::c_void;
    use std::sync::{Arc, Mutex, Once};
    use std::sync::atomic::{AtomicU32, Ordering};

    use aylis_core::keys::GlobalHotkeyService;
    use aylis_core::{Key, Modifiers};

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct EventHotKeyId {
        signature: u32,
        id: u32,
    }

    #[repr(C)]
    struct EventTypeSpec {
        class: u32,
        kind: u32,
    }

    type Handler = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn GetApplicationEventTarget() -> *mut c_void;
        fn InstallEventHandler(target: *mut c_void, handler: Handler, count: u32, types: *const EventTypeSpec, data: *mut c_void, out: *mut *mut c_void) -> i32;
        fn RegisterEventHotKey(code: u32, modifiers: u32, id: EventHotKeyId, target: *mut c_void, options: u32, out: *mut *mut c_void) -> i32;
        fn UnregisterEventHotKey(hotkey: *mut c_void) -> i32;
        fn GetEventParameter(event: *mut c_void, name: u32, kind: u32, actual_kind: *mut u32, size: usize, actual_size: *mut usize, data: *mut c_void) -> i32;
    }

    /// A assinatura dos atalhos do Aylis ('AYLS').
    const SIGNATURE: u32 = u32::from_be_bytes(*b"AYLS");
    const CLASS_KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
    const HOTKEY_PRESSED: u32 = 5;
    const PARAM_DIRECT: u32 = u32::from_be_bytes(*b"----");
    const TYPE_HOTKEY_ID: u32 = u32::from_be_bytes(*b"hkid");
    /// `eventHotKeyExistsErr`: outro programa (ou este) já registrou.
    const HOTKEY_EXISTS: i32 = -9878;
    /// `eventNotHandledErr`: o evento segue para o próximo tratador.
    const NOT_HANDLED: i32 = -9874;

    type Pressed = Arc<dyn Fn() + Send + Sync>;

    /// Os atalhos registrados: o número e o aviso.
    static REGISTERED: Mutex<Vec<(u32, Pressed)>> = Mutex::new(Vec::new());
    static NEXT: AtomicU32 = AtomicU32::new(1);

    /// O código de tecla do Mac (os `kVK_*` do teclado ANSI; a posição, não a letra).
    fn key_code(key: Key) -> Option<u32> {
        Some(match key {
            Key::Char(c) => match c.to_ascii_lowercase() {
                'a' => 0x00, 's' => 0x01, 'd' => 0x02, 'f' => 0x03, 'h' => 0x04, 'g' => 0x05, 'z' => 0x06, 'x' => 0x07,
                'c' => 0x08, 'v' => 0x09, 'b' => 0x0B, 'q' => 0x0C, 'w' => 0x0D, 'e' => 0x0E, 'r' => 0x0F, 'y' => 0x10,
                't' => 0x11, '1' => 0x12, '2' => 0x13, '3' => 0x14, '4' => 0x15, '6' => 0x16, '5' => 0x17, '9' => 0x19,
                '7' => 0x1A, '8' => 0x1C, '0' => 0x1D, 'o' => 0x1F, 'u' => 0x20, 'i' => 0x22, 'p' => 0x23, 'l' => 0x25,
                'j' => 0x26, 'k' => 0x28, 'n' => 0x2D, 'm' => 0x2E,
                _ => return None,
            },
            Key::F(n) => match n {
                1 => 0x7A, 2 => 0x78, 3 => 0x63, 4 => 0x76, 5 => 0x60, 6 => 0x61, 7 => 0x62, 8 => 0x64, 9 => 0x65, 10 => 0x6D,
                11 => 0x67, 12 => 0x6F, 13 => 0x69, 14 => 0x6B, 15 => 0x71, 16 => 0x6A, 17 => 0x40, 18 => 0x4F, 19 => 0x50, 20 => 0x5A,
                _ => return None,
            },
            Key::Enter => 0x24,
            Key::Tab => 0x30,
            Key::Space => 0x31,
            Key::Backspace => 0x33,
            Key::Escape => 0x35,
            Key::Delete => 0x75,
            Key::Insert => 0x72,
            Key::Home => 0x73,
            Key::End => 0x77,
            Key::PageUp => 0x74,
            Key::PageDown => 0x79,
            Key::Left => 0x7B,
            Key::Right => 0x7C,
            Key::Down => 0x7D,
            Key::Up => 0x7E,
            // O teclado numérico (`kVK_ANSI_Keypad*`); o Mac não tem Pause, ScrollLock nem
            // NumLock, e as de mídia não passam pelo `RegisterEventHotKey`.
            Key::Numpad(n) => match n {
                0 => 0x52, 1 => 0x53, 2 => 0x54, 3 => 0x55, 4 => 0x56, 5 => 0x57, 6 => 0x58, 7 => 0x59, 8 => 0x5B, 9 => 0x5C,
                _ => return None,
            },
            Key::NumpadDecimal => 0x41,
            Key::NumpadMultiply => 0x43,
            Key::NumpadAdd => 0x45,
            Key::NumpadDivide => 0x4B,
            Key::NumpadEnter => 0x4C,
            Key::NumpadSubtract => 0x4E,
            _ => return None,
        })
    }

    /// Os modificadores do Carbon (`cmdKey`, `shiftKey`, `optionKey`, `controlKey`).
    fn carbon_modifiers(m: Modifiers) -> u32 {
        let mut out = 0;
        if m.meta {
            out |= 0x0100;
        }
        if m.shift {
            out |= 0x0200;
        }
        if m.alt {
            out |= 0x0800;
        }
        if m.ctrl {
            out |= 0x1000;
        }
        out
    }

    unsafe extern "C" fn pressed(_next: *mut c_void, event: *mut c_void, _data: *mut c_void) -> i32 {
        let mut id = EventHotKeyId { signature: 0, id: 0 };
        // SAFETY: o evento é o do Carbon, e o parâmetro é um `EventHotKeyID` do tamanho dado.
        let status = unsafe {
            GetEventParameter(event, PARAM_DIRECT, TYPE_HOTKEY_ID, std::ptr::null_mut(), std::mem::size_of::<EventHotKeyId>(), std::ptr::null_mut(), (&mut id as *mut EventHotKeyId).cast())
        };
        if status != 0 || id.signature != SIGNATURE {
            return NOT_HANDLED;
        }
        let found: Option<Pressed> = REGISTERED.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|r| r.0 == id.id).map(|r| r.1.clone());
        match found {
            Some(pressed) => {
                pressed();
                0
            }
            None => NOT_HANDLED,
        }
    }

    /// Põe o tratador dos atalhos na fila do app (uma vez).
    fn install() -> bool {
        static INSTALLED: Once = Once::new();
        static OK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        INSTALLED.call_once(|| {
            let spec = EventTypeSpec { class: CLASS_KEYBOARD, kind: HOTKEY_PRESSED };
            // SAFETY: o alvo do app, um tipo de evento e o tratador que vive o processo inteiro.
            let status = unsafe { InstallEventHandler(GetApplicationEventTarget(), pressed, 1, &spec, std::ptr::null_mut(), std::ptr::null_mut()) };
            OK.store(status == 0, Ordering::SeqCst);
        });
        OK.load(Ordering::SeqCst)
    }

    /// O registro: soltá-lo desregistra.
    struct Registration {
        hotkey: *mut c_void,
        id: u32,
    }

    impl Drop for Registration {
        fn drop(&mut self) {
            REGISTERED.lock().unwrap_or_else(|e| e.into_inner()).retain(|r| r.0 != self.id);
            // SAFETY: o atalho que este registro pôs (na thread da interface, como o registro).
            unsafe { UnregisterEventHotKey(self.hotkey) };
        }
    }

    pub(super) struct MacHotkeys;

    impl GlobalHotkeyService for MacHotkeys {
        fn register(&mut self, modifiers: Modifiers, key: Key, _swallow: bool, pressed: Box<dyn Fn() + Send + Sync>, _failed: Box<dyn Fn(String) + Send + Sync>) -> Result<Box<dyn Any>, String> {
            // O Carbon responde na hora: nada recusa depois.
            let code = key_code(key).ok_or_else(super::unsupported_key)?;
            if !install() {
                return Err(aylis_core::messages::t("atalho global sem suporte nesta plataforma"));
            }
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let mut hotkey = std::ptr::null_mut();
            // SAFETY: o alvo do app (na thread da interface, a principal) e a variável de saída.
            let status = unsafe { RegisterEventHotKey(code, carbon_modifiers(modifiers), EventHotKeyId { signature: SIGNATURE, id }, GetApplicationEventTarget(), 0, &mut hotkey) };
            match status {
                0 => {
                    REGISTERED.lock().unwrap_or_else(|e| e.into_inner()).push((id, Arc::from(pressed)));
                    Ok(Box::new(Registration { hotkey, id }))
                }
                HOTKEY_EXISTS => Err(super::already_used()),
                other => Err(aylis_core::messages::tf("o macOS recusou o atalho global ({0})", &[&other.to_string()])),
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn keys_map_to_mac_key_codes_and_modifiers() {
            assert_eq!(key_code(Key::Char('K')), Some(0x28));
            assert_eq!(key_code(Key::F(9)), Some(0x65));
            assert_eq!(key_code(Key::F(24)), None);
            assert_eq!(key_code(Key::Numpad(8)), Some(0x5B));
            assert_eq!(key_code(Key::NumpadEnter), Some(0x4C));
            assert_eq!(key_code(Key::Pause), None);
            let m = Modifiers { ctrl: true, meta: true, ..Default::default() };
            assert_eq!(carbon_modifiers(m), 0x1100);
        }
    }
}

#[cfg(all(target_os = "linux", not(target_os = "android")))]
mod linux {
    use std::any::Any;

    use aylis_core::keys::GlobalHotkeyService;
    use aylis_core::{Key, Modifiers};

    pub(super) struct LinuxHotkeys;

    impl GlobalHotkeyService for LinuxHotkeys {
        fn register(&mut self, modifiers: Modifiers, key: Key, swallow: bool, pressed: Box<dyn Fn() + Send + Sync>, failed: Box<dyn Fn(String) + Send + Sync>) -> Result<Box<dyn Any>, String> {
            let request = aylis_core::keys::HotkeyRequest {
                modifiers,
                key,
                swallow,
                description: super::portal::trigger(modifiers, key),
                id: super::portal::trigger(modifiers, key),
                pressed: Box::new(move |_| pressed()),
                failed,
                assigned: Box::new(|_| {}),
            };
            self.register_request(request)
        }

        fn register_request(&mut self, request: aylis_core::keys::HotkeyRequest) -> Result<Box<dyn Any>, String> {
            // A sessão Wayland: o XGrabKey no XWayland só valeria com uma janela X em foco.
            if crate::wayland_session() {
                return super::portal::register(request);
            }
            // O X11 responde na hora (o `XSync`): nada recusa depois, e a tecla é a pedida.
            let aylis_core::keys::HotkeyRequest { modifiers, key, pressed, assigned, .. } = request;
            let registration = super::x11::register(modifiers, key, Box::new(move || pressed(Default::default())))?;
            assigned(super::portal::trigger(modifiers, key));
            Ok(registration)
        }
    }
}

#[cfg(all(target_os = "linux", not(target_os = "android")))]
mod x11 {
    use std::any::Any;
    use std::sync::{Arc, Mutex, OnceLock};

    use aylis_core::{Key, Modifiers};
    use x11_dl::xlib::{self, Display, Xlib};

    /// Os modificadores que não contam (Caps Lock, Num Lock): o grab vai com cada combinação.
    const IGNORED: [u32; 4] = [0, xlib::LockMask, xlib::Mod2Mask, xlib::LockMask | xlib::Mod2Mask];

    type Pressed = Arc<dyn Fn() + Send + Sync>;

    struct Conn {
        lib: Xlib,
        display: *mut Display,
        root: xlib::Window,
        /// (keycode, máscara, aviso, número do registro).
        grabs: Arc<Mutex<Vec<(u32, u32, Pressed, u64)>>>,
        next: std::sync::atomic::AtomicU64,
    }

    // SAFETY: a conexão é aberta depois do `XInitThreads` (o Xlib trava por dentro), e só é usada
    // pelo pedido (na tela) e pela thread que lê os eventos.
    unsafe impl Send for Conn {}
    // SAFETY: idem.
    unsafe impl Sync for Conn {}

    static CONN: OnceLock<Option<Conn>> = OnceLock::new();

    fn conn() -> Option<&'static Conn> {
        let conn = CONN.get_or_init(|| {
            let lib = Xlib::open().ok()?;
            // SAFETY: as chamadas do Xlib com a biblioteca carregada; a conexão é nossa.
            let (display, root) = unsafe {
                (lib.XInitThreads)();
                let display = (lib.XOpenDisplay)(std::ptr::null());
                if display.is_null() {
                    return None;
                }
                // Os erros desta conexão (o `BadAccess` da tecla já presa) ficam anotados.
                crate::x_errors::own(&lib, display);
                (display, (lib.XDefaultRootWindow)(display))
            };
            let grabs: Arc<Mutex<Vec<(u32, u32, Pressed, u64)>>> = Arc::default();
            let conn = Conn { lib, display, root, grabs, next: Default::default() };
            Some(conn)
        });
        let conn = conn.as_ref()?;
        start_reader(conn);
        Some(conn)
    }

    /// A thread que lê os `KeyPress` da conexão (uma só).
    fn start_reader(c: &'static Conn) {
        static STARTED: std::sync::Once = std::sync::Once::new();
        STARTED.call_once(|| {
            let _ = std::thread::Builder::new().name("aylis-hotkeys".into()).spawn(move || loop {
                // SAFETY: o evento é lido pela conexão nossa (o Xlib trava por dentro).
                let event = unsafe {
                    let mut event: xlib::XEvent = std::mem::zeroed();
                    (c.lib.XNextEvent)(c.display, &mut event);
                    event
                };
                if event.get_type() != xlib::KeyPress {
                    continue;
                }
                let key = xlib::XKeyEvent::from(event);
                let state = key.state & !(xlib::LockMask | xlib::Mod2Mask);
                let pressed: Vec<Pressed> =
                    c.grabs.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|g| g.0 == key.keycode && g.1 == state).map(|g| g.2.clone()).collect();
                pressed.iter().for_each(|p| p());
            });
        });
    }

    pub(super) fn keysym(key: Key) -> Option<u64> {
        Some(match key {
            Key::F(n @ 1..=24) => 0xFFBE + n as u64 - 1,
            Key::Char(c) if (c as u32) < 0x100 && !c.is_control() => c as u64,
            Key::Enter => 0xFF0D,
            Key::Tab => 0xFF09,
            Key::Escape => 0xFF1B,
            Key::Backspace => 0xFF08,
            Key::Delete => 0xFFFF,
            Key::Insert => 0xFF63,
            Key::Home => 0xFF50,
            Key::End => 0xFF57,
            Key::PageUp => 0xFF55,
            Key::PageDown => 0xFF56,
            Key::Left => 0xFF51,
            Key::Up => 0xFF52,
            Key::Right => 0xFF53,
            Key::Down => 0xFF54,
            Key::Space => 0x20,
            Key::ContextMenu => 0xFF67,
            Key::PrintScreen => 0xFF61,
            Key::Pause => 0xFF13,
            Key::ScrollLock => 0xFF14,
            Key::NumLock => 0xFF7F,
            // `KP_0`..`KP_9` e os operadores: a tecla é a mesma com o NumLock ligado ou não (a
            // captura é pelo código da tecla, e o NumLock fica fora da conta).
            Key::Numpad(n @ 0..=9) => 0xFFB0 + n as u64,
            Key::NumpadAdd => 0xFFAB,
            Key::NumpadSubtract => 0xFFAD,
            Key::NumpadMultiply => 0xFFAA,
            Key::NumpadDivide => 0xFFAF,
            Key::NumpadDecimal => 0xFFAE,
            Key::NumpadEnter => 0xFF8D,
            // `XF86AudioPlay`, `Stop`, `Next`, `Prev`, `RaiseVolume`, `LowerVolume`, `Mute`.
            Key::MediaPlayPause => 0x1008FF14,
            Key::MediaStop => 0x1008FF15,
            Key::MediaNext => 0x1008FF17,
            Key::MediaPrevious => 0x1008FF16,
            Key::VolumeUp => 0x1008FF13,
            Key::VolumeDown => 0x1008FF11,
            Key::VolumeMute => 0x1008FF12,
            _ => return None,
        })
    }

    struct Registration(u64);

    impl Drop for Registration {
        fn drop(&mut self) {
            let Some(c) = conn() else { return };
            let mut grabs = c.grabs.lock().unwrap_or_else(|e| e.into_inner());
            let Some(i) = grabs.iter().position(|g| g.3 == self.0) else { return };
            let (code, mask, _, _) = grabs.remove(i);
            // Outro registro com a mesma tecla segura o grab.
            if grabs.iter().any(|g| g.0 == code && g.1 == mask) {
                return;
            }
            // SAFETY: solta o grab que este registro pôs, na nossa conexão.
            unsafe {
                for extra in IGNORED {
                    (c.lib.XUngrabKey)(c.display, code as i32, mask | extra, c.root);
                }
                (c.lib.XFlush)(c.display);
            }
        }
    }

    pub(super) fn register(modifiers: Modifiers, key: Key, pressed: Box<dyn Fn() + Send + Sync>) -> Result<Box<dyn Any>, String> {
        let c = conn().ok_or_else(|| aylis_core::messages::t("atalho global sem suporte nesta plataforma"))?;
        let sym = keysym(key).ok_or_else(super::unsupported_key)?;
        let mut mask = 0;
        if modifiers.shift {
            mask |= xlib::ShiftMask;
        }
        if modifiers.ctrl {
            mask |= xlib::ControlMask;
        }
        if modifiers.alt {
            mask |= xlib::Mod1Mask;
        }
        if modifiers.meta {
            mask |= xlib::Mod4Mask;
        }
        // SAFETY: as chamadas do Xlib na nossa conexão; os erros dela caem no tratador do Aylis
        // (`x_errors`), que os anota em vez de encerrar o processo.
        let code = unsafe {
            let code = (c.lib.XKeysymToKeycode)(c.display, sym) as u32;
            if code == 0 {
                return Err(super::unsupported_key());
            }
            // Um erro antigo da conexão não conta para este pedido.
            (c.lib.XSync)(c.display, xlib::False);
            let _ = crate::x_errors::take(c.display);
            for extra in IGNORED {
                (c.lib.XGrabKey)(c.display, code as i32, mask | extra, c.root, xlib::False, xlib::GrabModeAsync, xlib::GrabModeAsync);
            }
            (c.lib.XSync)(c.display, xlib::False);
            if crate::x_errors::take(c.display) == Some(xlib::BadAccess) {
                for extra in IGNORED {
                    (c.lib.XUngrabKey)(c.display, code as i32, mask | extra, c.root);
                }
                (c.lib.XFlush)(c.display);
                return Err(super::already_used());
            }
            code
        };
        let id = c.next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        c.grabs.lock().unwrap_or_else(|e| e.into_inner()).push((code, mask, Arc::from(pressed), id));
        Ok(Box::new(Registration(id)))
    }
}

#[cfg(all(target_os = "linux", not(target_os = "android")))]
pub(crate) mod portal {
    use std::any::Any;
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    use aylis_core::keys::{HotkeyPress, HotkeyRequest};
    use aylis_core::{Key, Modifiers};
    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

    const DESTINATION: &str = "org.freedesktop.portal.Desktop";
    const PATH: &str = "/org/freedesktop/portal/desktop";
    const INTERFACE: &str = "org.freedesktop.portal.GlobalShortcuts";

    /// O atalho no formato do portal (o `preferred_trigger`, como `CTRL+SHIFT+F9`).
    pub(super) fn trigger(modifiers: Modifiers, key: Key) -> String {
        let mut parts = Vec::new();
        if modifiers.ctrl {
            parts.push("CTRL".to_string());
        }
        if modifiers.alt {
            parts.push("ALT".to_string());
        }
        if modifiers.shift {
            parts.push("SHIFT".to_string());
        }
        if modifiers.meta {
            parts.push("LOGO".to_string());
        }
        parts.push(match key {
            Key::F(n) => format!("F{n}"),
            Key::Char(c) => c.to_ascii_lowercase().to_string(),
            Key::Space => "space".into(),
            Key::Enter => "Return".into(),
            Key::Escape => "Escape".into(),
            Key::Tab => "Tab".into(),
            Key::PrintScreen => "Print".into(),
            // Os nomes do XKB.
            Key::Pause => "Pause".into(),
            Key::ScrollLock => "Scroll_Lock".into(),
            Key::NumLock => "Num_Lock".into(),
            Key::Numpad(n) => format!("KP_{n}"),
            Key::NumpadAdd => "KP_Add".into(),
            Key::NumpadSubtract => "KP_Subtract".into(),
            Key::NumpadMultiply => "KP_Multiply".into(),
            Key::NumpadDivide => "KP_Divide".into(),
            Key::NumpadDecimal => "KP_Decimal".into(),
            Key::NumpadEnter => "KP_Enter".into(),
            Key::MediaPlayPause => "XF86AudioPlay".into(),
            Key::MediaStop => "XF86AudioStop".into(),
            Key::MediaNext => "XF86AudioNext".into(),
            Key::MediaPrevious => "XF86AudioPrev".into(),
            Key::VolumeUp => "XF86AudioRaiseVolume".into(),
            Key::VolumeDown => "XF86AudioLowerVolume".into(),
            Key::VolumeMute => "XF86AudioMute".into(),
            other => format!("{other:?}"),
        });
        parts.join("+")
    }

    /// O caminho que o portal dá ao pedido com o `handle_token` `token`:
    /// `/org/freedesktop/portal/desktop/request/<remetente>/<token>`, com o nome único da conexão
    /// sem o `:` e com `_` no lugar dos pontos (a regra da especificação do portal).
    pub(crate) fn request_path(sender: &str, token: &str) -> String {
        format!("{PATH}/request/{}/{token}", sender.trim_start_matches(':').replace('.', "_"))
    }

    /// Assina o `Response` do pedido que ainda vai ser feito com o `handle_token` `token`: o
    /// portal pode responder antes de a chamada voltar, e a resposta assinada depois se perdia
    /// (o atalho ficava sem sessão, sem aviso).
    pub(crate) fn subscribe(conn: &Connection, token: &str) -> Result<zbus::blocking::proxy::SignalIterator<'static>, String> {
        let sender = conn.unique_name().ok_or("a conexão do D-Bus sem nome")?.to_string();
        let proxy = Proxy::new(conn, DESTINATION, request_path(&sender, token), "org.freedesktop.portal.Request").map_err(|e| e.to_string())?;
        proxy.receive_signal("Response").map_err(|e| e.to_string())
    }

    /// Espera o `Response` assinado e devolve os resultados (código 0) ou o erro. O caminho que a
    /// chamada devolveu tem de ser o previsto (um portal antigo usa outro: ali a assinatura não
    /// serve, e a resposta é esperada no caminho devolvido).
    pub(crate) fn response(conn: &Connection, mut signals: zbus::blocking::proxy::SignalIterator<'static>, predicted: &str, request: &OwnedObjectPath) -> Result<HashMap<String, OwnedValue>, String> {
        if request.as_str() != predicted {
            let proxy = Proxy::new(conn, DESTINATION, request.as_str(), "org.freedesktop.portal.Request").map_err(|e| e.to_string())?;
            signals = proxy.receive_signal("Response").map_err(|e| e.to_string())?;
        }
        let message = signals.next().ok_or("o portal não respondeu")?;
        let (code, results): (u32, HashMap<String, OwnedValue>) = message.body().deserialize().map_err(|e| e.to_string())?;
        if code != 0 {
            return Err(format!("o pedido foi recusado ({code})"));
        }
        Ok(results)
    }

    pub(crate) fn token() -> String {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
        format!("aylis{}_{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
    }

    /// O id do atalho no portal: o nome do componente, só com letras, números e `_` (o portal
    /// lembra a tecla escolhida pelo id, de uma execução para outra).
    pub(super) fn shortcut_id(name: &str) -> String {
        let id: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
        if id.is_empty() { "aylis".into() } else { id }
    }

    /// Um atalho pedido.
    struct Entry {
        id: String,
        trigger: String,
        description: String,
        pressed: Arc<dyn Fn(HotkeyPress) + Send + Sync>,
        failed: Arc<dyn Fn(String) + Send + Sync>,
        assigned: Arc<dyn Fn(String) + Send + Sync>,
        /// Já foi no `BindShortcuts` da sessão de agora.
        bound: bool,
        /// A chave do registro (dois componentes com o mesmo nome não se confundem).
        key: u64,
    }

    /// Os atalhos do app e a sessão única do portal: os pedidos da vez vão juntos num
    /// `BindShortcuts` (uma pergunta ao usuário para todos), e as ativações e as mudanças de tecla
    /// chegam por uma thread só.
    #[derive(Default)]
    struct Shared {
        entries: Vec<Entry>,
        session: Option<String>,
        /// Há pedido novo a levar ao portal.
        dirty: bool,
        worker: bool,
    }

    fn shared() -> &'static (std::sync::Mutex<Shared>, std::sync::Condvar) {
        static SHARED: std::sync::OnceLock<(std::sync::Mutex<Shared>, std::sync::Condvar)> = std::sync::OnceLock::new();
        SHARED.get_or_init(Default::default)
    }

    fn lock() -> std::sync::MutexGuard<'static, Shared> {
        shared().0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A tecla de cada atalho na resposta do portal (`a(sa{sv})`, o `trigger_description`).
    fn triggers(value: &OwnedValue) -> Vec<(String, String)> {
        let Ok(list) = <Vec<(String, HashMap<String, OwnedValue>)>>::try_from(value.try_clone().unwrap_or_else(|_| OwnedValue::from(0u8))) else { return Vec::new() };
        list.into_iter()
            .map(|(id, props)| {
                let text = props.get("trigger_description").and_then(|v| String::try_from(v.try_clone().ok()?).ok()).unwrap_or_default();
                (id, text)
            })
            .collect()
    }

    fn announce(list: &[(String, String)]) {
        let entries: Vec<(Arc<dyn Fn(String) + Send + Sync>, String)> = {
            let shared = lock();
            list.iter().flat_map(|(id, text)| shared.entries.iter().filter(move |e| &e.id == id).map(move |e| (e.assigned.clone(), text.clone()))).collect()
        };
        for (assigned, text) in entries {
            assigned(text);
        }
    }

    /// A thread do portal: cria a sessão uma vez, junta os pedidos da vez (250 ms) num
    /// `BindShortcuts` e lê as ativações e as mudanças de tecla.
    fn worker(conn: Connection) {
        let result = (|| -> Result<(), String> {
            let portal = Proxy::new(&conn, DESTINATION, PATH, INTERFACE).map_err(|e| e.to_string())?;
            // Os sinais assinados antes de pedir (não perde o primeiro aperto).
            let activations = portal.receive_signal("Activated").map_err(|e| e.to_string())?;
            let changes = portal.receive_signal("ShortcutsChanged").map_err(|e| e.to_string())?;
            let sender = conn.unique_name().ok_or("a conexão do D-Bus sem nome")?.to_string();
            let (request_token, session_token) = (token(), token());
            let signals = subscribe(&conn, &request_token)?;
            let options: HashMap<&str, Value> = HashMap::from([("handle_token", Value::from(request_token.as_str())), ("session_handle_token", Value::from(session_token.as_str()))]);
            let request: OwnedObjectPath = portal.call("CreateSession", &(options,)).map_err(|e| e.to_string())?;
            let results = response(&conn, signals, &request_path(&sender, &request_token), &request)?;
            // O `session_handle` vem como texto (`s`) ou, em alguns portais, como caminho (`o`).
            let session: String = match results.get("session_handle").map(|v| &**v) {
                Some(Value::Str(s)) => s.to_string(),
                Some(Value::ObjectPath(p)) => p.to_string(),
                _ => return Err("o portal não deu a sessão".into()),
            };
            lock().session = Some(session.clone());
            // As ativações e as mudanças, numa thread cada (os iteradores bloqueiam).
            let listen_session = session.clone();
            std::thread::Builder::new()
                .name("aylis-hotkey-activated".into())
                .spawn(move || {
                    for message in activations {
                        let Ok((from, id, _, options)) = message.body().deserialize::<(OwnedObjectPath, String, u64, HashMap<String, OwnedValue>)>() else { continue };
                        if from.as_str() != listen_session {
                            continue;
                        }
                        let activation_token = options.get("activation_token").and_then(|v| String::try_from(v.try_clone().ok()?).ok()).filter(|t| !t.is_empty());
                        let pressed: Vec<_> = lock().entries.iter().filter(|e| e.id == id && e.bound).map(|e| e.pressed.clone()).collect();
                        for pressed in pressed {
                            pressed(HotkeyPress { activation_token: activation_token.clone() });
                        }
                    }
                })
                .map_err(|e| e.to_string())?;
            let change_session = session.clone();
            std::thread::Builder::new()
                .name("aylis-hotkey-changed".into())
                .spawn(move || {
                    for message in changes {
                        let Ok((from, list)) = message.body().deserialize::<(OwnedObjectPath, OwnedValue)>() else { continue };
                        if from.as_str() == change_session {
                            announce(&triggers(&list));
                        }
                    }
                })
                .map_err(|e| e.to_string())?;
            let session_path = zbus::zvariant::ObjectPath::try_from(session.as_str()).map_err(|e| e.to_string())?;
            loop {
                // Espera um pedido e junta os que chegarem logo depois (o form carregado).
                {
                    let (mutex, condvar) = shared();
                    let mut guard = mutex.lock().unwrap_or_else(|e| e.into_inner());
                    while !guard.dirty {
                        guard = condvar.wait(guard).unwrap_or_else(|e| e.into_inner());
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
                let (list, keys): (Vec<(String, String, String)>, Vec<u64>) = {
                    let mut guard = lock();
                    guard.dirty = false;
                    if guard.entries.iter().all(|e| e.bound) {
                        continue;
                    }
                    // Todos os da sessão, os novos e os de antes: o portal troca a lista.
                    let mut seen = std::collections::HashSet::new();
                    let list = guard.entries.iter().filter(|e| seen.insert(e.id.clone())).map(|e| (e.id.clone(), e.trigger.clone(), e.description.clone())).collect();
                    (list, guard.entries.iter().filter(|e| !e.bound).map(|e| e.key).collect())
                };
                let shortcuts: Vec<(&str, HashMap<&str, Value>)> = list.iter().map(|(id, trigger, description)| (id.as_str(), HashMap::from([("description", Value::from(description.as_str())), ("preferred_trigger", Value::from(trigger.as_str()))]))).collect();
                let bind_token = token();
                let signals = subscribe(&conn, &bind_token)?;
                let bind_options: HashMap<&str, Value> = HashMap::from([("handle_token", Value::from(bind_token.as_str()))]);
                let outcome = portal
                    .call::<_, _, OwnedObjectPath>("BindShortcuts", &(&session_path, shortcuts, "", bind_options))
                    .map_err(|e| e.to_string())
                    .and_then(|request| response(&conn, signals, &request_path(&sender, &bind_token), &request));
                match outcome {
                    Ok(results) => {
                        for e in lock().entries.iter_mut().filter(|e| keys.contains(&e.key)) {
                            e.bound = true;
                        }
                        if let Some(list) = results.get("shortcuts") {
                            announce(&triggers(list));
                        }
                    }
                    // A recusa vale para os pedidos da vez, que saem (o de antes continua).
                    Err(error) => {
                        let failed: Vec<_> = {
                            let mut guard = lock();
                            let failed = guard.entries.iter().filter(|e| keys.contains(&e.key)).map(|e| e.failed.clone()).collect();
                            guard.entries.retain(|e| !keys.contains(&e.key));
                            failed
                        };
                        let message = aylis_core::messages::tf("o sistema recusou o atalho global: {0}", &[&error]);
                        for f in failed {
                            f(message.clone());
                        }
                    }
                }
            }
        })();
        // A sessão não abriu: todos os pedidos falham, e o próximo tenta de novo.
        if let Err(error) = result {
            let failed: Vec<_> = {
                let mut guard = lock();
                guard.worker = false;
                guard.session = None;
                guard.dirty = false;
                std::mem::take(&mut guard.entries).into_iter().map(|e| e.failed).collect()
            };
            let message = aylis_core::messages::tf("o sistema recusou o atalho global: {0}", &[&error]);
            for f in failed {
                f(message.clone());
            }
        }
    }

    /// O registro: soltá-lo tira o atalho da lista (o aperto dele deixa de chegar). O portal não
    /// tem como tirar um atalho só da sessão; sem nenhum, a sessão fecha.
    struct Registration {
        key: u64,
        conn: Connection,
    }

    impl Drop for Registration {
        fn drop(&mut self) {
            let session = {
                let mut guard = lock();
                guard.entries.retain(|e| e.key != self.key);
                if guard.entries.is_empty() { guard.session.take() } else { None }
            };
            if let Some(session) = session {
                if let Ok(proxy) = Proxy::new(&self.conn, DESTINATION, session.as_str(), "org.freedesktop.portal.Session") {
                    let _: zbus::Result<()> = proxy.call("Close", &());
                }
            }
        }
    }

    pub(super) fn register(request: HotkeyRequest) -> Result<Box<dyn Any>, String> {
        let unsupported = || aylis_core::messages::t("atalho global sem suporte no Wayland");
        let conn = Connection::session().map_err(|_| unsupported())?;
        // O portal existe (a versão da interface responde)?
        let version = Proxy::new(&conn, DESTINATION, PATH, INTERFACE).ok().and_then(|p| p.get_property::<u32>("version").ok());
        if version.is_none() {
            return Err(unsupported());
        }
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let key = NEXT.fetch_add(1, Ordering::Relaxed);
        let HotkeyRequest { modifiers, key: k, description, id, pressed, failed, assigned, .. } = request;
        let start = {
            let mut guard = lock();
            guard.entries.push(Entry { id: shortcut_id(&id), trigger: trigger(modifiers, k), description, pressed: Arc::from(pressed), failed: Arc::from(failed), assigned: Arc::from(assigned), bound: false, key });
            guard.dirty = true;
            !std::mem::replace(&mut guard.worker, true)
        };
        shared().1.notify_all();
        if start {
            let thread_conn = conn.clone();
            if let Err(e) = std::thread::Builder::new().name("aylis-hotkey-portal".into()).spawn(move || worker(thread_conn)) {
                let mut guard = lock();
                guard.worker = false;
                guard.entries.retain(|e| e.key != key);
                return Err(e.to_string());
            }
        }
        Ok(Box::new(Registration { key, conn }))
    }
}

/// As teclas de um gravador de tela no X11 e no portal (relatado por um app: o atalho padrão
/// dele é o Pause/Break), o teclado numérico e as de mídia.
#[cfg(all(test, target_os = "linux", not(target_os = "android")))]
mod linux_tests {
    use aylis_core::{Key, Modifiers};

    #[test]
    fn the_recorder_keys_have_x11_keysyms_and_portal_names() {
        assert_eq!(super::x11::keysym(Key::Pause), Some(0xFF13));
        assert_eq!(super::x11::keysym(Key::Numpad(3)), Some(0xFFB3));
        assert_eq!(super::x11::keysym(Key::Numpad(10)), None);
        assert_eq!(super::x11::keysym(Key::MediaPlayPause), Some(0x1008FF14));
        let ctrl_shift = Modifiers { ctrl: true, shift: true, ..Default::default() };
        assert_eq!(super::portal::trigger(ctrl_shift, Key::Pause), "CTRL+SHIFT+Pause");
        assert_eq!(super::portal::trigger(Modifiers::default(), Key::Numpad(5)), "KP_5");
        assert_eq!(super::portal::trigger(Modifiers::default(), Key::VolumeMute), "XF86AudioMute");
        // O id do atalho no portal: o nome do componente, só com o que o portal aceita.
        assert_eq!(super::portal::shortcut_id("hkGravar"), "hkGravar");
        assert_eq!(super::portal::shortcut_id("Ctrl+Shift+F9"), "Ctrl_Shift_F9");
        assert_eq!(super::portal::shortcut_id(""), "aylis");
    }
}

#[cfg(test)]
mod tests {
    /// Sem serviço de plataforma, o erro vem traduzível e não vazio.
    #[test]
    fn the_unsupported_service_refuses() {
        use aylis_core::keys::GlobalHotkeyService;
        let mut s = super::NoGlobalHotkeys("atalho global sem suporte nesta plataforma");
        assert!(s.register(Default::default(), aylis_core::Key::F(1), false, Box::new(|| {}), Box::new(|_| {})).is_err());
    }
}
