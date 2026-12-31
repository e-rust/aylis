//! O texto da direita para a esquerda (hebraico, árabe) numa linha: onde fica cada caractere que
//! a pessoa vê, para o cursor, o clique e a seleção dos campos de texto.
//!
//! Os renderizadores desenham a linha com a ordem visual certa (o parágrafo começa sempre da
//! esquerda, como no `draw_text`). Aqui o serviço de texto da plataforma diz a caixa de cada
//! caractere ([`TextService::grapheme_boxes`](crate::TextService::grapheme_boxes)) e a
//! [`BidiLine`] responde o resto. O texto só da esquerda para a direita não passa por aqui: o
//! [`has_rtl`] só olha os caracteres, sem medir nada, e o campo segue pela largura do começo da
//! linha.

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use unicode_segmentation::UnicodeSegmentation;

use crate::canvas::TextStyle;
use crate::ui::Ui;

/// Acima de quantos bytes a linha não é mais perguntada ao serviço de texto (cada caractere é uma
/// consulta): o cursor conta da esquerda, como no texto comum.
const MAX_LINE: usize = 8192;

/// Quantas linhas ficam guardadas antes de esvaziar.
const MAX_CACHED: usize = 512;

/// A faixa que um caractere ocupa na linha, a partir da esquerda do texto.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CharBox {
    pub left: f32,
    pub right: f32,
    /// Está num trecho da direita para a esquerda: o caractere começa no lado direito da caixa.
    pub rtl: bool,
}

impl CharBox {
    /// A caixa sem largura de um caractere sem desenho, na ponta em que o anterior (`last`) termina.
    pub fn after(last: Option<&CharBox>) -> Self {
        last.map_or(Self::default(), |b| {
            let x = if b.rtl { b.left } else { b.right };
            Self { left: x, right: x, rtl: b.rtl }
        })
    }
}

/// `c` muda a ordem visual da linha: uma letra das escritas da direita para a esquerda ou uma
/// marca de direção.
pub fn is_rtl_char(c: char) -> bool {
    matches!(c as u32,
        0x0590..=0x08FF | 0x200F | 0x202B | 0x202E | 0x2067 | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFE | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF)
}

/// O texto tem algum trecho da direita para a esquerda? Barato: o texto ASCII é decidido pelos
/// bytes.
pub fn has_rtl(text: &str) -> bool {
    !text.is_ascii() && text.chars().any(is_rtl_char)
}

/// Um caractere que a pessoa vê, na ordem do texto.
#[derive(Clone, Copy, Debug)]
struct Cluster {
    start: usize,
    end: usize,
    at: CharBox,
}

/// Para onde uma seta leva o cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Outro lugar da mesma linha.
    To(usize),
    /// Passou da ponta da linha por onde o texto começa.
    Before,
    /// Passou da ponta da linha por onde o texto continua.
    After,
}

/// Uma linha com texto da direita para a esquerda. Os índices são em caracteres (`char`), a
/// partir do começo da linha, e os x, a partir da esquerda do texto.
#[derive(Clone, Debug)]
pub struct BidiLine {
    /// Na ordem do texto, sem buraco: um começa onde o outro termina.
    clusters: Vec<Cluster>,
    /// Os índices de `clusters` da esquerda para a direita.
    visual: Vec<usize>,
    /// O lugar de cada um em `visual`.
    place: Vec<usize>,
}

