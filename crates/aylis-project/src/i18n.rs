//! Traduções do projeto: `locales/<idioma>.json` com `{"texto original": "tradução"}`.
//!
//! O idioma do aplicativo é o `locale` do projeto (`en-US`), ou, com `locale_auto`, o mais
//! próximo do usuário entre ele e os `locales/` ([`app_language`]); o arquivo do idioma, se
//! existir, traduz os textos dos forms ao carregar e os `ui.tr("...")` do código.
//! [`update_locale`] junta no arquivo os textos novos (dos forms e de `tr("...")` e
//! `tr_plural(...)` no código das 8 linguagens) sem perder as traduções feitas.
//!
//! Uma tradução pode ser só o texto ou um objeto ([`LocaleEntry`]): as formas de plural
//! (`one`, `few`, `other`... do idioma), uma nota para quem traduz e a marca de revisão (o
//! original mudou depois de traduzido).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use aylis_core::Ui;
use aylis_core::i18n::{Catalog, PluralCategory};
use aylis_core::platform::LocaleInfo;
use serde_json::Value;

use crate::{Error, Files, Project};

/// O idioma em que o app abre: `AYLIS_LANG` (para testar); com `locale_auto`, o mais próximo
/// dos idiomas do usuário ([`user_languages`]) entre o `locale` e os `locales/` do projeto; e,
/// sem nenhum próximo ou desligado, o `locale` (vazio: `pt-BR`).
pub fn app_language(project: &Project, files: &Files) -> String {
    if let Some(language) = std::env::var("AYLIS_LANG").ok().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()) {
        return language;
    }
    let source = if project.locale.is_empty() { "pt-BR".to_string() } else { project.locale.clone() };
    if !project.locale_auto {
        return source;
    }
    let available: Vec<String> = files
        .list("locales/")
        .iter()
        .filter_map(|f| f.strip_prefix("locales/")?.strip_suffix(".json").filter(|s| !s.contains('/')).map(str::to_string))
        .collect();
    pick_language(&source, &available, &user_languages())
}

/// Os idiomas do usuário, do preferido ao último (`pt-BR`, `en-US`): os do sistema; no
/// navegador, os do `navigator.languages`.
pub fn user_languages() -> Vec<String> {
    sys_locale::get_locales().map(|l| l.replace('_', "-")).collect()
}

/// Entre o idioma original (`source`) e os traduzidos (`available`), o que melhor atende os
/// idiomas do usuário (`preferred`, em ordem): para cada preferido, a etiqueta igual
/// (`pt-PT`); senão, o mesmo idioma de outra região (o `pt-BR` para quem pediu `pt-PT`, o
/// `es-ES` para quem pediu `es-MX`), preferindo a etiqueta só do idioma (`es`). Nenhum: o
/// original.
pub fn pick_language(source: &str, available: &[String], preferred: &[String]) -> String {
    let norm = |t: &str| t.trim().replace('_', "-").to_ascii_lowercase();
    let base = |t: &str| norm(t).split('-').next().unwrap_or_default().to_string();
    let mut all: Vec<&str> = vec![source];
    all.extend(available.iter().map(String::as_str).filter(|a| norm(a) != norm(source)));
    for wanted in preferred {
        let wanted = norm(wanted);
        if wanted.is_empty() {
            continue;
        }
        if let Some(found) = all.iter().find(|a| norm(a) == wanted) {
            return found.to_string();
        }
        let b = base(&wanted);
        let same: Vec<&&str> = all.iter().filter(|a| base(a) == b).collect();
        if let Some(found) = same.iter().find(|a| norm(a) == b).or(same.first()) {
            return found.to_string();
        }
    }
    source.to_string()
}

/// Caminho (relativo ao projeto) do arquivo de um idioma.
pub fn locale_file(language: &str) -> String {
    format!("locales/{language}.json")
}

/// Lê um arquivo de traduções do idioma `language` (vazio se for inválido).
pub fn parse(language: &str, text: &str) -> Catalog {
    Catalog::parse(language, text)
}

