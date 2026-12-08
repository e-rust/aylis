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
