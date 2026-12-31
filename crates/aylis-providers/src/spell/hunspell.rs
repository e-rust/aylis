//! O `HunspellSpellChecker`: os dicionários do Hunspell (`.aff` e `.dic`, os do LibreOffice e
//! do Firefox) lidos pelo `spellbook`, em Rust puro: o mesmo corretor em todas as plataformas,
//! e o padrão no navegador (que não tem um corretor que o app alcance).
//!
//! O dicionário fica nos assets do projeto, na pasta `dictionary` (`assets/dictionaries`),
//! com o nome do idioma: `pt_BR.aff` e `pt_BR.dic` (também vale `pt-BR` e só `pt`). O Aylis
//! não traz dicionários (cada um tem a sua licença, quase sempre LGPL, MPL ou GPL: veja
//! `docs/componentes/HunspellSpellChecker.md`); o app põe nos assets o do idioma que usa.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use aylis_core::platform::ResourceService;
use aylis_core::providers::{Provided, SpellFallback, SpellProvider};
use aylis_core::textassist::{Misspelling, SharedAssist, TextAssist, keep_case, word_before, words};
use aylis_core::{Component, ComponentId, properties};

/// A pasta padrão dos dicionários, nos assets do projeto.
pub const DEFAULT_DICTIONARIES: &str = "assets/dictionaries";

/// Um dicionário carregado: o do `spellbook` e as palavras-base em ordem, para completar (o
/// Hunspell não completa; as formas com sufixo ficam de fora).
struct Loaded {
    dict: spellbook::Dictionary,
    /// (em minúsculas, como está no dicionário), em ordem da primeira.
    stems: Vec<(String, String)>,
}

/// O motor do Hunspell: um dicionário por idioma, lido dos assets na primeira vez que o
/// idioma é pedido.
pub struct HunspellEngine {
    folder: String,
    /// O idioma fixo (`pt_BR`); vazio: o do campo, ou o do app.
    language: String,
    /// `None`: o idioma foi procurado e não tem dicionário.
    dicts: HashMap<String, Option<Loaded>>,
    current: Option<String>,
    /// Por que o último idioma pedido não carregou, até o [`TextAssist::take_error`] pegar.
    problem: Option<String>,
}

impl HunspellEngine {
    /// Um motor com os dicionários da pasta `folder` dos assets; `language` vazio: o do campo.
    pub fn new(folder: &str, language: &str) -> Self {
        Self { folder: folder.to_string(), language: language.to_string(), dicts: HashMap::new(), current: None, problem: None }
    }

    /// Um motor com um dicionário já em memória (o texto do `.aff` e do `.dic`), para o
    /// idioma `language`.
    pub fn from_text(language: &str, aff: &str, dic: &str) -> Result<Self, String> {
        let mut engine = Self::new("", language);
        engine.dicts.insert(language.to_string(), Some(parse(aff, dic)?));
        engine.current = Some(language.to_string());
        Ok(engine)
    }

    fn configure(&mut self, folder: &str, language: &str) {
        if self.folder != folder {
            self.folder = folder.to_string();
            self.dicts.clear();
            self.current = None;
        }
        if self.language != language {
            self.language = language.to_string();
            self.current = None;
        }
    }

    fn loaded(&mut self) -> Option<&mut Loaded> {
        let key = self.current.as_ref()?;
        self.dicts.get_mut(key)?.as_mut()
    }
}

/// O texto do arquivo: UTF-8 ou, não sendo, Latin-1 (o `SET ISO8859-1` dos dicionários
/// antigos).
fn decode(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|e| e.into_bytes().iter().map(|&b| b as char).collect())
}

