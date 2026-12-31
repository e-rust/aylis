//! Listas: ListBox, RadioGroup, ListView e TreeView.
//!
//! As listas são virtualizadas: só as linhas visíveis são pintadas, então 100 mil itens
//! custam o mesmo que 10. Os itens vêm de `items` (no ListBox, a lista de textos; no ListView e
//! no TreeView, a lista de registros em JSON) ou da API de cada controle.

use std::cell::Cell;

use aylis_core::{
    Brush, Canvas, Component, ControlBase, CursorShape, EventArgs, EventCtx, Image, Key, KeyEvent, PaintCtx, PointF,
    PointerButton, PointerEvent, PointerKind, RectF, Stroke, TextAlign, WheelEvent, properties,
};
use aylis_core::automation::{AccessItem, ItemAction, ItemRole};

use crate::leaf_control;
use crate::records::{is_default, parse_list, to_json};

/// Rolagem vertical de uma lista: deslocamento em pixels, com o limite calculado na pintura.
#[derive(Default)]
struct Rows {
    /// A rolagem (limitada ao máximo na pintura: a lista que encolheu não fica com a rolagem
    /// velha, que deslocava o hover e o clique algumas linhas para baixo).
    offset: Cell<f32>,
    /// Altura visível e o máximo de rolagem (da última pintura).
    view: Cell<f32>,
    max: Cell<f32>,
    /// A área das linhas na última pintura (para achar a barra no clique).
    area: Cell<RectF>,
    /// Arrastando a barra: onde ela foi pega (distância do topo dela).
    drag: Option<f32>,
    /// O mouse sobre o polegar (o `hover` do estilo `ScrollBar`).
    hover: Cell<bool>,
}

/// Largura da faixa da barra que aceita o clique (a barra pintada é mais fina).
const BAR_HIT: f32 = 12.0;

impl Rows {
    /// A barra de rolagem (topo e altura), se há o que rolar.
    fn bar(&self) -> Option<(f32, f32)> {
        let (view, max, area) = (self.view.get(), self.max.get(), self.area.get());
        if max <= 0.5 || view <= 0.0 {
            return None;
        }
        let h = (view * view / (view + max)).max(24.0);
        Some((area.y + (view - h) * (self.offset.get() / max).clamp(0.0, 1.0), h))
    }

    /// Clique na faixa da barra: pega a barra (fora dela, a barra pula para o clique). `true`
    /// se o clique era da barra.
    fn bar_down(&mut self, at: PointF) -> bool {
        let Some((top, h)) = self.bar() else { return false };
        if at.x < self.area.get().right() - BAR_HIT {
            return false;
        }
        let grab = if at.y >= top && at.y <= top + h { at.y - top } else { h / 2.0 };
        self.drag = Some(grab);
        self.bar_move(at);
        true
    }

    /// Arrastando a barra: rola junto. `true` se estava arrastando.
    fn bar_move(&mut self, at: PointF) -> bool {
        let (Some(grab), Some((_, h))) = (self.drag, self.bar()) else { return false };
        let (area, view, max) = (self.area.get(), self.view.get(), self.max.get());
        let room = (view - h).max(1.0);
        self.offset.set(((at.y - grab - area.y) / room).clamp(0.0, 1.0) * max);
        true
    }

    /// O mouse passando: guarda se está sobre o polegar. `true` se mudou (repintar).
    fn bar_hover(&self, at: Option<PointF>) -> bool {
        let over = at.is_some_and(|at| {
            at.x >= self.area.get().right() - BAR_HIT && self.bar().is_some_and(|(top, h)| at.y >= top && at.y <= top + h)
        });
        self.hover.replace(over) != over
    }

    fn bar_up(&mut self) -> bool {
        self.drag.take().is_some()
    }

    /// Pinta a barrinha de rolagem (só quando há o que rolar).
    fn paint_bar(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, area: RectF) {
        self.area.set(area);
        let Some((y, h)) = self.bar() else { return };
        // A barra pelo tema (`ScrollBar` e o `scroll_bar` do estilo); sem ele, a barrinha fina
        // de antes (3 px, a 2 px da borda).
        let muted = ctx.theme.color("text_muted");
        let look = crate::scroll_bar::resolve(ctx, self.drag.is_some() || self.hover.get(), crate::scroll_bar::Defaults {
            width: 3.0,
            track: None,
            thumb: muted.with_opacity(if self.drag.is_some() { 0.7 } else { 0.45 }),
        });
        let w = look.width.clamp(0.0, BAR_HIT);
        let right = area.right() - 2.0;
        let track = RectF::new(right - w, area.y, w, area.height);
        let bar = RectF::new(right - w, y + 2.0, w, h - 4.0);
        look.paint(canvas, Some(track), bar, w / 2.0);
    }

    fn scroll(&mut self, event: &WheelEvent, row: f32) -> bool {
        let dy = if event.touch { event.delta.y } else { event.delta.y.signum() * row * 3.0 };
        let next = (self.offset.get() - dy).clamp(0.0, self.max.get());
        if (next - self.offset.get()).abs() < 0.5 {
            return false; // no limite: a roda passa para quem está fora
        }
        self.offset.set(next);
        true
    }

    /// Rola para a linha `index` ficar visível.
    fn reveal(&mut self, index: usize, row: f32) {
        let top = index as f32 * row;
        let view = self.view.get();
        if top < self.offset.get() {
            self.offset.set(top);
        } else if view > 0.0 && top + row > self.offset.get() + view {
            self.offset.set(top + row - view);
        }
    }

    fn update(&self, count: usize, row: f32, view: f32) -> f32 {
        self.view.set(view);
        let max = (count as f32 * row - view).max(0.0);
        self.max.set(max);
        // Gravada, não só devolvida: o mouse e o clique contam a linha com ela.
        let offset = self.offset.get().min(max);
        self.offset.set(offset);
        offset
    }

    fn page(&self, row: f32) -> usize {
        ((self.view.get() / row) as usize).max(1)
    }

    /// As linhas entregues ao leitor de tela e à automação: todas até [`ACCESS_ALL`]; numa lista
    /// maior, só as visíveis, como no grid (200 mil itens custavam 46 ms por atualização).
    fn access_range(&self, count: usize, row: f32) -> std::ops::Range<usize> {
        if count <= ACCESS_ALL {
            return 0..count;
        }
        let first = ((self.offset.get() / row) as usize).min(count - 1);
        let rows = (self.view.get() / row).ceil() as usize + 1;
        first..(first + rows).min(count)
    }

    /// Onde a linha `index` está, no controle (`None`: fora da parte visível).
    fn line_rect(&self, index: usize, row: f32, width: f32) -> Option<RectF> {
        let y = 1.0 + index as f32 * row - self.offset.get();
        let view = self.view.get();
        (y + row > 0.0 && (view <= 0.0 || y < view)).then(|| RectF::new(2.0, y, width - 4.0, row))
    }
}

/// Até este tamanho, a lista entrega todos os itens à acessibilidade e à automação.
const ACCESS_ALL: usize = 1000;
/// Quanto dura a busca por letras: passado este tempo (s), a próxima letra começa outra.
const TYPE_AHEAD: f64 = 1.0;

/// Moldura padrão (fundo e borda do estilo).
fn frame(canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) -> RectF {
    let s = ctx.style;
    canvas.fill_rect(ctx.rect, s.radius, &Brush::Solid(s.fill));
    if s.border_width > 0.0 && !s.border_color.is_transparent() {
        canvas.stroke_rect(ctx.rect, s.radius, &Stroke::new(s.border_color, s.border_width));
    }
    ctx.rect.inflate(-ctx.style.border_width.max(1.0))
}

/// Navegação por teclado comum: devolve o novo índice.
fn key_index(key: Key, current: i64, count: usize, page: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let last = count as i64 - 1;
    let i = match key {
        Key::Up => (current - 1).max(0),
        Key::Down => (current + 1).min(last),
        Key::Home => 0,
        Key::End => last,
        Key::PageUp => (current - page as i64).max(0),
        Key::PageDown => (current + page as i64).min(last),
        _ => return None,
    };
    Some(i.max(0) as usize)
}

// ---------------------------------------------------------------------------
// ListBox

/// Lista de opções: `items` são os itens e `item_index`, o
/// escolhido. Setas, Home/End, PageUp/PageDown e a roda navegam; `on_change` traz o texto
/// e `on_dbl_click` funciona como sempre.
///
/// Com `multi_select` (no modo estendido do Windows): o clique
/// escolhe um, Ctrl+clique marca/desmarca, Shift+clique e Shift+setas estendem, Ctrl+A
/// seleciona tudo e Ctrl+Espaço alterna o atual. `selected` guarda os índices ("1;4;5") e
/// `on_change` traz os textos selecionados separados por `;`. `item_index` é o item atual. Com
/// `drag_select`, arrastar o mouse pela lista estende a seleção.
///
/// Digitar vai ao item que começa pelas letras (sem diferenciar maiúsculas nem acentos); a mesma
/// letra repetida passa pelos que começam por ela.
pub struct ListBox {
    pub base: ControlBase,
    /// Os itens.
    pub items: Vec<String>,
    /// O item escolhido (o atual, com `multi_select`), a partir de 0; -1: nenhum.
    pub item_index: i64,
    /// Altura de cada linha, em pontos.
    pub item_height: f32,
    /// Escolhe vários (Ctrl+clique, Shift+clique, Ctrl+A); os escolhidos ficam em `selected`.
    pub multi_select: bool,
    /// Os índices escolhidos com `multi_select`, separados por `;` (`"1;4;5"`); vazio: nenhum.
    pub selected: String,
    /// Com `multi_select`: arrastar o mouse apertado estende a seleção até o item sob ele (uma
    /// lista `draggable` leva o item, e não estende).
    pub drag_select: bool,
    list: Vec<String>,
    marks: Vec<bool>,
    anchor: Option<usize>,
    /// O arrasto do `drag_select` em curso: as marcas de quando apertou.
    selecting: Option<Vec<bool>>,
    /// As letras da busca e a hora da última.
    typed: (String, f64),
    rows: Rows,
    hovered: Option<usize>,
    /// O efeito de fim da rolagem no toque (`auto`: o do sistema; veja `aylis_core::overscroll`).
    pub overscroll: aylis_core::Overscroll,
}

