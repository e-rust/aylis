//! O corretor por provedor (09/12): o `spell_provider` do `Edit` e do `Memo` troca o motor;
//! sem provedor, o do sistema (`Services::text_assist`). O `WordListSpellChecker` conhece os
//! termos e deixa o resto do idioma para quem vem depois; o `HunspellSpellChecker` lê um
//! dicionário `.aff`/`.dic` dos assets (aqui, um mínimo de teste).

use std::collections::HashMap;

use aylis_controls::{Edit, Form, Memo};
use aylis_core::platform::ResourceService;
use aylis_core::textassist::{TextAssist, WordList};
use aylis_core::*;
use aylis_providers::*;

/// Os assets do teste: o dicionário mínimo e um arquivo de termos (embutidos na compilação).
struct Assets(HashMap<&'static str, &'static [u8]>);

impl ResourceService for Assets {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.get(path).map(|b| b.to_vec())
    }
}

fn assets() -> Assets {
    Assets(HashMap::from([
        ("assets/dictionaries/pt_BR.aff", include_bytes!("dictionaries/pt_BR.aff").as_slice()),
        ("assets/dictionaries/pt_BR.dic", include_bytes!("dictionaries/pt_BR.dic").as_slice()),
        ("assets/termos.txt", b"# termos do teste\nGama\nzeta\n".as_slice()),
    ]))
}

/// Um form com um `Edit` e um `Memo` com o corretor; o "sistema" é uma lista fechada.
fn setup(system: &[&str]) -> (Ui, ComponentId, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_providers::register(&mut ui);
    ui.services_mut().text_assist = Some(Box::new(WordList::new(system.iter().copied())));
    ui.services_mut().resources = Some(Box::new(assets()));
    let form = ui.add_root(Form::new("x", 600.0, 400.0));
    ui.show(form).unwrap();
    let edit = ui.add(Edit::new(""), form);
    let memo = ui.add(Memo::new(""), form);
    for id in [edit, memo] {
        ui.set_prop(id, "spellcheck", true).unwrap();
    }
    ui.layout();
    (ui, form, edit, memo)
}

/// As palavras marcadas no `Edit` e no `Memo`, com o mesmo texto nos dois.
fn marked(ui: &mut Ui, edit: ComponentId, memo: ComponentId, text: &str) -> (Vec<String>, Vec<String>) {
    ui.set_prop(edit, "text", text).unwrap();
    ui.set_prop(memo, "text", text).unwrap();
    let e = ui.get::<Edit>(edit).unwrap();
    let in_edit = e.misspelled().iter().map(|&(s, end)| e.text[s..end].to_string()).collect();
    let m = ui.get::<Memo>(memo).unwrap();
    let chars: Vec<char> = text.chars().collect();
    let in_memo = m.misspelled().iter().map(|&(s, end)| chars[s..end].iter().collect()).collect();
    (in_edit, in_memo)
}

/// Um provedor criado pelo nome da classe, com as propriedades (como o form faz).
fn provider(ui: &mut Ui, form: ComponentId, class: &str, props: &[(&str, PropValue)]) -> ComponentId {
    let id = ui.create(class, Some(form)).unwrap();
    for (name, value) in props {
        ui.set_prop(id, name, value.clone()).unwrap();
    }
    id
}

fn link(ui: &mut Ui, fields: [ComponentId; 2], provider: Option<ComponentId>) {
    for id in fields {
        ui.set_prop(id, "spell_provider", PropValue::Component(provider)).unwrap();
    }
}

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

#[test]
fn the_provider_on_the_property_switches_the_engine_and_without_it_the_system_decides() {
    let (mut ui, form, edit, memo) = setup(&["alfa", "gama"]);
    let both = |w: &[&str]| (strings(w), strings(w));
    // Sem provedor: o do sistema.
    assert_eq!(marked(&mut ui, edit, memo, "alfa beta gama"), both(&["beta"]));
    // Uma lista fechada ligada pela propriedade: ela decide.
    let list = provider(&mut ui, form, "WordListSpellChecker", &[("words", PropValue::from(["alfa", "beta"])), ("use_system", false.into())]);
    link(&mut ui, [edit, memo], Some(list));
    assert_eq!(marked(&mut ui, edit, memo, "alfa beta gama"), both(&["gama"]), "a lista trocou o motor");
    // O SystemSpellChecker explícito é o mesmo que nenhum.
    let system = ui.add(SystemSpellChecker, form);
    link(&mut ui, [edit, memo], Some(system));
    assert_eq!(marked(&mut ui, edit, memo, "alfa beta gama"), both(&["beta"]));
    // Desligado (e o provedor liberado): o do sistema de novo.
    link(&mut ui, [edit, memo], Some(list));
    ui.free(list);
    assert_eq!(ui.get::<Edit>(edit).unwrap().spell_provider, None, "o provedor liberado sai do campo");
    assert_eq!(marked(&mut ui, edit, memo, "alfa beta gama"), both(&["beta"]));
}