/// Uma tradução no `locales/<idioma>.json`. No arquivo, só o texto vira `"chave": "texto"`;
/// com plural, nota ou revisão, um objeto (`{"one": "...", "other": "...", "note": "..."}`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocaleEntry {
    /// A tradução (vazia: sem tradução, aparece o original).
    pub text: String,
    /// As formas de plural pelo nome da categoria (`one`, `few`, `other`...), para um
    /// `tr_plural`. Vazio: não é plural.
    pub plural: BTreeMap<String, String>,
    /// Para quem traduz: onde o texto aparece, quanto espaço tem.
    pub note: String,
    /// O original de quando a tradução foi feita: ele mudou depois, e a tradução pede
    /// revisão (continua valendo até lá).
    pub review: String,
}

impl LocaleEntry {
    pub fn is_plural(&self) -> bool {
        !self.plural.is_empty()
    }

    /// Tem tradução: o texto, ou todas as formas de plural.
    pub fn is_translated(&self) -> bool {
        if self.is_plural() { self.plural.values().all(|t| !t.is_empty()) } else { !self.text.is_empty() }
    }

    fn from_value(value: &Value) -> LocaleEntry {
        let text = |key: &str| value.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
        match value {
            Value::String(t) => LocaleEntry { text: t.clone(), ..Default::default() },
            Value::Object(obj) => LocaleEntry {
                text: text("text"),
                plural: PluralCategory::ALL.iter().filter_map(|c| obj.get(c.name()).and_then(Value::as_str).map(|t| (c.name().to_string(), t.to_string()))).collect(),
                note: text("note"),
                review: text("review"),
            },
            _ => LocaleEntry::default(),
        }
    }

    fn to_value(&self) -> Value {
        if self.plural.is_empty() && self.note.is_empty() && self.review.is_empty() {
            return Value::String(self.text.clone());
        }
        let mut obj = serde_json::Map::new();
        if !self.text.is_empty() || self.plural.is_empty() {
            obj.insert("text".into(), Value::String(self.text.clone()));
        }
        // As formas na ordem do CLDR (zero, one, two, few, many, other), não a alfabética.
        for c in PluralCategory::ALL {
            if let Some(t) = self.plural.get(c.name()) {
                obj.insert(c.name().into(), Value::String(t.clone()));
            }
        }
        if !self.note.is_empty() {
            obj.insert("note".into(), Value::String(self.note.clone()));
        }
        if !self.review.is_empty() {
            obj.insert("review".into(), Value::String(self.review.clone()));
        }
        Value::Object(obj)
    }
}

impl From<String> for LocaleEntry {
    fn from(text: String) -> Self {
        LocaleEntry { text, ..Default::default() }
    }
}

impl From<&str> for LocaleEntry {
    fn from(text: &str) -> Self {
        LocaleEntry { text: text.to_string(), ..Default::default() }
    }
}

/// As traduções de um idioma, pela chave (o texto original ou `@frmX.btnY.text`).
pub type LocaleMap = BTreeMap<String, LocaleEntry>;

/// Lê o texto de um `locales/<idioma>.json` (vazio, se for inválido).
pub fn read_locale(text: &str) -> LocaleMap {
    match serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) {
        Ok(Value::Object(obj)) => obj.iter().map(|(k, v)| (k.clone(), LocaleEntry::from_value(v))).collect(),
        _ => LocaleMap::new(),
    }
}

/// O texto de um `locales/<idioma>.json` (as chaves em ordem, uma por linha).
pub fn write_locale(map: &LocaleMap) -> String {
    let obj: serde_json::Map<String, Value> = map.iter().map(|(k, e)| (k.clone(), e.to_value())).collect();
    serde_json::to_string_pretty(&Value::Object(obj)).unwrap_or_default() + "\n"
}

