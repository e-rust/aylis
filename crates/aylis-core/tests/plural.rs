//! A tradução aperfeiçoada (06/12): o plural pelas regras do CLDR, a tradução de um componente
//! só, os valores das mensagens que não se traduzem e os formatos de cada idioma.

use std::collections::HashMap;

use aylis_core::i18n::{Catalog, PluralCategory, plural_categories, plural_category};
use aylis_core::platform::LocaleInfo;
use aylis_core::Ui;

mod common;
use common::boxy;

/// As categorias de cada idioma, nos números que mais separam as regras.
#[test]
fn each_language_picks_its_own_plural_form() {
    use PluralCategory::*;
    let cases: &[(&str, &[(f64, PluralCategory)])] = &[
        ("en", &[(0.0, Other), (1.0, One), (2.0, Other), (1.5, Other)]),
        ("de", &[(1.0, One), (21.0, Other)]),
        // O português do Brasil e o francês: 0 e 1 no singular; o milhão redondo, "many".
        ("pt-BR", &[(0.0, One), (1.0, One), (1.5, One), (2.0, Other), (1_000_000.0, Many)]),
        ("fr", &[(0.0, One), (2.0, Other), (2_000_000.0, Many)]),
        // O de Portugal: só o 1.
        ("pt-PT", &[(0.0, Other), (1.0, One), (2.0, Other)]),
        ("es", &[(1.0, One), (0.0, Other), (1_000_000.0, Many)]),
        // O russo: 1 файл, 2 файла, 5 файлов, 21 файл, 11 файлов, 1,5 файла.
        ("ru", &[(1.0, One), (2.0, Few), (4.0, Few), (5.0, Many), (11.0, Many), (12.0, Many), (21.0, One), (22.0, Few), (111.0, Many), (1.5, Other)]),
        ("uk", &[(1.0, One), (3.0, Few), (7.0, Many)]),
        ("pl", &[(1.0, One), (2.0, Few), (5.0, Many), (22.0, Few), (21.0, Many)]),
        ("cs", &[(1.0, One), (3.0, Few), (5.0, Other), (1.5, Many)]),
        // O árabe: as seis formas.
        ("ar", &[(0.0, Zero), (1.0, One), (2.0, Two), (3.0, Few), (10.0, Few), (11.0, Many), (99.0, Many), (100.0, Other), (103.0, Few), (1.5, Other)]),
        ("he", &[(1.0, One), (2.0, Two), (3.0, Other)]),
        // O hindi e o bengali: 0 e 1 no singular.
        ("hi", &[(0.0, One), (1.0, One), (2.0, Other)]),
        ("bn", &[(0.0, One), (5.0, Other)]),
        // Uma forma só.
        ("zh", &[(1.0, Other), (2.0, Other)]),
        ("ja", &[(1.0, Other)]),
        ("id", &[(1.0, Other)]),
        // Desconhecido: como o inglês.
        ("xx", &[(1.0, One), (2.0, Other)]),
    ];
    for (language, numbers) in cases {
        for (n, expected) in *numbers {
            assert_eq!(plural_category(language, *n), *expected, "{language} {n}");
        }
    }
    assert_eq!(plural_categories("ru"), [One, Few, Many, Other]);
    assert_eq!(plural_categories("ar"), [Zero, One, Two, Few, Many, Other]);
    assert_eq!(plural_categories("ja"), [Other]);
    assert_eq!(plural_categories("en"), [One, Other]);
    // A quantidade negativa conta como a positiva.
    assert_eq!(plural_category("ru", -2.0), Few);
}

fn catalog(language: &str, json: &str) -> Catalog {
    Catalog::parse(language, json)
}

