//! Antes de compilar, os fontes alterados nos editores vão para o disco (a compilação lê o
//! disco: o app rodava com o código velho; conferência de 08/11).

use aylis_ide::document::Document;
use aylis_ide::state::shared;
use aylis_ide::{app, codewindow};

#[test]
fn edited_code_is_saved_before_building() {
    let dir = std::env::temp_dir().join(format!("aylis-salvar-antes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("principal.rs");
    std::fs::write(&file, "fn ok_click() {\n}\n").unwrap();
    let state = shared(Document::new());
    let mut ide = app::build(state.clone());
    let form = ide.form;
    ide.ui.show(form).unwrap();
    codewindow::open(&mut ide.ui, &file, 1).unwrap();
    codewindow::edit_text(&mut ide.ui, &file, "fn ok_click() {\n}\n", "", false).unwrap();
    assert!(std::fs::read_to_string(&file).unwrap().contains("ok_click"), "ainda não salvo");
    assert_eq!(codewindow::save_all(&mut ide.ui), 1);
    assert!(!std::fs::read_to_string(&file).unwrap().contains("ok_click"), "salvo antes de compilar");
    assert_eq!(codewindow::save_all(&mut ide.ui), 0, "nada mais a salvar");
    let _ = std::fs::remove_dir_all(&dir);
}

/// O Salvar passa a array as listas com `;` dos forms sem mudança, que ele não regravava (a
/// conversão ao ler sai em 30/12/2026), e não toma isso por mudança de outro programa.
#[test]
fn saving_converts_the_old_lists_of_unchanged_forms() {
    let dir = std::env::temp_dir().join(format!("aylis-listas-antigas-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let project = aylis_project::create(&dir, "Listas").unwrap();
    let entry = project.forms[0].clone();
    let path = project.file(&entry.file);
    let text = format!(r#"{{"aylis":1,"root":{{"class":"Form","name":"{}","children":[{{"class":"ListBox","name":"lst","items":"A;B"}}]}}}}"#, entry.name);
    std::fs::write(&path, text).unwrap();
    let state = shared(Document::open(&path).unwrap());
    state.borrow_mut().doc.disk = aylis_project::FileStamp::read(&path);
    state.borrow_mut().project = Some(project);
    assert!(!state.borrow().doc.modified);
    assert_eq!(aylis_ide::actions::save_all(&state), 0);
    let saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(saved["root"]["children"][0]["items"], serde_json::json!(["A", "B"]));
    assert_eq!(state.borrow().doc.disk, aylis_project::FileStamp::read(&path));
    let _ = std::fs::remove_dir_all(&dir);
}
