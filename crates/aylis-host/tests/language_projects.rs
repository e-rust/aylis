//! Projetos da IDE em cada linguagem: cria o projeto, põe um handler no `on_show` do form
//! principal (que fecha a tela), gera o código, compila pelo `aylis-tools` e roda pelo
//! aylis-host com o projeto. Confere também que gerar de novo mantém o corpo do handler.
//! Linguagens sem compilador na máquina são puladas (variáveis: veja `linguagens.rs`).
//!
//! Os `*_subfolder` fazem o mesmo com o form principal numa subpasta (`forms/painel/`), que se
//! repete no código, e com o fonte de um projeto de antes (no lugar de sempre, com o nome único)
//! movido pela geração.

use std::path::PathBuf;
use std::process::Command;

use aylis_project::{Language, codegen};
use aylis_tools::{Control, hostlang};

/// O corpo vazio que a IDE gera e o que o teste põe no lugar (fechar a tela).
fn close_body(lang: Language) -> (&'static str, &'static str) {
    match lang {
        Language::TypeScript => ("void aylis, sender;", "void sender; aylis.send(\"close\");"),
        Language::CSharp => ("public static void ao_abrir(Aylis aylis, AylisUi.Form sender)\n    {\n", "public static void ao_abrir(Aylis aylis, AylisUi.Form sender)\n    {\n        aylis.Send(\"close\");\n"),
        Language::Java => ("public static void ao_abrir(Aylis aylis, Components.Form sender) {\n", "public static void ao_abrir(Aylis aylis, Components.Form sender) {\n        aylis.send(\"close\");\n"),
        Language::Go => ("ao_abrir(app *aylis.Aylis, sender aylisForm) {\n", "ao_abrir(app *aylis.Aylis, sender aylisForm) {\n\tapp.Send(\"close\", nil)\n"),
        Language::Cpp => ("    (void)sender;\n", "    (void)sender;\n    app.send(\"close\");\n"),
        Language::Pascal => ("Sender: TForm);\nbegin\n", "Sender: TForm);\nbegin\n  Aylis.Send('close');\n"),
        _ => unreachable!(),
    }
}

fn try_language(lang: Language) {
    try_project(lang, false);
}

/// O fonte de antes de a subpasta se repetir no código (relativo à pasta da linguagem) e o texto
/// dele, a partir do de agora (`text`): no lugar de sempre, com o nome único, e com os caminhos,
/// o namespace e o pacote de quando estava lá.
fn old_layout(lang: Language, text: &str) -> (&'static str, String) {
    match lang {
        Language::TypeScript => ("src/forms/painel_principal.ts", text.replace("\"../../aylis.ts\"", "\"../aylis.ts\"").replace("\"../components.ts\"", "\"./components.ts\"")),
        Language::CSharp => ("src/Forms/FrmPrincipal.cs", text.replace("namespace App.Forms.Painel;", "namespace App.Forms;")),
        Language::Java => ("src/forms/FrmPrincipal.java", text.replace("package forms.painel;", "package forms;").replace("import forms.Components;\n", "")),
        Language::Cpp => ("src/forms/painel_principal.cpp", text.replace("\"../../aylis.hpp\"", "\"../aylis.hpp\"").replace("\"../forms.hpp\"", "\"forms.hpp\"").replace("\"../components.hpp\"", "\"components.hpp\"")),
        Language::Pascal => ("src/forms/painel_principal.pas", text.to_string()),
        _ => unreachable!(),
    }
}

