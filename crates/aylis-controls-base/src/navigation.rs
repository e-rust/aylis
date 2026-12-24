//! Navegação: `NavigationDrawer` (gaveta lateral), `BottomNavigation` (barra de abas do
//! celular), `BottomSheet` (folha que sobe do rodapé), `Carousel` (slides), `SpeedDial`
//! (botão flutuante que abre ações) e `AvatarGroup` (avatares empilhados).

use std::cell::{Cell, RefCell};

use aylis_core::{
    Align, Brush, Canvas, Color, Component, ComponentId, ControlBase, CursorShape, EventArgs, EventCtx, FontWeight, Key, KeyEvent,
    PaintCtx, PointF, PropKind, PointerButton, PointerEvent, RectF, Shadow, Stroke, TextAlign, Ui, WheelEvent, properties,
};

use aylis_core::automation::{AccessItem, ItemAction, ItemRole};

use crate::leaf_control;

fn split(items: &[String]) -> Vec<&str> {
    items.iter().map(String::as_str).collect()
}

/// Uma folha (gaveta, BottomSheet, SideSheet) aberta com `light_dismiss` é uma camada do
/// serviço de popup: o clique fora e o Esc a fecham ([`aylis_core::Popup::dismissed`]). Fechada,
/// sem `light_dismiss` ou no designer, sai da lista.
pub(crate) fn sync_light_dismiss(ctx: &mut EventCtx<'_>, open: bool, light_dismiss: bool) {
    if open && light_dismiss && !ctx.ui.design_mode() {
        if !ctx.ui.is_popup_open(ctx.id) {
            ctx.ui.show_popup(ctx.id, None, aylis_core::PopupOptions::default());
        }
    } else {
        ctx.ui.forget_popup(ctx.id);
    }
}

fn accent(ctx: &PaintCtx<'_>) -> Color {
    let v = ctx.variant();
    ctx.theme.color(match v {
        "success" | "warning" | "danger" | "info" => v,
        _ => "primary",
    })
}

fn indicator(ctx: &PaintCtx<'_>) -> (Color, Color) {
    let theme = ctx.theme;
    let fill = theme.colors.get("secondary_container").copied().unwrap_or_else(|| accent(ctx).with_opacity(0.16));
    let on = theme.colors.get("on_secondary_container").copied().unwrap_or_else(|| accent(ctx));
    (fill, on)
}

// ===========================================================================
// NavigationDrawer
// ===========================================================================

/// Gaveta de navegação: fica à esquerda
/// (`align` Left), aberta ou fechada (`open`); fechada em modo `rail` mostra só os ícones.
/// Com `items`/`icons` desenha a lista de destinos (`item_index`, `on_change`); também
/// aceita controles dentro. Destinos que não cabem rolam com a roda. Com o foco, ↑/↓ e
/// Home/End trocam de destino. Aberta ou fechada pelo dedo (ou pelo clique fora e o Esc, com
/// `light_dismiss`), avisa em `on_open` e `on_close`; pelo código, não.
pub struct NavigationDrawer {
    pub base: ControlBase,
    /// Aberta (na largura `drawer_width`); fechada some ou, com `rail`, fica só com os ícones.
    pub open: bool,
    /// Fechada, mostra a faixa estreita só com os ícones (na largura `rail_width`) em vez de
    /// sumir.
    pub rail: bool,
    /// A largura aberta, em pontos.
    pub drawer_width: f32,
    /// A largura fechada em modo `rail`, em pontos.
    pub rail_width: f32,
    /// O título no topo da gaveta aberta; vazio: sem título.
    pub title: String,
    /// Os destinos da lista.
    pub items: Vec<String>,
    /// Os ícones dos destinos, na mesma ordem.
    pub icons: Vec<String>,
    /// O destino escolhido (a partir de 0); -1: nenhum.
    pub item_index: i64,
    /// Aberta, fecha com o clique fora dela e com o Esc (a gaveta modal do celular). Desligado
    /// por padrão: a gaveta encaixada fica aberta.
    pub light_dismiss: bool,
    rows: RefCell<Vec<RectF>>,
    /// Quanto a lista de destinos rolou (os que não cabem).
    scroll: Cell<f32>,
    /// Onde a lista começa e quanto ela mede, na última pintura (para limitar a rolagem).
    list_span: Cell<(f32, f32)>,
}

impl Default for NavigationDrawer {
    fn default() -> Self {
        let mut base = ControlBase::new(256.0, 400.0);
        base.set_align(Align::Left).set_can_focus(true).set_cursor(CursorShape::Pointer).set_clip_children(true);
        Self {
            base,
            open: true,
            rail: false,
            drawer_width: 256.0,
            rail_width: 64.0,
            title: "Menu".into(),
            items: aylis_core::texts(["Início", "Clientes", "Pedidos", "Relatórios", "Configurações"]),
            icons: aylis_core::texts(["home", "user", "list", "grid", "settings"]),
            item_index: 0,
            light_dismiss: false,
            rows: RefCell::new(Vec::new()),
            scroll: Cell::new(0.0),
            list_span: Cell::new((0.0, 0.0)),
        }
    }
}

impl NavigationDrawer {
    fn collapsed(&self) -> bool {
        !self.open && self.rail
    }

    fn apply_width(&mut self) {
        let w = if self.open { self.drawer_width } else if self.rail { self.rail_width } else { 0.0 };
        self.base.set_width(w);
        self.base.set_visible(w > 0.0);
    }

    /// Abre ou fecha.
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.apply_width();
    }

    fn sync(&mut self, name: &str) {
        if matches!(name, "open" | "rail" | "drawer_width" | "rail_width") {
            self.apply_width();
        }
    }

    /// Abre ou fecha pelo dedo (decidido em 14/11), como o `toggle`, e avisa.
    fn set_open_by_swipe(&mut self, ctx: &mut EventCtx<'_>, open: bool) {
        if self.open != open {
            self.open = open;
            self.apply_width();
            sync_light_dismiss(ctx, self.open, self.light_dismiss);
            ctx.invalidate();
            ctx.fire(if open { "on_open" } else { "on_close" }, EventArgs::None);
        }
        ctx.set_handled();
    }

    fn item_count(&self) -> usize {
        split(&self.items).len()
    }

    /// Escolhe o destino `i` (limitado à lista) e avisa; rola até ele.
    fn select(&mut self, ctx: &mut EventCtx<'_>, i: i64) {
        let n = self.item_count() as i64;
        if n == 0 {
            return;
        }
        let i = i.clamp(0, n - 1);
        if i != self.item_index {
            self.item_index = i;
            ctx.fire("on_change", EventArgs::Value(i.into()));
        }
        self.reveal(i as usize);
        ctx.repaint();
    }

    /// Rola o mínimo para o destino `i` ficar à vista.
    fn reveal(&self, i: usize) {
        let (top, _) = self.list_span.get();
        let view = self.base.bounds().height;
        let row = top + i as f32 * DRAWER_ROW;
        let scroll = self.scroll.get();
        if row - scroll < top {
            self.scroll.set((row - top).max(0.0));
        } else if row + DRAWER_ROW - scroll > view {
            self.scroll.set(row + DRAWER_ROW - view);
        }
    }

    /// Quanto a lista pode rolar.
    fn max_scroll(&self) -> f32 {
        let (top, len) = self.list_span.get();
        (top + len + 8.0 - self.base.bounds().height).max(0.0)
    }
}

/// A altura de cada destino da gaveta, com o vão.
const DRAWER_ROW: f32 = 52.0;

impl aylis_core::Popup for NavigationDrawer {
    /// Com `light_dismiss`, o clique fora e o Esc fecham (ela continua no form).
    fn dismissed(&mut self, ctx: &mut EventCtx<'_>) -> bool {
        self.open = false;
        self.apply_width();
        ctx.invalidate();
        ctx.fire("on_close", EventArgs::None);
        true
    }
}

