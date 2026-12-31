//! O que o macOS faz com as janelas do app e o winit não oferece:
//!
//! - **a transparência da janela inteira** (o `window_opacity` do form): o `alphaValue` do
//!   `NSWindow`;
//! - **manter acordado** (o `keep_awake`): as asserções de energia do IOKit;
//! - **o arrasto de um form `dockable`** pela barra de título: o mouse e a janela do app debaixo
//!   dele, atrás da que se arrasta;
//! - **compartilhar** (o `AppLink.share`): o `NSSharingServicePicker`, o menu do sistema com os
//!   apps que recebem o texto e os arquivos.

use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::Mutex;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send, msg_send_id};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

type Object = *mut AnyObject;
const NIL: Object = std::ptr::null_mut();

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPMAssertionCreateWithName(kind: *const c_void, level: u32, name: *const c_void, id: *mut u32) -> i32;
    fn IOPMAssertionRelease(id: u32) -> i32;
}

/// `kIOPMAssertionLevelOn`.
const ASSERTION_ON: u32 = 255;

/// A asserção de energia em vigor.
static ASSERTION: Mutex<Option<u32>> = Mutex::new(None);

/// Mantém acordado: 0 nada, 1 o sistema, 2 o sistema e a tela. A nova entra antes de a velha
/// sair (não há um instante sem nenhuma), e o sistema solta a do app que fecha.
pub(crate) fn keep_awake(level: u8) {
    let kind = match level {
        0 => None,
        1 => Some("PreventUserIdleSystemSleep"),
        _ => Some("PreventUserIdleDisplaySleep"),
    };
    let next = kind.and_then(|kind| {
        let (kind, name) = (NSString::from_str(kind), NSString::from_str("Aylis keep_awake"));
        let mut id = 0u32;
        // SAFETY: os dois `NSString` valem como `CFString` (o mesmo objeto) durante a chamada, e o
        // sistema grava o id na variável acima.
        let result = unsafe { IOPMAssertionCreateWithName(Retained::as_ptr(&kind).cast(), ASSERTION_ON, Retained::as_ptr(&name).cast(), &mut id) };
        (result == 0).then_some(id)
    });
    let mut current = ASSERTION.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(old) = std::mem::replace(&mut *current, next) {
        // SAFETY: o id é o que o sistema deu, solto uma vez só (saiu do estado).
        unsafe { IOPMAssertionRelease(old) };
    }
}

/// O `NSWindow` da janela (nulo sem ele).
fn ns_window(window: &Window) -> Object {
    let Ok(handle) = window.window_handle() else { return NIL };
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else { return NIL };
    let view = appkit.ns_view.as_ptr() as Object;
    // SAFETY: a `NSView` viva da janela, na thread da tela (a principal).
    unsafe { msg_send![view, window] }
}

/// A transparência da janela inteira (1: opaca).
pub(crate) fn set_opacity(window: &Window, opacity: f32) {
    let ns = ns_window(window);
    if !ns.is_null() {
        // SAFETY: o `NSWindow` vivo da janela, na thread da tela.
        let _: () = unsafe { msg_send![ns, setAlphaValue: f64::from(opacity)] };
    }
}

/// O botão esquerdo do mouse está apertado agora.
pub(crate) fn pointer_down() -> bool {
    // SAFETY: método de classe do AppKit, sem argumentos, que devolve os botões em bits.
    let buttons: usize = unsafe { msg_send![class!(NSEvent), pressedMouseButtons] };
    buttons & 1 != 0
}

/// O mouse em pontos, com a origem no canto de cima à esquerda do monitor principal (o sistema
/// de coordenadas do winit; o do AppKit tem a origem embaixo).
pub(crate) fn pointer_points() -> Option<(f64, f64)> {
    // SAFETY: métodos do AppKit na thread da tela; o monitor é conferido antes de usar.
    unsafe {
        let screens: Object = msg_send![class!(NSScreen), screens];
        let first: Object = if screens.is_null() { NIL } else { msg_send![screens, firstObject] };
        if first.is_null() {
            return None;
        }
        let frame: NSRect = msg_send![first, frame];
        let p: NSPoint = msg_send![class!(NSEvent), mouseLocation];
        Some((p.x, frame.size.height - p.y))
    }
}

/// O número da janela no sistema (o `windowNumber`; negativo ou 0: sem janela na tela).
pub(crate) fn window_number(window: &Window) -> isize {
    let ns = ns_window(window);
    // SAFETY: o `NSWindow` vivo da janela, na thread da tela.
    if ns.is_null() { 0 } else { unsafe { msg_send![ns, windowNumber] } }
}

/// A janela (de qualquer programa) sob o mouse, atrás da janela `above`: 0 se não há.
pub(crate) fn window_below_pointer(above: isize) -> isize {
    // SAFETY: métodos de classe do AppKit, com o ponto na coordenada da tela que ele pede.
    unsafe {
        let p: NSPoint = msg_send![class!(NSEvent), mouseLocation];
        msg_send![class!(NSWindow), windowNumberAtPoint: p, belowWindowWithWindowNumber: above]
    }
}

