//! Os trechos com estilo próprio do [`Memo`] (`set_text_styles`) e a posição do texto em pixels
//! (`char_rect`, `text_rects`, `index_at_point`), para o app pintar por cima dele.

use aylis_core::{Color, RectF, TextAlign};

use super::{Memo, Row, expand_tabs, font_key, x_of_char};
use crate::syntax::{Span, TokenLook};

fn off(b: &bool) -> bool {
    !*b
}

/// Um trecho do texto com estilo próprio, em caracteres (`set_text_styles`): passa na frente do
/// realce da linguagem. `style` é o nome de um estilo do tema (`Memo.syntax.<style>`); os outros
/// campos passam na frente dele. Num lugar com mais de um trecho, vale o último da lista.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TextStyleRange {
    pub start: i64,
    pub end: i64,
    /// A cor do texto: um token do tema ou `#RRGGBB`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub color: String,
    /// O fundo do trecho, com a transparência que quiser (`#RRGGBBAA`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub fill: String,
    #[serde(skip_serializing_if = "off")]
    pub bold: bool,
    #[serde(skip_serializing_if = "off")]
    pub italic: bool,
    #[serde(skip_serializing_if = "off")]
    pub underline: bool,
    #[serde(skip_serializing_if = "off")]
    pub strikeout: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub style: String,
}

/// O registro do [`TextStyleRange`] no acesso tipado.
pub const TEXT_STYLE_RANGE: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "TextStyleRange",
    fields: &[
        ("start", aylis_core::PropKind::Int),
        ("end", aylis_core::PropKind::Int),
        ("color", aylis_core::PropKind::Color),
        ("fill", aylis_core::PropKind::Color),
        ("bold", aylis_core::PropKind::Bool),
        ("italic", aylis_core::PropKind::Bool),
        ("underline", aylis_core::PropKind::Bool),
        ("strikeout", aylis_core::PropKind::Bool),
        ("style", aylis_core::PropKind::String),
    ],
};

/// Onde um pedaço do texto está na tela, nas coordenadas do controle: o trecho (em caracteres) e
/// o retângulo dele, um por linha visual (`text_rects`).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TextRect {
    pub start: i64,
    pub end: i64,
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl TextRect {
    pub fn rect(&self) -> RectF {
        RectF::new(self.left, self.top, self.width, self.height)
    }
}

/// O registro do [`TextRect`] no acesso tipado.
pub const TEXT_RECT: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "TextRect",
    fields: &[
        ("start", aylis_core::PropKind::Int),
        ("end", aylis_core::PropKind::Int),
        ("left", aylis_core::PropKind::Float),
        ("top", aylis_core::PropKind::Float),
        ("width", aylis_core::PropKind::Float),
        ("height", aylis_core::PropKind::Float),
    ],
};

/// Um trecho à vista, com o estilo já resolvido no tema.
pub(super) struct StyledRange {
    pub start: usize,
    pub end: usize,
    pub look: TokenLook,
}

/// Reparte os trechos do realce de uma linha (`pieces`, a partir do caractere `at` do texto) onde
/// um dos trechos do app começa ou termina; cada pedaço leva o índice do que vale nele.
pub(super) fn split_pieces<T: Copy>(pieces: &[(Span, T)], at: usize, styled: &[StyledRange]) -> Vec<(Span, T, Option<usize>)> {
    let mut out = Vec::with_capacity(pieces.len() + 2 * styled.len());
    for &(span, token) in pieces {
        let (a, b) = (at + span.start, at + span.end);
        let mut cuts = vec![a, b];
        for s in styled.iter().filter(|s| s.end > a && s.start < b) {
            cuts.extend([s.start, s.end].into_iter().filter(|c| (a..b).contains(c)));
        }
        cuts.sort_unstable();
        cuts.dedup();
        for pair in cuts.windows(2) {
            let found = styled.iter().rposition(|s| s.start <= pair[0] && s.end >= pair[1]);
            out.push((Span { start: pair[0] - at, end: pair[1] - at, ..span }, token, found));
        }
    }
    out
}

