//! As marcas da execução no editor (item 38, 3d e 4c): a cobertura por linha vai para a calha
//! do fonte aberto e do que abrir depois; Limpar tira.

use std::collections::BTreeMap;

use aylis_controls::{LineMark, Memo};
use aylis_core::Ui;

fn host() -> Ui {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let main = ui.add_root(aylis_controls::Form::new("IDE", 1000.0, 700.0));
    ui.show(main).unwrap();
    ui
}

#[test]
fn the_coverage_reaches_the_open_editor_and_the_one_opened_later() {
    let mut ui = host();
    let dir = std::env::temp_dir().join(format!("aylis_linemarks_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (a, b) = (dir.join("a.rs"), dir.join("b.rs"));
    std::fs::write(&a, "fn a() {\n    x();\n}\n").unwrap();
    std::fs::write(&b, "fn b() {\n    y();\n    z();\n}\n").unwrap();
    let wa = aylis_ide::codewindow::open(&mut ui, &a, 1).unwrap();

    let report: aylis_tools::line_coverage::Report = BTreeMap::from([(a.clone(), BTreeMap::from([(1, 1), (2, 0)])), (b.clone(), BTreeMap::from([(3, 5)]))]);
    aylis_ide::linemarks::set_coverage(&mut ui, &report);
    let memo = ui.get::<Memo>(wa.memo).unwrap();
    assert_eq!(memo.line_mark(1), Some(LineMark::Hit));
    assert_eq!(memo.line_mark(2), Some(LineMark::Missed));
    assert_eq!(memo.line_mark(3), None, "sem código");

    // O fonte aberto depois também mostra.
    let wb = aylis_ide::codewindow::open(&mut ui, &b, 1).unwrap();
    assert_eq!(ui.get::<Memo>(wb.memo).unwrap().line_mark(3), Some(LineMark::Hit));

    // Outra cobertura troca a de antes (o `a.rs` sem linhas nela fica sem marca).
    let only_b: aylis_tools::line_coverage::Report = BTreeMap::from([(b.clone(), BTreeMap::from([(2, 0)]))]);
    aylis_ide::linemarks::set_coverage(&mut ui, &only_b);
    assert_eq!(ui.get::<Memo>(wa.memo).unwrap().line_mark(1), None);
    assert_eq!(ui.get::<Memo>(wb.memo).unwrap().line_mark(2), Some(LineMark::Missed));
    assert_eq!(ui.get::<Memo>(wb.memo).unwrap().line_mark(3), None);

    // Limpar tira todas.
    aylis_ide::linemarks::clear(&mut ui);
    assert_eq!(ui.get::<Memo>(wb.memo).unwrap().line_mark(2), None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A cobertura anda com a edição (decidido em 08/12): uma linha nova acima pela tela desce as
/// marcas e o guardado acompanha (`on_line_marks_change`); a linha trocada pelo `edit_code` (o
/// caminho sem o evento) perde a marca; o fonte reaberto mostra onde as linhas estão agora.
#[test]
fn the_coverage_follows_the_edits_of_the_source() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let main = ui.add_root(aylis_controls::Form::new("IDE", 1000.0, 700.0));
    ui.show(main).unwrap();
    let dir = std::env::temp_dir().join(format!("aylis_linemarks_edit_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let a = dir.join("a.rs");
    std::fs::write(&a, "fn a() {\n    x();\n    y();\n}\n").unwrap();
    let w = aylis_ide::codewindow::open(&mut ui, &a, 1).unwrap();
    let report: aylis_tools::line_coverage::Report = BTreeMap::from([(a.clone(), BTreeMap::from([(2, 1), (3, 0)]))]);
    aylis_ide::linemarks::set_coverage(&mut ui, &report);

    // Pela tela: Enter no começo da primeira linha (o cursor do `open` na linha 1).
    // O editor escondido não recebe o teclado: à vista, como na aba ativa.
    ui.control_mut(w.memo).unwrap().set_visible(true);
    // O editor fica na janela de código (a primeira abre como um form à parte).
    let window = ui.form_of(w.memo);
    let _ = ui.show(window);
    ui.layout();
    ui.set_focus(w.memo);
    ui.key_down(window, aylis_core::KeyEvent { key: aylis_core::Key::Enter, ..Default::default() });
    let text = aylis_ide::codewindow::text_of(&ui, &a).unwrap();
    assert!(text.starts_with("\nfn a() {"), "o Enter no começo: {text:?} (foco: {:?}, memo: {:?})", ui.focused(window), w.memo);
    let memo = ui.get::<Memo>(w.memo).unwrap();
    assert_eq!(memo.line_mark(2), None);
    assert_eq!(memo.line_mark(3), Some(LineMark::Hit), "o `x();` desceu uma");
    assert_eq!(memo.line_mark(4), Some(LineMark::Missed));
    assert_eq!(aylis_ide::linemarks::marks_of(&a).0, vec![(3, LineMark::Hit), (4, LineMark::Missed)], "o guardado acompanhou");

    // Pelo código (o `edit_code` do MCP): a linha trocada perde a marca, a outra fica.
    aylis_ide::codewindow::edit_text(&mut ui, &a, "    x();", "    x(1);", false).unwrap();
    assert_eq!(ui.get::<Memo>(w.memo).unwrap().line_mark(3), None);
    assert_eq!(aylis_ide::linemarks::marks_of(&a).0, vec![(4, LineMark::Missed)]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// O "Abrir rastro…" do Profiler (decidido em 08/12): o rastro gravado no formato próprio
/// (`.aylisprof`, o que o "Salvar rastro…" grava) põe ao lado do handler as vezes e o tempo,
/// como a gravação ao vivo; o fonte aberto depois mostra a nota.
#[test]
fn the_opened_trace_puts_the_handler_notes_in_the_editor() {
    use aylis_ide::{actions, app, codewindow, linemarks, profiler};
    let base = std::env::temp_dir().join(format!("aylis_linemarks_trace_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let project = aylis_project::create(&base, "Rastro", aylis_project::Language::Rust).unwrap();
    let form = project.dir().join(&project.form("frmPrincipal").unwrap().file);
    let layout = serde_json::json!({
        "aylis": 1,
        "root": { "class": "Form", "name": "frmPrincipal", "children": [{ "class": "Button", "name": "btnSalvar", "on_click": "btnSalvar_click" }] }
    });
    std::fs::write(&form, serde_json::to_string_pretty(&layout).unwrap()).unwrap();
    aylis_project::codegen::generate(&project).unwrap();
    let state = aylis_ide::state::shared(aylis_ide::document::Document::new());
    let mut ide = app::build(state.clone());
    actions::open_project(&mut ide.ui, &state, &ide.ids, &project.path);

    // Um rastro como o Profiler grava: o handler rodou duas vezes (2 ms e 4 ms), e um bloco de
    // pintura que não é handler.
    let trace = base.join(format!("rastro.{}", profiler::TRACE_EXTENSION));
    let text = serde_json::json!({
        "aylis_profile": 1,
        "spans": [
            ["handler", "frmPrincipal.btnSalvar_click", 0.10, 0.002, 0, 0],
            ["handler", "frmPrincipal.btnSalvar_click", 0.50, 0.004, 0, 0],
            ["paint", "frmPrincipal", 0.60, 0.001, 0, 0]
        ],
        "samples": [],
        "stacks": [],
        "dropped": 0
    });
    std::fs::write(&trace, text.to_string()).unwrap();
    let (rec, found) = profiler::load_trace(&mut ide.ui, &state, &trace).unwrap();
    assert_eq!(rec.blocks.len(), 3);
    assert_eq!(found, 1, "o handler do rastro está no código");

    let (file, lines) = aylis_project::sync::handler_lines(&project, project.language, "frmPrincipal", &["btnSalvar_click".to_string()]).unwrap();
    let line = lines[0].expect("a linha do handler");
    let (_, notes) = linemarks::marks_of(&file);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0].0, line);
    assert!(notes[0].1.starts_with("2× · 3.00 ms"), "{notes:?}");
    // O fonte aberto depois mostra a nota.
    let w = codewindow::open(&mut ide.ui, &file, 1).unwrap();
    assert_eq!(ide.ui.get::<Memo>(w.memo).unwrap().line_notes(), notes.as_slice());

    // Um rastro de outro app (nenhum handler no código) não apaga as notas.
    let other = base.join(format!("outro.{}", profiler::TRACE_EXTENSION));
    std::fs::write(&other, r#"{"aylis_profile":1,"spans":[["handler","frmOutro.btn_click",0.1,0.001,0,0]]}"#).unwrap();
    assert_eq!(profiler::load_trace(&mut ide.ui, &state, &other).unwrap().1, 0);
    assert_eq!(linemarks::marks_of(&file).1, notes);
    drop(ide);
    let _ = std::fs::remove_dir_all(&base);
}
