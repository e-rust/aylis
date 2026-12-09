//! O motor de texto nativo do macOS e do iOS: o corretor do sistema, com o dicionário do
//! usuário. No macOS, o `NSSpellChecker` (o mesmo do TextEdit e do Safari); no iOS, o
//! `UITextChecker` (o do teclado). Os dois contam em unidades UTF-16 (`NSRange`): uma tabela
//! leva para os bytes do texto. Chamados na thread da interface (a principal, a do winit),
//! como o AppKit e o UIKit pedem.
//!
//! O idioma (`pt-BR`) vira o nome do Cocoa (`pt_BR`) e é procurado nos instalados (o exato,
//! depois só a língua: `pt`, `pt_PT`); sem nenhum, aquele idioma fica sem resposta (como no
//! Windows), em vez de marcar o texto inteiro com o dicionário de outra língua.

use std::collections::HashMap;
use std::ffi::{CStr, c_char};

use aylis_core::textassist::{Misspelling, TextAssist, word_before};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
#[cfg(target_os = "ios")]
use objc2::msg_send_id;
use objc2_foundation::{NSRange, NSString};

type Object = *mut AnyObject;

/// `NSNotFound` (o `NSIntegerMax`).
const NOT_FOUND: usize = isize::MAX as usize;

/// `pt-BR` → `pt_BR` (o formato do Cocoa).
fn cocoa_tag(language: &str) -> String {
    language.replace('-', "_")
}

/// O idioma instalado que atende a marca: o exato, a língua sozinha ou a mesma língua de
/// outra região (`pt_BR` → `pt_BR`, `pt`, `pt_PT`).
fn pick_language(available: &[String], tag: &str) -> Option<String> {
    let lang = tag.split('_').next().unwrap_or(tag);
    available
        .iter()
        .find(|a| a.eq_ignore_ascii_case(tag))
        .or_else(|| available.iter().find(|a| a.eq_ignore_ascii_case(lang)))
        .or_else(|| available.iter().find(|a| a.split('_').next().is_some_and(|l| l.eq_ignore_ascii_case(lang))))
        .cloned()
}

/// Para cada unidade UTF-16 do texto, o byte onde ela começa (e o fim, no último lugar).
fn utf16_to_byte(text: &str) -> Vec<usize> {
    let mut out = Vec::with_capacity(text.len() + 1);
    for (byte, c) in text.char_indices() {
        for _ in 0..c.len_utf16() {
            out.push(byte);
        }
    }
    out.push(text.len());
    out
}

/// Um `NSString` (ou nulo) em `String`.
///
/// # Safety
/// `value` é nulo ou um objeto válido.
unsafe fn string(value: Object) -> String {
    if value.is_null() {
        return String::new();
    }
    // SAFETY: o objeto é válido (o contrato da função); `UTF8String` só existe no `NSString`.
    unsafe {
        let is_string: bool = msg_send![value, isKindOfClass: class!(NSString)];
        if !is_string {
            return String::new();
        }
        let utf8: *const c_char = msg_send![value, UTF8String];
        if utf8.is_null() { String::new() } else { CStr::from_ptr(utf8).to_string_lossy().into_owned() }
    }
}

/// Um `NSArray<NSString *>` (ou nulo) em `Vec<String>`, até `limit` itens.
///
/// # Safety
/// `array` é nulo ou um `NSArray` válido.
unsafe fn strings(array: Object, limit: usize) -> Vec<String> {
    if array.is_null() {
        return Vec::new();
    }
    // SAFETY: `count` e `objectAtIndex:` dentro do tamanho, num `NSArray` válido.
    unsafe {
        let count: usize = msg_send![array, count];
        (0..count.min(limit))
            .map(|i| {
                let item: Object = msg_send![array, objectAtIndex: i];
                string(item)
            })
            .filter(|s| !s.is_empty())
            .collect()
    }
}

/// O trecho da palavra incompleta no fim de `before`, em UTF-16.
fn prefix_range(before: &str, prefix: &str) -> NSRange {
    let start = before[..before.len() - prefix.len()].encode_utf16().count();
    NSRange { location: start, length: prefix.encode_utf16().count() }
}