impl Component for NavigationDrawer {
    leaf_control!("NavigationDrawer");

    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    // O deslizar para a esquerda em cima dela fecha; da borda esquerda do form, abre.
    fn swipe(&mut self, ctx: &mut EventCtx<'_>, event: &aylis_core::SwipeEvent) {
        if event.direction == aylis_core::SwipeDirection::Left && self.open {
            self.set_open_by_swipe(ctx, false);
        }
    }

    fn edge_swipe(&mut self, ctx: &mut EventCtx<'_>, event: &aylis_core::SwipeEvent) -> bool {
        // A borda esquerda do form, com ela fechada (no form, `event.start`).
        if event.direction != aylis_core::SwipeDirection::Right || self.open || event.start.x > 32.0 {
            return false;
        }
        self.set_open_by_swipe(ctx, true);
        true
    }

    properties! {
        open: bool => "Behavior",
        rail: bool => "Behavior",
        drawer_width: f32 => "Layout",
        rail_width: f32 => "Layout",
        title: String => "Appearance",
        items: Vec<String> => "Data",
        icons: Vec<String> => "Appearance",
        item_index: i64 [min(-1.0)] => "Data",
        light_dismiss: bool => "Behavior";
        events: on_change: i64, on_open: (), on_close: ();
        on_set: sync
    }

    fn popup(&self) -> Option<&dyn aylis_core::Popup> {
        Some(self)
    }

    fn popup_mut(&mut self) -> Option<&mut dyn aylis_core::Popup> {
        Some(self)
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if matches!(name, "open" | "light_dismiss") {
            sync_light_dismiss(ctx, self.open, self.light_dismiss);
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let hit = self.rows.borrow().iter().position(|r| r.contains(event.position));
        if let Some(i) = hit {
            self.select(ctx, i as i64);
        }
    }

    // Destinos que não cabem: a roda rola a lista.
    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        let max = self.max_scroll();
        let before = self.scroll.get();
        let after = (before - event.delta.y).clamp(0.0, max);
        if after != before {
            self.scroll.set(after);
            ctx.repaint();
            ctx.set_handled();
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if event.modifiers.ctrl || event.modifiers.alt || event.modifiers.meta {
            return;
        }
        let n = self.item_count() as i64;
        let to = match event.key {
            Key::Up => self.item_index - 1,
            Key::Down => self.item_index + 1,
            Key::Home => 0,
            Key::End => n - 1,
            _ => return,
        };
        self.select(ctx, to);
        ctx.set_handled();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let theme = ctx.theme;
        canvas.save();
        canvas.clip_rect(r);
        canvas.fill_rect(r, 0.0, &Brush::Solid(theme.color("surface")));
        canvas.draw_line(PointF::new(r.right() - 0.5, r.y), PointF::new(r.right() - 0.5, r.bottom()), &Stroke::new(theme.color("border"), 1.0));
        let collapsed = self.collapsed();
        let mut y = 12.0;
        if !self.title.is_empty() && !collapsed {
            let mut t = ctx.text_style();
            t.font.weight = FontWeight::SemiBold;
            t.font.size += 2.0;
            canvas.draw_text(&self.title, RectF::new(24.0, y, r.width - 32.0, 36.0), &t);
            y += 44.0;
        }
        let icons = split(&self.icons);
        let (sel_fill, sel_fg) = indicator(ctx);
        let mut rows = Vec::new();
        let items = split(&self.items);
        // A lista rola abaixo do título (os destinos que não cabem).
        self.list_span.set((y, items.len() as f32 * DRAWER_ROW));
        let scroll = self.scroll.get().min(self.max_scroll());
        self.scroll.set(scroll);
        let list_top = y;
        canvas.clip_rect(RectF::new(r.x, list_top, r.width, (r.height - list_top).max(0.0)));
        y -= scroll;
        for (i, item) in items.iter().enumerate() {
            let row = if collapsed { RectF::new(8.0, y, r.width - 16.0, 48.0) } else { RectF::new(12.0, y, r.width - 24.0, 48.0) };
            let selected = i as i64 == self.item_index;
            if selected {
                canvas.fill_rect(row, 24.0, &Brush::Solid(sel_fill));
            }
            let fg = if selected { sel_fg } else { theme.color("text") };
            let side = 22.0;
            if let Some(icon) = icons.get(i).filter(|s| !s.is_empty()) {
                let ix = if collapsed { row.x + (row.width - side) / 2.0 } else { row.x + 16.0 };
                ctx.draw_icon(canvas, icon, RectF::new(ix, row.y + (row.height - side) / 2.0, side, side), fg);
            }
            if !collapsed {
                let mut t = ctx.text_style();
                t.color = fg;
                t.font.weight = if selected { FontWeight::SemiBold } else { FontWeight::Normal };
                canvas.draw_text(item, RectF::new(row.x + 52.0, row.y, row.width - 60.0, row.height), &t);
            }
            if ctx.state.focused && selected {
                canvas.stroke_rect(row, 24.0, &Stroke::new(theme.color("focus_ring"), 2.0));
            }
            // A linha escondida sob o título não pega o clique.
            rows.push(if row.y < list_top { RectF::new(row.x, row.y, row.width, (row.bottom() - list_top).max(0.0)).offset(0.0, list_top - row.y) } else { row });
            y += DRAWER_ROW;
        }
        canvas.restore();
        *self.rows.borrow_mut() = rows;
    }
}

/// Os destinos para o leitor de tela, com o escolhido.
impl aylis_core::AccessibleItems for NavigationDrawer {
    fn access_items(&self, _ui: &Ui, _id: ComponentId) -> Vec<AccessItem> {
        let rows = self.rows.borrow();
        split(&self.items)
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let item = AccessItem::new(ItemRole::ListItem, *name).selected(i as i64 == self.item_index);
                match rows.get(i) {
                    Some(r) if r.height > 0.0 => item.rect(*r),
                    _ => item,
                }
            })
            .collect()
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: ItemAction) -> bool {
        self.select(ctx, index as i64);
        true
    }
}

// ===========================================================================
// BottomNavigation
// ===========================================================================

/// Barra de navegação do rodapé (o `v-bottom-navigation`, a "navigation bar" do Material
/// 3): 3 a 5 destinos com ícone e nome; o escolhido ganha a pílula atrás do ícone.
pub struct BottomNavigation {
    pub base: ControlBase,
    /// Os nomes dos destinos.
    pub items: Vec<String>,
    /// Os ícones dos destinos, na mesma ordem.
    pub icons: Vec<String>,
    /// O destino escolhido (a partir de 0).
    pub item_index: i64,
    /// O `FormStack` que mostra as telas: o destino escolhido é a aba dele, e
    /// tocar de novo no escolhido volta à primeira tela da aba.
    pub form_stack: Option<ComponentId>,
}

impl Default for BottomNavigation {
    fn default() -> Self {
        let mut base = ControlBase::new(360.0, 72.0);
        base.set_align(Align::Bottom).set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self { base, items: aylis_core::texts(["Início", "Buscar", "Favoritos", "Perfil"]), icons: aylis_core::texts(["home", "search", "heart", "user"]), item_index: 0, form_stack: None }
    }
}

impl BottomNavigation {
    fn item_count(&self) -> usize {
        split(&self.items).len()
    }

    /// O destino lido e pintado: de -1 ao último (o código pode ter gravado fora).
    fn current(&self) -> i64 {
        self.item_index.clamp(-1, self.item_count() as i64 - 1)
    }

