//! Disposição de texto em linhas: quebra automática e reticências ("…"), iguais em todos
//! os renderizadores (Skia, navegador).

/// O que fazer quando o texto não cabe na largura.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Trimming {
    /// Não corta: o texto passa da borda (e o controle recorta).
    None,
    /// Corta no caractere e põe "…".
    #[default]
    Character,
    /// Corta na palavra inteira e põe "…".
    Word,
}

impl crate::prop::PropEnum for Trimming {
    const NAMES: &'static [&'static str] = &["none", "character", "word"];

    fn from_index(index: usize) -> Option<Self> {
        [Trimming::None, Trimming::Character, Trimming::Word].get(index).copied()
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// Maiúsculas ou minúsculas na hora de desenhar (o `text-transform` do CSS): o texto
/// guardado não muda.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextCase {
    #[default]
    None,
    Upper,
    Lower,
}

impl TextCase {
    pub fn apply(self, text: &str) -> String {
        match self {
            TextCase::None => text.to_string(),
            TextCase::Upper => text.to_uppercase(),
            TextCase::Lower => text.to_lowercase(),
        }
    }
}

impl crate::prop::PropEnum for TextCase {
    const NAMES: &'static [&'static str] = &["none", "upper", "lower"];

    fn from_index(index: usize) -> Option<Self> {
        [TextCase::None, TextCase::Upper, TextCase::Lower].get(index).copied()
    }

    fn index(self) -> usize {
        self as usize
    }
}

const ELLIPSIS: &str = "…";

/// Corta `text` para caber em `width` com "…" no fim (por caractere ou por palavra).
/// Sem corte (`Trimming::None`) ou se já couber, devolve igual.
pub fn trim_line(text: &str, width: f32, trimming: Trimming, measure: &mut dyn FnMut(&str) -> f32) -> String {
    if trimming == Trimming::None || measure(text) <= width {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    if trimming == Trimming::Word {
        // O maior número de palavras inteiras que cabe junto com "…".
        let mut best: Option<String> = None;
        let mut end = 0;
        while end < chars.len() {
            // fim da próxima palavra
            while end < chars.len() && chars[end].is_whitespace() {
                end += 1;
            }
            while end < chars.len() && !chars[end].is_whitespace() {
                end += 1;
            }
            let candidate: String = chars[..end].iter().collect::<String>().trim_end().to_string() + ELLIPSIS;
            if measure(&candidate) <= width {
                best = Some(candidate);
            } else {
                break;
            }
        }
        if let Some(b) = best {
            return b;
        }
        // Nem a primeira palavra cabe: corta no caractere.
    }
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let candidate = chars[..mid].iter().collect::<String>() + ELLIPSIS;
        if measure(&candidate) <= width { lo = mid } else { hi = mid - 1 }
    }
    chars[..lo].iter().collect::<String>().trim_end().to_string() + ELLIPSIS
}

/// Escrita sem espaço entre as palavras (os ideogramas chineses e japoneses, o kana, a
/// pontuação de largura cheia): a linha pode quebrar entre dois caracteres dela.
pub fn breaks_anywhere(c: char) -> bool {
    matches!(c as u32,
        0x3000..=0x303F // símbolos e pontuação CJK
        | 0x3040..=0x30FF // hiragana e katakana
        | 0x31F0..=0x31FF // katakana (extensão)
        | 0x3400..=0x4DBF // ideogramas (extensão A)
        | 0x4E00..=0x9FFF // ideogramas
        | 0xF900..=0xFAFF // ideogramas de compatibilidade
        | 0xFF00..=0xFFEF // formas de largura cheia e meia
        | 0x20000..=0x3FFFF) // ideogramas (extensões B em diante)
}

/// O que não começa linha (o kinsoku japonês e o fechamento do chinês): a pontuação que fecha,
/// o kana pequeno e a marca de som longo.
pub fn no_line_start(c: char) -> bool {
    "、。，．・：；！？）］｝〕〉》」』】〙〗〟’”ーぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶㇰㇱㇲㇳㇴㇵㇶㇷㇸㇹㇺㇻㇼㇽㇾㇿゝゞヽヾ々〻‐゠–〜～,.!?:;)]}%".contains(c)
}

