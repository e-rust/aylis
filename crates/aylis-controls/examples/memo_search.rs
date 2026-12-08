//! O corretor, o autocompletar e o localizar do `Memo` num texto grande (29/11), sem janela:
//! o tempo de cada tecla digitada no meio (com o corretor e o autocompletar ligados), do
//! "localizar o próximo", de todas as ocorrências e da busca com as opções (texto exato e
//! expressão regular). O texto é editado antes, para estar em vários pedaços da *piece
//! table* (é aí que montar o texto inteiro custava).
//!
//! ```text
//! cargo run --release -p aylis-controls --example memo_search [MB]
//! ```
//!
//! O antes: o mesmo exemplo no commit `d033a451` (ele só usa o que já existia lá).

use std::time::Instant;

use aylis_controls::search::SearchOptions;
use aylis_controls::Memo;
use aylis_core::textassist::WordList;
use aylis_core::*;

const WORDS: [&str; 8] = ["alfa", "beta", "gama", "delta", "palavra", "texto", "linha", "procurada"];

fn main() {
    let mb: f64 = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(5.0);
    // Uma palavra errada por linha e, de vez em quando, a procurada.
    let mut text = String::new();
    let mut lines = 0usize;
    while (text.len() as f64) < mb * 1e6 {
        let extra = if lines % 997 == 0 { " procurada" } else { "" };
        text.push_str(&format!("alfa beta gama delta palavra texto linha zzerrado{}{extra}\n", lines % 10));
        lines += 1;
    }
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    ui.services_mut().text_assist = Some(Box::new(WordList::new(WORDS)));
    let form = ui.create("Form", None).unwrap();
    ui.set_prop(form, "width", 1200.0).unwrap();
    ui.set_prop(form, "height", 800.0).unwrap();
    ui.show(form).unwrap();
    let memo = ui.create("Memo", Some(form)).unwrap();
    ui.set_prop(memo, "align", "client").unwrap();
    ui.set_prop(memo, "spellcheck", true).unwrap();
    ui.set_prop(memo, "autocomplete", true).unwrap();
    let t = Instant::now();
    ui.set_prop(memo, "text", text).unwrap();
    ui.layout();
    ui.set_focus(memo);
    println!("{:.1} MB, {lines} linhas: carregar com o corretor {:.0} ms", mb, ms(t));

    // Digitar no meio: cada tecla relê o que mudou (o corretor) e sugere o resto da palavra.
    ui.set_prop(memo, "caret_line", (lines / 2) as f64).unwrap();
    let keys = 20;
    let t = Instant::now();
    for i in 0..keys {
        ui.set_time(10.0 + i as f64);
        ui.text_input(form, if i % 5 == 4 { " " } else { "p" });
    }
    println!("digitar no meio: {:.2} ms por tecla", ms(t) / keys as f64);
    let wrong = ui.get::<Memo>(memo).unwrap().misspelled().len();
    println!("palavras erradas marcadas: {wrong}");

    // Localizar o próximo (F3), do começo, várias vezes.
    ui.get_mut::<Memo>(memo).unwrap().select(0, 0);
    let n = 20;
    let t = Instant::now();
    for _ in 0..n {
        ui.get_mut::<Memo>(memo).unwrap().find("procurada", false, true, true);
    }
    println!("localizar o próximo: {:.2} ms", ms(t) / n as f64);

    let t = Instant::now();
    let all = ui.get::<Memo>(memo).unwrap().find_all("procurada", false, true).len();
    println!("todas as ocorrências ({all}): {:.1} ms", ms(t));

    for (what, regex) in [("texto exato", false), ("expressão regular", true)] {
        let options = SearchOptions { query: if regex { "procura[a-z]+".into() } else { "procurada".into() }, regex, ..Default::default() };
        let t = Instant::now();
        let mut found = 0;
        for _ in 0..10 {
            found = ui.get::<Memo>(memo).unwrap().find_with(&options, None).map_or(0, |f| f.len());
        }
        println!("localizar com as opções, {what} ({found}): {:.1} ms", ms(t) / 10.0);
    }
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}
