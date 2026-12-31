//! A seleção e a cópia do `DocViewer`: o texto do PDF pelo arrasto e pelo clique duplo, as
//! células da planilha pelo clique, pelo cabeçalho e pelas setas (copiadas com tabulação), o
//! texto do DOCX pelas setas com Shift, Ctrl+A e Ctrl+C, e o menu de contexto com Copiar.

use aylis_core::pages::RecordingCanvas;
use aylis_core::*;
use aylis_docview::DocViewer;

fn data(name: &str) -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name).display().to_string()
}

/// O visualizador de 400 × 300 com o arquivo aberto e pintado uma vez.
fn opened(ui: &mut Ui, file: &str) -> ComponentId {
    let id = ui.add_root(DocViewer::new(data(file)));
    ui.control_mut(id).unwrap().set_rect(0.0, 0.0, 400.0, 300.0);
    ui.set_prop(id, "async_load", false).unwrap();
    ui.layout();
    DocViewer::load(ui, id);
    paint(ui, id);
    id
}

fn paint(ui: &mut Ui, id: ComponentId) {
    ui.paint(id, &mut RecordingCanvas::new(None));
}

fn pointer(x: f32, y: f32, clicks: u8, shift: bool) -> PointerEvent {
    PointerEvent {
        position: PointF::new(x, y),
        button: PointerButton::Primary,
        click_count: clicks,
        modifiers: Modifiers { shift, ..Default::default() },
        ..Default::default()
    }
}

fn click(ui: &mut Ui, id: ComponentId, x: f32, y: f32, clicks: u8, shift: bool) {
    ui.pointer_down(id, pointer(x, y, clicks, shift));
    ui.pointer_up(id, pointer(x, y, clicks, shift));
}

/// Dois cliques no mesmo ponto: o núcleo conta o segundo como duplo.
fn double_click(ui: &mut Ui, id: ComponentId, x: f32, y: f32) {
    click(ui, id, x, y, 1, false);
    click(ui, id, x, y, 2, false);
}

fn key(ui: &mut Ui, id: ComponentId, key: Key, shift: bool, ctrl: bool) {
    ui.key_down(id, KeyEvent { key, modifiers: Modifiers { shift, ctrl, ..Default::default() }, ..Default::default() });
}

fn selected(ui: &mut Ui, id: ComponentId) -> String {
    match ui.invoke(id, "selected_text", &[]).unwrap() {
        PropValue::String(s) => s,
        other => panic!("{other:?}"),
    }
}

/// Onde fica, na tela, o ponto (x, y) em pontos da primeira página do PDF de exemplo.
fn on_first_page(x: f32, y: f32) -> (f32, f32) {
    let (w, _) = aylis_providers::docs::hayro_pdf::page_sizes(&std::fs::read(data("sample.pdf")).unwrap()).unwrap()[0];
    let s = (400.0 - 24.0) / w;
    let left = ((400.0 - w * s) / 2.0).max(12.0);
    (left + x * s, 12.0 + y * s)
}

#[test]
fn the_pdf_text_is_selected_by_dragging_and_by_the_double_click() {
    let mut ui = Ui::new();
    aylis_providers::install_documents(&mut ui);
    let id = opened(&mut ui, "sample.pdf");
    // O título começa em x = 72 pt, na faixa de 49,6 a 78 pt.
    let (x0, y) = on_first_page(70.0, 64.0);
    let (x1, _) = on_first_page(118.0, 64.0);
    ui.pointer_down(id, pointer(x0, y, 1, false));
    ui.pointer_move(id, pointer(x1, y, 1, false));
    ui.pointer_up(id, pointer(x1, y, 1, false));
    assert_eq!(selected(&mut ui, id), "Rel", "o arrasto pega as letras até o ponteiro");
    // O clique duplo pega a palavra inteira.
    double_click(&mut ui, id, x1, y);
    assert_eq!(selected(&mut ui, id), "Relatorio");
    // Shift com a seta estende uma letra (o espaço depois da palavra).
    key(&mut ui, id, Key::Right, true, false);
    assert_eq!(selected(&mut ui, id), "Relatorio ");
    // Ctrl+A pega as duas páginas, com a quebra de linha entre elas; Ctrl+C copia.
    key(&mut ui, id, Key::Char('a'), false, true);
    assert_eq!(selected(&mut ui, id), "Relatorio do aylis\nPagina 2");
    key(&mut ui, id, Key::Char('c'), false, true);
    assert_eq!(clipboard::text(&mut ui).as_deref(), Some("Relatorio do aylis\nPagina 2"));
    // Esc desfaz a seleção.
    key(&mut ui, id, Key::Escape, false, false);
    assert_eq!(selected(&mut ui, id), "");
}