    fn select(&mut self, ctx: &mut EventCtx<'_>, i: i64) {
        let n = split(&self.items).len() as i64;
        let i = i.clamp(0, (n - 1).max(0));
        if i != self.item_index {
            self.item_index = i;
            self.show_tab(ctx);
            ctx.fire("on_change", EventArgs::Value(i.into()));
            ctx.repaint();
        }
    }

    /// O destino escolhido na pilha ligada.
    fn show_tab(&self, ctx: &mut EventCtx<'_>) {
        if let Some(stack) = self.form_stack.filter(|_| !ctx.ui.design_mode()) {
            let _ = ctx.ui.set_prop(stack, "tab_index", self.current().max(0));
        }
    }
}

impl Component for BottomNavigation {
    leaf_control!("BottomNavigation");

    properties! {
        items: Vec<String> => "Data",
        icons: Vec<String> => "Appearance",
        item_index: i64 [index(item_count)] => "Data",
        form_stack: Option<ComponentId> => "Behavior";
        events: on_change: i64
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if matches!(name, "item_index" | "form_stack") {
            self.show_tab(ctx);
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let n = split(&self.items).len();
        if n > 0 && event.button == PointerButton::Primary {
            let w = self.base.bounds().width / n as f32;
            let to = (event.position.x / w) as i64;
            // De novo no escolhido: volta à primeira tela da aba.
            if let Some(stack) = self.form_stack.filter(|_| to == self.item_index) {
                let _ = ctx.ui.invoke(stack, "pop_to_root", &[]);
            }
            self.select(ctx, to);
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if event.modifiers.ctrl || event.modifiers.alt || event.modifiers.meta {
            return;
        }
        let to = match event.key {
            Key::Left => self.current() - 1,
            Key::Right => self.current() + 1,
            Key::Home => 0,
            Key::End => self.item_count() as i64 - 1,
            _ => return,
        };
        self.select(ctx, to);
        ctx.set_handled();
    }

    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        if ctx.look().is_ios() {
            return self.paint_ios(canvas, ctx);
        }
        let r = ctx.rect;
        let theme = ctx.theme;
        canvas.fill_rect(r, 0.0, &Brush::Solid(theme.color("surface_2")));
        let items = split(&self.items);
        let icons = split(&self.icons);
        if items.is_empty() {
            return;
        }
        let (pill, on) = indicator(ctx);
        let w = r.width / items.len() as f32;
        for (i, item) in items.iter().enumerate() {
            let cx = r.x + w * (i as f32 + 0.5);
            let selected = i as i64 == self.current();
            let pill_r = RectF::new(cx - 32.0, r.y + 12.0, 64.0, 32.0);
            if selected {
                canvas.fill_rect(pill_r, 16.0, &Brush::Solid(pill));
                if ctx.state.focused {
                    canvas.stroke_rect(pill_r.inflate(2.0), 18.0, &Stroke::new(theme.color("focus_ring"), 2.0));
                }
            }
            let fg = if selected { on } else { theme.color("text_muted") };
            if let Some(icon) = icons.get(i).filter(|s| !s.is_empty()) {
                ctx.draw_icon(canvas, icon, RectF::new(cx - 12.0, pill_r.y + 4.0, 24.0, 24.0), fg);
            }
            let mut t = ctx.text_style();
            t.h_align = TextAlign::Center;
            t.font.size = (t.font.size * 0.85).round();
            t.font.weight = if selected { FontWeight::SemiBold } else { FontWeight::Normal };
            t.color = if selected { theme.color("text") } else { theme.color("text_muted") };
            canvas.draw_text(item, RectF::new(cx - w / 2.0, pill_r.bottom() + 2.0, w, 20.0), &t);
        }
    }
}

impl BottomNavigation {
    /// A "tab bar" do iOS: barra translúcida com ícone e nome; no iOS 26, uma cápsula de
    /// Liquid Glass flutuando sobre o conteúdo, com o item escolhido numa pílula.
    fn paint_ios(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let theme = ctx.theme;
        let items = split(&self.items);
        let icons = split(&self.icons);
        let glass = ctx.look() == aylis_core::Look::Ios26;
        let area = if glass {
            let h = (r.height - 14.0).clamp(40.0, 64.0);
            let a = RectF::new(r.x + 14.0, r.y + (r.height - h) / 2.0, r.width - 28.0, h);
            crate::platform::paint_glass(canvas, ctx, a, h / 2.0, None);
            a
        } else {
            canvas.fill_rect(r, 0.0, &Brush::Solid(theme.color("surface").with_opacity(0.94)));
            canvas.draw_line(PointF::new(r.x, r.y + 0.5), PointF::new(r.right(), r.y + 0.5), &Stroke::new(theme.color("border"), 0.5));
            r
        };
        if items.is_empty() {
            return;
        }
        let w = area.width / items.len() as f32;
        let tint = theme.color("primary");
        for (i, item) in items.iter().enumerate() {
            let cell = RectF::new(area.x + i as f32 * w, area.y, w, area.height);
            let selected = i as i64 == self.current();
            if selected && glass {
                let pill = cell.inflate(-4.0);
                let bg = if theme.dark { Color::WHITE.with_opacity(0.14) } else { Color::BLACK.with_opacity(0.07) };
                canvas.fill_rect(pill, pill.height / 2.0, &Brush::Solid(bg));
            }
            if selected && ctx.state.focused {
                canvas.stroke_rect(cell.inflate(-2.0), 12.0, &Stroke::new(theme.color("focus_ring"), 2.0));
            }
            let fg = if selected { tint } else { theme.color("text") };
            let icon_side = 24.0;
            let label_h = 13.0;
            let top = cell.y + (cell.height - icon_side - label_h - 2.0) / 2.0;
            if let Some(icon) = icons.get(i).filter(|s| !s.is_empty()) {
                ctx.draw_icon(canvas, icon, RectF::new(cell.x + (w - icon_side) / 2.0, top, icon_side, icon_side), fg);
            }
            let mut t = ctx.text_style();
            t.h_align = TextAlign::Center;
            t.font.size = 10.0;
            t.font.weight = FontWeight::Medium;
            t.color = fg;
            canvas.draw_text(item, RectF::new(cell.x, top + icon_side + 2.0, w, label_h), &t);
        }
    }
}

/// Os destinos para o leitor de tela, com o escolhido (o lugar de cada um, na largura
/// dividida igual).
impl aylis_core::AccessibleItems for BottomNavigation {
    fn access_items(&self, _ui: &Ui, _id: ComponentId) -> Vec<AccessItem> {
        let items = split(&self.items);
        let b = self.base.bounds();
        let w = b.width / items.len().max(1) as f32;
        items
            .iter()
            .enumerate()
            .map(|(i, name)| AccessItem::new(ItemRole::Tab, *name).selected(i as i64 == self.current()).rect(RectF::new(i as f32 * w, 0.0, w, b.height)))
            .collect()
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: ItemAction) -> bool {
        self.select(ctx, index as i64);
        true
    }
}

// ===========================================================================
// BottomSheet
// ===========================================================================

/// Folha que sobe do rodapé (o `v-bottom-sheet`, a "sheet" do iOS): um contêiner com
/// cantos de cima arredondados e a alça; aparece com `open` (na altura `sheet_height`).
/// Com `detents` (alturas: frações do pai, como `0.4;0.9`, ou pontos), arrastar a alça
/// muda a altura e solta encaixando na mais perto; puxar bem para baixo fecha
/// (`on_close`). Coloque os controles dentro.
pub struct BottomSheet {
    pub base: ControlBase,
    /// Aberta (aparece); fechada, some.
    pub open: bool,
    /// A altura da folha aberta, em pontos.
    pub sheet_height: f32,
    /// As alturas de encaixe ao arrastar a alça, separadas por `;`: até 1 é fração do pai
    /// (`0.4;0.9`), acima são pontos. Vazio: a alça não muda a altura.
    pub detents: String,
    /// Aberta, fecha também com o clique fora dela (a folha modal); o Esc fecha sempre que o
    /// foco está nela. Desligado por padrão.
    pub light_dismiss: bool,
    drag: Cell<Option<(f32, f32)>>,
}

impl Default for BottomSheet {
    fn default() -> Self {
        let mut base = ControlBase::new(360.0, 280.0);
        base.set_align(Align::Bottom).set_padding([16.0, 28.0, 16.0, 16.0]);
        Self { base, open: true, sheet_height: 280.0, detents: String::new(), light_dismiss: false, drag: Cell::new(None) }
    }
}

impl BottomSheet {
    /// As alturas dos detents, em pontos (o pai dá a referência das frações).
    pub fn detent_heights(&self, parent_height: f32) -> Vec<f32> {
        let mut out: Vec<f32> = self
            .detents
            .split(';')
            .filter_map(|d| d.trim().parse::<f32>().ok())
            .map(|d| if d <= 1.0 { d * parent_height } else { d })
            .collect();
        out.sort_by(|a, b| a.total_cmp(b));
        out
    }

