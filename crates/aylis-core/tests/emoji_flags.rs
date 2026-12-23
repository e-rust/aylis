//! A escolha das bandeiras (`emoji_flags`): a fonte do app só entra onde o sistema não as tem. Num
//! processo próprio: a escolha é global e refaz o texto medido, que outros testes contam.

use aylis_core::emoji_flags::{EmojiFlags, FLAG_FAMILY, draws_flag, flag_family, set_emoji_flags};

#[test]
fn the_embedded_font_is_only_where_the_system_has_no_flags() {
    let brazil = "\u{1F1E7}\u{1F1F7}";
    // Uma figura só mede 1; letras lado a lado, uma cada.
    let measure = |system: bool, embedded: &'static [&'static str]| {
        move |text: &str, family: Option<&str>| {
            let has = match family {
                None => system,
                Some(_) => embedded.contains(&text),
            };
            if has { 1.0 } else { text.chars().count() as f32 }
        }
    };
    assert_eq!(flag_family(brazil, "a", &mut measure(false, &["\u{1F1E7}\u{1F1F7}"])), None, "o padrão é o do sistema");
    assert!(!draws_flag(brazil, "a", &mut measure(false, &[])));
    let before = aylis_core::fonts::generation();
    set_emoji_flags(EmojiFlags::Embedded);
    assert!(aylis_core::fonts::generation() > before, "o texto guardado é refeito");
    assert_eq!(flag_family(brazil, "b", &mut measure(false, &["\u{1F1E7}\u{1F1F7}"])).as_deref(), Some(FLAG_FAMILY));
    assert_eq!(flag_family("\u{1F1E8}\u{1F1F6}", "b", &mut measure(false, &["\u{1F1E7}\u{1F1F7}"])), None, "a que a fonte não tem");
    assert_eq!(flag_family(brazil, "c", &mut measure(true, &["\u{1F1E7}\u{1F1F7}"])), None, "o sistema tem");
    assert!(draws_flag(brazil, "c", &mut measure(true, &[])));
    set_emoji_flags(EmojiFlags::Family("Outra".into()));
    assert_eq!(flag_family(brazil, "d", &mut measure(true, &["\u{1F1E7}\u{1F1F7}"])).as_deref(), Some("Outra"));
    set_emoji_flags(EmojiFlags::System);
}