impl BidiLine {
    /// A linha com os trechos `ranges` (em caracteres, na ordem do texto) nas caixas `boxes`.
    /// Caracteres vizinhos na mesma caixa (a ligadura do lam com o alef) a dividem em partes
    /// iguais, como nos editores: o cursor para entre eles. `None` sem nenhum trecho.
    pub fn new(ranges: &[Range<usize>], boxes: &[CharBox]) -> Option<Self> {
        if ranges.is_empty() || ranges.len() != boxes.len() {
            return None;
        }
        let mut clusters: Vec<Cluster> = ranges.iter().zip(boxes).map(|(r, b)| Cluster { start: r.start, end: r.end, at: *b }).collect();
        let mut i = 0;
        while i < clusters.len() {
            let whole = clusters[i].at;
            let mut j = i + 1;
            while j < clusters.len() && clusters[j].at == whole {
                j += 1;
            }
            if j - i > 1 && whole.right > whole.left {
                let part = (whole.right - whole.left) / (j - i) as f32;
                for (k, c) in clusters[i..j].iter_mut().enumerate() {
                    let left = if whole.rtl { whole.right - part * (k + 1) as f32 } else { whole.left + part * k as f32 };
                    c.at = CharBox { left, right: left + part, rtl: whole.rtl };
                }
            }
            i = j;
        }
        let mut visual: Vec<usize> = (0..clusters.len()).collect();
        // Pelo meio da caixa; sem largura (uma marca), na ordem em que o trecho corre.
        visual.sort_by(|&a, &b| {
            let (x, y) = (clusters[a].at, clusters[b].at);
            let order = (x.left + x.right).total_cmp(&(y.left + y.right));
            order.then(if x.rtl && y.rtl { b.cmp(&a) } else { a.cmp(&b) })
        });
        let mut place = vec![0; visual.len()];
        for (at, &c) in visual.iter().enumerate() {
            place[c] = at;
        }
        Some(Self { clusters, visual, place })
    }

    /// Os caracteres vistos, na ordem do texto: a faixa (em `char`) e a caixa de cada um.
    pub fn boxes(&self) -> impl Iterator<Item = (Range<usize>, CharBox)> + '_ {
        self.clusters.iter().map(|c| (c.start..c.end, c.at))
    }

    /// O trecho que contém o caractere `index` (no fim da linha, `None`).
    fn cluster_of(&self, index: usize) -> Option<usize> {
        let i = self.clusters.partition_point(|c| c.end <= index);
        (i < self.clusters.len()).then_some(i)
    }

    /// Quantas caixas ficam à esquerda do cursor em `index`.
    fn slot(&self, index: usize) -> usize {
        match self.cluster_of(index) {
            Some(i) => self.place[i] + usize::from(self.clusters[i].at.rtl),
            None => {
                let last = self.clusters.len() - 1;
                self.place[last] + usize::from(!self.clusters[last].at.rtl)
            }
        }
    }

    /// Onde fica o cursor antes do caractere `index`: no lado por onde ele começa (o direito, no
    /// hebraico e no árabe); no fim da linha, no lado em que o último termina.
    pub fn x_of(&self, index: usize) -> f32 {
        match self.cluster_of(index) {
            Some(i) => {
                let b = self.clusters[i].at;
                if b.rtl { b.right } else { b.left }
            }
            None => {
                let b = self.clusters[self.clusters.len() - 1].at;
                if b.rtl { b.left } else { b.right }
            }
        }
    }

    /// O lugar do cursor mais perto de `x`: antes ou depois do caractere que está ali.
    pub fn index_at(&self, x: f32) -> usize {
        let at = self.visual.partition_point(|&c| self.clusters[c].at.right <= x).min(self.visual.len() - 1);
        let c = &self.clusters[self.visual[at]];
        let left_half = x < (c.at.left + c.at.right) / 2.0;
        if left_half == c.at.rtl { c.end } else { c.start }
    }

    /// O caractere em `index` (no fim da linha, o último) está num trecho da direita para a
    /// esquerda?
    pub fn rtl_at(&self, index: usize) -> bool {
        self.clusters[self.cluster_of(index).unwrap_or(self.clusters.len() - 1)].at.rtl
    }

    /// Onde estão os caracteres de `start` a `end`: um trecho seguido do texto pode ficar em mais
    /// de um lugar da linha. Da esquerda para a direita, `(esquerda, direita)`.
    pub fn spans(&self, start: usize, end: usize) -> Vec<(f32, f32)> {
        let mut out: Vec<(f32, f32)> = Vec::new();
        let mut last = None;
        for (at, &c) in self.visual.iter().enumerate() {
            let c = &self.clusters[c];
            if c.start >= end || c.end <= start {
                continue;
            }
            match out.last_mut() {
                Some(span) if at > 0 && last == Some(at - 1) => span.1 = span.1.max(c.at.right),
                _ => out.push((c.at.left, c.at.right)),
            }
            last = Some(at);
        }
        out
    }

    /// Põe a linha `by` mais para a direita.
    pub fn shift(&mut self, by: f32) {
        for c in &mut self.clusters {
            c.at.left += by;
            c.at.right += by;
        }
    }

    /// A ponta direita do texto.
    pub fn width(&self) -> f32 {
        self.clusters.iter().map(|c| c.at.right).fold(0.0, f32::max)
    }

    /// A seta para a direita (`right`) ou para a esquerda: o cursor anda na tela para o lado da
    /// seta, passando por um caractere de cada vez, seja qual for a direção do trecho.
    pub fn step(&self, index: usize, right: bool) -> Step {
        let count = self.visual.len();
        let mut slot = self.slot(index);
        loop {
            if slot == if right { count } else { 0 } {
                let edge = &self.clusters[self.visual[if right { count - 1 } else { 0 }]];
                return if edge.at.rtl == right { Step::Before } else { Step::After };
            }
            let crossed = &self.clusters[self.visual[if right { slot } else { slot - 1 }]];
            slot = if right { slot + 1 } else { slot - 1 };
            // O outro lado do caractere que passou ou o lado de cá do próximo: na divisa entre
            // duas direções, o que de fato aparece ali (o outro está na outra ponta do trecho).
            let far = if crossed.at.rtl == right { crossed.start } else { crossed.end };
            let next = if right { self.visual.get(slot) } else { slot.checked_sub(1).map(|s| &self.visual[s]) };
            let near = next.map(|&c| &self.clusters[c]).map(|c| if c.at.rtl == right { c.end } else { c.start });
            for candidate in [Some(far), near].into_iter().flatten() {
                if candidate != index && self.slot(candidate) == slot {
                    return Step::To(candidate);
                }
            }
        }
    }
}

