//! O motor de texto: correção ortográfica e sugestões para completar palavras, usado pelos
//! campos de texto (`spellcheck`, `autocomplete`). A plataforma instala o motor nativo (no
//! Windows, o corretor e a previsão de texto do sistema) em `Services::text_assist`; o app
//! troca por outro motor (Hunspell, LanguageTool, uma lista de termos do negócio, um modelo
//! de IA) implementando [`TextAssist`] e pondo no lugar:
//!
//! ```ignore
//! ui.services_mut().text_assist = Some(Box::new(MeuMotor::new()));
//! ```
//!
//! [`WordList`] é um motor pronto com uma lista de palavras; [`Chain`] junta dois motores
//! (o do app primeiro, o nativo depois).
//!
//! Pelo form (e pelo nome), o motor é um provedor: o campo aponta
//! um componente corretor pela propriedade `spell_provider` (o `SystemSpellChecker`, o
//! `WordListSpellChecker`, o `HunspellSpellChecker`), e cada provedor pode passar adiante as
//! palavras que não conhece ([`SpellFallback`](crate::providers::SpellFallback)). Sem
//! provedor ligado, vale o de `Services::text_assist`. [`Ui::text_assist`] resolve a cadeia.

use std::cell::RefCell;
use std::rc::Rc;

use crate::component::ComponentId;
use crate::platform::ResourceService;
use crate::providers::{Provided, SpellFallback};
use crate::ui::Ui;

/// Uma palavra errada no texto: o trecho em bytes (`start..end`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Misspelling {
    pub start: usize,
    pub end: usize,
}

/// Correção e sugestão de texto. `language` é a marca do idioma (`"pt-BR"`, `"en-US"`);
/// vazio: o do sistema.
pub trait TextAssist {
    /// As palavras erradas do texto.
    fn check(&mut self, text: &str, language: &str) -> Vec<Misspelling>;
    /// Sugestões de correção para uma palavra errada (o menu do clique direito).
    fn suggest(&mut self, word: &str, language: &str) -> Vec<String>;
    /// Palavras que completam o que está sendo digitado. `before` é o texto até o cursor
    /// (a palavra incompleta está no fim dele; o resto é contexto para prever melhor). As
    /// sugestões são a palavra inteira (`"compu"` → `"computador"`).
    fn complete(&mut self, before: &str, language: &str) -> Vec<String>;
    /// "Adicionar ao dicionário": a palavra passa a valer.
    fn add_word(&mut self, word: &str, language: &str) {
        let _ = (word, language);
    }
    /// Antes de cada uso, com os arquivos do app: o motor que lê o dicionário ou a lista do
    /// projeto carrega aqui (uma vez por idioma; as outras vezes custam só a conferência).
    fn prepare(&mut self, resources: Option<&dyn ResourceService>, language: &str) {
        let _ = (resources, language);
    }
    /// Sabe conferir o idioma preparado (o dicionário foi achado). O que não sabe não marca
    /// nada e, numa cadeia, deixa a palavra para os outros.
    fn available(&self) -> bool {
        true
    }
    /// O que deu errado no [`prepare`](Self::prepare) (o dicionário que falta, o arquivo
    /// quebrado), uma vez por idioma: o [`Ui::text_assist`] pega, escreve no console e dispara o
    /// `on_error` do provedor.
    fn take_error(&mut self) -> Option<String> {
        None
    }
}

/// O motor de um provedor do corretor, o mesmo para todos os campos ligados a ele.
pub type SharedAssist = Rc<RefCell<dyn TextAssist>>;

/// Os motores de um campo, na ordem da cadeia de provedores (o do sistema por último): o que
/// [`Ui::text_assist`] devolve. Uma palavra é errada só se todos os que sabem conferir
/// concordam (o primeiro conhece os termos do app, os outros o idioma); as sugestões vêm na
/// ordem da cadeia, sem repetir.
pub struct Assist<'a> {
    engines: Vec<SharedAssist>,
    system: Option<&'a mut (dyn TextAssist + 'static)>,
    /// O fim da cadeia faltou (o sistema sem corretor): ninguém confere o idioma, então nada é
    /// marcado (completar e sugerir continuam).
    open_end: bool,
    /// O provedor do primeiro motor (o que aprende a palavra do "Adicionar ao dicionário" e
    /// avisa o app pelo `on_add_word`); `None`: o do sistema.
    pub owner: Option<ComponentId>,
}

impl Assist<'_> {
    /// Cada motor da cadeia, na ordem, até `f` devolver `false`. Um motor já em uso (uma
    /// cadeia que volta nele) fica de fora.
    fn each(&mut self, mut f: impl FnMut(&mut dyn TextAssist) -> bool) {
        for engine in &self.engines {
            let Ok(mut engine) = engine.try_borrow_mut() else { continue };
            if !f(&mut *engine) {
                return;
            }
        }
        if let Some(system) = self.system.as_deref_mut() {
            f(system);
        }
    }

    /// O último da cadeia sabe conferir (senão, uma lista de termos sozinha marcaria o
    /// idioma inteiro).
    fn closed(&self) -> bool {
        if self.open_end {
            return false;
        }
        match (&self.system, self.engines.last()) {
            (Some(system), _) => system.available(),
            (None, Some(last)) => last.try_borrow().is_ok_and(|e| e.available()),
            (None, None) => false,
        }
    }

    /// Junta as listas de cada motor, sem repetir.
    fn merged(&mut self, mut f: impl FnMut(&mut dyn TextAssist) -> Vec<String>) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        self.each(|engine| {
            for s in f(engine) {
                if !out.contains(&s) {
                    out.push(s);
                }
            }
            true
        });
        out
    }
}

