//! A cópia de uma planilha em HTML: uma `<table>` com o estilo de cada célula inline (a fonte,
//! a cor, o fundo, as bordas e o alinhamento) e as mescladas em `colspan`/`rowspan`, como o
//! Word, o Outlook e as planilhas colam. Vem do modelo neutro do contrato, sem saber o motor.

use std::fmt::Write;
use std::ops::Range;

use aylis_core::Color;
use aylis_core::providers::{BorderLine, CellBorder, CellHAlign, CellKind, CellRange, CellStyle, CellVAlign, Paragraph, RunFormat, Sheet, TextBlock, Workbook};

/// O texto com `<`, `>`, `&` e as aspas escapados, e as quebras de linha em `<br>`.
fn escape(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push_str("<br>"),
            '\r' => {}
            c => out.push(c),
        }
    }
}

fn css_color(c: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

fn css_border(edge: Option<CellBorder>) -> Option<String> {
    let e = edge?;
    let line = match e.line {
        BorderLine::Hair | BorderLine::Thin => "1px solid",
        BorderLine::Medium => "2px solid",
        BorderLine::Thick => "3px solid",
        BorderLine::Double => "3px double",
        BorderLine::Dashed => "1px dashed",
        BorderLine::Dotted => "1px dotted",
    };
    Some(format!("{line} {}", e.color.map_or_else(|| "windowtext".to_string(), css_color)))
}

/// A fonte em CSS (o nome sem o que fecharia o atributo).
fn css_font(name: &str) -> String {
    format!("font-family:'{}';", name.replace(['\'', '"', ';', '<', '>'], ""))
}

/// O negrito, o itálico, o sublinhado, o tachado e a cor em CSS.
fn format_css(f: &RunFormat, css: &mut String) {
    if f.bold {
        css.push_str("font-weight:bold;");
    }
    if f.italic {
        css.push_str("font-style:italic;");
    }
    match (f.underline, f.strike) {
        (true, true) => css.push_str("text-decoration:underline line-through;"),
        (true, false) => css.push_str("text-decoration:underline;"),
        (false, true) => css.push_str("text-decoration:line-through;"),
        _ => {}
    }
    if let Some(c) = f.color {
        let _ = write!(css, "color:{};", css_color(c));
    }
}

/// O pedaço `range` (bytes do texto) do parágrafo, com a formatação de cada trecho.
fn runs_html(p: &Paragraph, range: Range<usize>, out: &mut String) {
    let mut at = 0;
    for run in &p.runs {
        let (from, to) = (range.start.max(at), range.end.min(at + run.text.len()));
        let part = (from < to).then(|| run.text.get(from - at..to - at)).flatten();
        at += run.text.len();
        let Some(part) = part else { continue };
        let mut css = String::new();
        if let Some(name) = &run.format.name {
            css.push_str(&css_font(name));
        }
        if let Some(size) = run.format.size.filter(|s| *s > 0.0) {
            let _ = write!(css, "font-size:{size}pt;");
        }
        format_css(&run.format, &mut css);
        if css.is_empty() {
            escape(part, out);
        } else {
            let _ = write!(out, "<span style=\"{css}\">");
            escape(part, out);
            out.push_str("</span>");
        }
    }
}

/// Os pedaços de um texto (DOCX, ODT) em HTML: de cada bloco, os bytes do parágrafo ou as linhas
/// da tabela. Os títulos viram `<h1>` a `<h6>`.
pub fn blocks_html(blocks: &[TextBlock], parts: &[(usize, Range<usize>)]) -> String {
    let mut out = String::new();
    for (index, range) in parts {
        match blocks.get(*index) {
            Some(TextBlock::Paragraph(p)) => {
                let tag = match p.level {
                    0 => "p".to_string(),
                    level => format!("h{}", level.min(6)),
                };
                let _ = write!(out, "<{tag}>");
                runs_html(p, range.clone(), &mut out);
                let _ = write!(out, "</{tag}>");
            }
            Some(TextBlock::Table(rows)) => {
                out.push_str("<table border=\"1\" cellspacing=\"0\" cellpadding=\"4\" style=\"border-collapse:collapse;\">");
                for row in rows.iter().take(range.end).skip(range.start) {
                    out.push_str("<tr>");
                    for cell in row {
                        out.push_str("<td>");
                        for (i, p) in cell.paragraphs.iter().enumerate() {
                            if i > 0 {
                                out.push_str("<br>");
                            }
                            runs_html(p, 0..usize::MAX, &mut out);
                        }
                        out.push_str("</td>");
                    }
                    out.push_str("</tr>");
                }
                out.push_str("</table>");
            }
            None => {}
        }
    }
    out
}

/// O texto de cada página do PDF num parágrafo, com as quebras de linha.
pub fn pages_html(pages: &[String]) -> String {
    let mut out = String::new();
    for page in pages {
        out.push_str("<p>");
        escape(page, &mut out);
        out.push_str("</p>");
    }
    out
}

/// O estilo inline de uma célula: o que difere do estilo padrão (`normal`, que vai na tabela).
fn cell_css(style: &CellStyle, normal: &CellStyle, kind: CellKind, width: Option<f32>) -> String {
    let mut css = String::new();
    let f = &style.font;
    if let Some(name) = f.name.as_ref().filter(|n| Some(*n) != normal.font.name.as_ref()) {
        css.push_str(&css_font(name));
    }
    if let Some(size) = f.size.filter(|s| *s > 0.0 && Some(*s) != normal.font.size) {
        let _ = write!(css, "font-size:{size}pt;");
    }
    format_css(f, &mut css);
    if let Some(c) = style.fill {
        let _ = write!(css, "background:{};", css_color(c));
    }
    for (side, edge) in [("top", style.borders.top), ("right", style.borders.right), ("bottom", style.borders.bottom), ("left", style.borders.left)] {
        if let Some(b) = css_border(edge) {
            let _ = write!(css, "border-{side}:{b};");
        }
    }
    let align = match style.h_align {
        CellHAlign::General => match kind {
            CellKind::Number | CellKind::Date => Some("right"),
            CellKind::Bool | CellKind::Error => Some("center"),
            _ => None,
        },
        CellHAlign::Left => Some("left"),
        CellHAlign::Center => Some("center"),
        CellHAlign::Right => Some("right"),
        CellHAlign::Justify => Some("justify"),
    };
    if let Some(a) = align {
        let _ = write!(css, "text-align:{a};");
    }
    css.push_str(match style.v_align {
        CellVAlign::Top => "vertical-align:top;",
        CellVAlign::Center => "vertical-align:middle;",
        // O padrão das planilhas (o da tabela HTML é o meio): só na célula com algo.
        CellVAlign::Bottom if css.is_empty() => "",
        CellVAlign::Bottom => "vertical-align:bottom;",
    });
    if style.wrap {
        css.push_str("white-space:normal;");
    }
    if let Some(w) = width.filter(|w| *w > 0.0) {
        let _ = write!(css, "width:{}px;", w.round());
    }
    css
}

/// As células `range` da aba `sheet` numa tabela HTML. A mesclada que começa dentro do
/// intervalo vira `colspan`/`rowspan` (cortada no fim do intervalo); a célula coberta por ela
/// sai da tabela. A fonte do estilo padrão vai na tabela, e na célula só o que difere dele; a
/// largura das colunas do arquivo vai na primeira linha.
pub fn sheet_html(book: &Workbook, sheet: &Sheet, range: CellRange) -> String {
    let normal = book.style(0);
    let mut out = String::from("<table style=\"border-collapse:collapse;white-space:nowrap;");
    if let Some(name) = &normal.font.name {
        out.push_str(&css_font(name));
    }
    if let Some(size) = normal.font.size.filter(|s| *s > 0.0) {
        let _ = write!(out, "font-size:{size}pt;");
    }
    out.push_str("\">");
    for r in range.first_row..=range.last_row {
        out.push_str("<tr>");
        for c in range.first_col..=range.last_col {
            let merge = sheet.merge_at(r, c);
            // Coberta por uma mesclada que começou antes, dentro do intervalo.
            if let Some(m) = merge {
                let anchor = (m.first_row.max(range.first_row), m.first_col.max(range.first_col));
                if anchor != (r, c) {
                    continue;
                }
            }
            let cell = sheet.cell(r, c);
            let source = merge.and_then(|m| sheet.cell(m.first_row, m.first_col)).or(cell);
            let style = book.style(source.map_or(0, |c| c.style));
            let kind = source.map_or(CellKind::Empty, |c| c.kind);
            out.push_str("<td");
            if let Some(m) = merge {
                let cols = m.last_col.min(range.last_col) + 1 - c;
                let rows = m.last_row.min(range.last_row) + 1 - r;
                if cols > 1 {
                    let _ = write!(out, " colspan=\"{cols}\"");
                }
                if rows > 1 {
                    let _ = write!(out, " rowspan=\"{rows}\"");
                }
            }
            let width = if r == range.first_row { sheet.column_widths.get(c).copied().flatten() } else { None };
            let css = cell_css(style, normal, kind, width);
            if !css.is_empty() {
                let _ = write!(out, " style=\"{css}\"");
            }
            out.push('>');
            escape(source.map_or("", |c| c.text.as_str()), &mut out);
            out.push_str("</td>");
        }
        out.push_str("</tr>");
    }
    out.push_str("</table>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use aylis_core::providers::{CellBorders, RunFormat, SheetCell};

    #[test]
    fn styles_merges_and_escapes() {
        let bold_red = CellStyle {
            font: RunFormat { bold: true, color: Some(Color::rgb(255, 0, 0)), ..Default::default() },
            fill: Some(Color::rgb(255, 255, 0)),
            borders: CellBorders { bottom: Some(CellBorder { line: BorderLine::Medium, color: None }), ..Default::default() },
            h_align: CellHAlign::Center,
            ..Default::default()
        };
        let book = Workbook { sheets: Vec::new(), styles: vec![CellStyle::default(), bold_red] };
        let mut sheet = Sheet::from_text("A", vec![vec!["Título".into(), String::new()], vec!["a<b".into(), "2".into()]]);
        sheet.rows[0][0].style = 1;
        sheet.rows[1][1] = SheetCell { text: "2".into(), kind: CellKind::Number, style: 0 };
        sheet.merged.push(CellRange::new(0, 0, 0, 1));
        let html = sheet_html(&book, &sheet, CellRange::new(0, 0, 1, 1));
        assert!(html.starts_with("<table"), "{html}");
        assert!(html.contains("<td colspan=\"2\" style=\"font-weight:bold;color:#ff0000;background:#ffff00;border-bottom:2px solid windowtext;text-align:center;vertical-align:bottom;\">"), "{html}");
        assert!(html.contains("<td>a&lt;b</td>"), "a célula sem estilo vai sem atributo: {html}");
        assert_eq!(html.matches("<td").count(), 3, "a coberta pela mesclada sai: {html}");
        assert!(html.contains(">a&lt;b</td>"), "{html}");
        assert!(html.contains("text-align:right;"), "o número à direita: {html}");
        // Só parte da mesclada no intervalo: o colspan é cortado.
        let part = sheet_html(&book, &sheet, CellRange::new(0, 1, 0, 1));
        assert!(part.contains(">Título</td>") && !part.contains("colspan"), "{part}");
    }
}
