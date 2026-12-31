//! Os componentes de aprendizado de máquina com um provedor falso (o do app, no lugar do ML Kit): o
//! número de cada pedido, os eventos, o erro, o `cancel`, a leitura ao vivo, os modelos e as funções
//! do agente. O teste faz o papel do laço da janela (`process_posted`).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use aylis_controls::Form;
use aylis_core::providers::*;
use aylis_core::{Component, ComponentId, Image, ImageSource, PropValue, Ui};
use aylis_providers::ml::{BarcodeScanner, LanguageAgent, Translator};

#[derive(Default)]
struct FakeMl;

impl Component for FakeMl {
    fn class_name(&self) -> &'static str {
        "FakeMl"
    }

    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::Ml(self))
    }
}

impl MlProvider for FakeMl {
    fn runner(&self) -> MlRunner {
        Arc::new(|request: MlRequest, job: &MlJob| match request {
            MlRequest::Barcodes { image, .. } => {
                let ImageSource::Rgba { width, height, .. } = image.source() else { return Err("sem pixels".into()) };
                Ok(MlAnswer::Barcodes(vec![ScannedBarcode { text: format!("{width}x{height}"), ..Default::default() }]))
            }
            MlRequest::Translate { text, target, .. } if text == "espera" => {
                while !job.cancelled() {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Ok(MlAnswer::Translation { text: target, source: "pt".into() })
            }
            MlRequest::Translate { text, target, .. } => Ok(MlAnswer::Translation { text: format!("{text} ({target})"), source: "pt".into() }),
            MlRequest::Model { name, action, .. } => {
                job.partial(MlPartial::Progress { done: 1, total: 2 });
                Ok(MlAnswer::Model { name, state: if action == ModelAction::Delete { ModelState::Downloadable } else { ModelState::Available } })
            }
            MlRequest::Agent { prompt, .. } => {
                let answer = job.call("weather", r#"{"city":"Recife"}"#)?;
                Ok(MlAnswer::Generated { text: format!("{prompt}: {answer}"), candidates: Vec::new(), reason: Default::default(), tokens: 0 })
            }
            request => Err(request.unsupported()),
        })
    }
}

type Log = Rc<RefCell<Vec<(String, String)>>>;

fn app(class: &str) -> (Ui, ComponentId, ComponentId, Log) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_providers::register(&mut ui);
    ui.register_class::<FakeMl>("Providers");
    let form = ui.add_root(Form::new("frmMl", 400.0, 300.0));
    let fake = ui.add(FakeMl, form);
    let id = ui.create(class, Some(form)).unwrap();
    ui.set_prop(id, "provider", PropValue::Component(Some(fake))).unwrap();
    let log = Log::default();
    for event in ["on_scanned", "on_translated", "on_model", "on_progress", "on_answer", "on_detected", "on_error"] {
        let (log, name) = (log.clone(), event.to_string());
        ui.on(id, event, move |_, _, args| log.borrow_mut().push((name.clone(), args.text().unwrap_or_default().to_string())));
    }
    (ui, form, id, log)
}

/// Processa o que chega até `done` (ou 5 s).
fn wait(ui: &mut Ui, done: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while !done() && Instant::now() < end {
        ui.process_posted();
        std::thread::sleep(Duration::from_millis(5));
    }
    done()
}

#[test]
fn the_provider_of_the_app_answers_with_the_number_of_the_request() {
    let (mut ui, _, id, log) = app("BarcodeScanner");
    let first = BarcodeScanner::scan(&mut ui, id, Image::rgba(2, 3, vec![0; 24]));
    let second = BarcodeScanner::scan(&mut ui, id, Image::rgba(4, 5, vec![0; 80]));
    assert_eq!((first, second), (1, 2));
    assert!(wait(&mut ui, || log.borrow().len() == 2));
    let mut found = log.borrow().clone();
    found.sort();
    assert!(found[0].1.contains("\"id\":1") && found[0].1.contains("2x3"), "{found:?}");
    assert!(found[1].1.contains("\"id\":2") && found[1].1.contains("4x5"), "{found:?}");
}

#[test]
fn a_provider_without_the_item_says_so() {
    let (mut ui, _, id, log) = app("FaceDetector");
    let png = aylis_core::image::encode_base64(&aylis_core::image::encode_png(1, 1, &[0, 0, 0, 255]).unwrap());
    // Pelo nome, como o MCP e os roteiros: a imagem vai em base64.
    let number = ui.invoke(id, "detect", &[PropValue::String(png)]).unwrap();
    assert_eq!(number, PropValue::Int(1));
    assert!(wait(&mut ui, || !log.borrow().is_empty()));
    let (event, text) = log.borrow()[0].clone();
    assert_eq!(event, "on_error");
    assert!(text.contains("faces"), "{text}");
    assert!(ui.invoke(id, "detect", &[PropValue::String("não é imagem".into())]).is_err());
}

#[test]
fn a_cancelled_request_does_not_answer() {
    let (mut ui, _, id, log) = app("Translator");
    let slow = Translator::translate(&mut ui, id, "espera".into());
    Translator::cancel(&mut ui, id, slow);
    ui.set_prop(id, "target_language", "en").unwrap();
    Translator::translate(&mut ui, id, "bom dia".into());
    assert!(wait(&mut ui, || !log.borrow().is_empty()));
    std::thread::sleep(Duration::from_millis(50));
    ui.process_posted();
    let found = log.borrow().clone();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].1.contains("bom dia (en)"), "{found:?}");
}