/// O nível de cada caractere de `text` numa linha que começa da esquerda: 0 o que corre da
/// esquerda para a direita, 1 o que corre da direita para a esquerda e 2 os números dentro dele.
/// A regra do Unicode (UAX 9) sem as marcas de direção embutidas, que os campos não escrevem:
/// para quem junta trechos medidos um a um (o editor de texto rico, o navegador).
pub fn levels(text: &str) -> Vec<u8> {
    #[derive(Clone, Copy, PartialEq)]
    enum Class {
        Left,
        Right,
        Number,
        Mark,
        Other,
    }
    let chars: Vec<char> = text.chars().collect();
    let digit = |i: usize| chars.get(i).is_some_and(|c| c.is_ascii_digit() || matches!(*c as u32, 0x0660..=0x0669 | 0x06F0..=0x06F9));
    let mut out = vec![0u8; chars.len()];
    // A última letra (`rtl`) manda nos números; o último trecho resolvido (`before`), no que não
    // tem direção própria (espaço, pontuação), que só vira 1 entre dois da direita.
    let (mut rtl, mut before) = (false, false);
    let mut pending: Option<usize> = None;
    for i in 0..chars.len() {
        let c = chars[i];
        let class = match c as u32 {
            _ if digit(i) => Class::Number,
            // O separador entre dois algarismos e o sinal colado no número.
            _ if matches!(c, '.' | ',' | ':' | '/' | '+' | '-') && i > 0 && digit(i - 1) && digit(i + 1) => Class::Number,
            _ if matches!(c, '%' | '$' | '€' | '£' | '#' | '°') && (i > 0 && digit(i - 1) || digit(i + 1)) => Class::Number,
            0x0300..=0x036F | 0x0591..=0x05BD | 0x05BF | 0x05C1 | 0x05C2 | 0x05C4 | 0x05C5 | 0x05C7 | 0x0610..=0x061A | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06DC | 0x200D | 0xFE00..=0xFE0F => Class::Mark,
            0x060C => Class::Other,
            _ if is_rtl_char(c) => Class::Right,
            _ if c.is_alphanumeric() => Class::Left,
            _ => Class::Other,
        };
        let (level, right) = match class {
            Class::Other => {
                pending.get_or_insert(i);
                continue;
            }
            // O acento segue a letra dele.
            Class::Mark => {
                if pending.is_none() && i > 0 {
                    out[i] = out[i - 1];
                }
                continue;
            }
            Class::Left => (0, false),
            Class::Right => (1, true),
            Class::Number if rtl => (2, true),
            Class::Number => (0, false),
        };
        if let Some(from) = pending.take() {
            if before && right {
                out[from..i].fill(1);
            }
        }
        out[i] = level;
        before = right;
        if class != Class::Number {
            rtl = right;
        }
    }
    out
}

