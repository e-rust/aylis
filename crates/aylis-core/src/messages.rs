//! As mensagens do próprio aylis (botões e títulos dos diálogos, validação dos campos,
//! textos do grid...) nos idiomas da IDE: português (o original), inglês, espanhol, francês,
//! alemão, russo, chinês, japonês, hindi, árabe, bengali e indonésio.
//!
//! O texto em português é a chave; partes variáveis vão como `{0}`, `{1}` ([`tf`]). As
//! traduções ficam em `resources/messages/<língua>.json`, e só a do idioma escolhido é lida. O
//! app pode trocar qualquer uma no próprio `locales/<idioma>.json` (o
//! [`Ui::tr`](crate::Ui::tr) olha primeiro o dicionário do app e depois este).
//!
//! O idioma vale para o processo inteiro ([`set_language`]): mensagens nascem em lugares
//! sem o `Ui` à mão (a validação de um campo, por exemplo).

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{OnceLock, RwLock};

/// O idioma escolhido, como veio (`pt-BR`, `ru`, `zh-Hans`...).
static LANGUAGE: RwLock<String> = RwLock::new(String::new());

/// A língua das mensagens já resolvida: 0 é o português; `i + 1`, a `CATALOGS[i]`. O `t` é
/// chamado na pintura (placeholders, textos do grid), então não lê o `LANGUAGE` nem aloca.
static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// As línguas com as mensagens traduzidas (o português é o original) e o arquivo de cada uma.
const CATALOGS: [(&str, &str); 11] = [
    ("en", include_str!("../resources/messages/en.json")),
    ("es", include_str!("../resources/messages/es.json")),
    ("fr", include_str!("../resources/messages/fr.json")),
    ("de", include_str!("../resources/messages/de.json")),
    ("ru", include_str!("../resources/messages/ru.json")),
    ("zh", include_str!("../resources/messages/zh.json")),
    ("ja", include_str!("../resources/messages/ja.json")),
    ("hi", include_str!("../resources/messages/hi.json")),
    ("ar", include_str!("../resources/messages/ar.json")),
    ("bn", include_str!("../resources/messages/bn.json")),
    ("id", include_str!("../resources/messages/id.json")),
];

/// As línguas que o aylis traz traduzidas, além do português.
pub fn languages() -> impl Iterator<Item = &'static str> {
    CATALOGS.iter().map(|(code, _)| *code)
}

/// Escolhe o idioma das mensagens do aylis (`pt-BR`, `en-US`, `ru`...; para as mensagens, só a
/// língua conta; a regra de plural usa a etiqueta inteira). Uma língua que o aylis não traz
/// fica em português (o app pode traduzir no `locales/`).
pub fn set_language(language: &str) {
    if let Ok(mut l) = LANGUAGE.write() {
        *l = language.to_string();
    }
    let base = language.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase();
    CURRENT.store(CATALOGS.iter().position(|(c, _)| *c == base).map_or(0, |i| i + 1), Ordering::Relaxed);
}

/// A língua atual das mensagens do aylis (`pt`, `en`, `es`, `ru`...): `pt` quando o aylis
/// não traz a escolhida.
pub fn language() -> &'static str {
    match CURRENT.load(Ordering::Relaxed) {
        0 => "pt",
        i => CATALOGS[i - 1].0,
    }
}

/// O idioma escolhido, como veio (`pt-BR` antes de escolher).
pub fn language_tag() -> String {
    LANGUAGE.read().map(|l| l.clone()).ok().filter(|l| !l.is_empty()).unwrap_or_else(|| "pt-BR".to_string())
}

/// A mensagem do aylis no idioma atual (sem tradução, o próprio texto).
pub fn t(text: &str) -> String {
    builtin(text).unwrap_or(text).to_string()
}

/// O catálogo de uma língua, lido na primeira vez que é pedido.
fn catalog(index: usize) -> &'static HashMap<String, String> {
    static PARSED: [OnceLock<HashMap<String, String>>; 11] = [const { OnceLock::new() }; 11];
    PARSED[index].get_or_init(|| serde_json::from_str(CATALOGS[index].1).unwrap_or_default())
}

/// A tradução do catálogo do aylis, se houver.
pub(crate) fn builtin(text: &str) -> Option<&'static str> {
    match CURRENT.load(Ordering::Relaxed) {
        0 => None,
        i => catalog(i - 1).get(text).map(String::as_str).filter(|t| !t.is_empty()),
    }
}

/// Como [`t`], trocando `{0}`, `{1}`... pelos argumentos.
pub fn tf(template: &str, args: &[&dyn std::fmt::Display]) -> String {
    let mut out = t(template);
    for (i, a) in args.iter().enumerate() {
        out = out.replace(&format!("{{{i}}}"), &a.to_string());
    }
    out
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_the_same_keys() {
        let english = catalog(0);
        for (index, code) in languages().enumerate() {
            let table = catalog(index);
            assert!(!table.is_empty(), "{code}: vazio");
            let mut missing: Vec<&String> = english.keys().filter(|k| table.get(*k).is_none_or(String::is_empty)).collect();
            missing.sort();
            assert!(missing.is_empty(), "{code}: faltam {missing:?}");
            let mut extra: Vec<&String> = table.keys().filter(|k| !english.contains_key(*k)).collect();
            extra.sort();
            assert!(extra.is_empty(), "{code}: sobram {extra:?}");
            // Os marcadores {0}, {1}... da chave estão na tradução.
            for (k, v) in table {
                for i in 0..3 {
                    let m = format!("{{{i}}}");
                    assert_eq!(k.contains(&m), v.contains(&m), "{code}: {k} → {v}");
                }
            }
        }
    }
}