    fn apply(&mut self) {
        self.base.set_height(self.sheet_height);
        self.base.set_visible(self.open);
    }

    fn sync(&mut self, name: &str) {
        if matches!(name, "open" | "sheet_height") {
            self.apply();
        }
    }

    /// A folha não passa da altura do pai (o topo dela fica no form).
    fn fit_parent(&mut self, ctx: &mut EventCtx<'_>) {
        let Some(parent) = ctx.ui.parent(ctx.id).and_then(|p| ctx.ui.control(p)).map(|cb| cb.bounds().height) else { return };
        if parent > 0.0 && self.base.height() > parent {
            self.base.set_height(parent);
            ctx.invalidate();
        }
    }
}

impl BottomSheet {
    /// Fecha pelo usuário (a alça, o Esc, o clique fora) e avisa em `on_close`.
    fn close_by_user(&mut self, ctx: &mut EventCtx<'_>) {
        self.open = false;
        self.base.set_visible(false);
        ctx.ui.forget_popup(ctx.id);
        ctx.fire("on_close", EventArgs::None);
        ctx.invalidate();
    }
}

impl aylis_core::Popup for BottomSheet {
    fn dismissed(&mut self, ctx: &mut EventCtx<'_>) -> bool {
        self.close_by_user(ctx);
        true
    }
}

impl Component for BottomSheet {
    leaf_control!("BottomSheet");

    properties! {
        open: bool => "Behavior",
        sheet_height: f32 => "Layout",
        detents: String as NumberList => "Behavior",
        light_dismiss: bool => "Behavior";
        events: on_close: ();
        on_set: sync
    }

    fn popup(&self) -> Option<&dyn aylis_core::Popup> {
        Some(self)
    }

    fn popup_mut(&mut self) -> Option<&mut dyn aylis_core::Popup> {
        Some(self)
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if matches!(name, "open" | "light_dismiss") {
            sync_light_dismiss(ctx, self.open, self.light_dismiss);
        }
        if matches!(name, "open" | "sheet_height") {
            self.fit_parent(ctx);
        }
    }

    fn resized(&mut self, ctx: &mut EventCtx<'_>) {
        self.fit_parent(ctx);
    }

    // O Esc com o foco num controle de dentro fecha (o da folha com `light_dismiss` chega ao
    // núcleo, que fecha e devolve o foco).
    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if event.key == Key::Escape && self.open && !ctx.ui.is_popup_open(ctx.id) {
            self.close_by_user(ctx);
            ctx.set_handled();
        }
    }

    fn pointer_down(&mut self, _ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        // Só a faixa da alça arrasta (o resto é do conteúdo).
        if !self.detents.is_empty() && event.position.y < 28.0 {
            let b = self.base.bounds();
            self.drag.set(Some((b.y + event.position.y, b.height)));
        }
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if let Some((y0, h0)) = self.drag.get() {
            let y = self.base.bounds().y + event.position.y;
            let h = (h0 - (y - y0)).max(40.0);
            self.base.set_height(h);
            ctx.invalidate();
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, _event: &PointerEvent) {
        if self.drag.take().is_none() {
            return;
        }
        let parent = ctx.ui.parent(ctx.id).and_then(|p| ctx.ui.bounds(p)).map_or(800.0, |b| b.height);
        let heights = self.detent_heights(parent);
        let h = self.base.height();
        if heights.first().is_some_and(|min| h < min * 0.6) {
            self.close_by_user(ctx);
        } else if let Some(best) = heights.iter().copied().min_by(|a, b| (a - h).abs().total_cmp(&(b - h).abs())) {
            self.sheet_height = best;
            self.base.set_height(best);
        }
        ctx.invalidate();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let radius = if ctx.look().is_ios() { 34.0 } else { 28.0 };
        if ctx.look() == aylis_core::Look::Ios26 {
            // A "sheet" do iOS 26 é de vidro, com cantos grandes.
            canvas.save();
            canvas.clip_rect(r);
            crate::platform::paint_glass(canvas, ctx, RectF::new(r.x + 6.0, r.y, r.width - 12.0, r.height + radius), radius, None);
            canvas.restore();
            canvas.fill_rect(RectF::new(r.x + (r.width - 36.0) / 2.0, r.y + 8.0, 36.0, 5.0), 2.5, &Brush::Solid(ctx.theme.color("text_muted").with_opacity(0.5)));
            return;
        }
        canvas.draw_shadow(r, radius, &Shadow::new(Color::rgba(0, 0, 0, 50), 16.0, 0.0, -2.0));
        // Cantos de baixo retos: um retângulo arredondado que passa da borda inferior.
        canvas.save();
        canvas.clip_rect(r);
        canvas.fill_rect(RectF::new(r.x, r.y, r.width, r.height + radius), radius, &Brush::Solid(ctx.theme.color("surface")));
        canvas.restore();
        canvas.fill_rect(RectF::new(r.x + (r.width - 32.0) / 2.0, r.y + 10.0, 32.0, 4.0), 2.0, &Brush::Solid(ctx.theme.color("text_muted").with_opacity(0.4)));
    }
}

// ===========================================================================
// Carousel
// ===========================================================================

/// Slides (o `v-carousel` / `v-window`): os controles de dentro, um de cada vez. `index`
/// é o slide; `interval` (ms, 0 = parado) passa sozinho, menos com o mouse em cima ou o foco
/// dentro (para quem está lendo); setas nas laterais (`show_arrows`; desligadas, o slide usa a
/// largura toda), bolinhas embaixo e arrastar para os lados (o mouse também por cima do
/// slide). Com o foco, ←/→ trocam e Home/End vão às pontas. `on_change`.
pub struct Carousel {
    pub base: ControlBase,
    /// O slide mostrado (a partir de 0, na ordem dos filhos).
    pub index: i64,
    /// Passa para o próximo sozinho a cada tantos ms; 0 = parado.
    pub interval: u32,
    /// Mostra as setas de anterior e próximo nas laterais.
    pub show_arrows: bool,
    /// Depois do último volta ao primeiro (e antes do primeiro, o último); desligado, para
    /// nas pontas.
    pub cycle: bool,
    drag: Cell<Option<f32>>,
}

impl Default for Carousel {
    fn default() -> Self {
        let mut base = ControlBase::new(480.0, 260.0);
        base.set_padding([ARROW_ROOM, 0.0, ARROW_ROOM, 28.0]).set_clip_children(true).set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self { base, index: 0, interval: 0, show_arrows: true, cycle: true, drag: Cell::new(None) }
    }
}

/// O espaço das setas de cada lado do slide (com `show_arrows`).
const ARROW_ROOM: f32 = 44.0;

impl Carousel {
    fn slides(ui: &Ui, id: ComponentId) -> Vec<ComponentId> {
        ui.children(id).to_vec()
    }

