//! As bandeiras de países nos emojis. Uma bandeira é um par de letras especiais (🇧🇷 = B + R),
//! e a fonte de emoji do Windows não tem os desenhos: mostra as duas letras. O app escolhe o que
//! fazer ([`set_emoji_flags`]; no projeto, o `emoji_flags` do `.aylisproj`), e a escolha vale em
//! todo texto, nos três renderizadores.
//!
//! A pergunta "esta fonte tem a bandeira?" não se responde pelos caracteres (as letras existem na
//! fonte): só pelo desenho, que com a bandeira é uma figura só, mais estreita que as duas letras.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Mutex;

/// A família da fonte de bandeiras que o Aylis traz (`resources/fonts/twemojiflags`; CC BY 4.0,
/// pede o crédito).
pub const FLAG_FAMILY: &str = "Twemoji Flags";

/// De onde vêm as bandeiras de países nos emojis.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum EmojiFlags {
    /// Só a fonte do sistema: no Windows, as duas letras.
    #[default]
    System,
    /// A [`FLAG_FAMILY`], onde o sistema não tem as bandeiras.
    Embedded,
    /// Outra família (do projeto ou do sistema), em todo lugar.
    Family(String),
}

impl EmojiFlags {
    /// O nome gravado no projeto: `system`, `embedded` ou a família.
    pub fn name(&self) -> &str {
        match self {
            EmojiFlags::System => "system",
            EmojiFlags::Embedded => "embedded",
            EmojiFlags::Family(family) => family,
        }
    }

    /// O contrário de [`EmojiFlags::name`]; vazio é o do sistema.
    pub fn parse(name: &str) -> EmojiFlags {
        match name.trim() {
            "" | "system" => EmojiFlags::System,
            "embedded" => EmojiFlags::Embedded,
            family => EmojiFlags::Family(family.to_string()),
        }
    }

    pub fn is_system(&self) -> bool {
        *self == EmojiFlags::System
    }
}

static FLAGS: Mutex<EmojiFlags> = Mutex::new(EmojiFlags::System);

/// Escolhe as bandeiras do app inteiro. Vale na próxima pintura: conta como uma fonte nova
/// ([`crate::fonts::generation`]), e o texto medido e guardado é refeito.
pub fn set_emoji_flags(flags: EmojiFlags) {
    if let Ok(mut current) = FLAGS.lock() {
        if *current == flags {
            return;
        }
        *current = flags;
    }
    crate::fonts::changed();
}

/// As bandeiras que valem agora ([`set_emoji_flags`]).
pub fn emoji_flags() -> EmojiFlags {
    FLAGS.lock().map(|f| f.clone()).unwrap_or_default()
}

/// As regiões que as fontes de emoji desenham (as três do Unicode): Inglaterra, Escócia e Gales.
const REGIONS: [&str; 3] = ["gbeng", "gbsct", "gbwls"];

/// `flag` (um trecho de [`flag_sequences`]) é a bandeira de uma das [`REGIONS`]?
fn is_known_region(flag: &str) -> bool {
    REGIONS.contains(&region_letters(flag).as_str())
}

/// As letras das etiquetas (`gbeng`).
fn region_letters(flag: &str) -> String {
    flag.chars().filter_map(|c| char::from_u32((c as u32).wrapping_sub(0xE0000)).filter(char::is_ascii_lowercase)).collect()
}

/// O caractere (de uso privado) da [`FLAG_FAMILY`] com a bandeira da região `flag`, para o
/// navegador: a fonte dele se limita por faixa de caracteres, e a da 🏴 levaria a pirata junto.
pub fn region_char(flag: &str) -> Option<char> {
    let letters = region_letters(flag);
    let index = REGIONS.iter().position(|r| *r == letters)?;
    char::from_u32(0x10FF01 + index as u32)
}

