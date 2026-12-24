//! Os provedores do corretor ortográfico dos campos (`spell_provider` do `Edit` e do `Memo`;
//! decidido em 09/12: o corretor do sistema ou um próprio, trocável pelo form):
//!
//! - [`SystemSpellChecker`]: o nativo de cada sistema (o padrão; ligado, fica explícito no
//!   form);
//! - [`WordListSpellChecker`]: os termos do negócio, numa lista ou num arquivo dos assets, com
//!   quem confere o resto do idioma depois (`fallback`, ou o do sistema);
//! - `HunspellSpellChecker` (feature `hunspell`): dicionários `.dic`/`.aff` do projeto, igual
//!   em todas as plataformas.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use aylis_core::platform::ResourceService;
use aylis_core::providers::{Provided, SpellFallback, SpellProvider};
use aylis_core::textassist::{Misspelling, SharedAssist, TextAssist, WordList, words};
use aylis_core::{Component, ComponentId, properties};

/// Quem vem depois de um provedor: o ligado no `fallback`, senão o do sistema (com
/// `use_system`), senão ninguém.
fn next(fallback: Option<ComponentId>, use_system: bool) -> SpellFallback {
    match fallback {
        Some(id) => SpellFallback::Provider(id),
        None if use_system => SpellFallback::System,
        None => SpellFallback::None,
    }
}

/// O corretor do sistema como componente (o `NSSpellChecker` no macOS, o `UITextChecker` no
/// iOS, o do Android, o do Windows, o Enchant no Linux; no navegador, o padrão posto pelo
/// app). Sem provedor ligado o campo já usa este: ligado, fica explícito no form, e serve de
/// `fallback` de outro provedor.
#[derive(Default)]
pub struct SystemSpellChecker;

impl Component for SystemSpellChecker {
    fn class_name(&self) -> &'static str {
        "SystemSpellChecker"
    }

    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::Spell(self))
    }
}

impl SpellProvider for SystemSpellChecker {
    fn engine(&self) -> Option<SharedAssist> {
        None
    }

    fn fallback(&self) -> SpellFallback {
        SpellFallback::System
    }
}

/// O motor da lista de termos: a busca por palavra num conjunto (o `WordList` procura em
/// sequência, o que pesava no `Memo` grande), e o `WordList` para sugerir e completar.
#[derive(Default)]
struct ListEngine {
    /// A lista e o arquivo de que o motor foi montado (montado de novo quando mudam).
    words: Vec<String>,
    file: String,
    /// O arquivo já foi lido (com o que veio dele).
    file_words: Option<Vec<String>>,
    known: HashSet<String>,
    list: WordList,
    /// As palavras aprendidas em execução ("Adicionar ao dicionário"), que ficam ao montar
    /// de novo.
    learned: Vec<String>,
}

impl ListEngine {
    fn configure(&mut self, words: &[String], file: &str) {
        if self.words == words && self.file == file {
            return;
        }
        if self.file != file {
            self.file_words = None;
        }
        self.words = words.to_vec();
        self.file = file.to_string();
        self.rebuild();
    }

    fn rebuild(&mut self) {
        let terms: Vec<String> = self
            .words
            .iter()
            .map(String::as_str)
            .chain(self.file_words.iter().flatten().map(String::as_str))
            .chain(self.learned.iter().map(String::as_str))
            .map(str::trim)
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect();
        self.known = terms.iter().map(|w| w.to_lowercase()).collect();
        self.list = WordList::new(terms);
    }

    fn knows(&self, word: &str) -> bool {
        word.chars().all(|c| !c.is_alphabetic()) || self.known.contains(&word.to_lowercase())
    }
}

/// As linhas de um arquivo de termos (uma palavra ou expressão por linha; `#` comenta).
fn read_terms(bytes: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(|l| l.trim().trim_start_matches('\u{feff}'))
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect()
}

impl TextAssist for ListEngine {
    fn check(&mut self, text: &str, _language: &str) -> Vec<Misspelling> {
        words(text).into_iter().filter(|&(s, e)| !self.knows(&text[s..e])).map(|(start, end)| Misspelling { start, end }).collect()
    }

    fn suggest(&mut self, word: &str, language: &str) -> Vec<String> {
        self.list.suggest(word, language)
    }

    fn complete(&mut self, before: &str, language: &str) -> Vec<String> {
        self.list.complete(before, language)
    }

    fn add_word(&mut self, word: &str, _language: &str) {
        if !self.knows(word) {
            self.learned.push(word.to_string());
            self.rebuild();
        }
    }

    fn prepare(&mut self, resources: Option<&dyn ResourceService>, _language: &str) {
        if self.file_words.is_none() && !self.file.is_empty() {
            self.file_words = Some(resources.and_then(|r| r.read(&self.file)).map(|b| read_terms(&b)).unwrap_or_default());
            self.rebuild();
        }
    }
}

/// Os termos do negócio (produtos, clientes, siglas) para o corretor e o completar: numa
/// lista (`words`) ou num arquivo dos assets (`file`, um por linha). A
/// lista conhece os termos; o resto do idioma fica com quem vem depois: o `fallback` (outro
/// provedor do corretor) ou, sem ele, o do sistema (`use_system`). Sem nenhum dos dois, a
/// lista é um dicionário fechado (o que não está nela é marcado).
///
/// "Adicionar ao dicionário" põe a palavra na lista em execução e dispara `on_add_word`
/// com ela (o app grava onde quiser).
pub struct WordListSpellChecker {
    /// Os termos.
    pub words: Vec<String>,
    /// Um arquivo dos assets com mais termos, um por linha (`assets/termos.txt`).
    pub file: String,
    /// Quem confere depois da lista (outro provedor do corretor).
    pub fallback: Option<ComponentId>,
    /// Sem `fallback`, o corretor do sistema confere depois da lista; desligado, a lista
    /// sozinha.
    pub use_system: bool,
    engine: Rc<RefCell<ListEngine>>,
}

impl Default for WordListSpellChecker {
    fn default() -> Self {
        Self { words: Vec::new(), file: String::new(), fallback: None, use_system: true, engine: Rc::default() }
    }
}

impl WordListSpellChecker {
    /// Uma lista com estes termos (o do sistema depois).
    pub fn new(words: &[&str]) -> Self {
        Self { words: aylis_core::texts(words.iter().copied()), ..Self::default() }
    }
}

impl Component for WordListSpellChecker {
    fn class_name(&self) -> &'static str {
        "WordListSpellChecker"
    }

    properties! {
        words: Vec<String> => "Data",
        file: String => "Data",
        fallback: Option<ComponentId> => "Behavior",
        use_system: bool => "Behavior";
        events: on_add_word: String
    }

    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::Spell(self))
    }

    fn notification(&mut self, freed: ComponentId) {
        if self.fallback == Some(freed) {
            self.fallback = None;
        }
    }
}

impl SpellProvider for WordListSpellChecker {
    fn engine(&self) -> Option<SharedAssist> {
        // As propriedades valem na próxima consulta (pelo form, pelo código ou pelo nome).
        self.engine.borrow_mut().configure(&self.words, &self.file);
        Some(self.engine.clone())
    }

    fn fallback(&self) -> SpellFallback {
        next(self.fallback, self.use_system)
    }
}

#[cfg(feature = "hunspell")]
mod hunspell;
#[cfg(feature = "hunspell")]
pub use hunspell::{DEFAULT_DICTIONARIES, HunspellEngine, HunspellSpellChecker};
