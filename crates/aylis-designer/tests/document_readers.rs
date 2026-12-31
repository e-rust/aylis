//! Os leitores de documentos estão no designer (a paleta e a documentação) sem os motores, que
//! pesariam na IDE: ler sem o motor é recusado com o motivo. Na bateria do workspace o cargo junta
//! as features e os motores podem estar ligados: aí a recusa é a do arquivo inválido.

use std::sync::Arc;

use aylis_core::providers::{DocumentFailure, PagedOptions, Provided};
use aylis_designer::document::new_document_ui;

#[test]
fn the_readers_exist_without_the_engines_and_refuse_with_the_reason() {
    let ui = new_document_ui(false);
    let engine = ui.services().paged_document.is_some();
    for class in ["HayroPdf", "CalamineSheets", "OfficeText"] {
        let info = ui.registry().iter().find(|c| c.name == class).unwrap_or_else(|| panic!("{class} fora do registro"));
        let component = (info.create)();
        let error = match component.provided() {
            Some(Provided::PagedDocument(p)) => p.opener()(Arc::new(b"nada".to_vec()), &PagedOptions::default(), Arc::new(|_| {})).err(),
            Some(Provided::Spreadsheet(p)) => p.sheet_reader()(b"nada", "xlsx", 1024).err(),
            Some(Provided::TextDocument(p)) => p.text_reader()(b"nada", "docx", 1024).err(),
            _ => panic!("{class} não é um leitor"),
        }
        .unwrap_or_else(|| panic!("{class} leu o que não é documento"));
        if !engine {
            assert!(error.kind == DocumentFailure::Missing && error.detail.contains("docview"), "{class}: {error}");
        }
    }
}
