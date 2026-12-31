//! Os problemas que os provedores calavam: o dicionário do Hunspell que falta ou não abre, o
//! texto do Office cortado ou em Latin-1, o endereço dos blocos do mapa e o provedor de outro
//! assunto.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write;
use std::rc::Rc;

use aylis_core::platform::ResourceService;
use aylis_core::providers::*;
use aylis_core::*;
use aylis_providers::docs::office_text::{MAX_DOCUMENT, read_text};

struct Assets(HashMap<String, Vec<u8>>);

impl ResourceService for Assets {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.get(path).cloned()
    }
}

fn setup(files: &[(&str, &str)]) -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_providers::register(&mut ui);
    ui.services_mut().resources = Some(Box::new(Assets(files.iter().map(|(p, t)| (p.to_string(), t.as_bytes().to_vec())).collect())));
    let form = ui.add_root(aylis_controls::Form::new("t", 200.0, 100.0));
    (ui, form)
}

fn errors_of(files: &[(&str, &str)], language: &str) -> Vec<String> {
    let (mut ui, form) = setup(files);
    let hunspell = ui.create("HunspellSpellChecker", Some(form)).unwrap();
    ui.set_prop(hunspell, "language", language).unwrap();
    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    let sink = log.clone();
    ui.on(hunspell, "on_error", move |_, _, args| sink.borrow_mut().push(args.text().unwrap_or_default().to_string()));
    // Cada tecla pede a correção: o aviso sai uma vez.
    for _ in 0..3 {
        if let Some(mut assist) = ui.text_assist(Some(hunspell), "") {
            use aylis_core::textassist::TextAssist;
            assert!(assist.check("Casas xpto", "").is_empty(), "sem dicionário não marca nada");
        }
        ui.process_posted();
    }
    log.take()
}

#[test]
fn hunspell_says_which_dictionary_is_missing_or_broken() {
    let missing = errors_of(&[], "pt-BR");
    assert_eq!(missing.len(), 1, "{missing:?}");
    for path in ["assets/dictionaries/pt_BR.aff", "assets/dictionaries/pt-BR.aff", "assets/dictionaries/pt.aff"] {
        assert!(missing[0].contains(path), "{missing:?}");
    }
    let half = errors_of(&[("assets/dictionaries/pt_BR.aff", "SET UTF-8\n")], "pt_BR");
    assert_eq!(half.len(), 1);
    assert!(half[0].contains("assets/dictionaries/pt_BR.dic"), "{half:?}");
    let broken = errors_of(&[("assets/dictionaries/pt_BR.aff", "SFX A Y muitas\nSFX A\n"), ("assets/dictionaries/pt_BR.dic", "1\ncasa/A\n")], "pt_BR");
    assert_eq!(broken.len(), 1, "{broken:?}");
    assert!(broken[0].contains("assets/dictionaries/pt_BR.aff"), "{broken:?}");
}

fn zipped(name: &str, bytes: &[u8]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(bytes).unwrap();
    zip.finish().unwrap().into_inner()
}

const ODT: &str = r#"<office:document-content xmlns:office="o" xmlns:text="t"><office:body><office:text><text:p>Um</text:p><text:p>Dois</text:p></office:text></office:body></office:document-content>"#;

#[test]
fn a_cut_document_is_an_error_and_not_an_empty_page() {
    let odt = |xml: &str| read_text(&zipped("content.xml", xml.as_bytes()), "odt", MAX_DOCUMENT);
    assert_eq!(odt(ODT).unwrap().blocks.len(), 2);
    for cut in [ODT.split("Dois").next().unwrap(), ODT.split("<text:p>").next().unwrap(), "", "isto não é XML", "<outra/>"] {
        assert!(odt(cut).is_err(), "{cut:?} abriu");
    }
    // Um documento vazio de verdade abre.
    assert!(odt(r#"<office:document-content xmlns:office="o"><office:body><office:text/></office:body></office:document-content>"#).unwrap().blocks.is_empty());
}

#[test]
fn a_docx_in_latin_1_is_read() {
    let body = |declaration: &str, text: &[u8]| {
        let mut xml = declaration.as_bytes().to_vec();
        xml.extend(b"<w:document xmlns:w=\"w\"><w:body><w:p><w:r><w:t>");
        xml.extend(text);
        xml.extend(b"</w:t></w:r></w:p></w:body></w:document>");
        let document = read_text(&zipped("word/document.xml", &xml), "docx", MAX_DOCUMENT).unwrap();
        let TextBlock::Paragraph(p) = &document.blocks[0] else { panic!() };
        p.text()
    };
    // "ação" em Latin-1, com a declaração e sem ela; as aspas curvas são do Windows-1252.
    assert_eq!(body("<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>", b"a\xE7\xE3o"), "ação");
    assert_eq!(body("", b"a\xE7\xE3o"), "ação");
    assert_eq!(body("<?xml version='1.0' encoding='windows-1252'?>", b"\x93ol\xE1\x94"), "\u{201c}olá\u{201d}");
    assert_eq!(body("<?xml version=\"1.0\" encoding=\"UTF-8\"?>", "ação".as_bytes()), "ação");
}

#[test]
fn a_tile_address_that_cannot_work_is_explained() {
    assert_eq!(TileServer::url_problem(&TileServer::default().url), None);
    for (url, word) in [("", "vazio"), ("https://mapa/{z}/{x}.png", "{y}"), ("https://mapa/bloco.png", "{z} e {x} e {y}"), ("ftp://mapa/{z}/{x}/{y}", "http://"), ("mapa/{z}/{x}/{y}", "http://")] {
        assert!(TileServer::url_problem(url).unwrap().contains(word), "{url}");
    }
}

#[test]
fn a_provider_of_another_subject_is_told_apart() {
    let (mut ui, form) = setup(&[]);
    let barcode = ui.create("Barcode", Some(form)).unwrap();
    let edit = ui.create("Edit", Some(form)).unwrap();
    let csv = ui.create("CsvProvider", Some(form)).unwrap();
    let own = ui.create("AylisBarcodeProvider", Some(form)).unwrap();
    assert_eq!(ui.expected_provider(barcode, "provider"), Some(ProviderKind::Barcode));
    assert_eq!(ui.expected_provider(edit, "popup_menu"), None);
    let problem = ui.wrong_provider(barcode, "provider", csv).unwrap();
    assert!(problem.contains("código de barras") && problem.contains("CsvProvider"), "{problem}");
    assert_eq!(ui.wrong_provider(barcode, "provider", own), None);
    assert!(ui.wrong_provider(edit, "spell_provider", csv).is_some());
    // O form de hoje continua carregando: a troca só avisa.
    ui.set_prop(barcode, "provider", PropValue::Component(Some(csv))).unwrap();
}