thread_local! {
    /// O seletor de compartilhar aberto: o AppKit não o segura.
    static PICKER: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
}

/// Abre o menu de compartilhar do sistema com o texto (um endereço vira link) e os arquivos,
/// junto do mouse, na janela ativa do app.
pub(crate) fn share(text: &str, files: &[String]) -> Result<(), String> {
    if let Some(missing) = files.iter().find(|f| !std::path::Path::new(f).exists()) {
        return Err(aylis_core::messages::tf("{0}: não encontrado", &[missing]));
    }
    // SAFETY: na thread da tela (o `AppLink` chama dela); os objetos novos são nossos
    // (`msg_send_id!`) ou do `autorelease` do laço, e os que podem ser nulos são conferidos.
    unsafe {
        let items: Object = msg_send![class!(NSMutableArray), array];
        let text = text.trim();
        if !text.is_empty() {
            let string = NSString::from_str(text);
            let url: Object = if is_link(text) { msg_send![class!(NSURL), URLWithString: &*string] } else { NIL };
            if url.is_null() {
                let _: () = msg_send![items, addObject: &*string];
            } else {
                let _: () = msg_send![items, addObject: url];
            }
        }
        for file in files {
            let full = std::path::absolute(file).unwrap_or_else(|_| file.into());
            let path = NSString::from_str(&full.to_string_lossy());
            let url: Object = msg_send![class!(NSURL), fileURLWithPath: &*path];
            let _: () = msg_send![items, addObject: url];
        }
        let count: usize = msg_send![items, count];
        if count == 0 {
            return Err(aylis_core::messages::t("não há nada para compartilhar"));
        }
        let app: Object = msg_send![class!(NSApplication), sharedApplication];
        let mut window: Object = msg_send![app, keyWindow];
        if window.is_null() {
            window = msg_send![app, mainWindow];
        }
        let view: Object = if window.is_null() { NIL } else { msg_send![window, contentView] };
        if view.is_null() {
            return Err(aylis_core::messages::t("compartilhar precisa de uma janela aberta"));
        }
        // O menu abre junto do mouse; com ele fora da janela, no meio dela.
        let at: NSPoint = msg_send![window, mouseLocationOutsideOfEventStream];
        let mut at: NSPoint = msg_send![view, convertPoint: at, fromView: NIL];
        let bounds: NSRect = msg_send![view, bounds];
        if at.x < 0.0 || at.y < 0.0 || at.x > bounds.size.width || at.y > bounds.size.height {
            at = NSPoint::new(bounds.size.width / 2.0, bounds.size.height / 2.0);
        }
        let picker: Option<Retained<AnyObject>> = msg_send_id![msg_send_id![class!(NSSharingServicePicker), alloc], initWithItems: items];
        let Some(picker) = picker else { return Err(aylis_core::messages::t("compartilhar não existe aqui")) };
        // `NSRectEdgeMinY`.
        let _: () = msg_send![&*picker, showRelativeToRect: NSRect::new(at, NSSize::new(1.0, 1.0)), ofView: view, preferredEdge: 1usize];
        PICKER.with(|p| *p.borrow_mut() = Some(picker));
    }
    Ok(())
}

/// O texto inteiro é um endereço da web (o menu mostra a prévia da página).
fn is_link(text: &str) -> bool {
    (text.starts_with("https://") || text.starts_with("http://")) && !text.contains(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assertions() -> String {
        String::from_utf8_lossy(&std::process::Command::new("pmset").args(["-g", "assertions"]).output().unwrap().stdout).into_owned()
    }

    /// O sistema mostra a asserção deste processo, do tipo certo, e ela sai no fim.
    #[test]
    fn keep_awake_holds_one_assertion_of_the_right_kind() {
        let mine = |kind: &str| assertions().lines().filter(|l| l.contains(&format!("pid {}(", std::process::id())) && l.contains(kind)).count();
        keep_awake(1);
        assert_eq!((mine("PreventUserIdleSystemSleep"), mine("PreventUserIdleDisplaySleep")), (1, 0), "{}", assertions());
        keep_awake(2);
        assert_eq!((mine("PreventUserIdleSystemSleep"), mine("PreventUserIdleDisplaySleep")), (0, 1), "{}", assertions());
        keep_awake(0);
        assert_eq!((mine("PreventUserIdleSystemSleep"), mine("PreventUserIdleDisplaySleep")), (0, 0), "{}", assertions());
    }

    #[test]
    fn only_a_whole_address_is_a_link() {
        assert!(is_link("https://aylis.dev/x"));
        assert!(!is_link("veja https://aylis.dev"));
        assert!(!is_link("https://aylis.dev e mais"));
    }

    #[test]
    fn sharing_a_missing_file_says_which() {
        assert!(share("", &["/nao/existe.txt".into()]).unwrap_err().contains("/nao/existe.txt"));
    }
}
