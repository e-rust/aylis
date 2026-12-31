//! As planilhas pelo `calamine` (XLSX, XLSM, XLS, XLSB, ODS) e o CSV por um leitor próprio: o
//! provedor de planilhas padrão do `DocViewer`. Do XLSX saem também os estilos (lidos na mesma
//! passada dos valores), as mescladas e as larguras das colunas; do XLS, as mescladas; dos
//! outros formatos, só os valores (o `calamine` não lê mais que isso deles).

use std::io::{Cursor, Read};

use aylis_core::Color;
use aylis_core::providers::{
    BorderLine, CellBorder, CellBorders, CellHAlign, CellKind, CellRange, CellStyle, CellVAlign, DocumentError, RunFormat, Sheet,
    SheetCell, Workbook,
};
use calamine::{Data, DataRef, Reader};

/// O padrão do maior conteúdo descompactado de uma planilha (todas as entradas do ZIP).
pub const MAX_SHEETS: usize = 256 * 1024 * 1024;
/// Acima desta razão entre descompactado e compactado, o ZIP é tratado como bomba.
pub const MAX_RATIO: u64 = 100;

/// Uma bomba de ZIP é recusada pelo índice (sem descompactar nada): o total descompactado
/// acima de `max` ou uma razão absurda de compressão.
pub(crate) fn check_zip(bytes: &[u8], max: usize) -> Result<(), DocumentError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| DocumentError::corrupt(e.to_string()))?;
    let (mut total, mut packed) = (0u64, 0u64);
    for i in 0..archive.len() {
        let entry = archive.by_index_raw(i).map_err(|e| DocumentError::corrupt(e.to_string()))?;
        total = total.saturating_add(entry.size());
        packed = packed.saturating_add(entry.compressed_size());
    }
    if total > max as u64 || total > packed.max(1).saturating_mul(MAX_RATIO).max(1024 * 1024) {
        return Err(DocumentError::too_big());
    }
    Ok(())
}

/// Lê uma planilha pela extensão, com o maior conteúdo descompactado (`max` bytes). O
/// `calamine` não aceita limite: o índice do ZIP é conferido antes (XLSX, XLSM, XLSB, ODS); o
/// XLS antigo e o CSV, pelo tamanho do arquivo.
pub fn read_workbook(bytes: &[u8], extension: &str, max: usize) -> Result<Workbook, DocumentError> {
    let text = extension == "csv" || extension == "tsv";
    // O CSV pode começar com "PK" (a coluna da chave primária): só o que não é texto é ZIP.
    let zipped = !text && bytes.starts_with(b"PK");
    if zipped {
        check_zip(bytes, max)?;
    } else if bytes.len() > max {
        return Err(DocumentError::too_big());
    }
    if text {
        if is_binary(bytes) {
            return Err(DocumentError::corrupt("não é um arquivo de texto"));
        }
        return Ok(Workbook { sheets: vec![Sheet::from_text("CSV", parse_csv(&decode_text(bytes)))], styles: Vec::new() });
    }
    if zipped && matches!(extension, "xlsx" | "xlsm") {
        if let Ok(book) = calamine::Xlsx::new(Cursor::new(bytes)) {
            return read_xlsx(book, bytes);
        }
    }
    read_auto(bytes)
}

fn engine_error(e: impl std::fmt::Display) -> DocumentError {
    let detail = e.to_string();
    if detail.to_ascii_lowercase().contains("password") { DocumentError::password(detail) } else { DocumentError::corrupt(detail) }
}

