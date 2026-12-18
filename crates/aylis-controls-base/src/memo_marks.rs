//! Marcadores no código: numerados de 0 a 9 (Ctrl+Shift+número marca ou
//! desmarca a linha, Ctrl+número vai até ela; Ctrl+B põe o primeiro número livre a partir do 1, ou
//! tira o marcador da linha) e sem número (Ctrl+Alt+K marca, Ctrl+Alt+L vai
//! ao próximo e Ctrl+Alt+J ao anterior). Aparecem na calha e acompanham as linhas inseridas e
//! apagadas acima deles; cada mudança dispara `on_bookmarks_change` (quem usa o editor guarda).

use aylis_core::{Brush, Canvas, EventArgs, EventCtx, Key, KeyEvent, RectF, TextAlign, TextStyle};

use crate::{LineColor, LineMark, Memo};

/// Um marcador: a linha (a partir de 0) e o número, se tiver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bookmark {
    pub line: usize,
    pub number: Option<u8>,
}

/// O número de uma tecla de dígito, com ou sem o Shift (no teclado americano e no ABNT2, Shift+1
/// chega como `!`, Shift+6 como `^` ou `¨`...).
fn digit_of(c: char) -> Option<u8> {
    let shifted = [')', '!', '@', '#', '$', '%', '^', '&', '*', '('];
    if let Some(d) = c.to_digit(10) {
        return Some(d as u8);
    }
    if c == '¨' {
        return Some(6);
    }
    shifted.iter().position(|&s| s == c).map(|i| i as u8)
}

impl Memo {
    pub fn bookmarks(&self) -> &[Bookmark] {
        &self.bookmarks
    }

    /// Troca os marcadores (os guardados de outra vez); fora do texto são descartados.
    pub fn set_bookmarks(&mut self, marks: Vec<Bookmark>) {
        let lines = self.line_count();
        self.bookmarks = marks.into_iter().filter(|m| m.line < lines).collect();
        self.bookmarks.sort_by_key(|m| m.line);
        self.sync_marks();
    }

    /// Marca a linha do cursor com `number` (ou tira, se ela já tem esse número); o número sai
    /// da linha onde estava, e a linha fica com um marcador só, o último (antes,
    /// Ctrl+Shift+1 e depois Ctrl+Shift+2 deixavam os dois na linha, conferência de 08/11).
    pub fn toggle_numbered_bookmark(&mut self, number: u8) {
        let line = self.caret_line() - 1;
        let here = self.bookmarks.iter().any(|m| m.line == line && m.number == Some(number));
        self.bookmarks.retain(|m| m.number != Some(number) && m.line != line);
        if !here {
            self.bookmarks.push(Bookmark { line, number: Some(number) });
        }
        self.bookmarks.sort_by_key(|m| m.line);
        self.sync_marks();
    }

    /// Marca a linha do cursor sem número (ou tira o marcador dela).
    pub fn toggle_bookmark(&mut self) {
        let line = self.caret_line() - 1;
        if self.bookmarks.iter().any(|m| m.line == line) {
            self.bookmarks.retain(|m| m.line != line);
        } else {
            self.bookmarks.push(Bookmark { line, number: None });
            self.bookmarks.sort_by_key(|m| m.line);
        }
        self.sync_marks();
    }

    /// Ctrl+B: a linha do cursor com marcador perde o marcador; sem, ganha o primeiro número
    /// livre, começando pelo 1 (1 a 9, depois o 0). Com os dez em uso, um sem número.
    pub fn toggle_next_bookmark(&mut self) {
        let line = self.caret_line() - 1;
        if self.bookmarks.iter().any(|m| m.line == line) {
            self.bookmarks.retain(|m| m.line != line);
        } else {
            let free = (1..=9).chain([0]).find(|n| !self.bookmarks.iter().any(|m| m.number == Some(*n)));
            self.bookmarks.push(Bookmark { line, number: free });
            self.bookmarks.sort_by_key(|m| m.line);
        }
        self.sync_marks();
    }