#[test]
fn the_word_list_knows_the_terms_and_leaves_the_language_to_the_fallback() {
    let (mut ui, form, edit, memo) = setup(&["o", "pedido", "chegou"]);
    // Os termos na propriedade e no arquivo dos assets; o resto, o sistema (o padrão).
    let list = provider(&mut ui, form, "WordListSpellChecker", &[("words", PropValue::from(["Aylis", "ERP"])), ("file", "assets/termos.txt".into())]);
    link(&mut ui, [edit, memo], Some(list));
    let text = "o pedido do Aylis chegou no ERP com gama zeta xpto";
    let both = |w: &[&str]| (strings(w), strings(w));
    assert_eq!(marked(&mut ui, edit, memo, text), both(&["do", "no", "com", "xpto"]), "os termos valem; o resto o sistema confere");
    // O fallback para outra lista (fechada): ela confere o idioma no lugar do sistema.
    let idioma = provider(&mut ui, form, "WordListSpellChecker", &[("words", PropValue::from(["o", "pedido", "do", "chegou", "no", "com"])), ("use_system", false.into())]);
    ui.set_prop(list, "fallback", PropValue::Component(Some(idioma))).unwrap();
    assert_eq!(marked(&mut ui, edit, memo, text), both(&["xpto"]));
    // As sugestões e o completar vêm da cadeia, os termos primeiro.
    let mut assist = ui.text_assist(Some(list), "").unwrap();
    assert_eq!(assist.complete("o Ay", ""), strings(&["Aylis"]));
    assert_eq!(assist.suggest("pedidu", "")[0], "pedido");
    // "Adicionar ao dicionário": a lista aprende e avisa o app.
    assert_eq!(assist.owner, Some(list));
    drop(assist);
    if let Some(mut assist) = ui.text_assist(Some(list), "") {
        assist.add_word("xpto", "");
    }
    assert_eq!(marked(&mut ui, edit, memo, text), (Vec::new(), Vec::new()), "a palavra aprendida vale");
}

#[test]
fn a_chain_that_loops_or_ends_without_a_checker_marks_nothing() {
    let (mut ui, form, edit, memo) = setup(&["alfa"]);
    // Uma lista que passa o resto ao sistema, num app sem corretor do sistema: nada é marcado
    // (a lista de termos sozinha marcaria o idioma inteiro).
    ui.services_mut().text_assist = None;
    let list = provider(&mut ui, form, "WordListSpellChecker", &[("words", vec!["alfa".to_string()].into())]);
    link(&mut ui, [edit, memo], Some(list));
    assert_eq!(marked(&mut ui, edit, memo, "alfa beta"), (Vec::new(), Vec::new()));
    // Duas listas fechadas apontando uma para a outra: a cadeia para na volta.
    let other = provider(&mut ui, form, "WordListSpellChecker", &[("words", vec!["beta".to_string()].into()), ("use_system", false.into()), ("fallback", PropValue::Component(Some(list)))]);
    ui.set_prop(list, "fallback", PropValue::Component(Some(other))).unwrap();
    let both = |w: &[&str]| (strings(w), strings(w));
    assert_eq!(marked(&mut ui, edit, memo, "alfa beta gama"), both(&["gama"]));
}

#[test]
fn hunspell_marks_and_suggests_with_a_dictionary_from_the_assets() {
    let (mut ui, form, edit, memo) = setup(&[]);
    let hunspell = provider(&mut ui, form, "HunspellSpellChecker", &[("language", "pt-BR".into())]);
    link(&mut ui, [edit, memo], Some(hunspell));
    let both = |w: &[&str]| (strings(w), strings(w));
    // As formas com sufixo do .aff (casas, computadores) valem; números ficam de fora.
    assert_eq!(marked(&mut ui, edit, memo, "Casas e computadores 42 com teclado novo"), both(&["e", "com", "novo"]));
    let mut assist = ui.text_assist(Some(hunspell), "").unwrap();
    assert!(assist.suggest("palavrs", "").contains(&"palavras".to_string()) || assist.suggest("palavrs", "").contains(&"palavra".to_string()));
    assert_eq!(assist.complete("o tecl", ""), strings(&["teclado"]));
    assert_eq!(assist.complete("Comp", ""), strings(&["Compra", "Comprar", "Computador"]), "as mais curtas primeiro, com a caixa digitada");
    drop(assist);
    // Sem o dicionário do idioma: não marca nada.
    ui.set_prop(hunspell, "language", "fr").unwrap();
    assert_eq!(marked(&mut ui, edit, memo, "Casas e xpto"), (Vec::new(), Vec::new()));
}

#[test]
fn the_classes_are_registered_with_the_properties() {
    let mut ui = Ui::new();
    aylis_providers::register(&mut ui);
    for class in ["SystemSpellChecker", "WordListSpellChecker", "HunspellSpellChecker"] {
        let id = ui.create(class, None).unwrap();
        assert!(matches!(ui.provided(id), Some(providers::Provided::Spell(_))), "{class}");
    }
    let list = ui.create("WordListSpellChecker", None).unwrap();
    assert_eq!(ui.get_prop(list, "use_system").unwrap(), PropValue::Bool(true));
    let hun = ui.create("HunspellSpellChecker", None).unwrap();
    assert_eq!(ui.get_prop(hun, "dictionary").unwrap(), PropValue::String("assets/dictionaries".into()));
}
