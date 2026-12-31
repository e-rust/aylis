//! Tradução: os textos da tela no idioma do usuário.
//!
//! O texto escrito no designer (no idioma de quem fez o app) é a chave; a tradução vem de
//! um dicionário `{"Salvar": "Save"}` (o `locales/en-US.json` do projeto). Os layouts
//! traduzem ao carregar as propriedades de texto ([`TRANSLATABLE`]); o código traduz com
//! [`Ui::tr`]. Trocar de idioma com o app aberto ([`Ui::set_translations`] +
//! [`Ui::retranslate`]) refaz os textos que vieram do layout.
//!
//! O valor de cada chave no arquivo é a tradução (`"Salvar": "Save"`) ou um objeto: as formas de
//! plural (`{"one": "{0} file", "other": "{0} files"}`, pelas regras do [`crate::plural`]), e
//! `note` (para quem traduz) e `review` (o texto original de quando a tradução foi feita: o
//! original mudou e ela pede revisão; continua valendo até lá). Uma chave `@frmX.btnY.text` é a
//! tradução só daquele componente e vence a da frase.

use std::collections::HashMap;

pub use crate::plural::{Count, PluralCategory, plural_categories, plural_category};

use crate::component::ComponentId;
use crate::prop::PropValue;
use crate::ui::Ui;

/// Propriedades de texto traduzidas ao carregar um layout. `items`, `labels` e `columns`
/// são listas separadas por `;` (cada item é traduzido). O `accessible_name` (o que o leitor de
/// tela fala) e o `helper` (a ajuda embaixo do `Edit`) também são texto para o usuário.
pub const TRANSLATABLE: [&str; 11] = ["text", "caption", "placeholder", "title", "display_label", "hint", "items", "labels", "display_values", "accessible_name", "helper"];

/// As traduções de um idioma: os textos e as formas de plural (o `locales/<idioma>.json` lido).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Catalog {
    /// O idioma (`pt-BR`, `ru`...): diz a regra de plural.
    pub language: String,
    pub texts: HashMap<String, String>,
    /// O texto do plural (a forma `other` do original) → as formas traduzidas.
    pub plurals: HashMap<String, Vec<(PluralCategory, String)>>,
}

impl Catalog {
    /// Lê um arquivo de traduções (vazio se for inválido). Traduções vazias ficam de fora.
    pub fn parse(language: &str, text: &str) -> Catalog {
        let mut catalog = Catalog { language: language.to_string(), ..Default::default() };
        let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}')) else {
            return catalog;
        };
        for (key, value) in map {
            match value {
                serde_json::Value::String(t) if !t.is_empty() => {
                    catalog.texts.insert(key, t);
                }
                serde_json::Value::Object(obj) => {
                    if let Some(t) = obj.get("text").and_then(|t| t.as_str()).filter(|t| !t.is_empty()) {
                        catalog.texts.insert(key.clone(), t.to_string());
                    }
                    let forms: Vec<(PluralCategory, String)> = PluralCategory::ALL
                        .into_iter()
                        .filter_map(|c| obj.get(c.name()).and_then(|t| t.as_str()).filter(|t| !t.is_empty()).map(|t| (c, t.to_string())))
                        .collect();
                    if !forms.is_empty() {
                        catalog.plurals.insert(key, forms);
                    }
                }
                _ => {}
            }
        }
        catalog
    }

    /// Só textos, sem plural (o que o `set_translations` recebe).
    pub fn from_texts(texts: HashMap<String, String>) -> Catalog {
        Catalog { texts, ..Default::default() }
    }

    pub fn is_empty(&self) -> bool {
        self.texts.is_empty() && self.plurals.is_empty()
    }
}

#[derive(Default)]
pub(crate) struct Translations {
    pub(crate) map: HashMap<String, String>,
    pub(crate) plurals: HashMap<String, Vec<(PluralCategory, String)>>,
    pub(crate) language: String,
    /// Texto original de cada propriedade traduzida (para traduzir de novo).
    pub(crate) sources: HashMap<(ComponentId, String), PropValue>,
    /// Os modelos com valores (`"Form {} criado"` → `"Form {} created"`): as partes fixas e a
    /// tradução. Um texto já montado sem tradução própria é traduzido pelo modelo dele.
    pub(crate) templates: Vec<(Vec<String>, String)>,
}

