//! iOS: o gerenciador de senhas nos campos do Aylis (o `content_type` do `Edit`).
//!
//! O sistema só oferece a senha a um `UITextField` (ou outra vista de texto dele). Cada campo ganha
//! um por cima, transparente e sem toque: ele recebe o teclado e a senha oferecida, e quem guarda o
//! texto continua sendo o `Edit`. O usuário e a senha ficam juntos na tela, para o sistema os tratar
//! como um par.

use std::cell::RefCell;

use aylis_core::autofill::{AutofillField, AutofillService, AutofillState, ContentType};
use objc2::declare::ClassBuilder;
use objc2::runtime::{AnyClass, AnyObject, Bool, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::{CGPoint, CGRect, CGSize, NSRange, NSString};

type Object = *mut AnyObject;
const NIL: Object = std::ptr::null_mut();

/// O que o campo do sistema mandou.
pub(crate) enum Edit {
    /// Troca o trecho (em caracteres) por `text`.
    Replace { number: i32, start: usize, end: usize, text: String },
    /// O cursor ou a seleção (as setas do teclado físico).
    Select { number: i32, start: usize, end: usize },
    Enter,
}

struct Native {
    view: Object,
    number: i32,
    /// O texto e a seleção que o campo do sistema tem.
    text: String,
    selection: (usize, usize),
}

#[derive(Default)]
struct Fields {
    list: Vec<Native>,
    focused: Option<i32>,
    queue: Vec<Edit>,
    wake: Option<Box<dyn Fn()>>,
}

thread_local! {
    /// Só na thread principal, como tudo do UIKit.
    static FIELDS: RefCell<Fields> = RefCell::new(Fields::default());
}

/// O campo com o foco é do sistema: o teclado é dele, e não da vista do winit.
pub(crate) fn has_keyboard() -> bool {
    FIELDS.with(|f| f.borrow().focused.is_some())
}

pub(crate) fn take() -> Vec<Edit> {
    FIELDS.with(|f| std::mem::take(&mut f.borrow_mut().queue))
}

/// Fecha o teclado, se ele é de um destes campos.
pub(crate) fn resign() {
    for view in views() {
        // SAFETY: a vista está na lista, que a retém.
        let _: Bool = unsafe { msg_send![view, resignFirstResponder] };
    }
}

fn views() -> Vec<Object> {
    FIELDS.with(|f| f.borrow().list.iter().map(|n| n.view).collect())
}

fn send(edit: Edit) {
    FIELDS.with(|f| {
        let mut f = f.borrow_mut();
        f.queue.push(edit);
        if let Some(wake) = &f.wake {
            wake();
        }
    });
}

/// A posição em caracteres de uma em UTF-16 (as contas do UIKit), e o contrário.
fn chars_at(text: &str, utf16: usize) -> usize {
    let mut units = 0;
    text.chars().take_while(|c| {
        units += c.len_utf16();
        units <= utf16
    })
    .count()
}

fn utf16_at(text: &str, chars: usize) -> usize {
    text.chars().take(chars).map(char::len_utf16).sum()
}

fn string_of(object: Object) -> String {
    if object.is_null() {
        return String::new();
    }
    // SAFETY: um `NSString` do UIKit, vivo durante a leitura.
    unsafe { (*object.cast::<NSString>()).to_string() }
}

/// O sistema quer trocar `range` do campo: o texto novo entra aqui na hora, e o pedido vai ao `Edit`,
/// que decide (a máscara, o limite) e devolve o que ficou. A resposta é sempre não: o texto já mudou.
extern "C" fn should_change(_this: &AnyObject, _cmd: Sel, view: Object, range: NSRange, text: Object) -> Bool {
    let text = string_of(text);
    let edit = FIELDS.with(|f| {
        let mut f = f.borrow_mut();
        let n = f.list.iter_mut().find(|n| n.view == view)?;
        let (start, end) = (chars_at(&n.text, range.location), chars_at(&n.text, range.location + range.length));
        let bytes = |at: usize| n.text.char_indices().nth(at).map_or(n.text.len(), |(i, _)| i);
        let (from, to) = (bytes(start), bytes(end));
        n.text.replace_range(from..to, &text);
        let caret = start + text.chars().count();
        n.selection = (caret, caret);
        Some((Edit::Replace { number: n.number, start, end, text: text.clone() }, n.text.clone(), caret))
    });
    if let Some((edit, whole, caret)) = edit {
        put(view, &whole, (caret, caret));
        send(edit);
    }
    Bool::NO
}

extern "C" fn should_return(_this: &AnyObject, _cmd: Sel, _view: Object) -> Bool {
    send(Edit::Enter);
    Bool::NO
}

extern "C" fn selection_changed(_this: &AnyObject, _cmd: Sel, view: Object) {
    // SAFETY: chamadas ao `UITextField` vivo que avisou.
    let (from, to): (isize, isize) = unsafe {
        let range: Object = msg_send![view, selectedTextRange];
        if range.is_null() {
            return;
        }
        let first: Object = msg_send![view, beginningOfDocument];
        let start: Object = msg_send![range, start];
        let end: Object = msg_send![range, end];
        (msg_send![view, offsetFromPosition: first, toPosition: start], msg_send![view, offsetFromPosition: first, toPosition: end])
    };
    // A mudança que o próprio Aylis fez chega com a lista emprestada ou já igual: não volta.
    let edit = FIELDS.with(|f| {
        let mut f = f.try_borrow_mut().ok()?;
        let focused = f.focused;
        let n = f.list.iter_mut().find(|n| n.view == view && Some(n.number) == focused)?;
        let now = (chars_at(&n.text, from.max(0) as usize), chars_at(&n.text, to.max(0) as usize));
        (now != n.selection).then(|| {
            n.selection = now;
            Edit::Select { number: n.number, start: now.0, end: now.1 }
        })
    });
    if let Some(edit) = edit {
        send(edit);
    }
}

/// Põe o texto e a seleção no campo do sistema.
fn put(view: Object, text: &str, selection: (usize, usize)) {
    let (from, to) = (utf16_at(text, selection.0) as isize, utf16_at(text, selection.1) as isize);
    let text = NSString::from_str(text);
    // SAFETY: na thread principal, com a vista viva; as posições nulas (fora do texto) são conferidas.
    unsafe {
        let current: Object = msg_send![view, text];
        if string_of(current) != text.to_string() {
            let _: () = msg_send![view, setText: &*text];
        }
        let first: Object = msg_send![view, beginningOfDocument];
        let start: Object = msg_send![view, positionFromPosition: first, offset: from];
        let end: Object = msg_send![view, positionFromPosition: first, offset: to];
        if !start.is_null() && !end.is_null() {
            let range: Object = msg_send![view, textRangeFromPosition: start, toPosition: end];
            let _: () = msg_send![view, setSelectedTextRange: range];
        }
    }
}

/// Quem responde pelos campos (um só, para sempre).
fn delegate() -> Object {
    thread_local! {
        static DELEGATE: std::cell::Cell<Object> = const { std::cell::Cell::new(std::ptr::null_mut()) };
    }
    DELEGATE.with(|d| {
        if d.get().is_null() {
            let name = "AylisAutofillDelegate";
            let class: &AnyClass = match AnyClass::get(name) {
                Some(c) => c,
                None => {
                    let Some(mut b) = ClassBuilder::new(name, class!(NSObject)) else { return NIL };
                    // SAFETY: as assinaturas são as do `UITextFieldDelegate`.
                    unsafe {
                        b.add_method(sel!(textField:shouldChangeCharactersInRange:replacementString:), should_change as extern "C" fn(_, _, _, _, _) -> _);
                        b.add_method(sel!(textFieldShouldReturn:), should_return as extern "C" fn(_, _, _) -> _);
                        b.add_method(sel!(textFieldDidChangeSelection:), selection_changed as extern "C" fn(_, _, _));
                    }
                    b.register()
                }
            };
            // SAFETY: `new` devolve uma referência, guardada enquanto o app existir.
            d.set(unsafe { msg_send![class, new] });
        }
        d.get()
    })
}

/// O valor do `textContentType` (os textos das constantes do UIKit).
fn content_type(content: ContentType) -> &'static str {
    match content {
        ContentType::Username => "username",
        ContentType::Password => "password",
        ContentType::NewPassword => "new-password",
        ContentType::OneTimeCode => "one-time-code",
        ContentType::None => "",
    }
}