fn parse(aff: &str, dic: &str) -> Result<Loaded, String> {
    let dict = spellbook::Dictionary::new(aff, dic).map_err(|e| e.to_string())?;
    let mut stems: Vec<(String, String)> = dic
        .lines()
        .skip(1)
        .filter_map(|line| {
            // `palavra/FLAGS  morfologia`: a palavra vai até a barra (ou o espaço).
            let word = line.split(['/', '\t', ' ']).next()?.trim();
            (!word.is_empty()).then(|| (word.to_lowercase(), word.to_string()))
        })
        .collect();
    stems.sort();
    stems.dedup();
    Ok(Loaded { dict, stems })
}

/// O dicionário do idioma na pasta: `pt_BR`, `pt-BR` e por fim `pt`. O erro diz os caminhos
/// procurados, ou o arquivo que não abriu.
fn load(resources: Option<&dyn ResourceService>, folder: &str, language: &str) -> Result<Loaded, String> {
    let base = language.split(['-', '_']).next().unwrap_or_default();
    let mut names = vec![language.replace('-', "_")];
    for name in [language, base] {
        if !name.is_empty() && !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    }
    let folder = folder.trim_end_matches('/');
    let read = |path: &str| resources.and_then(|r| r.read(path));
    let mut broken = None;
    for name in &names {
        let (aff_path, dic_path) = (format!("{folder}/{name}.aff"), format!("{folder}/{name}.dic"));
        match (read(&aff_path), read(&dic_path)) {
            (Some(aff), Some(dic)) => match parse(&decode(aff), &decode(dic)) {
                Ok(loaded) => return Ok(loaded),
                Err(e) => broken = broken.or(Some(aylis_core::messages::t("o dicionário {file} não abriu: {error}").replace("{file}", &aff_path).replace("{error}", &e))),
            },
            // Só um dos dois: diz qual falta.
            (Some(_), None) => broken = broken.or(Some(aylis_core::messages::t("falta o arquivo {file} do dicionário").replace("{file}", &dic_path))),
            (None, Some(_)) => broken = broken.or(Some(aylis_core::messages::t("falta o arquivo {file} do dicionário").replace("{file}", &aff_path))),
            (None, None) => {}
        }
    }
    Err(broken.unwrap_or_else(|| {
        let searched: Vec<String> = names.iter().map(|n| format!("{folder}/{n}.aff")).collect();
        aylis_core::messages::t("não há dicionário para {language}: procurei {files}").replace("{language}", language).replace("{files}", &searched.join(", "))
    }))
}

/// Uma palavra que o corretor lê: com letra e sem número (códigos e medidas ficam de fora).
fn checkable(word: &str) -> bool {
    word.chars().any(char::is_alphabetic) && !word.chars().any(|c| c.is_ascii_digit())
}

impl TextAssist for HunspellEngine {
    fn check(&mut self, text: &str, _language: &str) -> Vec<Misspelling> {
        let Some(loaded) = self.loaded() else { return Vec::new() };
        words(text)
            .into_iter()
            .filter(|&(s, e)| checkable(&text[s..e]) && !loaded.dict.check(&text[s..e]))
            .map(|(start, end)| Misspelling { start, end })
            .collect()
    }

    fn suggest(&mut self, word: &str, _language: &str) -> Vec<String> {
        let Some(loaded) = self.loaded() else { return Vec::new() };
        let mut out = Vec::new();
        loaded.dict.suggest(word, &mut out);
        out.truncate(6);
        out
    }

    fn complete(&mut self, before: &str, _language: &str) -> Vec<String> {
        let Some(loaded) = self.loaded() else { return Vec::new() };
        let typed = word_before(before);
        if typed.chars().count() < 2 {
            return Vec::new();
        }
        let lower = typed.to_lowercase();
        let from = loaded.stems.partition_point(|(l, _)| l.as_str() < lower.as_str());
        // As mais curtas primeiro (as mais prováveis), entre as primeiras do prefixo.
        let mut found: Vec<&String> = loaded.stems[from..].iter().take_while(|(l, _)| l.starts_with(&lower)).filter(|(l, _)| l.len() > lower.len()).map(|(_, w)| w).take(64).collect();
        found.sort_by_key(|w| w.chars().count());
        found.into_iter().take(5).map(|w| keep_case(typed, w)).collect()
    }

