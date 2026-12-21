//! O OCR do Linux (o Tesseract, padrão do `TextRecognizer` no Linux) num texto desenhado pelo
//! Skia, como o `vision_reads_a_drawn_text` do macOS. Só no Linux; sem o Tesseract instalado
//! (`tesseract-ocr`), o teste avisa e passa.
#![cfg(target_os = "linux")]

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use aylis_controls::Form;
use aylis_core::providers::OcrProvider;
use aylis_core::{Canvas, Color, EventValue, FontSpec, Image, RectF, TextStyle, Ui};
use aylis_providers::{RecognizedText, TesseractOcr, TextRecognizer};

/// Pedido de um app de gravação: copiar o texto do print no Linux.
#[test]
fn tesseract_reads_a_drawn_text() {
    if TesseractOcr.languages().is_empty() {
        eprintln!("sem o Tesseract (tesseract-ocr): o teste não roda");
        return;
    }
    let (width, height) = (640u32, 160u32);
    let style = TextStyle { font: FontSpec { size: 48.0, ..Default::default() }, color: Color::BLACK, ..Default::default() };
    let pixels = aylis_skia::SkiaRenderer::new()
        .render_rgba(width, height, 1.0, Color::WHITE, |c| c.draw_text("AYLIS 2026", RectF::new(40.0, 40.0, 560.0, 80.0), &style))
        .expect("o desenho fora da tela");

    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_providers::register(&mut ui);
    let form = ui.add_root(Form::new("frmOcr", 400.0, 300.0));
    let id = ui.add(TextRecognizer::default(), form);
    ui.get_mut::<TextRecognizer>(id).unwrap().language = "en-US".into();
    let log = Rc::new(RefCell::new(Vec::new()));
    for event in ["on_recognized", "on_error"] {
        let log = log.clone();
        ui.on(id, event, move |_, _, args| log.borrow_mut().push((event.to_string(), args.text().unwrap_or_default().to_string())));
    }

    // Sem provedor ligado: o Tesseract.
    let number = TextRecognizer::recognize(&mut ui, id, Image::rgba(width, height, pixels));
    let start = Instant::now();
    while log.borrow().is_empty() {
        assert!(start.elapsed() < Duration::from_secs(30), "o evento não chegou em 30 s");
        ui.process_posted();
        std::thread::sleep(Duration::from_millis(5));
    }
    let (event, text) = log.borrow()[0].clone();
    assert_eq!(event, "on_recognized", "{text}");
    let r = RecognizedText::from_args(&aylis_core::EventArgs::Text(text)).unwrap();
    assert_eq!(r.id, number as i64);
    let compact: String = r.text.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(compact.contains("AYLIS2026"), "o Tesseract leu {:?}", r.text);
    assert_eq!(r.lines.len(), 1, "{:?}", r.lines);
    let line = &r.lines[0];
    eprintln!("Tesseract: {:?} em ({:.0}, {:.0}) {:.0} × {:.0}, {} palavras", line.text, line.x, line.y, line.width, line.height, line.words.len());
    assert!((25.0..60.0).contains(&line.x), "{line:?}");
    assert!((35.0..90.0).contains(&line.y), "{line:?}");
    assert!((180.0..580.0).contains(&line.width), "{line:?}");
    assert_eq!(line.words.len(), 2, "{line:?}");

    // As línguas instaladas, pelo nome.
    assert!(TextRecognizer::languages(&ui, id).iter().any(|l| l == "en"));
}
