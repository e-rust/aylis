//! Os textos DOCX e ODT por um leitor próprio (o XML de dentro do zip, pelo `quick-xml`): o
//! provedor de textos padrão do `DocViewer`. Do DOCX saem os trechos com negrito, itálico,
//! sublinhado, tachado, cor e tamanho; do ODT, o texto de cada parágrafo (os estilos do ODT
//! ficam em outra parte do arquivo).

use std::io::{Cursor, Read};

use aylis_core::providers::{DocumentError, Paragraph, RunFormat, TableCell, TextBlock, TextDocument, TextRun};
use aylis_core::Color;

/// O padrão do maior texto descompactado de um DOCX ou ODT.
pub const MAX_DOCUMENT: usize = 64 * 1024 * 1024;

fn zip_entry(bytes: &[u8], name: &str, max: usize) -> Result<String, DocumentError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| DocumentError::corrupt(e.to_string()))?;
    let file = archive.by_name(name).map_err(|_| DocumentError::corrupt(format!("{name} não encontrado no arquivo")))?;
    // O tamanho declarado pode mentir: a leitura também para no limite.
    if file.size() > max as u64 {
        return Err(DocumentError::too_big());
    }
    let mut xml = Vec::new();
    file.take(max as u64 + 1).read_to_end(&mut xml).map_err(|e| DocumentError::corrupt(e.to_string()))?;
    if xml.len() > max {
        return Err(DocumentError::too_big());
    }
    decode(xml)
}

/// O XML como texto: UTF-8, UTF-16 (com a marca do começo) ou Latin-1/Windows-1252, quando a
/// declaração diz (`encoding="ISO-8859-1"`) ou os bytes não são UTF-8 e ela não diz nada.
fn decode(bytes: Vec<u8>) -> Result<String, DocumentError> {
    if let [a, b, rest @ ..] = bytes.as_slice()
        && matches!((a, b), (0xFF, 0xFE) | (0xFE, 0xFF))
    {
        let little = *a == 0xFF;
        let units: Vec<u16> = rest.chunks_exact(2).map(|c| if little { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        return String::from_utf16(&units).map_err(|e| DocumentError::corrupt(e.to_string()));
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(200)]).to_ascii_lowercase();
    let declared = head
        .split_once("?>")
        .and_then(|(declaration, _)| declaration.split_once("encoding"))
        .and_then(|(_, rest)| rest.split(['"', '\'']).nth(1).map(str::to_string));
    let latin = |name: &str| ["iso-8859-1", "latin1", "latin-1", "windows-1252", "cp1252"].contains(&name);
    if declared.as_deref().is_some_and(latin) {
        return Ok(windows_1252(&bytes));
    }
    match String::from_utf8(bytes) {
        Ok(text) => Ok(text),
        Err(e) if declared.is_none() => Ok(windows_1252(e.as_bytes())),
        Err(e) => Err(DocumentError::corrupt(e.to_string())),
    }
}

/// O Windows-1252 (o Latin-1 com as aspas curvas, o travessão e o euro na faixa 0x80 a 0x9F).
fn windows_1252(bytes: &[u8]) -> String {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    bytes.iter().map(|&b| if (0x80..0xA0).contains(&b) { HIGH[usize::from(b) - 0x80] } else { char::from(b) }).collect()
}

/// O documento acabou antes de fechar tudo, ou nem é um documento: o leitor de XML só acusa o
/// fecho trocado, e o texto cortado abria vazio.
fn check_end(depth: usize, seen_body: bool, body: &str) -> Result<(), String> {
    if !seen_body {
        return Err(format!("o documento não tem o texto ({body})"));
    }
    if depth > 0 {
        return Err("o documento está incompleto: o XML acaba no meio".into());
    }
    Ok(())
}

/// Lê um texto (DOCX ou ODT), com o maior texto descompactado (`max` bytes).
pub fn read_text(bytes: &[u8], extension: &str, max: usize) -> Result<TextDocument, DocumentError> {
    let blocks = if extension == "odt" { odt(&zip_entry(bytes, "content.xml", max)?) } else { docx(&zip_entry(bytes, "word/document.xml", max)?) };
    blocks.map(|blocks| TextDocument { blocks }).map_err(DocumentError::corrupt)
}

fn local(name: &str) -> &str {
    name.split_once(':').map_or(name, |(_, local)| local)
}

fn attr(e: &quick_xml::events::BytesStart, key: &str) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| local(a.key.as_ref()) == key)
        .and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok().map(|v| v.into_owned()))
}