    fn add_word(&mut self, word: &str, _language: &str) {
        if let Some(loaded) = self.loaded()
            && loaded.dict.add(word).is_ok()
        {
            let entry = (word.to_lowercase(), word.to_string());
            let at = loaded.stems.partition_point(|e| e < &entry);
            loaded.stems.insert(at, entry);
        }
    }

    fn prepare(&mut self, resources: Option<&dyn ResourceService>, language: &str) {
        // O fixo do provedor, o do campo ou o do app (o mesmo das mensagens do Aylis).
        let wanted = if !self.language.is_empty() {
            self.language.clone()
        } else if !language.is_empty() {
            language.to_string()
        } else {
            aylis_core::messages::language_tag()
        };
        if self.current.as_deref() != Some(wanted.as_str()) {
            self.select(resources, &wanted);
        }
    }

    fn available(&self) -> bool {
        self.current.as_ref().and_then(|k| self.dicts.get(k)).is_some_and(Option::is_some)
    }

    fn take_error(&mut self) -> Option<String> {
        self.problem.take()
    }
}

impl HunspellEngine {
    /// Passa a usar o idioma, lendo o dicionário na primeira vez.
    fn select(&mut self, resources: Option<&dyn ResourceService>, language: &str) {
        if !self.dicts.contains_key(language) {
            let loaded = load(resources, &self.folder, language).map_err(|e| self.problem = Some(e)).ok();
            self.dicts.insert(language.to_string(), loaded);
        }
        self.current = Some(language.to_string());
    }
}

/// O corretor do Hunspell como provedor: o dicionário do idioma (`language`, ou o do campo)
/// na pasta `dictionary` dos assets (`pt_BR.aff` e `pt_BR.dic`). O mesmo resultado em todas
/// as plataformas; o dicionário é lido na primeira palavra conferida. Sem o dicionário, ou com
/// ele quebrado, não marca nada e avisa uma vez por idioma: no console e no `on_error`, com os
/// caminhos procurados ou o arquivo que não abriu.
///
/// Depois dele confere o `fallback` (outro provedor) ou, com `use_system`, o do sistema.
/// "Adicionar ao dicionário" vale em execução e dispara `on_add_word` (o app grava onde
/// quiser).
pub struct HunspellSpellChecker {
    /// O idioma do dicionário (`pt_BR`); vazio: o do campo, ou o do app.
    pub language: String,
    /// A pasta dos dicionários nos assets.
    pub dictionary: String,
    /// Quem confere depois (outro provedor do corretor).
    pub fallback: Option<ComponentId>,
    /// Sem `fallback`, o do sistema confere depois.
    pub use_system: bool,
    engine: Rc<RefCell<HunspellEngine>>,
}

impl Default for HunspellSpellChecker {
    fn default() -> Self {
        Self {
            language: String::new(),
            dictionary: DEFAULT_DICTIONARIES.to_string(),
            fallback: None,
            use_system: false,
            engine: Rc::new(RefCell::new(HunspellEngine::new(DEFAULT_DICTIONARIES, ""))),
        }
    }
}

impl Component for HunspellSpellChecker {
    fn class_name(&self) -> &'static str {
        "HunspellSpellChecker"
    }

    properties! {
        language: String => "Behavior",
        dictionary: String => "Data",
        fallback: Option<ComponentId> => "Behavior",
        use_system: bool => "Behavior";
        events: on_add_word: String, on_error: String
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

impl SpellProvider for HunspellSpellChecker {
    fn engine(&self) -> Option<SharedAssist> {
        self.engine.borrow_mut().configure(&self.dictionary, &self.language);
        Some(self.engine.clone())
    }

    fn fallback(&self) -> SpellFallback {
        super::next(self.fallback, self.use_system)
    }
}