/// Os formatos sem estilo no `calamine`: os valores de cada aba nas posições da planilha (e as
/// mescladas do XLS).
fn read_auto(bytes: &[u8]) -> Result<Workbook, DocumentError> {
    let mut book = calamine::open_workbook_auto_from_rs(Cursor::new(bytes)).map_err(engine_error)?;
    let names = book.sheet_names().to_vec();
    let mut sheets = Vec::new();
    for name in names {
        let range = book.worksheet_range(&name).map_err(engine_error)?;
        let (top, left) = range.start().map_or((0, 0), |(r, c)| (r as usize, c as usize));
        let mut rows: Vec<Vec<SheetCell>> = (0..top).map(|_| Vec::new()).collect();
        rows.extend(range.rows().map(|r| {
            let mut row = Vec::with_capacity(left + r.len());
            row.resize_with(left, SheetCell::default);
            row.extend(r.iter().map(|c| {
                let (text, kind) = data_text(c);
                SheetCell { text, kind, style: 0 }
            }));
            row
        }));
        let merged = match &book {
            calamine::Sheets::Xls(xls) => xls.merge_cells_by_sheet_name(&name).unwrap_or_default().iter().map(range_of).collect(),
            _ => Vec::new(),
        };
        sheets.push(Sheet { name, rows, merged, ..Default::default() });
    }
    Ok(Workbook { sheets, styles: Vec::new() })
}

fn range_of(d: &calamine::Dimensions) -> CellRange {
    CellRange::new(d.start.0 as usize, d.start.1 as usize, d.end.0 as usize, d.end.1 as usize)
}

/// O XLSX com os estilos: os valores e o estilo de cada célula na mesma passada
/// (`next_cell_with_style_id`), as mescladas e as larguras das colunas.
fn read_xlsx(mut book: calamine::Xlsx<Cursor<&[u8]>>, bytes: &[u8]) -> Result<Workbook, DocumentError> {
    let names = book.sheet_names().to_vec();
    let mut layouts = sheet_layouts(bytes);
    let mut styles: Option<Vec<CellStyle>> = None;
    let mut sheets = Vec::new();
    for name in names {
        let mut rows: Vec<Vec<SheetCell>> = Vec::new();
        {
            let mut reader = match book.worksheet_cells_reader(&name) {
                Ok(r) => r,
                // Uma aba de gráfico não tem células.
                Err(calamine::XlsxError::NotAWorksheet(_)) => {
                    sheets.push(Sheet { name, ..Default::default() });
                    continue;
                }
                Err(e) => return Err(engine_error(e)),
            };
            if styles.is_none() {
                styles = Some(convert_styles(reader.styles()));
            }
            let palette = styles.as_ref().map_or(0, Vec::len);
            let mut width = 0;
            while let Some((cell, style)) = reader.next_cell_with_style_id().map_err(engine_error)? {
                let style = if style < palette { style as u32 } else { 0 };
                let value = cell.get_value();
                // Célula vazia só fica se tiver estilo (um fundo, uma borda).
                if matches!(value, DataRef::Empty) && style == 0 {
                    continue;
                }
                let (text, kind) = data_ref_text(value);
                let (r, c) = cell.get_position();
                let (r, c) = (r as usize, c as usize);
                if rows.len() <= r {
                    rows.resize_with(r + 1, Vec::new);
                }
                let row = &mut rows[r];
                // A linha nova já nasce com a largura das anteriores (sem crescer de 1 em 1).
                if row.capacity() == 0 {
                    row.reserve_exact(width.max(c + 1));
                }
                width = width.max(c + 1);
                if row.len() <= c {
                    row.resize_with(c + 1, SheetCell::default);
                }
                row[c] = SheetCell { text, kind, style };
            }
        }
        let layout = layouts.iter().position(|(n, _)| *n == name).map(|i| layouts.swap_remove(i).1).unwrap_or_default();
        sheets.push(Sheet { name, rows, merged: layout.merged, column_widths: layout.widths, row_heights: Vec::new() });
    }
    Ok(Workbook { sheets, styles: styles.unwrap_or_default() })
}

fn color(c: calamine::Color) -> Color {
    // O canal alfa do arquivo é ignorado pelas planilhas (muitas gravam 00).
    Color::rgb(c.red, c.green, c.blue)
}

