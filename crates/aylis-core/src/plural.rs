//! As regras de plural de cada idioma (as do CLDR, o banco de dados de idiomas do Unicode).
//!
//! "1 arquivo, 2 arquivos" não vale para todos: o russo tem três formas para os inteiros
//! (1 файл, 2 файла, 5 файлов), o árabe seis, o japonês e o chinês uma só. A tradução de um
//! texto com quantidade traz uma forma por categoria (`one`, `few`, `many`, `other`...), e a
//! regra do idioma diz qual vale para o número.

/// Uma categoria de plural do CLDR. Todo idioma tem `Other`; as outras dependem dele.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluralCategory {
    Zero,
    One,
    Two,
    Few,
    Many,
    Other,
}

impl PluralCategory {
    pub const ALL: [PluralCategory; 6] = [Self::Zero, Self::One, Self::Two, Self::Few, Self::Many, Self::Other];

    /// O nome no arquivo de traduções (`zero`, `one`, `two`, `few`, `many`, `other`).
    pub fn name(self) -> &'static str {
        match self {
            Self::Zero => "zero",
            Self::One => "one",
            Self::Two => "two",
            Self::Few => "few",
            Self::Many => "many",
            Self::Other => "other",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.name() == name)
    }
}

/// Um número que conta alguma coisa (`tr_plural`): os inteiros e os de ponto flutuante.
pub trait Count: Copy {
    fn count_value(self) -> f64;
}

macro_rules! count_as_f64 {
    ($($t:ty),*) => {$(
        impl Count for $t {
            fn count_value(self) -> f64 {
                self as f64
            }
        }
    )*};
}
count_as_f64!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64);

/// Os operandos do CLDR: `i` (a parte inteira), `v` (quantos dígitos depois da vírgula) e `f`
/// (esses dígitos, como inteiro). "1.50" teria v = 2; aqui o número vem sem os zeros do fim.
struct Operands {
    n: f64,
    i: u64,
    v: usize,
    f: u64,
}

fn operands(count: f64) -> Operands {
    let n = count.abs();
    if !n.is_finite() {
        return Operands { n, i: 0, v: 0, f: 0 };
    }
    let text = format!("{n}");
    let (int, frac) = text.split_once('.').unwrap_or((&text, ""));
    Operands { n, i: int.parse().unwrap_or(u64::MAX), v: frac.len(), f: frac.parse().unwrap_or(0) }
}

/// A língua de uma etiqueta (`pt-BR` → `pt`, `zh_Hans` → `zh`), em minúsculas.
fn base_language(language: &str) -> String {
    language.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase()
}

/// O português de Portugal conta como o italiano (`0 ficheiros`); o do Brasil, como o
/// francês (`0 arquivo`, pela regra do CLDR).
fn is_portugal(language: &str) -> bool {
    let lower = language.to_ascii_lowercase().replace('_', "-");
    lower == "pt-pt" || lower.starts_with("pt-pt-")
}

/// A categoria de `count` em `language` (`pt-BR`, `ru`, `ar`...). Um idioma que a tabela não
/// conhece usa a regra do inglês (`one` só para 1).
pub fn plural_category(language: &str, count: f64) -> PluralCategory {
    use PluralCategory::*;
    let o = operands(count);
    let (i, v) = (o.i, o.v);
    // "1 000 000 de fichiers": o milhão redondo tem forma própria no francês, no espanhol, no
    // italiano e no português.
    let million = v == 0 && i != 0 && i % 1_000_000 == 0;
    match base_language(language).as_str() {
        // Uma forma só.
        "ja" | "zh" | "ko" | "id" | "ms" | "th" | "vi" | "lo" | "km" | "my" | "yue" | "jv" | "su" => Other,
        "pt" if is_portugal(language) => {
            if i == 1 && v == 0 {
                One
            } else if million {
                Many
            } else {
                Other
            }
        }
        "pt" | "fr" => {
            if i <= 1 {
                One
            } else if million {
                Many
            } else {
                Other
            }
        }
        "es" => {
            if o.n == 1.0 {
                One
            } else if million {
                Many
            } else {
                Other
            }
        }
        "it" | "ca" => {
            if i == 1 && v == 0 {
                One
            } else if million {
                Many
            } else {
                Other
            }
        }
        "ru" | "uk" | "be" => {
            if v != 0 {
                Other
            } else if i % 10 == 1 && i % 100 != 11 {
                One
            } else if (2..=4).contains(&(i % 10)) && !(12..=14).contains(&(i % 100)) {
                Few
            } else {
                Many
            }
        }
        "pl" => {
            if v != 0 {
                Other
            } else if i == 1 {
                One
            } else if (2..=4).contains(&(i % 10)) && !(12..=14).contains(&(i % 100)) {
                Few
            } else {
                Many
            }
        }
        "cs" | "sk" => {
            if v != 0 {
                Many
            } else if i == 1 {
                One
            } else if (2..=4).contains(&i) {
                Few
            } else {
                Other
            }
        }
        "hi" | "bn" | "gu" | "kn" | "fa" | "am" | "zu" | "as" => {
            if i == 0 || o.n == 1.0 {
                One
            } else {
                Other
            }
        }
        "ar" => {
            if v != 0 {
                Other
            } else if i == 0 {
                Zero
            } else if i == 1 {
                One
            } else if i == 2 {
                Two
            } else if (3..=10).contains(&(i % 100)) {
                Few
            } else if (11..=99).contains(&(i % 100)) {
                Many
            } else {
                Other
            }
        }
        "he" => {
            if (i == 1 && v == 0) || (i == 0 && v != 0) {
                One
            } else if i == 2 && v == 0 {
                Two
            } else {
                Other
            }
        }
        // `one` para qualquer número que é exatamente 1 (1 e 1.0), não para 1.5.
        "tr" | "el" | "hu" | "bg" | "az" | "ka" | "kk" | "uz" | "sq" | "ta" | "te" | "ml" | "mn" | "ne" | "ur" if o.n == 1.0 => One,
        "tr" | "el" | "hu" | "bg" | "az" | "ka" | "kk" | "uz" | "sq" | "ta" | "te" | "ml" | "mn" | "ne" | "ur" => Other,
        "da" => {
            if o.n == 1.0 || (o.f != 0 && i <= 1) {
                One
            } else {
                Other
            }
        }
        // O inglês, o alemão, o holandês, os escandinavos... e quem não está na tabela.
        _ => {
            if i == 1 && v == 0 {
                One
            } else {
                Other
            }
        }
    }
}

/// As categorias que o idioma usa, na ordem do CLDR (as formas que a tradução deve trazer).
pub fn plural_categories(language: &str) -> Vec<PluralCategory> {
    // As que aparecem nos números de amostra: inteiros de 0 a 200, o milhão e uma fração.
    let mut samples: Vec<f64> = (0..=200).map(f64::from).collect();
    samples.extend([1_000_000.0, 1.5]);
    let mut out: Vec<PluralCategory> = Vec::new();
    for n in samples {
        let c = plural_category(language, n);
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out.sort();
    out
}