/// O que não termina linha: a pontuação que abre.
pub fn no_line_end(c: char) -> bool {
    "（［｛〔〈《「『【〘〖〝‘“([{".contains(c)
}

/// Um espaço onde a linha pode quebrar: os espaços menos os que não quebram (U+00A0, U+2007,
/// U+202F e U+2060), que seguram as palavras juntas e o recuo no começo da linha (a 0.18.0
/// quebrava em qualquer `is_whitespace`, e o recuo feito com U+00A0 sumia).
pub fn breaking_space(c: char) -> bool {
    c.is_whitespace() && !matches!(c, '\u{A0}' | '\u{2007}' | '\u{202F}' | '\u{2060}')
}

/// Dá para quebrar a linha antes de `chars[i]`? Depois de um espaço e, na escrita sem espaços
/// ([`breaks_anywhere`]), entre dois caracteres, menos antes do que não começa linha e depois
/// do que não termina.
pub fn break_before(chars: &[char], i: usize) -> bool {
    if i == 0 || i >= chars.len() {
        return false;
    }
    let (a, b) = (chars[i - 1], chars[i]);
    if breaking_space(b) {
        return false;
    }
    if breaking_space(a) {
        return true;
    }
    (breaks_anywhere(a) || breaks_anywhere(b)) && !no_line_start(b) && !no_line_end(a)
}

/// Divide `text` nos pontos onde a linha pode quebrar ([`break_before`]); os espaços ficam no
/// fim do pedaço de antes. Juntos, os pedaços são o texto.
pub fn break_pieces(text: &str) -> Vec<&str> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let only: Vec<char> = chars.iter().map(|(_, c)| *c).collect();
    let mut pieces = Vec::new();
    let mut from = 0;
    for i in 1..only.len() {
        if break_before(&only, i) {
            pieces.push(&text[from..chars[i].0]);
            from = chars[i].0;
        }
    }
    if from < text.len() {
        pieces.push(&text[from..]);
    }
    pieces
}

/// Quebra uma linha (sem `\n`) em pedaços que cabem em `width`: onde a linha pode quebrar
/// ([`break_before`]: nos espaços e entre os ideogramas) e, se uma palavra sozinha não couber,
/// no caractere. Devolve as posições (em caracteres) de início e fim de cada pedaço; o espaço
/// da quebra fica no fim do pedaço de cima.
pub fn wrap_ranges(line: &str, width: f32, measure: &mut dyn FnMut(&str) -> f32) -> Vec<(usize, usize)> {
    let chars: Vec<char> = line.chars().collect();
    let text = |a: usize, b: usize| chars[a..b].iter().collect::<String>();
    let mut out = Vec::new();
    let mut start = 0;
    if chars.is_empty() {
        return vec![(0, 0)];
    }
    while start < chars.len() {
        // Avança de ponto de quebra em ponto de quebra enquanto couber.
        let mut fits_end = start;
        let mut next = start;
        while next < chars.len() {
            next += 1;
            while next < chars.len() && !break_before(&chars, next) {
                next += 1;
            }
            if measure(text(start, next).trim_end()) <= width {
                fits_end = next;
            } else {
                break;
            }
        }
        if fits_end == start {
            // Uma palavra maior que a largura: corta no caractere (pelo menos um).
            let (mut lo, mut hi) = (start + 1, chars.len());
            while lo < hi {
                let mid = (lo + hi).div_ceil(2);
                if measure(&text(start, mid)) <= width { lo = mid } else { hi = mid - 1 }
            }
            fits_end = lo.max(start + 1);
        } else {
            // Os espaços depois da última palavra ficam nesta linha.
            while fits_end < chars.len() && breaking_space(chars[fits_end]) {
                fits_end += 1;
            }
        }
        out.push((start, fits_end));
        start = fits_end;
    }
    out
}