    /// Vai até o marcador `number`; `false` se não há.
    pub fn go_to_bookmark(&mut self, number: u8) -> bool {
        let Some(line) = self.bookmarks.iter().find(|m| m.number == Some(number)).map(|m| m.line) else { return false };
        self.go_to_line(line);
        true
    }

    /// Vai ao próximo marcador depois do cursor (`forward`) ou ao anterior, dando a volta.
    pub fn go_to_next_bookmark(&mut self, forward: bool) -> bool {
        if self.bookmarks.is_empty() {
            return false;
        }
        let line = self.caret_line() - 1;
        let lines: Vec<usize> = self.bookmarks.iter().map(|m| m.line).collect();
        let target = if forward {
            lines.iter().copied().find(|&l| l > line).unwrap_or(lines[0])
        } else {
            lines.iter().rev().copied().find(|&l| l < line).unwrap_or(lines[lines.len() - 1])
        };
        self.go_to_line(target);
        true
    }

    /// Depois de uma edição: os marcadores abaixo do trecho mudado andam junto com as linhas
    /// (as do meio ficam no começo dele), e a cobertura e as notas também (as do trecho saem).
    /// Compara o texto de antes linha a linha, pelas pontas.
    pub(super) fn shift_bookmarks(&mut self) {
        // As edições daqui já andaram com eles (veja `Memo::splice_raw`).
        if !self.has_marks() || self.marks_key.get() == self.text_key() {
            return;
        }
        let line_marks = self.has_line_marks();
        let (old, new) = (self.marks_text.contents(), self.text.contents());
        let old: Vec<&str> = old.split('\n').collect();
        let new: Vec<&str> = new.split('\n').collect();
        // Com o mesmo número de linhas, os marcadores ficam; a cobertura da linha mudada sai.
        if old.len() != new.len() || line_marks {
            let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
            let max_suffix = old.len().min(new.len()) - prefix;
            let suffix = old.iter().rev().zip(new.iter().rev()).take(max_suffix).take_while(|(a, b)| a == b).count();
            let (old_end, new_end, lines) = (old.len() - suffix, new.len() - suffix, new.len());
            drop((old, new));
            self.move_marks(prefix, old_end, new_end, lines);
        }
        self.sync_marks();
    }

    /// As linhas `[prefix, old_end)` viraram `[prefix, new_end)` (o texto tem `lines` linhas):
    /// os marcadores de depois andam junto; os do meio ficam no trecho. A cobertura e as notas
    /// também andam, e as do trecho saem ([`Memo::move_line_marks`]).
    pub(super) fn move_marks(&mut self, prefix: usize, old_end: usize, new_end: usize, lines: usize) {
        self.move_line_marks(prefix, old_end, new_end);
        if old_end == new_end {
            return;
        }
        let delta = new_end as isize - old_end as isize;
        let last = lines.saturating_sub(1);
        // As cores de fundo: a linha editada fica com a dela, e a apagada perde.
        if !self.line_colors.is_empty() {
            let old = std::mem::take(&mut self.line_colors);
            self.line_colors = old
                .into_iter()
                .filter(|&(l, _)| l >= old_end || l < new_end)
                .map(|(l, color)| if l >= old_end { ((l as isize + delta).max(0) as usize, color) } else { (l, color) })
                .collect();
        }
        for m in &mut self.bookmarks {
            if m.line >= old_end {
                m.line = (m.line as isize + delta).max(0) as usize;
            } else if m.line > prefix {
                m.line = m.line.min(prefix + new_end.saturating_sub(prefix + 1));
            }
            m.line = m.line.min(last);
        }
        self.bookmarks.dedup_by(|a, b| a.line == b.line && a.number == b.number);
    }