/// O arquivo de traduções com plural: a forma da categoria do número; faltando ela, a `other`;
/// sem plural, a tradução simples; sem nada, o original (o singular só para 1).
#[test]
fn tr_plural_uses_the_form_of_the_number() {
    let mut ui = Ui::new();
    ui.set_catalog(catalog(
        "ru",
        r#"{
            "{0} arquivos": {"one": "{0} файл", "few": "{0} файла", "many": "{0} файлов", "other": "{0} файла"},
            "{0} pastas": {"other": "{0} папки"},
            "{0} linhas": "{0} строк",
            "{0} de {1} itens": {"one": "{0} элемент из {1}", "few": "{0} элемента из {1}", "many": "{0} элементов из {1}", "other": "{0} элемента из {1}"},
            "Salvar": {"text": "Сохранить", "note": "o botão da barra"}
        }"#,
    ));
    assert_eq!(ui.tr_plural(1, "{0} arquivo", "{0} arquivos"), "1 файл");
    assert_eq!(ui.tr_plural(3, "{0} arquivo", "{0} arquivos"), "3 файла");
    assert_eq!(ui.tr_plural(25, "{0} arquivo", "{0} arquivos"), "25 файлов");
    assert_eq!(ui.tr_plural(21u64, "{0} arquivo", "{0} arquivos"), "21 файл");
    assert_eq!(ui.tr_plural(1.5, "{0} arquivo", "{0} arquivos"), "1.5 файла");
    // Só a `other` traduzida: vale para todos.
    assert_eq!(ui.tr_plural(1, "{0} pasta", "{0} pastas"), "1 папки");
    // A tradução simples do plural (sem as formas).
    assert_eq!(ui.tr_plural(7, "{0} linha", "{0} linhas"), "7 строк");
    // Com mais valores: `{1}` em diante.
    assert_eq!(ui.tr_plural_with(2, "{0} de {1} item", "{0} de {1} itens", &[&10]), "2 элемента из 10");
    // A nota não atrapalha o texto.
    assert_eq!(ui.tr("Salvar"), "Сохранить");
    // Sem tradução: o original, com o singular só para exatamente 1.
    assert_eq!(ui.tr_plural(1, "{0} usuário", "{0} usuários"), "1 usuário");
    assert_eq!(ui.tr_plural(0, "{0} usuário", "{0} usuários"), "0 usuários");
    assert_eq!(ui.tr_plural(2, "{0} usuário", "{0} usuários"), "2 usuários");

    // Sem as formas de plural na tradução de um idioma de duas formas, a simples do singular.
    let mut ui = Ui::new();
    ui.set_catalog(catalog("en", r#"{"{0} arquivo": "{0} file", "{0} arquivos": "{0} files"}"#));
    assert_eq!(ui.tr_plural(1, "{0} arquivo", "{0} arquivos"), "1 file");
    assert_eq!(ui.tr_plural(4, "{0} arquivo", "{0} arquivos"), "4 files");
}

/// A chave `@frmX.comp.prop` traduz só aquele componente; os outros com o mesmo texto ficam com a
/// tradução da frase. Também ao trocar de idioma com a tela aberta.
#[test]
fn a_component_can_have_its_own_translation() {
    let mut ui = Ui::new();
    let form = ui.add_root(boxy(100.0, 100.0));
    ui.set_name(form, "frmPorta").unwrap();
    let door = ui.add(boxy(10.0, 10.0), form);
    ui.set_name(door, "pnlPorta").unwrap();
    let menu = ui.add(boxy(10.0, 10.0), form);
    ui.set_name(menu, "pnlMenu").unwrap();
    let mut texts = HashMap::new();
    texts.insert("Abrir".to_string(), "Open".to_string());
    texts.insert("@frmPorta.pnlPorta.hint".to_string(), "Unlock".to_string());
    ui.set_translations(texts);
    ui.set_translated(door, "hint", "Abrir").unwrap();
    ui.set_translated(menu, "hint", "Abrir").unwrap();
    let hint = |ui: &Ui, id| ui.get_prop(id, "hint").unwrap().to_str().unwrap().to_string();
    assert_eq!(hint(&ui, door), "Unlock");
    assert_eq!(hint(&ui, menu), "Open");
    assert_eq!(ui.component_translation_key(door, "hint").as_deref(), Some("@frmPorta.pnlPorta.hint"));
    assert_eq!(ui.component_translation_key(form, "caption").as_deref(), Some("@frmPorta.caption"));
    // Outro idioma com a tela aberta.
    let mut texts = HashMap::new();
    texts.insert("Abrir".to_string(), "Abrir (es)".to_string());
    texts.insert("@frmPorta.pnlPorta.hint".to_string(), "Desbloquear".to_string());
    ui.set_translations(texts);
    ui.retranslate();
    assert_eq!(hint(&ui, door), "Desbloquear");
    assert_eq!(hint(&ui, menu), "Abrir (es)");
}

/// Uma mensagem já montada é traduzida pelo modelo dela, e os valores ficam como estão: um
/// cliente chamado "Vendas" não vira "Sales" (antes, o valor era procurado no catálogo).
#[test]
fn the_values_of_a_built_message_are_not_translated() {
    let mut ui = Ui::new();
    let mut texts = HashMap::new();
    texts.insert("Cliente {} gravado".to_string(), "Customer {} saved".to_string());
    texts.insert("Vendas".to_string(), "Sales".to_string());
    ui.set_translations(texts);
    assert_eq!(ui.tr("Cliente Vendas gravado"), "Customer Vendas saved");
    assert_eq!(ui.tr("Vendas"), "Sales");
}

/// Os formatos de cada idioma: separadores, agrupamento, data, moeda e o lugar dela, os meses
/// abreviados e o primeiro dia da semana.
#[test]
fn each_language_has_its_own_formats() {
    let de = LocaleInfo::for_language("de-DE");
    assert_eq!((de.decimal_separator, de.thousand_separator, de.short_date_format.as_str()), (',', '.', "dd.mm.yyyy"));
    assert_eq!(de.with_currency("1.234,56"), "1.234,56\u{a0}€");
    assert_eq!(de.first_day_of_week, 1);
    let br = LocaleInfo::for_language("pt-BR");
    assert_eq!(br.with_currency("1.234,56"), "R$ 1.234,56");
    assert_eq!(br.group_digits("1234567"), "1.234.567");
    assert_eq!(LocaleInfo::for_language("").currency_symbol, "R$", "sem idioma: o do Brasil, como antes");
    assert_eq!(LocaleInfo::for_language("pt-PT").currency_symbol, "€");
    // O hindi agrupa de dois em dois depois do primeiro milhar.
    let hi = LocaleInfo::for_language("hi");
    assert_eq!(hi.group_digits("123456789"), "12,34,56,789");
    assert_eq!(hi.group_digits("999"), "999");
    assert_eq!(LocaleInfo::for_language("en-IN").group_digits("1234567"), "12,34,567");
    // O francês separa os milhares com o espaço fino.
    assert_eq!(LocaleInfo::for_language("fr").group_digits("1234567"), "1\u{202f}234\u{202f}567");
    assert_eq!(LocaleInfo::for_language("fr-CA").short_date_format, "yyyy-mm-dd");
    let ru = LocaleInfo::for_language("ru");
    assert_eq!(ru.short_month_names[1], "февр.");
    assert_eq!(ru.month_names[0], "январь");
    // O mês abreviado do chinês e do hindi não é o nome cortado.
    assert_eq!(LocaleInfo::for_language("zh-CN").short_month_names[9], "10月");
    assert_eq!(LocaleInfo::for_language("hi").short_month_names[0], "जन॰");
    assert_eq!(LocaleInfo::for_language("zh-TW").first_day_of_week, 0);
    assert_eq!(LocaleInfo::for_language("ar").first_day_of_week, 6);
    assert_eq!(LocaleInfo::for_language("ja").short_date_format, "yyyy/mm/dd");
    assert_eq!(LocaleInfo::for_language("en-GB").short_date_format, "dd/mm/yyyy");
    assert_eq!(LocaleInfo::for_language("es-MX").decimal_separator, '.');
    assert_eq!(LocaleInfo::for_language("es").decimal_separator, ',');
    assert_eq!(LocaleInfo::for_language("de-CH").thousand_separator, '\u{2019}');
    // Desconhecido: o inglês dos EUA.
    assert_eq!(LocaleInfo::for_language("xx"), LocaleInfo::en_us());
}

/// Os formatos da região do sistema (o desktop) com os nomes do idioma do app; o formato de data
/// de um sistema vira o do Aylis; sem quem leia a região, valem os do idioma.
#[test]
fn the_system_region_formats_keep_the_names_of_the_language() {
    use aylis_core::platform::{LocaleInfo, app_locale, set_system_formats};
    assert_eq!(LocaleInfo::date_pattern_from_system("d/M/yyyy").as_deref(), Some("dd/mm/yyyy"));
    assert_eq!(LocaleInfo::date_pattern_from_system("M/d/yy").as_deref(), Some("mm/dd/yyyy"));
    assert_eq!(LocaleInfo::date_pattern_from_system("yyyy-MM-dd").as_deref(), Some("yyyy-mm-dd"));
    assert_eq!(LocaleInfo::date_pattern_from_system("dd.MM.yyyy").as_deref(), Some("dd.mm.yyyy"));
    assert_eq!(LocaleInfo::date_pattern_from_system("dddd, d 'de' MMMM"), None, "sem o ano");
    // Uma região alemã com o app em inglês: a vírgula decimal e a data alemã, os meses em inglês.
    set_system_formats(Some(|| Some(LocaleInfo::for_language("de-DE"))));
    let mixed = app_locale("en-US");
    assert_eq!((mixed.decimal_separator, mixed.short_date_format.as_str()), (',', "dd.mm.yyyy"));
    assert_eq!(mixed.month_names[0], "January");
    set_system_formats(None);
    assert_eq!(app_locale("en-US").decimal_separator, '.');
}