/// Uma referência no texto (`&amp;`, `&#233;`): o quick-xml entrega à parte.
fn push_ref(out: &mut String, r: &quick_xml::events::BytesRef) {
    if let Ok(s) = quick_xml::escape::unescape(&format!("&{};", r.xml10_content())) {
        out.push_str(&s);
    }
}

/// Nível de título pelo estilo (`Heading1`, `Ttulo1`, `Title`...).
fn heading_level(style: &str) -> u8 {
    let lower = style.to_lowercase();
    if lower == "title" || lower == "titulo" || lower == "ttulo" {
        return 1;
    }
    if lower.starts_with("heading") || lower.starts_with("ttulo") || lower.starts_with("titulo") {
        return lower.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(1).clamp(1, 6);
    }
    0
}

/// Uma propriedade ligada do DOCX (`<w:b/>`, `<w:b w:val="1"/>`; `0`/`false`/`none` desliga).
fn on(e: &quick_xml::events::BytesStart) -> bool {
    attr(e, "val").is_none_or(|v| !matches!(v.as_str(), "0" | "false" | "off" | "none"))
}

/// Junta o trecho ao parágrafo (com o anterior, se a formatação for a mesma).
fn push_run(p: &mut Paragraph, text: String, format: &RunFormat) {
    if text.is_empty() {
        return;
    }
    match p.runs.last_mut() {
        Some(last) if last.format == *format => last.text.push_str(&text),
        _ => p.runs.push(TextRun { text, format: format.clone() }),
    }
}

/// Uma tabela sendo lida: as linhas, a linha atual e a célula atual.
#[derive(Default)]
struct Table {
    rows: Vec<Vec<TableCell>>,
    row: Vec<TableCell>,
    cell: TableCell,
}