    /// Só o slide `index` aparece (sem mexer no `index`: ao carregar, ele vem antes dos
    /// slides).
    fn apply_visibility(&self, ui: &mut Ui, id: ComponentId) {
        let mut hidden = Vec::new();
        for (i, s) in Self::slides(ui, id).into_iter().enumerate() {
            if let Some(cb) = ui.control_mut(s) {
                cb.set_visible(i as i64 == self.index);
            }
            if i as i64 != self.index {
                hidden.push(s);
            }
        }
        // O foco num campo do slide que saiu vai para o próximo, depois do handler (dentro
        // dele, os slides ainda não contam na ordem do Tab).
        ui.poster().post(move |ui| hidden.iter().for_each(|&s| ui.drop_unusable_focus(s)));
    }

    /// O espaço das setas segue o `show_arrows` (o padding que o app mudou fica).
    fn sync(&mut self, name: &str) {
        if name == "show_arrows" {
            let p = self.base.padding();
            let (from, to) = if self.show_arrows { (0.0, ARROW_ROOM) } else { (ARROW_ROOM, 0.0) };
            let side = |v: f32| if v == from { to } else { v };
            self.base.set_padding([side(p.left), p.top, side(p.right), p.bottom]);
        }
    }

    /// O mouse está em cima ou o foco está dentro: o `interval` espera.
    /// (Durante o `timer` o controle está fora da árvore: o retângulo vem do `base`.)
    fn paused(&self, ctx: &EventCtx<'_>) -> bool {
        let root = ctx.ui.root_of(ctx.id);
        let focus_inside = ctx.ui.focused(root).is_some_and(|f| f == ctx.id || ctx.ui.is_ancestor(ctx.id, f));
        let rect = ctx.ui.to_form(ctx.id, self.base.bounds());
        let hover = ctx.ui.pointer_position(root).is_some_and(|p| rect.contains(p));
        focus_inside || hover
    }

    /// Arrastou de `x0` a `x1` (no form): mais de 40 pontos troca para o lado do gesto.
    fn drag_to(&mut self, ctx: &mut EventCtx<'_>, x0: f32, x1: f32) -> bool {
        let dx = x1 - x0;
        if dx.abs() <= 40.0 {
            return false;
        }
        let i = self.index + if dx < 0.0 { 1 } else { -1 };
        self.show(ctx, i);
        true
    }

    fn show(&mut self, ctx: &mut EventCtx<'_>, index: i64) {
        if self.place(ctx, index) {
            let index = self.index;
            ctx.fire("on_change", EventArgs::Value(index.into()));
        }
    }

    /// Mostra o slide `index` (sem avisar); devolve se mudou.
    fn place(&mut self, ctx: &mut EventCtx<'_>, index: i64) -> bool {
        let slides = Self::slides(ctx.ui, ctx.id);
        let n = slides.len() as i64;
        if n == 0 {
            return false;
        }
        let index = if self.cycle { index.rem_euclid(n) } else { index.clamp(0, n - 1) };
        let changed = index != self.index;
        self.index = index;
        for (i, s) in slides.iter().enumerate() {
            if let Some(cb) = ctx.ui.control_mut(*s) {
                cb.set_visible(i as i64 == index);
            }
        }
        ctx.ui.invalidate();
        changed
    }

    pub fn next(ui: &mut Ui, id: ComponentId) {
        let i = ui.get::<Carousel>(id).map_or(0, |c| c.index);
        let _ = ui.set_prop(id, "index", i + 1);
    }
}

impl Component for Carousel {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn layout_hooks(&self) -> Option<&dyn aylis_core::LayoutHooks> {
        Some(self)
    }

    fn child_pointer_mut(&mut self) -> Option<&mut dyn aylis_core::ChildPointer> {
        Some(self)
    }

    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    leaf_control!("Carousel");

    // No toque, o arrasto vira rolagem e o soltar não chega aqui: o deslizar do núcleo troca
    // de item (o mouse continua pelo `pointer_up`).
    fn swipe(&mut self, ctx: &mut EventCtx<'_>, event: &aylis_core::SwipeEvent) {
        let step = match event.direction {
            aylis_core::SwipeDirection::Left => 1,
            aylis_core::SwipeDirection::Right => -1,
            _ => return,
        };
        let i = self.index + step;
        self.show(ctx, i);
        ctx.set_handled();
    }

    properties! {
        index: i64 => "Data",
        interval: u32 as Duration => "Behavior",
        show_arrows: bool => "Appearance",
        cycle: bool => "Behavior";
        events: on_change: i64;
        on_set: sync
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        // Slide acrescentado em execução: só o atual aparece. Liberado o último (o atual),
        // o anterior aparece.
        if name == "child_added" {
            self.apply_visibility(ctx.ui, ctx.id);
        }
        if name == "child_freed" {
            let n = Self::slides(ctx.ui, ctx.id).len() as i64;
            if n > 0 && self.index >= n {
                self.show(ctx, n - 1);
            }
            self.apply_visibility(ctx.ui, ctx.id);
            ctx.invalidate();
        }
        // Pelo código: o `on_change` sai do `set_prop` (com o índice já ajustado aqui).
        if name == "index" {
            let i = self.index;
            self.index = -1;
            self.place(ctx, i);
            if self.index < 0 {
                // Sem slides ainda: guarda o pedido (o `place` ajusta quando eles chegarem).
                self.index = i.max(0);
            }
        }
    }

    fn resized(&mut self, ctx: &mut EventCtx<'_>) {
        let slides = Self::slides(ctx.ui, ctx.id);
        let wrong = slides.iter().enumerate().any(|(i, s)| ctx.ui.control(*s).is_some_and(|c| c.visible() != (i as i64 == self.index)));
        if wrong {
            let i = self.index;
            self.show(ctx, i);
        }
    }