/// Troca o idioma do aplicativo aberto: formatos (datas, números), traduções (lidas de
/// `locales/<idioma>.json` pelos arquivos do projeto) e os textos dos forms abertos.
pub fn set_language(ui: &mut Ui, language: &str) {
    ui.services_mut().locale = Some(Box::new(locale_info(language)));
    aylis_core::messages::set_language(language);
    // Árabe, hebraico...: a interface espelhada.
    ui.set_right_to_left(aylis_core::is_right_to_left_language(language));
    let text = ui.services().resources.as_ref().and_then(|r| r.read(&locale_file(language)));
    let catalog = text.map(|t| parse(language, &String::from_utf8_lossy(&t))).unwrap_or_else(|| Catalog { language: language.to_string(), ..Default::default() });
    ui.set_catalog(catalog);
    ui.retranslate();
}

/// Formatos do app no idioma (`pt-BR`, `de`, `fr-CA`...): os da região do sistema, quando a
/// plataforma informa (o desktop), com os nomes do idioma; senão, os do idioma
/// ([`aylis_core::platform::app_locale`]).
pub fn locale_info(language: &str) -> LocaleInfo {
    aylis_core::platform::app_locale(language)
}

/// Os textos para traduzir: as propriedades de texto dos forms e os `tr("...")` e
/// `tr_plural(...)` do código (`src/`). Do plural, a chave é a forma `other` do original.
pub fn texts(project: &Project) -> Result<BTreeSet<String>, Error> {
    Ok(texts_and_plurals(project)?.0)
}

/// [`texts`] e, à parte, quais deles são de um `tr_plural` (a tradução traz as formas de plural).
pub fn texts_and_plurals(project: &Project) -> Result<(BTreeSet<String>, BTreeSet<String>), Error> {
    let mut out = BTreeSet::new();
    let mut plurals = BTreeSet::new();
    for form in &project.forms {
        let json = project.read_form(&form.name)?;
        let doc: Value = serde_json::from_str(json.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: {e}", form.file))?;
        collect(&doc["root"], &mut out);
    }
    // Os textos do código de todas as linguagens do projeto (e da raiz, no layout antigo).
    let mut code_dirs: Vec<std::path::PathBuf> = project.code_languages().into_iter().map(|l| project.code_dir_of(l).join("src")).collect();
    code_dirs.push(project.dir().join("src"));
    for file in code_dirs.iter().flat_map(|d| source_files(d)) {
        if let Ok(code) = std::fs::read_to_string(&file) {
            code_strings(&code, &mut out);
            plural_strings(&code, &mut plurals);
        }
    }
    out.extend(plurals.iter().cloned());
    // Sem nenhuma letra não se traduz ("-", ".00", "0,25×", "00:00", "0.0.0", "+"; achados na
    // lista da conferência de 08/11).
    out.retain(|t| translatable(t));
    Ok((out, plurals))
}

/// O texto tem o que traduzir (ao menos uma letra).
pub fn translatable(text: &str) -> bool {
    text.chars().any(char::is_alphabetic)
}

/// Tira o idioma do projeto (o `locales/<idioma>.json`).
pub fn remove_locale(project: &Project, language: &str) -> Result<(), Error> {
    let path = project.file(&locale_file(language));
    std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))
}

fn collect(node: &Value, out: &mut BTreeSet<String>) {
    if let Some(obj) = node.as_object() {
        // `"translate": false`: os textos dele ficam fora da lista (G19 do Tabernáculo).
        let skip = obj.get("translate").and_then(Value::as_bool) == Some(false);
        for prop in aylis_core::i18n::TRANSLATABLE.into_iter().filter(|_| !skip) {
            if let Some(text) = obj.get(prop).and_then(Value::as_str) {
                let items: Vec<&str> = if matches!(prop, "items" | "labels" | "display_values") { text.split(';').collect() } else { vec![text] };
                for item in items {
                    if !item.trim().is_empty() {
                        out.insert(item.to_string());
                    }
                }
            }
        }
        if let Some(children) = obj.get("children").and_then(Value::as_array) {
            children.iter().for_each(|c| collect(c, out));
        }
    }
}

fn source_files(dir: &std::path::Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else { return out };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(source_files(&p));
        } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| CODE_EXTENSIONS.contains(&x)) {
            out.push(p);
        }
    }
    out
}