/// As linhas a desenhar de `text` numa área de `width` × até `max_lines` linhas:
/// respeita `\n`, quebra com `wrap` e corta com "…" o que não couber (com `trimming`).
pub fn layout_lines(
    text: &str,
    width: f32,
    max_lines: usize,
    wrap: bool,
    trimming: Trimming,
    measure: &mut dyn FnMut(&str) -> f32,
) -> Vec<String> {
    layout_lines_marked(text, width, max_lines, wrap, trimming, measure).into_iter().map(|(line, _)| line).collect()
}

/// Como [`layout_lines`], dizendo também se cada linha fecha um parágrafo (vem antes de
/// um `\n`, é a última do texto ou terminou em "…"): o justificado deixa essas à esquerda.
pub fn layout_lines_marked(
    text: &str,
    width: f32,
    max_lines: usize,
    wrap: bool,
    trimming: Trimming,
    measure: &mut dyn FnMut(&str) -> f32,
) -> Vec<(String, bool)> {
    let max_lines = max_lines.max(1);
    let mut lines: Vec<(String, bool)> = Vec::new();
    let mut more = false;
    'outer: for line in text.split('\n') {
        let pieces: Vec<String> = if wrap {
            let chars: Vec<char> = line.chars().collect();
            wrap_ranges(line, width, measure).into_iter().map(|(a, b)| chars[a..b].iter().collect::<String>().trim_end().to_string()).collect()
        } else {
            vec![line.to_string()]
        };
        let count = pieces.len();
        for (i, piece) in pieces.into_iter().enumerate() {
            if lines.len() == max_lines {
                more = true;
                break 'outer;
            }
            lines.push((piece, i + 1 == count));
        }
    }
    if !wrap {
        for (l, _) in &mut lines {
            *l = trim_line(l, width, trimming, measure);
        }
    }
    // Sobrou texto além da última linha: ela termina em "…".
    if more && trimming != Trimming::None {
        if let Some((last, end)) = lines.last_mut() {
            *end = true;
            let base = last.trim_end().to_string();
            let mut candidate = base.clone() + ELLIPSIS;
            if measure(&candidate) > width {
                candidate = trim_line(&(base + "  "), width, trimming, measure);
                if !candidate.ends_with(ELLIPSIS) {
                    candidate.push_str(ELLIPSIS);
                }
            }
            *last = candidate;
        }
    }
    lines
}