/// A ordem na tela, da esquerda para a direita, de trechos com os níveis `levels` (a regra L2 do
/// UAX 9: do nível mais alto ao 1, cada sequência é invertida).
pub fn visual_order(levels: &[u8]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..levels.len()).collect();
    for level in (1..=levels.iter().copied().max().unwrap_or(0)).rev() {
        let mut i = 0;
        while i < order.len() {
            let mut j = i;
            while j < order.len() && levels[order[j]] >= level {
                j += 1;
            }
            order[i..j].reverse();
            i = j.max(i + 1);
        }
    }
    order
}

/// A chave de uma linha guardada: o texto, a fonte (família, tamanho, peso, itálico, espaço entre
/// as letras, emoji em cores) e quantos espaços vale a tabulação.
type LineKey = (String, String, u32, u16, bool, u32, bool, usize);

/// As linhas já perguntadas, da geração de fontes guardada junto.
#[derive(Default)]
pub(crate) struct BidiCache(u64, HashMap<LineKey, Option<Rc<BidiLine>>>);

impl Ui {
    /// Onde fica cada caractere de `text` (uma linha), se ele tem texto da direita para a
    /// esquerda e o serviço de texto sabe responder. `None`: a largura do começo do texto serve,
    /// como sempre (e nada foi medido). `tab`: quantos espaços o campo desenha no lugar de uma
    /// tabulação (0: ela vai como está).
    pub fn bidi_line(&self, text: &str, style: &TextStyle, tab: usize) -> Option<Rc<BidiLine>> {
        if !has_rtl(text) || text.len() > MAX_LINE {
            return None;
        }
        let service = self.services().text.as_ref()?;
        let font = &style.font;
        let key: LineKey =
            (text.to_string(), font.family.clone(), font.size.to_bits(), font.weight as u16, font.italic, style.letter_spacing.to_bits(), style.color_glyphs, tab);
        let generation = crate::fonts::generation();
        {
            let mut cache = self.bidi_lines.borrow_mut();
            if cache.0 != generation || cache.1.len() >= MAX_CACHED {
                *cache = BidiCache(generation, HashMap::new());
            }
            if let Some(line) = cache.1.get(&key) {
                return line.clone();
            }
        }
        // O texto como é desenhado e, de cada caractere visto, a faixa em bytes nele e a faixa em
        // caracteres no original.
        let mut shown = String::with_capacity(text.len());
        let (mut bytes, mut chars, mut at) = (Vec::new(), Vec::new(), 0);
        for g in text.graphemes(true) {
            let from = shown.len();
            if g == "\t" && tab > 0 {
                shown.extend(std::iter::repeat_n(' ', tab));
            } else {
                shown.push_str(g);
            }
            bytes.push(from..shown.len());
            let count = g.chars().count();
            chars.push(at..at + count);
            at += count;
        }
        let line = service.grapheme_boxes(&shown, style, &bytes).and_then(|boxes| BidiLine::new(&chars, &boxes)).map(Rc::new);
        self.bidi_lines.borrow_mut().1.insert(key, line.clone());
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As caixas de um texto de letras de 10 de largura, pelos níveis.
    fn line(text: &str) -> BidiLine {
        let levels = levels(text);
        let mut boxes = vec![CharBox::default(); levels.len()];
        for (at, i) in visual_order(&levels).into_iter().enumerate() {
            boxes[i] = CharBox { left: at as f32 * 10.0, right: at as f32 * 10.0 + 10.0, rtl: levels[i] % 2 == 1 };
        }
        let ranges: Vec<_> = (0..boxes.len()).map(|i| i..i + 1).collect();
        BidiLine::new(&ranges, &boxes).unwrap()
    }

    /// Os lugares por onde a seta passa a partir de `from`.
    fn walk(line: &BidiLine, from: usize, right: bool) -> Vec<usize> {
        let mut out = vec![from];
        while let Step::To(i) = line.step(*out.last().unwrap(), right) {
            out.push(i);
            assert!(out.len() < 100, "a seta não sai do lugar: {out:?}");
        }
        out
    }

    #[test]
    fn only_right_to_left_scripts_and_marks_count() {
        for text in ["", "abc", "ação 12 €", "日本語", "Привет", "👨‍👩‍👧", "ไทย"] {
            assert!(!has_rtl(text), "{text}");
        }
        for text in ["שלום", "abc ש", "مرحبا", "a\u{200F}b", "\u{FEFB}"] {
            assert!(has_rtl(text), "{text}");
        }
    }

    #[test]
    fn levels_follow_the_strong_letters() {
        assert_eq!(levels("ab שלום cd"), [0, 0, 0, 1, 1, 1, 1, 0, 0, 0]);
        // O espaço entre duas palavras em hebraico; os números dentro dele; o que sobra no fim.
        assert_eq!(levels("של 12.5 ום!"), [1, 1, 1, 2, 2, 2, 2, 1, 1, 1, 0]);
        assert_eq!(levels("12 של"), [0, 0, 0, 1, 1]);
        assert_eq!(visual_order(&[0, 1, 1, 2, 2, 1, 0]), [0, 5, 3, 4, 2, 1, 6]);
    }

    #[test]
    fn the_caret_and_the_click_of_a_hebrew_line_count_from_the_right() {
        let l = line("שלום");
        assert_eq!((0..=4).map(|i| l.x_of(i)).collect::<Vec<_>>(), [40.0, 30.0, 20.0, 10.0, 0.0]);
        assert_eq!([-5.0, 2.0, 8.0, 38.0, 90.0].map(|x| l.index_at(x)), [4, 4, 3, 0, 0]);
        assert_eq!(l.spans(0, 1), [(30.0, 40.0)]);
        assert_eq!(walk(&l, 0, false), [0, 1, 2, 3, 4]);
        assert_eq!(walk(&l, 4, true), [4, 3, 2, 1, 0]);
        assert_eq!((l.step(4, false), l.step(0, true)), (Step::After, Step::Before));
    }

    #[test]
    fn a_mixed_line_selects_two_places_and_the_arrows_walk_the_screen() {
        // Na tela: `ab םולש cd`.
        let l = line("ab שלום cd");
        assert_eq!((l.x_of(3), l.x_of(5), l.x_of(7)), (70.0, 50.0, 70.0));
        assert_eq!(l.spans(1, 5), [(10.0, 30.0), (50.0, 70.0)]);
        assert_eq!(l.spans(0, 10), [(0.0, 100.0)]);
        for right in [true, false] {
            let path = walk(&l, if right { 0 } else { 10 }, right);
            let xs: Vec<f32> = path.iter().map(|&i| l.x_of(i)).collect();
            assert!(xs.windows(2).all(|w| (w[1] > w[0]) == right), "{path:?} {xs:?}");
            assert!(path.len() >= 10, "{path:?}");
        }
    }

    #[test]
    fn a_shared_box_is_split_between_its_letters() {
        let shared = CharBox { left: 0.0, right: 20.0, rtl: true };
        let l = BidiLine::new(&[0..1, 1..2], &[shared, shared]).unwrap();
        assert_eq!([l.x_of(0), l.x_of(1), l.x_of(2)], [20.0, 10.0, 0.0]);
    }
}