impl Default for ListBox {
    fn default() -> Self {
        let mut base = ControlBase::new(200.0, 160.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self { overscroll: aylis_core::Overscroll::Auto,
            base,
            items: Vec::new(),
            item_index: -1,
            item_height: 28.0,
            multi_select: false,
            selected: String::new(),
            drag_select: false,
            list: Vec::new(),
            marks: Vec::new(),
            anchor: None,
            selecting: None,
            typed: (String::new(), 0.0),
            rows: Rows::default(),
            hovered: None,
        }
    }
}

impl ListBox {
    pub fn new(items: &[&str]) -> Self {
        let mut l = Self::default();
        l.set_items(&items.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        l
    }

    /// Troca os itens.
    pub fn set_items(&mut self, items: &[String]) {
        self.list = items.to_vec();
        self.items = self.list.clone();
        if self.item_index >= self.list.len() as i64 {
            self.item_index = -1;
        }
        self.anchor = self.anchor.filter(|&a| a < self.list.len());
        self.marks.resize(self.list.len(), false);
        self.store_selected();
    }

    pub fn add_item(&mut self, item: &str) {
        self.list.push(item.to_string());
        self.items = self.list.clone();
        self.marks.push(false);
    }

    /// Os índices selecionados (com `multi_select`; sem ele, o `item_index`).
    pub fn selected_indices(&self) -> Vec<usize> {
        if !self.multi_select {
            return usize::try_from(self.item_index).ok().filter(|&i| i < self.list.len()).into_iter().collect();
        }
        self.marks.iter().enumerate().filter(|(_, m)| **m).map(|(i, _)| i).collect()
    }

    /// Os textos selecionados.
    pub fn selected_texts(&self) -> Vec<String> {
        self.selected_indices().into_iter().filter_map(|i| self.list.get(i).cloned()).collect()
    }

    pub fn is_selected(&self, index: usize) -> bool {
        if self.multi_select { self.marks.get(index).copied().unwrap_or(false) } else { index as i64 == self.item_index }
    }

    /// Marca ou desmarca um item (com `multi_select`).
    pub fn set_selected(&mut self, index: usize, on: bool) {
        if let Some(m) = self.marks.get_mut(index) {
            *m = on;
            self.store_selected();
        }
    }

    pub fn select_all(&mut self) {
        self.marks.iter_mut().for_each(|m| *m = true);
        self.store_selected();
    }

    pub fn clear_selection(&mut self) {
        self.marks.iter_mut().for_each(|m| *m = false);
        self.store_selected();
    }

    fn store_selected(&mut self) {
        self.selected = self.marks.iter().enumerate().filter(|(_, m)| **m).map(|(i, _)| i.to_string()).collect::<Vec<_>>().join(";");
    }

    pub fn item_list(&self) -> &[String] {
        &self.list
    }

    pub fn count(&self) -> usize {
        self.list.len()
    }

    /// Texto do item escolhido.
    pub fn text(&self) -> &str {
        usize::try_from(self.item_index).ok().and_then(|i| self.list.get(i)).map_or("", String::as_str)
    }

    fn sync(&mut self, name: &str) {
        if name == "items" {
            self.list = self.items.clone();
        }
        if self.item_index >= self.list.len() as i64 {
            self.item_index = -1;
        }
        // A âncora do Shift+clique não fica depois do fim (os itens podem ter diminuído).
        self.anchor = self.anchor.filter(|&a| a < self.list.len());
        self.marks.resize(self.list.len(), false);
        if name == "selected" {
            self.marks.iter_mut().for_each(|m| *m = false);
            for i in self.selected.split(';').filter_map(|s| s.trim().parse::<usize>().ok()) {
                if let Some(m) = self.marks.get_mut(i) {
                    *m = true;
                }
            }
            self.store_selected();
        }
        // O item escolhido pelo código aparece, como o escolhido pelo teclado.
        if name == "item_index" && self.item_index >= 0 {
            let row = self.row();
            self.rows.reveal(self.item_index as usize, row);
        }
    }

    /// Seleção múltipla: `toggle` (Ctrl) alterna; `extend` (Shift) vai da âncora até `index`.
    fn select_multi(&mut self, ctx: &mut EventCtx<'_>, index: usize, toggle: bool, extend: bool) {
        if index >= self.marks.len() {
            return;
        }
        if extend {
            let anchor = self.anchor.filter(|&a| a < self.marks.len()).unwrap_or(index);
            if !toggle {
                self.marks.iter_mut().for_each(|m| *m = false);
            }
            for i in anchor.min(index)..=anchor.max(index) {
                self.marks[i] = true;
            }
        } else if toggle {
            self.marks[index] = !self.marks[index];
            self.anchor = Some(index);
        } else {
            self.marks.iter_mut().for_each(|m| *m = false);
            self.marks[index] = true;
            self.anchor = Some(index);
        }
        self.item_index = index as i64;
        self.store_selected();
        ctx.fire("on_change", EventArgs::Text(self.selected_texts().join(";")));
        let row = self.row();
        self.rows.reveal(index, row);
        ctx.repaint();
    }

    fn row(&self) -> f32 {
        self.item_height.max(12.0)
    }

    fn index_at(&self, y: f32) -> Option<usize> {
        let i = ((y - 1.0 + self.rows.offset.get()) / self.row()) as usize;
        (y >= 0.0 && i < self.list.len()).then_some(i)
    }

    /// O arrasto do `drag_select` até a altura `y`: a faixa da âncora até o item (acima e abaixo
    /// da lista, o primeiro e o último à vista, que rolam) fica como o item apertado ficou, e o
    /// resto como estava.
    fn drag_to(&mut self, ctx: &mut EventCtx<'_>, y: f32) {
        let Some(before) = &self.selecting else { return };
        let Some(anchor) = self.anchor.filter(|&a| a < self.marks.len()) else { return };
        if before.len() != self.marks.len() {
            return; // a lista mudou no meio do arrasto
        }
        let at = ((y - 1.0 + self.rows.offset.get()) / self.row()).max(0.0) as usize;
        let index = at.min(self.list.len() - 1);
        if index as i64 == self.item_index {
            return;
        }
        let on = before[anchor];
        self.marks.clone_from(before);
        self.marks[anchor.min(index)..=anchor.max(index)].fill(on);
        self.item_index = index as i64;
        self.store_selected();
        ctx.fire("on_change", EventArgs::Text(self.selected_texts().join(";")));
        let row = self.row();
        self.rows.reveal(index, row);
        ctx.repaint();
    }

    /// Mais uma letra da busca: o item que começa pelo digitado, a partir do atual (dando a
    /// volta). A mesma letra repetida ("aaa") vai ao próximo que começa por ela.
    fn type_ahead(&mut self, letter: char, now: f64) -> Option<usize> {
        if now - self.typed.1 > TYPE_AHEAD {
            self.typed.0.clear();
        }
        self.typed.0.push(letter);
        self.typed.1 = now;
        let query = aylis_core::text::fold(&self.typed.0);
        let first = query.chars().next()?;
        let repeated = query.chars().all(|c| c == first);
        let query = if repeated { first.to_string() } else { query };
        let (count, size) = (self.list.len(), query.chars().count());
        let current = usize::try_from(self.item_index).ok();
        // Uma letra só anda para o próximo; mais letras ainda podem ser o próprio item atual.
        let from = current.map_or(0, |c| if repeated { c + 1 } else { c });
        (0..count).map(|i| (from + i) % count).find(|&i| {
            let start: String = self.list[i].chars().take(size).collect();
            aylis_core::text::fold(&start).starts_with(&query)
        })
    }

    fn choose(&mut self, ctx: &mut EventCtx<'_>, index: usize) {
        if index as i64 != self.item_index {
            self.item_index = index as i64;
            ctx.fire("on_change", EventArgs::Text(self.text().to_string()));
        }
        let row = self.row();
        self.rows.reveal(index, row);
        ctx.repaint();
    }
}

impl Component for ListBox {
    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn drag_drop(&self) -> Option<&dyn aylis_core::DragDrop> {
        Some(self)
    }

    fn drag_drop_mut(&mut self) -> Option<&mut dyn aylis_core::DragDrop> {
        Some(self)
    }

    /// Rola só na vertical (o fim da rolagem estica só em cima e embaixo).
    fn scroll_axes(&self) -> (bool, bool) {
        (false, true)
    }

    // O `on_change` do valor mudado pelo código leva o mesmo que o do usuário.
    fn change_args(&self, _name: &str, _value: &aylis_core::PropValue) -> Option<EventArgs> {
        Some(EventArgs::Text(if self.multi_select { self.selected_texts().join(";") } else { self.text().to_string() }))
    }

    leaf_control!("ListBox");

    // Arrastar da lista leva o item escolhido (o texto), sem handler.

    properties! {
        overscroll: aylis_core::Overscroll => "Behavior",
        items: Vec<String> => "Data",
        item_index: i64 [index(count)] => "Data",
        item_height: f32 [min(0.0), max(10000.0)] => "Appearance",
        multi_select: bool => "Behavior",
        selected: String as NumberList => "Data",
        drag_select: bool => "Behavior";
        events: on_change: String;
        on_set: sync
    }

    // As linhas para leitores de tela e automação (as fora da parte visível, sem posição).

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button == PointerButton::Primary {
            if self.rows.bar_down(event.position) {
                ctx.repaint();
                return;
            }
            if let Some(i) = self.index_at(event.position.y) {
                if self.multi_select {
                    self.select_multi(ctx, i, event.modifiers.ctrl, event.modifiers.shift);
                    // O dedo rola a lista, e o item `draggable` sai dela.
                    if self.drag_select && event.kind != PointerKind::Touch && !self.base.draggable() {
                        self.selecting = Some(self.marks.clone());
                    }
                } else {
                    self.choose(ctx, i);
                }
            }
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, _event: &PointerEvent) {
        self.selecting = None;
        if self.rows.bar_up() {
            ctx.repaint();
        }
    }