/// Os estilos do `calamine` no modelo neutro (o índice continua o mesmo). A cor da fonte igual
/// à do estilo padrão é a "automática": fica sem cor (a do tema).
fn convert_styles(palette: &[calamine::Style]) -> Vec<CellStyle> {
    let automatic = palette.first().and_then(|s| s.font.as_ref()).and_then(|f| f.color);
    palette
        .iter()
        .map(|s| {
            let font = s
                .font
                .as_ref()
                .map(|f| RunFormat {
                    name: f.name.clone(),
                    size: f.size.map(|v| v as f32),
                    bold: f.is_bold(),
                    italic: f.is_italic(),
                    underline: f.has_underline(),
                    strike: f.has_strikethrough(),
                    color: f.color.filter(|c| Some(*c) != automatic).map(color),
                })
                .unwrap_or_default();
            let fill = s.fill.as_ref().filter(|f| f.is_visible()).and_then(|f| f.get_color()).map(color);
            let border = |b: &calamine::Border| {
                use calamine::BorderStyle as B;
                let line = match b.style {
                    B::None => return None,
                    B::Thin => BorderLine::Thin,
                    B::Medium | B::MediumDashDot | B::MediumDashDotDot | B::MediumDashed | B::SlantDashDot => BorderLine::Medium,
                    B::Thick => BorderLine::Thick,
                    B::Double => BorderLine::Double,
                    B::Hair => BorderLine::Hair,
                    B::Dashed | B::DashDot | B::DashDotDot => BorderLine::Dashed,
                    B::Dotted => BorderLine::Dotted,
                    _ => BorderLine::Thin,
                };
                Some(CellBorder { line, color: b.color.map(color) })
            };
            let borders = s
                .borders
                .as_ref()
                .map(|b| CellBorders { left: border(&b.left), right: border(&b.right), top: border(&b.top), bottom: border(&b.bottom) })
                .unwrap_or_default();
            let (h_align, v_align, wrap) = s.alignment.as_ref().map_or((CellHAlign::General, CellVAlign::Bottom, false), |a| {
                use calamine::{HorizontalAlignment as H, VerticalAlignment as V};
                let h = match a.horizontal {
                    H::Left | H::Fill => CellHAlign::Left,
                    H::Center | H::CenterContinuous => CellHAlign::Center,
                    H::Right => CellHAlign::Right,
                    H::Justify | H::Distributed => CellHAlign::Justify,
                    _ => CellHAlign::General,
                };
                let v = match a.vertical {
                    V::Top => CellVAlign::Top,
                    V::Center | V::Justify | V::Distributed => CellVAlign::Center,
                    _ => CellVAlign::Bottom,
                };
                (h, v, a.wrap_text)
            });
            CellStyle { font, fill, borders, h_align, v_align, wrap }
        })
        .collect()
}

/// O que o XLSX guarda fora das células de cada aba.
#[derive(Default)]
struct SheetLayout {
    /// A largura das colunas (`<cols>`, antes do `<sheetData>`), em pixels.
    widths: Vec<Option<f32>>,
    /// As células mescladas (`<mergeCells>`, depois do `<sheetData>`).
    merged: Vec<CellRange>,
}

/// As larguras das colunas (o `calamine` não lê) e as mescladas de cada aba do XLSX, numa
/// descompactação só da aba. As mescladas do `calamine` (`merge_cells_by_sheet_name`)
/// interpretam a aba inteira de novo: numa planilha de 200 mil linhas, quase meio segundo a
/// mais que procurar o `<mergeCells>` depois do `<sheetData>`.
fn sheet_layouts(bytes: &[u8]) -> Vec<(String, SheetLayout)> {
    let Ok(mut archive) = zip::ZipArchive::new(Cursor::new(bytes)) else { return Vec::new() };
    let mut text = |name: &str| -> Option<String> {
        let mut s = String::new();
        archive.by_name(name).ok()?.take(16 * 1024 * 1024).read_to_string(&mut s).ok()?;
        Some(s)
    };
    let (Some(workbook), Some(rels)) = (text("xl/workbook.xml"), text("xl/_rels/workbook.xml.rels")) else { return Vec::new() };
    let targets: Vec<(String, String)> = elements(&rels, "Relationship").into_iter().filter_map(|a| Some((attr(&a, "Id")?, attr(&a, "Target")?))).collect();
    let mut out = Vec::new();
    for sheet in elements(&workbook, "sheet") {
        let (Some(name), Some(rid)) = (attr(&sheet, "name"), attr(&sheet, "r:id").or_else(|| attr(&sheet, "id"))) else { continue };
        let Some((_, target)) = targets.iter().find(|(id, _)| *id == rid) else { continue };
        let path = target.strip_prefix('/').map_or_else(|| format!("xl/{target}"), str::to_string);
        let Ok(mut entry) = archive.by_name(&path) else { continue };
        // O tamanho já foi conferido no índice do ZIP (`check_zip`).
        let mut xml = Vec::with_capacity(entry.size().min(256 * 1024 * 1024) as usize);
        if entry.read_to_end(&mut xml).is_err() {
            continue;
        }
        out.push((name, SheetLayout { widths: sheet_columns(&xml[..]), merged: sheet_merges(&xml) }));
    }
    out
}

