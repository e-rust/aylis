//! # aylis-docview
//!
//! O componente [`DocViewer`]: mostra documentos dentro do form, sem programa externo. É só a
//! vista (as páginas, a grade da planilha, o texto, a seleção, o zoom e a cópia); quem lê cada
//! formato é um provedor trocável, pelos contratos de `aylis_core::providers::documents`:
//!
//! | Formato | Contrato | Provedor padrão (`aylis-providers`) |
//! |---|---|---|
//! | PDF | `PagedDocumentProvider` (`paged_provider`) | `HayroPdf`: cada página rasterizada numa thread, na escala da tela |
//! | XLSX, XLSM, XLS, XLSB, ODS, CSV, TSV | `SpreadsheetProvider` (`sheet_provider`) | `CalamineSheets`: abas, e do XLSX os estilos, as mescladas e as larguras |
//! | DOCX, ODT | `TextDocumentProvider` (`text_provider`) | `OfficeText`: parágrafos, títulos e tabelas (sem imagens) |
//! | DOC, PPTX e os outros do Office | `DocumentConverterProvider` (`provider`) | o `OfficeConverter` (o Office ou o LibreOffice instalado converte para PDF) |
//!
//! Sem provedor ligado vale o padrão de `Services` (o `aylis-providers` põe os dele ao
//! registrar; sem nenhum, o formato não é suportado). A cópia de uma planilha grava o texto
//! (células por tabulação) e uma tabela HTML com a formatação ([`html::sheet_html`]).
//!
//! O `on_page_change` (a página, a partir de 0) e o `on_zoom_change` avisam o que a roda, a
//! pinça, as teclas e os métodos (`go_to_page`, `next_page`, `zoom_in`...) mudaram. O
//! `on_error` traz a mensagem para o usuário (sem o caminho), e o `error_kind`, o tipo.

pub mod html;
mod viewer;

pub use viewer::{DocErrorKind, DocViewer, MAX_DOCUMENT, MAX_SHEETS};

/// Registra o `DocViewer` na paleta (categoria "Additional").
pub fn register(ui: &mut aylis_core::Ui) {
    ui.register_class::<DocViewer>("Additional");
}