pub(crate) struct AppleTextAssist {
    /// Os idiomas resolvidos: a marca pedida → o nome instalado (`None`: não há).
    languages: HashMap<String, Option<String>>,
    available: Vec<String>,
    /// O `NSSpellChecker` compartilhado (vive o app inteiro).
    #[cfg(target_os = "macos")]
    checker: Object,
    /// O documento do corretor (as palavras ignoradas valem só nele).
    #[cfg(target_os = "macos")]
    tag: isize,
    #[cfg(target_os = "ios")]
    checker: Retained<AnyObject>,
    /// O idioma do sistema, já no nome instalado (o `UITextChecker` exige um).
    #[cfg(target_os = "ios")]
    system: Option<String>,
}

impl AppleTextAssist {
    pub(crate) fn new() -> Self {
        autoreleasepool(|_| {
            #[cfg(target_os = "macos")]
            {
                // SAFETY: o corretor compartilhado do AppKit e um número de documento novo.
                let (checker, tag, available) = unsafe {
                    let checker: Object = msg_send![class!(NSSpellChecker), sharedSpellChecker];
                    let tag: isize = msg_send![class!(NSSpellChecker), uniqueSpellDocumentTag];
                    let list: Object = if checker.is_null() { std::ptr::null_mut() } else { msg_send![checker, availableLanguages] };
                    (checker, tag, strings(list, usize::MAX))
                };
                Self { languages: HashMap::new(), available, checker, tag }
            }
            #[cfg(target_os = "ios")]
            {
                // SAFETY: um `UITextChecker` novo (o `Retained` solta) e as listas de idiomas.
                let (checker, available, preferred) = unsafe {
                    let checker: Retained<AnyObject> = msg_send_id![class!(UITextChecker), new];
                    let list: Object = msg_send![class!(UITextChecker), availableLanguages];
                    let preferred: Object = msg_send![class!(NSLocale), preferredLanguages];
                    (checker, strings(list, usize::MAX), strings(preferred, 1))
                };
                let system = preferred.first().and_then(|p| pick_language(&available, &cocoa_tag(p)));
                Self { languages: HashMap::new(), available, checker, system }
            }
        })
    }

    #[cfg(target_os = "macos")]
    fn ready(&self) -> bool {
        !self.checker.is_null()
    }

    #[cfg(target_os = "ios")]
    fn ready(&self) -> bool {
        true
    }

    /// O idioma do sistema: no macOS, nulo (o corretor escolhe, até pelo texto).
    #[cfg(target_os = "macos")]
    fn system_language(&self) -> Option<Option<Retained<NSString>>> {
        Some(None)
    }

    #[cfg(target_os = "ios")]
    fn system_language(&self) -> Option<Option<Retained<NSString>>> {
        self.system.as_deref().map(|s| Some(NSString::from_str(s)))
    }

    /// O idioma para o corretor. No macOS, `Some(None)` é o do sistema (nulo: o corretor
    /// escolhe); `None`: o pedido não está instalado.
    fn language(&mut self, language: &str) -> Option<Option<Retained<NSString>>> {
        if !self.ready() {
            return None;
        }
        if language.is_empty() {
            return self.system_language();
        }
        let available = &self.available;
        let name = self.languages.entry(language.to_string()).or_insert_with(|| pick_language(available, &cocoa_tag(language))).clone()?;
        Some(Some(NSString::from_str(&name)))
    }

    /// A palavra errada a partir de `start` (UTF-16), ou `None` no fim.
    fn misspelled(&self, text: &NSString, len: usize, start: usize, language: Option<&NSString>) -> Option<NSRange> {
        #[cfg(target_os = "macos")]
        // SAFETY: o corretor é válido; `wordCount` pode ser nulo (não queremos a contagem).
        let r: NSRange = unsafe {
            msg_send![self.checker, checkSpellingOfString: text, startingAt: start as isize, language: language, wrap: false, inSpellDocumentWithTag: self.tag, wordCount: std::ptr::null_mut::<isize>()]
        };
        #[cfg(target_os = "ios")]
        // SAFETY: o corretor é válido; o trecho é o texto inteiro.
        let r: NSRange = unsafe {
            msg_send![&*self.checker, rangeOfMisspelledWordInString: text, range: NSRange { location: 0, length: len }, startingAt: start as isize, wrap: false, language: language]
        };
        let _ = len;
        (r.location != NOT_FOUND && r.length > 0 && r.location >= start).then_some(r)
    }

