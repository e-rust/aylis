//! Tradução: arquivo por idioma, textos dos forms e do código, troca em execução.

use aylis_core::Ui;
use aylis_project::*;

fn temp(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aylis_i18n_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn texts_are_extracted_translated_and_switched_at_runtime() {
    let base = temp("a");
    let project = create(&base, "Loja", Language::Rust).unwrap();
    let form = r#"{ "aylis": 1, "root": { "class": "Form", "name": "frmPrincipal", "caption": "Clientes", "children": [
        { "class": "Button", "name": "btnSalvar", "text": "Salvar" },
        { "class": "Edit", "name": "edtNome", "placeholder": "Nome" },
        { "class": "ComboBox", "name": "cbUf", "items": "Sim;Não" } ] } }"#;
    std::fs::write(project.file("forms/principal.json"), form).unwrap();
    std::fs::write(project.code_dir().join("src/extra.rs"), r#"fn f(ui: &Ui) { ui.tr("Salvo com sucesso"); let s = str("não"); }"#).unwrap();

    // extrair: os textos dos forms e os tr("...") do código, sem o str(...)
    let texts = i18n::texts(&project).unwrap();
    for t in ["Clientes", "Salvar", "Nome", "Sim", "Não", "Salvo com sucesso"] {
        assert!(texts.contains(t), "{t}");
    }
    assert!(!texts.contains("não"));
    // juntar (o que a aba Traduções mostra) não grava: passar pela aba não cria idioma
    let merged = i18n::merge_locale(&project, "en-US").unwrap();
    assert!(merged.added >= 6 && merged.saved.is_empty() && !merged.path.exists());
    assert!(i18n::languages(&project).is_empty());
    let (path, added, missing) = i18n::update_locale(&project, "en-US").unwrap();
    assert!(added >= 6 && missing == added);
    // traduz alguns e atualiza de novo: as traduções ficam
    let mut map: std::collections::BTreeMap<String, String> = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    for (k, v) in [("Clientes", "Customers"), ("Salvar", "Save"), ("Nome", "Name"), ("Sim", "Yes"), ("Não", "No"), ("Salvo com sucesso", "Saved")] {
        map.insert(k.into(), v.into());
    }
    i18n::save_locale(&project, "en-US", &map).unwrap();
    let (_, added, _) = i18n::update_locale(&project, "en-US").unwrap();
    assert_eq!(added, 0);
    assert_eq!(i18n::languages(&project), ["en-US"]);

    // abrir em inglês
    let mut en = project.clone();
    en.locale = "en-US".into();
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let main = install(&mut ui, &en).unwrap();
    let button = ui.find_in(main, "btnSalvar").unwrap();
    assert_eq!(ui.get_prop(main, "caption").unwrap().to_str().unwrap().to_string(), "Customers");
    assert_eq!(ui.get_prop(button, "text").unwrap().to_str().unwrap().to_string(), "Save");
    assert_eq!(ui.get::<aylis_controls::ComboBox>(ui.find_in(main, "cbUf").unwrap()).unwrap().items, "Yes;No");
    assert_eq!(ui.tr("Salvo com sucesso"), "Saved");
    assert_eq!(ui.tr("sem tradução"), "sem tradução");
    // texto mudado pelo código não volta ao trocar de idioma
    let edit = ui.find_in(main, "edtNome").unwrap();
    ui.set_prop(edit, "placeholder", "do código").unwrap();
    // trocar para português com o app aberto (sem arquivo: os originais)
    i18n::set_language(&mut ui, "pt-BR");
    assert_eq!(ui.get_prop(button, "text").unwrap().to_str().unwrap().to_string(), "Salvar");
    assert_eq!(ui.get_prop(edit, "placeholder").unwrap().to_str().unwrap().to_string(), "do código");
    assert_eq!(ui.locale().decimal_separator, ',');
    i18n::set_language(&mut ui, "en-US");
    assert_eq!(ui.get_prop(button, "text").unwrap().to_str().unwrap().to_string(), "Save");
    assert_eq!(ui.locale().decimal_separator, '.');
    let _ = std::fs::remove_dir_all(&base);
}