    fn pointer_cancel(&mut self, _ctx: &mut EventCtx<'_>) {
        self.selecting = None;
        self.rows.bar_up();
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.rows.bar_move(event.position) {
            ctx.repaint();
            return;
        }
        if self.selecting.is_some() {
            self.drag_to(ctx, event.position.y);
        }
        if self.rows.bar_hover(Some(event.position)) {
            ctx.repaint();
        }
        let h = self.index_at(event.position.y);
        if h != self.hovered {
            self.hovered = h;
            ctx.repaint();
        }
    }

    fn pointer_leave(&mut self, ctx: &mut EventCtx<'_>) {
        self.hovered = None;
        self.rows.bar_hover(None);
        ctx.repaint();
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        let row = self.row();
        if self.rows.scroll(event, row) {
            ctx.repaint();
            ctx.set_handled();
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let page = self.rows.page(self.row());
        // As letras procuram o item; o espaço só no meio de uma busca ("São P").
        let letter = match event.key {
            Key::Char(c) if c != ' ' && !c.is_control() => Some(c),
            Key::Char(' ') | Key::Space if !self.typed.0.is_empty() && ctx.ui.time() - self.typed.1 <= TYPE_AHEAD => Some(' '),
            _ => None,
        };
        let m = event.modifiers;
        if let Some(c) = letter.filter(|_| !m.ctrl && !m.alt && !m.meta && !self.list.is_empty()) {
            let now = ctx.ui.time();
            if let Some(i) = self.type_ahead(c, now) {
                if self.multi_select {
                    self.select_multi(ctx, i, false, false);
                } else {
                    self.choose(ctx, i);
                }
                ctx.set_handled();
            }
            return;
        }
        if self.multi_select && !self.list.is_empty() {
            match event.key {
                Key::Char('a') | Key::Char('A') if event.modifiers.ctrl => {
                    self.select_all();
                    ctx.fire("on_change", EventArgs::Text(self.selected_texts().join(";")));
                    ctx.repaint();
                    ctx.set_handled();
                    return;
                }
                Key::Space | Key::Char(' ') if event.modifiers.ctrl => {
                    let i = usize::try_from(self.item_index).unwrap_or(0).min(self.list.len() - 1);
                    self.select_multi(ctx, i, true, false);
                    ctx.set_handled();
                    return;
                }
                _ => {}
            }
            if let Some(i) = key_index(event.key, self.item_index, self.list.len(), page) {
                self.select_multi(ctx, i, false, event.modifiers.shift);
                ctx.set_handled();
            }
            return;
        }
        if let Some(i) = key_index(event.key, self.item_index, self.list.len(), page) {
            self.choose(ctx, i);
            ctx.set_handled();
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let area = frame(canvas, ctx);
        let row = self.row();
        let offset = self.rows.update(self.list.len(), row, area.height);
        canvas.save();
        canvas.clip_rect(area);
        let mut text = ctx.text_style();
        text.h_align = TextAlign::Leading;
        let first = (offset / row) as usize;
        let theme = ctx.theme;
        for i in first..self.list.len() {
            let y = area.y + i as f32 * row - offset;
            if y > area.bottom() {
                break;
            }
            let line = RectF::new(area.x + 2.0, y, area.width - 4.0, row);
            let selected = self.is_selected(i);
            // Na seleção múltipla, o item atual tem um contorno.
            if self.multi_select && i as i64 == self.item_index && ctx.state.focused {
                canvas.stroke_rect(line.inflate(-1.0), 4.0, &Stroke::new(theme.color("primary"), 1.5));
            }
            if selected {
                let color = if ctx.state.focused { theme.color("primary") } else { theme.color("primary").with_opacity(0.35) };
                canvas.fill_rect(line.inflate(-1.0), 4.0, &Brush::Solid(color));
            } else if Some(i) == self.hovered {
                canvas.fill_rect(line.inflate(-1.0), 4.0, &Brush::Solid(theme.color("hover_overlay")));
            }
            let mut style = text.clone();
            if selected && ctx.state.focused {
                style.color = theme.color("on_primary");
            }
            canvas.draw_text(&self.list[i], RectF::new(line.x + 8.0, line.y, line.width - 16.0, row), &style);
        }
        self.rows.paint_bar(canvas, ctx, area);
        canvas.restore();
    }
}

impl aylis_core::AccessibleItems for ListBox {
    fn access_items(&self, _: &aylis_core::Ui, _: aylis_core::ComponentId) -> Vec<AccessItem> {
        let (row, width) = (self.row(), self.base.bounds().width);
        self.rows
            .access_range(self.list.len(), row)
            .map(|i| {
                let mut item = AccessItem::new(ItemRole::ListItem, self.list[i].clone()).selected(self.is_selected(i));
                item.rect = self.rows.line_rect(i, row, width);
                item.row = Some(i);
                item
            })
            .collect()
    }

    /// A lista grande entrega só as linhas à vista: o total vai aqui.
    fn access_table_size(&self, _: &aylis_core::Ui) -> Option<(usize, usize)> {
        (self.list.len() > ACCESS_ALL).then_some((self.list.len(), 1))
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: ItemAction) -> bool {
        let row = self.row();
        let Some(index) = self.rows.access_range(self.list.len(), row).nth(index) else { return false };
        if self.multi_select {
            self.select_multi(ctx, index, true, false);
        } else {
            self.choose(ctx, index);
        }
        true
    }
}

impl aylis_core::DragDrop for ListBox {
    fn drag_item(&self, _ui: &aylis_core::Ui) -> Option<(String, String)> {
        let item = self.item_list().get(usize::try_from(self.item_index).ok()?)?.clone();
        Some((item.clone(), item))
    }
}

// ---------------------------------------------------------------------------
// RadioGroup

/// Grupo de opções exclusivas com título e moldura. `items`
/// são as opções, `item_index` a escolhida, `columns` colunas. `on_change` traz o texto. As de
/// `disabled_items` ficam apagadas: o clique não as escolhe e as setas passam por cima.
pub struct RadioGroup {
    pub base: ControlBase,
    /// O título na moldura.
    pub caption: String,
    /// As opções.
    pub items: Vec<String>,
    /// A opção escolhida, a partir de 0; -1: nenhuma.
    pub item_index: i64,
    /// Em quantas colunas as opções se distribuem.
    pub columns: u32,
    /// Os índices das opções desligadas (`["1", "3"]`): aparecem apagadas e não são escolhidas.
    pub disabled_items: Vec<String>,
}

impl Default for RadioGroup {
    fn default() -> Self {
        let mut base = ControlBase::new(200.0, 120.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self { base, caption: String::new(), items: Vec::new(), item_index: -1, columns: 1, disabled_items: Vec::new() }
    }
}

const RADIO_TOP: f32 = 26.0;
const RADIO_ROW: f32 = 28.0;

impl RadioGroup {
    pub fn new(caption: &str, items: &[&str]) -> Self {
        Self { caption: caption.into(), items: aylis_core::texts(items.iter().copied()), ..Default::default() }
    }

    fn item_count(&self) -> usize {
        self.items.len()
    }

    /// A opção `index` pode ser escolhida (não está em `disabled_items`).
    pub fn item_enabled(&self, index: usize) -> bool {
        !self.disabled_items.iter().any(|s| s.trim().parse::<usize>() == Ok(index))
    }

    /// Liga ou desliga a opção `index`.
    pub fn set_item_enabled(&mut self, index: usize, enabled: bool) {
        let mut off: Vec<usize> = self.disabled_items.iter().filter_map(|s| s.trim().parse().ok()).filter(|&i| i != index).collect();
        if !enabled {
            off.push(index);
            off.sort_unstable();
        }
        self.disabled_items = off.iter().map(usize::to_string).collect();
    }

    /// A primeira opção que se pode escolher.
    fn first_enabled(&self) -> Option<usize> {
        (0..self.item_count()).find(|&i| self.item_enabled(i))
    }

    /// A opção marcada, lida e pintada: o `item_index` gravado cortado de -1 à última (o form
    /// pode trazer o índice antes dos itens).
    fn current(&self) -> i64 {
        self.item_index.clamp(-1, self.item_count() as i64 - 1)
    }

    pub fn text(&self) -> String {
        usize::try_from(self.current()).ok().and_then(|i| self.items.get(i).cloned()).unwrap_or_default()
    }

    /// Quantas linhas as opções ocupam: com `columns`, elas descem pela primeira coluna e depois
    /// pela seguinte (A C / B D), como nos grupos de opções dos sistemas de mesa.
    fn rows(&self) -> usize {
        let cols = self.columns.max(1) as usize;
        self.item_count().div_ceil(cols).max(1)
    }

    fn cell(&self, index: usize) -> RectF {
        let b = self.base.bounds();
        let cols = self.columns.max(1) as usize;
        let w = (b.width - 24.0) / cols as f32;
        let rows = self.rows();
        let (row, col) = (index % rows, index / rows);
        RectF::new(12.0 + col as f32 * w, RADIO_TOP + row as f32 * RADIO_ROW, w, RADIO_ROW)
    }

    /// A opção para onde a tecla leva, pela posição na tela: ↑/↓ andam na coluna, ←/→ passam à
    /// coluna do lado (na mesma linha); Home e End vão à primeira e à última. Sem opção marcada,
    /// qualquer uma delas marca a primeira. As desligadas são puladas.
    fn key_target(&self, key: &Key) -> Option<usize> {
        let count = self.item_count();
        if count == 0 {
            return None;
        }
        let current = self.current();
        if current < 0 {
            return matches!(key, Key::Up | Key::Down | Key::Left | Key::Right | Key::Home | Key::End).then(|| self.first_enabled()).flatten();
        }
        let (i, rows, last) = (current as usize, self.rows(), count - 1);
        let next = |t: usize| match key {
            Key::Up => t.checked_sub(1).filter(|n| n / rows == i / rows),
            Key::Down => Some(t + 1).filter(|n| *n <= last && n / rows == i / rows),
            Key::Left => t.checked_sub(rows),
            Key::Right => Some(t + rows).filter(|n| *n <= last),
            _ => None,
        };
        let target = match key {
            Key::Up | Key::Down | Key::Left | Key::Right => std::iter::successors(next(i), |&t| next(t)).find(|&t| self.item_enabled(t)),
            Key::Home => self.first_enabled(),
            Key::End => (0..count).rev().find(|&t| self.item_enabled(t)),
            _ => return None,
        };
        Some(target.unwrap_or(i))
    }

    fn choose(&mut self, ctx: &mut EventCtx<'_>, index: usize) {
        if index as i64 != self.item_index && self.item_enabled(index) {
            self.item_index = index as i64;
            ctx.fire("on_change", EventArgs::Text(self.text()));
        }
        ctx.repaint();
    }
}

impl Component for RadioGroup {
    fn layout_hooks(&self) -> Option<&dyn aylis_core::LayoutHooks> {
        Some(self)
    }

    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    // O `on_change` do valor mudado pelo código leva o mesmo que o do usuário.
    fn change_args(&self, _name: &str, _value: &aylis_core::PropValue) -> Option<EventArgs> {
        Some(EventArgs::Text(self.text()))
    }

    leaf_control!("RadioGroup");

    properties! {
        caption: String => "Appearance",
        items: Vec<String> => "Data",
        item_index: i64 [index(item_count)] => "Data",
        columns: u32 [min(1.0), max(64.0)] => "Appearance",
        disabled_items: Vec<String> => "Data";
        events: on_change: String
    }

    // As opções para leitores de tela e automação.

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let count = self.items.len();
        if let Some(i) = (0..count).find(|&i| self.cell(i).contains(event.position)) {
            self.choose(ctx, i);
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if let Some(i) = self.key_target(&event.key) {
            self.choose(ctx, i);
            ctx.set_handled();
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let s = ctx.style;
        let theme = ctx.theme;
        let mut text = ctx.text_style();
        text.h_align = TextAlign::Leading;
        paint_group_frame(canvas, ctx, &self.caption);
        let normal = (theme.color("primary"), theme.color("text_muted"), text.color);
        let marker = usize::try_from(self.current()).ok().or_else(|| self.first_enabled());
        for (i, item) in self.items.iter().enumerate() {
            let cell = self.cell(i);
            // A opção desligada sai apagada (com o grupo desligado, o tema já apaga tudo).
            let fade = if self.item_enabled(i) || ctx.state.disabled { 1.0 } else { 0.4 };
            let (primary, muted) = (normal.0.with_opacity(fade), normal.1.with_opacity(fade));
            text.color = normal.2.with_opacity(fade);
            let dot = RectF::new(cell.x, cell.y + (RADIO_ROW - 18.0) / 2.0, 18.0, 18.0);
            let on = i as i64 == self.current();
            canvas.fill_ellipse(dot, &Brush::Solid(theme.color("surface")));
            canvas.stroke_ellipse(dot, &Stroke::new(if on { primary } else { muted }, 1.5));
            if on {
                canvas.fill_ellipse(dot.inflate(-4.5), &Brush::Solid(primary));
            }
            if ctx.state.focused && marker == Some(i) {
                canvas.stroke_ellipse(dot.inflate(2.0), &Stroke::new(theme.color("focus_ring"), 1.5));
            }
            canvas.draw_text(item, RectF::new(dot.right() + 8.0, cell.y, cell.width - 30.0, RADIO_ROW), &text);
        }
        let _ = s;
    }
}

impl aylis_core::LayoutHooks for RadioGroup {
    /// `auto_size`: a altura que mostra todas as opções (o título e as linhas).
    fn auto_height(&self, _ui: &aylis_core::Ui, _id: aylis_core::ComponentId, _width: f32) -> Option<f32> {
        Some(RADIO_TOP + self.rows() as f32 * RADIO_ROW + 8.0)
    }
}

impl aylis_core::AccessibleItems for RadioGroup {
    fn access_items(&self, _: &aylis_core::Ui, _: aylis_core::ComponentId) -> Vec<AccessItem> {
        self.items.clone()
            .into_iter()
            .enumerate()
            .map(|(i, t)| AccessItem::new(ItemRole::Radio, t).checked(i as i64 == self.current()).selected(i as i64 == self.current()).disabled(!self.item_enabled(i)).rect(self.cell(i)))
            .collect()
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: ItemAction) -> bool {
        if index >= self.items.len() || !self.item_enabled(index) {
            return false;
        }
        self.choose(ctx, index);
        true
    }
}

/// O peso da fonte foi escolhido: no controle, num pai (o `default` herda) ou no estilo do tema.
fn weight_chosen(ctx: &PaintCtx<'_>) -> bool {
    ctx.style.font.weight != aylis_core::FontWeight::default()
        || std::iter::successors(Some(ctx.id), |&c| ctx.ui.parent(c)).any(|c| ctx.ui.control(c).is_some_and(|cb| cb.font().weight.is_some()))
}

/// Moldura com o título no alto (GroupBox, RadioGroup).
pub(crate) fn paint_group_frame(canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, caption: &str) {
    let (caption, at) = crate::mnemonic::caption(caption);
    let caption = caption.as_str();
    let s = ctx.style;
    let r = ctx.rect;
    let top = 10.0;
    let frame = RectF::new(r.x + 0.5, r.y + top, r.width - 1.0, r.height - top - 0.5);
    if !s.fill.is_transparent() {
        canvas.fill_rect(frame, s.radius, &Brush::Solid(s.fill));
    }
    let mut text = ctx.text_style();
    text.h_align = TextAlign::Leading;
    // Um ponto menor e em negrito, a não ser que alguém tenha escolhido a fonte.
    if ctx.ui.control(ctx.id).is_none_or(|c| c.font().size.is_none()) {
        text.font.size = (text.font.size - 1.0).max(9.0);
    }
    if !weight_chosen(ctx) {
        text.font.weight = aylis_core::FontWeight::Bold;
    }
    // O título não passa da moldura: o que não cabe sai com reticências.
    let room = (r.width - 20.0).max(0.0);
    let natural = if caption.is_empty() { 0.0 } else { canvas.measure_text(caption, &text).width + 12.0 };
    let width = natural.min(room);
    let stroke = Stroke::new(s.border_color, s.border_width.max(1.0));
    if width > 0.0 {
        // A borda é desenhada em três recortes, deixando o vão do título.
        let gap = (r.x + 10.0, r.x + 10.0 + width);
        for clip in [
            RectF::new(r.x, r.y, gap.0 - r.x, r.height),
            RectF::new(gap.1, r.y, r.right() - gap.1, r.height),
            RectF::new(r.x, r.y + 20.0, r.width, r.height - 20.0),
        ] {
            canvas.save();
            canvas.clip_rect(clip);
            canvas.stroke_rect(frame, s.radius, &stroke);
            canvas.restore();
        }
        crate::mnemonic::draw_text(canvas, caption, at, RectF::new(r.x + 16.0, r.y, if natural > room { (width - 12.0).max(0.0) } else { width }, 20.0), &text);
    } else {
        canvas.stroke_rect(frame, s.radius, &stroke);
    }
}

// ---------------------------------------------------------------------------
// ListView

/// Um item do ListView.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListItem {
    pub text: String,
    /// Texto menor embaixo (`detail`).
    pub detail: String,
    pub image: Option<Image>,
}

impl ListItem {
    pub fn new(text: impl Into<String>, detail: impl Into<String>) -> Self {
        Self { text: text.into(), detail: detail.into(), image: None }
    }
}

/// Lista de itens com título, detalhe e imagem opcional,
/// pensada também para o celular (linhas altas, rolagem com o dedo). `items` é a lista de
/// registros [`LIST_VIEW_ITEM`] (`[{"title": "Ana", "detail": "Cliente desde 2020",
/// "image": "assets/ana.png"}]`; o `image` é o caminho do recurso ou o nome de um ícone).
/// `on_change` traz o índice; `on_item_click` também.
pub struct ListView {
    pub base: ControlBase,
    /// Os itens, em JSON: `[{"title": "Ana", "detail": "Cliente desde 2020", "image": "user"}]`
    /// (o detalhe e a imagem, um recurso ou um ícone, são opcionais).
    pub items: String,
    /// O item escolhido, a partir de 0; -1: nenhum.
    pub item_index: i64,
    /// Altura de cada linha, em pontos.
    pub item_height: f32,
    /// Seta › à direita de cada item (navegação).
    pub accessory: bool,
    list: Vec<ListItem>,
    /// O `image` de cada item do JSON (o caminho ou o nome do ícone), na ordem do `list`.
    pictures: Vec<String>,
    /// As imagens já achadas pelo caminho (não uma ida ao disco por linha pintada).
    loaded: std::cell::RefCell<std::collections::HashMap<String, Image>>,
    rows: Rows,
    hovered: Option<usize>,
    /// O que o mouse apertou: `Some(Some(i))` um item, `Some(None)` a área vazia, a barra ou um
    /// item diferente do que soltou (o clique não vale); `None` sem mouse (a automação).
    pressed: Option<Option<usize>>,
}

impl Default for ListView {
    fn default() -> Self {
        let mut base = ControlBase::new(280.0, 300.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self {
            base,
            items: String::new(),
            item_index: -1,
            item_height: 56.0,
            accessory: false,
            pictures: Vec::new(),
            loaded: Default::default(),
            list: Vec::new(),
            rows: Rows::default(),
            hovered: None,
            pressed: None,
        }
    }
}

impl ListView {
    pub fn set_items(&mut self, items: Vec<ListItem>) {
        self.pictures.clear();
        self.store(items);
    }

    /// Guarda os itens e refaz o `items` (o `pictures` diz o `image` de cada um).
    fn store(&mut self, items: Vec<ListItem>) {
        self.pictures.resize(items.len(), String::new());
        let records: Vec<ListViewItemRecord> =
            items.iter().zip(&self.pictures).map(|(i, image)| ListViewItemRecord { title: i.text.clone(), detail: i.detail.clone(), image: image.clone() }).collect();
        self.items = to_json(&records);
        self.list = items;
        if self.item_index >= self.list.len() as i64 {
            self.item_index = -1;
        }
    }

    pub fn add(&mut self, item: ListItem) {
        self.list.push(item);
        let all = std::mem::take(&mut self.list);
        self.store(all);
    }

    /// A imagem do caminho `path`, guardada depois de achada.
    fn picture(&self, ctx: &PaintCtx<'_>, path: &str) -> Option<Image> {
        if let Some(image) = self.loaded.borrow().get(path) {
            return Some(image.clone());
        }
        let image = ctx.resource_image(path)?;
        self.loaded.borrow_mut().insert(path.to_string(), image.clone());
        Some(image)
    }

    pub fn item(&self, index: usize) -> Option<&ListItem> {
        self.list.get(index)
    }

    pub fn count(&self) -> usize {
        self.list.len()
    }

    fn sync(&mut self, name: &str) {
        if name == "items" {
            self.loaded.borrow_mut().clear();
            (self.list, self.pictures) = parse_list::<ListViewItemRecord>(&self.items).into_iter().map(|r| (ListItem::new(r.title, r.detail), r.image.trim().to_string())).unzip();
        }
        if self.item_index >= self.list.len() as i64 {
            self.item_index = -1;
        }
        // O item escolhido pelo código aparece, como o escolhido pelo teclado.
        if name == "item_index" && self.item_index >= 0 {
            let row = self.row();
            self.rows.reveal(self.item_index as usize, row);
        }
    }

    fn row(&self) -> f32 {
        self.item_height.max(20.0)
    }

    fn index_at(&self, y: f32) -> Option<usize> {
        let i = ((y - 1.0 + self.rows.offset.get()) / self.row()) as usize;
        (y >= 0.0 && i < self.list.len()).then_some(i)
    }

    fn choose(&mut self, ctx: &mut EventCtx<'_>, index: usize) {
        if index as i64 != self.item_index {
            self.item_index = index as i64;
            ctx.fire("on_change", EventArgs::Value((index as i64).into()));
        }
        let row = self.row();
        self.rows.reveal(index, row);
        ctx.repaint();
    }
}

/// Um item do `ListView`: o título, o detalhe (o texto menor embaixo) e a imagem à esquerda (o
/// caminho do recurso, `assets/ana.png`, ou o nome de um ícone, `user`).
pub const LIST_VIEW_ITEM: aylis_core::RecordInfo =
    aylis_core::RecordInfo { name: "ListViewItem", fields: &[("title", aylis_core::PropKind::String), ("detail", aylis_core::PropKind::String), ("image", aylis_core::PropKind::String)] };

/// Um item do `ListView` no JSON do `items` (o [`LIST_VIEW_ITEM`]).
#[derive(serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
struct ListViewItemRecord {
    title: String,
    #[serde(skip_serializing_if = "is_default")]
    detail: String,
    #[serde(skip_serializing_if = "is_default")]
    image: String,
}

impl Component for ListView {
    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    leaf_control!("ListView");

    properties! {
        items: String as RecordList(&LIST_VIEW_ITEM) => "Data",
        item_index: i64 [min(-1.0)] => "Data",
        item_height: f32 => "Appearance",
        accessory: bool => "Appearance";
        events: on_change: i64, on_item_click: i64;
        on_set: sync
    }

    // Os itens (texto e detalhe) para leitores de tela e automação; clicar escolhe e dispara
    // o `on_item_click`, como o toque.

    // O `on_item_click` só com o item apertado e solto no mesmo lugar: a área vazia e a barra
    // de rolagem não são item.
    fn click(&mut self, ctx: &mut EventCtx<'_>) {
        let item = match self.pressed.take() {
            Some(pressed) => pressed,
            None => usize::try_from(self.item_index).ok(),
        };
        if let Some(i) = item {
            ctx.fire("on_item_click", EventArgs::Value((i as i64).into()));
        }
        ctx.fire("on_click", EventArgs::None);
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button == PointerButton::Primary {
            self.pressed = Some(None);
            if self.rows.bar_down(event.position) {
                ctx.repaint();
                return;
            }
            if let Some(i) = self.index_at(event.position.y) {
                self.pressed = Some(Some(i));
                self.choose(ctx, i);
            }
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.rows.bar_up() {
            ctx.repaint();
        }
        if let Some(Some(i)) = self.pressed {
            if self.index_at(event.position.y) != Some(i) {
                self.pressed = Some(None);
            }
        }
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.rows.bar_move(event.position) {
            ctx.repaint();
            return;
        }
        if self.rows.bar_hover(Some(event.position)) {
            ctx.repaint();
        }
        let h = self.index_at(event.position.y);
        if h != self.hovered {
            self.hovered = h;
            ctx.repaint();
        }
    }

    fn pointer_leave(&mut self, ctx: &mut EventCtx<'_>) {
        self.hovered = None;
        self.rows.bar_hover(None);
        ctx.repaint();
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        let row = self.row();
        if self.rows.scroll(event, row) {
            ctx.repaint();
            ctx.set_handled();
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if event.key == Key::Enter && self.item_index >= 0 {
            ctx.fire("on_item_click", EventArgs::Value(self.item_index.into()));
            return;
        }
        let page = self.rows.page(self.row());
        if let Some(i) = key_index(event.key, self.item_index, self.list.len(), page) {
            self.choose(ctx, i);
            ctx.set_handled();
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let area = frame(canvas, ctx);
        let row = self.row();
        let offset = self.rows.update(self.list.len(), row, area.height);
        let theme = ctx.theme;
        canvas.save();
        canvas.clip_rect(area);
        let mut title = ctx.text_style();
        title.h_align = TextAlign::Leading;
        let mut detail = title.clone();
        detail.font.size = (title.font.size - 2.0).max(9.0);
        detail.color = theme.color("text_muted");
        let first = (offset / row) as usize;
        let separator = Stroke::new(theme.color("border"), 1.0);
        for i in first..self.list.len() {
            let y = area.y + i as f32 * row - offset;
            if y > area.bottom() {
                break;
            }
            let item = &self.list[i];
            let line = RectF::new(area.x, y, area.width, row);
            if i as i64 == self.item_index {
                canvas.fill_rect(line, 0.0, &Brush::Solid(theme.color("primary").with_opacity(if ctx.state.focused { 0.18 } else { 0.1 })));
            } else if Some(i) == self.hovered {
                canvas.fill_rect(line, 0.0, &Brush::Solid(theme.color("hover_overlay")));
            }
            let mut left = line.x + 14.0;
            let name = self.pictures.get(i).map_or("", String::as_str);
            let by_name = item.image.is_none() && !name.is_empty();
            if by_name && ctx.ui.icon(name).is_some() {
                let (size, side) = (row - 16.0, (row - 16.0).min(24.0));
                ctx.draw_icon(canvas, name, RectF::new(left + (size - side) / 2.0, y + (row - side) / 2.0, side, side), title.color);
                left += size + 12.0;
            } else if by_name || item.image.is_some() {
                let image = item.image.clone().or_else(|| self.picture(ctx, name));
                let size = row - 16.0;
                let dest = RectF::new(left, y + 8.0, size, size);
                // Sem a imagem (o caminho errado), o lugar dela fica: os títulos continuam
                // alinhados.
                if let Some((image, natural)) = image.and_then(|image| canvas.image_size(&image).map(|s| (image, s))) {
                    let image = &image;
                    let (src, dest) = aylis_core::ImageFit::Cover.place(natural, dest);
                    canvas.save();
                    canvas.clip_round_rect(RectF::new(left, y + 8.0, size, size), 6.0);
                    canvas.draw_image(image, src, dest, 1.0);
                    canvas.restore();
                }
                left += size + 12.0;
            }
            let right = line.right() - if self.accessory { 32.0 } else { 14.0 };
            if item.detail.is_empty() {
                canvas.draw_text(&item.text, RectF::new(left, y, right - left, row), &title);
            } else {
                let mid = y + row / 2.0;
                canvas.draw_text(&item.text, RectF::new(left, mid - 21.0, right - left, 22.0), &title);
                canvas.draw_text(&item.detail, RectF::new(left, mid + 1.0, right - left, 20.0), &detail);
            }
            if self.accessory {
                let c = PointF::new(line.right() - 18.0, y + row / 2.0);
                let s = Stroke::new(theme.color("text_muted"), 1.6);
                canvas.draw_line(PointF::new(c.x - 3.0, c.y - 6.0), PointF::new(c.x + 3.0, c.y), &s);
                canvas.draw_line(PointF::new(c.x + 3.0, c.y), PointF::new(c.x - 3.0, c.y + 6.0), &s);
            }
            if i + 1 < self.list.len() {
                canvas.draw_line(PointF::new(left, y + row - 0.5), PointF::new(line.right(), y + row - 0.5), &separator);
            }
        }
        self.rows.paint_bar(canvas, ctx, area);
        canvas.restore();
    }
}

impl aylis_core::AccessibleItems for ListView {
    fn access_items(&self, _: &aylis_core::Ui, _: aylis_core::ComponentId) -> Vec<AccessItem> {
        let (row, width) = (self.row(), self.base.bounds().width);
        self.rows
            .access_range(self.list.len(), row)
            .map(|i| {
                let it = &self.list[i];
                let name = if it.detail.is_empty() { it.text.clone() } else { format!("{}, {}", it.text, it.detail) };
                let mut item = AccessItem::new(ItemRole::ListItem, name).selected(i as i64 == self.item_index);
                item.rect = self.rows.line_rect(i, row, width);
                item.row = Some(i);
                item
            })
            .collect()
    }

    /// A lista grande entrega só as linhas à vista: o total vai aqui.
    fn access_table_size(&self, _: &aylis_core::Ui) -> Option<(usize, usize)> {
        (self.list.len() > ACCESS_ALL).then_some((self.list.len(), 1))
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, action: ItemAction) -> bool {
        let row = self.row();
        let Some(index) = self.rows.access_range(self.list.len(), row).nth(index) else { return false };
        self.choose(ctx, index);
        if action == ItemAction::Click {
            ctx.fire("on_item_click", EventArgs::Value((index as i64).into()));
        }
        true
    }
}

// ---------------------------------------------------------------------------
// TreeView

/// Um nó do TreeView. No `items`, o registro [`TREE_NODE`] com os mesmos campos (os vazios
/// ficam de fora do JSON).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TreeNode {
    pub text: String,
    /// Ícone à esquerda do texto (`"folder"`, `"pacote:nome"`). Com um ícone em qualquer nó, a
    /// coluna do ícone vale para todos; onde fica o das folhas, `TreeView::leaf_layout`.
    #[serde(skip_serializing_if = "is_default")]
    pub icon: String,
    /// Valor livre (um id do banco, um caminho de arquivo).
    #[serde(skip_serializing_if = "is_default")]
    pub data: String,
    #[serde(skip_serializing_if = "is_default")]
    pub expanded: bool,
    /// O texto em negrito (o item ativo, um total).
    #[serde(skip_serializing_if = "is_default")]
    pub bold: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<TreeNode>,
}

/// Um nó do `TreeView` no acesso tipado: o texto, o ícone, o valor livre (`data`), se começa
/// aberto e os filhos (o mesmo registro).
pub static TREE_NODE: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "TreeNode",
    fields: &[
        ("text", aylis_core::PropKind::String),
        ("icon", aylis_core::PropKind::String),
        ("data", aylis_core::PropKind::String),
        ("expanded", aylis_core::PropKind::Bool),
        ("bold", aylis_core::PropKind::Bool),
        ("children", aylis_core::PropKind::RecordList(&TREE_NODE)),
    ],
};

impl TreeNode {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into(), ..Default::default() }
    }

    pub fn with_icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = icon.into();
        self
    }

    pub fn with_children(mut self, children: Vec<TreeNode>) -> Self {
        self.children = children;
        self
    }

    pub fn expanded(mut self) -> Self {
        self.expanded = true;
        self
    }
}

/// Árvore, virtualizada: só as linhas visíveis são pintadas.
///
/// `items` é a lista de nós [`TREE_NODE`] em JSON, com os filhos dentro de cada um:
/// `[{"text": "Brasil", "icon": "flag", "children": [{"text": "São Paulo"}]}, {"text": "Portugal"}]`.
/// Pela API, [`TreeView::set_nodes`]. Clique no triângulo (ou →/←, Enter) abre e fecha;
/// `on_change` traz o caminho do nó (`Brasil/São Paulo`).
pub struct TreeView {
    pub base: ControlBase,
    /// Os nós em JSON (o registro `TreeNode`: `text`, `icon`, `data`, `expanded`, `bold`, `children`):
    /// `[{"text": "Brasil", "icon": "flag", "children": [{"text": "São Paulo"}]}]`.
    pub items: String,
    /// Altura de cada linha, em pontos.
    pub item_height: f32,
    nodes: Vec<TreeNode>,
    /// Caminho (índices) do nó escolhido.
    selected: Option<Vec<usize>>,
    rows: Rows,
    hovered: Option<usize>,
    /// O nó aberto ou fechado por último (para o `on_expand` saber qual foi).
    toggled: Option<Vec<usize>>,
    /// O nó do último clique com o botão direito (o do menu de contexto).
    context: Option<Vec<usize>>,
    /// O efeito de fim da rolagem no toque (`auto`: o do sistema; veja `aylis_core::overscroll`).
    pub overscroll: aylis_core::Overscroll,
    /// Algum nó tem ícone (a coluna do ícone em todos), guardado a cada troca dos nós: a
    /// pintura não percorre a árvore inteira.
    icons: bool,
    /// Algum nó com filhos tem ícone: no `icon_in_arrow`, só ele reserva a coluna do ícone (o
    /// da folha vai no lugar da seta; antes, marcar uma folha com um ícone empurrava o texto da
    /// árvore inteira).
    branch_icons: bool,
    /// Onde ficam o ícone e o texto dos nós sem filhos (que não têm seta): `aligned` (o padrão:
    /// o texto na coluna dos irmãos com filhos), `icon_in_arrow` (o ícone no lugar da seta, o
    /// texto na coluna dos irmãos) ou `compact` (sem o espaço da seta: o ícone e o texto
    /// começam no recuo do nível).
    pub leaf_layout: TreeLeafLayout,
    /// O recuo de cada nível, que é também a largura da seta, em pontos.
    pub indent: f32,
    /// O tamanho do ícone dos nós, em pontos.
    pub icon_size: f32,
    /// O espaço entre o ícone e o texto, em pontos.
    pub icon_gap: f32,
    /// As linhas visíveis, guardadas até a árvore mudar: o mouse, a tecla e a pintura não
    /// percorrem a árvore inteira a cada vez (com 100 mil nós eram 15 ms por evento).
    shown: std::cell::RefCell<Option<std::rc::Rc<Vec<Visible>>>>,
    /// O clique do mouse: `Some(true)` no texto de um nó, solto no mesmo nó; `Some(false)` na
    /// seta, na barra, fora dos nós ou solto noutro nó (não dá `on_click`); `None` sem mouse.
    pressed: Option<bool>,
}

/// Onde ficam o ícone e o texto dos nós sem filhos do [`TreeView`] (`leaf_layout`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TreeLeafLayout {
    /// O espaço da seta fica vazio, e o ícone e o texto ficam nas colunas dos irmãos com filhos:
    /// todo texto do mesmo nível começa no mesmo lugar.
    #[default]
    Aligned,
    /// O ícone no lugar da seta; o texto na coluna dos irmãos com filhos.
    IconInArrow,
    /// Sem o espaço da seta: o ícone e o texto começam no recuo do nível (o texto das folhas
    /// alinha entre si, antes do texto dos irmãos com filhos).
    Compact,
}

impl aylis_core::prop::PropEnum for TreeLeafLayout {
    const NAMES: &'static [&'static str] = &["aligned", "icon_in_arrow", "compact"];
    fn from_index(i: usize) -> Option<Self> {
        [TreeLeafLayout::Aligned, TreeLeafLayout::IconInArrow, TreeLeafLayout::Compact].get(i).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Onde um nó do TreeView é pintado, nas coordenadas do controle ([`TreeView::node_rects`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TreeNodeRects {
    /// A linha inteira (o fundo do escolhido).
    pub row: RectF,
    /// A seta de abrir e fechar (existe mesmo sem filhos: é o recuo do nível).
    pub arrow: RectF,
    /// O ícone (no nó sem filhos, no lugar da seta); `None` quando a árvore não tem ícones.
    pub icon: Option<RectF>,
    /// O texto, até a borda direita.
    pub text: RectF,
}

fn any_icon(nodes: &[TreeNode]) -> bool {
    nodes.iter().any(|n| !n.icon.is_empty() || any_icon(&n.children))
}

/// Algum nó com filhos tem ícone.
fn any_branch_icon(nodes: &[TreeNode]) -> bool {
    nodes.iter().any(|n| !n.children.is_empty() && (!n.icon.is_empty() || any_branch_icon(&n.children)))
}

impl Default for TreeView {
    fn default() -> Self {
        let mut base = ControlBase::new(240.0, 300.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self { overscroll: aylis_core::Overscroll::Auto, base, items: String::new(), item_height: 26.0, nodes: Vec::new(), selected: None, rows: Rows::default(), hovered: None, toggled: None, context: None, icons: false, branch_icons: false, leaf_layout: TreeLeafLayout::Aligned, indent: 18.0, icon_size: 16.0, icon_gap: 5.0, shown: Default::default(), pressed: None }
    }
}

/// Uma linha visível: o caminho do nó e a profundidade.
struct Visible {
    path: Vec<usize>,
    depth: usize,
}

impl TreeView {
    pub fn set_nodes(&mut self, nodes: Vec<TreeNode>) {
        self.nodes = nodes;
        self.shown.get_mut().take();
        self.selected = None;
        self.icons = any_icon(&self.nodes);
        self.branch_icons = any_branch_icon(&self.nodes);
        self.items = to_json(&self.nodes);
    }

    pub fn nodes(&self) -> &[TreeNode] {
        &self.nodes
    }

    pub fn node(&self, path: &[usize]) -> Option<&TreeNode> {
        let (first, rest) = path.split_first()?;
        rest.iter().try_fold(self.nodes.get(*first)?, |n, &i| n.children.get(i))
    }

    /// O nó para mudar: as linhas visíveis guardadas são refeitas (ele pode abrir ou fechar).
    fn node_mut(&mut self, path: &[usize]) -> Option<&mut TreeNode> {
        self.shown.get_mut().take();
        let (first, rest) = path.split_first()?;
        rest.iter().try_fold(self.nodes.get_mut(*first)?, |n, &i| n.children.get_mut(i))
    }

    /// O caminho do nó aberto ou fechado por último (no `on_expand` e no `on_collapse`, o
    /// dele). Com [`set_children`](Self::set_children), carrega os filhos sob demanda.
    pub fn last_toggled(&self) -> Option<Vec<usize>> {
        self.toggled.clone()
    }

    /// O nó do último clique com o botão direito: o menu de contexto (`popup_menu`) age sobre
    /// ele, sem mudar a seleção.
    pub fn context_node(&self) -> Option<&TreeNode> {
        self.context.as_deref().and_then(|p| self.node(p))
    }

    /// Escolhe o nó do caminho sem disparar `on_change` (o estado vindo de fora, como o form
    /// aberto). `None` tira a seleção.
    pub fn set_selected_path(&mut self, path: Option<Vec<usize>>) {
        self.selected = path.filter(|p| self.node(p).is_some());
    }

    /// Troca os filhos do nó do caminho (mantendo-o aberto ou fechado). `false` se não há o nó.
    pub fn set_children(&mut self, path: &[usize], children: Vec<TreeNode>) -> bool {
        let Some(n) = self.node_mut(path) else { return false };
        n.children = children;
        self.icons = any_icon(&self.nodes);
        self.branch_icons = any_branch_icon(&self.nodes);
        true
    }

    /// Onde o nó do caminho é pintado agora (a linha, a seta, o ícone e o texto), nas
    /// coordenadas do controle e com a rolagem: para pôr algo ao lado do nó (um botão, um
    /// popover) ou desenhar por cima. `None` se o nó não existe ou está dentro de um fechado.
    /// Pode estar fora da parte visível; `row.y` diz onde.
    pub fn node_rects(&self, path: &[usize]) -> Option<TreeNodeRects> {
        let index = self.visible().iter().position(|v| v.path == path)?;
        let width = self.base.bounds().width;
        let y = 1.0 + index as f32 * self.row() - self.rows.offset.get();
        let leaf = self.node(path).is_some_and(|n| n.children.is_empty());
        Some(self.rects(1.0, y, width - 2.0, path.len() - 1, leaf))
    }

    /// O caminho de índices do nó pelo caminho de textos (`Brasil/São Paulo`, o do
    /// `on_change`); o primeiro nó com o texto, em cada nível.
    pub fn path_of(&self, text_path: &str) -> Option<Vec<usize>> {
        let mut nodes = &self.nodes;
        let mut path = Vec::new();
        for part in text_path.split('/') {
            let i = nodes.iter().position(|n| n.text == part)?;
            path.push(i);
            nodes = &nodes[i].children;
        }
        (!path.is_empty()).then_some(path)
    }

    /// As partes de uma linha a partir da área (`x`, largura) e do topo `y` da linha. A folha
    /// (`leaf`, sem filhos nem seta) segue o `leaf_layout`.
    fn rects(&self, x: f32, y: f32, width: f32, depth: usize, leaf: bool) -> TreeNodeRects {
        let row = self.row();
        let indent = self.indent.max(0.0);
        let size = self.icon_size.max(0.0);
        let line = RectF::new(x + 2.0, y, width - 4.0, row);
        let arrow_x = x + 6.0 + depth as f32 * indent;
        let arrow = RectF::new(arrow_x, y, indent, row);
        let column = arrow_x + indent + 2.0;
        let column_icons = if self.leaf_layout == TreeLeafLayout::IconInArrow { self.branch_icons } else { self.icons };
        let step = if column_icons { size + self.icon_gap.max(0.0) } else { 0.0 };
        let icon_at = |ix: f32| RectF::new(ix, y + (row - size) / 2.0, size, size);
        let (icon_x, text_x) = match (leaf, self.leaf_layout) {
            (true, TreeLeafLayout::IconInArrow) => (arrow_x + (indent - size) / 2.0, column + step),
            (true, TreeLeafLayout::Compact) => (arrow_x, arrow_x + step),
            _ => (column, column + step),
        };
        let icon = self.icons.then(|| icon_at(icon_x));
        let text = RectF::new(text_x, y, (line.right() - text_x - 4.0).max(0.0), row);
        TreeNodeRects { row: line, arrow, icon, text }
    }

    /// O nó escolhido.
    pub fn selected(&self) -> Option<&TreeNode> {
        self.selected.as_deref().and_then(|p| self.node(p))
    }

    /// Caminho de textos do nó escolhido (`Brasil/São Paulo`).
    pub fn selected_path(&self) -> String {
        let Some(path) = &self.selected else { return String::new() };
        (1..=path.len()).filter_map(|n| self.node(&path[..n]).map(|x| x.text.clone())).collect::<Vec<_>>().join("/")
    }

    /// Abre todos os nós disparando o `on_expand` de cada um: um por
    /// vez, de cima para baixo, sem um evento dentro do outro; os filhos que o handler
    /// acrescentar (carregamento sob demanda, com [`set_children`](Self::set_children))
    /// também são abertos. No handler, [`last_toggled`](Self::last_toggled) é o nó da vez.
    pub fn full_expand(ui: &mut aylis_core::Ui, id: aylis_core::ComponentId) {
        Self::toggle_all(ui, id, true);
    }

    /// Fecha todos disparando o `on_collapse` de cada um (os de dentro antes do pai).
    pub fn full_collapse(ui: &mut aylis_core::Ui, id: aylis_core::ComponentId) {
        Self::toggle_all(ui, id, false);
    }

    fn toggle_all(ui: &mut aylis_core::Ui, id: aylis_core::ComponentId, open: bool) {
        // Um nó por volta: o handler pode mudar a árvore entre uma e outra.
        for _ in 0..1_000_000 {
            let Some(tree) = ui.get_mut::<TreeView>(id) else { return };
            let Some(path) = next_to_toggle(&tree.nodes, open) else { break };
            let Some(node) = tree.node_mut(&path) else { break };
            node.expanded = open;
            let text = node.text.clone();
            tree.toggled = Some(path);
            ui.fire(id, if open { "on_expand" } else { "on_collapse" }, &EventArgs::Text(text));
        }
        ui.request_repaint();
    }

    /// Abre ou fecha todos, sem eventos (só mostra).
    pub fn expand_all(&mut self, expanded: bool) {
        fn walk(nodes: &mut [TreeNode], e: bool) {
            for n in nodes {
                n.expanded = e;
                walk(&mut n.children, e);
            }
        }
        walk(&mut self.nodes, expanded);
        self.shown.get_mut().take();
    }

    fn sync(&mut self, name: &str) {
        if name != "items" {
            return;
        }
        self.nodes = parse_list(&self.items);
        self.shown.get_mut().take();
        self.selected = None;
        self.icons = any_icon(&self.nodes);
        self.branch_icons = any_branch_icon(&self.nodes);
    }

    fn visible(&self) -> std::rc::Rc<Vec<Visible>> {
        if let Some(rows) = self.shown.borrow().as_ref() {
            return rows.clone();
        }
        fn walk(nodes: &[TreeNode], prefix: &mut Vec<usize>, depth: usize, out: &mut Vec<Visible>) {
            for (i, n) in nodes.iter().enumerate() {
                prefix.push(i);
                out.push(Visible { path: prefix.clone(), depth });
                if n.expanded {
                    walk(&n.children, prefix, depth + 1, out);
                }
                prefix.pop();
            }
        }
        let mut out = Vec::new();
        walk(&self.nodes, &mut Vec::new(), 0, &mut out);
        let rows = std::rc::Rc::new(out);
        *self.shown.borrow_mut() = Some(rows.clone());
        rows
    }

    /// A linha do nó escolhido; escondido num nó fechado, a do ancestral visível mais perto
    /// (as setas continuam dali, e não do começo).
    fn current_row(&self, rows: &[Visible]) -> Option<usize> {
        let path = self.selected.as_ref()?;
        (1..=path.len()).rev().find_map(|n| rows.iter().position(|r| r.path[..] == path[..n]))
    }

    fn row(&self) -> f32 {
        self.item_height.max(14.0)
    }

    fn select_row(&mut self, ctx: &mut EventCtx<'_>, rows: &[Visible], index: usize) {
        let path = rows[index].path.clone();
        if self.selected.as_ref() != Some(&path) {
            self.selected = Some(path);
            ctx.fire("on_change", EventArgs::Text(self.selected_path()));
        }
        let row = self.row();
        self.rows.reveal(index, row);
        ctx.repaint();
    }

    /// Abre (`Some(true)`), fecha ou alterna o nó; o `on_expand`/`on_collapse` só quando muda.
    fn toggle(&mut self, ctx: &mut EventCtx<'_>, path: &[usize], open: Option<bool>) {
        self.toggled = Some(path.to_vec());
        if let Some(n) = self.node_mut(path) {
            let expanded = open.unwrap_or(!n.expanded);
            if !n.children.is_empty() && expanded != n.expanded {
                n.expanded = expanded;
                let text = n.text.clone();
                ctx.fire(if expanded { "on_expand" } else { "on_collapse" }, EventArgs::Text(text));
            }
        }
        ctx.repaint();
    }
}

/// O próximo nó com filhos a abrir (o primeiro fechado, de cima para baixo) ou a fechar (o
/// primeiro aberto sem filhos abertos: os de dentro antes do pai).
fn next_to_toggle(nodes: &[TreeNode], open: bool) -> Option<Vec<usize>> {
    fn walk(nodes: &[TreeNode], open: bool, prefix: &mut Vec<usize>, found: &mut Option<Vec<usize>>) -> bool {
        for (i, n) in nodes.iter().enumerate() {
            prefix.push(i);
            if open {
                if !n.children.is_empty() && !n.expanded {
                    *found = Some(prefix.clone());
                    return true;
                }
                if walk(&n.children, open, prefix, found) {
                    return true;
                }
            } else {
                if walk(&n.children, open, prefix, found) {
                    return true;
                }
                if !n.children.is_empty() && n.expanded {
                    *found = Some(prefix.clone());
                    return true;
                }
            }
            prefix.pop();
        }
        false
    }
    let mut found = None;
    walk(nodes, open, &mut Vec::new(), &mut found);
    found
}

impl Component for TreeView {
    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    /// Rola só na vertical (o fim da rolagem estica só em cima e embaixo).
    fn scroll_axes(&self) -> (bool, bool) {
        (false, true)
    }

    leaf_control!("TreeView");

    properties! {
        overscroll: aylis_core::Overscroll => "Behavior",
        items: String as RecordList(&TREE_NODE) => "Data",
        item_height: f32 => "Appearance",
        leaf_layout: TreeLeafLayout => "Appearance",
        indent: f32 => "Appearance",
        icon_size: f32 => "Appearance",
        icon_gap: f32 => "Appearance";
        events: on_change: String, on_click: String, on_dbl_click: String, on_expand: String, on_collapse: String;
        on_set: sync
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        use aylis_core::MethodInfo;
        use aylis_core::PropKind;
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("full_expand", &[], None),
            MethodInfo::new("full_collapse", &[], None),
            MethodInfo::new("item_rect", &[PropKind::String], Some(PropKind::Bounds)).params(&["path"]),
            MethodInfo::new("item_text_rect", &[PropKind::String], Some(PropKind::Bounds)).params(&["path"]),
        ];
        METHODS
    }

    // Pelo nome (`invoke`): a árvore está emprestada aqui e cada nó dispara o
    // evento dele, então abre (ou fecha) logo depois, pela fila.
    // `item_rect(path)` e `item_text_rect(path)`: onde o nó (pelo caminho de textos do
    // `on_change`) é pintado, em `Bounds` (left, top, right, bottom) nas coordenadas do
    // controle; `Null` se ele não está à vista (não existe ou o pai está fechado).
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[aylis_core::PropValue]) -> Result<aylis_core::PropValue, String> {
        if matches!(method, "item_rect" | "item_text_rect") {
            let Some(aylis_core::PropValue::String(text_path)) = args.first() else { return Err(format!("{method}(path): falta o caminho do nó")) };
            let rects = self.path_of(text_path).and_then(|p| self.node_rects(&p));
            return Ok(match rects {
                Some(r) => {
                    let r = if method == "item_rect" { r.row } else { r.text };
                    aylis_core::PropValue::Bounds(aylis_core::Bounds::new(r.x, r.y, r.right(), r.bottom()))
                }
                None => aylis_core::PropValue::Null,
            });
        }
        let open = match method {
            "full_expand" => true,
            "full_collapse" => false,
            _ => return Err(format!("TreeView não tem o método {method}")),
        };
        let id = ctx.id;
        ctx.ui.poster().post(move |ui| TreeView::toggle_all(ui, id, open));
        Ok(aylis_core::PropValue::Null)
    }

    // Os nós visíveis para leitores de tela e automação: nível, aberto/fechado e o escolhido.

    // O `on_click` com o caminho do nó, no clique que começou e terminou no texto do mesmo nó
    // (também no já escolhido, que não dá `on_change`: quem abre o que o nó aponta responde a
    // cada clique). Pelo código (`Ui::click`), o do escolhido.
    fn click(&mut self, ctx: &mut EventCtx<'_>) {
        if self.pressed.take().unwrap_or(true) && self.selected.is_some() {
            ctx.fire("on_click", EventArgs::Text(self.selected_path()));
        }
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        self.pressed = Some(false);
        if event.button != PointerButton::Primary {
            // O botão direito marca o nó do menu de contexto.
            let rows = self.visible();
            let index = ((event.position.y - 1.0 + self.rows.offset.get()) / self.row()) as usize;
            self.context = (event.position.y >= 0.0).then(|| rows.get(index).map(|r| r.path.clone())).flatten();
            return;
        }
        if self.rows.bar_down(event.position) {
            ctx.repaint();
            return;
        }
        let rows = self.visible();
        let index = ((event.position.y - 1.0 + self.rows.offset.get()) / self.row()) as usize;
        if event.position.y < 0.0 || index >= rows.len() {
            return;
        }
        let arrow = self.rects(1.0, 0.0, self.base.bounds().width - 2.0, rows[index].depth, false).arrow;
        let path = rows[index].path.clone();
        let on_arrow = event.position.x >= arrow.x && event.position.x < arrow.right();
        // O duplo clique no texto abre e fecha o nó só quando ninguém ouve o `on_dbl_click`
        // (quem ouve faz outra coisa com ele, como abrir o que o nó aponta).
        let double = event.click_count == 2 && !on_arrow;
        if on_arrow || (double && !ctx.ui.listens(ctx.id, "on_dbl_click")) {
            self.toggle(ctx, &path, None);
        }
        self.select_row(ctx, &rows, index);
        self.pressed = Some(!on_arrow);
        if double {
            ctx.fire("on_dbl_click", EventArgs::Text(self.selected_path()));
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.rows.bar_up() {
            ctx.repaint();
        }
        // Solto noutra linha: não é clique no nó.
        if self.pressed == Some(true) {
            let rows = self.visible();
            let index = ((event.position.y - 1.0 + self.rows.offset.get()) / self.row()) as usize;
            let same = event.position.y >= 0.0 && rows.get(index).is_some_and(|r| Some(&r.path) == self.selected.as_ref());
            if !same {
                self.pressed = Some(false);
            }
        }
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.rows.bar_move(event.position) {
            ctx.repaint();
            return;
        }
        if self.rows.bar_hover(Some(event.position)) {
            ctx.repaint();
        }
        let index = ((event.position.y - 1.0 + self.rows.offset.get()) / self.row()) as usize;
        let h = (event.position.y >= 0.0 && index < self.visible().len()).then_some(index);
        if h != self.hovered {
            self.hovered = h;
            ctx.repaint();
        }
    }

    fn pointer_leave(&mut self, ctx: &mut EventCtx<'_>) {
        self.hovered = None;
        self.rows.bar_hover(None);
        ctx.repaint();
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        let row = self.row();
        if self.rows.scroll(event, row) {
            ctx.repaint();
            ctx.set_handled();
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let rows = self.visible();
        let current = self.current_row(&rows).map_or(-1, |i| i as i64);
        match event.key {
            Key::Right | Key::Left | Key::Enter if current >= 0 => {
                let path = rows[current as usize].path.clone();
                let open = match event.key {
                    Key::Right => Some(true),
                    Key::Left => Some(false),
                    _ => None,
                };
                let has_children = self.node(&path).is_some_and(|n| !n.children.is_empty());
                let expanded = self.node(&path).is_some_and(|n| n.expanded);
                if event.key == Key::Left && (!has_children || !expanded) && path.len() > 1 {
                    // ← num nó fechado: vai para o pai.
                    let parent = path[..path.len() - 1].to_vec();
                    if let Some(i) = rows.iter().position(|r| r.path == parent) {
                        self.select_row(ctx, &rows, i);
                    }
                } else if event.key == Key::Right && has_children && expanded {
                    // → num nó aberto: vai para o primeiro filho (a linha seguinte).
                    self.select_row(ctx, &rows, current as usize + 1);
                } else {
                    self.toggle(ctx, &path, open);
                }
                ctx.set_handled();
            }
            key => {
                let page = self.rows.page(self.row());
                if let Some(i) = key_index(key, current, rows.len(), page) {
                    self.select_row(ctx, &rows, i);
                    ctx.set_handled();
                }
            }
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let area = frame(canvas, ctx);
        let rows = self.visible();
        let row = self.row();
        let offset = self.rows.update(rows.len(), row, area.height);
        let theme = ctx.theme;
        canvas.save();
        canvas.clip_rect(area);
        let mut text = ctx.text_style();
        text.h_align = TextAlign::Leading;
        let first = (offset / row) as usize;
        let arrow = Stroke::new(theme.color("text_muted"), 1.5);
        for (i, r) in rows.iter().enumerate().skip(first) {
            let y = area.y + i as f32 * row - offset;
            if y > area.bottom() {
                break;
            }
            let Some(node) = self.node(&r.path) else { continue };
            let parts = self.rects(area.x, y, area.width, r.depth, node.children.is_empty());
            let line = parts.row;
            let selected = self.selected.as_ref() == Some(&r.path);
            let mut style = text.clone();
            if selected {
                let color = if ctx.state.focused { theme.color("primary") } else { theme.color("primary").with_opacity(0.35) };
                canvas.fill_rect(line.inflate(-1.0), 4.0, &Brush::Solid(color));
                if ctx.state.focused {
                    style.color = theme.color("on_primary");
                }
            } else if Some(i) == self.hovered {
                canvas.fill_rect(line.inflate(-1.0), 4.0, &Brush::Solid(theme.color("hover_overlay")));
            }
            if !node.children.is_empty() {
                let c = PointF::new(parts.arrow.x + parts.arrow.width / 2.0, y + row / 2.0);
                let a = if selected && ctx.state.focused { Stroke::new(theme.color("on_primary"), 1.5) } else { arrow.clone() };
                if node.expanded {
                    canvas.draw_line(PointF::new(c.x - 4.0, c.y - 2.0), PointF::new(c.x, c.y + 2.5), &a);
                    canvas.draw_line(PointF::new(c.x, c.y + 2.5), PointF::new(c.x + 4.0, c.y - 2.0), &a);
                } else {
                    canvas.draw_line(PointF::new(c.x - 2.0, c.y - 4.0), PointF::new(c.x + 2.5, c.y), &a);
                    canvas.draw_line(PointF::new(c.x + 2.5, c.y), PointF::new(c.x - 2.0, c.y + 4.0), &a);
                }
            }
            if let Some(icon) = parts.icon.filter(|_| !node.icon.is_empty()) {
                ctx.draw_icon(canvas, &node.icon, icon, style.color);
            }
            if node.bold {
                style.font.weight = aylis_core::FontWeight::Bold;
            }
            canvas.draw_text(&node.text, parts.text, &style);
        }
        self.rows.paint_bar(canvas, ctx, area);
        canvas.restore();
    }
}

impl aylis_core::AccessibleItems for TreeView {
    fn access_items(&self, _: &aylis_core::Ui, _: aylis_core::ComponentId) -> Vec<AccessItem> {
        let row = self.row();
        let width = self.base.bounds().width;
        self.visible()
            .iter()
            .enumerate()
            .filter_map(|(i, v)| {
                let n = self.node(&v.path)?;
                let mut item = AccessItem::new(ItemRole::TreeItem, n.text.clone())
                    .level(v.depth)
                    .selected(self.selected.as_ref() == Some(&v.path))
                    .rect(RectF::new(0.0, 1.0 + i as f32 * row - self.rows.offset.get(), width, row));
                if !n.children.is_empty() {
                    item = item.expanded(n.expanded);
                }
                Some(item)
            })
            .collect()
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, action: ItemAction) -> bool {
        let rows = self.visible();
        let Some(path) = rows.get(index).map(|r| r.path.clone()) else { return false };
        match action {
            ItemAction::Expand => self.toggle(ctx, &path, Some(true)),
            ItemAction::Collapse => self.toggle(ctx, &path, Some(false)),
            ItemAction::Click | ItemAction::Select => self.select_row(ctx, &rows, index),
        }
        true
    }
}
