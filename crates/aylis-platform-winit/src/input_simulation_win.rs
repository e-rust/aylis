//! O `SendInput`: o mouse em coordenada absoluta da área de trabalho virtual (todos os monitores),
//! as teclas pelo scancode (seja qual for o layout) e o texto pelo `KEYEVENTF_UNICODE`.

use aylis_core::PointerButton;
use aylis_core::input_simulation::SimulatedInput;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, KEYEVENTF_UNICODE, MOUSE_EVENT_FLAGS,
    MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_NUMLOCK,
};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_SWAPBUTTON, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};

pub(super) struct System;

/// Um dente da roda (`WHEEL_DELTA`).
const WHEEL_DELTA: f32 = 120.0;
/// O Num Lock como o winit o dá.
const NUM_LOCK: u32 = 0xE045;

impl super::Backend for System {
    fn open() -> Result<Self, String> {
        Ok(System)
    }

    fn send(&mut self, events: &[SimulatedInput]) -> Result<(), String> {
        let mut result = Ok(());
        let mut inputs = Vec::new();
        for event in events {
            if let Err(e) = translate(event, &mut inputs) {
                result = Err(e);
            }
            // O `MoveBy` parte de onde o mouse está: o que veio antes tem de já ter entrado.
            if matches!(event, SimulatedInput::Move { .. } | SimulatedInput::MoveBy { .. }) {
                deliver(&mut inputs)?;
            }
        }
        deliver(&mut inputs)?;
        result
    }
}

/// Entrega ao Windows. Uma janela de um programa elevado, a do UAC e a tela de bloqueio recusam.
fn deliver(inputs: &mut Vec<INPUT>) -> Result<(), String> {
    if inputs.is_empty() {
        return Ok(());
    }
    // SAFETY: a lista é nossa e o tamanho dado é o do `INPUT`.
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) } as usize;
    let all = sent == inputs.len();
    inputs.clear();
    if all { Ok(()) } else { Err(aylis_core::messages::t("O Windows recusou o teclado e o mouse simulados: a janela em foco é de um programa aberto como administrador, ou a tela está bloqueada.")) }
}

fn translate(event: &SimulatedInput, out: &mut Vec<INPUT>) -> Result<(), String> {
    match event {
        SimulatedInput::Move { x, y } => out.push(move_to(*x, *y)),
        SimulatedInput::MoveBy { dx, dy } => {
            // O movimento relativo do `SendInput` passa pela aceleração do mouse: soma aqui.
            let mut at = windows::Win32::Foundation::POINT::default();
            // SAFETY: o ponto é nosso.
            unsafe { GetCursorPos(&mut at) }.map_err(|e| e.message())?;
            out.push(move_to(at.x + dx, at.y + dy));
        }
        SimulatedInput::Button { button, down } => {
            // SAFETY: só lê uma configuração. Com os botões trocados nas opções do Windows, o
            // `SendInput` leva o botão físico: troca de volta, para o principal ser o principal.
            let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
            let (flags, data) = button_flags(*button, *down, swapped);
            out.push(mouse(flags, 0, 0, data));
        }
        SimulatedInput::Wheel { x, y } => {
            // No Windows, positivo é para cima.
            if *y != 0.0 {
                out.push(mouse(MOUSEEVENTF_WHEEL, 0, 0, (-y * WHEEL_DELTA).round() as i32));
            }
            if *x != 0.0 {
                out.push(mouse(MOUSEEVENTF_HWHEEL, 0, 0, (x * WHEEL_DELTA).round() as i32));
            }
        }
        SimulatedInput::Key { code, down } => {
            let native = super::native_code(*code).ok_or_else(|| super::unknown_key(*code))?;
            out.push(key(native, *down));
        }
        SimulatedInput::NativeKey { code, down } => out.push(key(*code, *down)),
        SimulatedInput::Text(text) => {
            for c in text.chars() {
                // A quebra de linha e o Tab como tecla: em Unicode, muitos programas os ignoram.
                let native = match c {
                    '\r' => continue,
                    '\n' => Some(0x1C),
                    '\t' => Some(0x0F),
                    _ => None,
                };
                if let Some(native) = native {
                    out.extend([key(native, true), key(native, false)]);
                    continue;
                }
                // Fora do plano básico (um emoji), as duas metades descem e sobem juntas.
                let mut units = [0u16; 2];
                let units = c.encode_utf16(&mut units);
                out.extend(units.iter().map(|&u| keyboard(u, KEYEVENTF_UNICODE)));
                out.extend(units.iter().map(|&u| keyboard(u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)));
            }
        }
    }
    Ok(())
}

fn move_to(x: i32, y: i32) -> INPUT {
    // SAFETY: só lê as medidas da tela.
    let screen = unsafe { [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|m| GetSystemMetrics(m)) };
    let (ax, ay) = to_absolute((x, y), screen);
    mouse(MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK, ax, ay, 0)
}

