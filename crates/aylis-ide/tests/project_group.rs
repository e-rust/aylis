//! O grupo de projetos: vários abertos, um ativo, e as abas de cada um como ficaram.

#![cfg(feature = "desktop")]

use std::path::PathBuf;

use aylis_controls::{TabStrip, TreeView};
use aylis_ide::document::Document;
use aylis_ide::state::shared;
use aylis_ide::{actions, app, group};

#[test]
fn a_group_keeps_each_project_as_it_was() {
    let dir = std::env::temp_dir().join(format!("aylis-ide-group-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // SAFETY: antes de qualquer thread do teste ler o ambiente.
    unsafe { std::env::set_var("AYLIS_TRUSTED_FILE", dir.join("trusted.json")) };
    let projects: Vec<PathBuf> = ["Loja", "Servidor", "Painel"]
        .iter()
        .map(|name| {
            let p = aylis_project::new_project::create_with(&dir, name, &Default::default()).unwrap();
            aylis_tools::trust::trust(&p.dir()).unwrap();
            p.path
        })
        .collect();
    let file = dir.join("Empresa.aylisgroup");

    let state = shared(Document::new());
    let mut ide = app::build(state.clone());
    let (ui, ids) = (&mut ide.ui, ide.ids);
    ui.show(ids.form).unwrap();
    let active = || state.borrow().project.as_ref().map(|p| p.name.clone()).unwrap_or_default();
    let tabs = |ui: &aylis_core::Ui| {
        let strip = ui.children(ids.tabs).iter().copied().find(|&c| ui.get::<TabStrip>(c).is_some()).unwrap();
        let s = ui.get::<TabStrip>(strip).unwrap();
        (strip, s.tabs().iter().map(|t| t.detail.clone()).collect::<Vec<_>>(), s.tab_index)
    };

    // O projeto aberto entra no grupo novo; os outros, um a um, e cada um fica ativo.
    actions::open_project(ui, &state, &ids, &projects[0]);
    assert!(group::create(ui, &state, &file));
    for p in &projects[1..] {
        assert!(group::add(ui, &state, &ids, p), "{}", state.borrow().status);
    }
    app::refresh(ui, &state, &ids);
    assert_eq!(active(), "Painel");
    assert_eq!(aylis_project::group::ProjectGroup::open(&file).unwrap().projects.len(), 3);
    let (strip, details, _) = tabs(ui);
    assert_eq!(details.len(), 3, "a aba de cada um: {details:?}");
    assert!(["Loja", "Servidor", "Painel"].iter().all(|n| details.iter().any(|d| d == n)), "{details:?}");

    // Uma alteração sem salvar, e a troca pela aba de outro projeto.
    state.borrow_mut().doc.modified = true;
    let loja = details.iter().position(|d| d == "Loja").unwrap();
    ui.fire(strip, "on_change", &aylis_core::EventArgs::Value(aylis_core::PropValue::Int(loja as i64)));
    assert_eq!(active(), "Loja");
    let (_, after, index) = tabs(ui);
    assert_eq!(after, details, "as abas ficam no lugar");
    assert_eq!(index as usize, loja);
    assert!(state.borrow().any_modified(), "a alteração do Painel continua contando");
    assert!(!actions::close_project(ui, &state), "e fechar avisa");
    state.borrow_mut().leave_warned = false;

    // A árvore: o grupo, os três projetos, e só o ativo em negrito.
    let tree = |ui: &aylis_core::Ui| {
        let id = ui.children(ids.project).iter().copied().find(|&c| ui.get::<TreeView>(c).is_some()).unwrap();
        ui.get::<TreeView>(id).unwrap().nodes().to_vec()
    };
    let nodes = tree(ui);
    assert_eq!((nodes.len(), nodes[0].children.len()), (1, 3));
    assert_eq!(nodes[0].children.iter().filter(|n| n.bold).map(|n| n.text.as_str()).collect::<Vec<_>>(), ["Loja"]);

    // Salvar tudo salva também o Painel, que voltou a ficar como estava.
    assert_eq!(actions::save_all(&state), 0);
    assert!(!state.borrow().any_modified(), "{}", state.borrow().status);
    assert!(group::activate(ui, &state, &ids, &projects[2]));
    assert_eq!((active().as_str(), state.borrow().tab_count()), ("Painel", 1));

    // O código de outro projeto à vista leva o ativo junto.
    let code = projects[1].parent().unwrap().join("rust/src/main.rs");
    aylis_ide::codewindow::open(ui, &code, 1).unwrap();
    state.borrow_mut().code_view = true;
    app::refresh(ui, &state, &ids);
    assert_eq!(active(), "Servidor");
    assert!(state.borrow().code_view, "o código continua à vista");

    // Subir, e tirar o ativo: o vizinho assume, e os arquivos ficam.
    group::shift(&state, &projects[1], -1);
    assert!(state.borrow().group.as_ref().unwrap().projects[0].ends_with("Servidor.aylisproj"));
    group::remove(ui, &state, &ids, &projects[1]);
    app::refresh(ui, &state, &ids);
    assert_eq!(active(), "Loja");
    assert!(projects[1].is_file());
    assert_eq!(aylis_project::group::ProjectGroup::open(&file).unwrap().projects.len(), 2);

    // Fechar e abrir de novo pelo arquivo.
    assert!(actions::close_project(ui, &state), "{}", state.borrow().status);
    assert!(state.borrow().group.is_none() && state.borrow().parked.is_empty());
    actions::open_recent(ui, &state, &ids, &file);
    app::refresh(ui, &state, &ids);
    assert!(state.borrow().group.is_some());
    assert!(!active().is_empty(), "{}", state.borrow().status);
    // Um projeto de fora fecha o grupo; sem grupo, a árvore volta a ser só a do projeto.
    actions::open_project(ui, &state, &ids, &projects[1]);
    app::refresh(ui, &state, &ids);
    assert!(state.borrow().group.is_none());
    assert_eq!(active(), "Servidor");
    assert!(tree(ui).len() > 1);
    let _ = std::fs::remove_dir_all(&dir);
}