    fn pointer_down(&mut self, _ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        self.drag.set(Some(event.position.x));
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let b = self.base.bounds();
        let start = self.drag.take();
        // Arrastou: vai para o lado do gesto.
        if let Some(x0) = start {
            if self.drag_to(ctx, x0, event.position.x) {
                return;
            }
        }
        let p = event.position;
        if self.show_arrows && p.x < ARROW_ROOM {
            let i = self.index.saturating_sub(1);
            self.show(ctx, i);
        } else if self.show_arrows && p.x > b.width - ARROW_ROOM {
            let i = self.index.saturating_add(1);
            self.show(ctx, i);
        } else if p.y > b.height - 28.0 {
            let n = Self::slides(ctx.ui, ctx.id).len();
            if n > 0 {
                let dots_w = n as f32 * 16.0;
                let i = ((p.x - (b.width - dots_w) / 2.0) / 16.0).floor() as i64;
                if (0..n as i64).contains(&i) {
                    self.show(ctx, i);
                }
            }
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if event.modifiers.ctrl || event.modifiers.alt || event.modifiers.meta {
            return;
        }
        let n = Self::slides(ctx.ui, ctx.id).len() as i64;
        let to = match event.key {
            Key::Left => self.index.saturating_sub(1),
            Key::Right => self.index.saturating_add(1),
            Key::Home => 0,
            Key::End => n - 1,
            _ => return,
        };
        // As setas dão a volta só com `cycle` (o `show` decide); Home/End param nas pontas.
        self.show(ctx, to);
        ctx.set_handled();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let n = ctx.ui.children(ctx.id).len();
        let muted = ctx.theme.color("text_muted");
        if ctx.state.focused {
            canvas.stroke_rect(r.inflate(-1.0), ctx.style.radius, &Stroke::new(ctx.theme.color("focus_ring"), 2.0));
        }
        if self.show_arrows && n > 1 {
            for (x, icon) in [(6.0, "chevron-left"), (r.width - 38.0, "chevron-right")] {
                let b = RectF::new(x, (r.height - 28.0 - 32.0) / 2.0, 32.0, 32.0);
                canvas.fill_ellipse(b, &Brush::Solid(ctx.theme.color("surface_2")));
                ctx.draw_icon(canvas, icon, b.inflate(-7.0), ctx.theme.color("text"));
            }
        }
        let dots_w = n as f32 * 16.0;
        for i in 0..n {
            let c = PointF::new((r.width - dots_w) / 2.0 + i as f32 * 16.0 + 8.0, r.height - 14.0);
            let current = i as i64 == self.index;
            let d = if current { 8.0 } else { 6.0 };
            canvas.fill_ellipse(RectF::new(c.x - d / 2.0, c.y - d / 2.0, d, d), &Brush::Solid(if current { accent(ctx) } else { muted.with_opacity(0.5) }));
        }
    }
}

impl aylis_core::Timed for Carousel {
    fn timer_interval(&self) -> Option<f64> {
        (self.interval > 0).then(|| f64::from(self.interval) / 1000.0)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        if self.paused(ctx) {
            return;
        }
        let i = self.index.saturating_add(1);
        self.show(ctx, i);
    }
}

/// Acompanha os slides acrescentados e liberados em execução.
impl aylis_core::LayoutHooks for Carousel {
    fn tracks_children(&self) -> bool {
        true
    }
}

/// O mouse que aperta num slide e solta nele mesmo, mais de 40 pontos para o lado, troca de
/// slide (o slide pega o mouse, e o `pointer_up` não chega ao carrossel).
impl aylis_core::ChildPointer for Carousel {
    fn child_pressed(&mut self, ctx: &mut EventCtx<'_>, child: ComponentId, event: &PointerEvent) {
        if event.kind == aylis_core::PointerKind::Touch {
            return; // no toque, o deslizar do núcleo
        }
        let at = ctx.ui.absolute_rect(child).map_or(event.position.x, |r| r.x + event.position.x);
        self.drag.set(Some(at));
    }

    fn child_clicked(&mut self, ctx: &mut EventCtx<'_>, _child: ComponentId) {
        let (Some(x0), Some(pointer)) = (self.drag.take(), ctx.ui.click_pointer()) else { return };
        self.drag_to(ctx, x0, pointer.form_position.x);
    }
}

/// Os slides para o leitor de tela: "1 de 3", com o atual selecionado.
impl aylis_core::AccessibleItems for Carousel {
    fn access_items(&self, ui: &Ui, id: ComponentId) -> Vec<AccessItem> {
        let n = Self::slides(ui, id).len();
        (0..n).map(|i| AccessItem::new(ItemRole::Tab, aylis_core::messages::tf("{0} de {1}", &[&(i + 1), &n])).selected(i as i64 == self.index)).collect()
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: ItemAction) -> bool {
        self.show(ctx, index as i64);
        true
    }
}

// ===========================================================================
// SpeedDial
// ===========================================================================

/// Botão flutuante que abre ações (o `v-speed-dial`): o botão principal fica no canto de baixo
/// à direita do controle; aberto (`open`), as ações (`icons`, com `labels` ao lado) aparecem
/// numa camada por cima do form (o serviço de popup do núcleo), acima do botão ou, sem lugar
/// em cima, embaixo dele, sem sair do form. `on_item` com o índice da ação. Fecha com a ação,
/// com o botão, com o clique fora e com o Esc. Só o botão pega o clique: o resto do retângulo
/// deixa o clique passar para quem está embaixo.
pub struct SpeedDial {
    pub base: ControlBase,
    /// O ícone do botão principal.
    pub icon: String,
    /// Os ícones das ações (uma ação para cada).
    pub icons: Vec<String>,
    /// Os nomes das ações ao lado dos ícones, na mesma ordem; vazio: só os
    /// ícones.
    pub labels: Vec<String>,
    /// Aberto: as ações aparecem perto do botão principal.
    pub open: bool,
    /// A camada com as ações, enquanto aberto.
    layer: Option<ComponentId>,
}

impl Default for SpeedDial {
    fn default() -> Self {
        let mut base = ControlBase::new(180.0, 240.0);
        base.set_cursor(CursorShape::Pointer);
        Self { base, icon: "plus".into(), icons: aylis_core::texts(["edit", "upload", "trash"]), labels: aylis_core::texts(["Editar", "Enviar", "Apagar"]), open: false, layer: None }
    }
}

const FAB: f32 = 56.0;
/// O botão de cada ação (o visual clássico) e o passo entre elas.
const ACTION: f32 = 40.0;
const ACTION_STEP: f32 = 52.0;
/// A pílula de cada ação no Material 3 e o passo entre elas.
const PILL: f32 = 56.0;
const PILL_STEP: f32 = 64.0;

/// A ação escolhida na camada (para o SpeedDial).
struct PickedAction(usize);

/// O botão principal no retângulo `size` do controle.
fn fab_rect(width: f32, height: f32) -> RectF {
    RectF::new(width - FAB, height - FAB, FAB, FAB)
}

/// A distância entre o botão e a primeira ação, o passo e a altura de cada uma.
fn stack_metrics(m3: bool) -> (f32, f32, f32) {
    if m3 { (8.0, PILL_STEP, PILL) } else { (ACTION_STEP - ACTION, ACTION_STEP, ACTION) }
}

/// A altura da pilha de `n` ações.
fn stack_height(n: usize, m3: bool) -> f32 {
    let (gap, step, _) = stack_metrics(m3);
    (n as f32 * step - gap).max(0.0)
}

impl SpeedDial {
    fn opened(&mut self, ctx: &mut EventCtx<'_>, open: bool) {
        self.open = open;
        if open { self.open_layer(ctx) } else { self.close_layer(ctx) }
        ctx.repaint();
    }

    /// Abre a camada das ações em cima do botão (embaixo, sem lugar em cima).
    fn open_layer(&mut self, ctx: &mut EventCtx<'_>) {
        // No designer, as ações ficam no próprio controle (veja a pintura).
        if ctx.ui.design_mode() || self.layer.is_some_and(|l| ctx.ui.contains(l)) {
            return;
        }
        let n = split(&self.icons).len();
        if n == 0 {
            return;
        }
        let m3 = ctx.ui.theme_of(ctx.id).look == aylis_core::Look::Material3;
        let b = self.base.bounds();
        let fab = ctx.ui.to_form(ctx.id, fab_rect(b.width, b.height).offset(b.x, b.y));
        let (gap, _, _) = stack_metrics(m3);
        let size = aylis_core::SizeF::new(b.width.max(FAB), stack_height(n, m3));
        let placement = aylis_core::PopupPlacement::new(aylis_core::PopupSide::Above).align(aylis_core::PopupAlign::End).gap(gap);
        let layer = SpeedDialActions { base: ControlBase::new(size.width, size.height), owner: ctx.id, downward: false, hits: RefCell::new(Vec::new()) };
        let (id, placed) = ctx.ui.open_popup(ctx.id, layer, fab, size, &placement, aylis_core::PopupOptions::default());
        if let Some(l) = ctx.ui.get_mut::<SpeedDialActions>(id) {
            l.downward = placed.side == aylis_core::PopupSide::Below;
        }
        self.layer = Some(id);
    }

    fn close_layer(&mut self, ctx: &mut EventCtx<'_>) {
        if let Some(l) = self.layer.take() {
            ctx.ui.close_popup(l);
        }
    }

