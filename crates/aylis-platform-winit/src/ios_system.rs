//! iOS: abrir endereços (o `AppLink`, os links do `Markdown` e do `Label`) e o que o sistema
//! conta ao app: o claro ou o escuro, "Reduzir Movimento" e "Reduzir Transparência".
//!
//! O claro e o escuro vêm de uma vista sem tamanho, posta na janela do app: o UIKit chama o
//! `traitCollectionDidChange:` dela a cada troca. O resto vem pelas notificações da
//! acessibilidade; ao voltar para o app, tudo é relido.

use aylis_core::platform::{Appearance, LinkService};
use block2::RcBlock;
use objc2::declare::ClassBuilder;
use objc2::runtime::{AnyClass, AnyObject, Bool, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::{CGPoint, CGRect, CGSize, NSString};

type Object = *mut AnyObject;
const NIL: Object = std::ptr::null_mut();

#[link(name = "UIKit", kind = "framework")]
unsafe extern "C" {
    fn UIAccessibilityIsReduceMotionEnabled() -> Bool;
    fn UIAccessibilityIsReduceTransparencyEnabled() -> Bool;
}

// ---------------------------------------------------------------------------
// Links

pub(crate) struct IosLinks;

impl LinkService for IosLinks {
    fn open_url(&mut self, url: &str) -> Result<(), String> {
        let refused = || format!("{}: {url}", aylis_core::messages::t("nenhum app abre este endereço"));
        // SAFETY: na thread principal (a da tela); os objetos são do `autorelease` do laço, e o
        // `options` vazio e o `completionHandler` nulo são aceitos pelo método.
        unsafe {
            let text = NSString::from_str(url);
            let target: Object = msg_send![class!(NSURL), URLWithString: &*text];
            if target.is_null() {
                return Err(refused());
            }
            let scheme: Object = msg_send![target, scheme];
            if scheme.is_null() {
                return Err(refused());
            }
            let app: Object = msg_send![class!(UIApplication), sharedApplication];
            let options: Object = msg_send![class!(NSDictionary), dictionary];
            let done: *const block2::Block<dyn Fn(Bool)> = std::ptr::null();
            let _: () = msg_send![app, openURL: target, options: options, completionHandler: done];
        }
        Ok(())
    }

    /// Outro app, pelo endereço dele (`whatsapp://`).
    fn open_app(&mut self, app: &str) -> Result<(), String> {
        self.open_url(app)
    }
}

// ---------------------------------------------------------------------------
// O estado do sistema

/// O `UIUserInterfaceStyle`: 1 é claro, 2 é escuro (0: o sistema não diz).
fn style_of(traits: Object) -> Option<Appearance> {
    if traits.is_null() {
        return None;
    }
    // SAFETY: `traits` é um `UITraitCollection` vivo durante a chamada.
    let style: isize = unsafe { msg_send![traits, userInterfaceStyle] };
    match style {
        1 => Some(Appearance::Light),
        2 => Some(Appearance::Dark),
        _ => None,
    }
}

pub(crate) fn appearance() -> Option<Appearance> {
    // SAFETY: só lê as características da tela, na thread principal.
    unsafe {
        let screen: Object = msg_send![class!(UIScreen), mainScreen];
        if screen.is_null() { None } else { style_of(msg_send![screen, traitCollection]) }
    }
}

pub(crate) fn reduced_motion() -> bool {
    // SAFETY: a função não tem parâmetros e só lê a configuração.
    unsafe { UIAccessibilityIsReduceMotionEnabled() }.as_bool()
}

pub(crate) fn reduced_transparency() -> bool {
    // SAFETY: a função não tem parâmetros e só lê a configuração.
    unsafe { UIAccessibilityIsReduceTransparencyEnabled() }.as_bool()
}

extern "C" fn traits_changed(this: *mut AnyObject, _cmd: Sel, previous: Object) {
    // SAFETY: o UIKit chama com a vista viva; o método da classe mãe é chamado primeiro, como a
    // documentação pede.
    let now = unsafe {
        let _: () = msg_send![super(this, class!(UIView)), traitCollectionDidChange: previous];
        style_of(msg_send![this, traitCollection])
    };
    if let Some(a) = now {
        crate::system_events::appearance_changed(a);
    }
}

/// A classe da vista que ouve o claro e o escuro (registrada uma vez).
fn listener_class() -> Option<&'static AnyClass> {
    let name = "AylisAppearanceView";
    if let Some(class) = AnyClass::get(name) {
        return Some(class);
    }
    let mut b = ClassBuilder::new(name, class!(UIView))?;
    // SAFETY: a assinatura é a do método do `UIView`.
    unsafe { b.add_method(sel!(traitCollectionDidChange:), traits_changed as extern "C" fn(_, _, _)) };
    Some(b.register())
}

/// Põe a vista na janela do app (uma vez; a janela já existe quando o app fica ativo).
fn listen_to_the_window() {
    static PLACED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if PLACED.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    // SAFETY: na thread principal (a notificação do UIKit). A janela retém a vista.
    unsafe {
        let app: Object = msg_send![class!(UIApplication), sharedApplication];
        let window: Object = msg_send![app, keyWindow];
        let Some(class) = listener_class().filter(|_| !window.is_null()) else { return };
        let view: Object = msg_send![class, alloc];
        let frame = CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size: CGSize { width: 0.0, height: 0.0 } };
        let view: Object = msg_send![view, initWithFrame: frame];
        if view.is_null() {
            return;
        }
        let _: () = msg_send![view, setUserInteractionEnabled: Bool::NO];
        let _: () = msg_send![window, addSubview: view];
        let _: () = msg_send![view, release];
    }
    PLACED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Passa a ouvir o sistema (ao abrir o app).
pub(crate) fn watch() {
    for (name, active) in [
        ("UIApplicationDidBecomeActiveNotification", true),
        ("UIAccessibilityReduceMotionStatusDidChangeNotification", false),
        ("UIAccessibilityReduceTransparencyStatusDidChangeNotification", false),
    ] {
        let block = RcBlock::new(move |_note: Object| {
            if active {
                listen_to_the_window();
            }
            crate::system_events::settings_changed();
        });
        // SAFETY: o centro de notificações guarda uma cópia do bloco; o observador vale
        // enquanto o app existir.
        unsafe {
            let center: Object = msg_send![class!(NSNotificationCenter), defaultCenter];
            let name = NSString::from_str(name);
            let _: Object = msg_send![center, addObserverForName: &*name, object: NIL, queue: NIL, usingBlock: &*block];
        }
        std::mem::forget(block);
    }
}
