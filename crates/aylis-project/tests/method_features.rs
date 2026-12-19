//! Os métodos que dependem de uma feature do `aylis` ligam a feature quando o código os chama: o
//! `move_to_trash` do `AppLink` liga a `trash`, em qualquer linguagem do projeto (o gerador
//! regrava a lista de features a cada geração, e a posta à mão sumia).

use aylis_project::{Language, Project, codegen, create};

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aylis-method-features-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Acrescenta `code` ao fim do código do form principal.
fn append_code(project: &Project, code: &str) {
    let source = codegen::form_source(project, &project.forms[0].name).expect("o código do form");
    let mut text = std::fs::read_to_string(&source).unwrap();
    text.push_str(code);
    std::fs::write(&source, text).unwrap();
}

/// A linha `aylis = { ... features = [...] }` do `Cargo.toml` gerado.
fn aylis_line(project: &Project) -> String {
    let cargo = std::fs::read_to_string(project.code_dir_of(Language::Rust).join("Cargo.toml")).expect("o Cargo.toml gerado");
    cargo.lines().find(|l| l.trim_start().starts_with("aylis =")).unwrap_or_else(|| panic!("sem a linha do aylis:\n{cargo}")).to_string()
}

#[test]
fn calling_move_to_trash_in_rust_turns_on_the_trash_feature() {
    let dir = temp("rust");
    let project = create(&dir, "Lixeira", Language::Rust).unwrap();
    codegen::generate(&project).unwrap();
    assert!(!aylis_line(&project).contains("\"trash\""), "sem a chamada, sem a feature: {}", aylis_line(&project));
    assert!(!codegen::aylis_features(&project).contains(&"trash"));

    append_code(&project, "\nfn apagar(ui: &mut aylis::prelude::Ui) -> Result<(), String> {\n    aylis::prelude::AppLink::move_to_trash(ui, &[\"velho.txt\".to_string()])\n}\n");
    codegen::generate(&project).unwrap();
    assert!(aylis_line(&project).contains("\"trash\""), "{}", aylis_line(&project));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn calling_move_to_trash_in_other_languages_turns_on_the_trash_feature() {
    for (language, code) in [
        (Language::Python, "\n\ndef apagar(link):\n    link.move_to_trash([\"velho.txt\"])\n"),
        (Language::CSharp, "\n// link.MoveToTrash(new[] { \"velho.txt\" });\n"),
        (Language::TypeScript, "\n// link.moveToTrash([\"velho.txt\"]);\n"),
        (Language::Pascal, "\n{ Link.MoveToTrash(['velho.txt']); }\n"),
    ] {
        let dir = temp(&format!("{language:?}"));
        let project = create(&dir, "Lixeira", language).unwrap();
        codegen::generate(&project).unwrap();
        // O acesso tipado gerado tem o método de todo `AppLink`, e não conta.
        assert!(!codegen::aylis_features(&project).contains(&"trash"), "{language:?}: sem a chamada, sem a feature");
        append_code(&project, code);
        assert!(codegen::aylis_features(&project).contains(&"trash"), "{language:?}: {:?}", codegen::aylis_features(&project));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn the_trash_feature_can_be_asked_by_hand() {
    let dir = temp("hand");
    let mut project = create(&dir, "Lixeira", Language::Rust).unwrap();
    project.features = vec!["trash".into()];
    project.save().unwrap();
    codegen::generate(&project).unwrap();
    assert!(aylis_line(&project).contains("\"trash\""), "{}", aylis_line(&project));
    let _ = std::fs::remove_dir_all(&dir);
}
