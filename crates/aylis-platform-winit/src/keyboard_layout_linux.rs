//! O layout de teclado do Wayland, para o texto do `InputSimulator`. O compositor só digita o
//! símbolo que está numa tecla do layout, e do jeito que a tecla o chama: o `á` do teclado
//! brasileiro é o acento e depois o `a`, e o `€` é o `EuroSign`, não o código Unicode. O que não
//! acha, descarta calado. Aqui, cada caractere vira os símbolos que o layout tem.

use std::collections::HashMap;
use std::ffi::CString;
use std::os::fd::OwnedFd;
use std::os::unix::fs::FileExt;

use wayland_client::protocol::{wl_keyboard, wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
use xkbcommon_dl as xkb;

/// As teclas de acento (`dead_grave` até a última `dead_*`).
const DEAD: std::ops::RangeInclusive<u32> = 0xFE50..=0xFE93;
/// O maior layout aceito (os de verdade têm uns 60 KB).
const LIMIT: u32 = 4 * 1024 * 1024;

/// Os níveis de uma tecla que o compositor sabe apertar: sozinha, com o Shift e com o AltGr. No
/// quarto (o AltGr com o Shift), o GNOME aperta a tecla sem nada: sairia outro caractere.
const LEVELS: u32 = 3;

/// O que o layout escreve: cada caractere e os símbolos que o fazem, na ordem.
pub(crate) struct Layout {
    source: Vec<u8>,
    chars: HashMap<char, Vec<u32>>,
}

impl Layout {
    /// O layout de agora; `last` volta quando não mudou. `None`: o compositor não o deu.
    pub(crate) fn current(last: Option<Layout>) -> Option<Layout> {
        let source = read()?;
        match last {
            Some(last) if last.source == source => Some(last),
            _ => Layout::parse(source),
        }
    }

    /// Os símbolos de um caractere; `None`, se o layout não o escreve.
    pub(crate) fn symbols(&self, c: char) -> Option<&[u32]> {
        self.chars.get(&c).map(Vec::as_slice)
    }

    fn parse(source: Vec<u8>) -> Option<Layout> {
        let text = CString::new(source.split(|&b| b == 0).next()?).ok()?;
        let lib = xkb::xkbcommon_option()?;
        // SAFETY: o texto termina em zero; o contexto e o layout são conferidos e soltos aqui.
        let symbols = unsafe {
            let context = (lib.xkb_context_new)(xkb::xkb_context_flags::XKB_CONTEXT_NO_FLAGS);
            if context.is_null() {
                return None;
            }
            let keymap = (lib.xkb_keymap_new_from_string)(
                context,
                text.as_ptr(),
                xkb::xkb_keymap_format::XKB_KEYMAP_FORMAT_TEXT_V1,
                xkb::xkb_keymap_compile_flags::XKB_KEYMAP_COMPILE_NO_FLAGS,
            );
            let symbols = if keymap.is_null() { Vec::new() } else { symbols(lib, keymap) };
            if !keymap.is_null() {
                (lib.xkb_keymap_unref)(keymap);
            }
            (lib.xkb_context_unref)(context);
            symbols
        };
        if symbols.is_empty() {
            return None;
        }
        let mut chars = HashMap::new();
        for &sym in symbols.iter().filter(|s| !DEAD.contains(s)) {
            // SAFETY: só converte o número.
            let c = char::from_u32(unsafe { (lib.xkb_keysym_to_utf32)(sym) });
            if let Some(c) = c.filter(|c| !c.is_control()) {
                chars.entry(c).or_insert_with(|| vec![sym]);
            }
        }
        accents(lib, &symbols, &mut chars);
        // A quebra de linha e a tabulação: o Enter e o Tab.
        chars.insert('\n', vec![0xFF0D]);
        chars.insert('\t', vec![0xFF09]);
        Some(Layout { source, chars })
    }
}

/// Os símbolos de todas as teclas, os do primeiro nível antes (o caminho mais simples ganha).
///
/// SAFETY: o `keymap` tem de ser válido.
unsafe fn symbols(lib: &xkb::XkbCommon, keymap: *mut xkb::xkb_keymap) -> Vec<u32> {
    let mut found = Vec::new();
    // SAFETY: a lista de cada nível é do layout, com o tamanho que a função devolve.
    unsafe {
        for key in (lib.xkb_keymap_min_keycode)(keymap)..=(lib.xkb_keymap_max_keycode)(keymap) {
            for group in 0..(lib.xkb_keymap_num_layouts_for_key)(keymap, key) {
                for level in 0..(lib.xkb_keymap_num_levels_for_key)(keymap, key, group).min(LEVELS) {
                    let mut list = std::ptr::null();
                    // Um nível com mais de um símbolo não serve: a tecla escreve todos.
                    if (lib.xkb_keymap_key_get_syms_by_level)(keymap, key, group, level, &mut list) == 1 && !list.is_null() {
                        found.push((level, *list));
                    }
                }
            }
        }
    }
    found.sort_by_key(|&(level, _)| level);
    found.into_iter().map(|(_, sym)| sym).collect()
}

/// Junta o que sai de um acento e uma tecla (`´` e `a`; `~` e o espaço), pela tabela de
/// composição do idioma, a mesma que os programas usam.
fn accents(lib: &xkb::XkbCommon, symbols: &[u32], chars: &mut HashMap<char, Vec<u32>>) {
    let Some(compose) = xkb::xkbcommon_compose_option() else { return };
    let locale = ["LC_ALL", "LC_CTYPE", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()));
    let locale = CString::new(locale.unwrap_or_else(|| "C".into())).unwrap_or_default();
    let bases: Vec<u32> = chars.values().map(|s| s[0]).collect();
    // SAFETY: o contexto, a tabela e o estado são conferidos antes do uso e soltos no fim.
    unsafe {
        let context = (lib.xkb_context_new)(xkb::xkb_context_flags::XKB_CONTEXT_NO_FLAGS);
        if context.is_null() {
            return;
        }
        let table = (compose.xkb_compose_table_new_from_locale)(context, locale.as_ptr(), xkb::xkb_compose_compile_flags::XKB_COMPOSE_COMPILE_NO_FLAGS);
        if !table.is_null() {
            let state = (compose.xkb_compose_state_new)(table, xkb::xkb_compose_state_flags::XKB_COMPOSE_STATE_NO_FLAGS);
            if !state.is_null() {
                for &dead in symbols.iter().filter(|s| DEAD.contains(s)) {
                    for &base in &bases {
                        (compose.xkb_compose_state_reset)(state);
                        (compose.xkb_compose_state_feed)(state, dead);
                        (compose.xkb_compose_state_feed)(state, base);
                        if (compose.xkb_compose_state_get_status)(state) != xkb::xkb_compose_status::XKB_COMPOSE_COMPOSED {
                            continue;
                        }
                        let mut buffer = [0u8; 16];
                        let size = (compose.xkb_compose_state_get_utf8)(state, buffer.as_mut_ptr().cast(), buffer.len());
                        let text = usize::try_from(size).ok().and_then(|n| buffer.get(..n)).and_then(|b| std::str::from_utf8(b).ok()).unwrap_or("");
                        let mut letters = text.chars();
                        if let (Some(c), None) = (letters.next(), letters.next()) {
                            chars.entry(c).or_insert_with(|| vec![dead, base]);
                        }
                    }
                }
                (compose.xkb_compose_state_unref)(state);
            }
            (compose.xkb_compose_table_unref)(table);
        }
        (lib.xkb_context_unref)(context);
    }
}

