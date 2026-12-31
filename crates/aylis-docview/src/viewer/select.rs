//! A seleção do [`DocViewer`] e a cópia: o texto do PDF (letra a letra, pelo texto que o
//! provedor dá), as células da planilha (copiadas separadas por tabulação, como as planilhas
//! colam, e também numa tabela HTML com a formatação, para o Word e o e-mail) e o texto do
//! DOCX/ODT. Arrastar o mouse seleciona, o clique duplo pega a palavra, Shift com
//! o clique ou as setas estende, Ctrl+A seleciona tudo, Ctrl+C copia e o botão direito abre o
//! menu com Copiar.

use super::*;
use aylis_core::clipboard::ClipboardContent;
use aylis_core::providers::join_page_text;

/// A margem do texto (DOCX/ODT) à esquerda e à direita.
pub(super) const TEXT_MARGIN: f32 = 24.0;

/// Uma ponta da seleção.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Mark {
    /// PDF: a página e o caractere (o índice no texto dela; o fim da página é o total).
    Pdf(usize, usize),
    /// Planilha: a linha e a coluna.
    Cell(usize, usize),
    /// Texto: a linha (do texto já quebrado) e o byte nela.
    Text(usize, usize),
}

/// A geometria da planilha mostrada na escala da tela (da última pintura).
struct SheetGeometry {
    widths: Vec<f32>,
    header_h: f32,
    nums_w: f32,
    rows: usize,
}

/// O que há sob o ponteiro numa planilha.
enum SheetHit {
    Cell(usize, usize),
    Row(usize),
    Column(usize),
    All,
}

/// O caractere mais perto de `q` (pontos da página): o índice de antes ou de depois dele, pelo
/// lado do ponto. Primeiro a linha (a distância na vertical), depois a posição nela.
fn nearest_char(chars: &[PageChar], q: PointF) -> usize {
    let gap = |p: f32, a: f32, b: f32| if p < a { a - p } else if p > b { p - b } else { 0.0 };
    let mut best = (f32::MAX, f32::MAX, 0);
    for (i, c) in chars.iter().enumerate() {
        let r = c.rect;
        let (dy, dx) = (gap(q.y, r.y, r.bottom()), gap(q.x, r.x, r.right()));
        if dy < best.0 || (dy == best.0 && dx < best.1) {
            best = (dy, dx, if q.x > r.x + r.width / 2.0 { i + 1 } else { i });
        }
    }
    best.2
}

/// Letra de palavra (o clique duplo pega as vizinhas iguais).
fn word_char(text: &str) -> bool {
    text.chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-')
}

