//! Os leitores padrão do `DocViewer` pelos contratos de `aylis_core::providers::documents`: o
//! PDF pelo `HayroPdf`, as planilhas pelo `CalamineSheets` (os valores de todos os formatos e,
//! do XLSX, os estilos, as mescladas e as larguras) e os textos pelo `OfficeText`. Os documentos
//! de exemplo são os de `crates/aylis-docview/tests/data` (gerados por `aylis-tool test-docs`);
//! a planilha com estilos é montada aqui.

use std::sync::Arc;
use std::time::Duration;

use aylis_core::Component;
use aylis_core::providers::*;
use aylis_core::{Color, Ui};
use aylis_providers::docs::{calamine_sheets, hayro_pdf, office_text};
use aylis_providers::{CalamineSheets, HayroPdf, OfficeText};

fn data(name: &str) -> Vec<u8> {
    std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../aylis-docview/tests/data").join(name)).unwrap()
}

#[test]
fn the_pdf_opens_measures_renders_and_gives_the_text() {
    let (tx, rx) = std::sync::mpsc::channel();
    let tx = std::sync::Mutex::new(tx);
    let events: PagedEvents = Arc::new(move |e| {
        let _ = tx.lock().unwrap().send(e);
    });
    let open = HayroPdf.opener();
    let doc = open(Arc::new(data("sample.pdf")), &PagedOptions::default(), events).unwrap();
    assert_eq!(doc.page_sizes(), Some(&[(612.0, 792.0), (612.0, 792.0)][..]));
    // Fora do navegador a página chega pelos eventos, de outra thread.
    assert!(doc.request_page(0, 1.0).is_none());
    let Ok(PagedEvent::Page(page)) = rx.recv_timeout(Duration::from_secs(20)) else { panic!("a página desenhada") };
    assert_eq!((page.page, page.scale, page.width, page.height), (0, 1.0, 612, 792));
    let px = |x: u32, y: u32| {
        let i = ((y * page.width + x) * 4) as usize;
        [page.rgba[i], page.rgba[i + 1], page.rgba[i + 2]]
    };
    // O retângulo azul (72..372 x, 600..660 em coordenadas do PDF, de baixo para cima).
    let [r, g, b] = px(200, 792 - 630);
    assert!(b > 200 && r < 80, "azul: {:?}", (r, g, b));
    assert!((72..400).any(|x| px(x, 792 - 725)[0] < 100), "o texto apareceu");
    assert_eq!(px(5, 5), [255, 255, 255]);
    // O texto com a caixa de cada letra, na ordem de leitura.
    let chars = doc.page_text(0).expect("o hayro dá o texto na hora");
    assert!(!chars.is_empty());
    assert!(chars.iter().all(|c| c.rect.width > 0.0 && c.rect.height > 0.0));
    assert!(!join_page_text(&chars).trim().is_empty());
}

#[test]
fn a_broken_or_encrypted_pdf_says_why() {
    let open = HayroPdf.opener();
    let err = open(Arc::new(b"isto nao e um PDF".to_vec()), &PagedOptions::default(), Arc::new(|_| {})).err().unwrap();
    assert_eq!(err.kind, DocumentFailure::Corrupt);
}

#[test]
fn huge_pdf_pages_are_rendered_smaller() {
    let pdf = hayro::hayro_syntax::Pdf::new(data("sample.pdf")).unwrap();
    // Com zoom 10, a página daria 6120 × 7920 (48 MP); com 1 MP de limite, cabe nele.
    let page = hayro_pdf::render_page(&pdf, 0, 10.0, 1_000_000.0).unwrap();
    assert!((page.width as u64 * page.height as u64) <= 1_010_000, "{} × {}", page.width, page.height);
    assert_eq!(page.rgba.len(), (page.width * page.height * 4) as usize);
}