#[test]
fn the_cells_are_selected_and_copied_as_tab_separated_text() {
    let mut ui = Ui::new();
    aylis_providers::install_documents(&mut ui);
    let id = opened(&mut ui, "sample.xlsx");
    // O cabeçalho das colunas tem 24 px, cada linha 26 px e os números das linhas 48 px.
    let row = |r: f32| 24.0 + r * 26.0 + 13.0;
    click(&mut ui, id, 60.0, row(0.0), 1, false);
    assert_eq!(selected(&mut ui, id), "Produto", "o clique pega a célula");
    key(&mut ui, id, Key::Right, true, false);
    key(&mut ui, id, Key::Down, true, false);
    assert_eq!(selected(&mut ui, id), "Produto\tQtd\nCaneta\t10", "Shift com as setas estende");
    // Sem Shift a seta move a célula ativa.
    key(&mut ui, id, Key::Down, false, false);
    assert_eq!(selected(&mut ui, id), "3");
    // O número da linha pega a linha; o cabeçalho, a coluna; o canto, tudo.
    click(&mut ui, id, 20.0, row(1.0), 1, false);
    assert_eq!(selected(&mut ui, id), "Caneta\t10\t2.5");
    click(&mut ui, id, 60.0, 10.0, 1, false);
    assert_eq!(selected(&mut ui, id), "Produto\nCaneta\nCaderno");
    click(&mut ui, id, 20.0, 10.0, 1, false);
    assert_eq!(selected(&mut ui, id), "Produto\tQtd\tValor\nCaneta\t10\t2.5\nCaderno\t3\t19.9");
    // Shift com o clique estende da célula de antes.
    click(&mut ui, id, 60.0, row(1.0), 1, false);
    click(&mut ui, id, 60.0, row(2.0), 1, true);
    assert_eq!(selected(&mut ui, id), "Caneta\nCaderno");
    assert_eq!(ui.invoke(id, "copy", &[]).unwrap(), PropValue::Bool(true));
    assert_eq!(clipboard::text(&mut ui).as_deref(), Some("Caneta\nCaderno"));
}

#[test]
fn the_document_text_is_selected_with_the_keys_and_by_dragging() {
    let mut ui = Ui::new();
    aylis_providers::install_documents(&mut ui);
    let id = opened(&mut ui, "sample.docx");
    // O título fica na primeira linha (16 px do topo), a 24 px da borda.
    click(&mut ui, id, 24.0, 22.0, 1, false);
    for _ in 0..3 {
        key(&mut ui, id, Key::Right, true, false);
    }
    assert_eq!(selected(&mut ui, id), "Con");
    // O arrasto até depois do fim da linha pega a palavra inteira.
    ui.pointer_down(id, pointer(24.0, 30.0, 1, false));
    ui.pointer_move(id, pointer(390.0, 22.0, 1, false));
    ui.pointer_up(id, pointer(390.0, 22.0, 1, false));
    assert_eq!(selected(&mut ui, id), "Contrato");
    // O clique duplo pega a palavra.
    double_click(&mut ui, id, 60.0, 40.0);
    assert_eq!(selected(&mut ui, id), "Contrato");
    ui.invoke(id, "select_all", &[]).unwrap();
    assert_eq!(selected(&mut ui, id), "Contrato\nEste documento foi aberto pelo aylis, sem o Word.\nItem\tPreço\nLicença\t100");
    ui.invoke(id, "clear_selection", &[]).unwrap();
    assert_eq!(ui.invoke(id, "copy", &[]).unwrap(), PropValue::Bool(false), "sem seleção, nada a copiar");
}

#[test]
fn the_context_menu_has_copy_and_select_all() {
    let mut ui = Ui::new();
    aylis_providers::install_documents(&mut ui);
    ui.register_class::<aylis_controls_base::PopupMenu>("Standard");
    ui.register_class::<aylis_controls_base::MenuItem>("Standard");
    let id = opened(&mut ui, "sample.xlsx");
    let items = |ui: &mut Ui| {
        let menu = *ui.children(id).first().expect("o menu é filho do visualizador");
        ui.children(menu).iter().map(|&i| (i, match ui.get_prop(i, "text").unwrap() { PropValue::String(s) => s, _ => String::new() }, ui.get_prop(i, "enabled").unwrap() == PropValue::Bool(true))).collect::<Vec<_>>()
    };
    // Sem seleção, Copiar fica desligado.
    assert!(ui.open_popup_menu(id, PointF::new(60.0, 37.0)));
    let got = items(&mut ui);
    assert_eq!(got.iter().map(|(_, t, on)| (t.as_str(), *on)).collect::<Vec<_>>(), [("Copiar", false), ("Selecionar tudo", true)]);
    // Selecionar tudo e, de novo, Copiar.
    ui.fire(got[1].0, "on_click", &EventArgs::None);
    assert!(ui.open_popup_menu(id, PointF::new(60.0, 37.0)));
    let got = items(&mut ui);
    assert!(got[0].2, "com seleção, Copiar liga");
    ui.fire(got[0].0, "on_click", &EventArgs::None);
    assert_eq!(clipboard::text(&mut ui).as_deref(), Some("Produto\tQtd\tValor\nCaneta\t10\t2.5\nCaderno\t3\t19.9"));
}