impl TextAssist for Assist<'_> {
    fn check(&mut self, text: &str, language: &str) -> Vec<Misspelling> {
        if !self.closed() {
            return Vec::new();
        }
        let mut found: Option<Vec<Misspelling>> = None;
        self.each(|engine| {
            if !engine.available() {
                return true;
            }
            // Nada errado até aqui: os outros não precisam ler.
            if found.as_ref().is_some_and(Vec::is_empty) {
                return false;
            }
            let mine = engine.check(text, language);
            found = Some(match found.take() {
                None => mine,
                Some(prev) => {
                    let mine: std::collections::HashSet<(usize, usize)> = mine.into_iter().map(|m| (m.start, m.end)).collect();
                    prev.into_iter().filter(|m| mine.contains(&(m.start, m.end))).collect()
                }
            });
            true
        });
        found.unwrap_or_default()
    }

    fn suggest(&mut self, word: &str, language: &str) -> Vec<String> {
        self.merged(|engine| engine.suggest(word, language))
    }

    fn complete(&mut self, before: &str, language: &str) -> Vec<String> {
        self.merged(|engine| engine.complete(before, language))
    }

    fn add_word(&mut self, word: &str, language: &str) {
        self.each(|engine| {
            engine.add_word(word, language);
            false
        });
    }
}

impl Ui {
    /// Os motores de texto de um campo: os da cadeia que começa no provedor `provider` (o
    /// `spell_provider` do campo) ou, sem provedor, o de `Services::text_assist`. Cada motor é
    /// preparado para `language` (o dicionário do projeto é lido na primeira vez). `None`:
    /// nenhum motor.
    pub fn text_assist(&mut self, provider: Option<ComponentId>, language: &str) -> Option<Assist<'_>> {
        let mut engines: Vec<SharedAssist> = Vec::new();
        let mut owners: Vec<ComponentId> = Vec::new();
        let mut system = provider.is_none();
        let mut owner = None;
        let mut seen: Vec<ComponentId> = Vec::new();
        let mut next = provider;
        while let Some(id) = next.take() {
            // Uma cadeia que volta num provedor já visto acaba ali.
            if seen.contains(&id) {
                break;
            }
            seen.push(id);
            match self.provided(id) {
                Some(Provided::Spell(p)) => {
                    if let Some(engine) = p.engine() {
                        owner.get_or_insert(id);
                        engines.push(engine);
                        owners.push(id);
                    }
                    match p.fallback() {
                        SpellFallback::None => {}
                        SpellFallback::System => system = true,
                        SpellFallback::Provider(f) => next = Some(f),
                    }
                }
                // Ligado a algo que não é corretor: o do sistema, como sem provedor.
                _ => system = true,
            }
        }
        let poster = self.poster();
        let services = self.services_mut();
        let resources = services.resources.as_deref();
        for (engine, &owner) in engines.iter().zip(&owners) {
            if let Ok(mut engine) = engine.try_borrow_mut() {
                engine.prepare(resources, language);
                if let Some(error) = engine.take_error() {
                    crate::stderr_line!("aylis: {error}");
                    // Depois: quem pede a correção está pintando ou tratando uma tecla.
                    poster.post(move |ui| {
                        ui.fire(owner, "on_error", &crate::EventArgs::Text(error));
                    });
                }
            }
        }
        let mut open_end = false;
        let system = match services.text_assist.as_deref_mut().filter(|_| system) {
            Some(engine) => {
                engine.prepare(resources, language);
                if let Some(error) = engine.take_error() {
                    crate::stderr_line!("aylis: {error}");
                }
                Some(engine)
            }
            None => {
                open_end = system;
                None
            }
        };
        (!engines.is_empty() || system.is_some()).then_some(Assist { engines, system, open_end, owner })
    }
}

/// A palavra incompleta no fim de `before` (letras, dígitos, `_`, `-` e `'`).
pub fn word_before(before: &str) -> &str {
    let start = before
        .char_indices()
        .rev()
        .take_while(|(_, c)| is_word_char(*c))
        .last()
        .map_or(before.len(), |(i, _)| i);
    &before[start..]
}

/// Faz parte de uma palavra (para separar o texto em palavras).
pub fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '\'' || c == '-'
}