    /// `guessesForWordRange` ou `completionsForPartialWordRange`.
    fn word_list(&self, completions: bool, range: NSRange, text: &NSString, language: Option<&NSString>) -> Vec<String> {
        #[cfg(target_os = "macos")]
        // SAFETY: o corretor é válido; o trecho está dentro do texto.
        let list: Object = unsafe {
            if completions {
                msg_send![self.checker, completionsForPartialWordRange: range, inString: text, language: language, inSpellDocumentWithTag: self.tag]
            } else {
                msg_send![self.checker, guessesForWordRange: range, inString: text, language: language, inSpellDocumentWithTag: self.tag]
            }
        };
        #[cfg(target_os = "ios")]
        // SAFETY: o corretor é válido; o trecho está dentro do texto.
        let list: Object = unsafe {
            if completions {
                msg_send![&*self.checker, completionsForPartialWordRange: range, inString: text, language: language]
            } else {
                msg_send![&*self.checker, guessesForWordRange: range, inString: text, language: language]
            }
        };
        // SAFETY: a lista (autoliberada) é lida dentro do `autoreleasepool` de quem chama.
        unsafe { strings(list, 8) }
    }
}

impl TextAssist for AppleTextAssist {
    fn check(&mut self, text: &str, language: &str) -> Vec<Misspelling> {
        let Some(lang) = self.language(language) else { return Vec::new() };
        if text.is_empty() {
            return Vec::new();
        }
        autoreleasepool(|_| {
            let table = utf16_to_byte(text);
            let len = table.len() - 1;
            let ns = NSString::from_str(text);
            let mut out = Vec::new();
            let mut start = 0;
            while start < len {
                let Some(r) = self.misspelled(&ns, len, start, lang.as_deref()) else { break };
                let end = (r.location + r.length).min(len);
                out.push(Misspelling { start: table[r.location.min(len)], end: table[end] });
                start = end;
            }
            out
        })
    }

    fn suggest(&mut self, word: &str, language: &str) -> Vec<String> {
        let Some(lang) = self.language(language) else { return Vec::new() };
        if word.is_empty() {
            return Vec::new();
        }
        autoreleasepool(|_| {
            let ns = NSString::from_str(word);
            self.word_list(false, NSRange { location: 0, length: word.encode_utf16().count() }, &ns, lang.as_deref())
        })
    }

    fn complete(&mut self, before: &str, language: &str) -> Vec<String> {
        let prefix = word_before(before);
        if prefix.chars().count() < 2 {
            return Vec::new();
        }
        let Some(lang) = self.language(language) else { return Vec::new() };
        autoreleasepool(|_| {
            // O texto antes do cursor vai junto: o corretor usa o contexto para ordenar.
            let ns = NSString::from_str(before);
            let lower = prefix.to_lowercase();
            let mut found = self.word_list(true, prefix_range(before, prefix), &ns, lang.as_deref());
            found.retain(|w| w.chars().count() > prefix.chars().count() && w.to_lowercase().starts_with(&lower));
            found.truncate(5);
            found
        })
    }

    fn add_word(&mut self, word: &str, _language: &str) {
        if word.is_empty() || !self.ready() {
            return;
        }
        autoreleasepool(|_| {
            let ns = NSString::from_str(word);
            #[cfg(target_os = "macos")]
            // SAFETY: grava no dicionário do usuário (o do sistema, vale para todos os apps).
            unsafe {
                let _: () = msg_send![self.checker, learnWord: &*ns];
            }
            #[cfg(target_os = "ios")]
            // SAFETY: grava nas palavras aprendidas do app (método de classe do UIKit).
            unsafe {
                let _: () = msg_send![class!(UITextChecker), learnWord: &*ns];
            }
        });
    }
}

#[cfg(target_os = "macos")]
impl Drop for AppleTextAssist {
    fn drop(&mut self) {
        if !self.checker.is_null() {
            // SAFETY: fecha o documento aberto no `new` (esquece as palavras ignoradas nele).
            unsafe {
                let _: () = msg_send![self.checker, closeSpellDocumentWithTag: self.tag];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_and_ranges() {
        let available: Vec<String> = ["en", "en_GB", "pt_PT", "de"].iter().map(|s| s.to_string()).collect();
        assert_eq!(pick_language(&available, &cocoa_tag("pt-BR")).as_deref(), Some("pt_PT"));
        assert_eq!(pick_language(&available, &cocoa_tag("en-GB")).as_deref(), Some("en_GB"));
        assert_eq!(pick_language(&available, &cocoa_tag("en-US")).as_deref(), Some("en"));
        assert_eq!(pick_language(&available, "fr"), None);
        let table = utf16_to_byte("pé 😀a");
        assert_eq!(table, [0, 1, 3, 4, 4, 8, 9]);
        let r = prefix_range("vou à compu", "compu");
        assert_eq!((r.location, r.length), (6, 5));
    }
}