    /// As ações na `area` (do tamanho da pilha), a primeira junto ao botão: embaixo da área
    /// (`downward` falso, a pilha sobe) ou em cima (desce). Devolve onde cada uma pega o clique.
    fn paint_actions(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, area: RectF, downward: bool, color: Color, fill: Option<Color>) -> Vec<RectF> {
        let m3 = ctx.look() == aylis_core::Look::Material3;
        let (_, step, item) = stack_metrics(m3);
        let labels = split(&self.labels);
        let mut hits = Vec::new();
        for (i, icon) in split(&self.icons).iter().enumerate() {
            let y = if downward { area.y + i as f32 * step } else { area.bottom() - item - i as f32 * step };
            if m3 {
                let theme = ctx.theme;
                let container = fill.or_else(|| theme.colors.get("primary_container").copied()).unwrap_or_else(|| theme.color("primary_soft"));
                let on_container = theme.colors.get("on_primary_container").copied().unwrap_or_else(|| theme.color("primary"));
                let label = labels.get(i).copied().unwrap_or("");
                let mut t = ctx.text_style();
                t.font.weight = FontWeight::Medium;
                t.color = on_container;
                let w = canvas.measure_text(label, &t).width + 24.0 + 24.0 + 12.0 + 8.0;
                let pill = RectF::new(area.right() - w, y, w, PILL);
                canvas.draw_shadow(pill, 28.0, &Shadow::new(Color::rgba(0, 0, 0, 40), 6.0, 0.0, 2.0));
                canvas.fill_rect(pill, 28.0, &Brush::Solid(container));
                ctx.draw_icon(canvas, icon, RectF::new(pill.x + 20.0, pill.y + 16.0, 24.0, 24.0), on_container);
                canvas.draw_text(label, RectF::new(pill.x + 52.0, pill.y, w - 60.0, PILL), &t);
                hits.push(pill);
            } else {
                let b = RectF::new(area.right() - FAB + (FAB - ACTION) / 2.0, y, ACTION, ACTION);
                canvas.draw_shadow(b, ACTION / 2.0, &Shadow::new(Color::rgba(0, 0, 0, 50), 6.0, 0.0, 2.0));
                canvas.fill_ellipse(b, &Brush::Solid(ctx.theme.color("surface")));
                ctx.draw_icon(canvas, icon, b.inflate(-10.0), color);
                let mut hit = b;
                if let Some(label) = labels.get(i).filter(|l| !l.is_empty()) {
                    let mut t = ctx.text_style();
                    let w = canvas.measure_text(label, &t).width + 16.0;
                    let lr = RectF::new(b.x - w - 8.0, b.y + 8.0, w, 24.0);
                    canvas.fill_rect(lr, 6.0, &Brush::Solid(ctx.theme.color("surface_2")));
                    t.h_align = TextAlign::Center;
                    canvas.draw_text(label, lr, &t);
                    hit = RectF::new(lr.x, b.y, b.right() - lr.x, b.height);
                }
                hits.push(hit);
            }
        }
        hits
    }

    /// O botão principal.
    fn paint_fab(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, color: Color) {
        let r = ctx.rect;
        let main = fab_rect(r.width, r.height);
        if ctx.look() == aylis_core::Look::Material3 {
            let theme = ctx.theme;
            let container = ctx.colors.fill.or_else(|| theme.colors.get("primary_container").copied()).unwrap_or_else(|| theme.color("primary_soft"));
            let on_container = theme.colors.get("on_primary_container").copied().unwrap_or_else(|| theme.color("primary"));
            let open = self.open || ctx.design;
            canvas.draw_shadow(main, if open { FAB / 2.0 } else { 16.0 }, &Shadow::new(Color::rgba(0, 0, 0, 50), 8.0, 0.0, 3.0));
            if open {
                canvas.fill_ellipse(main, &Brush::Solid(theme.color("primary")));
                ctx.draw_icon(canvas, "close", main.inflate(-16.0), theme.color("on_primary"));
            } else {
                canvas.fill_rect(main, 16.0, &Brush::Solid(container));
                ctx.draw_icon(canvas, &self.icon, main.inflate(-16.0), on_container);
            }
            return;
        }
        canvas.draw_shadow(main, 16.0, &Shadow::new(Color::rgba(0, 0, 0, 60), 10.0, 0.0, 4.0));
        canvas.fill_rect(main, 16.0, &Brush::Solid(color));
        let icon = if self.open { "close" } else { self.icon.as_str() };
        ctx.draw_icon(canvas, icon, main.inflate(-16.0), ctx.theme.color("on_primary"));
    }
}

impl aylis_core::PlatformHooks for SpeedDial {
    fn drawn_areas(&self, size: aylis_core::SizeF) -> Option<Vec<RectF>> {
        Some(vec![fab_rect(size.width, size.height)])
    }
}

impl Component for SpeedDial {
    fn platform_hooks(&self) -> Option<&dyn aylis_core::PlatformHooks> {
        Some(self)
    }

    fn platform_hooks_mut(&mut self) -> Option<&mut dyn aylis_core::PlatformHooks> {
        Some(self)
    }

    leaf_control!("SpeedDial");

    properties! {
        icon: String => "Appearance",
        icons: Vec<String> => "Appearance",
        labels: Vec<String> => "Appearance",
        open: bool => "Behavior";
        events: on_item: i64
    }

    /// Só o botão principal pega o clique (as ações abertas ficam na camada): o resto do
    /// retângulo deixa passar para quem está embaixo.
    fn contains_point(&self, local: PointF, size: aylis_core::SizeF) -> bool {
        fab_rect(size.width, size.height).contains(local)
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        match name {
            "open" => {
                let open = self.open;
                self.opened(ctx, open);
            }
            // As ações mudaram com a camada aberta: refaz.
            "icons" | "labels" if self.open => {
                self.close_layer(ctx);
                self.open_layer(ctx);
            }
            _ => {}
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let b = self.base.bounds();
        if fab_rect(b.width, b.height).contains(event.position) {
            let open = !self.open;
            self.opened(ctx, open);
        }
    }

    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn std::any::Any) {
        if let Some(PickedAction(i)) = message.downcast_ref::<PickedAction>() {
            ctx.fire("on_item", EventArgs::Value((*i as i64).into()));
            self.opened(ctx, false);
        }
    }

