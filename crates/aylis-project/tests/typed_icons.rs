//! Os ícones de pacote tipados e conferidos: a constante (`aylis::icons::material::ADD`) citada no
//! código conta como uso e vai para o app; as propriedades de ícone têm o `IconRef` no acesso
//! tipado do Rust e as constantes dos ícones citados nas outras linguagens; o check aponta o nome
//! que o pacote não tem (nos forms, no código, na lista `icons`) com o nome atual de um nome
//! antigo do Material Icons, e o ícone do app num formato que não lê.

use aylis_project::{Language, Project, check, codegen, create};

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aylis-typed-icons-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// O form principal com um botão de ícone (`icon`).
fn with_button(project: &Project, icon: &str) {
    let form = project.dir().join(&project.forms[0].file);
    let mut layout: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&form).unwrap()).unwrap();
    layout["root"]["children"] = serde_json::json!([{ "class": "Button", "name": "btnTocar", "text": "Tocar", "icon": icon }]);
    std::fs::write(&form, serde_json::to_string_pretty(&layout).unwrap()).unwrap();
}

/// Acrescenta `code` ao fim do código do form principal.
fn append_code(project: &Project, code: &str) {
    let source = codegen::form_source(project, &project.forms[0].name).expect("o código do form");
    let mut text = std::fs::read_to_string(&source).unwrap();
    text.push_str(code);
    std::fs::write(&source, text).unwrap();
}

#[test]
fn icon_constants_follow_one_rule() {
    // A regra do `build.rs` do aylis-icons (as constantes) e a do aylis-build (quem acha a
    // constante citada) são a mesma, para todo nome dos pacotes.
    let names = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../aylis-icons/names");
    let mut seen = 0;
    for entry in std::fs::read_dir(&names).unwrap().flatten() {
        let text = std::fs::read_to_string(entry.path()).unwrap();
        for name in text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
            assert_eq!(aylis_build::icon_constant(name), aylis_icons::constant_name(name), "{name}");
            seen += 1;
        }
    }
    assert!(seen > 20_000, "{seen} nomes");
    assert_eq!(aylis_icons::material_rounded::PLAY_ARROW.as_str(), "material-rounded:play_arrow");
    assert_eq!(aylis_icons::fluent::PAUSE_FILL.as_str(), "fluent:pause-fill");
}

#[test]
fn the_cited_constants_are_found_in_every_form() {
    let packs: Vec<String> = ["material", "material-rounded", "fluent"].map(String::from).to_vec();
    let text = "set_icon(ui, aylis::icons::material_rounded::PLAY_ARROW);\nicons.material.ADD\nicons_fluent_PAUSE_FILL\nmaterial::Add // não é constante\nmeu_material::X";
    let found = aylis_build::cited_icon_constants(text, &packs);
    assert!(found.contains(&("material-rounded".into(), "PLAY_ARROW".into())), "{found:?}");
    assert!(found.contains(&("material".into(), "ADD".into())), "{found:?}");
    assert!(found.contains(&("fluent".into(), "PAUSE_FILL".into())), "{found:?}");
    assert_eq!(found.len(), 3, "{found:?}");
}

#[test]
fn the_constants_imported_in_a_list_are_found() {
    // `use ...::material::{ADD, DELETE}` compilava, mas os ícones não iam para o app.
    let packs: Vec<String> = ["material", "material-rounded", "fluent"].map(String::from).to_vec();
    let text = "use aylis::icons::material::{ADD, DELETE as APAGAR, self};\nuse aylis::icons::{fluent::{PAUSE_FILL}, material_rounded::PLAY_ARROW};\nuse aylis::icons::material::{\n    HOME,\n    // SEARCH, comentado\n};";
    let found = aylis_build::cited_icon_constants(text, &packs);
    for (pack, constant) in [("material", "ADD"), ("material", "DELETE"), ("fluent", "PAUSE_FILL"), ("material-rounded", "PLAY_ARROW"), ("material", "HOME")] {
        assert!(found.contains(&(pack.into(), constant.into())), "{pack}::{constant}: {found:?}");
    }
    assert_eq!(found.len(), 5, "{found:?}");
}

#[test]
fn the_check_warns_about_the_icon_imports_it_cannot_follow() {
    // Com o `*` ou um apelido para o módulo, o build não sabe que ícones o código usa: o check
    // avisa, porque o ícone sumiria do app sem erro de compilação.
    let project = create(&temp("opaque"), "Toca", Language::Rust).unwrap();
    with_button(&project, "material:home");
    append_code(&project, "\nuse aylis::icons::material::*;\nuse aylis::icons::fluent as fl;\n");
    let issues = check::project(&project, None, false);
    let texts: Vec<String> = issues.iter().map(|i| i.message.clone()).collect();
    assert!(texts.iter().any(|t| t.contains("material::*")), "{texts:?}");
    assert!(texts.iter().any(|t| t.contains("fluent as fl")), "{texts:?}");
}

