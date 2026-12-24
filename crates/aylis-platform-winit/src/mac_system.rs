//! O que o macOS conta ao app sobre o sistema e os outros programas:
//!
//! - **as janelas dos outros programas** (o `Screen.system_windows`) e a imagem de uma delas: o
//!   `CGWindowListCopyWindowInfo` e o `CGWindowListCreateImage`. O título e a imagem pedem a
//!   permissão de gravação da tela (Ajustes do Sistema → Privacidade → Gravação da Tela); sem
//!   ela, os títulos vêm vazios e a captura dá erro (o sistema pergunta uma vez). As janelas
//!   minimizadas não entram: o macOS só lista as que estão na tela sem a permissão de
//!   acessibilidade;
//! - **a imagem de um cursor do sistema**: o `NSCursor` da forma, levado ao tamanho pedido (as
//!   formas sem cursor público no AppKit, como a espera e as diagonais, ficam sem imagem);
//! - **o estado da sessão** (o `on_session_change`): bloqueada pelo `CGSessionCopyCurrentDictionary`
//!   e pelos avisos `com.apple.screenIsLocked`/`screenIsUnlocked`, conectada pela sessão ativa
//!   (a troca rápida de usuário, `NSWorkspaceSessionDidResignActiveNotification`);
//! - **o desligamento** (o `on_session_end`): o `NSWorkspaceWillPowerOffNotification`;
//! - **os aparelhos** (o `on_devices_change`): o IOKit avisa os aparelhos USB que entram e saem,
//!   e o Core Audio, a lista de saídas e entradas de som (os fones Bluetooth também);
//! - **os monitores** (o `Screen.on_change`): o `NSApplicationDidChangeScreenParametersNotification`.
//!
//! Tudo pelo runtime do Objective-C e pelas funções C dos frameworks, chamados na thread da
//! interface (a principal, como o AppKit pede), menos a captura, que roda numa thread.

use std::ffi::{CStr, c_char, c_void};
use std::sync::Mutex;

use aylis_core::system_windows::{SystemCursorImage, SystemWindow};
use aylis_core::{CursorShape, Image, Poster};
use block2::RcBlock;
use objc2::rc::autoreleasepool;
use objc2::encode::{Encoding, RefEncode};
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{class, msg_send};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

type Object = *mut AnyObject;
type CFTypeRef = *const c_void;

const NIL: Object = std::ptr::null_mut();

/// O `CGImage` opaco, com o tipo que o runtime declara (`^{CGImage=}`): o `msg_send!` do app de
/// depurar confere o tipo de volta e recusaria um `void *`.
#[repr(C)]
struct CGImage {
    _private: [u8; 0],
}

// SAFETY: o mesmo tipo que o `NSImage` declara no `CGImageForProposedRect:context:hints:`.
unsafe impl RefEncode for CGImage {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("CGImage", &[]));
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: CFTypeRef);
    fn CFRunLoopGetMain() -> CFTypeRef;
    fn CFRunLoopAddSource(run_loop: CFTypeRef, source: CFTypeRef, mode: CFTypeRef);
    static kCFRunLoopDefaultMode: CFTypeRef;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> CFTypeRef;
    fn CGWindowListCreateImage(bounds: NSRect, option: u32, window: u32, image_option: u32) -> CFTypeRef;
    fn CGRectMakeWithDictionaryRepresentation(dict: CFTypeRef, rect: *mut NSRect) -> bool;
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
    fn CGGetDisplaysWithPoint(point: NSPoint, max: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayBounds(display: u32) -> NSRect;
    fn CGDisplayPixelsWide(display: u32) -> usize;
    fn CGSessionCopyCurrentDictionary() -> CFTypeRef;
    fn CGImageGetWidth(image: CFTypeRef) -> usize;
    fn CGImageGetHeight(image: CFTypeRef) -> usize;
    fn CGImageRelease(image: CFTypeRef);
    fn CGColorSpaceCreateDeviceRGB() -> CFTypeRef;
    fn CGColorSpaceRelease(space: CFTypeRef);
    fn CGBitmapContextCreate(data: *mut c_void, width: usize, height: usize, bits: usize, row: usize, space: CFTypeRef, info: u32) -> CFTypeRef;
    fn CGContextDrawImage(context: CFTypeRef, rect: NSRect, image: CFTypeRef);
    fn CGContextSetInterpolationQuality(context: CFTypeRef, quality: i32);
    fn CGContextRelease(context: CFTypeRef);
    static CGRectNull: NSRect;
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IONotificationPortCreate(main_port: u32) -> *mut c_void;
    fn IONotificationPortGetRunLoopSource(port: *mut c_void) -> CFTypeRef;
    fn IOServiceMatching(name: *const c_char) -> CFTypeRef;
    fn IOServiceAddMatchingNotification(
        port: *mut c_void,
        kind: *const c_char,
        matching: CFTypeRef,
        callback: unsafe extern "C" fn(*mut c_void, u32),
        refcon: *mut c_void,
        iterator: *mut u32,
    ) -> i32;
    fn IOIteratorNext(iterator: u32) -> u32;
    fn IOObjectRelease(object: u32) -> i32;
}