fn html(ui: &mut Ui, id: ComponentId) -> String {
    match ui.invoke(id, "selected_html", &[]).unwrap() {
        PropValue::String(s) => s,
        other => panic!("{other:?}"),
    }
}

/// O DOCX e o PDF também vão em HTML: os títulos, os parágrafos inteiros (sem as quebras da
/// tela), as tabelas e as linhas do PDF.
#[test]
fn the_text_and_the_pdf_are_copied_as_html() {
    let mut ui = Ui::new();
    aylis_providers::install_documents(&mut ui);
    let id = opened(&mut ui, "sample.docx");
    assert_eq!(html(&mut ui, id), "", "sem seleção");
    // Estreito: o parágrafo quebra em várias linhas e volta inteiro.
    ui.control_mut(id).unwrap().set_rect(0.0, 0.0, 160.0, 300.0);
    ui.layout();
    paint(&mut ui, id);
    ui.invoke(id, "select_all", &[]).unwrap();
    let all = html(&mut ui, id);
    assert!(all.starts_with("<h1>"), "{all}");
    let plain: String = all.replace("</h1>", "\n").replace("</p>", "\n").replace("</td>", "\t").replace("</tr>", "\n");
    let mut text = String::new();
    let mut tag = false;
    for c in plain.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => text.push(c),
            _ => {}
        }
    }
    assert!(text.contains("Contrato\nEste documento foi aberto pelo aylis, sem o Word.\n"), "{all}");
    assert_eq!((all.matches("<table").count(), all.matches("<tr>").count(), all.matches("<td>").count()), (1, 2, 4), "{all}");
    // Só um pedaço do título.
    click(&mut ui, id, 24.0, 22.0, 1, false);
    for _ in 0..3 {
        key(&mut ui, id, Key::Right, true, false);
    }
    let part = html(&mut ui, id);
    assert!(part.contains("Con") && !part.contains("Contrato") && part.ends_with("</h1>"), "{part}");

    let id = opened(&mut ui, "sample.pdf");
    ui.invoke(id, "select_all", &[]).unwrap();
    assert_eq!(html(&mut ui, id), "<p>Relatorio do aylis</p><p>Pagina 2</p>");
    key(&mut ui, id, Key::Char('c'), false, true);
    let copied = clipboard::html(&mut ui);
    assert_eq!(copied.as_deref(), Some("<p>Relatorio do aylis</p><p>Pagina 2</p>"));
}

#[test]
fn the_keyboard_zooms_and_the_arrows_scroll_sideways_with_the_cell() {
    let mut ui = Ui::new();
    aylis_providers::install_documents(&mut ui);
    let id = opened(&mut ui, "sample.xlsx");
    let zoom = |ui: &Ui| ui.get_prop(id, "zoom").unwrap().to_f64().unwrap();
    key(&mut ui, id, Key::Char('+'), false, true);
    key(&mut ui, id, Key::Char('='), false, true);
    assert!((zoom(&ui) - 1.21).abs() < 1e-3, "{}", zoom(&ui));
    key(&mut ui, id, Key::Char('-'), false, true);
    assert!((zoom(&ui) - 1.1).abs() < 1e-3, "{}", zoom(&ui));
    key(&mut ui, id, Key::Char('0'), false, true);
    assert_eq!(zoom(&ui), 1.0);
    // Estreita: a coluna ativa entra inteira na tela, à direita dos números das linhas.
    ui.control_mut(id).unwrap().set_rect(0.0, 0.0, 170.0, 300.0);
    ui.layout();
    paint(&mut ui, id);
    click(&mut ui, id, 60.0, 37.0, 1, false);
    let active = |ui: &mut Ui| {
        let mut canvas = RecordingCanvas::new(None);
        ui.paint(id, &mut canvas);
        let primary = ui.theme().color("primary");
        canvas.ops.iter().find_map(|op| if let pages::Op::StrokeRect { rect, color, .. } = op { (*color == primary && rect.width < 169.0).then_some(*rect) } else { None }).expect("a célula ativa")
    };
    assert!(active(&mut ui).x < 60.0);
    for step in [Key::Right, Key::Right, Key::Left, Key::Left] {
        key(&mut ui, id, step, false, false);
        let cell = active(&mut ui);
        assert!(cell.x >= 47.0 && cell.right() <= 171.0, "{step:?}: {cell:?}");
    }
}