impl DocViewer {
    /// O texto da página `page` do PDF (pedido ao provedor uma vez por página; o motor que
    /// responde depois manda pelo `PagedEvent::Text`, e até lá a página fica sem letras).
    pub(super) fn pdf_chars(&self, page: usize) -> std::cell::Ref<'_, Vec<PageChar>> {
        if !self.pdf_text.borrow().contains_key(&page) {
            let chars = match &self.doc {
                Doc::Pdf { doc, .. } => doc.page_text(page).unwrap_or_default(),
                _ => Vec::new(),
            };
            self.pdf_text.borrow_mut().insert(page, chars);
        }
        std::cell::Ref::map(self.pdf_text.borrow(), |m| &m[&page])
    }

    /// As páginas do PDF na tela (coordenadas do controle) e os pixels por ponto de cada uma.
    fn page_rects(&self) -> Vec<(RectF, f32)> {
        let Doc::Pdf { sizes, .. } = &self.doc else { return Vec::new() };
        let width = self.base.bounds().width;
        let mut y = GAP;
        sizes
            .iter()
            .map(|(pw, ph)| {
                let s = self.page_scale(*pw);
                let (w, h) = (pw * s, ph * s);
                let x = ((width - w) / 2.0).max(GAP) - self.scroll.x;
                let rect = RectF::new(x, y - self.scroll.y, w, h);
                y += h + GAP;
                (rect, s)
            })
            .collect()
    }

    /// A geometria da planilha mostrada: as larguras das colunas, a altura do cabeçalho, a
    /// largura dos números e quantas linhas (da última pintura).
    fn sheet_geometry(&self) -> Option<SheetGeometry> {
        let Doc::Sheets(_) = &self.doc else { return None };
        let z = self.zoom;
        let layout = self.layout.borrow();
        let widths: Vec<f32> = layout.cols.iter().map(|w| w * z).collect();
        if !layout.ready || widths.is_empty() {
            return None;
        }
        Some(SheetGeometry { widths, header_h: HEADER * z, nums_w: ROW_NUMBERS * z, rows: layout.rows })
    }

    fn sheet_hit(&self, p: PointF) -> Option<SheetHit> {
        let SheetGeometry { widths, header_h, nums_w, rows } = self.sheet_geometry()?;
        if rows == 0 {
            return None;
        }
        let row = self.layout.borrow().row_at((p.y - header_h + self.scroll.y) / self.zoom).min(rows - 1);
        let mut x = nums_w - self.scroll.x;
        let mut col = widths.len() - 1;
        for (c, w) in widths.iter().enumerate() {
            if p.x < x + w {
                col = c;
                break;
            }
            x += w;
        }
        Some(match (p.x < nums_w, p.y < header_h) {
            (true, true) => SheetHit::All,
            (true, false) => SheetHit::Row(row),
            (false, true) => SheetHit::Column(col),
            (false, false) => SheetHit::Cell(row, col),
        })
    }

    /// A ponta da seleção sob `p` (coordenadas do controle).
    fn mark_at(&self, p: PointF) -> Option<Mark> {
        match &self.doc {
            Doc::Pdf { .. } => {
                let rects = self.page_rects();
                // A página sob o ponto; entre duas, a de cima até o meio do vão.
                let page = rects.iter().position(|(r, _)| p.y < r.bottom() + GAP / 2.0).unwrap_or(rects.len().checked_sub(1)?);
                let (r, s) = rects[page];
                let chars = self.pdf_chars(page);
                Some(Mark::Pdf(page, nearest_char(&chars, PointF::new((p.x - r.x) / s, (p.y - r.y) / s))))
            }
            Doc::Sheets(_) => match self.sheet_hit(p)? {
                SheetHit::Cell(r, c) => Some(Mark::Cell(r, c)),
                SheetHit::Row(r) => Some(Mark::Cell(r, 0)),
                SheetHit::Column(c) => Some(Mark::Cell(0, c)),
                SheetHit::All => Some(Mark::Cell(0, 0)),
            },
            Doc::Text(_) => {
                let layout = self.text_layout.borrow();
                let y = p.y + self.scroll.y;
                let line = layout.1.iter().rposition(|l| line_top(l) <= y).unwrap_or(0);
                let x = p.x - TEXT_MARGIN;
                let len = line_text(layout.1.get(line)?).len();
                let byte = match self.char_x.borrow().get(&line) {
                    Some(xs) => xs.iter().min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs())).map_or(0, |(b, _)| *b),
                    // Linha ainda não pintada (fora da tela): o começo ou o fim.
                    None => if x > 0.0 { len } else { 0 },
                };
                Some(Mark::Text(line, byte))
            }
            _ => None,
        }
    }

    /// A seleção em ordem (começo, fim).
    fn ordered(&self) -> Option<(Mark, Mark)> {
        let (a, b) = self.selection?;
        Some(if a <= b { (a, b) } else { (b, a) })
    }

    /// O texto selecionado (vazio sem seleção): o do PDF com as quebras de linha, as células
    /// separadas por tabulação e as linhas da planilha por quebra de linha, o texto com os
    /// parágrafos.
    pub fn selected_text(&self) -> String {
        let Some((start, end)) = self.ordered() else { return String::new() };
        match (start, end, &self.doc) {
            (Mark::Pdf(p0, i0), Mark::Pdf(p1, i1), Doc::Pdf { .. }) => {
                let mut parts = Vec::new();
                for page in p0..=p1 {
                    let chars = self.pdf_chars(page);
                    let from = if page == p0 { i0.min(chars.len()) } else { 0 };
                    let to = if page == p1 { i1.min(chars.len()) } else { chars.len() };
                    if from < to {
                        parts.push(join_page_text(&chars[from..to]));
                    }
                }
                parts.join("\n")
            }
            (Mark::Cell(..), Mark::Cell(..), Doc::Sheets(sheets)) => {
                let Some((Mark::Cell(ar, ac), Mark::Cell(br, bc))) = self.selection else { return String::new() };
                let Some((_, sheet)) = self.shown_sheet(sheets) else { return String::new() };
                let cols = ac.min(bc)..=ac.max(bc);
                (ar.min(br)..=ar.max(br)).map(|r| cols.clone().map(|c| sheet.text(r, c)).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>().join("\n")
            }
            (Mark::Text(l0, b0), Mark::Text(l1, b1), Doc::Text(_)) => {
                let layout = self.text_layout.borrow();
                let mut out = String::new();
                for (i, line) in layout.1.iter().enumerate().take(l1 + 1).skip(l0) {
                    let text = line_text(line);
                    let from = if i == l0 { b0.min(text.len()) } else { 0 };
                    let to = if i == l1 { b1.min(text.len()) } else { text.len() };
                    if i > l0 {
                        out.push(if matches!(line, Line::Text { cont: true, .. }) { ' ' } else { '\n' });
                    }
                    out.push_str(text.get(from..to.max(from)).unwrap_or(""));
                }
                out.trim_end().to_string()
            }
            _ => String::new(),
        }
    }

    /// Seleciona o documento inteiro.
    pub fn select_all(&mut self) {
        self.selection = match &self.doc {
            Doc::Pdf { sizes, .. } if !sizes.is_empty() => {
                let last = sizes.len() - 1;
                let len = self.pdf_chars(last).len();
                Some((Mark::Pdf(0, 0), Mark::Pdf(last, len)))
            }
            Doc::Sheets(book) => self.shown_sheet(book).and_then(|(_, s)| {
                let (rows, cols) = (sheet_rows(s), s.columns().max(self.layout.borrow().cols.len()));
                (rows > 0 && cols > 0).then(|| (Mark::Cell(0, 0), Mark::Cell(rows - 1, cols - 1)))
            }),
            Doc::Text(_) => {
                let layout = self.text_layout.borrow();
                let last = layout.1.len().checked_sub(1);
                last.map(|l| (Mark::Text(0, 0), Mark::Text(l, line_text(&layout.1[l]).len())))
            }
            _ => None,
        };
    }

    /// Desfaz a seleção.
    pub fn clear_selection(&mut self) {
        self.selection = None;
    }

    /// A seleção em HTML, para colar no Word e no e-mail: a planilha numa tabela com a formatação
    /// das células (o estilo de cada uma e as mescladas), o DOCX/ODT com os títulos, os
    /// parágrafos, o negrito e o itálico e as tabelas, e o PDF com as linhas de cada página (ele
    /// não diz o que é parágrafo). `None` sem seleção.
    pub fn selected_html(&self) -> Option<String> {
        match (&self.doc, self.selection?) {
            (Doc::Sheets(book), (Mark::Cell(ar, ac), Mark::Cell(br, bc))) => {
                let (_, sheet) = self.shown_sheet(book)?;
                Some(crate::html::sheet_html(book, sheet, CellRange::new(ar, ac, br, bc)))
            }
            (Doc::Text(doc), (Mark::Text(..), Mark::Text(..))) => self.text_html(doc),
            (Doc::Pdf { .. }, (Mark::Pdf(p0, i0), Mark::Pdf(p1, i1))) => {
                let (start, end) = if (p0, i0) <= (p1, i1) { ((p0, i0), (p1, i1)) } else { ((p1, i1), (p0, i0)) };
                let pages: Vec<String> = (start.0..=end.0)
                    .filter_map(|page| {
                        let chars = self.pdf_chars(page);
                        let from = if page == start.0 { start.1.min(chars.len()) } else { 0 };
                        let to = if page == end.0 { end.1.min(chars.len()) } else { chars.len() };
                        (from < to).then(|| join_page_text(&chars[from..to]))
                    })
                    .collect();
                (!pages.is_empty()).then(|| crate::html::pages_html(&pages))
            }
            _ => None,
        }
    }

    /// A seleção do texto em HTML: as linhas quebradas da tela voltam aos blocos do documento.
    fn text_html(&self, doc: &TextDocument) -> Option<String> {
        let (Mark::Text(l0, b0), Mark::Text(l1, b1)) = self.ordered()? else { return None };
        let layout = self.text_layout.borrow();
        let mut parts: Vec<(usize, std::ops::Range<usize>)> = Vec::new();
        for (i, line) in layout.1.iter().enumerate().take(l1 + 1).skip(l0) {
            let (block, range) = match line {
                Line::Text { text, from: (block, start), .. } => {
                    let a = if i == l0 { b0.min(text.len()) } else { 0 };
                    let b = if i == l1 { b1.min(text.len()) } else { text.len() };
                    (*block, start + a..start + b.max(a))
                }
                // A linha da tabela vai inteira, como aparece selecionada.
                Line::Row { from: (block, row), .. } if self.row_selected(i) => (*block, *row..row + 1),
                Line::Row { .. } => continue,
            };
            match parts.last_mut().filter(|p| p.0 == block) {
                Some(part) => part.1.end = range.end,
                None => parts.push((block, range)),
            }
        }
        let html = crate::html::blocks_html(&doc.blocks, &parts);
        (!html.is_empty()).then_some(html)
    }

    /// O que a cópia grava: o texto e o HTML dele.
    fn clipboard_content(&self) -> Option<ClipboardContent> {
        let text = self.selected_text();
        if text.is_empty() {
            return None;
        }
        Some(ClipboardContent { text: Some(text), html: self.selected_html(), ..Default::default() })
    }

    /// Copia o selecionado para a área de transferência; `false` sem nada selecionado.
    pub(super) fn copy_to(&self, ui: &mut Ui) -> bool {
        let Some(content) = self.clipboard_content() else { return false };
        aylis_core::clipboard::set(ui, content);
        true
    }

    /// O clique duplo: a palavra sob a ponta.
    fn select_word(&mut self, at: Mark) {
        match at {
            Mark::Pdf(page, i) => {
                let chars = self.pdf_chars(page);
                let i = i.min(chars.len().saturating_sub(1));
                if !chars.get(i).is_some_and(|c| word_char(&c.text)) {
                    return;
                }
                let start = (0..=i).rev().take_while(|&k| word_char(&chars[k].text)).last().unwrap_or(i);
                let end = (i..chars.len()).take_while(|&k| word_char(&chars[k].text)).last().unwrap_or(i) + 1;
                drop(chars);
                self.selection = Some((Mark::Pdf(page, start), Mark::Pdf(page, end)));
            }
            Mark::Text(line, byte) => {
                let layout = self.text_layout.borrow();
                let Some(text) = layout.1.get(line).map(line_text) else { return };
                let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
                let start = text[..byte.min(text.len())].char_indices().rev().take_while(|(_, c)| is_word(*c)).last().map_or(byte, |(b, _)| b);
                let end = text[byte.min(text.len())..].char_indices().find(|(_, c)| !is_word(*c)).map_or(text.len(), |(b, _)| byte + b);
                drop(layout);
                if start < end {
                    self.selection = Some((Mark::Text(line, start), Mark::Text(line, end)));
                }
            }
            Mark::Cell(..) => {}
        }
    }

    /// O botão apertou: começa a seleção (ou estende, com Shift).
    pub(super) fn select_down(&mut self, event: &PointerEvent) -> bool {
        if event.button != PointerButton::Primary || event.kind == aylis_core::PointerKind::Touch {
            return false;
        }
        let p = event.position;
        // Planilha: o cabeçalho pega a coluna, o número pega a linha e o canto pega tudo.
        if matches!(self.doc, Doc::Sheets(_)) {
            let rows_cols = self.sheet_geometry().map(|g| (g.rows.saturating_sub(1), g.widths.len().saturating_sub(1)));
            match (self.sheet_hit(p), rows_cols) {
                (Some(SheetHit::Row(r)), Some((_, last_col))) => {
                    self.selection = Some((Mark::Cell(r, 0), Mark::Cell(r, last_col)));
                    return true;
                }
                (Some(SheetHit::Column(c)), Some((last_row, _))) => {
                    self.selection = Some((Mark::Cell(0, c), Mark::Cell(last_row, c)));
                    return true;
                }
                (Some(SheetHit::All), _) => {
                    self.select_all();
                    return true;
                }
                _ => {}
            }
        }
        let Some(mark) = self.mark_at(p) else { return false };
        match self.selection {
            Some((anchor, _)) if event.modifiers.shift => self.selection = Some((anchor, mark)),
            _ => self.selection = Some((mark, mark)),
        }
        if event.click_count == 2 {
            self.select_word(mark);
        } else {
            self.selecting = true;
        }
        true
    }

    /// O arrasto estende a seleção; fora do controle, rola na direção do ponteiro.
    pub(super) fn select_move(&mut self, p: PointF) -> bool {
        if !self.selecting {
            return false;
        }
        let b = self.base.bounds();
        let push = |v: f32, size: f32| if v < 0.0 { v } else if v > size { v - size } else { 0.0 };
        let (dx, dy) = (push(p.x, b.width), push(p.y, b.height));
        if dx != 0.0 || dy != 0.0 {
            self.scroll.x += dx * 0.5;
            self.scroll.y += dy * 0.5;
            self.clamp_scroll();
        }
        let inside = PointF::new(p.x.clamp(0.0, b.width), p.y.clamp(0.0, b.height));
        if let (Some((anchor, _)), Some(mark)) = (self.selection, self.mark_at(inside)) {
            self.selection = Some((anchor, mark));
        }
        true
    }

    /// As setas com Shift estendem a seleção (na planilha, sem Shift movem a célula); Ctrl+A
    /// seleciona tudo; Ctrl+C e Ctrl+Insert copiam. `true` se a tecla foi usada.
    pub(super) fn select_key(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) -> bool {
        use aylis_core::Key;
        let m = event.modifiers;
        match event.key {
            Key::Char('a' | 'A') if m.ctrl && !m.alt => {
                self.select_all();
                return true;
            }
            Key::Char('c' | 'C') | Key::Insert if m.ctrl && !m.alt => {
                self.copy_to(ctx.ui);
                return true;
            }
            Key::Escape if self.selection.is_some_and(|(a, b)| a != b) => {
                self.selection = None;
                return true;
            }
            _ => {}
        }
        let (dx, dy): (i64, i64) = match event.key {
            Key::Left => (-1, 0),
            Key::Right => (1, 0),
            Key::Up => (0, -1),
            Key::Down => (0, 1),
            _ => return false,
        };
        let Some((anchor, focus)) = self.selection else { return false };
        let sheet = matches!(focus, Mark::Cell(..));
        if !m.shift && !sheet {
            return false;
        }
        let Some(moved) = self.step(focus, dx, dy) else { return false };
        self.selection = Some((if m.shift { anchor } else { moved }, moved));
        self.reveal(moved);
        true
    }

    /// A ponta `mark` um passo adiante: uma letra (`dx`) ou uma linha (`dy`).
    fn step(&self, mark: Mark, dx: i64, dy: i64) -> Option<Mark> {
        match mark {
            Mark::Cell(r, c) => {
                let g = self.sheet_geometry()?;
                let (rows, cols) = (g.rows, g.widths.len());
                let r = (r as i64 + dy).clamp(0, rows as i64 - 1) as usize;
                let c = (c as i64 + dx).clamp(0, cols as i64 - 1) as usize;
                Some(Mark::Cell(r, c))
            }
            Mark::Pdf(page, i) => {
                let pages = match &self.doc {
                    Doc::Pdf { sizes, .. } => sizes.len(),
                    _ => return None,
                };
                if dx != 0 {
                    let len = self.pdf_chars(page).len();
                    return Some(match (dx > 0, i) {
                        (true, i) if i < len => Mark::Pdf(page, i + 1),
                        (true, _) if page + 1 < pages => Mark::Pdf(page + 1, 0),
                        (false, 0) if page > 0 => Mark::Pdf(page - 1, self.pdf_chars(page - 1).len()),
                        (false, i) => Mark::Pdf(page, i.saturating_sub(1)),
                        _ => mark,
                    });
                }
                // Uma linha acima ou abaixo, na mesma altura do caractere.
                let chars = self.pdf_chars(page);
                let c = chars.get(i.min(chars.len().saturating_sub(1)))?;
                let q = PointF::new(c.rect.x, c.rect.y + c.rect.height / 2.0 + dy as f32 * c.rect.height);
                Some(Mark::Pdf(page, nearest_char(&chars, q)))
            }
            Mark::Text(line, byte) => {
                let layout = self.text_layout.borrow();
                let lines = &layout.1;
                let text = line_text(lines.get(line)?);
                if dx > 0 {
                    return Some(match text[byte.min(text.len())..].chars().next() {
                        Some(ch) => Mark::Text(line, byte + ch.len_utf8()),
                        None if line + 1 < lines.len() => Mark::Text(line + 1, 0),
                        None => mark,
                    });
                }
                if dx < 0 {
                    return Some(match text[..byte.min(text.len())].chars().next_back() {
                        Some(ch) => Mark::Text(line, byte - ch.len_utf8()),
                        None if line > 0 => Mark::Text(line - 1, line_text(&lines[line - 1]).len()),
                        None => mark,
                    });
                }
                let target = (line as i64 + dy).clamp(0, lines.len() as i64 - 1) as usize;
                let xs = self.char_x.borrow();
                let x = xs.get(&line).and_then(|v| v.iter().find(|(b, _)| *b >= byte)).map_or(0.0, |(_, x)| *x);
                let to = xs.get(&target).and_then(|v| v.iter().min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs())).map(|(b, _)| *b));
                Some(Mark::Text(target, to.unwrap_or(0).min(line_text(&lines[target]).len())))
            }
        }
    }

    /// Rola até a ponta `mark` ficar à vista (a célula ou a linha).
    fn reveal(&mut self, mark: Mark) {
        let b = self.base.bounds();
        // As abas cobrem o fim da planilha.
        let tabs = if matches!(&self.doc, Doc::Sheets(book) if book.sheets.len() > 1) { TABS } else { 0.0 };
        let (top, bottom) = match mark {
            Mark::Cell(r, c) => match self.sheet_geometry() {
                Some(g) => {
                    // A coluna também: à direita dos números das linhas. A mais larga que a tela
                    // mostra o começo.
                    let left: f32 = g.widths.iter().take(c).sum();
                    let room = (b.width - g.nums_w).max(0.0);
                    let right = left + g.widths.get(c).map_or(0.0, |w| w.min(room));
                    if left < self.scroll.x {
                        self.scroll.x = left;
                    } else if right > self.scroll.x + room {
                        self.scroll.x = right - room;
                    }
                    let layout = self.layout.borrow();
                    let top = layout.top(r) * self.zoom;
                    (top, top + layout.height(r) * self.zoom + g.header_h)
                }
                None => return,
            },
            Mark::Text(line, _) => {
                let layout = self.text_layout.borrow();
                match layout.1.get(line) {
                    Some(l) => (line_top(l), line_top(l) + line_height(l)),
                    None => return,
                }
            }
            Mark::Pdf(page, i) => {
                let Some((r, s)) = self.page_rects().get(page).copied() else { return };
                let chars = self.pdf_chars(page);
                let Some(c) = chars.get(i.min(chars.len().saturating_sub(1))) else { return };
                let top = r.y + self.scroll.y + c.rect.y * s;
                (top, top + c.rect.height * s)
            }
        };
        if top < self.scroll.y {
            self.scroll.y = top;
        } else if bottom > self.scroll.y + b.height - tabs {
            self.scroll.y = bottom - b.height + tabs;
        }
        self.clamp_scroll();
    }

    /// O menu de contexto: Copiar (com algo selecionado) e Selecionar tudo.
    pub(super) fn open_menu(&mut self, ctx: &mut EventCtx<'_>, at: PointF) -> bool {
        if matches!(self.doc, Doc::None | Doc::Loading | Doc::Error(_)) {
            return false;
        }
        let id = ctx.id;
        let menu = match self.menu.filter(|&m| ctx.ui.contains(m)) {
            Some(m) => m,
            None => {
                let Ok(m) = ctx.ui.create("PopupMenu", Some(id)) else { return false };
                self.menu = Some(m);
                m
            }
        };
        let children = ctx.ui.children(menu).to_vec();
        ctx.ui.free_many(&children);
        let selected = !self.selected_text().is_empty();
        let item = |ui: &mut Ui, text: &str, enabled: bool, action: fn(&mut Ui, ComponentId)| {
            let Ok(item) = ui.create("MenuItem", Some(menu)) else { return };
            let _ = ui.set_prop(item, "text", aylis_core::messages::t(text));
            if !enabled {
                let _ = ui.set_prop(item, "enabled", false);
            }
            ui.on_click(item, move |ui, _| action(ui, id));
        };
        item(ctx.ui, "Copiar", selected, |ui, id| {
            if let Some(content) = ui.get::<DocViewer>(id).and_then(DocViewer::clipboard_content) {
                aylis_core::clipboard::set(ui, content);
            }
        });
        item(ctx.ui, "Selecionar tudo", true, |ui, id| {
            if let Some(d) = ui.get_mut::<DocViewer>(id) {
                d.select_all();
            }
            ui.request_repaint();
        });
        let origin = ctx.ui.to_form(id, self.base.bounds()).origin();
        ctx.ui.send_message(menu, &aylis_core::PopupRequest { at: PointF::new(origin.x + at.x, origin.y + at.y), source: id })
    }

    /// Pinta a seleção na página `page` do PDF (`rect` na tela, `s` pixels por ponto).
    pub(super) fn paint_pdf_selection(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, page: usize, rect: RectF, s: f32) {
        let Some((Mark::Pdf(p0, i0), Mark::Pdf(p1, i1))) = self.ordered() else { return };
        if page < p0 || page > p1 || (p0 == p1 && i0 == i1) {
            return;
        }
        let chars = self.pdf_chars(page);
        let from = if page == p0 { i0.min(chars.len()) } else { 0 };
        let to = if page == p1 { i1.min(chars.len()) } else { chars.len() };
        let brush = selection_over(ctx);
        // As letras vizinhas da mesma linha viram uma faixa só (sem as emendas mais escuras).
        let mut band: Option<RectF> = None;
        for c in &chars[from..to.max(from)] {
            let r = RectF::new(rect.x + c.rect.x * s, rect.y + c.rect.y * s, c.rect.width * s, c.rect.height * s);
            band = match band {
                Some(b) if (b.y - r.y).abs() < r.height * 0.3 && r.x >= b.x - 1.0 && r.x <= b.right() + r.height => {
                    let (x0, y0) = (b.x.min(r.x), b.y.min(r.y));
                    Some(RectF::new(x0, y0, b.right().max(r.right()) - x0, b.bottom().max(r.bottom()) - y0))
                }
                Some(b) => {
                    canvas.fill_rect(b, 0.0, &brush);
                    Some(r)
                }
                None => Some(r),
            };
        }
        if let Some(b) = band {
            canvas.fill_rect(b, 0.0, &brush);
        }
    }

    /// Se a célula está na seleção, e se é a ativa (a ponta que se move).
    pub(super) fn cell_selected(&self, row: usize, col: usize) -> (bool, bool) {
        let Some((Mark::Cell(ar, ac), Mark::Cell(br, bc))) = self.selection else { return (false, false) };
        let inside = (ar.min(br)..=ar.max(br)).contains(&row) && (ac.min(bc)..=ac.max(bc)).contains(&col);
        (inside, (br, bc) == (row, col))
    }

    /// Pinta o fundo da seleção na célula `cell` (a borda da ativa vem depois, por cima das
    /// bordas da planilha: [`paint_active_cell`](Self::paint_active_cell)).
    pub(super) fn paint_cell_selection(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, cell: RectF, row: usize, col: usize) {
        let (inside, _) = self.cell_selected(row, col);
        let single = matches!(self.selection, Some((a, b)) if a == b);
        if inside && !single {
            canvas.fill_rect(cell, 0.0, &selection_brush(ctx));
        }
    }

    /// A borda da célula ativa (a ponta que se move).
    pub(super) fn paint_active_cell(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, cell: RectF) {
        canvas.stroke_rect(cell.inflate(-1.0), 0.0, &Stroke::new(ctx.theme.color("primary"), 2.0));
    }

    /// Guarda onde fica cada caractere da linha `line` (para o clique) e pinta a seleção nela.
    /// `left`, `top` e `height`: a posição da linha na tela.
    pub(super) fn paint_text_selection(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, (line, text, style): (usize, &str, &TextStyle), left: f32, top: f32, height: f32) {
        if !self.char_x.borrow().contains_key(&line) {
            let mut xs = vec![(0, 0.0)];
            for (b, ch) in text.char_indices() {
                let end = b + ch.len_utf8();
                xs.push((end, canvas.measure_text(&text[..end], style).width));
            }
            self.char_x.borrow_mut().insert(line, xs);
        }
        let Some((Mark::Text(l0, b0), Mark::Text(l1, b1))) = self.ordered() else { return };
        if line < l0 || line > l1 || (l0 == l1 && b0 == b1) {
            return;
        }
        let xs = self.char_x.borrow();
        let x_of = |byte: usize| xs.get(&line).and_then(|v| v.iter().find(|(b, _)| *b >= byte)).map_or(0.0, |(_, x)| *x);
        let from = if line == l0 { x_of(b0) } else { 0.0 };
        // Linha inteira até o fim: um pouco além do texto (a quebra também foi selecionada).
        let to = if line == l1 { x_of(b1) } else { x_of(text.len()) + height * 0.25 };
        if to > from {
            canvas.fill_rect(RectF::new(left + from, top, to - from, height), 0.0, &selection_brush(ctx));
        }
    }

    /// Se a linha de tabela `line` está na seleção (pintada inteira).
    pub(super) fn row_selected(&self, line: usize) -> bool {
        let Some((Mark::Text(l0, b0), Mark::Text(l1, b1))) = self.ordered() else { return false };
        (l0..=l1).contains(&line) && !(l0 == l1 && b0 == b1) && !(line == l1 && b1 == 0 && l0 < l1)
    }
}

/// A cor da seleção atrás do texto.
pub(super) fn selection_brush(ctx: &PaintCtx<'_>) -> Brush {
    Brush::Solid(ctx.theme.color("selection"))
}

/// A cor da seleção por cima da página do PDF (meio transparente: o texto fica embaixo).
fn selection_over(ctx: &PaintCtx<'_>) -> Brush {
    let c = ctx.theme.color("selection");
    Brush::Solid(if c.a > 160 { c.with_opacity(0.4) } else { c })
}

/// O texto de uma linha (a de tabela: as células separadas por tabulação).
fn line_text(line: &Line) -> std::borrow::Cow<'_, str> {
    match line {
        Line::Text { text, .. } => std::borrow::Cow::Borrowed(text.as_str()),
        Line::Row { cells, .. } => std::borrow::Cow::Owned(cells.join("\t")),
    }
}

fn line_top(line: &Line) -> f32 {
    match line {
        Line::Text { y, .. } | Line::Row { y, .. } => *y,
    }
}

fn line_height(line: &Line) -> f32 {
    match line {
        Line::Text { size, .. } => size * 1.45,
        Line::Row { height, .. } => *height,
    }
}
