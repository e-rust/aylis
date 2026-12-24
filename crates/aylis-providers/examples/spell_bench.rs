//! O corretor de um `Memo` grande com e sem provedor (09/12): o mesmo texto lido pelo motor do
//! sistema (`Services::text_assist`, aqui uma lista), por um `WordListSpellChecker` que passa o
//! resto ao sistema e por um `HunspellSpellChecker`. Mede a primeira leitura (o texto vindo de
//! fora; no Hunspell, com a leitura do dicionário) e o tempo por tecla digitada no meio.
//!
//! Com um dicionário de verdade (`[caminho sem extensão]`, ex. `.../en_US`), o Hunspell lê esse
//! no lugar do mínimo dos testes, e o texto vira inglês.
//!
//! ```text
//! cargo run --release -p aylis-providers --features hunspell --example spell_bench [linhas] [dicionário]
//! ```

use std::collections::HashMap;
use std::time::Instant;

use aylis_controls::{Form, Memo};
use aylis_core::platform::ResourceService;
use aylis_core::textassist::WordList;
use aylis_core::*;

struct Assets(HashMap<String, Vec<u8>>);

impl ResourceService for Assets {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.get(path).cloned()
    }
}

const WORDS: [&str; 8] = ["casa", "palavra", "teclado", "computador", "house", "word", "keyboard", "computer"];

fn main() {
    let lines: usize = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(50_000);
    let (aff, dic, words) = match std::env::args().nth(2) {
        Some(base) => (std::fs::read(format!("{base}.aff")).unwrap(), std::fs::read(format!("{base}.dic")).unwrap(), ["house word keyboard zzwrong", "computer"]),
        None => (include_bytes!("../tests/dictionaries/pt_BR.aff").to_vec(), include_bytes!("../tests/dictionaries/pt_BR.dic").to_vec(), ["casa palavra teclado zzerrado", "computador"]),
    };
    // A palavra errada varia por letra (o Hunspell pula palavras com número).
    let text = (0..lines).map(|i| format!("{}{} {}", words[0], (b'a' + (i % 10) as u8) as char, words[1])).collect::<Vec<_>>().join("\n");
    println!("{lines} linhas ({:.1} MB)", text.len() as f64 / 1e6);
    for (label, class) in [("sistema", None), ("WordListSpellChecker", Some("WordListSpellChecker")), ("HunspellSpellChecker", Some("HunspellSpellChecker"))] {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        aylis_providers::register(&mut ui);
        ui.services_mut().text_assist = Some(Box::new(WordList::new(WORDS)));
        let files = HashMap::from([("assets/dictionaries/xx.aff".to_string(), aff.clone()), ("assets/dictionaries/xx.dic".to_string(), dic.clone())]);
        ui.services_mut().resources = Some(Box::new(Assets(files)));
        let form = ui.add_root(Form::new("x", 1200.0, 800.0));
        ui.show(form).unwrap();
        let memo = ui.add(Memo::new(""), form);
        ui.control_mut(memo).unwrap().set_align(Align::Client);
        ui.layout();
        ui.set_focus(memo);
        if let Some(class) = class {
            let provider = ui.create(class, Some(form)).unwrap();
            if class == "WordListSpellChecker" {
                ui.set_prop(provider, "words", aylis_core::texts(["Aylis", "ERP"])).unwrap();
            } else {
                ui.set_prop(provider, "language", "xx").unwrap();
            }
            ui.set_prop(memo, "spell_provider", PropValue::Component(Some(provider))).unwrap();
        }
        ui.set_prop(memo, "spellcheck", true).unwrap();
        let t = Instant::now();
        ui.set_prop(memo, "text", text.as_str()).unwrap();
        let first = t.elapsed().as_secs_f64() * 1000.0;
        // Digitar no meio: o cursor numa linha do meio, 200 teclas.
        let at = text[..text.len() / 2].chars().count();
        ui.set_prop(memo, "sel_start", at as i64).unwrap();
        let t = Instant::now();
        for i in 0..200 {
            ui.text_input(form, if i % 6 == 5 { " " } else { "a" });
        }
        let per_key = t.elapsed().as_secs_f64() * 1000.0 / 200.0;
        let marked = ui.get::<Memo>(memo).unwrap().misspelled().len();
        println!("{label:>22}: primeira leitura {first:8.1} ms; por tecla {per_key:6.3} ms; {marked} marcadas");
    }
}