/// Uma linha justificada: as palavras e o `x` de cada uma (a partir da esquerda), com o
/// espaço que sobra em `width` dividido entre elas. `None` quando a linha fica como está
/// (à esquerda): uma palavra só ou mais larga que a área. Os espaços do começo (o recuo)
/// ficam antes da primeira palavra.
pub fn justify_line(line: &str, width: f32, measure: &mut dyn FnMut(&str) -> f32) -> Option<Vec<(f32, String)>> {
    let body = line.trim_end();
    let indent_len = body.len() - body.trim_start().len();
    let indent = if indent_len > 0 { measure(&body[..indent_len]) } else { 0.0 };
    let words: Vec<&str> = body.split_whitespace().collect();
    if words.len() < 2 {
        return None;
    }
    let widths: Vec<f32> = words.iter().map(|w| measure(w)).collect();
    let free = width - indent - widths.iter().sum::<f32>();
    if free <= 0.0 {
        return None;
    }
    let gap = free / (words.len() - 1) as f32;
    let mut x = indent;
    let mut out = Vec::with_capacity(words.len());
    for (word, w) in words.into_iter().zip(widths) {
        out.push((x, word.to_string()));
        x += w + gap;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cada caractere mede 1.
    fn m(s: &str) -> f32 {
        s.chars().count() as f32
    }

    #[test]
    fn trims_by_character_and_by_word() {
        assert_eq!(trim_line("abc", 5.0, Trimming::Character, &mut m), "abc");
        assert_eq!(trim_line("abcdefgh", 5.0, Trimming::Character, &mut m), "abcd…");
        assert_eq!(trim_line("um dois tres", 9.0, Trimming::Word, &mut m), "um dois…");
        assert_eq!(trim_line("um dois tres", 9.0, Trimming::Character, &mut m), "um dois…");
        // nem a primeira palavra cabe: volta para o caractere
        assert_eq!(trim_line("paralelepipedo", 6.0, Trimming::Word, &mut m), "paral…");
        assert_eq!(trim_line("abcdefgh", 5.0, Trimming::None, &mut m), "abcdefgh");
    }

    #[test]
    fn wraps_at_spaces_and_inside_long_words() {
        assert_eq!(wrap_ranges("", 5.0, &mut m), [(0, 0)]);
        assert_eq!(wrap_ranges("aa bb cc", 5.0, &mut m), [(0, 6), (6, 8)]);
        assert_eq!(wrap_ranges("abcdefgh", 3.0, &mut m), [(0, 3), (3, 6), (6, 8)]);
    }

    /// O japonês e o chinês quebram entre os caracteres (sem esperar um espaço), mas a linha
    /// não começa com "、" nem com o kana pequeno, e não termina com "「".
    #[test]
    fn cjk_wraps_between_characters_but_keeps_the_punctuation_attached() {
        let lines = layout_lines("フォームとイベント、配置", 4.0, 10, true, Trimming::None, &mut m);
        assert_eq!(lines, ["フォーム", "とイベン", "ト、配置"]);
        // "、" e "っ" vão com o caractere de antes; "「" com o de depois.
        assert_eq!(layout_lines("あいう、えお", 3.0, 10, true, Trimming::None, &mut m), ["あい", "う、え", "お"]);
        assert_eq!(layout_lines("ちょっと", 3.0, 10, true, Trimming::None, &mut m), ["ちょっ", "と"]);
        assert_eq!(layout_lines("あい「うえ」", 3.0, 10, true, Trimming::None, &mut m), ["あい", "「う", "え」"]);
        // No meio do texto latino, nada muda; entre o latino e o ideograma, pode quebrar.
        assert_eq!(break_pieces("Aylis は Rust の"), ["Aylis ", "は ", "Rust ", "の"]);
        assert_eq!(break_pieces("配置(Align)、テーマ"), ["配", "置", "(Align)、", "テー", "マ"]);
    }

    /// O espaço que não quebra (U+00A0, U+2007, U+202F) segura o que está dos dois lados: o
    /// recuo no começo da linha fica com a palavra, e "10 km" não se separa.
    #[test]
    fn the_no_break_space_is_not_a_break_point() {
        assert_eq!(break_pieces("\u{A0}\u{A0}recuado"), ["\u{A0}\u{A0}recuado"]);
        assert_eq!(break_pieces("a 10\u{202F}km b"), ["a ", "10\u{202F}km ", "b"]);
        assert_eq!(break_pieces("1\u{2007}000"), ["1\u{2007}000"]);
        assert_eq!(layout_lines("aa 10\u{A0}km", 4.0, 10, true, Trimming::None, &mut m), ["aa", "10\u{A0}k", "m"]);
    }

    #[test]
    fn lays_out_lines_with_ellipsis_on_the_last_one() {
        let lines = layout_lines("aa bb cc dd\nee", 5.0, 2, true, Trimming::Character, &mut m);
        assert_eq!(lines, ["aa bb", "cc d…"]);
        let lines = layout_lines("aa bb cc dd", 5.0, 2, false, Trimming::Word, &mut m);
        assert_eq!(lines, ["aa…"]);
        let lines = layout_lines("x\ny\nz", 5.0, 2, false, Trimming::None, &mut m);
        assert_eq!(lines, ["x", "y"]);
    }

    #[test]
    fn justifies_lines_except_the_last_of_each_paragraph() {
        let lines = layout_lines_marked("aa b cc dd\nee", 6.0, 10, true, Trimming::None, &mut m);
        assert_eq!(lines, [("aa b".to_string(), false), ("cc dd".to_string(), true), ("ee".to_string(), true)]);
        // "aa b" em 6: sobram 3, divididos no único espaço.
        let words = justify_line("aa b", 6.0, &mut m).unwrap();
        assert_eq!(words, [(0.0, "aa".to_string()), (5.0, "b".to_string())]);
        // Três palavras: o que sobra vai em partes iguais; o recuo fica.
        let words = justify_line("  a b c", 9.0, &mut m).unwrap();
        assert_eq!(words, [(2.0, "a".to_string()), (5.0, "b".to_string()), (8.0, "c".to_string())]);
        assert!(justify_line("palavra", 20.0, &mut m).is_none(), "uma palavra só fica à esquerda");
        assert!(justify_line("aa bb", 3.0, &mut m).is_none(), "não cabe: fica como está");
    }
}

/// O texto para comparar numa busca, sem acento e sem maiúscula: "São Paulo" vira
/// "sao paulo", e a busca por "sao" acha "São" (o filtro do `ComboBox`, a `CommandPalette`; para o app,
/// `aylis::text::fold`; nas expressões do `aylis-data`, `fold()`).
///
/// O que cobre: as minúsculas de qualquer escrita (o `to_lowercase` do Unicode) e os acentos
/// das letras latinas do português, do espanhol, do francês, do alemão e do italiano (agudo,
/// grave, circunflexo, til, trema, cedilha; `ñ` vira `n`, `ý`/`ÿ` viram `y`). Não troca letras
/// (`ß`, `æ`, `œ` e `ø` ficam como estão), não mexe em espaços nem em pontuação e não
/// decompõe o Unicode em geral: um acento de outra escrita continua no texto. Compare sempre
/// os dois lados dobrados (`fold(item).contains(&fold(busca))`).
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ý' | 'ÿ' => 'y',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

mod case_fold;

/// O caractere para comparar sem diferenciar maiúsculas, um por um, igual ao `regex` no
/// `case_insensitive` (a dobra simples de caixa do Unicode): dois caracteres são iguais sem
/// caixa quando `fold_char(a) == fold_char(b)`. Diferente do `to_lowercase`, não muda o
/// tamanho do texto (o `İ` continua um caractere só) e junta o que o minúsculo separa: o `ſ`
/// e o `S`, o `ς` e o `Σ`, o `ϑ` e o `Θ`, o `K` do Kelvin e o `k`. O localizar do `Memo`
/// compara assim no texto exato, e acha as mesmas posições que a expressão regular.
///
/// O resultado é o representante da classe (no ASCII, o minúsculo); não serve para mostrar.
pub fn fold_char(c: char) -> char {
    if c.is_ascii() {
        return c.to_ascii_lowercase();
    }
    match case_fold::FOLDS.binary_search_by_key(&c, |&(from, _)| from) {
        Ok(i) => case_fold::FOLDS[i].1,
        Err(_) => c,
    }
}

#[cfg(test)]
mod fold_char_tests {
    use super::fold_char;

    /// A tabela em ordem (a busca binária depende disso) e o representante é ponto fixo.
    #[test]
    fn the_fold_table_is_sorted_and_stable() {
        assert!(super::case_fold::FOLDS.windows(2).all(|w| w[0].0 < w[1].0));
        for &(from, to) in super::case_fold::FOLDS {
            assert_ne!(from, to);
            assert_eq!(fold_char(to), to, "{from:?} -> {to:?}");
        }
    }

    #[test]
    fn letters_fold_like_the_regex() {
        assert_eq!(fold_char('A'), 'a');
        assert_eq!(fold_char('Á'), 'á');
        assert_eq!(fold_char('\u{212A}'), 'k', "o K do Kelvin");
        assert_eq!(fold_char('ſ'), fold_char('S'));
        assert_eq!(fold_char('ς'), fold_char('Σ'));
        assert_eq!(fold_char('ϑ'), fold_char('Θ'));
        assert_eq!(fold_char('ẞ'), fold_char('ß'));
        assert_eq!(fold_char('İ'), 'İ', "sem dobra simples: fica");
        assert_eq!(fold_char('1'), '1');
        assert_eq!(fold_char('中'), '中');
    }
}