    /// A cobertura e as notas (linhas a partir de 1) depois de `[prefix, old_end)` virar
    /// `[prefix, new_end)` (linhas a partir de 0): as de antes ficam, as do trecho saem (a linha
    /// editada não é mais a que rodou) e as de depois andam junto. Pedido de 08/12: antes, as
    /// marcas ficavam no número da linha e apontavam outra linha depois de uma edição acima.
    pub(super) fn move_line_marks(&mut self, prefix: usize, old_end: usize, new_end: usize) {
        if !self.has_line_marks() || (old_end <= prefix && old_end == new_end) {
            return;
        }
        let delta = new_end as isize - old_end as isize;
        let place = |line: usize| -> Option<usize> {
            let Some(l) = line.checked_sub(1) else { return Some(line) };
            if l < prefix {
                Some(line)
            } else if l < old_end {
                None
            } else {
                Some((l as isize + delta).max(0) as usize + 1)
            }
        };
        let mut changed = false;
        if delta == 0 {
            // O mesmo número de linhas: só as do trecho saem (digitar numa linha).
            for l in prefix..old_end {
                changed |= self.line_marks.remove(&(l + 1)).is_some();
            }
        } else if !self.line_marks.is_empty() {
            let old = std::mem::take(&mut self.line_marks);
            self.line_marks.reserve(old.len());
            for (line, mark) in old {
                match place(line) {
                    Some(n) => {
                        changed |= n != line;
                        self.line_marks.insert(n, mark);
                    }
                    None => changed = true,
                }
            }
        }
        self.line_notes.retain_mut(|(line, _)| match place(*line) {
            Some(n) => {
                changed |= n != *line;
                *line = n;
                true
            }
            None => {
                changed = true;
                false
            }
        });
        if changed {
            self.line_marks_moved = true;
        }
    }

    /// Há marcas que andam com as linhas (os marcadores, as cores, a cobertura ou as notas).
    pub(super) fn has_marks(&self) -> bool {
        !self.bookmarks.is_empty() || !self.line_colors.is_empty() || self.has_line_marks()
    }

    /// Há cobertura ou notas (que a linha editada perde, mesmo sem mudar o número de linhas).
    pub(super) fn has_line_marks(&self) -> bool {
        !self.line_marks.is_empty() || !self.line_notes.is_empty()
    }

    /// A cor de fundo das linhas (as que não estão na lista ficam sem cor; vazia tira todas).
    /// Andam com as linhas como os marcadores: editar a linha não tira a cor, apagar tira.
    pub fn set_line_colors(&mut self, colors: impl IntoIterator<Item = LineColor>) {
        self.shift_bookmarks();
        self.line_colors = colors.into_iter().filter(|c| c.line > 0 && !c.color.trim().is_empty()).map(|c| (c.line as usize - 1, c.color)).collect();
        if self.marks_key.get() != self.text_key() {
            self.sync_marks();
        }
    }

    /// As cores de fundo das linhas, em ordem.
    pub fn line_colors(&self) -> Vec<LineColor> {
        self.line_colors.iter().map(|(&l, color)| LineColor { line: l as i64 + 1, color: color.clone() }).collect()
    }

    /// As marcas da calha (a cobertura), por linha a partir de 1, em ordem.
    pub fn line_marks(&self) -> Vec<(usize, LineMark)> {
        let mut marks: Vec<(usize, LineMark)> = self.line_marks.iter().map(|(&l, &m)| (l, m)).collect();
        marks.sort_unstable_by_key(|(l, _)| *l);
        marks
    }

    /// A cobertura ou as notas andaram ou saíram com uma edição desde a última vez, e o
    /// `on_line_marks_change` ainda não disparou (quem edita pelo código, como o `apply_edits`,
    /// pergunta aqui). Limpa o aviso.
    pub fn take_line_marks_moved(&mut self) -> bool {
        std::mem::take(&mut self.line_marks_moved)
    }

    /// Depois de uma edição pela tela: avisa quem guarda a cobertura e as notas
    /// (`on_line_marks_change`), se elas andaram ou saíram.
    pub(super) fn fire_line_marks_change(&mut self, ctx: &mut EventCtx<'_>) {
        if self.take_line_marks_moved() {
            ctx.fire("on_line_marks_change", EventArgs::None);
        }
    }

    /// Antes de trocar a cobertura ou as notas: os marcadores se acertam com o texto de agora
    /// (as marcas novas já valem para ele).
    pub(super) fn before_line_marks(&mut self) {
        if !self.bookmarks.is_empty() || !self.line_colors.is_empty() {
            self.shift_bookmarks();
        }
    }