/// As mescladas da aba: o `<mergeCells>` fica depois do `<sheetData>`, perto do fim do XML
/// (dentro das células, um `<` viria escapado).
fn sheet_merges(xml: &[u8]) -> Vec<CellRange> {
    use quick_xml::events::Event;
    let rfind = |hay: &[u8], needle: &[u8]| hay.windows(needle.len()).rposition(|w| w == needle);
    let after = rfind(xml, b"</sheetData>").unwrap_or(0);
    let Some(start) = xml[after..].windows(11).position(|w| w == b"<mergeCells").map(|i| after + i) else { return Vec::new() };
    let mut reader = quick_xml::Reader::from_reader(&xml[start..]);
    let mut out = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) if e.local_name().as_ref() == "mergeCell" => {
                let range = e.attributes().flatten().find(|a| a.key.local_name().as_ref() == "ref").and_then(|a| range_ref(&a.value));
                out.extend(range);
            }
            Ok(Event::End(e)) if e.local_name().as_ref() == "mergeCells" => break,
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

/// `A1:C2` → linhas 0..=1, colunas 0..=2 (uma célula só não é mesclagem).
fn range_ref(text: &str) -> Option<CellRange> {
    let (a, b) = text.split_once(':')?;
    let ((r1, c1), (r2, c2)) = (cell_ref(a)?, cell_ref(b)?);
    Some(CellRange::new(r1.min(r2), c1.min(c2), r1.max(r2), c1.max(c2)))
}

/// `AB12` → (11, 27), sem os `$`.
fn cell_ref(text: &str) -> Option<(usize, usize)> {
    let text = text.trim().replace('$', "");
    let digits = text.find(|c: char| c.is_ascii_digit())?;
    let (letters, number) = text.split_at(digits);
    if letters.is_empty() || letters.len() > 3 {
        return None;
    }
    let col = letters.bytes().try_fold(0usize, |acc, b| b.is_ascii_alphabetic().then(|| acc * 26 + (b.to_ascii_uppercase() - b'A') as usize + 1))?;
    let row = number.parse::<usize>().ok()?.checked_sub(1)?;
    Some((row, col - 1))
}

/// Lê o começo de uma planilha até o `<sheetData>`: as larguras do `<cols>` (em caracteres da
/// fonte padrão; 7 pixels cada no Calibri 11, a fonte padrão do Excel).
fn sheet_columns(entry: impl Read) -> Vec<Option<f32>> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_reader(std::io::BufReader::new(entry));
    let mut buf = Vec::new();
    let mut widths: Vec<Option<f32>> = Vec::new();
    loop {
        buf.clear();
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e) | Event::Empty(e)) => match e.local_name().as_ref() {
                "col" => {
                    let get = |k: &str| e.attributes().flatten().find(|a| a.key.local_name().as_ref() == k).map(|a| a.value.to_string());
                    let (Some(min), Some(max)) = (get("min").and_then(|v| v.parse::<usize>().ok()), get("max").and_then(|v| v.parse::<usize>().ok())) else { continue };
                    let hidden = get("hidden").is_some_and(|v| v == "1" || v == "true");
                    let width = get("width").and_then(|v| v.parse::<f32>().ok());
                    let px = if hidden { Some(0.0) } else { width.map(|w| (w * 7.0).round()) };
                    // Uma faixa até a última coluna (16384) é o "resto da planilha": não vira
                    // milhares de entradas.
                    let max = max.min(min + 1024).min(16_384);
                    if min == 0 || max < min {
                        continue;
                    }
                    if widths.len() < max {
                        widths.resize(max, None);
                    }
                    for w in &mut widths[min - 1..max] {
                        *w = px;
                    }
                }
                "sheetData" => break,
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    widths
}