/// As extensões do código das 8 linguagens (onde se procuram os `tr`).
const CODE_EXTENSIONS: [&str; 12] = ["rs", "py", "ts", "cs", "java", "go", "cpp", "cc", "h", "hpp", "pas", "pp"];

/// Um texto entre aspas no começo de `text` (depois de espaços): o texto e o que vem depois.
fn string_literal(text: &str) -> Option<(String, &str)> {
    let trimmed = text.trim_start();
    let quote = trimmed.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let body = &trimmed[1..];
    let mut out = String::new();
    let mut chars = body.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                if let Some((_, n)) = chars.next() {
                    out.push(match n {
                        'n' => '\n',
                        't' => '\t',
                        other => other,
                    });
                }
            }
            c if c == quote => return Some((out, &body[i + 1..])),
            c => out.push(c),
        }
    }
    None
}

/// Onde começa cada chamada `name(` em `code` (sem olhar maiúsculas: `tr(` e o `Tr(` do C#, do
/// Go e do Pascal), sozinha ou depois de `.`: `str(` e `attr(` não contam. Devolve o que vem
/// depois do parêntese.
fn calls<'a>(code: &'a str, name: &str) -> Vec<&'a str> {
    let lower = code.to_ascii_lowercase();
    let pattern = format!("{name}(");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = lower[from..].find(&pattern) {
        let at = from + i;
        from = at + pattern.len();
        let before = lower[..at].chars().last();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        out.push(&code[from..]);
    }
    out
}

/// `tr("texto")` no código (Rust: `ui.tr("...")`, `aylis::tr("...")` e `aylis::tr_with("{0}...",
/// ...)`; Python: `aylis.tr("...")`; C#, Go e Pascal: `Tr("...")`).
fn code_strings(code: &str, out: &mut BTreeSet<String>) {
    // O `tr_with` tem o mesmo texto que o `tr` (os valores vêm depois).
    for name in ["tr", "tr_with", "trwith"] {
        for rest in calls(code, name) {
            if let Some((text, _)) = string_literal(rest).filter(|(t, _)| !t.is_empty()) {
                out.insert(text);
            }
        }
    }
}

/// `tr_plural(n, "{0} arquivo", "{0} arquivos")` no código (`trPlural`, `TrPlural`... nas outras
/// linguagens): a chave é a segunda forma (a do plural).
fn plural_strings(code: &str, out: &mut BTreeSet<String>) {
    for name in ["tr_plural", "tr_plural_with", "trplural", "trpluralwith"] {
        for rest in calls(code, name) {
            // Pula a quantidade (até a primeira vírgula fora de parênteses).
            let mut depth = 0i32;
            let Some(comma) = rest.char_indices().find_map(|(i, c)| {
                match c {
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' => depth -= 1,
                    ',' if depth == 0 => return Some(i),
                    _ => {}
                }
                (depth < 0).then_some(usize::MAX)
            }) else {
                continue;
            };
            if comma == usize::MAX {
                continue;
            }
            let Some((_one, after)) = string_literal(&rest[comma + 1..]) else { continue };
            let Some(after) = after.trim_start().strip_prefix(',') else { continue };
            if let Some((other, _)) = string_literal(after).filter(|(t, _)| !t.is_empty()) {
                out.insert(other);
            }
        }
    }
}

/// Atualiza `locales/<idioma>.json`: acrescenta os textos novos (vazios, para traduzir),
/// mantém as traduções feitas e marca as que não são mais usadas (ficam, com o valor, numa
/// chave de comentário no fim). Devolve (caminho, quantos novos, quantos sem tradução).
pub fn update_locale(project: &Project, language: &str) -> Result<(PathBuf, usize, usize), Error> {
    let merged = merge_locale(project, language)?;
    save_locale(project, language, &merged.map)?;
    Ok((merged.path, merged.added, merged.missing))
}