fn docx(xml: &str) -> Result<Vec<TextBlock>, String> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut blocks = Vec::new();
    let mut para = Paragraph::default();
    let (mut run, mut format) = (String::new(), RunFormat::default());
    let (mut in_text, mut in_run, mut in_props) = (false, false, false);
    let mut tables: Vec<Table> = Vec::new();
    let (mut depth, mut seen_body) = (0usize, false);
    loop {
        let event = reader.read_event().map_err(|e| e.to_string())?;
        track(&event, &mut depth, &mut seen_body, "body");
        match event {
            Event::Start(e) | Event::Empty(e) if local(e.name().as_ref()) == "pStyle" => {
                para.level = attr(&e, "val").map_or(0, |s| heading_level(&s));
            }
            // A formatação do trecho (`w:rPr` dentro de `w:r`; o do parágrafo é da marca dele).
            Event::Start(e) | Event::Empty(e) if in_run && in_props => match local(e.name().as_ref()) {
                "b" => format.bold = on(&e),
                "i" => format.italic = on(&e),
                "u" => format.underline = on(&e),
                "strike" | "dstrike" => format.strike = on(&e),
                "color" => format.color = attr(&e, "val").filter(|v| v.len() == 6).and_then(|v| Color::from_hex(&format!("#{v}"))),
                "sz" => format.size = attr(&e, "val").and_then(|v| v.parse::<f32>().ok()).map(|half| half / 2.0),
                "rFonts" => format.name = attr(&e, "ascii").or_else(|| attr(&e, "hAnsi")),
                _ => {}
            },
            Event::Start(e) => match local(e.name().as_ref()) {
                "t" => in_text = true,
                "r" => {
                    in_run = true;
                    format = RunFormat::default();
                    run.clear();
                }
                "rPr" => in_props = true,
                "tbl" => tables.push(Table::default()),
                "p" => para = Paragraph::default(),
                _ => {}
            },
            Event::Empty(e) => match local(e.name().as_ref()) {
                "tab" => run.push('\t'),
                "br" => run.push('\n'),
                _ => {}
            },
            Event::Text(t) if in_text => run.push_str(&t.xml10_content()),
            Event::GeneralRef(r) if in_text => push_ref(&mut run, &r),
            Event::End(e) => match local(e.name().as_ref()) {
                "t" => in_text = false,
                "rPr" => in_props = false,
                "r" => {
                    in_run = false;
                    push_run(&mut para, std::mem::take(&mut run), &format);
                }
                "p" => {
                    let p = std::mem::take(&mut para);
                    match tables.last_mut() {
                        Some(t) => t.cell.paragraphs.push(p),
                        None => blocks.push(TextBlock::Paragraph(p)),
                    }
                }
                "tc" => {
                    if let Some(t) = tables.last_mut() {
                        let cell = std::mem::take(&mut t.cell);
                        t.row.push(cell);
                    }
                }
                "tr" => {
                    if let Some(t) = tables.last_mut() {
                        let row = std::mem::take(&mut t.row);
                        t.rows.push(row);
                    }
                }
                "tbl" => {
                    if let Some(t) = tables.pop() {
                        blocks.push(TextBlock::Table(t.rows));
                    }
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    check_end(depth, seen_body, "w:body")?;
    Ok(blocks)
}

/// Quantas tags estão abertas, e se a do texto (`body`) apareceu.
fn track(event: &quick_xml::events::Event, depth: &mut usize, seen_body: &mut bool, body: &str) {
    use quick_xml::events::Event;
    match event {
        Event::Start(e) => {
            *depth += 1;
            *seen_body |= local(e.name().as_ref()) == body;
        }
        Event::Empty(e) => *seen_body |= local(e.name().as_ref()) == body,
        Event::End(_) => *depth = depth.saturating_sub(1),
        _ => {}
    }
}

fn odt(xml: &str) -> Result<Vec<TextBlock>, String> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut blocks = Vec::new();
    let mut stack: Vec<(String, u8)> = Vec::new();
    let mut tables: Vec<Table> = Vec::new();
    let (mut depth, mut seen_body) = (0usize, false);
    loop {
        let event = reader.read_event().map_err(|e| e.to_string())?;
        track(&event, &mut depth, &mut seen_body, "text");
        match event {
            Event::Start(e) => match local(e.name().as_ref()) {
                "p" => stack.push((String::new(), 0)),
                "h" => stack.push((String::new(), attr(&e, "outline-level").and_then(|l| l.parse().ok()).unwrap_or(1))),
                "table" => tables.push(Table::default()),
                _ => {}
            },
            Event::Empty(e) => {
                if let Some((t, _)) = stack.last_mut() {
                    match local(e.name().as_ref()) {
                        "tab" => t.push('\t'),
                        "line-break" => t.push('\n'),
                        "s" => t.push(' '),
                        _ => {}
                    }
                }
            }
            Event::Text(t) => {
                if let Some((text, _)) = stack.last_mut() {
                    text.push_str(&t.xml10_content());
                }
            }
            Event::GeneralRef(r) => {
                if let Some((text, _)) = stack.last_mut() {
                    push_ref(text, &r);
                }
            }
            Event::End(e) => match local(e.name().as_ref()) {
                "p" | "h" => {
                    if let Some((text, level)) = stack.pop() {
                        let p = Paragraph::plain(text, level);
                        match tables.last_mut() {
                            Some(t) => t.cell.paragraphs.push(p),
                            None => blocks.push(TextBlock::Paragraph(p)),
                        }
                    }
                }
                "table-cell" => {
                    if let Some(t) = tables.last_mut() {
                        let cell = std::mem::take(&mut t.cell);
                        t.row.push(cell);
                    }
                }
                "table-row" => {
                    if let Some(t) = tables.last_mut() {
                        let row = std::mem::take(&mut t.row);
                        t.rows.push(row);
                    }
                }
                "table" => {
                    if let Some(t) = tables.pop() {
                        blocks.push(TextBlock::Table(t.rows));
                    }
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    check_end(depth, seen_body, "office:text")?;
    Ok(blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(blocks: &[TextBlock]) -> Vec<(String, u8)> {
        blocks
            .iter()
            .map(|b| match b {
                TextBlock::Paragraph(p) => (p.text(), p.level),
                TextBlock::Table(rows) => (rows.iter().map(|r| r.iter().map(TableCell::text).collect::<Vec<_>>().join("|")).collect::<Vec<_>>().join("/"), 99),
            })
            .collect()
    }

    #[test]
    fn entities_in_the_text_and_in_attributes_are_resolved() {
        let docx_xml = r#"<w:document xmlns:w="w"><w:body><w:p><w:pPr><w:pStyle w:val="Heading&#50;"/></w:pPr><w:r><w:t>Caf&#233; &amp; p&#xE3;o &lt;3</w:t></w:r></w:p></w:body></w:document>"#;
        assert_eq!(texts(&docx(docx_xml).unwrap()), vec![("Café & pão <3".into(), 2)]);
        let odt_xml = r#"<office:text xmlns:office="o" xmlns:text="t"><text:p>A &amp; B&#33;</text:p></office:text>"#;
        assert_eq!(texts(&odt(odt_xml).unwrap()), vec![("A & B!".into(), 0)]);
    }

    #[test]
    fn docx_paragraphs_headings_and_tables() {
        let xml = r#"<w:document xmlns:w="x"><w:body>
            <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Relatório</w:t></w:r></w:p>
            <w:p><w:r><w:t xml:space="preserve">Olá </w:t></w:r><w:r><w:t>mundo &amp; cia</w:t></w:r></w:p>
            <w:tbl><w:tr><w:tc><w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>B</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
        </w:body></w:document>"#;
        let blocks = docx(xml).unwrap();
        assert_eq!(texts(&blocks), vec![("Relatório".into(), 1), ("Olá mundo & cia".into(), 0), ("A|B".into(), 99)]);
        // Os dois trechos sem formatação viram um só.
        assert!(matches!(&blocks[1], TextBlock::Paragraph(p) if p.runs.len() == 1));
    }

    #[test]
    fn docx_runs_keep_their_format() {
        let xml = r#"<w:document xmlns:w="x"><w:body><w:p>
            <w:pPr><w:rPr><w:b/></w:rPr></w:pPr>
            <w:r><w:t xml:space="preserve">normal </w:t></w:r>
            <w:r><w:rPr><w:b/><w:i w:val="1"/><w:u w:val="single"/><w:color w:val="FF0000"/><w:sz w:val="28"/></w:rPr><w:t>forte</w:t></w:r>
            <w:r><w:rPr><w:b w:val="0"/><w:strike/><w:color w:val="auto"/></w:rPr><w:t> riscado</w:t></w:r>
        </w:p></w:body></w:document>"#;
        let blocks = docx(xml).unwrap();
        let TextBlock::Paragraph(p) = &blocks[0] else { panic!("{blocks:?}") };
        assert_eq!(p.runs.len(), 3, "{p:?}");
        assert!(p.runs[0].format.is_plain(), "a marca do parágrafo não formata o trecho");
        let f = &p.runs[1].format;
        assert!(f.bold && f.italic && f.underline && !f.strike);
        assert_eq!((f.color, f.size), (Some(Color::rgb(255, 0, 0)), Some(14.0)));
        let f = &p.runs[2].format;
        assert!(!f.bold && f.strike && f.color.is_none());
    }

    #[test]
    fn odt_paragraphs_headings_and_cells_with_two_paragraphs() {
        let xml = r#"<office:document-content xmlns:office="o" xmlns:text="t" xmlns:table="b"><office:body><office:text>
            <text:h text:outline-level="2">Seção</text:h><text:p>Linha<text:s/>um</text:p>
            <table:table><table:table-row><table:table-cell><text:p>a</text:p><text:p>b</text:p></table:table-cell><table:table-cell><text:p>c</text:p></table:table-cell></table:table-row></table:table>
        </office:text></office:body></office:document-content>"#;
        assert_eq!(texts(&odt(xml).unwrap()), vec![("Seção".into(), 2), ("Linha um".into(), 0), ("a\nb|c".into(), 99)]);
    }
}
