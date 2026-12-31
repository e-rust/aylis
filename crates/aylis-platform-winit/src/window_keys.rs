//! O teclado da janela no Windows, antes do winit:
//!
//! - o `WM_DEADCHAR` sem a tecla dele, que derrubava o app (o winit 0.30 faz `take().unwrap()`);
//! - as teclas que a captura engoliu ([`deliver`]), entregues uma por vez e com o estado do teclado
//!   em dia.
//!
//! **Uma por vez** porque o Windows põe o caractere de uma tecla postada no fim da fila: com a
//! tecla seguinte já nela, o caractere chega tarde, e o winit entrega a tecla sem o texto. Aqui a
//! seguinte só entra na fila depois do caractere da anterior.

use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyboardState, SetKeyboardState, VIRTUAL_KEY, VK_CONTROL, VK_F4, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    MSG, PM_NOREMOVE, PeekMessageW, PostMessageW, RegisterWindowMessageW, WM_CHAR, WM_DEADCHAR, WM_KEYDOWN, WM_KEYFIRST, WM_KEYLAST, WM_KEYUP, WM_SYSCHAR, WM_SYSDEADCHAR,
    WM_SYSKEYDOWN, WM_SYSKEYUP,
};
use windows::core::w;

/// Os bits do `lParam` que o Windows não usa: a tecla veio da captura, e o AltGr dela.
const CAPTURED: u32 = 1 << 25;
const ALT_GR: u32 = 1 << 26;

/// Uma tecla engolida pela captura.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CapturedKey {
    pub(crate) vk: VIRTUAL_KEY,
    pub(crate) scan: u32,
    pub(crate) extended: bool,
    pub(crate) up: bool,
    /// Já estava apertada (a repetição).
    pub(crate) repeat: bool,
    /// O AltGr do teclado (que o Windows manda como Ctrl e Alt).
    pub(crate) alt_gr: bool,
    /// Vai com o `WM_SYSKEYDOWN` (o Alt+F4 que fecha a janela).
    pub(crate) system: bool,
}

/// As teclas à espera, a janela delas e se já há um aviso na fila da janela.
struct Waiting {
    window: isize,
    keys: VecDeque<CapturedKey>,
    announced: bool,
}

static WAITING: Mutex<Waiting> = Mutex::new(Waiting { window: 0, keys: VecDeque::new(), announced: false });

/// O aviso de que há teclas à espera.
fn next_key_message() -> u32 {
    static MESSAGE: OnceLock<u32> = OnceLock::new();
    // SAFETY: registra um nome constante.
    *MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("AylisCapturedKey")) })
}

/// Entrega `key` à janela `window`, de qualquer thread, na ordem das chamadas.
pub(crate) fn deliver(window: isize, key: CapturedKey) {
    let Ok(mut waiting) = WAITING.lock() else { return };
    if waiting.window != window {
        *waiting = Waiting { window, keys: VecDeque::new(), announced: false };
    }
    waiting.keys.push_back(key);
    if !waiting.announced {
        waiting.announced = post(window, next_key_message(), 0, 0);
    }
}

fn post(window: isize, message: u32, wparam: usize, lparam: u32) -> bool {
    // SAFETY: só põe uma mensagem na fila; uma janela que já fechou devolve o erro.
    unsafe { PostMessageW(Some(HWND(window as *mut _)), message, WPARAM(wparam), LPARAM(lparam as i32 as isize)) }.is_ok()
}

/// A próxima tecla vai para a fila da janela e, atrás dela, o aviso da seguinte.
fn post_next(window: isize) {
    let Ok(mut waiting) = WAITING.lock() else { return };
    if waiting.window != window {
        return;
    }
    let Some(key) = waiting.keys.pop_front() else {
        waiting.announced = false;
        return;
    };
    let message = match (key.up, key.system) {
        (false, false) => WM_KEYDOWN,
        (true, false) => WM_KEYUP,
        (false, true) => WM_SYSKEYDOWN,
        (true, true) => WM_SYSKEYUP,
    };
    post(window, message, usize::from(generic(key.vk).0), lparam(&key));
    waiting.announced = post(window, next_key_message(), 0, 0);
}

/// O `lParam` da tecla: uma repetição, o scancode, a estendida, o Alt do `WM_SYSKEYDOWN`, se já
/// estava apertada, o soltar e os nossos bits.
fn lparam(key: &CapturedKey) -> u32 {
    let bit = |on: bool, bit: u32| if on { 1 << bit } else { 0 };
    1 | (key.scan & 0xFF) << 16 | bit(key.extended, 24) | bit(key.system, 29) | bit(key.repeat || key.up, 30) | bit(key.up, 31) | CAPTURED | if key.alt_gr { ALT_GR } else { 0 }
}