#[test]
fn xlsx_sheets_and_values() {
    let book = calamine_sheets::read_workbook(&data("sample.xlsx"), "xlsx", calamine_sheets::MAX_SHEETS).unwrap();
    assert_eq!(book.sheets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Vendas", "Clientes"]);
    let row: Vec<&str> = book.sheets[0].rows[1].iter().map(|c| c.text.as_str()).collect();
    assert_eq!(row, ["Caneta", "10", "2.5"]);
    assert_eq!(book.sheets[0].rows[1][1].kind, CellKind::Number);
    assert_eq!(book.sheets[0].rows[1][0].kind, CellKind::Text);
    assert_eq!(book.sheets[1].text(1, 0), "Ana");
    assert_eq!(book.sheets[1].text(1, 1), "Recife");
}

#[test]
fn csv_is_read_without_styles() {
    let reader = CalamineSheets.sheet_reader();
    let book = reader("nome;valor\nAna;10\n".as_bytes(), "csv", 1024).unwrap();
    assert_eq!(book.sheets[0].text(1, 1), "10");
    assert!(book.styles.is_empty() && book.sheets[0].merged.is_empty());
}

/// Uma planilha com estilos: o título mesclado em A1:C1 (negrito, branco sobre azul, centro),
/// um valor em vermelho itálico sublinhado com borda, um tachado maior, um texto à direita e a
/// coluna B larga. A partir de B5, um valor fora de A1 (a posição real tem de ser mantida).
fn styled_xlsx() -> Vec<u8> {
    use rust_xlsxwriter::{Color as X, Format, FormatAlign, FormatBorder, FormatUnderline, Workbook};
    let mut book = Workbook::new();
    let ws = book.add_worksheet();
    ws.set_name("Resumo").unwrap();
    let title = Format::new().set_bold().set_font_color(X::White).set_background_color(X::RGB(0x1F4E78)).set_align(FormatAlign::Center);
    ws.merge_range(0, 0, 0, 2, "Título", &title).unwrap();
    let red = Format::new().set_italic().set_underline(FormatUnderline::Single).set_font_color(X::RGB(0xFF0000)).set_border_bottom(FormatBorder::Medium);
    ws.write_number_with_format(1, 0, 42.0, &red).unwrap();
    let strike = Format::new().set_font_strikethrough().set_font_size(16);
    ws.write_string_with_format(1, 1, "riscado", &strike).unwrap();
    let right = Format::new().set_align(FormatAlign::Right).set_align(FormatAlign::Top).set_text_wrap();
    ws.write_string_with_format(1, 2, "direita", &right).unwrap();
    ws.write_string(4, 1, "longe").unwrap();
    ws.set_column_width(1, 30).unwrap();
    book.save_to_buffer().unwrap()
}

#[test]
fn xlsx_styles_merges_and_widths() {
    let book = calamine_sheets::read_workbook(&styled_xlsx(), "xlsx", calamine_sheets::MAX_SHEETS).unwrap();
    let sheet = &book.sheets[0];
    assert_eq!(sheet.name, "Resumo");
    assert_eq!(sheet.merged, vec![CellRange::new(0, 0, 0, 2)]);
    assert_eq!(sheet.merge_at(0, 2), Some(&CellRange::new(0, 0, 0, 2)));
    // O título: negrito, branco sobre azul, no centro.
    let title = book.style(sheet.rows[0][0].style);
    assert!(title.font.bold);
    assert_eq!(title.font.color, Some(Color::rgb(255, 255, 255)));
    assert_eq!(title.fill, Some(Color::rgb(0x1F, 0x4E, 0x78)));
    assert_eq!(title.h_align, CellHAlign::Center);
    // O número: itálico, sublinhado, vermelho, borda de baixo média.
    let cell = &sheet.rows[1][0];
    assert_eq!((cell.text.as_str(), cell.kind), ("42", CellKind::Number));
    let red = book.style(cell.style);
    assert!(red.font.italic && red.font.underline && !red.font.bold);
    assert_eq!(red.font.color, Some(Color::rgb(255, 0, 0)));
    assert_eq!(red.borders.bottom.map(|b| b.line), Some(BorderLine::Medium));
    assert!(red.borders.top.is_none() && red.fill.is_none());
    // O tachado com a fonte maior; a cor "automática" (a do padrão) fica sem cor.
    let strike = book.style(sheet.rows[1][1].style);
    assert!(strike.font.strike);
    assert_eq!(strike.font.size, Some(16.0));
    assert_eq!(strike.font.color, None);
    let right = book.style(sheet.rows[1][2].style);
    assert_eq!((right.h_align, right.v_align, right.wrap), (CellHAlign::Right, CellVAlign::Top, true));
    // Sem estilo: o padrão (índice 0).
    assert_eq!(sheet.text(4, 1), "longe", "a posição real da célula");
    assert_eq!(book.style(sheet.rows[4][1].style).font.bold, false);
    // A largura da coluna B, do arquivo (30 caracteres); a A não foi dita.
    assert!(matches!(sheet.column_widths.get(1), Some(Some(w)) if (200.0..230.0).contains(w)), "{:?}", sheet.column_widths);
    assert_eq!(sheet.column_widths.first().copied().flatten(), None);
}

#[test]
fn docx_text_with_runs() {
    let doc = office_text::read_text(&data("sample.docx"), "docx", office_text::MAX_DOCUMENT).unwrap();
    let TextBlock::Paragraph(title) = &doc.blocks[0] else { panic!("{:?}", doc.blocks[0]) };
    assert_eq!((title.text().as_str(), title.level), ("Contrato", 1));
    let TextBlock::Paragraph(body) = &doc.blocks[1] else { panic!("{:?}", doc.blocks[1]) };
    assert_eq!((body.text().as_str(), body.level), ("Este documento foi aberto pelo aylis, sem o Word.", 0));
    let TextBlock::Table(rows) = &doc.blocks[2] else { panic!("{:?}", doc.blocks[2]) };
    let texts: Vec<Vec<String>> = rows.iter().map(|r| r.iter().map(TableCell::text).collect()).collect();
    assert_eq!(texts, vec![vec!["Item", "Preço"], vec!["Licença", "100"]]);
}

/// Um ZIP pequeno com uma entrada de `size` bytes de zeros (comprime ~1000:1).
fn zip_bomb(entry: &str, size: usize) -> Vec<u8> {
    use std::io::Write;
    let mut out = std::io::Cursor::new(Vec::new());
    let mut zip = zip::ZipWriter::new(&mut out);
    zip.start_file(entry, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).unwrap();
    let chunk = vec![0u8; 1024 * 1024];
    for _ in 0..size / chunk.len() {
        zip.write_all(&chunk).unwrap();
    }
    zip.finish().unwrap();
    out.into_inner()
}

#[test]
fn zip_bombs_are_refused() {
    let mb = 1024 * 1024;
    let docx = zip_bomb("word/document.xml", 20 * mb);
    assert!(docx.len() < mb, "a bomba é pequena: {} bytes", docx.len());
    let err = office_text::read_text(&docx, "docx", 10 * mb).unwrap_err();
    assert_eq!(err.kind, DocumentFailure::TooBig, "{err}");
    let xlsx = zip_bomb("xl/worksheets/sheet1.xml", 20 * mb);
    let err = calamine_sheets::read_workbook(&xlsx, "xlsx", 10 * mb).unwrap_err();
    assert_eq!(err.kind, DocumentFailure::TooBig, "{err}");
    // A razão absurda também barra, mesmo dentro do tamanho.
    assert!(calamine_sheets::read_workbook(&xlsx, "xlsx", 100 * mb).is_err());
    // Os documentos normais continuam abrindo com os limites padrão.
    assert!(office_text::read_text(&data("sample.docx"), "docx", office_text::MAX_DOCUMENT).is_ok());
    assert!(calamine_sheets::read_workbook(&data("sample.xlsx"), "xlsx", calamine_sheets::MAX_SHEETS).is_ok());
}

#[test]
fn the_readers_are_components_and_the_defaults_are_installed() {
    assert!(matches!(HayroPdf.provided(), Some(Provided::PagedDocument(p)) if p.extensions() == ["pdf"]));
    assert!(matches!(CalamineSheets.provided(), Some(Provided::Spreadsheet(p)) if p.extensions().contains(&"ods".to_string())));
    assert!(matches!(OfficeText.provided(), Some(Provided::TextDocument(p)) if p.extensions() == ["docx", "odt"]));
    let mut ui = Ui::new();
    aylis_providers::install_documents(&mut ui);
    let services = ui.services();
    assert!(services.paged_document.is_some() && services.spreadsheet.is_some() && services.text_document.is_some());
    // O registro põe as classes na paleta (aba "Providers") e os padrões.
    let mut ui = Ui::new();
    aylis_providers::register(&mut ui);
    for class in ["HayroPdf", "CalamineSheets", "OfficeText"] {
        assert!(ui.create(class, None).is_ok(), "{class}");
    }
    assert!(ui.services().spreadsheet.is_some());
}