/// O texto como o Direct2D o desenha com a [`FLAG_FAMILY`]: as etiquetas das regiões (que o
/// DirectWrite descarta) viram letras de bandeira, que a fonte também junta na figura. São tantos caracteres quantos eram, e
/// as posições do cursor não mudam.
pub fn drawable(text: &str) -> std::borrow::Cow<'_, str> {
    let regions: Vec<(usize, usize)> = flag_sequences(text).into_iter().filter(|&(a, b)| text[a..].starts_with('\u{1F3F4}') && is_known_region(&text[a..b])).collect();
    if regions.is_empty() {
        return text.into();
    }
    let letter = |c: char| match c as u32 {
        n @ 0xE0061..=0xE007A => char::from_u32(0x1F1E6 + n - 0xE0061).unwrap_or(c),
        _ => '\u{1F1FF}',
    };
    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    for (start, end) in regions {
        out.push_str(&text[at..start]);
        out.extend(text[start..end].chars().map(letter));
        at = end;
    }
    out.push_str(&text[at..]);
    out.into()
}

fn is_letter(c: char) -> bool {
    ('\u{1F1E6}'..='\u{1F1FF}').contains(&c)
}

/// Os trechos (em bytes) de `text` que são uma bandeira: o par de letras (🇧🇷) e a de uma região
/// (🏴 com as etiquetas: Inglaterra, Escócia, Gales). A bandeira preta sozinha e a pirata não
/// entram: toda fonte de emoji as tem.
pub fn flag_sequences(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    // Quase todo texto sai aqui: os emojis têm quatro bytes, e o primeiro é este.
    if !text.as_bytes().contains(&0xF0) {
        return out;
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let end_of = |k: usize| chars.get(k).map_or(text.len(), |&(i, _)| i);
    let mut k = 0;
    while k < chars.len() {
        let (start, c) = chars[k];
        let mut next = k + 1;
        if is_letter(c) && chars.get(k + 1).is_some_and(|&(_, c)| is_letter(c)) {
            next = k + 2;
            out.push((start, end_of(next)));
        } else if c == '\u{1F3F4}' {
            while chars.get(next).is_some_and(|&(_, c)| ('\u{E0020}'..='\u{E007E}').contains(&c)) {
                next += 1;
            }
            if next > k + 1 && chars.get(next).is_some_and(|&(_, c)| c == '\u{E007F}') {
                next += 1;
                out.push((start, end_of(next)));
            }
        }
        k = next;
    }
    out
}

/// `text` inteiro é uma bandeira?
pub fn is_flag(text: &str) -> bool {
    matches!(flag_sequences(text).as_slice(), [(0, end)] if *end == text.len())
}

/// A largura de um texto numa família (`None`: a fonte de emoji do sistema), que cada
/// renderizador mede.
pub type MeasureFlag<'a> = dyn FnMut(&str, Option<&str>) -> f32 + 'a;

/// Renderizador, família (vazia: a do sistema) e bandeira.
type AnswerKey = (&'static str, String, String);

thread_local! {
    /// As respostas de [`drawn_by`], da geração de fontes guardada junto.
    static ANSWERS: RefCell<(u64, HashMap<AnswerKey, bool>)> = RefCell::default();
}

/// A bandeira sai como uma figura só na família?
fn drawn_by(flag: &str, family: Option<&str>, engine: &'static str, measure: &mut MeasureFlag<'_>) -> bool {
    // A da região não se mede: sem o desenho sai a bandeira preta, da mesma largura. As fontes
    // que têm as de países têm as três.
    if flag.starts_with('\u{1F3F4}') && !is_known_region(flag) {
        return false;
    }
    let flag = if flag.starts_with('\u{1F3F4}') { "\u{1F1E7}\u{1F1F7}" } else { flag };
    let generation = crate::fonts::generation();
    let key = (engine, family.unwrap_or_default().to_string(), flag.to_string());
    let known = ANSWERS.with(|a| {
        let a = a.borrow();
        if a.0 == generation { a.1.get(&key).copied() } else { None }
    });
    if let Some(known) = known {
        return known;
    }
    let mut buffer = [0u8; 4];
    let letters: f32 = flag.chars().map(|c| measure(c.encode_utf8(&mut buffer), family)).sum();
    let found = letters > 0.0 && measure(flag, family) < letters * 0.8;
    ANSWERS.with(|a| {
        let mut a = a.borrow_mut();
        if a.0 != generation {
            *a = (generation, HashMap::new());
        }
        a.1.insert(key, found);
    });
    found
}

/// A família em que `flag` deve sair, pela escolha do app; `None` deixa com a do sistema (ela
/// tem a bandeira, ou a família escolhida não tem). `engine` separa as respostas de cada
/// renderizador.
pub fn flag_family(flag: &str, engine: &'static str, measure: &mut MeasureFlag<'_>) -> Option<String> {
    let family = match emoji_flags() {
        EmojiFlags::System => return None,
        // Pelo Brasil: ou o sistema tem as de países, ou não tem nenhuma.
        EmojiFlags::Embedded if drawn_by("\u{1F1E7}\u{1F1F7}", None, engine, measure) => return None,
        EmojiFlags::Embedded => FLAG_FAMILY.to_string(),
        EmojiFlags::Family(family) => family,
    };
    drawn_by(flag, Some(&family), engine, measure).then_some(family)
}

/// A fonte do sistema tem a bandeira?
pub fn system_draws(flag: &str, engine: &'static str, measure: &mut MeasureFlag<'_>) -> bool {
    drawn_by(flag, None, engine, measure)
}

/// A bandeira aparece como desenho, e não como letras? (O `EmojiPicker` esconde as que não.)
pub fn draws_flag(flag: &str, engine: &'static str, measure: &mut MeasureFlag<'_>) -> bool {
    flag_family(flag, engine, measure).is_some() || drawn_by(flag, None, engine, measure)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flags_are_pairs_of_letters_and_the_regions() {
        let england = "\u{1F3F4}\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}";
        assert_eq!(flag_sequences("sem nada"), vec![]);
        assert_eq!(flag_sequences("a \u{1F1E7}\u{1F1F7}\u{1F1EF}\u{1F1F5} b"), vec![(2, 10), (10, 18)]);
        assert_eq!(flag_sequences("\u{1F1E7} s\u{F3}"), vec![], "uma letra só");
        assert_eq!(flag_sequences("\u{1F3F4} \u{1F3F4}\u{200D}\u{2620}\u{FE0F}"), vec![], "a preta e a pirata");
        assert_eq!(flag_sequences(england), vec![(0, england.len())]);
        assert!(is_flag(england) && is_flag("\u{1F1E7}\u{1F1F7}"));
        assert!(!is_flag("\u{1F1E7}\u{1F1F7} ") && !is_flag("\u{1F600}") && !is_flag(""));
    }

    #[test]
    fn the_regions_become_letters_of_the_same_length() {
        let england = "\u{1F3F4}\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}";
        let texas = "\u{1F3F4}\u{E0075}\u{E0073}\u{E0074}\u{E0078}\u{E007F}";
        let out = drawable(&format!("a {england} b")).into_owned();
        assert_eq!(out, "a \u{1F1FF}\u{1F1EC}\u{1F1E7}\u{1F1EA}\u{1F1F3}\u{1F1EC}\u{1F1FF} b");
        assert_eq!(out.encode_utf16().count(), format!("a {england} b").encode_utf16().count());
        assert_eq!(region_char(england), Some('\u{10FF01}'));
        assert_eq!((region_char(texas), region_char("\u{1F1E7}\u{1F1F7}")), (None, None));
        for same in ["texto", "\u{1F3F4}\u{200D}\u{2620}\u{FE0F}", texas, "\u{1F1E7}\u{1F1F7}"] {
            assert_eq!(drawable(same), same);
        }
    }

    #[test]
    fn the_name_of_each_choice_comes_back() {
        for flags in [EmojiFlags::System, EmojiFlags::Embedded, EmojiFlags::Family("Noto Color Emoji".into())] {
            assert_eq!(EmojiFlags::parse(flags.name()), flags);
        }
        assert_eq!(EmojiFlags::parse(""), EmojiFlags::System);
    }
}