/// A tecla como vem numa mensagem: o Shift, o Ctrl e o Alt sem o lado.
fn generic(vk: VIRTUAL_KEY) -> VIRTUAL_KEY {
    match vk {
        VK_LSHIFT | VK_RSHIFT => VK_SHIFT,
        VK_LCONTROL | VK_RCONTROL => VK_CONTROL,
        VK_LMENU | VK_RMENU => VK_MENU,
        other => other,
    }
}

/// O estado do teclado depois da tecla (o byte de cada uma; o bit alto: apertada).
fn after_key(state: &mut [u8; 256], vk: VIRTUAL_KEY, scan: u32, extended: bool, up: bool, alt_gr: bool) {
    let mut set = |vk: VIRTUAL_KEY| {
        let byte = &mut state[usize::from(vk.0 & 0xFF)];
        *byte = if up { *byte & !0x80 } else { *byte | 0x80 };
    };
    set(match vk {
        VK_SHIFT if scan == 0x36 => VK_RSHIFT,
        VK_SHIFT => VK_LSHIFT,
        VK_CONTROL if extended => VK_RCONTROL,
        VK_CONTROL => VK_LCONTROL,
        VK_MENU if extended => VK_RMENU,
        VK_MENU => VK_LMENU,
        other => other,
    });
    if alt_gr {
        set(VK_LCONTROL);
    }
    for (both, left, right) in [(VK_SHIFT, VK_LSHIFT, VK_RSHIFT), (VK_CONTROL, VK_LCONTROL, VK_RCONTROL), (VK_MENU, VK_LMENU, VK_RMENU)] {
        let down = (state[usize::from(left.0)] | state[usize::from(right.0)]) & 0x80;
        let byte = &mut state[usize::from(both.0)];
        *byte = *byte & !0x80 | down;
    }
}

/// O teclado foi solto: o estado volta a ser o do sistema (as teclas engolidas nunca chegaram a ele).
pub(crate) fn reset_state() {
    change_state(|state| {
        for (vk, byte) in state.iter_mut().enumerate() {
            // SAFETY: só lê o estado de uma tecla.
            let down = unsafe { GetAsyncKeyState(vk as i32) } < 0;
            *byte = *byte & !0x80 | if down { 0x80 } else { 0 };
        }
    });
}

fn change_state(change: impl FnOnce(&mut [u8; 256])) {
    let mut state = [0u8; 256];
    // SAFETY: lê e grava o estado do teclado desta thread, com a lista de 256 bytes que as duas pedem.
    unsafe {
        if GetKeyboardState(&mut state).is_ok() {
            change(&mut state);
            let _ = SetKeyboardState(&state);
        }
    }
}

thread_local! {
    /// A janela cuja última tecla espera o caractere (0: nenhuma): é quando o winit guarda a tecla
    /// para o `WM_DEADCHAR`.
    static WAITS_CHAR: Cell<isize> = const { Cell::new(0) };
}