fn try_project(lang: Language, subfolder: bool) {
    let Ok(tc) = hostlang::find(lang) else {
        eprintln!("[aylis-skip] {}: sem compilador, pulado", lang.name());
        return;
    };
    let base = std::env::temp_dir().join(format!("aylis_proj_{}{}_{}", lang.name().replace(['#', '+', ' '], "x"), if subfolder { "_sub" } else { "" }, std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let mut project = aylis_project::create(&base, "Loja", lang).unwrap();
    if subfolder {
        project.move_form("frmPrincipal", "forms/painel/principal.json").unwrap();
        // Outro form com o mesmo nome de arquivo noutra subpasta: os dois fontes `principal`
        // compilam juntos (no Visual C++, os objetos não se sobrescrevem).
        project.add_form("frmVendas", "Vendas").unwrap();
        project.move_form("frmVendas", "forms/vendas/principal.json").unwrap();
    }
    // O form principal ganha o on_show.
    let form_path = project.file(&project.form("frmPrincipal").unwrap().file);
    let mut layout: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&form_path).unwrap()).unwrap();
    layout["root"]["on_show"] = "ao_abrir".into();
    // Um ScrollBox: a classe gerada tem um método que recebe um componente (`scroll_to`), que
    // precisa compilar em cada linguagem.
    let scroll = serde_json::json!({ "class": "ScrollBox", "name": "scrLista" });
    match layout["root"]["children"].as_array_mut() {
        Some(children) => children.push(scroll),
        None => layout["root"]["children"] = serde_json::json!([scroll]),
    }
    std::fs::write(&form_path, serde_json::to_string_pretty(&layout).unwrap()).unwrap();
    codegen::generate(&project).unwrap();
    let source = codegen::form_source(&project, "frmPrincipal").unwrap();
    let text = std::fs::read_to_string(&source).unwrap();
    let (empty, close) = close_body(lang);
    assert!(text.contains(empty), "{}: o stub gerado\n{text}", lang.name());
    std::fs::write(&source, text.replacen(empty, close, 1)).unwrap();
    // Gerar de novo não perde o que o usuário escreveu.
    codegen::generate(&project).unwrap();
    let again = std::fs::read_to_string(&source).unwrap();
    assert!(again.contains(close), "{}: o corpo do handler sumiu\n{again}", lang.name());
    assert_eq!(again.matches("ao_abrir").count(), text.replacen(empty, close, 1).matches("ao_abrir").count(), "{}: sem duplicar", lang.name());
    if subfolder {
        assert!(source.starts_with(project.code_dir().join(if lang == Language::CSharp { "src/Forms/Painel" } else { "src/forms/painel" })), "{}: o fonte na subpasta: {}", lang.name(), source.display());
        // Um projeto de antes: o fonte no lugar de sempre; a geração o leva para a subpasta.
        let (flat, old) = old_layout(lang, &again);
        let flat = project.code_dir().join(flat);
        std::fs::remove_file(&source).unwrap();
        std::fs::write(&flat, &old).unwrap();
        codegen::generate(&project).unwrap();
        let moved = std::fs::read_to_string(&source).unwrap_or_else(|e| panic!("{}: o fonte não voltou para a subpasta ({e})", lang.name()));
        assert!(!flat.exists(), "{}: o de antes saiu", lang.name());
        assert!(moved.contains(close), "{}: o código do usuário veio junto\n{moved}", lang.name());
        if lang != Language::Java {
            assert_eq!(moved, again, "{}: o mesmo texto de quem nasceu na subpasta", lang.name());
        }
    }

    let out = project.dir().join(".aylis/build");
    let mut lines = Vec::new();
    let control = Control::default();
    let backend = hostlang::build(&project, &tc, &out, false, &control, &mut |e| lines.push(format!("{e:?}")))
        .unwrap_or_else(|e| panic!("{}: compilação: {e}\n{}", lang.name(), lines.join("\n")));
    let png = base.join("tela.png");
    let output = Command::new(env!("CARGO_BIN_EXE_aylis-host"))
        .current_dir(project.code_dir())
        .arg("--png")
        .arg(&png)
        .arg("--project")
        .arg(&project.path)
        .arg("--")
        .args(&backend)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success() && png.is_file(), "{}: {stderr}", lang.name());
    let _ = std::fs::remove_dir_all(PathBuf::from(&base));
}

#[test]
fn typescript_subfolder() {
    try_project(Language::TypeScript, true);
}

#[test]
fn csharp_subfolder() {
    try_project(Language::CSharp, true);
}

#[test]
fn java_subfolder() {
    try_project(Language::Java, true);
}

#[test]
fn cpp_subfolder() {
    try_project(Language::Cpp, true);
}

#[test]
fn pascal_subfolder() {
    try_project(Language::Pascal, true);
}

#[test]
fn typescript_project() {
    try_language(Language::TypeScript);
}

#[test]
fn csharp_project() {
    try_language(Language::CSharp);
}

#[test]
fn java_project() {
    try_language(Language::Java);
}

#[test]
fn go_project() {
    try_language(Language::Go);
}

#[test]
fn cpp_project() {
    try_language(Language::Cpp);
}

#[test]
fn pascal_project() {
    try_language(Language::Pascal);
}