/// Os elementos `<name .../>` de um XML pequeno (o `workbook.xml`, as relações), cada um com
/// os atributos (nome com prefixo, valor).
fn elements(xml: &str, name: &str) -> Vec<Vec<(String, String)>> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut out = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) if e.local_name().as_ref() == name => {
                let attrs = e
                    .attributes()
                    .flatten()
                    .map(|a| {
                        let value = a.normalized_value(quick_xml::XmlVersion::Implicit1_0).map(|v| v.into_owned()).unwrap_or_default();
                        (a.key.as_ref().to_string(), value)
                    })
                    .collect();
                out.push(attrs);
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

fn attr(attrs: &[(String, String)], key: &str) -> Option<String> {
    attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}

fn number_text(f: f64) -> String {
    if f.fract() == 0.0 && f.abs() < 1e15 { format!("{}", f as i64) } else { format!("{f}") }
}

fn bool_text(b: bool) -> String {
    if b { "VERDADEIRO" } else { "FALSO" }.to_string()
}

/// O texto de um valor do `calamine` e o tipo dele.
fn data_text(c: &Data) -> (String, CellKind) {
    match c {
        Data::Empty => (String::new(), CellKind::Empty),
        Data::String(s) => (s.clone(), CellKind::Text),
        Data::Float(f) => (number_text(*f), CellKind::Number),
        Data::Int(i) => (i.to_string(), CellKind::Number),
        Data::Bool(b) => (bool_text(*b), CellKind::Bool),
        Data::DateTime(d) => (excel_date(d.as_f64()), CellKind::Date),
        Data::DateTimeIso(s) | Data::DurationIso(s) => (s.clone(), CellKind::Date),
        Data::Error(e) => (format!("#{e:?}"), CellKind::Error),
    }
}

/// Como [`data_text`], para o valor lido na passada com o estilo.
fn data_ref_text(c: &DataRef<'_>) -> (String, CellKind) {
    match c {
        DataRef::Empty => (String::new(), CellKind::Empty),
        DataRef::String(s) => (s.clone(), CellKind::Text),
        DataRef::SharedString(s) => (s.to_string(), CellKind::Text),
        DataRef::Float(f) => (number_text(*f), CellKind::Number),
        DataRef::Int(i) => (i.to_string(), CellKind::Number),
        DataRef::Bool(b) => (bool_text(*b), CellKind::Bool),
        DataRef::DateTime(d) => (excel_date(d.as_f64()), CellKind::Date),
        DataRef::DateTimeIso(s) | DataRef::DurationIso(s) => (s.clone(), CellKind::Date),
        DataRef::Error(e) => (format!("#{e:?}"), CellKind::Error),
    }
}

/// Número de série do Excel (dias desde 30/12/1899) em `dd/mm/aaaa` (e `hh:mm`, se tiver).
pub fn excel_date(serial: f64) -> String {
    let days = serial.floor() as i64;
    let minutes = ((serial - serial.floor()) * 1440.0).round() as i64;
    // Dias desde 1970-01-01, depois o calendário civil (Howard Hinnant).
    let z = days - 25569 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    if minutes == 0 { format!("{d:02}/{m:02}/{y}") } else { format!("{d:02}/{m:02}/{y} {:02}:{:02}", minutes / 60, minutes % 60) }
}

/// As unidades de um texto em UTF-16 com o BOM (o "Texto Unicode" do Excel); `None`: não é.
fn utf16_units(bytes: &[u8]) -> Option<Vec<u16>> {
    let read: fn([u8; 2]) -> u16 = match bytes {
        [0xFF, 0xFE, ..] => u16::from_le_bytes,
        [0xFE, 0xFF, ..] => u16::from_be_bytes,
        _ => return None,
    };
    Some(bytes[2..].chunks_exact(2).map(|c| read([c[0], c[1]])).collect())
}

/// Uma planilha, um PDF ou uma imagem com a extensão `.csv`: abria como texto embaralhado. O CSV
/// que começa com "PK" (a coluna da chave primária) é texto.
fn is_binary(bytes: &[u8]) -> bool {
    const SIGNATURES: [&[u8]; 5] = [b"PK\x03\x04", b"\xD0\xCF\x11\xE0", b"%PDF-", b"\x89PNG", b"\xFF\xD8\xFF"];
    SIGNATURES.iter().any(|s| bytes.starts_with(s)) || (utf16_units(bytes.get(..2).unwrap_or_default()).is_none() && bytes.iter().take(8192).any(|&b| b == 0))
}

/// O texto do CSV: em UTF-16 (com o BOM), em UTF-8 ou, não sendo, em Latin-1 (o CSV do Excel em
/// português, em Windows-1252, abre com os acentos).
fn decode_text(bytes: &[u8]) -> String {
    if let Some(units) = utf16_units(bytes) {
        return String::from_utf16_lossy(&units);
    }
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    }
}