fn create(parent: Object, f: &AutofillField, frame: CGRect) -> Object {
    // SAFETY: na thread principal; a vista-mãe retém a nova, e a referência do `alloc` fica com a
    // lista ([`FIELDS`]), que a solta ao tirar o campo.
    unsafe {
        let view: Object = msg_send![class!(UITextField), alloc];
        let view: Object = msg_send![view, initWithFrame: frame];
        if view.is_null() {
            return NIL;
        }
        let clear: Object = msg_send![class!(UIColor), clearColor];
        let kind = NSString::from_str(content_type(f.content));
        let _: () = msg_send![view, setTextContentType: &*kind];
        let _: () = msg_send![view, setSecureTextEntry: Bool::new(f.secret)];
        let _: () = msg_send![view, setTextColor: clear];
        let _: () = msg_send![view, setTintColor: clear];
        let _: () = msg_send![view, setBackgroundColor: clear];
        // Sem correção, maiúscula automática nem sublinhado (1: não; 0: nenhuma).
        let _: () = msg_send![view, setAutocorrectionType: 1isize];
        let _: () = msg_send![view, setSpellCheckingType: 1isize];
        let _: () = msg_send![view, setAutocapitalizationType: 0isize];
        // O toque é do `Edit`, embaixo.
        let _: () = msg_send![view, setUserInteractionEnabled: Bool::NO];
        let _: () = msg_send![view, setDelegate: delegate()];
        let _: () = msg_send![parent, addSubview: view];
        view
    }
}

