//! As medidas guardadas à parte dos parágrafos (a grade de 1000 células, 26/11): a mesma medida
//! de antes, igual em qualquer cor e alinhamento, e o desenho não muda.

use aylis_core::{Canvas, Color, RectF, TextAlign, TextStyle};

fn style(color: Color, align: TextAlign) -> TextStyle {
    let mut s = TextStyle::default();
    s.font.size = 18.0;
    s.color = color;
    s.h_align = align;
    s
}

/// A medida pelo cache novo é a do parágrafo montado (a de um texto que não passou por ele, no
/// serviço de medição com outra coleção de fontes), e a cor e o alinhamento não a mudam.
#[test]
fn the_measure_is_the_same_in_any_color_and_alignment() {
    let renderer = aylis_skia::SkiaRenderer::new();
    let service = renderer.text_service();
    let texts: Vec<String> = (0..300).map(|i| format!("CÂMERA {i:02}      CÂMERA {i:02}")).collect();
    let _ = renderer.render_rgba(10, 10, 1.0, Color::WHITE, |c| {
        for text in &texts {
            let black = c.measure_text(text, &style(Color::BLACK, TextAlign::Leading));
            assert!(black.width > 50.0 && black.height > 18.0, "{text:?}: {black:?}");
            for (color, align) in [(Color::WHITE, TextAlign::Center), (Color::rgb(200, 0, 0), TextAlign::Trailing)] {
                assert_eq!(c.measure_text(text, &style(color, align)), black, "{text:?} em outra cor e alinhamento");
            }
            // A segunda vez vem do cache, igual.
            assert_eq!(c.measure_text(text, &style(Color::BLACK, TextAlign::Leading)), black);
            let measured = aylis_core::TextService::measure(&service, text, &style(Color::BLACK, TextAlign::Leading), None);
            assert!((measured.width - black.width).abs() < 0.5, "{text:?}: o serviço mede {measured:?}, o canvas {black:?}");
        }
    });
}

/// Medir antes de desenhar não muda o desenho (o parágrafo do desenho é o do cache dos
/// parágrafos, à parte das medidas).
#[test]
fn measuring_first_does_not_change_the_drawing() {
    let paint = |measure_first: bool| {
        aylis_skia::SkiaRenderer::new()
            .render_rgba(240, 60, 1.0, Color::WHITE, |c| {
                let s = style(Color::BLACK, TextAlign::Center);
                if measure_first {
                    let _ = c.measure_text("Medida e desenho", &s);
                    let _ = c.measure_text_wrapped("Medida e desenho", &s, 80.0);
                }
                c.draw_text("Medida e desenho", RectF::new(0.0, 0.0, 240.0, 60.0), &s);
            })
            .unwrap()
    };
    let (plain, measured) = (paint(false), paint(true));
    assert!(plain.chunks(4).any(|p| p[0] < 128), "o texto aparece");
    assert!(plain == measured, "medir antes mudou o desenho");
}