/// O endereço de uma propriedade do Core Audio (`AudioObjectPropertyAddress`).
#[repr(C)]
struct AudioAddress {
    selector: u32,
    scope: u32,
    element: u32,
}

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectAddPropertyListener(
        object: u32,
        address: *const AudioAddress,
        listener: unsafe extern "C" fn(u32, u32, *const AudioAddress, *mut c_void) -> i32,
        data: *mut c_void,
    ) -> i32;
}

/// `kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements`.
const LIST_ON_SCREEN: u32 = 1 | 16;
/// `kCGWindowListOptionIncludingWindow`.
const LIST_INCLUDING_WINDOW: u32 = 8;
/// `kCGWindowImageBoundsIgnoreFraming`: sem a sombra.
const IMAGE_IGNORE_FRAMING: u32 = 1;
/// `kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big`: os bytes em RGBA.
const BITMAP_RGBA: u32 = 1 | (4 << 12);

// ---------------------------------------------------------------------------
// Objective-C e Core Foundation

fn ns(text: &str) -> objc2::rc::Retained<NSString> {
    NSString::from_str(text)
}

/// Um `NSString` (ou nulo) em `String`.
///
/// # Safety
/// `value` é nulo ou um objeto válido.
unsafe fn string(value: Object) -> String {
    if value.is_null() {
        return String::new();
    }
    // SAFETY: o objeto é válido (o contrato); `UTF8String` só no `NSString`.
    unsafe {
        let is_string: bool = msg_send![value, isKindOfClass: class!(NSString)];
        if !is_string {
            return String::new();
        }
        let utf8: *const c_char = msg_send![value, UTF8String];
        if utf8.is_null() { String::new() } else { CStr::from_ptr(utf8).to_string_lossy().into_owned() }
    }
}

/// O valor de `key` num `NSDictionary` (o `CFDictionary` é o mesmo objeto).
///
/// # Safety
/// `dict` é um dicionário válido.
unsafe fn value(dict: Object, key: &str) -> Object {
    let key = ns(key);
    // SAFETY: o dicionário é válido (o contrato) e a chave é um `NSString`.
    unsafe { msg_send![dict, objectForKey: &*key] }
}

/// Um `NSNumber` (ou nulo) em inteiro.
///
/// # Safety
/// `number` é nulo ou um `NSNumber` válido.
unsafe fn number(number: Object) -> Option<i64> {
    // SAFETY: o contrato; o `longLongValue` existe no `NSNumber`.
    (!number.is_null()).then(|| unsafe { msg_send![number, longLongValue] })
}

// ---------------------------------------------------------------------------
// As janelas dos outros programas

/// A escala do monitor onde está o ponto (pontos → pixels físicos), como o winit conta.
fn scale_at(point: NSPoint) -> f64 {
    let (mut display, mut count) = (0u32, 0u32);
    // SAFETY: os ponteiros são das variáveis acima, com espaço para um monitor.
    let found = unsafe { CGGetDisplaysWithPoint(point, 1, &mut display, &mut count) } == 0 && count > 0;
    if !found {
        return 1.0;
    }
    // SAFETY: o monitor que o sistema acabou de dar.
    let (bounds, pixels) = unsafe { (CGDisplayBounds(display), CGDisplayPixelsWide(display)) };
    if bounds.size.width > 0.0 { pixels as f64 / bounds.size.width } else { 1.0 }
}