/// Texto sem letra nenhuma não vai para a lista das traduções.
#[test]
fn texts_without_letters_are_not_translated() {
    for t in ["-", ".00", "0", "0,25×", "00:00", "0.0.0", "+"] {
        assert!(!aylis_project::i18n::translatable(t), "{t}");
    }
    for t in ["Salvar", "R$ 0,00", "Olá!"] {
        assert!(aylis_project::i18n::translatable(t), "{t}");
    }
}

/// O `accessible_name` (o que o leitor de tela fala) e o `helper` do `Edit` são texto para o
/// usuário: entram na lista e são traduzidos ao abrir.
#[test]
fn the_accessible_name_and_the_helper_are_translated() {
    let base = temp("acc");
    let project = create(&base, "Loja", Language::Rust).unwrap();
    let form = r#"{ "aylis": 1, "root": { "class": "Form", "name": "frmPrincipal", "children": [
        { "class": "Button", "name": "btnSalvar", "text": "Ok", "accessible_name": "Salvar o cliente" },
        { "class": "Edit", "name": "edtNome", "helper": "Como no documento" } ] } }"#;
    std::fs::write(project.file("forms/principal.json"), form).unwrap();
    let texts = i18n::texts(&project).unwrap();
    for t in ["Salvar o cliente", "Como no documento"] {
        assert!(texts.contains(t), "{t}");
    }
    let mut map = std::collections::BTreeMap::new();
    map.insert("Salvar o cliente".to_string(), "Save the customer".to_string());
    map.insert("Como no documento".to_string(), "As in the document".to_string());
    i18n::save_locale(&project, "en-US", &map).unwrap();
    let mut en = project.clone();
    en.locale = "en-US".into();
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let main = install(&mut ui, &en).unwrap();
    let text = |ui: &Ui, name: &str, prop: &str| ui.get_prop(ui.find_in(main, name).unwrap(), prop).unwrap().to_str().unwrap().to_string();
    assert_eq!(text(&ui, "btnSalvar", "accessible_name"), "Save the customer");
    assert_eq!(text(&ui, "edtNome", "helper"), "As in the document");
    let _ = std::fs::remove_dir_all(&base);
}