fn remove(view: Object) {
    // SAFETY: a vista saiu da lista; esta é a última referência nossa.
    unsafe {
        let _: () = msg_send![view, setDelegate: NIL];
        let _: () = msg_send![view, removeFromSuperview];
        let _: () = msg_send![view, release];
    }
}

pub(crate) struct Autofill;

impl Autofill {
    pub(crate) fn new(wake: impl Fn() + 'static) -> Self {
        FIELDS.with(|f| f.borrow_mut().wake = Some(Box::new(wake)));
        Self
    }

    /// A vista do app, onde os campos ficam.
    fn parent() -> Object {
        // SAFETY: na thread principal.
        unsafe {
            let app: Object = msg_send![class!(UIApplication), sharedApplication];
            let window: Object = msg_send![app, keyWindow];
            if window.is_null() {
                return NIL;
            }
            let controller: Object = msg_send![window, rootViewController];
            if controller.is_null() { window } else { msg_send![controller, view] }
        }
    }
}

impl AutofillService for Autofill {
    fn update(&mut self, state: &AutofillState) {
        let parent = Self::parent();
        if parent.is_null() {
            return;
        }
        let zoom = crate::window_input::autofill_scale();
        // Os que saíram do form.
        let gone: Vec<Object> = FIELDS.with(|f| {
            let mut f = f.borrow_mut();
            let (keep, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut f.list).into_iter().partition(|n| state.fields.iter().any(|s| s.number == n.number));
            f.list = keep;
            gone.into_iter().map(|n| n.view).collect()
        });
        for view in gone {
            remove(view);
        }
        for s in &state.fields {
            let at = |v: f32| f64::from(v) * zoom;
            let frame = CGRect { origin: CGPoint { x: at(s.rect.x), y: at(s.rect.y) }, size: CGSize { width: at(s.rect.width), height: at(s.rect.height) } };
            let known = FIELDS.with(|f| f.borrow().list.iter().find(|n| n.number == s.number).map(|n| (n.view, n.text != s.text || n.selection != s.selection)));
            let (view, stale) = match known {
                Some(k) => k,
                None => {
                    let view = create(parent, s, frame);
                    if view.is_null() {
                        continue;
                    }
                    FIELDS.with(|f| f.borrow_mut().list.push(Native { view, number: s.number, text: String::new(), selection: (0, 0) }));
                    (view, true)
                }
            };
            // SAFETY: a vista está na lista, que a retém.
            let _: () = unsafe { msg_send![view, setFrame: frame] };
            if stale {
                FIELDS.with(|f| {
                    if let Some(n) = f.borrow_mut().list.iter_mut().find(|n| n.number == s.number) {
                        (n.text, n.selection) = (s.text.clone(), s.selection);
                    }
                });
                put(view, &s.text, s.selection);
            }
        }
        let first = FIELDS.with(|f| {
            let mut f = f.borrow_mut();
            f.focused = state.focused;
            f.list.iter().find(|n| Some(n.number) == state.focused).map(|n| n.view)
        });
        if let Some(view) = first {
            // SAFETY: a vista está na lista e na janela.
            unsafe {
                let is: Bool = msg_send![view, isFirstResponder];
                if !is.as_bool() {
                    let _: Bool = msg_send![view, becomeFirstResponder];
                }
            }
        }
    }

    /// Tirar os campos da tela com os valores é o que faz o sistema perguntar se guarda; vazios, ele
    /// não oferece nada.
    fn finish(&mut self, save: bool) {
        let list = FIELDS.with(|f| {
            let mut f = f.borrow_mut();
            f.focused = None;
            std::mem::take(&mut f.list)
        });
        for n in list {
            if !save {
                // SAFETY: a vista ainda é nossa.
                let _: () = unsafe { msg_send![n.view, setText: &*NSString::from_str("")] };
            }
            remove(n.view);
        }
    }
}