/// As janelas de outros programas na tela, de cima para baixo (a ordem do sistema), na camada
/// das janelas comuns. Sem a permissão de gravação da tela, os títulos vêm vazios (e o sistema
/// pergunta uma vez).
pub(crate) fn system_windows() -> Vec<SystemWindow> {
    // SAFETY: a consulta do sistema e o pedido de permissão, sem argumentos.
    unsafe {
        if !CGPreflightScreenCaptureAccess() {
            let _ = CGRequestScreenCaptureAccess();
        }
    }
    let me = std::process::id() as i64;
    autoreleasepool(|_| {
        // SAFETY: a lista é um `CFArray` de `CFDictionary` (o mesmo que `NSArray`/`NSDictionary`),
        // nossa (o "Copy") e liberada no fim; cada valor é conferido antes de usar.
        unsafe {
            let list = CGWindowListCopyWindowInfo(LIST_ON_SCREEN, 0);
            if list.is_null() {
                return Vec::new();
            }
            let array = list as Object;
            let count: usize = msg_send![array, count];
            let mut out = Vec::new();
            for i in 0..count {
                let info: Object = msg_send![array, objectAtIndex: i];
                // A camada 0 é a das janelas comuns (as outras: a barra de menus, o Dock, os avisos).
                if number(value(info, "kCGWindowLayer")) != Some(0) {
                    continue;
                }
                let pid = number(value(info, "kCGWindowOwnerPID")).unwrap_or(0);
                if pid == me {
                    continue;
                }
                let alpha: f64 = {
                    let a = value(info, "kCGWindowAlpha");
                    if a.is_null() { 1.0 } else { msg_send![a, doubleValue] }
                };
                if alpha <= 0.0 {
                    continue;
                }
                let mut rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0));
                let bounds = value(info, "kCGWindowBounds");
                if bounds.is_null() || !CGRectMakeWithDictionaryRepresentation(bounds as CFTypeRef, &mut rect) || rect.size.width < 2.0 || rect.size.height < 2.0 {
                    continue;
                }
                let scale = scale_at(NSPoint::new(rect.origin.x + rect.size.width / 2.0, rect.origin.y + rect.size.height / 2.0));
                out.push(SystemWindow {
                    id: number(value(info, "kCGWindowNumber")).unwrap_or(0) as u64,
                    title: string(value(info, "kCGWindowName")),
                    process: string(value(info, "kCGWindowOwnerName")),
                    process_id: pid as u32,
                    class: String::new(),
                    x: (rect.origin.x * scale).round() as i32,
                    y: (rect.origin.y * scale).round() as i32,
                    width: (rect.size.width * scale).round() as u32,
                    height: (rect.size.height * scale).round() as u32,
                    client_x: 0,
                    client_y: 0,
                    client_width: 0,
                    client_height: 0,
                    minimized: false,
                });
            }
            CFRelease(list);
            out
        }
    })
}

/// Os pixels RGBA (sem pré-multiplicar) de um `CGImage`, reduzido para no máximo `max_width` de
/// largura (0: inteiro).
///
/// # Safety
/// `image` é um `CGImage` válido.
unsafe fn image_rgba(image: CFTypeRef, max_width: u32) -> Option<Image> {
    // SAFETY: o contrato; o contexto desenha na memória do vetor, que vive até o fim.
    unsafe {
        let (width, height) = (CGImageGetWidth(image) as u32, CGImageGetHeight(image) as u32);
        if width == 0 || height == 0 {
            return None;
        }
        let (w, h) = crate::desktop::scaled(width, height, max_width);
        let mut rgba = vec![0u8; w as usize * h as usize * 4];
        let space = CGColorSpaceCreateDeviceRGB();
        let context = CGBitmapContextCreate(rgba.as_mut_ptr().cast(), w as usize, h as usize, 8, w as usize * 4, space, BITMAP_RGBA);
        CGColorSpaceRelease(space);
        if context.is_null() {
            return None;
        }
        CGContextSetInterpolationQuality(context, 3);
        CGContextDrawImage(context, NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(f64::from(w), f64::from(h))), image);
        CGContextRelease(context);
        unpremultiply(&mut rgba);
        Some(Image::rgba(w, h, rgba))
    }
}