/// O plural (06/12): o `tr_plural` do código (e o `TrPlural` das outras linguagens) entra com as
/// formas do idioma (o russo: one, few, many, other); um texto que virou plural guarda a tradução
/// que tinha na `other`; a nota e a revisão passam pela gravação e pela leitura.
#[test]
fn plural_texts_get_the_forms_of_the_language() {
    let base = temp("plural");
    let project = create(&base, "Loja", Language::Rust).unwrap();
    let src = project.code_dir().join("src");
    std::fs::write(src.join("lista.rs"), r#"fn f(ui: &Ui, v: &[u8]) { ui.tr_plural(v.len().max(1), "{0} arquivo", "{0} arquivos"); }"#).unwrap();
    std::fs::write(src.join("extra.pas"), "procedure F; begin S := TrPlural(Length(A), '{0} pasta', '{0} pastas'); end;").unwrap();
    std::fs::write(src.join("extra.rs"), r#"fn g(ui: &Ui) { ui.tr("{0} linhas"); }"#).unwrap();
    let (texts, plurals) = i18n::texts_and_plurals(&project).unwrap();
    for t in ["{0} arquivos", "{0} pastas"] {
        assert!(texts.contains(t) && plurals.contains(t), "{t}");
    }
    assert!(!texts.contains("{0} arquivo"), "a chave é a forma do plural");

    // Um idioma com tradução simples de um texto que virou plural.
    std::fs::create_dir_all(project.file("locales")).unwrap();
    std::fs::write(project.file("locales/ru.json"), "{\n  \"{0} pastas\": \"{0} папки\"\n}\n").unwrap();
    let merged = i18n::merge_locale(&project, "ru").unwrap();
    let names = |e: &i18n::LocaleEntry| e.plural.keys().cloned().collect::<Vec<_>>();
    assert_eq!(names(&merged.map["{0} arquivos"]), ["few", "many", "one", "other"]);
    assert_eq!(merged.map["{0} pastas"].plural["other"], "{0} папки");
    assert!(merged.map["{0} pastas"].text.is_empty());
    assert!(!merged.map["{0} linhas"].is_plural());
    // O japonês tem uma forma só.
    assert_eq!(names(&i18n::merge_locale(&project, "ja").unwrap().map["{0} arquivos"]), ["other"]);

    // Gravar e ler de novo: as formas, a nota e a revisão.
    let mut map = merged.map;
    let entry = map.get_mut("{0} arquivos").unwrap();
    for (c, t) in [("one", "{0} файл"), ("few", "{0} файла"), ("many", "{0} файлов"), ("other", "{0} файла")] {
        entry.plural.insert(c.into(), t.into());
    }
    entry.note = "a contagem da lista".into();
    map.get_mut("{0} linhas").unwrap().review = "{0} linha(s)".into();
    let path = i18n::save_locale(&project, "ru", &map).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let again = i18n::read_locale(&text);
    assert_eq!(again["{0} arquivos"], map["{0} arquivos"], "{text}");
    assert_eq!(again["{0} linhas"].review, "{0} linha(s)", "{text}");
    let merged = i18n::merge_locale(&project, "ru").unwrap();
    assert_eq!(merged.to_review, 1);

    // E o app em russo usa as formas.
    let mut ui = Ui::new();
    ui.set_catalog(i18n::parse("ru", &text));
    assert_eq!(ui.tr_plural(21, "{0} arquivo", "{0} arquivos"), "21 файл");
    assert_eq!(ui.tr_plural(12, "{0} arquivo", "{0} arquivos"), "12 файлов");
    let _ = std::fs::remove_dir_all(&base);
}

/// O `locale_auto` (06/12): o app abre no idioma do usuário mais próximo entre o do projeto e os
/// traduzidos; sem nenhum próximo, no do projeto. Desligado, sempre no do projeto.
#[test]
fn the_app_opens_in_the_closest_language_of_the_user() {
    let pick = |preferred: &[&str]| {
        let available: Vec<String> = ["en-US", "es", "zh-TW", "pt-PT"].map(String::from).to_vec();
        let preferred: Vec<String> = preferred.iter().map(|s| s.to_string()).collect();
        i18n::pick_language("pt-BR", &available, &preferred)
    };
    assert_eq!(pick(&["en-US"]), "en-US");
    assert_eq!(pick(&["en-GB", "pt-BR"]), "en-US", "o mesmo idioma de outra região vence o segundo da lista");
    assert_eq!(pick(&["es-MX"]), "es");
    assert_eq!(pick(&["pt-PT"]), "pt-PT");
    assert_eq!(pick(&["pt"]), "pt-BR", "o original também conta");
    assert_eq!(pick(&["pt_BR"]), "pt-BR");
    assert_eq!(pick(&["zh-tw"]), "zh-TW");
    assert_eq!(pick(&["ja-JP", "de", "es-AR"]), "es", "o primeiro que o projeto tem");
    assert_eq!(pick(&["ja-JP"]), "pt-BR", "nenhum: o do projeto");
    assert_eq!(pick(&[]), "pt-BR");

    // Pelo projeto: os `locales/` dele.
    let base = temp("auto");
    let mut project = create(&base, "Loja", Language::Rust).unwrap();
    std::fs::create_dir_all(project.file("locales")).unwrap();
    std::fs::write(project.file("locales/en-US.json"), "{}").unwrap();
    let files = Files::Dir(project.dir());
    project.locale = "pt-BR".into();
    let user = i18n::user_languages();
    let expected = i18n::pick_language("pt-BR", &["en-US".to_string()], &user);
    assert_eq!(i18n::app_language(&project, &files), "pt-BR", "desligado");
    project.locale_auto = true;
    assert_eq!(i18n::app_language(&project, &files), expected, "{user:?}");
    let _ = std::fs::remove_dir_all(&base);
}