/// Pixel da área de trabalho (x, y, largura, altura em `screen`) → 0..=65535 na área inteira. O
/// centro do pixel, para a conta de volta do Windows cair no mesmo.
fn to_absolute((x, y): (i32, i32), [sx, sy, sw, sh]: [i32; 4]) -> (i32, i32) {
    let axis = |v: i32, start: i32, size: i32| {
        let size = i64::from(size.max(1));
        let at = (i64::from(v) - i64::from(start)).clamp(0, size - 1);
        ((at * 65536 + 32768) / size).clamp(0, 65535) as i32
    };
    (axis(x, sx, sw), axis(y, sy, sh))
}

fn button_flags(button: PointerButton, down: bool, swapped: bool) -> (MOUSE_EVENT_FLAGS, i32) {
    let pick = |a, b| if down { a } else { b };
    match (button, swapped) {
        (PointerButton::Primary, false) | (PointerButton::Secondary, true) => (pick(MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP), 0),
        (PointerButton::Secondary, false) | (PointerButton::Primary, true) => (pick(MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP), 0),
        (PointerButton::Middle, _) => (pick(MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP), 0),
        // O `XBUTTON1` e o `XBUTTON2`.
        (PointerButton::Back, _) => (pick(MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP), 1),
        (PointerButton::Forward, _) => (pick(MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP), 2),
    }
}

fn mouse(flags: MOUSE_EVENT_FLAGS, dx: i32, dy: i32, data: i32) -> INPUT {
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

/// Uma tecla pelo scancode (com o `0xE000` da estendida, como o winit dá).
fn key(native: u32, down: bool) -> INPUT {
    let mut flags = KEYEVENTF_SCANCODE;
    if native & 0xFF00 == 0xE000 {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if !down {
        flags |= KEYEVENTF_KEYUP;
    }
    let mut input = keyboard((native & 0xFF) as u16, flags);
    // O Num Lock e o Pause têm o mesmo scancode (0x45): o Num Lock vai pelo código da tecla.
    if native == NUM_LOCK {
        input.Anonymous.ki.wVk = VK_NUMLOCK;
        input.Anonymous.ki.dwFlags = flags & !KEYEVENTF_SCANCODE;
    }
    input
}

fn keyboard(scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A conta que o Windows faz de volta (`absoluto * tamanho / 65536`).
    fn pixel(a: i32, start: i32, size: i32) -> i32 {
        (i64::from(a) * i64::from(size) / 65536) as i32 + start
    }

    #[test]
    fn every_pixel_goes_back_to_itself() {
        // Um monitor à esquerda do principal: a área começa no negativo.
        let screen = [-1920, 0, 5760, 2160];
        for x in (-1920..3840).step_by(7) {
            let (ax, _) = to_absolute((x, 0), screen);
            assert_eq!(pixel(ax, screen[0], screen[2]), x);
        }
        assert_eq!(to_absolute((-9999, 99999), screen).0, to_absolute((-1920, 0), screen).0);
    }

    fn keys(event: &SimulatedInput) -> Vec<(u16, u32)> {
        let mut out = Vec::new();
        translate(event, &mut out).unwrap();
        // SAFETY: os eventos destes testes são todos de teclado.
        out.iter().map(|i| unsafe { (i.Anonymous.ki.wScan, i.Anonymous.ki.dwFlags.0) }).collect()
    }

    #[test]
    fn keys_and_text_have_the_right_flags() {
        let right_ctrl = SimulatedInput::Key { code: aylis_core::KeyCode::ControlRight, down: false };
        assert_eq!(keys(&right_ctrl), [(0x1D, (KEYEVENTF_SCANCODE | KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP).0)]);
        assert_eq!(keys(&SimulatedInput::NativeKey { code: 0xE05B, down: true }), [(0x5B, (KEYEVENTF_SCANCODE | KEYEVENTF_EXTENDEDKEY).0)]);
        assert_eq!(keys(&SimulatedInput::Key { code: aylis_core::KeyCode::NumLock, down: true }), [(0x45, KEYEVENTF_EXTENDEDKEY.0)]);
        // O emoji: as duas metades descem antes de subir. O `\r\n` é um Enter só.
        let (down, up) = (KEYEVENTF_UNICODE.0, (KEYEVENTF_UNICODE | KEYEVENTF_KEYUP).0);
        assert_eq!(keys(&SimulatedInput::Text("😀".into())), [(0xD83D, down), (0xDE00, down), (0xD83D, up), (0xDE00, up)]);
        assert_eq!(keys(&SimulatedInput::Text("\r\n".into())).len(), 2);
    }

    #[test]
    fn swapped_buttons_stay_the_main_one() {
        assert_eq!(button_flags(PointerButton::Primary, true, false).0, MOUSEEVENTF_LEFTDOWN);
        assert_eq!(button_flags(PointerButton::Primary, true, true).0, MOUSEEVENTF_RIGHTDOWN);
        assert_eq!(button_flags(PointerButton::Forward, false, false), (MOUSEEVENTF_XUP, 2));
    }
}
