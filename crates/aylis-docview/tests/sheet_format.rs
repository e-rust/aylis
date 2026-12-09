//! A planilha no `DocViewer` com a formatação das células (a fonte, a cor, o fundo, as bordas, o
//! alinhamento, as mescladas e as larguras do arquivo, as cores do tema onde a célula não tem
//! as dela) e a cópia: o texto por tabulação e a tabela HTML com o estilo de cada célula e as
//! mescladas, para colar no Word e no e-mail. A planilha é montada aqui.

use aylis_core::pages::{Op, RecordingCanvas};
use aylis_core::*;
use aylis_docview::DocViewer;

/// O título mesclado em A1:C1 (negrito, branco sobre azul, centro), um número vermelho itálico
/// sublinhado com borda embaixo, um tachado maior, um texto à direita, a coluna B larga e um
/// texto em B5 sem estilo.
fn styled_xlsx() -> std::path::PathBuf {
    use rust_xlsxwriter::{Color as X, Format, FormatAlign, FormatBorder, FormatUnderline, Workbook};
    let mut book = Workbook::new();
    let ws = book.add_worksheet();
    let title = Format::new().set_bold().set_font_color(X::White).set_background_color(X::RGB(0x1F4E78)).set_align(FormatAlign::Center);
    ws.merge_range(0, 0, 0, 2, "Título", &title).unwrap();
    let red = Format::new().set_italic().set_underline(FormatUnderline::Single).set_font_color(X::RGB(0xFF0000)).set_border_bottom(FormatBorder::Medium);
    ws.write_number_with_format(1, 0, 42.0, &red).unwrap();
    ws.write_string_with_format(1, 1, "riscado", &Format::new().set_font_strikethrough().set_font_size(16)).unwrap();
    ws.write_string_with_format(1, 2, "a<b & c", &Format::new().set_align(FormatAlign::Right)).unwrap();
    ws.write_string(4, 1, "longe").unwrap();
    ws.set_column_width(1, 30).unwrap();
    let dir = std::env::temp_dir().join(format!("aylis_sheet_format_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("estilos.xlsx");
    book.save(&file).unwrap();
    file
}

fn opened(ui: &mut Ui, file: &std::path::Path) -> ComponentId {
    aylis_providers::install_documents(ui);
    let id = ui.add_root(DocViewer::new(file.display().to_string()));
    ui.control_mut(id).unwrap().set_rect(0.0, 0.0, 700.0, 300.0);
    ui.set_prop(id, "async_load", false).unwrap();
    ui.layout();
    DocViewer::load(ui, id);
    id
}

fn painted(ui: &mut Ui, id: ComponentId) -> Vec<Op> {
    let mut canvas = RecordingCanvas::new(None);
    ui.paint(id, &mut canvas);
    canvas.ops
}

fn text<'a>(ops: &'a [Op], wanted: &str) -> (&'a RectF, &'a TextStyle) {
    ops.iter()
        .find_map(|op| match op {
            Op::Text { text, rect, style } if text == wanted => Some((rect, style)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("'{wanted}' não foi pintado"))
}

#[test]
fn the_cells_are_painted_with_their_format() {
    let file = styled_xlsx();
    for theme in [Theme::light(), Theme::dark()] {
        let (theme_text, dark) = (theme.color("text"), theme.dark);
        let mut ui = Ui::new();
        ui.set_theme(theme);
        let id = opened(&mut ui, &file);
        let ops = painted(&mut ui, id);
        // O fundo do título, do arquivo.
        let navy = Color::rgb(0x1F, 0x4E, 0x78);
        let title_fill = ops.iter().find_map(|op| match op {
            Op::FillRect { rect, color, .. } if *color == navy => Some(*rect),
            _ => None,
        });
        let title_fill = title_fill.expect("o fundo azul do título");
        // A mesclada ocupa as três colunas: o fundo e o texto valem para o retângulo todo.
        let (rect, style) = text(&ops, "Título");
        assert!(title_fill.width > 300.0, "o fundo cobre A1:C1: {title_fill:?}");
        assert!(rect.width > title_fill.width - 20.0, "o texto na largura da mesclada: {rect:?}");
        assert_eq!(style.font.weight, FontWeight::Bold);
        assert_eq!(style.color, Color::rgb(255, 255, 255));
        assert_eq!(style.h_align, TextAlign::Center);
        // O número: itálico, sublinhado, vermelho, à direita (o alinhamento "geral" de número).
        let (_, style) = text(&ops, "42");
        assert!(style.font.italic && style.font.underline && !style.font.strikeout);
        assert_eq!(style.color, Color::rgb(255, 0, 0));
        assert_eq!(style.h_align, TextAlign::Trailing);
        // O tachado maior (16 pt sobre os 11 do padrão), na cor do tema (sem cor própria).
        let (_, plain) = text(&ops, "longe");
        let (_, style) = text(&ops, "riscado");
        assert!(style.font.strikeout);
        assert!(style.font.size > plain.font.size * 1.3, "{} × {}", style.font.size, plain.font.size);
        assert_eq!(style.color, theme_text, "sem cor própria: a do tema (escuro: {dark})");
        assert_eq!(plain.color, theme_text);
        let (_, style) = text(&ops, "a<b & c");
        assert_eq!(style.h_align, TextAlign::Trailing);
        // A borda de baixo do número, média, na cor do texto do tema.
        let border = ops.iter().any(|op| matches!(op, Op::Line { color, width, .. } if *color == theme_text && (*width - 2.0).abs() < 0.01));
        assert!(border, "a borda média embaixo do 42");
        // A coluna B com a largura do arquivo (30 caracteres: ~210 px), maior que a medida.
        let header_b = text(&ops, "B").0;
        assert!((200.0..230.0).contains(&header_b.width), "a coluna B: {header_b:?}");
    }
}

#[test]
fn copying_writes_the_text_and_an_html_table_with_the_format() {
    let file = styled_xlsx();
    let mut ui = Ui::new();
    let id = opened(&mut ui, &file);
    painted(&mut ui, id);
    ui.invoke(id, "select_all", &[]).unwrap();
    assert_eq!(ui.invoke(id, "copy", &[]).unwrap(), PropValue::Bool(true));
    // O texto de sempre: as células por tabulação, as linhas por quebra.
    let copied = aylis_core::clipboard::text(&mut ui).unwrap();
    let lines: Vec<&str> = copied.split('\n').collect();
    assert_eq!(lines[0], "Título\t\t");
    assert_eq!(lines[1], "42\triscado\ta<b & c");
    assert_eq!(lines[4], "\tlonge\t");
    // E a tabela HTML, com o estilo inline e a mesclada.
    let html = aylis_core::clipboard::html(&mut ui).expect("o HTML também");
    assert!(html.starts_with("<table"), "{html}");
    assert!(html.contains("<td colspan=\"3\" style=\"font-weight:bold;color:#ffffff;background:#1f4e78;"), "{html}");
    assert!(html.contains("text-align:center;"), "{html}");
    assert!(html.contains("font-style:italic;text-decoration:underline;color:#ff0000;border-bottom:2px solid"), "{html}");
    assert!(html.contains("text-decoration:line-through;"), "{html}");
    assert!(html.contains("font-size:16pt;"), "{html}");
    assert!(html.contains(">a&lt;b &amp; c</td>"), "escapado: {html}");
    assert_eq!(html.matches("<tr>").count(), 5);
    // A primeira linha tem 1 célula (a mesclada); as outras, 3.
    let first_row = html.split("</tr>").next().unwrap();
    assert_eq!(first_row.matches("<td").count(), 1, "{first_row}");
    // O mesmo HTML pelo método.
    assert_eq!(ui.invoke(id, "selected_html", &[]).unwrap(), PropValue::String(html));
}

#[test]
fn a_linked_sheet_provider_replaces_the_default() {
    use aylis_core::providers::{Provided, Sheet, SheetReader, SpreadsheetProvider, Workbook};
    use std::sync::Arc;
    /// Um provedor de teste que lê qualquer `.xlsx` como uma aba fixa.
    struct Fixed;
    impl Component for Fixed {
        fn class_name(&self) -> &'static str {
            "Fixed"
        }
        fn provided(&self) -> Option<Provided<'_>> {
            Some(Provided::Spreadsheet(self))
        }
    }
    impl SpreadsheetProvider for Fixed {
        fn extensions(&self) -> Vec<String> {
            vec!["xlsx".into()]
        }
        fn sheet_reader(&self) -> SheetReader {
            Arc::new(|_, _, _| Ok(Workbook { sheets: vec![Sheet::from_text("Fixa", vec![vec!["do provedor".into()]])], styles: Vec::new() }))
        }
    }
    let file = styled_xlsx();
    let mut ui = Ui::new();
    let id = opened(&mut ui, &file);
    assert_eq!(ui.get::<DocViewer>(id).unwrap().workbook().unwrap().sheets[0].text(0, 0), "Título", "o padrão");
    let fixed = ui.add_root(Fixed);
    ui.set_prop(id, "sheet_provider", PropValue::Component(Some(fixed))).unwrap();
    DocViewer::load(&mut ui, id);
    assert_eq!(ui.get::<DocViewer>(id).unwrap().workbook().unwrap().sheets[0].text(0, 0), "do provedor");
    // Sem provedor nenhum (nem o padrão), o formato não é suportado.
    let mut bare = Ui::new();
    let id = bare.add_root(DocViewer::new(file.display().to_string()));
    bare.set_prop(id, "async_load", false).unwrap();
    DocViewer::load(&mut bare, id);
    assert_eq!(bare.get::<DocViewer>(id).unwrap().error_kind, aylis_docview::DocErrorKind::Unsupported);
}
