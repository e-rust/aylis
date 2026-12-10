//! O caractere que a pessoa vê (o grafema): um emoji de família (`👨‍👩‍👧`, cinco `char`), uma
//! bandeira (`🇧🇷`, dois), um tom de pele (`👍🏽`) ou uma letra com acento combinado
//! (`e\u{301}`). Os campos de texto contam o cursor em `char`, mas o Backspace, o Delete, as
//! setas e o limite de caracteres andam por grafema: senão sobra meio emoji na tela.

use unicode_segmentation::UnicodeSegmentation;

/// Quantos `char` tem o último grafema de `before` (o texto antes do cursor); 0 se vazio.
pub fn len_before(before: &str) -> usize {
    before.graphemes(true).next_back().map_or(0, |g| g.chars().count())
}

/// Quantos `char` tem o primeiro grafema de `after` (o texto depois do cursor); 0 se vazio.
pub fn len_after(after: &str) -> usize {
    after.graphemes(true).next().map_or(0, |g| g.chars().count())
}

/// O começo de `text` com no máximo `max_chars` caracteres, sem cortar um grafema ao meio (o
/// limite de um campo: o emoji entra inteiro ou não entra).
pub fn take_chars(text: &str, max_chars: usize) -> &str {
    let mut count = 0;
    let mut end = 0;
    for g in text.graphemes(true) {
        let n = g.chars().count();
        if count + n > max_chars {
            break;
        }
        count += n;
        end += g.len();
    }
    &text[..end]
}

/// O índice (em `char`) do grafema anterior a `caret` em `text`.
pub fn prev(text: &str, caret: usize) -> usize {
    let at = text.char_indices().nth(caret).map_or(text.len(), |(b, _)| b);
    caret - len_before(&text[..at])
}

/// O índice (em `char`) do próximo grafema depois de `caret` em `text`.
pub fn next(text: &str, caret: usize) -> usize {
    let at = text.char_indices().nth(caret).map_or(text.len(), |(b, _)| b);
    caret + len_after(&text[at..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emoji_flags_and_combining_marks_are_one_step() {
        assert_eq!(prev("a👨‍👩‍👧", 6), 1);
        assert_eq!(prev("x🇧🇷", 3), 1);
        assert_eq!(prev("x👍🏽", 3), 1);
        assert_eq!(prev("e\u{301}", 2), 0);
        assert_eq!(next("e\u{301}x", 0), 2);
        assert_eq!(take_chars("ab👍🏽", 3), "ab");
        assert_eq!(take_chars("ab👍🏽", 4), "ab👍🏽");
    }
}
