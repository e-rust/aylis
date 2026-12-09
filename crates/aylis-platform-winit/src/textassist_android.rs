//! O motor de texto nativo do Android: o corretor do sistema (`TextServicesManager` e
//! `SpellCheckerSession`, o do teclado escolhido nas configurações), pela `AylisActivity`.
//!
//! A sessão do Android responde por callback, na thread principal do Java. O Aylis chama o
//! motor na thread do `android_main` (a do laço do winit, que não é a principal do Java):
//! ali o `spellQuery` do Java pode esperar a resposta num `CountDownLatch`, com prazo curto
//! ([`WAIT_MS`]; o corretor do sistema costuma responder em poucos milissegundos). O Java
//! guarda as respostas por idioma e palavra, então reler o mesmo texto não volta ao sistema.
//! Cada palavra vai como uma frase (`getSentenceSuggestions`): a pergunta por palavra
//! (`getSuggestions`) está obsoleta desde o Android 12.
//! A resposta que chega depois do prazo fica guardada e o Java avisa pelo `nativeSpellReady`:
//! os campos com `spellcheck` conferem de novo (agora pelo que foi guardado) e repintam. Se
//! a chamada viesse da thread principal do Java, ele não espera: devolve o que tem e pede.
//!
//! Completar usa as sugestões do corretor para a palavra incompleta (o Android não tem uma
//! previsão de texto aberta aos apps): servem as que começam com o que foi digitado. Uma
//! palavra que já existe no dicionário não ganha sugestões.
//!
//! "Adicionar ao dicionário" grava nas palavras do app (as `SharedPreferences` da Activity) e
//! tenta o `UserDictionary` do sistema, que desde o Android 6 só aceita o teclado e o corretor
//! (para os outros apps a gravação é recusada em silêncio).

use std::sync::OnceLock;

use aylis_core::textassist::{Misspelling, TextAssist, word_before, words};
use aylis_core::{Poster, PropValue};
use jni::objects::{JClass, JObjectArray, JString, JValue};
use jni::{JNIEnv, NativeMethod};

use crate::android_jni::{string_array, with_env};

/// Quanto o `spellQuery` espera pelo corretor, em milissegundos.
const WAIT_MS: i32 = 300;
/// `SuggestionsInfo.RESULT_ATTR_IN_THE_DICTIONARY`.
const IN_THE_DICTIONARY: u32 = 0x0001;
/// `SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_TYPO`.
const LOOKS_LIKE_TYPO: u32 = 0x0002;

/// Quem confere de novo os campos quando chega uma resposta atrasada.
static POSTER: OnceLock<Poster> = OnceLock::new();

pub(crate) fn natives() -> Vec<NativeMethod> {
    vec![NativeMethod { name: "nativeSpellReady".into(), sig: "()V".into(), fn_ptr: native_spell_ready as *mut _ }]
}

/// Chegaram respostas depois do prazo: os campos com `spellcheck` conferem de novo.
extern "system" fn native_spell_ready(_env: JNIEnv, _class: JClass) {
    let Some(poster) = POSTER.get() else { return };
    poster.post(|ui| {
        // Raro (só a resposta atrasada): percorrer os componentes aqui não pesa.
        let checked: Vec<_> = ui.components().filter(|&c| matches!(ui.get_prop(c, "spellcheck"), Ok(PropValue::Bool(true)))).collect();
        for c in checked {
            let _ = ui.set_prop(c, "spellcheck", true);
        }
    });
}

/// A resposta do corretor para uma palavra: os atributos (`RESULT_ATTR_*`) e as sugestões.
#[derive(Debug, PartialEq)]
struct Answer {
    attrs: u32,
    suggestions: Vec<String>,
}

impl Answer {
    /// `"<atributos>\t<sugestão>\t<sugestão>..."`, como o Java devolve.
    fn parse(text: &str) -> Option<Answer> {
        let mut parts = text.split('\t');
        let attrs = parts.next()?.parse().ok()?;
        Some(Answer { attrs, suggestions: parts.filter(|s| !s.is_empty()).map(str::to_string).collect() })
    }