/// Os valores de `text` nos lugares dos `{}` do modelo (`parts`: os trechos fixos).
fn match_template(parts: &[String], text: &str) -> Option<Vec<String>> {
    let first = parts.first()?;
    let mut rest = text.strip_prefix(first.as_str())?;
    let mut values = Vec::new();
    for (i, part) in parts.iter().enumerate().skip(1) {
        let last = i + 1 == parts.len();
        let at = if last {
            if !rest.ends_with(part.as_str()) {
                return None;
            }
            rest.len() - part.len()
        } else if part.is_empty() {
            return None; // dois `{}` seguidos: não dá para separar
        } else {
            rest.find(part.as_str())?
        };
        let value = &rest[..at];
        if value.is_empty() {
            return None;
        }
        values.push(value.to_string());
        rest = &rest[at + part.len()..];
    }
    rest.is_empty().then_some(values)
}

/// O modelo traduzido com os valores: `{}` na ordem, ou `{0}`, `{1}`... pela posição (para os
/// idiomas que mudam a ordem).
fn fill_template(translated: &str, values: &[String]) -> String {
    let mut out = String::new();
    let mut next = 0;
    let mut rest = translated;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let close = after.find('}').filter(|c| *c <= 2);
        match close.map(|c| &after[..c]) {
            Some("") => {
                out.push_str(values.get(next).map_or("", String::as_str));
                next += 1;
            }
            Some(n) if n.chars().all(|c| c.is_ascii_digit()) => out.push_str(values.get(n.parse::<usize>().unwrap_or(0)).map_or("", String::as_str)),
            _ => {
                out.push('{');
                rest = after;
                continue;
            }
        }
        rest = &after[close.unwrap_or(0) + 1..];
    }
    out.push_str(rest);
    out
}

/// O dicionário do app (o último do [`Ui::set_catalog`]) para quem traduz sem o `Ui`.
struct Dictionary {
    texts: HashMap<String, String>,
    templates: Vec<(Vec<String>, String)>,
    plurals: HashMap<String, Vec<(PluralCategory, String)>>,
    language: String,
}
static APP: std::sync::RwLock<Option<std::sync::Arc<Dictionary>>> = std::sync::RwLock::new(None);

