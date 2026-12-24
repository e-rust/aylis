//! As bandeiras de países nos emojis (`aylis_core::emoji_flags`): com a do sistema, o Windows
//! mostra as duas letras; com a fonte de bandeiras do Aylis (`resources/fonts/twemojiflags`), o
//! desenho, igual no Direct2D e no Skia. Num processo à parte: a escolha e a fonte valem para o
//! processo inteiro.
#![cfg(windows)]

use aylis_core::emoji_flags::{EmojiFlags, FLAG_FAMILY, set_emoji_flags};
use aylis_core::{Canvas, Color, RectF, TextService, TextStyle};

static FLAGS: &[u8] = include_bytes!("../../../resources/fonts/twemojiflags/TwemojiFlags.ttf");

const BRAZIL: &str = "\u{1F1E7}\u{1F1F7}";
const JAPAN: &str = "\u{1F1EF}\u{1F1F5}";
const ENGLAND: &str = "\u{1F3F4}\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}";
const SCOTLAND: &str = "\u{1F3F4}\u{E0067}\u{E0062}\u{E0073}\u{E0063}\u{E0074}\u{E007F}";
const WALES: &str = "\u{1F3F4}\u{E0067}\u{E0062}\u{E0077}\u{E006C}\u{E0073}\u{E007F}";
/// Sark, do Unicode 16: a fonte de bandeiras ainda não a tem.
const SARK: &str = "\u{1F1E8}\u{1F1F6}";
const PIRATE: &str = "\u{1F3F4}\u{200D}\u{2620}\u{FE0F}";

/// Pixels com cor de verdade (as letras da Segoe UI Emoji saem na cor do texto).
fn colored(px: &[u8]) -> usize {
    px.chunks(4)
        .filter(|p| {
            let (r, g, b) = (p[0] as i32, p[1] as i32, p[2] as i32);
            (r - g).abs() + (g - b).abs() + (r - b).abs() > 60
        })
        .count()
}

fn style() -> TextStyle {
    let mut s = TextStyle::default();
    s.font.size = 32.0;
    s.color = Color::BLACK;
    s
}

#[test]
fn the_country_flags_come_from_the_font_of_the_app() {
    let d2d = aylis_d2d::D2dRenderer::new().unwrap();
    let skia = aylis_skia::SkiaRenderer::new();
    let (d2d_text, skia_text) = (d2d.text_service(), skia.text_service());
    let paint = |text: &'static str| {
        let draw = |c: &mut dyn Canvas| c.draw_text(text, RectF::new(4.0, 0.0, 232.0, 60.0), &style());
        [d2d.render_rgba(240, 60, 1.0, Color::WHITE, |c| draw(c)).unwrap(), skia.render_rgba(240, 60, 1.0, Color::WHITE, |c| draw(c)).unwrap()]
    };
    let drawn = |text: &str| [d2d_text.has_glyphs(text, &style()), skia_text.has_glyphs(text, &style())];
    let pirate = paint(PIRATE);

    // O padrão: as letras, e o `has_glyphs` diz que não há desenho (o `EmojiPicker` esconde).
    assert_eq!(aylis_core::fonts::register(FLAGS.to_vec()).as_deref(), Some(FLAG_FAMILY));
    assert!(!aylis_core::fonts::families().iter().any(|f| f == FLAG_FAMILY), "não é uma fonte de escrever");
    for px in paint(BRAZIL) {
        assert_eq!(colored(&px), 0, "sem escolha, a do sistema");
    }
    for flag in [BRAZIL, ENGLAND] {
        assert_eq!(drawn(flag), [Some(false); 2], "{flag:?}");
    }
    assert_eq!(drawn(PIRATE), [Some(true); 2]);

    // Com a fonte de bandeiras.
    set_emoji_flags(EmojiFlags::Embedded);
    for flag in [BRAZIL, JAPAN, ENGLAND] {
        assert_eq!(drawn(flag), [Some(true); 2], "{flag:?}");
        for (name, px) in ["Direct2D", "Skia"].iter().zip(paint(flag)) {
            assert!(colored(&px) > 100, "{name}: {flag:?} aparece ({})", colored(&px));
        }
    }
    let widths = |text: &str| [d2d_text.measure(text, &style(), None).width, skia_text.measure(text, &style(), None).width];
    for text in ["\u{1F1E7}\u{1F1F7}", "a \u{1F1E7}\u{1F1F7}\u{1F1EF}\u{1F1F5} b"] {
        let [a, b] = widths(text);
        assert!((a - b).abs() <= 2.0, "{text:?}: largura Direct2D {a}, Skia {b}");
    }
    // As regiões são uma figura só, do tamanho das outras: em pares de letras, a da Inglaterra saía
    // "ZG", Bélgica, Nigéria e "Z", também com cor.
    for flag in [ENGLAND, SCOTLAND, WALES] {
        assert_eq!(drawn(flag), [Some(true); 2], "{flag:?}");
        for text in [flag.to_string(), format!("a {flag}{BRAZIL} b"), format!("{flag}{flag}")] {
            let expected = widths(&text.replace(flag, BRAZIL));
            for ((name, w), e) in ["Direct2D", "Skia"].iter().zip(widths(&text)).zip(expected) {
                assert!((w - e).abs() <= 1.0, "{name}: {text:?} com {w}, e não {e}");
            }
        }
    }
    assert!(paint(ENGLAND) != paint(SCOTLAND), "cada região com o desenho dela");
    // A que falta na fonte fica com o sistema, e os outros emojis não mudam.
    assert_eq!(drawn(SARK), [Some(false); 2]);
    for px in paint(SARK) {
        assert_eq!(colored(&px), 0, "Sark: as letras de sempre");
    }
    assert!(paint(PIRATE) == pirate, "a bandeira pirata é a do sistema");

    // Uma família que não existe não estraga o texto; voltar ao sistema volta às letras.
    set_emoji_flags(EmojiFlags::Family("Fonte que não existe".into()));
    assert_eq!(drawn(BRAZIL), [Some(false); 2]);
    set_emoji_flags(EmojiFlags::System);
    for px in paint(BRAZIL) {
        assert_eq!(colored(&px), 0, "de volta às letras");
    }
}
