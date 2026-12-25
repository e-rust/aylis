//! A altura da linha (`line_height`) e o espaço entre as letras (`letter_spacing`) do `Markdown`:
//! pelas propriedades e pelo estilo do tema, sem mexer nos blocos de código.

use aylis_controls::Form;
use aylis_core::{Align, ComponentId, PointF, Style, StyleProps, TextStyle, Ui};
use aylis_markdown::{Item, Layout, Markdown};

const TEXT: &str = "# Título\n\nUm parágrafo com **negrito** colado, *itálico*, `código` e texto para quebrar a linha.\n\n- um\n- dois\n\n1. três\n\n| a | palavra |\n|---|---|\n| b | outra |\n\n```rust\nfn main() {}\n```\n";

fn open(text: &str) -> (Ui, aylis_skia::SkiaRenderer, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_markdown::register(&mut ui);
    let renderer = aylis_skia::SkiaRenderer::new();
    ui.services_mut().text = Some(Box::new(renderer.text_service()));
    let form = ui.add_root(Form::new("md", 400.0, 900.0));
    let md = ui.add(Markdown::new(text), form);
    ui.control_mut(md).unwrap().set_align(Align::Top).set_auto_size(true);
    (ui, renderer, form, md)
}

fn painted(ui: &mut Ui, renderer: &aylis_skia::SkiaRenderer, form: ComponentId, md: ComponentId) -> Layout {
    ui.update_layout();
    renderer.render_png(400, 900, 1.0, ui.theme().color("background"), |c| ui.paint(form, c)).unwrap();
    // O `auto_size`, medido pelo `Ui`, dá a mesma altura que a pintura monta.
    let (height, layout) = (ui.control(md).unwrap().height(), ui.get::<Markdown>(md).unwrap().layout().unwrap());
    assert!((height - layout.height - 16.0).abs() <= 1.0, "altura {height}, conteúdo {}", layout.height);
    layout
}

fn text_item<'a>(layout: &'a Layout, needle: &str) -> (&'a aylis_core::RectF, &'a TextStyle) {
    layout.items.iter().find_map(|i| match i {
        Item::Text { rect, text, style, .. } if text.contains(needle) => Some((rect, style)),
        _ => None,
    }).unwrap_or_else(|| panic!("sem {needle:?}"))
}

fn style_of(ui: &mut Ui, props: StyleProps) {
    let mut theme = ui.theme().clone();
    theme.set_style("Markdown", Style::new(props));
    ui.set_theme(theme);
}

#[test]
fn the_line_height_spreads_the_text_and_not_the_code() {
    let (mut ui, renderer, form, md) = open(TEXT);
    let before = painted(&mut ui, &renderer, form, md);
    let (rect, style) = text_item(&before, "Um par");
    assert!((rect.height - style.font.size * 1.5).abs() < 0.01, "o de sempre: 1,5");
    ui.set_prop(md, "line_height", 2.0).unwrap();
    let after = painted(&mut ui, &renderer, form, md);
    assert!(after.height > before.height + 40.0, "{} -> {}", before.height, after.height);
    for needle in ["Título", "Um par", "dois", "1.", "palavra"] {
        let (rect, style) = text_item(&after, needle);
        assert!((rect.height - style.font.size * 2.0).abs() < 0.01, "{needle}: {}", rect.height);
    }
    assert_eq!(text_item(&before, "main").0.height, text_item(&after, "main").0.height, "o bloco de código");
    // De volta ao padrão, o layout é o mesmo.
    ui.set_prop(md, "line_height", 0.0).unwrap();
    assert!(painted(&mut ui, &renderer, form, md) == before);
}

#[test]
fn the_letter_spacing_moves_what_comes_next() {
    let (mut ui, renderer, form, md) = open("Texto **negrito**, fim.\n\n```rust\nfn main() {}\n```\n");
    let before = painted(&mut ui, &renderer, form, md);
    ui.set_prop(md, "letter_spacing", 2.0).unwrap();
    let after = painted(&mut ui, &renderer, form, md);
    for (needle, letters_before) in [("Texto", 0.0), ("negrito", 6.0), ("fim", 13.0)] {
        let (a, b) = (text_item(&before, needle).0, text_item(&after, needle).0);
        assert!((b.x - a.x - letters_before * 2.0).abs() < 1.0, "{needle}: {} -> {}", a.x, b.x);
    }
    let code = |l: &Layout| { let (r, s) = text_item(l, "main"); (r.x, r.width, s.letter_spacing) };
    assert_eq!(code(&before), code(&after), "o bloco de código");
    // Nenhum trecho passa por cima do seguinte: cada um cabe na área dele.
    for item in &after.items {
        if let Item::Text { rect, text, style, .. } = item {
            assert!(ui.measure_text(text, style).width <= rect.width + 0.5, "{text:?}");
        }
    }
}

/// O caractere sob o mouse, no fim de uma linha com os espaços somados.
#[test]
fn the_character_under_the_mouse_is_the_painted_one() {
    let (mut ui, renderer, form, md) = open("Um dois três quatro z");
    ui.set_prop(md, "letter_spacing", 5.0).unwrap();
    let layout = painted(&mut ui, &renderer, form, md);
    let (rect, _) = text_item(&layout, "Um");
    // Os 21 caracteres andam 5 a mais cada; o "z" acaba 5 antes do fim da área.
    let at = PointF::new(rect.right() + 8.0 - 7.0, rect.y + 8.0 + rect.height / 2.0);
    let (found, r) = ui.get::<Markdown>(md).unwrap().text_at_point(&ui, at).expect("sobre o texto");
    assert_eq!(found, "z");
    assert!((r.right() - (rect.right() + 8.0)).abs() < 1.0, "{r:?} em {rect:?}");
}

#[test]
fn the_theme_gives_the_spacing_and_the_property_wins() {
    let (mut ui, renderer, form, md) = open("Um texto.");
    style_of(&mut ui, StyleProps { line_height: Some(2.0), letter_spacing: Some(1.0), ..Default::default() });
    let look = |l: &Layout| { let (r, s) = text_item(l, "Um"); ((r.height / s.font.size * 100.0).round() / 100.0, s.letter_spacing) };
    assert_eq!(look(&painted(&mut ui, &renderer, form, md)), (2.0, 1.0));
    ui.set_prop(md, "line_height", 1.2).unwrap();
    ui.set_prop(md, "letter_spacing", 0.5).unwrap();
    assert_eq!(look(&painted(&mut ui, &renderer, form, md)), (1.2, 0.5));
}