    /// Depois de trocar a cobertura ou as notas: elas valem para o texto de agora (o que vier
    /// depois anda com elas), e a troca vinda de fora não é aviso de edição.
    pub(super) fn after_line_marks(&mut self) {
        if self.marks_key.get() != self.text_key() {
            self.sync_marks();
        }
        self.line_marks_moved = false;
    }

    /// Os marcadores valem para o texto de agora (guarda uma cópia, para acompanhar uma troca
    /// feita por fora).
    fn sync_marks(&mut self) {
        self.marks_text = self.text.clone();
        self.marks_key.set(self.text_key());
    }

    /// As teclas dos marcadores; `true` se tratou.
    pub(super) fn marks_key(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) -> bool {
        let m = event.modifiers;
        let ctrl = m.ctrl || m.meta;
        let Key::Char(c) = event.key else { return false };
        let changed = match (ctrl, m.shift, m.alt, digit_of(c)) {
            (true, true, false, Some(n)) => {
                self.toggle_numbered_bookmark(n);
                true
            }
            (true, false, false, Some(n)) => {
                if self.go_to_bookmark(n) {
                    self.activity(ctx);
                }
                ctx.set_handled();
                return true;
            }
            _ if ctrl && m.alt && !m.shift && c == 'k' => {
                self.toggle_bookmark();
                true
            }
            _ if ctrl && !m.alt && !m.shift && c.eq_ignore_ascii_case(&'b') => {
                self.toggle_next_bookmark();
                true
            }
            _ if ctrl && m.alt && !m.shift && (c == 'l' || c == 'j') => {
                if self.go_to_next_bookmark(c == 'l') {
                    self.activity(ctx);
                }
                ctx.set_handled();
                return true;
            }
            _ => return false,
        };
        if changed {
            ctx.fire("on_bookmarks_change", EventArgs::None);
            ctx.repaint();
        }
        ctx.set_handled();
        true
    }

