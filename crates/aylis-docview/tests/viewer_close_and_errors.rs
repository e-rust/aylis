//! Fechar o documento (o `file` vazio), o PDF cortado no meio, o texto de carregando sem a
//! pasta do usuário e o `page_count` que não trava a tela.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_core::pages::{Op, RecordingCanvas};
use aylis_core::*;
use aylis_docview::{DocErrorKind, DocViewer};

fn data(name: &str) -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name).display().to_string()
}

fn viewer(ui: &mut Ui, async_load: bool) -> (ComponentId, Rc<RefCell<Vec<String>>>) {
    aylis_providers::install_documents(ui);
    let id = ui.add_root(DocViewer::default());
    ui.control_mut(id).unwrap().set_rect(0.0, 0.0, 400.0, 300.0);
    ui.set_prop(id, "async_load", async_load).unwrap();
    ui.layout();
    let events = Rc::new(RefCell::new(Vec::new()));
    for name in ["on_load", "on_error"] {
        let e = events.clone();
        ui.on(id, name, move |_, _, _| e.borrow_mut().push(name.to_string()));
    }
    (id, events)
}

fn texts(ui: &mut Ui, id: ComponentId) -> Vec<String> {
    let mut c = RecordingCanvas::new(None);
    ui.paint(id, &mut c);
    c.ops.iter().filter_map(|op| if let Op::Text { text, .. } = op { Some(text.clone()) } else { None }).collect()
}

#[test]
fn an_empty_file_closes_the_document() {
    let mut ui = Ui::new();
    let (id, events) = viewer(&mut ui, false);
    ui.set_prop(id, "file", data("sample.xlsx").as_str()).unwrap();
    DocViewer::load(&mut ui, id);
    assert!(ui.get::<DocViewer>(id).unwrap().workbook().is_some());
    ui.set_prop(id, "file", "").unwrap();
    let shown = texts(&mut ui, id);
    ui.process_posted();
    assert!(ui.get::<DocViewer>(id).unwrap().workbook().is_none(), "a planilha de antes continuou");
    assert!(!shown.iter().any(|t| t == "Produto"), "{shown:?}");
    assert_eq!(*events.borrow(), vec!["on_load".to_string()], "fechar não dispara evento");
}

#[test]
fn a_truncated_pdf_is_a_corrupt_file() {
    let path = std::env::temp_dir().join(format!("aylis_truncado_{}.pdf", std::process::id()));
    std::fs::write(&path, &std::fs::read(data("sample.pdf")).unwrap()[..400]).unwrap();
    let mut ui = Ui::new();
    let (id, events) = viewer(&mut ui, false);
    ui.set_prop(id, "file", path.display().to_string().as_str()).unwrap();
    DocViewer::load(&mut ui, id);
    for _ in 0..200 {
        ui.process_posted();
        if !events.borrow().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let _ = std::fs::remove_file(&path);
    assert_eq!(*events.borrow(), vec!["on_error".to_string()]);
    assert_eq!(ui.get::<DocViewer>(id).unwrap().error_kind, DocErrorKind::Corrupt);
}

#[test]
fn loading_shows_only_the_file_name_and_page_count_does_not_wait() {
    let mut ui = Ui::new();
    let (id, events) = viewer(&mut ui, true);
    let path = data("sample.pdf");
    ui.set_prop(id, "file", path.as_str()).unwrap();
    DocViewer::load(&mut ui, id);
    let shown = texts(&mut ui, id);
    if ui.get::<DocViewer>(id).unwrap().loading() {
        assert!(shown.iter().any(|t| t.contains("sample.pdf")), "{shown:?}");
        assert!(!shown.iter().any(|t| t.contains("tests")), "a pasta apareceu na tela: {shown:?}");
    }
    // O `page_count` responde na hora (0 enquanto lê); o fim vem no `on_load`.
    let _ = ui.get::<DocViewer>(id).unwrap().page_count();
    for _ in 0..500 {
        ui.process_posted();
        if !events.borrow().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(*events.borrow(), vec!["on_load".to_string()]);
    assert!(ui.get::<DocViewer>(id).unwrap().page_count() > 0);
}
