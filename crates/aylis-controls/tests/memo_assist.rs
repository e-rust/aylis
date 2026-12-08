//! O corretor, o autocompletar e o localizar do `Memo` lendo só os pedaços de que precisam
//! (29/11): digitar relê só o trecho editado (e o resultado é o mesmo da leitura inteira), o
//! autocompletar recebe só o fim do texto antes do cursor, e o localizar lê o texto em
//! janelas (inclusive a ocorrência que cai na divisa entre duas).

use std::cell::Cell;
use std::rc::Rc;

use aylis_controls::search::SearchOptions;
use aylis_controls::*;
use aylis_core::textassist::{Misspelling, TextAssist, WordList};
use aylis_core::*;

/// O motor de lista de palavras, contando quanto texto ele recebe.
struct Counting {
    inner: WordList,
    checked: Rc<Cell<usize>>,
    context: Rc<Cell<usize>>,
}

impl TextAssist for Counting {
    fn check(&mut self, text: &str, language: &str) -> Vec<Misspelling> {
        self.checked.set(self.checked.get() + text.len());
        self.inner.check(text, language)
    }
    fn suggest(&mut self, word: &str, language: &str) -> Vec<String> {
        self.inner.suggest(word, language)
    }
    fn complete(&mut self, before: &str, language: &str) -> Vec<String> {
        self.context.set(self.context.get().max(before.len()));
        self.inner.complete(before, language)
    }
}

const WORDS: [&str; 6] = ["alfa", "beta", "gama", "delta", "palavra", "procurada"];

fn text(lines: usize) -> String {
    (0..lines).map(|i| format!("alfa beta gama zzerrado{} delta", i % 10)).collect::<Vec<_>>().join("\n")
}

/// Um form com um `Memo` com o corretor e o autocompletar (o motor contando o que lê).
fn setup(content: &str) -> (Ui, ComponentId, ComponentId, Rc<Cell<usize>>, Rc<Cell<usize>>) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let (checked, context) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    ui.services_mut().text_assist = Some(Box::new(Counting { inner: WordList::new(WORDS), checked: checked.clone(), context: context.clone() }));
    let form = ui.add_root(Form::new("Teste", 600.0, 400.0));
    ui.show(form).unwrap();
    let m = ui.add(Memo::new(content), form);
    ui.control_mut(m).unwrap().set_align(Align::Client);
    ui.layout();
    ui.set_focus(m);
    ui.set_prop(m, "spellcheck", true).unwrap();
    ui.set_prop(m, "autocomplete", true).unwrap();
    (ui, form, m, checked, context)
}

#[test]
fn typing_rechecks_only_the_edited_words_with_the_same_result() {
    let content = text(5000);
    let (mut ui, form, m, checked, context) = setup(&content);
    // Em trechos de linhas inteiras (as quebras entre um trecho e outro ficam de fora).
    assert!(checked.get() + 100 >= content.len(), "o texto vindo de fora é lido inteiro: {}", checked.get());
    assert_eq!(ui.get::<Memo>(m).unwrap().misspelled().len(), 5000);

    // Digitar no começo da linha do meio: "pa", espaço, "zz" e espaço.
    ui.get_mut::<Memo>(m).unwrap().go_to(2500, 1);
    checked.set(0);
    for (i, s) in ["p", "a", " ", "z", "z", " "].into_iter().enumerate() {
        ui.set_time(1.0 + i as f64);
        ui.text_input(form, s);
    }
    assert!(checked.get() < 2_000, "digitar leu {} bytes de {}", checked.get(), content.len());
    assert!(context.get() <= 1_000 * 4, "o autocompletar recebeu {} bytes de contexto", context.get());

    // O mesmo que ler o texto todo de novo.
    let now = ui.get::<Memo>(m).unwrap().text.to_string();
    let (fresh_ui, _, fresh, _, _) = setup(&now);
    assert_eq!(ui.get::<Memo>(m).unwrap().misspelled(), fresh_ui.get::<Memo>(fresh).unwrap().misspelled());

    // Apagar uma palavra errada e desfazer: as de depois continuam no lugar.
    let (mut ui, form, m, _, _) = setup(&text(50));
    ui.get_mut::<Memo>(m).unwrap().go_to(10, 1);
    ui.key_down(form, KeyEvent { key: Key::Delete, ..Default::default() });
    for step in ["apagar", "desfazer"] {
        if step == "desfazer" {
            ui.key_down(form, KeyEvent { key: Key::Char('z'), modifiers: Modifiers { ctrl: true, ..Default::default() }, ..Default::default() });
        }
        let now = ui.get::<Memo>(m).unwrap().text.to_string();
        let (fresh_ui, _, fresh, _, _) = setup(&now);
        assert_eq!(ui.get::<Memo>(m).unwrap().misspelled(), fresh_ui.get::<Memo>(fresh).unwrap().misspelled(), "{step}");
    }
    assert_eq!(ui.get::<Memo>(m).unwrap().text.to_string(), text(50));
}

