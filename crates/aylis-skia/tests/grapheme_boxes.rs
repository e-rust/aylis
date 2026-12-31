//! As caixas dos caracteres (o cursor em hebraico e árabe): lidas numa passada só, são as mesmas que
//! o Skia responde uma a uma, e a linha longa não trava a digitação.

use aylis_core::{TextService, TextStyle};
use unicode_segmentation::UnicodeSegmentation;

fn ranges(text: &str) -> Vec<std::ops::Range<usize>> {
    text.grapheme_indices(true).map(|(i, g)| i..i + g.len()).collect()
}

fn style(size: f32, spacing: f32) -> TextStyle {
    let mut style = TextStyle::default();
    style.font.size = size;
    style.letter_spacing = spacing;
    style
}

#[test]
fn one_pass_gives_the_same_boxes_as_asking_one_by_one() {
    let service = aylis_skia::SkiaRenderer::new().text_service();
    let texts = [
        "שלום עולם",
        "مرحبا بالعالم",
        "السلام لا إله",
        "שָׁלוֹם",
        "Pedido 123 של דנה, total 45,90",
        "abc אבג 12 דהו def",
        "المبلغ 1.250,00 R$ لا",
        "👨‍👩‍👧 שלום 🎉",
    ];
    for text in texts {
        for style in [style(16.0, 0.0), style(33.0, 0.0), style(20.0, 3.0)] {
            let ranges = ranges(text);
            let one_by_one = service.boxes_by_rects(text, &style, &ranges).unwrap();
            let at_once = service.grapheme_boxes(text, &style, &ranges).unwrap();
            for (i, (a, b)) in one_by_one.iter().zip(&at_once).enumerate() {
                // O Skia arredonda a borda de algumas letras (0,8 px numa fonte de 33) e tira a
                // metade do espaçamento na ponta da linha.
                let slack = style.font.size * 0.03 + style.letter_spacing * 0.55;
                let close = (a.left - b.left).abs() < slack && (a.right - b.right).abs() < slack && a.rtl == b.rtl;
                assert!(close, "{text:?}, caractere {i} ({:?}), {style:?}: {a:?} e {b:?}", &text[ranges[i].clone()]);
            }
        }
    }
}

/// A tabulação chega como quatro espaços num caractere só.
#[test]
fn a_character_with_many_drawings_goes_from_end_to_end() {
    let service = aylis_skia::SkiaRenderer::new().text_service();
    let (text, style) = ("    ab שלום", style(20.0, 0.0));
    let mut ranges = ranges(text);
    ranges.splice(0..4, [0..4]);
    let boxes = service.grapheme_boxes(text, &style, &ranges).unwrap();
    let expected = service.boxes_by_rects(text, &style, &ranges).unwrap();
    assert!((boxes[0].right - expected[0].right).abs() < 0.5 && boxes[0].left == 0.0, "{boxes:?} {expected:?}");
    assert!((boxes[1].left - boxes[0].right).abs() < 0.1);
}

#[test]
fn a_long_line_does_not_hold_the_typing() {
    let service = aylis_skia::SkiaRenderer::new().text_service();
    let style = style(16.0, 0.0);
    let mut best = f64::MAX;
    for i in 0..4 {
        let text = format!("{i}{}", "שלום עולם ".repeat(400));
        let ranges = ranges(&text);
        let start = std::time::Instant::now();
        assert_eq!(service.grapheme_boxes(&text, &style, &ranges).unwrap().len(), ranges.len());
        best = best.min(start.elapsed().as_secs_f64() * 1000.0);
    }
    println!("{best:.1} ms");
    // Uma a uma, passava de 600 ms.
    assert!(best < 150.0, "{best:.1} ms");
}