#[test]
fn models_are_asked_by_name_and_tell_the_progress() {
    let (mut ui, _, id, log) = app("Translator");
    ui.invoke(id, "download_model", &["fr".into()]).unwrap();
    assert!(wait(&mut ui, || log.borrow().len() == 2));
    ui.invoke(id, "delete_model", &["fr".into()]).unwrap();
    assert!(wait(&mut ui, || log.borrow().len() == 4));
    let found = log.borrow().clone();
    assert_eq!(found[0].0, "on_progress");
    assert!(found[1].0 == "on_model" && found[1].1.contains("available"), "{found:?}");
    assert!(found[3].1.contains("downloadable"), "{found:?}");
}

#[test]
fn the_agent_asks_the_app_and_waits_for_the_answer() {
    let (mut ui, _, id, log) = app("LanguageAgent");
    ui.on(id, "on_call", |ui, sender, args| {
        let text = args.text().unwrap_or_default().to_string();
        assert!(text.contains("weather") && text.contains("Recife"), "{text}");
        let call = serde_json::from_str::<serde_json::Value>(&text).unwrap()["call"].as_i64().unwrap();
        ui.invoke(sender, "answer", &[PropValue::Int(call), "28 graus".into()]).unwrap();
    });
    LanguageAgent::ask(&mut ui, id, "o tempo".into());
    assert!(wait(&mut ui, || !log.borrow().is_empty()));
    assert!(log.borrow()[0].1.contains("o tempo: 28 graus"), "{:?}", log.borrow());
    assert!(ui.invoke(id, "answer", &[PropValue::Int(99), "x".into()]).is_err());
}

#[test]
fn live_reads_each_new_image_once() {
    let (mut ui, form, id, log) = app("BarcodeScanner");
    let picture = ui.create("Image", Some(form)).unwrap();
    ui.get_mut::<aylis_controls::ImageView>(picture).unwrap().set_picture(Some(Image::rgba(2, 2, vec![0; 16])));
    ui.set_prop(id, "source", PropValue::Component(Some(picture))).unwrap();
    ui.set_prop(id, "live_interval", 10.0).unwrap();
    ui.set_prop(id, "live", true).unwrap();
    let run = |ui: &mut Ui, ms: u64| {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            ui.advance(0.02);
            ui.process_posted();
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    run(&mut ui, 300);
    assert_eq!(log.borrow().len(), 1, "a mesma imagem não se lê de novo: {:?}", log.borrow());
    ui.get_mut::<aylis_controls::ImageView>(picture).unwrap().set_picture(Some(Image::rgba(3, 3, vec![0; 36])));
    run(&mut ui, 300);
    assert_eq!(log.borrow().len(), 2);
    assert!(log.borrow()[1].1.contains("3x3"));
}
