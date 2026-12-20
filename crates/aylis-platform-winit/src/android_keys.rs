//! As teclas que o teclado do Android repassa cruas (o `sendKeyEvent` da `AylisActivity`): o
//! teclado físico nos campos de senha e sem sugestões, em que o teclado do sistema não monta o
//! texto. Fora do Android só os testes usam.

use aylis_core::{Key, KeyEvent, Modifiers};

// Os bits do `KeyEvent.getMetaState()` do Android.
const META_SHIFT_ON: i32 = 0x1;
const META_ALT_ON: i32 = 0x2;
const META_CTRL_ON: i32 = 0x1000;
const META_META_ON: i32 = 0x10000;
const META_CAPS_LOCK_ON: i32 = 0x100000;
const META_NUM_LOCK_ON: i32 = 0x200000;

/// Os modificadores do `getMetaState()`.
pub(crate) fn modifiers(meta: i32) -> Modifiers {
    Modifiers {
        shift: meta & META_SHIFT_ON != 0,
        ctrl: meta & META_CTRL_ON != 0,
        alt: meta & META_ALT_ON != 0,
        meta: meta & META_META_ON != 0,
        caps_lock: meta & META_CAPS_LOCK_ON != 0,
        num_lock: meta & META_NUM_LOCK_ON != 0,
        ..Modifiers::default()
    }
}

/// A tecla do Aylis para o `KeyEvent.KEYCODE_*` do Android, com os modificadores: as de
/// edição e de navegação, e as letras e os números (para os atalhos com Ctrl). `None`: uma
/// tecla que o Aylis não trata aqui.
pub(crate) fn key_event(code: i32, meta: i32) -> Option<KeyEvent> {
    let key = match code {
        66 | 160 => Key::Enter,
        67 => Key::Backspace,
        112 => Key::Delete,
        61 => Key::Tab,
        111 => Key::Escape,
        19 => Key::Up,
        20 => Key::Down,
        21 => Key::Left,
        22 => Key::Right,
        122 => Key::Home,
        123 => Key::End,
        92 => Key::PageUp,
        93 => Key::PageDown,
        124 => Key::Insert,
        // KEYCODE_BREAK, SCROLL_LOCK, NUM_LOCK e as de mídia e de volume.
        121 => Key::Pause,
        116 => Key::ScrollLock,
        143 => Key::NumLock,
        85 => Key::MediaPlayPause,
        86 => Key::MediaStop,
        87 => Key::MediaNext,
        88 => Key::MediaPrevious,
        24 => Key::VolumeUp,
        25 => Key::VolumeDown,
        164 => Key::VolumeMute,
        62 => Key::Space,
        // KEYCODE_A..KEYCODE_Z e KEYCODE_0..KEYCODE_9 (o caractere em minúscula, como no desktop).
        29..=54 => Key::Char((b'a' + (code - 29) as u8) as char),
        7..=16 => Key::Char((b'0' + (code - 7) as u8) as char),
        131..=142 => Key::F((code - 130) as u8),
        _ => return None,
    };
    Some(KeyEvent { key, modifiers: modifiers(meta), ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shift+seta seleciona, Ctrl+A vira o atalho, e o Caps Lock chega nos modificadores.
    /// Relatado por um app: o teclado físico perdia o Shift nos campos de senha.
    #[test]
    fn the_android_keys_keep_the_modifiers() {
        let e = key_event(22, META_SHIFT_ON | 0x40).unwrap();
        assert_eq!((e.key, e.modifiers.shift, e.modifiers.ctrl), (Key::Right, true, false));
        let e = key_event(29, META_CTRL_ON | 0x2000).unwrap();
        assert_eq!((e.key, e.modifiers.ctrl), (Key::Char('a'), true));
        assert_eq!(key_event(16, 0).unwrap().key, Key::Char('9'));
        assert_eq!(key_event(131, 0).unwrap().key, Key::F(1));
        assert!(key_event(29, META_CAPS_LOCK_ON).unwrap().modifiers.caps_lock);
        assert!(key_event(3, 0).is_none(), "o Home do aparelho não é tecla do Aylis");
    }
}