#[test]
fn a_constant_in_the_code_puts_the_icon_in_the_app() {
    let project = create(&temp("embed"), "Toca", Language::Rust).unwrap();
    with_button(&project, "material:home");
    append_code(&project, "\nfn tocar() -> aylis::IconRef { aylis::icons::material_rounded::PLAY_ARROW.into() }\n");
    codegen::generate(&project).unwrap();
    let pack = std::fs::read_to_string(project.dir().join("assets/icons/material-rounded.txt")).expect("o pacote do app");
    assert!(pack.lines().any(|l| l.starts_with("play_arrow\t")), "a constante citada vai para o app");
    let material = std::fs::read_to_string(project.dir().join("assets/icons/material.txt")).unwrap();
    assert!(material.lines().any(|l| l.starts_with("home\t")), "o do form continua");
}

#[test]
fn the_icon_properties_are_typed_in_rust() {
    let project = create(&temp("rust"), "Toca", Language::Rust).unwrap();
    with_button(&project, "material:home");
    codegen::generate(&project).unwrap();
    let button = std::fs::read_to_string(project.code_dir().join("generated/components/classes/Button.rs")).unwrap();
    assert!(button.contains("pub fn icon(self, ui: &Ui) -> aylis::prelude::IconRef"), "{button}");
    assert!(button.contains("pub fn set_icon(self, ui: &mut Ui, value: impl Into<aylis::prelude::IconRef>)"), "{button}");
    // O que não é ícone segue como texto.
    assert!(button.contains("pub fn set_text(self, ui: &mut Ui, value: impl Into<String>)"), "{button}");
}

#[test]
fn the_other_languages_get_the_cited_icon_constants() {
    for (language, code, expected) in [
        (Language::Python, "\n# icons.material.ADD\n", vec!["class icons:", "    class material:", "        ADD = \"material:add\""]),
        (Language::TypeScript, "\n// icons.material_rounded.PLAY_ARROW\n", vec!["export const icons = {", "    material_rounded: {", "        PLAY_ARROW: \"material-rounded:play_arrow\","]),
        (Language::CSharp, "\n// icons.fluent.PAUSE_FILL\n", vec!["public static class icons", "public const string PAUSE_FILL = \"fluent:pause-fill\";"]),
        (Language::Pascal, "\n{ icons_material_ADD }\n", vec!["  icons_material_ADD = 'material:add';"]),
    ] {
        let project = create(&temp(&format!("{language:?}")), "Toca", language).unwrap();
        with_button(&project, "material:home");
        append_code(&project, code);
        codegen::generate(&project).unwrap();
        let file = project.code_dir().join(aylis_project::bindings::file(language));
        let text = std::fs::read_to_string(&file).unwrap();
        for e in &expected {
            assert!(text.contains(e), "{language:?}: falta {e:?} em {}", file.display());
        }
        if language == Language::Pascal {
            let constants = text.find("icons_material_ADD").unwrap();
            assert!(constants < text.find("\nimplementation").unwrap(), "no interface do Pascal");
        }
        if language == Language::CSharp {
            assert!(text.trim_end().ends_with('}'), "dentro do namespace");
        }
    }
}

#[test]
fn missing_and_renamed_icons_are_pointed_with_the_current_name() {
    let mut project = create(&temp("check"), "Toca", Language::Rust).unwrap();
    project.icons = vec!["material:panorama_fish_eye".into(), "material:add".into(), "sempacote".into()];
    project.publish.icon = "assets/images/logo.gif".into();
    project.save().unwrap();
    with_button(&project, "material:expand_more");
    append_code(&project, "\nconst A: aylis::icons::PackIcon = aylis::icons::material::EXPAND_MORE;\nconst B: &str = \"material:nao_existe_mesmo\";\n");
    let issues = check::project(&project, None, false);
    let messages: Vec<&str> = issues.iter().map(|i| i.message.as_str()).collect();
    let has = |needle: &str| messages.iter().any(|m| m.contains(needle));
    assert!(has("material:expand_more não existe") && has("o nome atual é material:keyboard_arrow_down"), "{messages:#?}");
    assert!(issues.iter().any(|i| i.component == "btnTocar" && i.message.contains("expand_more")), "o do form aponta o componente");
    assert!(has("a lista icons do projeto: o ícone material:panorama_fish_eye") && has("material:circle"), "{messages:#?}");
    assert!(has("'sempacote'"), "{messages:#?}");
    assert!(!has("o ícone material:add"), "o que existe não é apontado: {messages:#?}");
    assert!(has("a constante material::EXPAND_MORE não existe") && has("material::KEYBOARD_ARROW_DOWN"), "{messages:#?}");
    assert!(has("material:nao_existe_mesmo não existe no pacote material"), "{messages:#?}");
    assert!(has("logo.gif") && has("PNG, JPEG ou SVG"), "{messages:#?}");
    assert!(issues.iter().filter(|i| i.message.contains("ícone") || i.message.contains("constante")).all(|i| !i.error), "são avisos");
}
