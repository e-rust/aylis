//! O reconhecimento de texto em imagem (feature `ocr`): o `TextRecognizer` com um provedor
//! falso (o número de cada pedido, o evento com as linhas, o erro, a língua e o método pelo
//! nome) e, no Windows, o `WindowsOcr` de verdade num texto desenhado pelo Direct2D. O teste
//! faz o papel do laço da janela (`process_posted`).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use aylis_controls::Form;
use aylis_core::providers::{OcrLine, OcrProvider, OcrRecognizer, OcrResult, Provided};
use aylis_core::{Component, ComponentId, EventValue, Image, ImageSource, PropValue, Ui};
use aylis_providers::{RecognitionError, RecognizedText, TextRecognizer};

/// Um provedor falso: devolve a língua pedida como texto, com uma linha do tamanho da imagem;
/// um arquivo com os bytes `erro` volta como falha.
#[derive(Default)]
struct FakeOcr;

impl Component for FakeOcr {
    fn class_name(&self) -> &'static str {
        "FakeOcr"
    }

    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::Ocr(self))
    }
}

impl OcrProvider for FakeOcr {
    fn languages(&self) -> Vec<String> {
        vec!["pt-BR".into(), "en-US".into()]
    }

    fn recognizer(&self) -> OcrRecognizer {
        std::sync::Arc::new(|image: &Image, language: &str| match image.source() {
            ImageSource::Encoded(bytes) if bytes == b"erro" => Err("imagem ilegível".into()),
            ImageSource::Rgba { width, height, .. } => Ok(OcrResult {
                text: language.to_string(),
                lines: vec![OcrLine { text: language.to_string(), x: 1.0, y: 2.0, width: *width as f32, height: *height as f32, words: Vec::new() }],
            }),
            _ => Ok(OcrResult::default()),
        })
    }
}

fn app() -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_providers::register(&mut ui);
    let form = ui.add_root(Form::new("frmOcr", 400.0, 300.0));
    let recognizer = ui.add(TextRecognizer::default(), form);
    let fake = ui.add(FakeOcr, form);
    (ui, recognizer, fake)
}

/// Os eventos (nome e texto) que o componente disparou.
fn record(ui: &mut Ui, id: ComponentId) -> Rc<RefCell<Vec<(String, String)>>> {
    let log = Rc::new(RefCell::new(Vec::new()));
    for event in ["on_recognized", "on_error"] {
        let log = log.clone();
        ui.on(id, event, move |_, _, args| log.borrow_mut().push((event.to_string(), args.text().unwrap_or_default().to_string())));
    }
    log
}