/// A busca do [`Ui::tr`] e do [`tr`]: o dicionário do app, um texto já montado pelo modelo
/// dele e, por fim, as mensagens do próprio aylis.
/// O contexto de um texto ambíguo (`arquivo|Abrir`: o "Abrir" do menu Arquivo, que noutra
/// língua não é o "Abrir" de uma porta): uma palavra minúscula, sem espaço, antes da barra. A
/// chave da tradução é o texto inteiro; sem tradução, aparece só o texto (o relatório do
/// Tabernáculo, O02). `Ana Souza|Vendas` (as colunas de uma lista) não é contexto.
pub fn split_context(text: &str) -> Option<(&str, &str)> {
    let (context, rest) = text.split_once('|')?;
    let word = !context.is_empty() && context.len() <= 32 && context.chars().all(|c| c.is_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
    (word && !rest.is_empty()).then_some((context, rest))
}

fn lookup(map: &HashMap<String, String>, templates: &[(Vec<String>, String)], text: &str) -> String {
    lookup_in(map, templates, text, true)
}

/// O [`lookup`]; `context`: o texto pode ter contexto (`arquivo|Abrir`). Os itens de uma lista
/// não têm (a barra separa as colunas).
fn lookup_in(map: &HashMap<String, String>, templates: &[(Vec<String>, String)], text: &str, context: bool) -> String {
    if let Some(t) = map.get(text).filter(|t| !t.is_empty()) {
        return t.clone();
    }
    // Com contexto e sem tradução própria: a do texto sem o contexto (ou ele mesmo).
    if let Some((_, plain)) = split_context(text).filter(|_| context) {
        return lookup_in(map, templates, plain, false);
    }
    // Uma mensagem já montada (`"Form Cadastro criado"`): pelo modelo dela, com os
    // valores no lugar (e traduzidos, se forem textos do catálogo).
    for (parts, translated) in templates {
        // Os valores ficam como estão: um nome de cliente "Vendas" não vira "Sales".
        if let Some(values) = match_template(parts, text) {
            return fill_template(translated, &values);
        }
    }
    crate::messages::t(text)
}

/// Os modelos com valores do dicionário (`"Form {} criado"`): as partes fixas e a tradução,
/// os mais longos primeiro (os mais específicos).
fn templates_of(map: &HashMap<String, String>) -> Vec<(Vec<String>, String)> {
    let mut templates: Vec<(Vec<String>, String)> = map
        .iter()
        .filter(|(k, v)| k.contains("{}") && !v.is_empty() && k.replace("{}", "").trim().chars().any(char::is_alphabetic))
        .map(|(k, v)| (k.split("{}").map(str::to_string).collect(), v.clone()))
        .collect();
    templates.sort_by_key(|(parts, _): &(Vec<String>, String)| std::cmp::Reverse(parts.iter().map(String::len).sum::<usize>()));
    templates
}

/// Troca o dicionário do [`tr`] sem o `Ui` (vazio: os textos originais): o app que traduz
/// antes de a janela existir (a bandeja, o log da largada). O [`Ui::set_catalog`] faz isto e
/// mais os textos da tela.
pub fn set_dictionary(map: HashMap<String, String>) {
    set_app_catalog(&Catalog::from_texts(map));
}

/// Como [`set_dictionary`], com os plurais e o idioma.
pub fn set_app_catalog(catalog: &Catalog) {
    let dict = Dictionary { templates: templates_of(&catalog.texts), texts: catalog.texts.clone(), plurals: catalog.plurals.clone(), language: catalog.language.clone() };
    if let Ok(mut app) = APP.write() {
        *app = Some(std::sync::Arc::new(dict));
    }
}

fn app_dictionary() -> Option<std::sync::Arc<Dictionary>> {
    APP.read().ok().and_then(|a| a.clone())
}

/// O texto no idioma do app, de qualquer lugar e de qualquer thread: o mesmo dicionário do
/// [`Ui::tr`] (`locales/<idioma>.json`), para o que nasce sem o `Ui` à mão — o menu da
/// bandeja, uma notificação, uma mensagem montada numa thread de trabalho. Antes do app
/// carregar as traduções, só as mensagens do aylis.
pub fn tr(text: &str) -> String {
    match app_dictionary() {
        Some(dict) => lookup(&dict.texts, &dict.templates, text),
        None => crate::messages::t(text),
    }
}

/// [`tr`] com valores: `{0}`, `{1}`... no texto (`tr_with("{0} de {1}", &[&atual, &total])`).
/// Numerados, a tradução pode mudar a ordem (`"{1}: {0}"`).
pub fn tr_with(text: &str, values: &[&dyn std::fmt::Display]) -> String {
    let values: Vec<String> = values.iter().map(|v| v.to_string()).collect();
    fill_template(&tr(text), &values)
}

/// O texto de uma quantidade no idioma do app: `tr_plural(n, "{0} arquivo", "{0} arquivos")`.
/// A chave da tradução é a forma do plural (`"{0} arquivos"`), e a tradução traz uma forma por
/// categoria do idioma (o russo tem `one`, `few`, `many` e `other`). `{0}` é a quantidade.
pub fn tr_plural(count: impl Count, one: &str, other: &str) -> String {
    tr_plural_with(count, one, other, &[])
}

/// [`tr_plural`] com mais valores: `{0}` é a quantidade, e `values` vêm em `{1}`, `{2}`...
pub fn tr_plural_with(count: impl Count, one: &str, other: &str, values: &[&dyn std::fmt::Display]) -> String {
    let dict = app_dictionary();
    let empty = HashMap::new();
    let (texts, plurals, language) = match &dict {
        Some(d) => (&d.texts, &d.plurals, d.language.as_str()),
        None => (&empty, &HashMap::new(), ""),
    };
    plural_text(texts, plurals, language, count.count_value(), one, other, values)
}

/// A forma da quantidade: a tradução da categoria do número (ou a `other`, se faltar a dele);
/// sem tradução de plural, a tradução simples do texto; sem nada, o original (`one` só para
/// exatamente 1). Com os valores no lugar.
fn plural_text(
    texts: &HashMap<String, String>,
    plurals: &HashMap<String, Vec<(PluralCategory, String)>>,
    language: &str,
    count: f64,
    one: &str,
    other: &str,
    values: &[&dyn std::fmt::Display],
) -> String {
    let language = if language.is_empty() { crate::messages::language_tag() } else { language.to_string() };
    let category = plural_category(&language, count);
    let chosen = match plurals.get(other) {
        Some(forms) => forms.iter().find(|(c, _)| *c == category).or_else(|| forms.iter().find(|(c, _)| *c == PluralCategory::Other)).map(|(_, t)| t.clone()),
        None => None,
    };
    let text = chosen
        .or_else(|| (category == PluralCategory::One).then(|| texts.get(one).cloned()).flatten())
        .or_else(|| texts.get(other).cloned())
        .unwrap_or_else(|| crate::messages::t(if count.abs() == 1.0 { one } else { other }));
    let mut all = vec![format!("{count}")];
    all.extend(values.iter().map(|v| v.to_string()));
    fill_template(&text, &all)
}

impl Ui {
    /// O texto no idioma atual (ou o próprio texto, sem tradução).
    /// Sem tradução no dicionário do app, vale a do aylis (as mensagens do próprio aylis:
    /// [`crate::messages`]); o app pode trocar qualquer uma no `locales/` dele.
    pub fn tr(&self, text: &str) -> String {
        lookup(&self.translations.map, &self.translations.templates, text)
    }

    /// O texto de uma quantidade no idioma atual (veja o [`tr_plural`] livre).
    pub fn tr_plural(&self, count: impl Count, one: &str, other: &str) -> String {
        self.tr_plural_with(count, one, other, &[])
    }

    /// [`Ui::tr_plural`] com mais valores (`{1}`, `{2}`...).
    pub fn tr_plural_with(&self, count: impl Count, one: &str, other: &str, values: &[&dyn std::fmt::Display]) -> String {
        plural_text(&self.translations.map, &self.translations.plurals, &self.translations.language, count.count_value(), one, other, values)
    }

    /// Troca o dicionário de traduções (vazio = textos originais), só com textos. Para refazer
    /// a tela aberta, chame [`retranslate`](Self::retranslate) em seguida.
    pub fn set_translations(&mut self, map: HashMap<String, String>) {
        let language = self.translations.language.clone();
        self.set_catalog(Catalog { language, ..Catalog::from_texts(map) });
    }

    /// Troca as traduções (os textos, os plurais e o idioma da regra de plural). Para refazer a
    /// tela aberta, chame [`retranslate`](Self::retranslate) em seguida.
    pub fn set_catalog(&mut self, catalog: Catalog) {
        // O mesmo dicionário para o [`tr`] livre (a bandeja, uma notificação, uma thread).
        set_app_catalog(&catalog);
        self.translations.templates = templates_of(&catalog.texts);
        self.translations.map = catalog.texts;
        self.translations.plurals = catalog.plurals;
        self.translations.language = catalog.language;
    }

    pub fn has_translations(&self) -> bool {
        !self.translations.map.is_empty()
    }

    /// O valor de uma propriedade de texto traduzido: o texto, ou cada item da lista (sem
    /// contexto: as colunas de uma lista usam a barra). Os outros valores voltam iguais.
    pub fn translate_value(&self, value: &PropValue) -> PropValue {
        match value {
            PropValue::String(text) => PropValue::String(self.tr(text)),
            PropValue::List(items) => {
                PropValue::List(items.iter().map(|item| lookup_in(&self.translations.map, &self.translations.templates, item, false)).collect())
            }
            other => other.clone(),
        }
    }

    /// Grava uma propriedade de texto traduzida, lembrando o original (para
    /// [`retranslate`](Self::retranslate)). Usado ao carregar layouts.
    pub fn set_translated(&mut self, id: ComponentId, prop: &str, original: impl Into<PropValue>) -> crate::Result<()> {
        let original = original.into();
        // Sem tradução (`translate` desligado), ou no designer (o texto como está escrito, com o
        // contexto que a O02 permite): o original.
        if self.design_mode || self.cb(id).is_some_and(|cb| !cb.translatable()) {
            return self.set_prop_quiet(id, prop, original);
        }
        let translated = self.translate_for(id, prop, &original);
        self.set_prop_quiet(id, prop, translated)?;
        self.translations.sources.insert((id, prop.to_string()), original);
        Ok(())
    }

    /// A chave da tradução só deste componente: `@frmCadastro.btnAbrir.text` (o form:
    /// `@frmCadastro.caption`). Sem nome, não tem.
    pub fn component_translation_key(&self, id: ComponentId, prop: &str) -> Option<String> {
        let form = self.form_of(id);
        let form_name = self.name(form).filter(|n| !n.is_empty())?;
        if form == id {
            return Some(format!("@{form_name}.{prop}"));
        }
        let name = self.name(id).filter(|n| !n.is_empty())?;
        Some(format!("@{form_name}.{name}.{prop}"))
    }

    /// A tradução do texto `original` na propriedade `prop` de `id`: a só dele, se houver;
    /// senão a da frase.
    fn translate_for(&self, id: ComponentId, prop: &str, original: &PropValue) -> PropValue {
        if !self.translations.map.is_empty() {
            if let Some(own) = self.component_translation_key(id, prop).and_then(|k| self.translations.map.get(&k)).filter(|t| !t.is_empty()) {
                match original {
                    // A lista vem como o array; outro texto não serve a ela, e vale a da frase.
                    PropValue::List(_) => {
                        if let Some(items) = crate::list_from_text(own) {
                            return PropValue::List(items);
                        }
                    }
                    _ => return PropValue::String(own.clone()),
                }
            }
        }
        self.translate_value(original)
    }

    /// Aplica de novo as traduções nos textos que vieram dos layouts (depois de trocar o
    /// idioma). Textos mudados pelo código depois de carregados ficam como estão.
    pub fn retranslate(&mut self) {
        let sources: Vec<((ComponentId, String), PropValue)> = self.translations.sources.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        for ((id, prop), original) in sources {
            if !self.contains(id) {
                self.translations.sources.remove(&(id, prop));
                continue;
            }
            let translated = self.translate_for(id, &prop, &original);
            let _ = self.set_prop_quiet(id, &prop, translated);
            // `set_prop` esquece a origem (o código mudou o texto): lembra de novo.
            self.translations.sources.insert((id, prop), original);
        }
        self.invalidate();
    }

    /// Traduz os textos dos componentes que ainda não passaram pela tradução: telas
    /// montadas pelo código (a IDE do Aylis), ou textos que o código trocou depois. Chame
    /// depois de montar ou refazer a tela. `skip_text(classe)`: as classes cujo `text` é dado
    /// do usuário (campos de edição), que ficam como estão.
    pub fn translate_untranslated(&mut self, skip_text: impl Fn(&str) -> bool) {
        if self.translations.map.is_empty() {
            return;
        }
        let ids: Vec<ComponentId> = self.components().collect();
        for id in ids {
            let class = self.class_name(id).unwrap_or_default();
            if self.cb(id).is_some_and(|cb| !cb.translatable()) {
                continue;
            }
            for prop in TRANSLATABLE {
                if (prop == "text" && skip_text(class)) || self.translations.sources.contains_key(&(id, prop.to_string())) {
                    continue;
                }
                let original = match self.get_prop(id, prop) {
                    Ok(v @ PropValue::String(_)) | Ok(v @ PropValue::List(_)) => v,
                    _ => continue,
                };
                if matches!(&original, PropValue::String(s) if s.is_empty()) {
                    continue;
                }
                let translated = self.translate_for(id, prop, &original);
                if translated != original {
                    let _ = self.set_translated(id, prop, original);
                }
            }
        }
    }

    /// O código mudou a propriedade: ela não é mais o texto do layout.
    pub(crate) fn forget_translation_source(&mut self, id: ComponentId, prop: &str) {
        if !self.translations.sources.is_empty() {
            self.translations.sources.remove(&(id, prop.to_string()));
        }
    }
}