/// As palavras do texto, com o trecho de cada uma em bytes.
pub fn words(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in text.char_indices() {
        match (is_word_char(c), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push((s, i));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push((s, text.len()));
    }
    // Hífen ou apóstrofo nas pontas não é palavra ("-", "'oi'").
    out.into_iter()
        .map(|(s, e)| {
            let w = &text[s..e];
            let lead = w.len() - w.trim_start_matches(['-', '\'']).len();
            let tail = w.len() - w.trim_end_matches(['-', '\'']).len();
            (s + lead, e - tail)
        })
        .filter(|(s, e)| s < e)
        .collect()
}

/// Um motor com uma lista de palavras: completa pelo começo (as mais usadas primeiro) e
/// marca como erradas as palavras fora da lista. Serve para termos do negócio (produtos,
/// clientes), para testes e como base de um motor próprio.
#[derive(Clone, Debug, Default)]
pub struct WordList {
    /// (palavra, peso): o peso ordena as sugestões (maior primeiro).
    words: Vec<(String, u32)>,
    /// Só completa, sem marcar erros (uma lista de termos não é um dicionário inteiro).
    pub complete_only: bool,
}

impl WordList {
    pub fn new(words: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let mut list = Self::default();
        for w in words {
            list.add(&w.into(), 1);
        }
        list
    }

    /// Acrescenta (ou reforça) uma palavra.
    pub fn add(&mut self, word: &str, weight: u32) {
        match self.words.iter_mut().find(|(w, _)| w.eq_ignore_ascii_case(word)) {
            Some((_, n)) => *n += weight,
            None => self.words.push((word.to_string(), weight)),
        }
    }

    fn contains(&self, word: &str) -> bool {
        let lower = word.to_lowercase();
        self.words.iter().any(|(w, _)| w.to_lowercase() == lower) || word.chars().all(|c| !c.is_alphabetic())
    }
}

impl TextAssist for WordList {
    fn check(&mut self, text: &str, _language: &str) -> Vec<Misspelling> {
        if self.complete_only {
            return Vec::new();
        }
        words(text).into_iter().filter(|&(s, e)| !self.contains(&text[s..e])).map(|(start, end)| Misspelling { start, end }).collect()
    }

    fn suggest(&mut self, word: &str, _language: &str) -> Vec<String> {
        // As mais parecidas: mesmo começo, depois menor distância.
        let lower = word.to_lowercase();
        let mut scored: Vec<(usize, &String)> = self.words.iter().map(|(w, _)| (distance(&lower, &w.to_lowercase()), w)).filter(|(d, _)| *d <= 2.max(word.chars().count() / 3)).collect();
        scored.sort_by_key(|(d, _)| *d);
        scored.into_iter().take(5).map(|(_, w)| w.clone()).collect()
    }

    fn complete(&mut self, before: &str, _language: &str) -> Vec<String> {
        let prefix = word_before(before);
        if prefix.chars().count() < 2 {
            return Vec::new();
        }
        let lower = prefix.to_lowercase();
        let mut found: Vec<&(String, u32)> = self.words.iter().filter(|(w, _)| w.len() > prefix.len() && w.to_lowercase().starts_with(&lower)).collect();
        found.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        found.into_iter().take(5).map(|(w, _)| keep_case(prefix, w)).collect()
    }

    fn add_word(&mut self, word: &str, _language: &str) {
        self.add(word, 1);
    }
}

/// A sugestão com a caixa do que foi digitado (`"Compu"` → `"Computador"`).
pub fn keep_case(typed: &str, word: &str) -> String {
    let upper_first = typed.chars().next().is_some_and(char::is_uppercase);
    let all_upper = typed.chars().count() > 1 && typed.chars().filter(|c| c.is_alphabetic()).all(char::is_uppercase);
    if all_upper {
        word.to_uppercase()
    } else if upper_first {
        let mut chars = word.chars();
        chars.next().map(|f| f.to_uppercase().chain(chars).collect()).unwrap_or_default()
    } else {
        word.to_string()
    }
}

/// Distância de edição (Levenshtein), para ordenar sugestões.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (row[j + 1] + 1).min(row[j] + 1).min(prev + usize::from(ca != cb));
            prev = cur;
        }
    }
    row[b.len()]
}

/// Dois motores juntos: as sugestões do primeiro vêm antes; uma palavra é errada só se os
/// dois discordam dela (o primeiro conhece os termos do app, o segundo o idioma).
pub struct Chain {
    pub first: Box<dyn TextAssist>,
    pub second: Box<dyn TextAssist>,
}

impl TextAssist for Chain {
    fn check(&mut self, text: &str, language: &str) -> Vec<Misspelling> {
        let a = self.first.check(text, language);
        let b = self.second.check(text, language);
        a.into_iter().filter(|m| b.contains(m)).collect()
    }

    fn suggest(&mut self, word: &str, language: &str) -> Vec<String> {
        let mut out = self.first.suggest(word, language);
        for s in self.second.suggest(word, language) {
            if !out.contains(&s) {
                out.push(s);
            }
        }
        out
    }

    fn complete(&mut self, before: &str, language: &str) -> Vec<String> {
        let mut out = self.first.complete(before, language);
        for s in self.second.complete(before, language) {
            if !out.contains(&s) {
                out.push(s);
            }
        }
        out
    }

    fn add_word(&mut self, word: &str, language: &str) {
        self.first.add_word(word, language);
    }
}
