//! Os eventos do Quartz (`CGEventPost`). O app precisa da permissão de Acessibilidade: sem ela, o
//! sistema descarta os eventos em silêncio, então o `open` confere e pede.

use std::ffi::c_void;
use std::time::{Duration, Instant};

use aylis_core::input_simulation::SimulatedInput;
use aylis_core::{KeyCode, PointerButton};
use objc2_foundation::NSPoint;
use winit::keyboard::PhysicalKey;
use winit::platform::scancode::PhysicalKeyExtScancode;

type Ref = *mut c_void;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrustedWithOptions(options: *const c_void) -> bool;
    static kAXTrustedCheckOptionPrompt: *const c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: *const c_void);
    fn CFDictionaryCreate(allocator: *const c_void, keys: *const *const c_void, values: *const *const c_void, count: isize, key_calls: *const c_void, value_calls: *const c_void) -> Ref;
    static kCFBooleanTrue: *const c_void;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceCreate(state: i32) -> Ref;
    fn CGEventCreate(source: Ref) -> Ref;
    fn CGEventGetLocation(event: Ref) -> NSPoint;
    fn CGEventCreateMouseEvent(source: Ref, kind: u32, at: NSPoint, button: u32) -> Ref;
    fn CGEventCreateScrollWheelEvent2(source: Ref, units: u32, count: u32, wheel1: i32, wheel2: i32, wheel3: i32) -> Ref;
    fn CGEventCreateKeyboardEvent(source: Ref, key: u16, down: bool) -> Ref;
    fn CGEventKeyboardSetUnicodeString(event: Ref, length: usize, text: *const u16);
    fn CGEventSetFlags(event: Ref, flags: u64);
    fn CGEventSetIntegerValueField(event: Ref, field: u32, value: i64);
    fn CGEventPost(tap: u32, event: Ref);
}

/// `kCGHIDEventTap`: entra como se viesse do aparelho.
const HID_TAP: u32 = 0;
/// `kCGEventSourceStateHIDSystemState`.
const HID_STATE: i32 = 1;
/// `kCGMouseEventClickState`, `kCGMouseEventButtonNumber`.
const CLICK_STATE: u32 = 1;
/// `kCGScrollEventUnitLine`.
const LINES: u32 = 1;
/// O tempo e a distância de um duplo clique.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);
const DOUBLE_CLICK_DISTANCE: f64 = 4.0;

pub(super) struct System {
    source: Ref,
    /// Os botões apertados, para o movimento virar arrasto.
    buttons: Vec<PointerButton>,
    flags: u64,
    last_click: Option<(PointerButton, Instant, NSPoint, i64)>,
    wheel: super::WheelSteps,
}

impl Drop for System {
    fn drop(&mut self) {
        // SAFETY: criada no `open` e solta uma vez.
        unsafe { CFRelease(self.source) };
    }
}

impl super::Backend for System {
    fn open() -> Result<Self, String> {
        // SAFETY: o dicionário tem uma chave e um valor do sistema e é solto aqui.
        let trusted = unsafe {
            let (keys, values) = ([kAXTrustedCheckOptionPrompt], [kCFBooleanTrue]);
            let options = CFDictionaryCreate(std::ptr::null(), keys.as_ptr(), values.as_ptr(), 1, &raw const kCFTypeDictionaryKeyCallBacks, &raw const kCFTypeDictionaryValueCallBacks);
            let trusted = AXIsProcessTrustedWithOptions(options);
            if !options.is_null() {
                CFRelease(options);
            }
            trusted
        };
        if !trusted {
            return Err(aylis_core::messages::t("Permita o app em Ajustes do Sistema → Privacidade e Segurança → Acessibilidade para ele usar o teclado e o mouse, e tente de novo."));
        }
        // SAFETY: a fonte é conferida e solta no `drop`.
        let source = unsafe { CGEventSourceCreate(HID_STATE) };
        if source.is_null() {
            return Err(aylis_core::messages::t("O teclado e o mouse não podem ser simulados neste sistema."));
        }
        Ok(System { source, buttons: Vec::new(), flags: 0, last_click: None, wheel: Default::default() })
    }

    fn send(&mut self, events: &[SimulatedInput]) -> Result<(), String> {
        let mut result = Ok(());
        for event in events {
            if let Err(e) = self.one(event) {
                result = Err(e);
            }
        }
        result
    }
}

impl System {
    /// Manda um evento com os modificadores de agora e o solta.
    fn post(&self, event: Ref) {
        if event.is_null() {
            return;
        }
        // SAFETY: o evento acabou de ser criado e é solto aqui.
        unsafe {
            CGEventSetFlags(event, self.flags);
            CGEventPost(HID_TAP, event);
            CFRelease(event);
        }
    }

    fn key(&mut self, native: u32, code: KeyCode, down: bool) {
        let flag = modifier(code);
        if down { self.flags |= flag } else { self.flags &= !flag }
        // SAFETY: a fonte está viva.
        self.post(unsafe { CGEventCreateKeyboardEvent(self.source, native as u16, down) });
    }