/// O `locales/<idioma>.json` com os textos novos juntados, sem gravar.
pub struct MergedLocale {
    pub path: PathBuf,
    pub map: LocaleMap,
    /// Como está no disco (vazio, se o arquivo não existe).
    pub saved: LocaleMap,
    pub added: usize,
    pub missing: usize,
    /// Quantas traduções pedem revisão (o original mudou depois delas).
    pub to_review: usize,
}

/// O que o [`update_locale`] gravaria, sem gravar: a aba Traduções mostra isso e só grava
/// ao aplicar (passar pela aba não cria arquivo de idioma).
pub fn merge_locale(project: &Project, language: &str) -> Result<MergedLocale, Error> {
    let path = project.file(&locale_file(language));
    let saved = std::fs::read_to_string(&path).map(|t| read_locale(&t)).unwrap_or_default();
    let mut map = saved.clone();
    let (texts, plurals) = texts_and_plurals(project)?;
    // As formas que o idioma usa (o russo: one, few, many, other).
    let categories = aylis_core::i18n::plural_categories(language);
    let mut added = 0;
    for t in &texts {
        let plural = plurals.contains(t);
        match map.get_mut(t) {
            None => {
                let mut entry = LocaleEntry::default();
                if plural {
                    entry.plural = categories.iter().map(|c| (c.name().to_string(), String::new())).collect();
                }
                map.insert(t.clone(), entry);
                added += 1;
            }
            // Virou plural no código: as formas entram, começando pela tradução que já tinha.
            Some(entry) if plural && !entry.is_plural() => {
                let had = std::mem::take(&mut entry.text);
                entry.plural = categories.iter().map(|c| (c.name().to_string(), if *c == PluralCategory::Other { had.clone() } else { String::new() })).collect();
            }
            Some(_) => {}
        }
    }
    let missing = map.iter().filter(|(k, v)| texts.contains(*k) && !v.is_translated()).count();
    let to_review = map.values().filter(|v| !v.review.is_empty()).count();
    Ok(MergedLocale { path, map, saved, added, missing, to_review })
}

/// Grava as traduções (editadas na IDE). Aceita só os textos (`BTreeMap<String, String>`) ou as
/// entradas inteiras ([`LocaleMap`]).
pub fn save_locale<V: Clone + Into<LocaleEntry>>(project: &Project, language: &str, map: &BTreeMap<String, V>) -> Result<PathBuf, Error> {
    let path = project.file(&locale_file(language));
    std::fs::create_dir_all(path.parent().expect("tem pai")).map_err(|e| e.to_string())?;
    let map: LocaleMap = map.iter().map(|(k, v)| (k.clone(), v.clone().into())).collect();
    std::fs::write(&path, write_locale(&map)).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// O texto `old` de um form foi corrigido para `new` no designer: em cada `locales/*.json` do
/// projeto em `project_dir` com tradução de `old` e sem a de `new`, a tradução vai também para
/// `new` (a de `old` fica, para um outro componente que ainda a use), marcada para revisão (o
/// `review` guarda `old`: quem traduz confere se ela ainda serve). Devolve quantos idiomas
/// mudaram. O relatório do Tabernáculo, O02.
pub fn follow_text_change(project_dir: &std::path::Path, old: &str, new: &str) -> usize {
    if old == new || old.trim().is_empty() || new.trim().is_empty() {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(project_dir.join("locales")) else { return 0 };
    let mut changed = 0;
    for path in entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")) {
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let mut map = read_locale(&text);
        let Some(mut moved) = map.get(old).filter(|t| t.is_translated()).cloned() else { continue };
        if map.get(new).is_some_and(LocaleEntry::is_translated) {
            continue;
        }
        if moved.review.is_empty() {
            moved.review = old.to_string();
        }
        map.insert(new.to_string(), moved);
        if std::fs::write(&path, write_locale(&map)).is_ok() {
            changed += 1;
        }
    }
    changed
}

/// Os idiomas com arquivo em `locales/`.
pub fn languages(project: &Project) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(project.dir().join("locales"))
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|e| e.path().file_stem().filter(|_| e.path().extension().is_some_and(|x| x == "json")).map(|s| s.to_string_lossy().to_string()))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}
