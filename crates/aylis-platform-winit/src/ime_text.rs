//! Android: o texto e a seleção do campo com foco para o teclado do sistema. O teclado consulta
//! uma cópia do texto (a `Connection` da `AylisActivity`) para sugerir, corrigir e trocar palavras;
//! ela acompanha o que ele mesmo escreve, e o que o Aylis muda por conta própria (Shift+setas,
//! Ctrl+A, o toque, o app) vai por aqui.

/// Quantos caracteres antes e depois da seleção vão ao teclado: o bastante para as sugestões, sem
/// mandar um texto enorme a cada movimento do cursor.
const AROUND: usize = 1000;

/// O trecho do texto em volta da seleção (`start` e `len` em caracteres) e a seleção nele, em
/// unidades UTF-16, as do Java.
pub(crate) fn window(text: &str, start: usize, len: usize) -> (String, i32, i32) {
    let from = first(start);
    let (mut out, mut a, mut b, mut units) = (String::new(), None, None, 0i32);
    for (i, c) in text.chars().enumerate().skip(from).take(start - from + len + AROUND) {
        if i == start {
            a = Some(units);
        }
        if i == start + len {
            b = Some(units);
        }
        out.push(c);
        units += c.len_utf16() as i32;
    }
    (out, a.unwrap_or(units), b.unwrap_or(units))
}

/// Onde o trecho começa no texto do campo (em caracteres), com a seleção em `start`.
pub(crate) fn first(start: usize) -> usize {
    start.saturating_sub(AROUND)
}

/// A seleção que o teclado pediu (`a` e `b` em UTF-16, no trecho que começa em `from`), em
/// caracteres do texto do campo: o começo e o tamanho.
pub(crate) fn selection(text: &str, from: usize, a: i32, b: i32) -> (usize, usize) {
    let (a, b) = (a.min(b).max(0), a.max(b).max(0));
    let chars = |units: i32| {
        let mut left = units;
        text.chars().skip(from).take_while(|c| {
            left -= c.len_utf16() as i32;
            left >= 0
        }).count()
    };
    let (start, end) = (from + chars(a), from + chars(b));
    (start, end - start)
}

/// O que o teclado já sabe do campo: quem é, onde a seleção começa e o tamanho dela.
#[cfg(target_os = "android")]
pub(crate) type Known = Option<(aylis_core::ComponentId, usize, usize)>;

/// Depois de uma edição do próprio teclado, o que ele sabe: acompanhou a edição se antes dela
/// estava em dia; senão, segue atrasado, e a seleção vai a ele.
pub(crate) fn after_edit<T: PartialEq>(known: Option<T>, before: Option<T>, after: Option<T>) -> Option<T> {
    if known == before { after } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_selection_goes_in_java_units() {
        assert_eq!(window("olá mundo", 4, 5), ("olá mundo".into(), 4, 9));
        assert_eq!(window("a😀b", 2, 1), ("a😀b".into(), 3, 4), "o emoji são duas unidades");
        assert_eq!(window("", 0, 0), (String::new(), 0, 0));
        assert_eq!(window("abc", 3, 0), ("abc".into(), 3, 3), "o cursor no fim");
    }

    #[test]
    fn the_keyboards_selection_lands_on_the_same_text() {
        assert_eq!(selection("a😀b", 0, 1, 3), (1, 1));
        assert_eq!(selection("olá mundo", 0, 9, 4), (4, 5), "de trás para a frente");
        assert_eq!(selection("abc", 0, 0, 99), (0, 3));
        let text = "x".repeat(5000);
        let (_, a, b) = window(&text, 3000, 4);
        assert_eq!(selection(&text, first(3000), a, b), (3000, 4));
    }

    #[test]
    fn a_huge_text_goes_only_around_the_selection() {
        let text = "é".repeat(50_000);
        let (part, a, b) = window(&text, 30_000, 2);
        assert_eq!((part.chars().count(), a, b), (2002, 1000, 1002));
    }

    #[test]
    fn the_keyboard_follows_its_own_edits_only_when_up_to_date() {
        let at = |n: usize| Some((1, n, 0));
        assert_eq!(after_edit(at(3), at(3), at(4)), at(4));
        assert_eq!(after_edit(at(3), at(0), at(1)), None, "o cursor mudou antes da edição");
    }
}