    fn position(&self) -> NSPoint {
        // SAFETY: o evento vazio traz a posição do mouse e é solto aqui.
        unsafe {
            let event = CGEventCreate(self.source);
            if event.is_null() {
                return NSPoint::new(0.0, 0.0);
            }
            let at = CGEventGetLocation(event);
            CFRelease(event);
            at
        }
    }

    fn move_to(&self, at: NSPoint) {
        // `kCGEventMouseMoved` ou o arrasto do botão apertado (6, 7 e 27).
        let (kind, button) = match self.buttons.last() {
            None => (5, 0),
            Some(PointerButton::Primary) => (6, 0),
            Some(PointerButton::Secondary) => (7, 1),
            Some(b) => (27, number(*b)),
        };
        // SAFETY: a fonte está viva.
        self.post(unsafe { CGEventCreateMouseEvent(self.source, kind, at, button) });
    }

    fn one(&mut self, event: &SimulatedInput) -> Result<(), String> {
        match event {
            SimulatedInput::Move { x, y } => self.move_to(NSPoint::new(f64::from(*x), f64::from(*y))),
            SimulatedInput::MoveBy { dx, dy } => {
                let at = self.position();
                self.move_to(NSPoint::new(at.x + f64::from(*dx), at.y + f64::from(*dy)));
            }
            SimulatedInput::Button { button, down } => self.button(*button, *down),
            SimulatedInput::Wheel { x, y } => {
                // Positivo é para cima e para a esquerda.
                let (sx, sy) = self.wheel.add(*x, *y);
                if (sx, sy) != (0, 0) {
                    // SAFETY: a fonte está viva; são dois eixos.
                    self.post(unsafe { CGEventCreateScrollWheelEvent2(self.source, LINES, 2, -sy, -sx, 0) });
                }
            }
            SimulatedInput::Key { code, down } => {
                let native = super::native_code(*code).ok_or_else(|| super::unknown_key(*code))?;
                self.key(native, *code, *down);
            }
            SimulatedInput::NativeKey { code, down } => self.key(*code, crate::input::code(PhysicalKey::from_scancode(*code)), *down),
            SimulatedInput::Text(text) => {
                for c in text.chars() {
                    // O Return e o Tab como tecla; o resto, pelo texto, sem os modificadores.
                    let key = match c {
                        '\r' => continue,
                        '\n' => 0x24,
                        '\t' => 0x30,
                        _ => 0,
                    };
                    let mut units = [0u16; 2];
                    let units = c.encode_utf16(&mut units);
                    for down in [true, false] {
                        // SAFETY: a fonte está viva; o texto tem o tamanho dito.
                        unsafe {
                            let event = CGEventCreateKeyboardEvent(self.source, key, down);
                            if !event.is_null() && key == 0 {
                                CGEventKeyboardSetUnicodeString(event, units.len(), units.as_ptr());
                            }
                            self.post(event);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn button(&mut self, button: PointerButton, down: bool) {
        let at = self.position();
        self.buttons.retain(|b| *b != button);
        if down {
            self.buttons.push(button);
            // O macOS não conta os cliques sozinho: o segundo perto e logo depois é o duplo.
            let count = match self.last_click {
                Some((b, when, p, n)) if b == button && when.elapsed() < DOUBLE_CLICK && (p.x - at.x).abs() + (p.y - at.y).abs() < DOUBLE_CLICK_DISTANCE => n + 1,
                _ => 1,
            };
            self.last_click = Some((button, Instant::now(), at, count));
        }
        let kind = match (button, down) {
            (PointerButton::Primary, true) => 1,
            (PointerButton::Primary, false) => 2,
            (PointerButton::Secondary, true) => 3,
            (PointerButton::Secondary, false) => 4,
            (_, true) => 25,
            (_, false) => 26,
        };
        // SAFETY: a fonte está viva; o evento é conferido e solto no `post`.
        unsafe {
            let event = CGEventCreateMouseEvent(self.source, kind, at, number(button));
            if !event.is_null() {
                CGEventSetIntegerValueField(event, CLICK_STATE, self.last_click.map_or(1, |c| c.3));
            }
            self.post(event);
        }
    }
}

fn number(button: PointerButton) -> u32 {
    match button {
        PointerButton::Primary => 0,
        PointerButton::Secondary => 1,
        PointerButton::Middle => 2,
        PointerButton::Back => 3,
        PointerButton::Forward => 4,
    }
}

/// O bit de um modificador nos `CGEventFlags`.
fn modifier(code: KeyCode) -> u64 {
    match code {
        KeyCode::ShiftLeft | KeyCode::ShiftRight => 1 << 17,
        KeyCode::ControlLeft | KeyCode::ControlRight => 1 << 18,
        KeyCode::AltLeft | KeyCode::AltRight => 1 << 19,
        KeyCode::MetaLeft | KeyCode::MetaRight => 1 << 20,
        _ => 0,
    }
}