#[derive(Default)]
struct Reader {
    seat: Option<wl_seat::WlSeat>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    keymap: Option<(OwnedFd, u32)>,
}

/// O texto do layout, por uma conexão própria: o compositor o manda a quem pede o teclado, sem
/// precisar do foco.
fn read() -> Option<Vec<u8>> {
    let conn = Connection::connect_to_env().ok()?;
    let mut queue = conn.new_event_queue::<Reader>();
    conn.display().get_registry(&queue.handle(), ());
    let mut reader = Reader::default();
    // O registro, o que o assento tem e o layout: uma ida para cada um.
    for _ in 0..3 {
        queue.roundtrip(&mut reader).ok()?;
    }
    let (fd, size) = reader.keymap?;
    let mut text = vec![0; size.min(LIMIT) as usize];
    // Pela posição: o cursor do arquivo pode ser o mesmo para todos os programas.
    std::fs::File::from(fd).read_exact_at(&mut text, 0).ok()?;
    Some(text)
}

impl Dispatch<wl_registry::WlRegistry, ()> for Reader {
    fn event(state: &mut Self, registry: &wl_registry::WlRegistry, event: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, .. } = event
            && interface == "wl_seat"
            && state.seat.is_none()
        {
            state.seat = Some(registry.bind(name, 1, qh, ()));
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Reader {
    fn event(state: &mut Self, seat: &wl_seat::WlSeat, event: wl_seat::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        // Pedir o teclado a um assento sem teclado é erro de protocolo.
        if let wl_seat::Event::Capabilities { capabilities: WEnum::Value(has) } = event
            && has.contains(wl_seat::Capability::Keyboard)
            && state.keyboard.is_none()
        {
            state.keyboard = Some(seat.get_keyboard(qh, ()));
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Reader {
    fn event(state: &mut Self, _: &wl_keyboard::WlKeyboard, event: wl_keyboard::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_keyboard::Event::Keymap { format: WEnum::Value(wl_keyboard::KeymapFormat::XkbV1), fd, size } = event {
            state.keymap = Some((fd, size));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Um layout pequeno: `a`/`A`, `ç`, o acento agudo e o til, o `€` no terceiro nível.
    const KEYMAP: &str = r#"xkb_keymap {
        xkb_keycodes { minimum = 8; maximum = 255; <A> = 38; <C> = 47; <D> = 34; <E> = 26; <S> = 65; };
        xkb_types { include "complete" };
        xkb_compat { include "complete" };
        xkb_symbols {
            key <A> { [ a, A ] };
            key <C> { [ ccedilla, Ccedilla ] };
            key <D> { type = "FOUR_LEVEL", symbols[Group1] = [ dead_acute, dead_tilde, dead_acute, asciitilde ] };
            key <E> { type = "FOUR_LEVEL", symbols[Group1] = [ e, E, EuroSign, EuroSign ] };
            key <S> { [ space ] };
        };
    };"#;

    #[test]
    fn each_character_becomes_what_the_layout_has() {
        let Some(layout) = Layout::parse(KEYMAP.as_bytes().to_vec()) else {
            eprintln!("sem a libxkbcommon ou os dados do teclado: pulado");
            return;
        };
        assert_eq!(layout.symbols('a'), Some(&[0x61][..]));
        assert_eq!(layout.symbols('ç'), Some(&[0xE7][..]));
        // O nome da tecla, não o código Unicode com o bit 24.
        assert_eq!(layout.symbols('€'), Some(&[0x20AC][..]));
        assert_eq!(layout.symbols('\n'), Some(&[0xFF0D][..]));
        assert_eq!(layout.symbols('ж'), None);
        if layout.symbols('á').is_none() {
            eprintln!("sem a tabela de composição do idioma: os acentos, pulados");
            return;
        }
        assert_eq!(layout.symbols('á'), Some(&[0xFE51, 0x61][..]));
        assert_eq!(layout.symbols('Ã'), Some(&[0xFE53, 0x41][..]));
        // O `~` direto está no quarto nível: sai pelo acento e o espaço.
        assert_eq!(layout.symbols('~'), Some(&[0xFE53, 0x20][..]));
    }
}