/// A pintura do app embaixo do texto ([`Memo::paint_under_text`]).
pub(super) type UnderText = dyn Fn(&mut dyn aylis_core::Canvas, &aylis_core::PaintCtx<'_>, &Memo);

impl Memo {
    /// Pinta algo do app entre o fundo do controle e o texto (por baixo também da seleção), no
    /// recorte da área do texto. O hook recebe o próprio `Memo`, para saber onde o texto está
    /// ([`char_rect`](Self::char_rect), [`text_rects`](Self::text_rects)); uma animação pede o
    /// quadro seguinte com o `ctx.request_frame()`. Para pintar por cima, o `Ui::on_paint`.
    pub fn paint_under_text(&mut self, hook: impl Fn(&mut dyn aylis_core::Canvas, &aylis_core::PaintCtx<'_>, &Memo) + 'static) {
        self.under_text = Some(Box::new(hook));
    }

    pub fn clear_paint_under_text(&mut self) {
        self.under_text = None;
    }

    /// Os trechos com estilo próprio (trocam os de antes; vazio tira todos). Andam com o texto:
    /// editar antes deles os empurra, editar dentro os estica e apagar tira. O que é digitado
    /// colado na beirada fica fora. Trocar a propriedade `text` tira todos.
    pub fn set_text_styles(&mut self, styles: impl IntoIterator<Item = TextStyleRange>) {
        self.text_styles = styles.into_iter().filter(|s| s.start >= 0 && s.end > s.start).collect();
    }

    /// Os trechos do `set_text_styles`, nas posições de agora.
    pub fn text_styles(&self) -> &[TextStyleRange] {
        &self.text_styles
    }

    /// Os caracteres `start..end` viraram `new` caracteres.
    pub(super) fn move_text_styles(&mut self, start: usize, end: usize, new: usize) {
        let (s, e, n) = (start as i64, end as i64, new as i64);
        let delta = n - (e - s);
        self.text_styles.retain_mut(|r| {
            if r.end <= s {
                return true;
            }
            if r.start >= e {
                r.start += delta;
                r.end += delta;
            } else if s <= r.start && e >= r.end {
                return false;
            } else if r.start <= s && e <= r.end {
                r.end += delta;
            } else if r.start < s {
                r.end = s;
            } else {
                r.start = s + n;
                r.end += delta;
            }
            r.end > r.start
        });
    }

    /// Os trechos que aparecem entre `from` e `to`, com o estilo resolvido, na ordem da lista.
    pub(super) fn styled_ranges(&self, theme: &aylis_core::Theme, from: usize, to: usize) -> Vec<StyledRange> {
        let color = |c: &str| -> Option<Color> { if c.trim().is_empty() { None } else { theme.resolve_color(c.trim()) } };
        self.text_styles
            .iter()
            .filter(|r| r.end as usize > from && (r.start as usize) < to)
            .map(|r| {
                let mut look = if r.style.trim().is_empty() { TokenLook::default() } else { TokenLook::of(theme, r.style.trim()) };
                look.color = color(&r.color).or(look.color);
                look.fill = color(&r.fill).or(look.fill);
                if r.bold {
                    look.weight = Some(aylis_core::FontWeight::Bold);
                }
                for (on, slot) in [(r.italic, &mut look.italic), (r.underline, &mut look.underline), (r.strikeout, &mut look.strikeout)] {
                    if on {
                        *slot = Some(true);
                    }
                }
                StyledRange { start: r.start as usize, end: r.end as usize, look }
            })
            .collect()
    }

    /// O retângulo do caractere `index` nas coordenadas do controle, como está na tela (a rolagem
    /// e a fonte da última pintura); `None` se ele não está à vista. Uma quebra de linha tem
    /// largura zero, e o fim do texto também.
    pub fn char_rect(&self, ui: &aylis_core::Ui, index: usize) -> Option<RectF> {
        if index > self.len() {
            return None;
        }
        let rows = self.rows_for(ui);
        let at = Self::row_of(&rows, index);
        let row = rows.get(at)?;
        if index > row.end {
            return None; // dentro de um bloco dobrado
        }
        self.row_rects(ui, at, row, index, (index + 1).min(row.end.max(index))).into_iter().next()
    }

    /// Onde os caracteres `start..end` estão na tela: um retângulo por linha visual, só das que
    /// estão à vista (dois ou mais numa linha que mistura as direções do texto, como o hebraico
    /// com o português: o trecho aparece em lugares separados).
    pub fn text_rects(&self, ui: &aylis_core::Ui, start: usize, end: usize) -> Vec<TextRect> {
        let (start, end) = (start.min(self.len()), end.min(self.len()));
        let lh = self.line_px.get().max(1.0);
        let rows = self.rows_for(ui);
        if start >= end {
            return Vec::new();
        }
        // Só as linhas à vista: o trecho pode ser o texto inteiro de um fonte enorme.
        let first = Self::row_of(&rows, start).max((self.scroll.get().y / lh).max(0.0) as usize);
        let last = Self::row_of(&rows, end - 1).min(((self.scroll.get().y + self.text_area.get().height) / lh).max(0.0) as usize);
        (first..last + 1)
            .filter_map(|i| {
                let row = rows.get(i)?;
                let (a, b) = (start.max(row.start), end.min(row.end));
                (a < b).then(|| (a, b, self.row_rects(ui, i, row, a, b)))
            })
            .flat_map(|(a, b, rects)| {
                rects.into_iter().map(move |r| TextRect { start: a as i64, end: b as i64, left: r.x, top: r.y, width: r.width, height: r.height })
            })
            .collect()
    }

    fn rows_for(&self, ui: &aylis_core::Ui) -> std::rc::Rc<super::Rows> {
        let style = self.text_style.borrow().clone();
        self.rows(self.text_width.get(), &mut |s: &str| ui.measure_text(s, &style).width)
    }

    /// Os retângulos de `a..b` na linha visual `at`; nenhum se ela (ou o trecho) está fora da
    /// vista. No texto comum, um só.
    fn row_rects(&self, ui: &aylis_core::Ui, at: usize, row: Row, a: usize, b: usize) -> Vec<RectF> {
        let (origin, scroll, lh, view) = (self.origin.get(), self.scroll.get(), self.line_px.get().max(1.0), self.text_area.get());
        let y = origin.y + at as f32 * lh - scroll.y;
        if y + lh <= view.y || y >= view.bottom() {
            return Vec::new();
        }
        let style = self.text_style.borrow().clone();
        let leading = matches!(self.h_align, TextAlign::Leading | TextAlign::Justify);
        let mut measure = |s: &str| ui.measure_text(&expand_tabs(s), &style).width;
        let mut shift = 0.0;
        let spans = if leading && !row.folded && row.end - row.start > super::LONG_ROW {
            // A linha enorme, pelos blocos guardados.
            let line = self.slice(row.start, row.end);
            let blocks = self.blocks_of(self.text_key(), row.start, font_key(&style), &line, &mut measure);
            vec![(x_of_char(&blocks, &line, a - row.start, &mut measure), x_of_char(&blocks, &line, b - row.start, &mut measure))]
        } else {
            let width = if leading { 0.0 } else { measure(&self.slice(row.start, row.end)) };
            shift = self.shift(width);
            match self.row_bidi(ui, row, &style) {
                // O fim da linha, sem largura, fica onde o cursor ficaria.
                Some(line) if a == b => vec![(line.x_of(a - row.start), line.x_of(a - row.start))],
                Some(line) => line.spans(a - row.start, b - row.start),
                None => vec![(measure(&self.slice(row.start, a)), measure(&self.slice(row.start, b)))],
            }
        };
        spans
            .into_iter()
            .map(|(from, to)| RectF::new(origin.x - scroll.x + shift + from, y, (to - from).max(0.0), lh))
            .filter(|r| r.right() >= view.x && r.x <= view.right())
            .collect()
    }
}
