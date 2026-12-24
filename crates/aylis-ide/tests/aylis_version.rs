//! Abrir um projeto gerado por outra versão do Aylis: a IDE pergunta antes de trocar a dele.

use aylis_core::ModalResult;
use aylis_ide::document::Document;
use aylis_ide::state::shared;
use aylis_ide::{actions, app};
use aylis_project::{Project, SDK_CRATES_IO, codegen};

/// Abre um projeto do crates.io que está na 0.1.7 e responde à pergunta.
fn opened(name: &str, answer: ModalResult) -> (String, Option<String>) {
    let dir = std::env::temp_dir().join(format!("aylis-version-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let project = aylis_project::create(&dir, "Loja").unwrap();
    let ours = codegen::project_aylis_version(&project).unwrap();
    let cargo = project.code_dir().join("Cargo.toml");
    let old = std::fs::read_to_string(&cargo).unwrap().replace(&format!("version = \"{ours}\""), "version = \"0.1.7\"");
    std::fs::write(&cargo, old).unwrap();
    aylis_tools::trust::trust(&project.dir()).unwrap();

    let state = shared(Document::new());
    let mut ide = app::build(state.clone());
    let ids = ide.ids;
    ide.ui.show(ide.form).unwrap();
    actions::open_project(&mut ide.ui, &state, &ids, &project.path);
    // Antes da resposta, gerar não troca nada, nem no arquivo do projeto.
    codegen::generate(state.borrow().project.as_ref().unwrap()).unwrap();
    assert_eq!(codegen::project_aylis_version(&project).as_deref(), Some("0.1.7"));
    assert_eq!(Project::open(&project.path).unwrap().sdk, SDK_CRATES_IO);

    let asking = *ide.ui.open_forms().last().unwrap();
    assert_ne!(asking, ide.form, "a pergunta está aberta");
    ide.ui.set_modal_result(asking, answer);
    codegen::generate(state.borrow().project.as_ref().unwrap()).unwrap();
    let result = (Project::open(&project.path).unwrap().sdk, codegen::project_aylis_version(&project));
    aylis_tools::trust::forget_dir(&project.dir());
    let _ = std::fs::remove_dir_all(&dir);
    (result.0, result.1.filter(|v| *v != ours))
}

#[test]
fn another_version_is_only_changed_with_a_yes() {
    assert_eq!(opened("yes", ModalResult::Yes), (SDK_CRATES_IO.to_string(), None), "acompanha a IDE");
    assert_eq!(opened("no", ModalResult::No), ("0.1.7".to_string(), Some("0.1.7".to_string())), "fixado");
    // Fechar a caixa é não.
    assert_eq!(opened("closed", ModalResult::Cancel).0, "0.1.7");
}