/// O separador: o que mais aparece na primeira linha fora das aspas (`"Silva, João";30` é
/// `;`); no empate, a ordem `;`, `,`, tabulação.
fn guess_separator(text: &str) -> char {
    let mut counts = [0usize; 3];
    let mut quoted = false;
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            '\n' if !quoted => break,
            ';' if !quoted => counts[0] += 1,
            ',' if !quoted => counts[1] += 1,
            '\t' if !quoted => counts[2] += 1,
            _ => {}
        }
    }
    let best = (0..3).fold(0, |best, i| if counts[i] > counts[best] { i } else { best });
    [';', ',', '\t'][best]
}

/// CSV com `;`, `,` ou tabulação (a que aparecer mais na primeira linha, fora das aspas), com
/// aspas. Uma aspa que não fecha leva o resto do arquivo para a mesma célula, como fazem as
/// planilhas, sem erro.
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let sep = guess_separator(text);
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            c if c == sep && !quoted => row.push(std::mem::take(&mut cell)),
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell).trim_end_matches('\r').to_string());
                rows.push(std::mem::take(&mut row));
            }
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excel_serial_dates() {
        assert_eq!(excel_date(45000.0), "15/03/2023");
        assert_eq!(excel_date(45000.5), "15/03/2023 12:00");
        assert_eq!(excel_date(1.0), "31/12/1899");
    }

    #[test]
    fn csv_with_quotes_and_semicolons() {
        let rows = parse_csv("nome;valor\n\"Silva; João\";10\n\"diz \"\"oi\"\"\";2\n");
        assert_eq!(rows, vec![vec!["nome", "valor"], vec!["Silva; João", "10"], vec!["diz \"oi\"", "2"]]);
    }

    #[test]
    fn merges_come_from_after_the_sheet_data() {
        let xml = br#"<worksheet><sheetData><row><c r="A1" t="inlineStr"><is><t>&lt;mergeCells&gt;</t></is></c></row></sheetData><mergeCells count="2"><mergeCell ref="A1:C1"/><mergeCell ref="$B$3:B10"/><mergeCell ref="D4"/></mergeCells><pageMargins/></worksheet>"#;
        assert_eq!(sheet_merges(xml), vec![CellRange::new(0, 0, 0, 2), CellRange::new(2, 1, 9, 1)]);
        assert!(sheet_merges(b"<worksheet><sheetData/></worksheet>").is_empty());
        assert_eq!(cell_ref("AB12"), Some((11, 27)));
        assert_eq!(cell_ref("XFD1048576"), Some((1_048_575, 16_383)));
    }

    #[test]
    fn column_widths_stop_at_the_sheet_data() {
        let xml = br#"<worksheet><cols><col min="1" max="2" width="10"/><col min="4" max="4" width="20" hidden="1"/><col min="5" max="16384" width="9"/></cols><sheetData><row/></sheetData></worksheet>"#;
        let w = sheet_columns(&xml[..]);
        assert_eq!(&w[..4], &[Some(70.0), Some(70.0), None, Some(0.0)]);
        assert_eq!(w.len(), 1029, "a faixa até o fim da planilha fica limitada");
    }
}