/// Olha cada mensagem da janela antes do winit. `Some`: já foi tratada.
pub(crate) fn before(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> Option<LRESULT> {
    let window = hwnd.0 as isize;
    if message == next_key_message() {
        post_next(window);
        return Some(LRESULT(0));
    }
    if !(WM_KEYFIRST..=WM_KEYLAST).contains(&message) {
        return None;
    }
    let bits = lparam as u32;
    if matches!(message, WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP) && bits & CAPTURED != 0 {
        change_state(|state| after_key(state, VIRTUAL_KEY(wparam as u16), bits >> 16 & 0xFF, bits & (1 << 24) != 0, bits & (1 << 31) != 0, bits & ALT_GR != 0));
    }
    match message {
        // O winit nem olha o Alt+F4.
        WM_SYSKEYDOWN if wparam == usize::from(VK_F4.0) => {}
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let mut next = MSG::default();
            // SAFETY: só olha a próxima mensagem de teclado desta janela, como o winit faz em seguida.
            let found = unsafe { PeekMessageW(&mut next, Some(hwnd), WM_KEYFIRST, WM_KEYLAST, PM_NOREMOVE) }.as_bool();
            let waits = found && !matches!(next.message, WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP);
            WAITS_CHAR.set(if waits { window } else { 0 });
        }
        WM_CHAR | WM_SYSCHAR => WAITS_CHAR.set(0),
        WM_DEADCHAR | WM_SYSDEADCHAR if WAITS_CHAR.replace(0) != window => return Some(LRESULT(0)),
        _ => {}
    }
    None
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, DispatchMessageW, PM_REMOVE, TranslateMessage, WINDOW_EX_STYLE, WS_POPUP};

    use super::*;

    thread_local! {
        static SEEN: RefCell<Vec<(u32, usize)>> = const { RefCell::new(Vec::new()) };
    }

    unsafe extern "system" fn proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM, _: usize, _: usize) -> LRESULT {
        if let Some(result) = before(hwnd, message, wparam.0, lparam.0) {
            return result;
        }
        if (WM_KEYFIRST..=WM_KEYLAST).contains(&message) {
            SEEN.with(|s| s.borrow_mut().push((message, wparam.0)));
        }
        // SAFETY: segue com os mesmos argumentos.
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }

    /// Numa janela escondida, com o laço de mensagens de verdade: `send` manda, e volta o que chegou.
    fn received(send: impl FnOnce(isize)) -> Vec<(u32, usize)> {
        // SAFETY: a janela é da classe pronta "STATIC", desta thread, e destruída no fim.
        unsafe {
            let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WS_POPUP, 0, 0, 10, 10, None, None, None, None).unwrap();
            assert!(SetWindowSubclass(hwnd, Some(proc), 1, 0).as_bool());
            send(hwnd.0 as isize);
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = DestroyWindow(hwnd);
        }
        change_state(|state| state.iter_mut().for_each(|b| *b &= !0x80));
        SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()))
    }

    fn key(vk: u16, scan: u32, up: bool) -> CapturedKey {
        CapturedKey { vk: VIRTUAL_KEY(vk), scan, extended: false, up, repeat: false, alt_gr: false, system: false }
    }

    /// A ordem é a de chegada, o caractere vem logo depois da tecla dele, e o Shift vale para ele.
    #[test]
    fn captured_keys_arrive_in_order_with_their_text() {
        let (a, b) = (usize::from(b'A'), usize::from(b'B'));
        let shift = usize::from(VK_SHIFT.0);
        let seen = received(|window| {
            for k in [key(0x41, 0x1E, false), key(0x41, 0x1E, true), key(VK_LSHIFT.0, 0x2A, false), key(0x42, 0x30, false), key(0x42, 0x30, true), key(VK_LSHIFT.0, 0x2A, true)] {
                deliver(window, k);
            }
        });
        let expected = [(WM_KEYDOWN, a), (WM_CHAR, usize::from(b'a')), (WM_KEYUP, a), (WM_KEYDOWN, shift), (WM_KEYDOWN, b), (WM_CHAR, b), (WM_KEYUP, b), (WM_KEYUP, shift)];
        assert_eq!(seen, expected);
    }

    /// A rajada postada por fora: o caractere que chega sem a tecla dele não passa.
    #[test]
    fn a_dead_character_without_its_key_is_dropped() {
        let seen = received(|window| {
            post(window, WM_KEYDOWN, 0x5B, 1 | 0x5B << 16);
            post(window, WM_KEYUP, 0x5B, 1 | 0x5B << 16 | 3 << 30);
            post(window, WM_DEADCHAR, usize::from(b'~'), 1);
        });
        assert!(seen.iter().all(|(m, _)| *m != WM_DEADCHAR), "{seen:?}");
        let seen = received(|window| {
            post(window, WM_KEYDOWN, 0x5B, 1 | 0x5B << 16);
            post(window, WM_DEADCHAR, usize::from(b'~'), 1);
        });
        assert_eq!(seen.last(), Some(&(WM_DEADCHAR, usize::from(b'~'))), "com a tecla, passa");
    }

    #[test]
    fn the_state_follows_each_side() {
        let mut s = [0u8; 256];
        let down = |s: &[u8; 256], vk: VIRTUAL_KEY| s[usize::from(vk.0)] & 0x80 != 0;
        after_key(&mut s, VK_CONTROL, 0x1D, true, false, false);
        assert!(down(&s, VK_RCONTROL) && down(&s, VK_CONTROL) && !down(&s, VK_LCONTROL));
        after_key(&mut s, VK_CONTROL, 0x1D, true, true, false);
        assert!(!down(&s, VK_CONTROL));
        // O AltGr vale por Ctrl e Alt.
        after_key(&mut s, VK_MENU, 0x38, true, false, true);
        assert!(down(&s, VK_RMENU) && down(&s, VK_CONTROL));
        after_key(&mut s, VK_MENU, 0x38, true, true, true);
        assert!(!down(&s, VK_MENU) && !down(&s, VK_CONTROL));
    }

    #[test]
    fn the_lparam_carries_the_scancode_and_the_release() {
        // A tecla Windows esquerda: scancode 0x5B, estendida.
        let down = lparam(&CapturedKey { extended: true, ..key(0x5B, 0x5B, false) });
        assert_eq!((down & 0xFFFF, down >> 16 & 0xFF, down & (1 << 24) != 0, down & (3 << 30)), (1, 0x5B, true, 0));
        assert_eq!(lparam(&key(0x5B, 0x5B, true)) >> 30, 3);
    }
}
