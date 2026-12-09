//! Os leitores de documentos do `DocViewer` (decidido em 09/12: o visualizador é só a vista e
//! quem lê é um provedor trocável, pelos contratos de `aylis_core::providers::documents`). Cada
//! motor fica atrás da feature dele, e o app só leva o que liga:
//!
//! - [`HayroPdf`] (feature `docs-pdf`): o PDF pelo `hayro`;
//! - [`CalamineSheets`] (feature `docs-sheets`): XLSX, XLSM, XLS, XLSB e ODS pelo `calamine`,
//!   e o CSV, com os estilos, as mescladas e as larguras do XLSX;
//! - [`OfficeText`] (feature `docs-text`): DOCX e ODT, com os trechos formatados do DOCX.
//!
//! Ligado no `DocViewer` (`paged_provider`, `sheet_provider`, `text_provider`), vale o
//! provedor; sem ele, o padrão que [`install_documents`] põe em `Services`.

#[cfg(feature = "docs-sheets")]
pub mod calamine_sheets;
#[cfg(feature = "docs-pdf")]
pub mod hayro_pdf;
#[cfg(feature = "docs-text")]
pub mod office_text;

#[cfg(feature = "docs-sheets")]
pub use calamine_sheets::CalamineSheets;
#[cfg(feature = "docs-pdf")]
pub use hayro_pdf::HayroPdf;
#[cfg(feature = "docs-text")]
pub use office_text::OfficeText;

use aylis_core::Ui;

/// Põe os leitores padrão do `DocViewer` em `Services` (os que não estiverem lá): o que o
/// visualizador usa sem provedor ligado. O [`register`](crate::register) e a partida do app
/// chamam; um teste sem registro chama direto.
pub fn install_documents(ui: &mut Ui) {
    let _services = ui.services_mut();
    #[cfg(feature = "docs-pdf")]
    if _services.paged_document.is_none() {
        _services.paged_document = Some(Box::new(HayroPdf));
    }
    #[cfg(feature = "docs-sheets")]
    if _services.spreadsheet.is_none() {
        _services.spreadsheet = Some(Box::new(CalamineSheets));
    }
    #[cfg(feature = "docs-text")]
    if _services.text_document.is_none() {
        _services.text_document = Some(Box::new(OfficeText));
    }
}

/// Registra as classes dos leitores (aba "Providers") e põe os padrões.
pub fn register_documents(ui: &mut Ui) {
    #[cfg(feature = "docs-pdf")]
    ui.register_class::<HayroPdf>("Providers");
    #[cfg(feature = "docs-sheets")]
    ui.register_class::<CalamineSheets>("Providers");
    #[cfg(feature = "docs-text")]
    ui.register_class::<OfficeText>("Providers");
    install_documents(ui);
}