/// Roda o laço até `count` eventos (ou o prazo).
fn pump_until(ui: &mut Ui, log: &Rc<RefCell<Vec<(String, String)>>>, count: usize, secs: f64) {
    let start = Instant::now();
    while log.borrow().len() < count {
        assert!(start.elapsed().as_secs_f64() < secs, "o evento não chegou em {secs} s");
        ui.process_posted();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn args(text: &str) -> aylis_core::EventArgs {
    aylis_core::EventArgs::Text(text.into())
}

#[test]
fn the_recognizer_fires_the_event_with_the_request_number_and_the_lines() {
    let (mut ui, id, fake) = app();
    {
        let r = ui.get_mut::<TextRecognizer>(id).unwrap();
        r.provider = Some(fake);
        r.language = "pt-BR".into();
    }
    let log = record(&mut ui, id);

    // A API Rust: um número por pedido, e o resultado chega depois (não trava a tela).
    let first = TextRecognizer::recognize(&mut ui, id, Image::rgba(4, 3, vec![255; 4 * 3 * 4]));
    let second = TextRecognizer::recognize(&mut ui, id, Image::rgba(8, 6, vec![255; 8 * 6 * 4]));
    assert_eq!((first, second), (1, 2));
    pump_until(&mut ui, &log, 2, 10.0);
    let mut results: Vec<RecognizedText> = log.borrow().iter().map(|(event, text)| {
        assert_eq!(event, "on_recognized", "{text}");
        RecognizedText::from_args(&args(text)).unwrap()
    }).collect();
    results.sort_by_key(|r| r.id);
    assert_eq!(results.iter().map(|r| r.id).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(results[0].text, "pt-BR");
    let line = &results[1].lines[0];
    assert_eq!((line.text.as_str(), line.x, line.y, line.width, line.height), ("pt-BR", 1.0, 2.0, 8.0, 6.0));

    // Pelo nome (o protocolo e as outras linguagens): a imagem em base64 e o número de volta.
    let number = ui.invoke(id, "recognize", &[PropValue::String(aylis_core::image::encode_base64(b"erro"))]).unwrap();
    assert_eq!(number, PropValue::Int(3));
    pump_until(&mut ui, &log, 3, 10.0);
    let (event, text) = log.borrow()[2].clone();
    assert_eq!(event, "on_error");
    assert_eq!(RecognitionError::from_args(&args(&text)).unwrap(), RecognitionError { id: 3, message: "imagem ilegível".into() });

    // O que não é base64 é recusado na hora, sem pedido.
    assert!(ui.invoke(id, "recognize", &[PropValue::String("não é base64!".into())]).is_err());
    // As línguas do provedor ligado.
    assert_eq!(ui.invoke(id, "languages", &[]).unwrap(), PropValue::String("pt-BR;en-US".into()));
    assert_eq!(TextRecognizer::languages(&ui, id), ["pt-BR", "en-US"]);
}

#[test]
fn the_result_of_a_freed_recognizer_is_dropped() {
    let (mut ui, id, fake) = app();
    ui.get_mut::<TextRecognizer>(id).unwrap().provider = Some(fake);
    let log = record(&mut ui, id);
    TextRecognizer::recognize(&mut ui, id, Image::rgba(1, 1, vec![0; 4]));
    ui.free(id);
    std::thread::sleep(Duration::from_millis(200));
    ui.process_posted();
    assert!(log.borrow().is_empty());
}

#[cfg(not(windows))]
#[test]
fn windows_ocr_refuses_outside_windows() {
    let recognize = aylis_providers::WindowsOcr.recognizer();
    let error = recognize(&Image::rgba(1, 1, vec![0; 4]), "").unwrap_err();
    assert!(error.contains("sem OCR nesta plataforma"), "{error}");
}

/// O OCR do Windows num texto grande, preto sobre branco, desenhado pelo Direct2D: o texto e um
/// retângulo plausível da linha. Sem o OCR de nenhuma língua instalado, pula com aviso.
#[cfg(windows)]
#[test]
fn windows_ocr_reads_a_drawn_text() {
    use aylis_core::{Canvas, Color, FontSpec, RectF, TextStyle};

    let languages = aylis_providers::WindowsOcr.languages();
    let Some(language) = languages.iter().find(|l| l.starts_with("en")).or(languages.iter().find(|l| l.starts_with("pt"))).or(languages.first()).cloned() else {
        eprintln!("[aylis-skip] aviso: o Windows não tem o OCR de nenhuma língua instalado; teste pulado");
        return;
    };
    let (width, height) = (640u32, 160u32);
    let style = TextStyle { font: FontSpec { size: 48.0, ..Default::default() }, color: Color::BLACK, ..Default::default() };
    let pixels = aylis_d2d::D2dRenderer::new()
        .expect("Direct2D")
        .render_rgba(width, height, 1.0, Color::WHITE, |c| c.draw_text("AYLIS 2026", RectF::new(40.0, 40.0, 560.0, 80.0), &style))
        .expect("o desenho fora da tela");

    let (mut ui, id, _) = app();
    ui.get_mut::<TextRecognizer>(id).unwrap().language = language.clone();
    let log = record(&mut ui, id);
    // Sem provedor ligado: o `WindowsOcr`.
    let number = TextRecognizer::recognize(&mut ui, id, Image::rgba(width, height, pixels));
    pump_until(&mut ui, &log, 1, 30.0);
    let (event, text) = log.borrow()[0].clone();
    assert_eq!(event, "on_recognized", "{text}");
    let r = RecognizedText::from_args(&args(&text)).unwrap();
    assert_eq!(r.id, number as i64);
    let compact: String = r.text.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(compact.contains("AYLIS2026"), "o OCR ({language}) leu {:?}", r.text);
    assert_eq!(r.lines.len(), 1, "{:?}", r.lines);
    let line = &r.lines[0];
    eprintln!("OCR ({language}): {:?} em ({:.0}, {:.0}) {:.0} × {:.0}", line.text, line.x, line.y, line.width, line.height);
    // O texto começa em x = 40, centrado na vertical numa faixa de 40 a 120.
    assert!((30.0..60.0).contains(&line.x), "{line:?}");
    assert!((40.0..90.0).contains(&line.y), "{line:?}");
    assert!((180.0..560.0).contains(&line.width), "{line:?}");
    assert!((25.0..80.0).contains(&line.height), "{line:?}");
    assert!(line.y + line.height <= 125.0, "{line:?}");
    // As palavras, dentro da linha e da esquerda para a direita.
    let words: Vec<&str> = line.words.iter().map(|w| w.text.as_str()).collect();
    assert_eq!(words.concat(), "AYLIS2026", "{:?}", line.words);
    for w in &line.words {
        assert!(w.x >= line.x - 0.5 && w.x + w.width <= line.x + line.width + 0.5 && w.width > 10.0, "{w:?} fora de {line:?}");
    }
    assert!(line.words.windows(2).all(|p| p[0].x < p[1].x), "{:?}", line.words);
}

/// Uma imagem mais larga que o OCR do Windows aceita (10 000 px, vários monitores lado a lado):
/// lida em pedaços na resolução original, e a linha cortada na fronteira dos pedaços volta
/// inteira, uma vez só, com as palavras no lugar da imagem inteira.
#[cfg(windows)]
#[test]
fn windows_ocr_reads_a_line_across_the_tiles_of_a_wide_image() {
    use aylis_core::{Canvas, Color, FontSpec, RectF, TextStyle};

    let languages = aylis_providers::WindowsOcr.languages();
    let Some(language) = languages.iter().find(|l| l.starts_with("en")).or(languages.iter().find(|l| l.starts_with("pt"))).or(languages.first()).cloned() else {
        eprintln!("[aylis-skip] aviso: o Windows não tem o OCR de nenhuma língua instalado; teste pulado");
        return;
    };
    // 11 000 de largura: dois pedaços (0 e 1000), com a fronteira em x = 5500.
    let (width, height) = (11_000u32, 160u32);
    let style = TextStyle { font: FontSpec { size: 48.0, ..Default::default() }, color: Color::BLACK, ..Default::default() };
    let pixels = aylis_d2d::D2dRenderer::new()
        .expect("Direct2D")
        .render_rgba(width, height, 1.0, Color::WHITE, |c| c.draw_text("AYLIS 2026 TESTE", RectF::new(5200.0, 40.0, 800.0, 80.0), &style))
        .expect("o desenho fora da tela");
    let result = (aylis_providers::WindowsOcr.recognizer())(&Image::rgba(width, height, pixels), &language).expect("o OCR");
    assert_eq!(result.lines.len(), 1, "{:?}", result.lines);
    let line = &result.lines[0];
    let compact: String = line.text.chars().filter(|c| !c.is_whitespace()).collect();
    assert_eq!(compact, "AYLIS2026TESTE", "{line:?}");
    assert_eq!(line.words.len(), 3, "{:?}", line.words);
    assert!((5150.0..5260.0).contains(&line.x), "{line:?}");
    assert!(line.x + line.width > 5500.0, "a linha passa da fronteira: {line:?}");
}