#[test]
fn find_reads_the_text_in_windows_and_finds_across_the_border() {
    // A janela é de 65.536 caracteres: a palavra procurada atravessa a divisa.
    let mut content = "x".repeat(65_534);
    content.push_str(" Procurada fim\nalfa procurada");
    let (mut ui, form, m, _, _) = setup(&content);
    let memo = ui.get::<Memo>(m).unwrap();
    assert_eq!(memo.find_all("procurada", false, true), vec![(65_535, 65_544), (65_554, 65_563)]);
    assert_eq!(memo.find_all("procurada", true, false), vec![(65_554, 65_563)], "com a caixa");
    // Palavra inteira: "xprocurada" não vale.
    let mut glued = "x".repeat(65_535);
    glued.push_str("procurada");
    let (ui2, _, m2, _, _) = setup(&glued);
    assert!(ui2.get::<Memo>(m2).unwrap().find_all("procurada", false, true).is_empty());
    assert_eq!(ui2.get::<Memo>(m2).unwrap().find_all("procurada", false, false), vec![(65_535, 65_544)]);

    // O próximo, o anterior e a volta.
    let memo = ui.get_mut::<Memo>(m).unwrap();
    memo.select(0, 0);
    assert!(memo.find("procurada", false, true, true));
    assert_eq!(memo.selection(), (65_535, 65_544));
    assert!(memo.find("procurada", false, true, true));
    assert_eq!(memo.selection(), (65_554, 65_563));
    assert!(memo.find("procurada", false, true, true), "dá a volta");
    assert_eq!(memo.selection(), (65_535, 65_544));
    assert!(memo.find("procurada", false, true, false), "para trás, dá a volta");
    assert_eq!(memo.selection(), (65_554, 65_563));
    assert!(!memo.find("ausente", false, false, true));

    // Com o texto em vários pedaços (depois de digitar), as opções do localizar: o texto
    // exato pelas janelas dá o mesmo que a expressão regular.
    ui.get_mut::<Memo>(m).unwrap().select(0, 0);
    ui.text_input(form, "a");
    let memo = ui.get::<Memo>(m).unwrap();
    let plain = memo.find_with(&SearchOptions { query: "procurada".into(), whole: true, ..Default::default() }, None).unwrap();
    let regex = memo.find_with(&SearchOptions { query: "procurada".into(), whole: true, regex: true, ..Default::default() }, None).unwrap();
    assert_eq!(plain, vec![(65_536, 65_545), (65_555, 65_564)]);
    assert_eq!(plain, regex);
    let within = memo.find_with(&SearchOptions { query: "procurada".into(), ..Default::default() }, Some((65_550, 70_000))).unwrap();
    assert_eq!(within, vec![(65_555, 65_564)]);
}

#[test]
fn replace_with_options_reads_only_the_selection() {
    let (mut ui, _, m, _, _) = setup("alfa Beta beta\nbeta");
    let options = SearchOptions { query: "beta".into(), whole: true, preserve_case: true, ..Default::default() };
    let memo = ui.get_mut::<Memo>(m).unwrap();
    memo.select(5, 9);
    assert!(memo.replace_with(&options, None, "gama", 0.0));
    assert_eq!(memo.text.to_string(), "alfa Gama beta\nbeta", "a caixa do achado vale");
    assert_eq!(memo.replace_all_with(&options, None, "delta", 1.0), 2);
    assert_eq!(memo.text.to_string(), "alfa Gama delta\ndelta");
}