    /// O marcador da linha `line` na calha: a etiqueta com o número (ou vazia), à esquerda.
    pub(super) fn paint_bookmark(&self, canvas: &mut dyn Canvas, line: usize, x: f32, y: f32, lh: f32, style: &TextStyle, color: aylis_core::Color) {
        let Some(mark) = self.bookmarks.iter().find(|m| m.line == line) else { return };
        let h = (lh * 0.72).min(16.0);
        let tag = RectF::new(x + 2.0, y + (lh - h) / 2.0, h * 0.9, h);
        canvas.fill_rect(tag, 2.0, &Brush::Solid(color));
        if let Some(n) = mark.number {
            let mut s = style.clone();
            s.font.size = (h * 0.75).max(8.0);
            s.color = aylis_core::Color::WHITE;
            s.h_align = TextAlign::Center;
            s.v_align = TextAlign::Center;
            canvas.draw_text(&n.to_string(), tag, &s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memo(text: &str) -> Memo {
        let mut m = Memo::default();
        m.text = text.into();
        m
    }

    #[test]
    fn numbered_marks_move_and_toggle() {
        let mut m = memo("a\nb\nc\nd");
        m.go_to_line(1);
        m.toggle_numbered_bookmark(3);
        m.go_to_line(2);
        m.toggle_numbered_bookmark(3);
        assert_eq!(m.bookmarks(), &[Bookmark { line: 2, number: Some(3) }]);
        m.toggle_numbered_bookmark(3);
        assert!(m.bookmarks().is_empty());
        // Uma linha, um marcador: o último número dado a ela.
        m.toggle_numbered_bookmark(1);
        m.toggle_numbered_bookmark(2);
        assert_eq!(m.bookmarks(), &[Bookmark { line: 2, number: Some(2) }]);
        assert_eq!(digit_of('!'), Some(1));
        assert_eq!(digit_of(')'), Some(0));
    }

    #[test]
    fn ctrl_b_takes_the_next_free_number_or_removes() {
        let mut m = memo(&(0..12).map(|i| i.to_string()).collect::<Vec<_>>().join("\n"));
        let numbers = |m: &Memo| m.bookmarks().iter().map(|b| (b.line, b.number)).collect::<Vec<_>>();
        m.go_to_line(2);
        m.toggle_next_bookmark();
        m.go_to_line(5);
        m.toggle_next_bookmark();
        assert_eq!(numbers(&m), vec![(2, Some(1)), (5, Some(2))], "começa pelo 1, depois o 2");
        // Em cima de um marcador: tira.
        m.go_to_line(2);
        m.toggle_next_bookmark();
        assert_eq!(numbers(&m), vec![(5, Some(2))]);
        // O 1 ficou livre: é o próximo.
        m.go_to_line(7);
        m.toggle_next_bookmark();
        assert_eq!(numbers(&m), vec![(5, Some(2)), (7, Some(1))]);
        // Depois do 9 vem o 0; com os dez em uso, um sem número.
        for line in [0, 1, 3, 4, 6, 8, 9, 10] {
            m.go_to_line(line);
            m.toggle_next_bookmark();
        }
        assert_eq!(m.bookmarks().iter().find(|b| b.line == 10).and_then(|b| b.number), Some(0));
        m.go_to_line(11);
        m.toggle_next_bookmark();
        assert_eq!(m.bookmarks().iter().find(|b| b.line == 11).map(|b| b.number), Some(None));
    }

    #[test]
    fn ctrl_b_mark_follows_the_next_edit() {
        // O texto mudou antes de existir marcador: o Ctrl+B tem de partir do texto de agora.
        let mut m = memo("a\nb");
        m.text = "a\nb\nc\nd".into();
        m.go_to_line(3);
        m.toggle_next_bookmark();
        m.text = "nova\na\nb\nc\nd".into();
        m.shift_bookmarks();
        assert_eq!(m.bookmarks(), &[Bookmark { line: 4, number: Some(1) }]);
    }

    #[test]
    fn marks_follow_inserted_and_deleted_lines() {
        let mut m = memo("a\nb\nc\nd");
        m.set_bookmarks(vec![Bookmark { line: 0, number: None }, Bookmark { line: 3, number: Some(1) }]);
        m.text = "a\nnova\noutra\nb\nc\nd".into();
        m.shift_bookmarks();
        assert_eq!(m.bookmarks().iter().map(|b| b.line).collect::<Vec<_>>(), vec![0, 5]);
        m.text = "a\nd".into();
        m.shift_bookmarks();
        assert_eq!(m.bookmarks().iter().map(|b| b.line).collect::<Vec<_>>(), vec![0, 1]);
    }

    fn coverage(m: &Memo) -> Vec<(usize, LineMark)> {
        m.line_marks()
    }

    fn notes(m: &Memo) -> Vec<usize> {
        m.line_notes().iter().map(|(l, _)| *l).collect()
    }

    /// A cobertura e as notas (linhas a partir de 1) andam com as linhas inseridas e apagadas
    /// acima delas, pelo mesmo caminho dos marcadores, e avisam (`take_line_marks_moved`).
    #[test]
    fn coverage_and_notes_follow_inserted_and_deleted_lines() {
        let mut m = memo("fn a() {\n    x();\n}\nfn b() {\n    y();\n}");
        m.set_line_marks([(2, LineMark::Hit), (5, LineMark::Missed)]);
        m.set_line_notes(vec![(4, "3×".into())]);
        assert!(!m.take_line_marks_moved(), "a troca vinda de fora não é aviso");
        // Duas linhas novas no topo: tudo desce duas.
        m.text = "// um\n// dois\nfn a() {\n    x();\n}\nfn b() {\n    y();\n}".into();
        m.shift_bookmarks();
        assert_eq!(coverage(&m), vec![(4, LineMark::Hit), (7, LineMark::Missed)]);
        assert_eq!(notes(&m), vec![6]);
        assert!(m.take_line_marks_moved());
        // Apagar as duas de novo: voltam.
        m.text = "fn a() {\n    x();\n}\nfn b() {\n    y();\n}".into();
        m.shift_bookmarks();
        assert_eq!(coverage(&m), vec![(2, LineMark::Hit), (5, LineMark::Missed)]);
        assert_eq!(notes(&m), vec![4]);
        // Apagar o `fn a` inteiro (as linhas 1 a 3): a marca dele sai, as de baixo sobem.
        m.text = "fn b() {\n    y();\n}".into();
        m.shift_bookmarks();
        assert_eq!(coverage(&m), vec![(2, LineMark::Missed)]);
        assert_eq!(notes(&m), vec![1]);
    }

    /// A linha editada perde a marca (não é mais a que rodou), também sem mudar o número de
    /// linhas; as outras ficam.
    #[test]
    fn the_edited_line_loses_its_coverage_mark() {
        let mut m = memo("fn a() {\n    x();\n    y();\n}");
        m.set_line_marks([(1, LineMark::Hit), (2, LineMark::Hit), (3, LineMark::Missed)]);
        m.set_line_notes(vec![(1, "2×".into())]);
        m.text = "fn a() {\n    x(1);\n    y();\n}".into();
        m.shift_bookmarks();
        assert_eq!(coverage(&m), vec![(1, LineMark::Hit), (3, LineMark::Missed)]);
        assert_eq!(notes(&m), vec![1], "a nota de outra linha fica");
        assert!(m.take_line_marks_moved());
        // Editar a linha da nota (o cabeçalho do handler) tira a nota.
        m.text = "fn a(v: i32) {\n    x(1);\n    y();\n}".into();
        m.shift_bookmarks();
        assert!(notes(&m).is_empty());
        assert_eq!(coverage(&m), vec![(3, LineMark::Missed)]);
    }

    /// Pelo caminho das edições do próprio editor (`apply_edits` → `splice_raw`, o das teclas):
    /// inserir uma linha acima anda com as marcas; digitar na linha marcada a tira.
    #[test]
    fn coverage_follows_the_editor_own_edits() {
        let mut m = memo("a\nb\nc\nd");
        m.set_line_marks([(3, LineMark::Hit), (4, LineMark::Missed)]);
        // Uma linha nova no começo (antes do `a`).
        assert!(m.apply_edits(vec![(0, 0, "nova\n".into())], 0.0));
        assert_eq!(m.text.to_string(), "nova\na\nb\nc\nd");
        assert_eq!(coverage(&m), vec![(4, LineMark::Hit), (5, LineMark::Missed)]);
        assert!(m.take_line_marks_moved());
        // Um caractere no fim do `c` (a linha 4 agora): ela perde a marca, a 5 fica.
        let at = "nova\na\nb\nc".chars().count();
        assert!(m.apply_edits(vec![(at, at, "!".into())], 1.0));
        assert_eq!(coverage(&m), vec![(5, LineMark::Missed)]);
        // Apagar a linha `a` inteira (com a quebra): a 5 sobe para a 4.
        assert!(m.apply_edits(vec![(5, 7, String::new())], 2.0));
        assert_eq!(m.text.to_string(), "nova\nb\nc!\nd");
        assert_eq!(coverage(&m), vec![(4, LineMark::Missed)]);
        // Com marcadores também, os dois andam juntos.
        m.set_bookmarks(vec![Bookmark { line: 3, number: Some(1) }]);
        assert!(m.apply_edits(vec![(0, 0, "x\n".into())], 3.0));
        assert_eq!(m.bookmarks(), &[Bookmark { line: 4, number: Some(1) }]);
        assert_eq!(coverage(&m), vec![(5, LineMark::Missed)]);
    }

    #[test]
    fn next_and_previous_wrap_around() {
        let mut m = memo("0\n1\n2\n3\n4");
        m.set_bookmarks(vec![Bookmark { line: 1, number: None }, Bookmark { line: 3, number: None }]);
        m.go_to_line(2);
        m.go_to_next_bookmark(true);
        assert_eq!(m.caret_line(), 4);
        m.go_to_next_bookmark(true);
        assert_eq!(m.caret_line(), 2);
        m.go_to_next_bookmark(false);
        assert_eq!(m.caret_line(), 4);
    }
}
