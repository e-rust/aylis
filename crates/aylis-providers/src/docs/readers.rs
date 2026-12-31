//! Os componentes dos leitores do `DocViewer`. Existem sempre, para o form carregar e a paleta e a
//! documentação os terem em qualquer app; o motor de cada um fica atrás da feature dele e, sem ela, o
//! documento volta com o motivo.

use std::sync::Arc;

use aylis_core::Component;
use aylis_core::providers::{PagedDocumentProvider, PagedOpener, Provided, SheetReader, SpreadsheetProvider, TextDocumentProvider, TextReader};

/// O PDF pelo `hayro`, como componente: o provedor paginado padrão do `DocViewer` (sem
/// provedor ligado, o visualizador já usa este).
#[derive(Default)]
pub struct HayroPdf;

impl Component for HayroPdf {
    fn class_name(&self) -> &'static str {
        "HayroPdf"
    }

    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::PagedDocument(self))
    }
}

impl PagedDocumentProvider for HayroPdf {
    fn extensions(&self) -> Vec<String> {
        vec!["pdf".into()]
    }

    fn opener(&self) -> PagedOpener {
        #[cfg(feature = "docs-pdf")]
        return Arc::new(super::hayro_pdf::open);
        #[cfg(not(feature = "docs-pdf"))]
        Arc::new(|_, _, _| Err(left_out()))
    }
}

/// As planilhas pelo `calamine`, como componente: o provedor de planilhas padrão do `DocViewer`
/// (sem provedor ligado, o visualizador já usa este).
#[derive(Default)]
pub struct CalamineSheets;

impl Component for CalamineSheets {
    fn class_name(&self) -> &'static str {
        "CalamineSheets"
    }

    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::Spreadsheet(self))
    }
}

/// As extensões que o `CalamineSheets` lê.
pub const SHEET_EXTENSIONS: [&str; 7] = ["xlsx", "xlsm", "xls", "xlsb", "ods", "csv", "tsv"];

impl SpreadsheetProvider for CalamineSheets {
    fn extensions(&self) -> Vec<String> {
        SHEET_EXTENSIONS.iter().map(|e| e.to_string()).collect()
    }

    fn sheet_reader(&self) -> SheetReader {
        #[cfg(feature = "docs-sheets")]
        return Arc::new(super::calamine_sheets::read_workbook);
        #[cfg(not(feature = "docs-sheets"))]
        Arc::new(|_, _, _| Err(left_out()))
    }
}

/// Os textos DOCX e ODT, como componente: o provedor de textos padrão do `DocViewer` (sem
/// provedor ligado, o visualizador já usa este).
#[derive(Default)]
pub struct OfficeText;

impl Component for OfficeText {
    fn class_name(&self) -> &'static str {
        "OfficeText"
    }

    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::TextDocument(self))
    }
}

impl TextDocumentProvider for OfficeText {
    fn extensions(&self) -> Vec<String> {
        vec!["docx".into(), "odt".into()]
    }

    fn text_reader(&self) -> TextReader {
        #[cfg(feature = "docs-text")]
        return Arc::new(super::office_text::read_text);
        #[cfg(not(feature = "docs-text"))]
        Arc::new(|_, _, _| Err(left_out()))
    }
}

/// A recusa do leitor que ficou fora do app.
#[cfg(not(all(feature = "docs-pdf", feature = "docs-sheets", feature = "docs-text")))]
fn left_out() -> aylis_core::providers::DocumentError {
    aylis_core::providers::DocumentError::missing(aylis_core::messages::t("a leitura de documentos ficou fora deste app: ligue a feature `docview` do aylis"))
}