    fn misspelled(&self) -> bool {
        self.attrs & LOOKS_LIKE_TYPO != 0 && self.attrs & IN_THE_DICTIONARY == 0
    }
}

/// Pergunta ao corretor por várias palavras de uma vez; `None` na palavra sem resposta (ainda).
fn query(list: &[&str], language: &str) -> Vec<Option<Answer>> {
    let found = with_env(|env, activity| {
        let array = string_array(env, list.iter().copied())?;
        let lang = env.new_string(language)?;
        let result = env
            .call_method(activity, "spellQuery", "([Ljava/lang/String;Ljava/lang/String;I)[Ljava/lang/String;", &[(&array).into(), (&lang).into(), JValue::Int(WAIT_MS)])?
            .l()?;
        if result.is_null() {
            return Ok(Vec::new());
        }
        let result = JObjectArray::from(result);
        let n = env.get_array_length(&result)?;
        let mut out = Vec::with_capacity(n as usize);
        for i in 0..n {
            let item: JString = env.get_object_array_element(&result, i)?.into();
            let answer = if item.is_null() { None } else { env.get_string(&item).ok().and_then(|s| Answer::parse(&String::from(s))) };
            out.push(answer);
            env.delete_local_ref(item)?;
        }
        Ok(out)
    })
    .unwrap_or_default();
    if found.len() == list.len() { found } else { list.iter().map(|_| None).collect() }
}

pub(crate) struct AndroidTextAssist;

impl AndroidTextAssist {
    pub(crate) fn new(poster: Poster) -> Self {
        let _ = POSTER.set(poster);
        Self
    }
}

impl TextAssist for AndroidTextAssist {
    fn check(&mut self, text: &str, language: &str) -> Vec<Misspelling> {
        // Só as palavras com letras, cada uma perguntada uma vez.
        let found: Vec<(usize, usize)> = words(text).into_iter().filter(|&(s, e)| text[s..e].chars().any(char::is_alphabetic)).collect();
        if found.is_empty() {
            return Vec::new();
        }
        let mut unique: Vec<&str> = found.iter().map(|&(s, e)| &text[s..e]).collect();
        unique.sort_unstable();
        unique.dedup();
        let answers = query(&unique, language);
        found
            .into_iter()
            .filter(|&(s, e)| {
                let i = unique.binary_search(&&text[s..e]).unwrap_or(usize::MAX);
                answers.get(i).and_then(Option::as_ref).is_some_and(Answer::misspelled)
            })
            .map(|(start, end)| Misspelling { start, end })
            .collect()
    }

    fn suggest(&mut self, word: &str, language: &str) -> Vec<String> {
        if word.is_empty() {
            return Vec::new();
        }
        query(&[word], language).pop().flatten().map(|a| a.suggestions).unwrap_or_default()
    }

    fn complete(&mut self, before: &str, language: &str) -> Vec<String> {
        let prefix = word_before(before);
        if prefix.chars().count() < 2 {
            return Vec::new();
        }
        let lower = prefix.to_lowercase();
        let mut found = query(&[prefix], language).pop().flatten().map(|a| a.suggestions).unwrap_or_default();
        found.retain(|w| w.chars().count() > prefix.chars().count() && w.to_lowercase().starts_with(&lower));
        found.truncate(5);
        found
    }

    fn add_word(&mut self, word: &str, language: &str) {
        let _ = with_env(|env, activity| {
            let w = env.new_string(word)?;
            let lang = env.new_string(language)?;
            env.call_method(activity, "spellAddWord", "(Ljava/lang/String;Ljava/lang/String;)V", &[(&w).into(), (&lang).into()]).map(|_| ())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_parsed() {
        let a = Answer::parse("2\tcachorro\tcachorros").expect("resposta");
        assert!(a.misspelled());
        assert_eq!(a.suggestions, ["cachorro", "cachorros"]);
        assert!(!Answer::parse("1").expect("resposta").misspelled());
        assert_eq!(Answer::parse("x"), None);
    }
}