/// Tira a pré-multiplicação do alfa (o contexto do Core Graphics só desenha pré-multiplicado).
fn unpremultiply(rgba: &mut [u8]) {
    for p in rgba.as_chunks_mut::<4>().0 {
        let a = u32::from(p[3]);
        if a != 0 && a != 255 {
            for c in &mut p[..3] {
                *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
}

/// A imagem da janela `id` (sem a sombra), reduzida para no máximo `max_width` de largura. Sem
/// a permissão de gravação da tela, erro (o sistema pergunta uma vez). O
/// `CGWindowListCreateImage` saiu do SDK do macOS 15 em favor do ScreenCaptureKit, mas segue no
/// sistema: chamado pelo nome, ele continua valendo (a trocar quando o sistema o tirar).
pub(crate) fn capture_window(id: u64, max_width: u32) -> Result<Image, String> {
    let failed = || aylis_core::messages::t("A captura da tela não deu certo.");
    // SAFETY: a permissão e a imagem do sistema; a imagem é nossa (o "Create") e liberada.
    unsafe {
        if !CGPreflightScreenCaptureAccess() {
            let _ = CGRequestScreenCaptureAccess();
            return Err(aylis_core::messages::t("O macOS pede a permissão de gravação da tela para este app (Ajustes do Sistema → Privacidade e Segurança)."));
        }
        if id == 0 || id > u64::from(u32::MAX) {
            return Err(failed());
        }
        let image = CGWindowListCreateImage(CGRectNull, LIST_INCLUDING_WINDOW, id as u32, IMAGE_IGNORE_FRAMING);
        if image.is_null() {
            return Err(failed());
        }
        let out = image_rgba(image, max_width);
        CGImageRelease(image);
        out.ok_or_else(failed)
    }
}

// ---------------------------------------------------------------------------
// O cursor do sistema

/// O `NSCursor` público da forma (os que o AppKit não tem: `None`).
fn cursor_selector(shape: CursorShape) -> Option<&'static str> {
    Some(match shape {
        CursorShape::Default => "arrowCursor",
        CursorShape::Pointer => "pointingHandCursor",
        CursorShape::Text => "IBeamCursor",
        CursorShape::Crosshair => "crosshairCursor",
        CursorShape::NotAllowed => "operationNotAllowedCursor",
        CursorShape::ResizeHorizontal => "resizeLeftRightCursor",
        CursorShape::ResizeVertical => "resizeUpDownCursor",
        CursorShape::Grab | CursorShape::Move => "openHandCursor",
        CursorShape::Grabbing => "closedHandCursor",
        CursorShape::Wait | CursorShape::ResizeNeSw | CursorShape::ResizeNwSe | CursorShape::None | CursorShape::Progress | CursorShape::Help | CursorShape::Pen => return None,
    })
}

/// A imagem do cursor do sistema da forma, num quadrado de `size` pixels (a imagem inteira
/// dentro, no canto de cima à esquerda), com o ponto de clique na mesma escala. Precisa do
/// `NSApplication` (o do winit, no app): sem ele o AppKit dá os cursores nulos.
pub(crate) fn cursor_image(shape: CursorShape, size: u32) -> Option<SystemCursorImage> {
    let selector = objc2::runtime::Sel::register(cursor_selector(shape)?);
    let side = size.clamp(8, 256);
    autoreleasepool(|_| {
        // SAFETY: métodos de classe do `NSCursor` sem argumentos (conferido com o
        // `respondsToSelector:`); a imagem e o `CGImage` são do sistema (sem dono nosso); o
        // contexto desenha na memória do vetor.
        unsafe {
            let class = AnyClass::get("NSCursor")?;
            let responds: bool = msg_send![class, respondsToSelector: selector];
            if !responds {
                return None;
            }
            let cursor: Object = msg_send![class, performSelector: selector];
            if cursor.is_null() {
                return None;
            }
            let image: Object = msg_send![cursor, image];
            if image.is_null() {
                return None;
            }
            let hot: NSPoint = msg_send![cursor, hotSpot];
            let points: NSSize = msg_send![image, size];
            if points.width <= 0.0 || points.height <= 0.0 {
                return None;
            }
            let mut proposed = NSRect::new(NSPoint::new(0.0, 0.0), points);
            let cg: *const CGImage = msg_send![image, CGImageForProposedRect: &mut proposed, context: NIL, hints: NIL];
            if cg.is_null() {
                return None;
            }
            let scale = f64::from(side) / points.width.max(points.height);
            let (w, h) = ((points.width * scale).round(), (points.height * scale).round());
            let mut rgba = vec![0u8; side as usize * side as usize * 4];
            let space = CGColorSpaceCreateDeviceRGB();
            let context = CGBitmapContextCreate(rgba.as_mut_ptr().cast(), side as usize, side as usize, 8, side as usize * 4, space, BITMAP_RGBA);
            CGColorSpaceRelease(space);
            if context.is_null() {
                return None;
            }
            CGContextSetInterpolationQuality(context, 3);
            // A origem do contexto é embaixo; a primeira linha da memória é a de cima.
            CGContextDrawImage(context, NSRect::new(NSPoint::new(0.0, f64::from(side) - h), NSSize::new(w, h)), cg.cast());
            CGContextRelease(context);
            unpremultiply(&mut rgba);
            // O `hotSpot` conta de cima à esquerda, em pontos da imagem.
            let hot_x = ((hot.x * scale).round() as u32).min(side - 1);
            let hot_y = ((hot.y * scale).round() as u32).min(side - 1);
            Some(SystemCursorImage { width: side, height: side, hot_x, hot_y, rgba })
        }
    })
}

// ---------------------------------------------------------------------------
// O estado da sessão, o desligamento, os aparelhos e os monitores

/// O último estado da sessão: bloqueada e conectada.
static SESSION: Mutex<Option<(bool, bool)>> = Mutex::new(None);

/// A sessão agora: o `CGSessionCopyCurrentDictionary` (bloqueada pelo
/// `CGSSessionScreenIsLocked`, conectada pelo `kCGSSessionOnConsoleKey`), ou o último aviso.
pub(crate) fn session_state() -> Option<(bool, bool)> {
    if let Some(state) = *SESSION.lock().unwrap_or_else(|e| e.into_inner()) {
        return Some(state);
    }
    read_session()
}

fn read_session() -> Option<(bool, bool)> {
    autoreleasepool(|_| {
        // SAFETY: o dicionário é nosso (o "Copy") e liberado; os valores são `NSNumber` ou nulos.
        unsafe {
            let dict = CGSessionCopyCurrentDictionary();
            if dict.is_null() {
                return None;
            }
            let info = dict as Object;
            let locked = number(value(info, "CGSSessionScreenIsLocked")).is_some_and(|v| v != 0);
            let console = number(value(info, "kCGSSessionOnConsoleKey")).is_none_or(|v| v != 0);
            CFRelease(dict);
            Some((locked, console))
        }
    })
}

/// Anota o estado e o leva ao `Ui` (só quando muda).
fn publish(poster: &Poster, change: impl FnOnce((bool, bool)) -> (bool, bool)) {
    let mut slot = SESSION.lock().unwrap_or_else(|e| e.into_inner());
    let before = slot.or_else(read_session).unwrap_or((false, true));
    let after = change(before);
    if *slot != Some(after) {
        *slot = Some(after);
        poster.post(move |ui| ui.set_system_session(after.0, after.1));
    }
}

/// Observa `name` no centro de avisos `center` (o bloco vale enquanto o app existir).
///
/// # Safety
/// `center` é um `NSNotificationCenter` válido; chamado na thread principal.
unsafe fn observe(center: Object, name: &str, action: impl Fn() + 'static) {
    let block = RcBlock::new(move |_note: Object| action());
    let name = ns(name);
    // SAFETY: o contrato; o centro copia o bloco e guarda o observador.
    unsafe {
        let _: Object = msg_send![center, addObserverForName: &*name, object: NIL, queue: NIL, usingBlock: &*block];
    }
    std::mem::forget(block);
}

/// Liga os avisos do sistema (ao abrir o app, na thread principal): a sessão, o desligamento,
/// os monitores e os aparelhos. `devices` é chamado a cada aparelho que entra ou sai;
/// `monitors`, a cada mudança dos monitores. Devolve se os aparelhos são avisados.
pub(crate) fn watch(poster: Poster, devices: fn(), monitors: fn()) -> bool {
    static STARTED: std::sync::Once = std::sync::Once::new();
    let mut notified = false;
    STARTED.call_once(|| {
        // SAFETY: os centros de avisos do sistema (o `NSWorkspace` existe em todo app do AppKit),
        // na thread principal.
        unsafe {
            let distributed: Object = msg_send![class!(NSDistributedNotificationCenter), defaultCenter];
            let workspace: Object = msg_send![class!(NSWorkspace), sharedWorkspace];
            let shared: Object = if workspace.is_null() { NIL } else { msg_send![workspace, notificationCenter] };
            let local: Object = msg_send![class!(NSNotificationCenter), defaultCenter];
            if !distributed.is_null() {
                let p = poster.clone();
                observe(distributed, "com.apple.screenIsLocked", move || publish(&p, |(_, c)| (true, c)));
                let p = poster.clone();
                observe(distributed, "com.apple.screenIsUnlocked", move || publish(&p, |(_, c)| (false, c)));
            }
            if !shared.is_null() {
                let p = poster.clone();
                observe(shared, "NSWorkspaceSessionDidResignActiveNotification", move || publish(&p, |(l, _)| (l, false)));
                let p = poster.clone();
                observe(shared, "NSWorkspaceSessionDidBecomeActiveNotification", move || publish(&p, |(l, _)| (l, true)));
                // O desligamento, o reinício e o sair da conta: o `on_session_end` antes de o
                // sistema fechar os apps.
                let p = poster.clone();
                observe(shared, "NSWorkspaceWillPowerOffNotification", move || p.post(|ui| ui.session_end()));
            }
            if !local.is_null() {
                observe(local, "NSApplicationDidChangeScreenParametersNotification", monitors);
            }
            notified = watch_usb(devices) | watch_audio(devices);
        }
        if let Some(state) = read_session() {
            *SESSION.lock().unwrap_or_else(|e| e.into_inner()) = Some(state);
        }
    });
    notified
}

/// A função a chamar nos avisos do IOKit e do Core Audio (uma só no processo).
static DEVICES: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();

/// Esvazia o iterador do IOKit (o que o arma de novo).
///
/// # Safety
/// `iterator` é um iterador do IOKit válido.
unsafe fn drain(iterator: u32) -> bool {
    let mut any = false;
    loop {
        // SAFETY: o contrato; cada objeto devolvido é solto.
        let object = unsafe { IOIteratorNext(iterator) };
        if object == 0 {
            return any;
        }
        any = true;
        // SAFETY: o objeto que o iterador acabou de dar.
        unsafe { IOObjectRelease(object) };
    }
}

unsafe extern "C" fn usb_changed(_refcon: *mut c_void, iterator: u32) {
    // SAFETY: o IOKit passa o iterador da notificação.
    if unsafe { drain(iterator) }
        && let Some(devices) = DEVICES.get()
    {
        devices();
    }
}

/// Os aparelhos USB que entram e saem (`IOUSBHostDevice`), pelo laço da thread principal.
///
/// # Safety
/// Chamado na thread principal (o laço dela recebe os avisos).
unsafe fn watch_usb(devices: fn()) -> bool {
    let _ = DEVICES.set(devices);
    // SAFETY: o contrato; cada `IOServiceMatching` é consumido pela sua notificação; os
    // iteradores ficam armados enquanto o app existir (esvaziados uma vez).
    unsafe {
        let port = IONotificationPortCreate(0);
        if port.is_null() {
            return false;
        }
        CFRunLoopAddSource(CFRunLoopGetMain(), IONotificationPortGetRunLoopSource(port), kCFRunLoopDefaultMode);
        let mut ok = false;
        for kind in [c"IOServiceFirstMatch", c"IOServiceTerminate"] {
            let matching = IOServiceMatching(c"IOUSBHostDevice".as_ptr());
            let mut iterator = 0u32;
            if IOServiceAddMatchingNotification(port, kind.as_ptr(), matching, usb_changed, std::ptr::null_mut(), &mut iterator) == 0 {
                // Os que já estavam: só arma.
                let _ = drain(iterator);
                ok = true;
            }
        }
        ok
    }
}

unsafe extern "C" fn audio_changed(_object: u32, _count: u32, _addresses: *const AudioAddress, _data: *mut c_void) -> i32 {
    if let Some(devices) = DEVICES.get() {
        devices();
    }
    0
}

/// A lista de aparelhos de som do Core Audio (`kAudioHardwarePropertyDevices`): os fones e as
/// caixas Bluetooth, que não passam pelo USB. E a troca da saída e da entrada padrão.
///
/// # Safety
/// Chamado uma vez, na abertura.
unsafe fn watch_audio(devices: fn()) -> bool {
    let _ = DEVICES.set(devices);
    // No escopo global ('glob'), elemento principal (0), no objeto do sistema (1).
    let listen = |selector: &[u8; 4]| {
        let address = AudioAddress { selector: u32::from_be_bytes(*selector), scope: u32::from_be_bytes(*b"glob"), element: 0 };
        // SAFETY: o endereço vive durante a chamada (o Core Audio copia); o ouvinte vale enquanto
        // o app existir.
        unsafe { AudioObjectAddPropertyListener(1, &address, audio_changed, std::ptr::null_mut()) == 0 }
    };
    // `kAudioHardwarePropertyDefaultOutputDevice` e `...DefaultInputDevice`.
    listen(b"dOut");
    listen(b"dIn ");
    listen(b"dev#")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_alpha_is_taken_out_of_the_pixels() {
        let mut px = [64, 32, 0, 128, 10, 20, 30, 255, 0, 0, 0, 0];
        unpremultiply(&mut px);
        assert_eq!(&px[..4], &[128, 64, 0, 128]);
        assert_eq!(&px[4..8], &[10, 20, 30, 255], "o opaco fica igual");
        assert_eq!(&px[8..], &[0, 0, 0, 0]);
    }

    #[test]
    fn the_shapes_without_a_public_cursor_have_none() {
        assert_eq!(cursor_selector(CursorShape::Default), Some("arrowCursor"));
        assert_eq!(cursor_selector(CursorShape::Wait), None);
        assert_eq!(cursor_selector(CursorShape::None), None);
    }

    /// Na VM do macOS: a lista tem janelas de outros programas (o Finder), um cursor sai com
    /// pixels e o estado da sessão vem.
    #[test]
    #[ignore = "precisa do macOS com sessão gráfica (a VM do macOS)"]
    fn the_windows_the_cursor_and_the_session_of_the_mac() {
        // Os cursores do AppKit (`arrowCursor`...) vêm nulos sem o `NSApplication`, que no app o
        // winit cria; aqui o teste cria (no app, criar antes do winit trocaria a classe dele).
        // SAFETY: método de classe sem argumentos, na thread do teste (a principal do cargo
        // test com um teste só).
        let _app: Object = unsafe { msg_send![class!(NSApplication), sharedApplication] };
        let windows = system_windows();
        assert!(windows.iter().all(|w| w.width > 0 && w.height > 0));
        let arrow = cursor_image(CursorShape::Default, 32).expect("a seta");
        assert_eq!((arrow.width, arrow.height), (32, 32));
        assert!(arrow.rgba.chunks_exact(4).any(|p| p[3] > 0), "a seta tem pixels");
        assert!(read_session().is_some(), "o estado da sessão");
        let titled = windows.iter().filter(|w| !w.title.is_empty()).count();
        println!("{} janelas de outros programas ({titled} com título; sem a permissão de gravação da tela, os títulos vêm vazios); sessão: {:?}", windows.len(), read_session());
        if let Some(first) = windows.first() {
            let shot = capture_window(first.id, 256);
            println!("a captura de \"{}\" ({}): {:?}", first.title, first.process, shot.as_ref().map(|i| i.known_size()));
        }
    }
}