    fn notification(&mut self, freed: ComponentId) {
        // O núcleo fechou a camada (o clique fora, o Esc, o controle escondido).
        if self.layer == Some(freed) {
            self.layer = None;
            self.open = false;
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        // O fundo próprio (`fill`) vale mais que o destaque.
        let color = ctx.colors.fill.unwrap_or_else(|| accent(ctx));
        // No designer, as ações aparecem acima do botão, dentro do controle (é o tamanho que
        // ele reserva para elas); em execução, ficam na camada.
        if ctx.design {
            let r = ctx.rect;
            let m3 = ctx.look() == aylis_core::Look::Material3;
            let (gap, _, _) = stack_metrics(m3);
            let h = stack_height(split(&self.icons).len(), m3);
            let main = fab_rect(r.width, r.height);
            self.paint_actions(canvas, ctx, RectF::new(r.x, main.y - gap - h, r.width.max(FAB), h), false, color, ctx.colors.fill);
        }
        self.paint_fab(canvas, ctx, color);
    }
}

/// A camada com as ações de um [`SpeedDial`] aberto (por cima do form, pelo serviço de popup).
/// Desenha com as cores do SpeedDial e avisa ele da ação escolhida.
struct SpeedDialActions {
    base: ControlBase,
    owner: ComponentId,
    /// Abriu embaixo do botão (sem lugar em cima): a primeira ação fica em cima.
    downward: bool,
    hits: RefCell<Vec<RectF>>,
}

impl Component for SpeedDialActions {
    leaf_control!("SpeedDialActions");

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let hit = self.hits.borrow().iter().position(|r| r.contains(event.position));
        if let Some(i) = hit {
            let owner = self.owner;
            ctx.ui.send_message(owner, &PickedAction(i));
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let Some(dial) = ctx.ui.get::<SpeedDial>(self.owner) else { return };
        // As cores do SpeedDial: o `fill` dele e a variante.
        let colors = ctx.ui.control(self.owner).map(|cb| cb.colors()).unwrap_or_default();
        let variant = ctx.ui.control(self.owner).map_or("", |cb| cb.style());
        let color = colors.fill.unwrap_or_else(|| ctx.theme.color(match variant {
            "success" | "warning" | "danger" | "info" => variant,
            _ => "primary",
        }));
        *self.hits.borrow_mut() = dial.paint_actions(canvas, ctx, ctx.rect, self.downward, color, colors.fill);
    }
}

// ===========================================================================
// AvatarGroup
// ===========================================================================

/// Avatares empilhados (o `v-avatar-group`): as iniciais de `names`
/// sobrepostas; passando de `max`, o último mostra "+N".
pub struct AvatarGroup {
    pub base: ControlBase,
    /// Os nomes das pessoas: cada avatar mostra as iniciais.
    pub names: Vec<String>,
    /// As pessoas com mais detalhe, a lista de registros [`AVATAR_ITEM`]: o nome, as iniciais
    /// (vazio: as do nome), a cor (vazio: a do nome) e a dica sobre o avatar (vazio: o nome).
    /// Com algum item, vale no lugar do `names`.
    pub items: String,
    /// Quantos avatares aparecem; os que passarem viram o "+N" no último.
    pub max: u32,
    /// O diâmetro de cada avatar, em pontos.
    pub size: f32,
    /// A dica de cada avatar sob o mouse (o `hint` do item, ou o nome). Desligado, o
    /// `AvatarGroup` não mexe na dica: vale o `hint` do próprio controle (ou nenhuma, para quem
    /// abre um `Popover` próprio no `on_pointer_enter`).
    pub show_hints: bool,
    /// Os itens lidos do `items` (refeitos só quando ele muda).
    list: Vec<AvatarRecord>,
    /// O avatar sob o mouse (a dica é a dele).
    hover: Option<usize>,
}

/// Uma pessoa do `AvatarGroup` no JSON do `items`.
#[derive(serde::Deserialize, serde::Serialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct AvatarRecord {
    pub name: String,
    /// Vazio: as do nome.
    pub initials: String,
    /// Hex ou nome do tema; vazio: a cor do nome (a mesma do `Avatar`).
    pub color: String,
    /// Vazio: o nome.
    pub hint: String,
}

/// Uma pessoa do `AvatarGroup.items`.
pub const AVATAR_ITEM: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "AvatarItem",
    fields: &[("name", PropKind::String), ("initials", PropKind::String), ("color", PropKind::Color), ("hint", PropKind::String)],
};

impl Default for AvatarGroup {
    fn default() -> Self {
        let mut base = ControlBase::new(160.0, 40.0);
        base.set_hit_test(false);
        Self { base, names: aylis_core::texts(["Ana Lima", "Bruno Reis", "Carla Dias", "Davi Souza", "Eva Rocha"]), items: String::new(), max: 4, size: 36.0, show_hints: true, list: Vec::new(), hover: None }
    }
}

impl AvatarGroup {
    /// As pessoas mostradas: os `items` ou, sem eles, os `names`.
    fn people(&self) -> Vec<AvatarRecord> {
        if !self.list.is_empty() {
            return self.list.clone();
        }
        split(&self.names).into_iter().map(|n| AvatarRecord { name: n.to_string(), ..Default::default() }).collect()
    }

    /// O avatar no ponto (coordenadas do controle): o da frente ganha na sobreposição.
    fn avatar_at(&self, p: PointF, height: f32) -> Option<usize> {
        let n = self.people().len();
        let max = (self.max.max(1) as usize).min(n);
        let d = self.size;
        let (step, y) = (d * 0.7, (height - d) / 2.0);
        (0..max).rev().find(|&i| {
            let c = PointF::new(i as f32 * step + d / 2.0, y + d / 2.0);
            let (dx, dy) = (p.x - c.x, p.y - c.y);
            dx * dx + dy * dy <= d * d / 4.0
        })
    }

    fn sync(&mut self, name: &str) {
        if name == "items" {
            self.list = crate::records::parse_list(&self.items);
            // Com itens, a dica de cada avatar pede o mouse.
            self.base.set_hit_test(!self.list.is_empty());
        }
    }
}

/// As mesmas iniciais do `Avatar` (acentos combinados, emojis com ZWJ e bandeiras inteiros).
fn initials(name: &str) -> String {
    crate::widgets::initials_of(name, crate::widgets::AvatarInitials::Two)
}

impl Component for AvatarGroup {
    leaf_control!("AvatarGroup");

    properties! {
        names: Vec<String> => "Data",
        items: String as RecordList(&AVATAR_ITEM) => "Data",
        max: u32 => "Appearance",
        size: f32 => "Appearance",
        show_hints: bool => "Behavior";
        on_set: sync
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let over = self.avatar_at(event.position, self.base.bounds().height);
        if over != self.hover {
            self.hover = over;
            let people = self.people();
            let max = (self.max.max(1) as usize).min(people.len());
            let extra = people.len() - max;
            let hint = match over {
                // O "+N": quem ficou de fora.
                Some(i) if extra > 0 && i == max - 1 => people[i..].iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", "),
                Some(i) => people.get(i).map(|p| if p.hint.is_empty() { p.name.clone() } else { p.hint.clone() }).unwrap_or_default(),
                None => String::new(),
            };
            if self.show_hints {
                self.base.set_hint(hint);
            }
            ctx.repaint();
        }
    }

    fn pointer_leave(&mut self, _ctx: &mut EventCtx<'_>) {
        self.hover = None;
        if self.show_hints {
            self.base.set_hint(String::new());
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let people = self.people();
        let names: Vec<&str> = people.iter().map(|p| p.name.as_str()).collect();
        let max = (self.max.max(1) as usize).min(names.len());
        let extra = names.len() - max;
        let d = self.size;
        let step = d * 0.7;
        let y = (ctx.rect.height - d) / 2.0;
        let ring = ctx.theme.color("background");
        let mut t = ctx.text_style();
        t.h_align = TextAlign::Center;
        // Sobre a paleta de nomes (a mesma do Avatar): a cor própria do texto, ou branco.
        t.color = ctx.colors.text.unwrap_or(Color::WHITE);
        t.font.weight = FontWeight::SemiBold;
        t.font.size = (d * 0.38).round();
        let count = if extra > 0 { max } else { names.len() };
        for (i, name) in names.iter().take(count).enumerate() {
            let r = RectF::new(i as f32 * step, y, d, d);
            canvas.fill_ellipse(r.inflate(2.0), &Brush::Solid(ring));
            let person = &people[i];
            let (fill, text) = if extra > 0 && i == max - 1 {
                (ctx.theme.color("surface_2"), format!("+{}", extra + 1))
            } else {
                let fill = Some(person.color.trim()).filter(|c| !c.is_empty()).and_then(|c| ctx.theme.resolve_color(c)).unwrap_or_else(|| crate::widgets::name_color(name));
                let text = if person.initials.trim().is_empty() { initials(name) } else { person.initials.trim().to_string() };
                (fill, text)
            };
            canvas.fill_ellipse(r, &Brush::Solid(fill));
            let mut tt = t.clone();
            if extra > 0 && i == max - 1 {
                tt.color = ctx.theme.color("text");
            }
            canvas.draw_text(&text, r, &tt);
        }
    }
}
