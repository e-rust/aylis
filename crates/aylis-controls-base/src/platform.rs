//! Componentes dos catálogos do Material 3 e do iOS (Human Interface Guidelines): cada um
//! desenha conforme o look do tema — o mesmo `AppBar` vira a "top app bar" do Material 3
//! ou a "navigation bar" do iOS, com Liquid Glass no iOS 26.
//!
//! `AppBar`, `NavigationRail`, `SideSheet`, `PageControl`, `UpDown` (o Stepper do iOS),
//! `WheelPicker` (a roda do iOS), `ButtonGroup` (Material 3 Expressive), `Gauge`,
//! `ActivityRings` e `LoadingIndicator` (as formas que se transformam do Material 3).

use std::cell::{Cell, RefCell};

use aylis_core::{
    Align, Brush, Canvas, Color, Component, ControlBase, CursorShape, EventArgs, EventCtx, FontWeight, GradientStop, Key, KeyEvent,
    Look, PaintCtx, Path, PointF, PointerButton, PointerEvent, PropEnum, RectF, Shadow, Stroke, TextAlign, WheelEvent, properties,
};

use aylis_core::automation::{AccessItem, ItemAction, ItemRole};
use aylis_core::{ComponentId, Ui};

use crate::leaf_control;

fn split(items: &[String]) -> Vec<&str> {
    items.iter().map(String::as_str).collect()
}

fn accent(ctx: &PaintCtx<'_>) -> Color {
    let v = ctx.variant();
    ctx.theme.color(match v {
        "success" | "warning" | "danger" | "info" => v,
        _ => "primary",
    })
}

fn token(ctx: &PaintCtx<'_>, name: &str, fallback: &str) -> Color {
    ctx.theme.colors.get(name).copied().unwrap_or_else(|| ctx.theme.color(fallback))
}

/// Liquid Glass desenhado por um componente (em partes dele, como os botões redondos da
/// barra do iOS 26): fundo desfocado, translúcido, com brilho e borda de luz.
pub fn paint_glass(canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, r: RectF, radius: f32, tint: Option<Color>) {
    canvas.draw_shadow(r, radius, &Shadow::new(Color::rgba(0, 0, 0, 30), 14.0, 0.0, 4.0));
    let blurred = ctx.ui.glass_blurs() && canvas.backdrop_blur(r, radius, 8.0);
    let dark = ctx.theme.dark;
    let base = match tint {
        Some(c) => c.with_opacity(0.82),
        None if dark => Color::rgba(40, 40, 46, if blurred { 120 } else { 220 }),
        None => Color::rgba(255, 255, 255, if blurred { 120 } else { 225 }),
    };
    canvas.fill_rect(r, radius, &Brush::Solid(base));
    aylis_core::paint::paint_glass_light(canvas, r, radius, dark || tint.is_some());
}

fn glass_look(ctx: &PaintCtx<'_>) -> bool {
    ctx.look() == Look::Ios26
}

// ===========================================================================
// AppBar
// ===========================================================================

/// Tamanho da barra: `small` e `center` (Material: título à esquerda ou no centro; iOS:
/// título central), `medium` e `large` (título grande embaixo, como o "large title").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppBarSize {
    #[default]
    Small,
    Center,
    Medium,
    Large,
}

impl PropEnum for AppBarSize {
    const NAMES: &'static [&'static str] = &["small", "center", "medium", "large"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Small, Self::Center, Self::Medium, Self::Large].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Barra do topo (a "top app bar" do Material 3, a "navigation bar" do iOS): título,
/// botão de navegação à esquerda (`nav_icon`: `arrow-left`, `menu`; no iOS com
/// `back_text`) e ações à direita (`actions`: os ícones). `on_nav` e
/// `on_action` (índice da ação). Com o foco, ←/→ passam pelos botões e Enter ou Espaço
/// aperta o marcado; o leitor de tela vê cada botão (as ações pelo `action_hints` ou, sem ele,
/// pelo nome do ícone). O título que não cabe termina com "…".
pub struct AppBar {
    pub base: ControlBase,
    /// O título da barra.
    pub title: String,
    /// A linha menor embaixo do título; vazio: sem subtítulo.
    pub subtitle: String,
    /// O tamanho: `small` e `center` numa linha, `medium` e `large` com o título grande embaixo.
    pub size: AppBarSize,
    /// O ícone do botão de navegação à esquerda (`arrow-left`, `menu`); vazio: sem botão.
    pub nav_icon: String,
    /// No iOS, o texto ao lado da seta de voltar (`Voltar`); vazio: só a seta.
    pub back_text: String,
    /// Os ícones das ações à direita (`["search", "menu"]`); o clique dispara `on_action` com o índice.
    pub actions: Vec<String>,
    /// O nome de cada ação (`["Buscar", "Mais opções"]`), na ordem do `actions`: a dica com o
    /// mouse parado no botão e o que o leitor de tela diz. Vazio: sem dica, e o leitor diz o nome
    /// do ícone.
    pub action_hints: Vec<String>,
    hits: RefCell<Vec<(RectF, i64)>>,
    /// O botão marcado pelo teclado (-1: o de navegação; 0..: as ações).
    current: Cell<i64>,
    /// A ação sob o mouse, com a dica dela no lugar da do controle (guardada para devolver).
    hinted: Option<(i64, String)>,
}

impl Default for AppBar {
    fn default() -> Self {
        let mut base = ControlBase::new(400.0, 64.0);
        base.set_align(Align::Top).set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self {
            base,
            title: "Título".into(),
            subtitle: String::new(),
            size: AppBarSize::Small,
            nav_icon: "arrow-left".into(),
            back_text: String::new(),
            actions: aylis_core::texts(["search", "menu"]),
            action_hints: Vec::new(),
            hits: RefCell::new(Vec::new()),
            current: Cell::new(-1),
            hinted: None,
        }
    }
}

impl AppBar {
    /// Os botões, na ordem do teclado: o de navegação (-1, se tem) e as ações.
    fn buttons(&self) -> Vec<i64> {
        let nav = (!self.nav_icon.is_empty()).then_some(-1);
        nav.into_iter().chain(0..split(&self.actions).len() as i64).collect()
    }

    /// Aperta o botão `i` (-1: navegação).
    fn press(ctx: &mut EventCtx<'_>, i: i64) {
        if i < 0 {
            ctx.fire("on_nav", EventArgs::None);
        } else {
            ctx.fire("on_action", EventArgs::Value(i.into()));
        }
    }

    /// A dica do controle vira a da ação `hint` (ou volta a ser a dele).
    fn show_hint(&mut self, ctx: &mut EventCtx<'_>, hint: Option<(i64, String)>, at: PointF) {
        let own = self.hinted.take().map(|(_, own)| own);
        if own.is_none() && hint.is_none() {
            return;
        }
        let own = own.unwrap_or_else(|| self.base.hint().to_string());
        match hint {
            Some((i, text)) => {
                self.base.set_hint(text);
                self.hinted = Some((i, own));
            }
            None => {
                self.base.set_hint(own);
            }
        }
        ctx.ui.restart_hint(ctx.id, !self.base.hint().is_empty(), at);
    }

    /// O nome do botão `i` para o leitor de tela.
    fn button_name(&self, i: i64) -> String {
        if let Some(hint) = usize::try_from(i).ok().and_then(|i| self.action_hints.get(i)).filter(|h| !h.is_empty()) {
            return hint.clone();
        }
        if i >= 0 {
            return split(&self.actions).get(i as usize).map(|s| s.to_string()).unwrap_or_default();
        }
        if !self.back_text.is_empty() {
            self.back_text.clone()
        } else if self.nav_icon == "menu" {
            aylis_core::messages::t("Menu")
        } else {
            aylis_core::messages::t("Voltar")
        }
    }
    /// A altura certa para o tamanho no look (Material 3: 64/64/112/152; iOS: 52 ou 96).
    pub fn height_for(size: AppBarSize, look: Look) -> f32 {
        let ios = look.is_ios();
        match (size, ios) {
            (AppBarSize::Small | AppBarSize::Center, true) => 52.0,
            (_, true) => 104.0,
            (AppBarSize::Small | AppBarSize::Center, false) => 64.0,
            (AppBarSize::Medium, false) => 112.0,
            (AppBarSize::Large, false) => 152.0,
        }
    }
}

impl Component for AppBar {
    leaf_control!("AppBar");

    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if event.modifiers.ctrl || event.modifiers.alt || event.modifiers.meta {
            return;
        }
        let buttons = self.buttons();
        if buttons.is_empty() {
            return;
        }
        let at = buttons.iter().position(|&b| b == self.current.get()).unwrap_or(0);
        let to = match event.key {
            Key::Left => at.saturating_sub(1),
            Key::Right => (at + 1).min(buttons.len() - 1),
            Key::Home => 0,
            Key::End => buttons.len() - 1,
            Key::Enter | Key::Space => {
                Self::press(ctx, buttons[at]);
                ctx.set_handled();
                return;
            }
            _ => return,
        };
        self.current.set(buttons[to]);
        ctx.repaint();
        ctx.set_handled();
    }

    properties! {
        title: String => "Appearance",
        subtitle: String => "Appearance",
        size: AppBarSize => "Appearance",
        nav_icon: String => "Appearance",
        back_text: String => "Appearance",
        actions: Vec<String> => "Appearance",
        action_hints: Vec<String> => "Appearance";
        events: on_nav: (), on_action: i64
    }

    // A dica do botão sob o mouse (o `action_hints`) no lugar da do controle.
    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let over = self.hits.borrow().iter().find(|(r, _)| r.contains(event.position)).map(|(_, i)| *i);
        let hint = over.and_then(|i| usize::try_from(i).ok().and_then(|n| self.action_hints.get(n)).filter(|h| !h.is_empty()).map(|h| (i, h.clone())));
        if hint.as_ref().map(|h| h.0) != self.hinted.as_ref().map(|h| h.0) {
            self.show_hint(ctx, hint, event.position);
        }
    }

    fn pointer_leave(&mut self, ctx: &mut EventCtx<'_>) {
        self.show_hint(ctx, None, PointF::ZERO);
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button != PointerButton::Primary {
            return;
        }
        let hit = self.hits.borrow().iter().find(|(r, _)| r.contains(event.position)).map(|(_, i)| *i);
        if let Some(i) = hit {
            Self::press(ctx, i);
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let theme = ctx.theme;
        let look = ctx.look();
        let ios = look.is_ios();
        let glass = glass_look(ctx);
        let mut hits = Vec::new();
        let actions = split(&self.actions);
        let fg = theme.color("text");
        let tint = if ios { theme.color("primary") } else { fg };
        // Fundo: o do controle (`fill`) em todos os temas, ou a superfície (no iOS 26 o conteúdo
        // passa por trás; a barra é transparente e só os botões são de vidro).
        if let Some(fill) = ctx.colors.fill {
            canvas.fill_rect(r, 0.0, &Brush::Solid(fill));
        } else if !glass {
            canvas.fill_rect(r, 0.0, &Brush::Solid(if ios { token(ctx, "surface", "surface").with_opacity(0.94) } else { theme.color("background") }));
            if ios {
                canvas.draw_line(PointF::new(r.x, r.bottom() - 0.5), PointF::new(r.right(), r.bottom() - 0.5), &Stroke::new(theme.color("border"), 0.5));
            }
        }
        let row_h = if ios { 52.0 } else { 64.0 };
        let cy = r.y + row_h / 2.0;
        // Navegação.
        let mut left = r.x + if ios { 8.0 } else { 4.0 };
        if !self.nav_icon.is_empty() {
            if glass {
                let b = RectF::new(left + 4.0, cy - 22.0, 44.0, 44.0);
                paint_glass(canvas, ctx, b, 22.0, ctx.colors.fill);
                ctx.draw_icon(canvas, if self.nav_icon == "arrow-left" { "chevron-left" } else { &self.nav_icon }, b.inflate(-11.0), fg);
                hits.push((b, -1));
                left = b.right() + 8.0;
            } else if ios {
                let icon = if self.nav_icon == "arrow-left" { "chevron-left" } else { self.nav_icon.as_str() };
                let ir = RectF::new(left, cy - 12.0, 24.0, 24.0);
                ctx.draw_icon(canvas, icon, ir, tint);
                let mut t = ctx.text_style();
                t.color = tint;
                t.font.size = 17.0;
                let tw = if self.back_text.is_empty() { 0.0 } else { canvas.measure_text(&self.back_text, &t).width };
                canvas.draw_text(&self.back_text, RectF::new(ir.right() + 2.0, cy - 12.0, tw + 4.0, 24.0), &t);
                let hit = RectF::new(left - 4.0, cy - 22.0, 34.0 + tw, 44.0);
                hits.push((hit, -1));
                left = hit.right() + 4.0;
            } else {
                let b = RectF::new(left, cy - 24.0, 48.0, 48.0);
                ctx.draw_icon(canvas, &self.nav_icon, b.inflate(-12.0), fg);
                hits.push((b, -1));
                left = b.right() + 4.0;
            }
        }
        // Ações (no iOS 26, juntas numa cápsula de vidro).
        let mut right = r.right() - if ios { 8.0 } else { 4.0 };
        if !actions.is_empty() {
            let w = 44.0;
            let total = w * actions.len() as f32;
            if glass {
                let cap = RectF::new(right - total - 4.0, cy - 22.0, total, 44.0);
                paint_glass(canvas, ctx, cap, 22.0, ctx.colors.fill);
                for (i, icon) in actions.iter().enumerate() {
                    let b = RectF::new(cap.x + i as f32 * w, cap.y, w, 44.0);
                    ctx.draw_icon(canvas, icon, b.inflate(-11.0), fg);
                    hits.push((b, i as i64));
                }
                right = cap.x - 8.0;
            } else {
                for (i, icon) in actions.iter().enumerate().rev() {
                    let b = RectF::new(right - w, cy - 22.0, w, 44.0);
                    ctx.draw_icon(canvas, icon, b.inflate(if ios { 11.0 } else { 10.0 }).inflate(-22.0), if ios { tint } else { fg });
                    hits.push((b, i as i64));
                    right = b.x;
                }
            }
        }
        // O botão marcado pelo teclado.
        if ctx.state.focused {
            let current = self.current.get();
            if let Some((b, _)) = hits.iter().find(|(_, i)| *i == current).or(hits.first()) {
                canvas.stroke_rect(b.inflate(-2.0), (b.height / 2.0 - 2.0).max(0.0), &Stroke::new(theme.color("focus_ring"), 2.0));
            }
        }
        // Título.
        let mut t = ctx.text_style();
        t.color = fg;
        let big = matches!(self.size, AppBarSize::Medium | AppBarSize::Large);
        if big {
            // O título grande embaixo (e o pequeno some, como no rolar do iOS/Material).
            t.font.size = match (ios, self.size) {
                (true, _) => 34.0,
                (false, AppBarSize::Large) => 32.0,
                _ => 24.0,
            };
            t.font.weight = FontWeight::Bold;
            let y = r.y + row_h + if ios { 0.0 } else { (r.height - row_h - 40.0) / 2.0 };
            canvas.draw_text(&self.title, RectF::new(r.x + 16.0, y, r.width - 32.0, 44.0), &t);
            if !self.subtitle.is_empty() {
                let mut s = ctx.text_style();
                s.color = theme.color("text_muted");
                canvas.draw_text(&self.subtitle, RectF::new(r.x + 16.0, y + 40.0, r.width - 32.0, 20.0), &s);
            }
        } else {
            let centered = ios || self.size == AppBarSize::Center;
            t.font.size = if ios { 17.0 } else { 22.0 };
            t.font.weight = if ios { FontWeight::SemiBold } else { FontWeight::Normal };
            let title_r = if centered {
                let half = (r.width / 2.0 - (r.right() - right).max(left - r.x)).max(40.0);
                t.h_align = TextAlign::Center;
                RectF::new(r.x + r.width / 2.0 - half, r.y, half * 2.0, row_h)
            } else {
                RectF::new(left + 8.0, r.y, (right - left - 8.0).max(0.0), row_h)
            };
            if self.subtitle.is_empty() {
                canvas.draw_text(&self.title, title_r, &t);
            } else {
                canvas.draw_text(&self.title, RectF::new(title_r.x, title_r.y + 6.0, title_r.width, title_r.height / 2.0), &t);
                let mut s = ctx.text_style();
                s.h_align = t.h_align;
                s.color = theme.color("text_muted");
                s.font.size = 13.0;
                canvas.draw_text(&self.subtitle, RectF::new(title_r.x, title_r.y + title_r.height / 2.0, title_r.width, title_r.height / 2.0 - 4.0), &s);
            }
        }
        *self.hits.borrow_mut() = hits;
    }
}

/// Os botões para o leitor de tela: o de navegação e as ações.
impl aylis_core::AccessibleItems for AppBar {
    fn access_items(&self, _ui: &Ui, _id: ComponentId) -> Vec<AccessItem> {
        let hits = self.hits.borrow();
        self.buttons()
            .into_iter()
            .map(|b| {
                let item = AccessItem::new(ItemRole::Button, self.button_name(b));
                match hits.iter().find(|(_, i)| *i == b) {
                    Some((r, _)) => item.rect(*r),
                    None => item,
                }
            })
            .collect()
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: ItemAction) -> bool {
        let Some(&b) = self.buttons().get(index) else { return false };
        Self::press(ctx, b);
        true
    }
}

// ===========================================================================
// NavigationRail
// ===========================================================================

/// Trilho de navegação (o "navigation rail" do Material 3, para telas largas): ícones
/// com o nome embaixo, o escolhido com a pílula; um FAB opcional em cima (`fab_icon`,
/// `on_fab`). `item_index`, `on_change`. Com o foco, ↑/↓ e Home/End trocam de destino. Os
/// destinos que não cabem na altura rolam com a roda (ou o dedo), com o botão parado.
pub struct NavigationRail {
    pub base: ControlBase,
    /// Os nomes dos destinos (`["Início", "Buscar", "Perfil"]`).
    pub items: Vec<String>,
    /// Os ícones dos destinos, na mesma ordem dos `items`.
    pub icons: Vec<String>,
    /// O destino escolhido (0 = o primeiro; -1 = nenhum).
    pub item_index: i64,
    /// O ícone do botão de ação em cima (dispara `on_fab`); vazio: sem botão.
    pub fab_icon: String,
    hits: RefCell<Vec<(RectF, i64)>>,
    /// Quanto a lista de destinos rolou (os que não cabem).
    scroll: Cell<f32>,
}

/// O passo de cada destino do `NavigationRail`.
const RAIL_ROW: f32 = 68.0;

impl Default for NavigationRail {
    fn default() -> Self {
        let mut base = ControlBase::new(88.0, 400.0);
        base.set_align(Align::Left).set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self {
            base,
            items: aylis_core::texts(["Início", "Buscar", "Salvos", "Perfil"]),
            icons: aylis_core::texts(["home", "search", "heart", "user"]),
            item_index: 0,
            fab_icon: "edit".into(),
            hits: RefCell::new(Vec::new()),
            scroll: Cell::new(0.0),
        }
    }
}

impl Component for NavigationRail {
    leaf_control!("NavigationRail");

    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if event.modifiers.ctrl || event.modifiers.alt || event.modifiers.meta {
            return;
        }
        let n = split(&self.items).len() as i64;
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

    properties! {
        items: Vec<String> => "Data",
        icons: Vec<String> => "Appearance",
        item_index: i64 [min(-1.0)] => "Data",
        fab_icon: String => "Appearance";
        events: on_change: i64, on_fab: ()
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let hit = self.hits.borrow().iter().find(|(r, _)| r.contains(event.position)).map(|(_, i)| *i);
        match hit {
            Some(-1) => ctx.fire("on_fab", EventArgs::None),
            Some(i) => self.select(ctx, i),
            _ => {}
        }
    }

    // Destinos que não cabem: a roda (e o dedo) rola a lista.
    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        let before = self.scroll.get().min(self.max_scroll());
        let after = (before - event.delta.y).clamp(0.0, self.max_scroll());
        if after != before {
            self.scroll.set(after);
            ctx.repaint();
            ctx.set_handled();
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let theme = ctx.theme;
        canvas.fill_rect(r, 0.0, &Brush::Solid(crate::looks::fill_or(ctx, "background")));
        let mut hits = Vec::new();
        let mut y = r.y + 16.0;
        let cx = r.x + r.width / 2.0;
        if !self.fab_icon.is_empty() {
            let fab = RectF::new(cx - 28.0, y, 56.0, 56.0);
            canvas.draw_shadow(fab, 16.0, &Shadow::new(Color::rgba(0, 0, 0, 40), 6.0, 0.0, 2.0));
            canvas.fill_rect(fab, 16.0, &Brush::Solid(token(ctx, "primary_container", "primary_soft")));
            ctx.draw_icon(canvas, &self.fab_icon, fab.inflate(-16.0), token(ctx, "on_primary_container", "primary"));
            hits.push((fab, -1));
            y = fab.bottom() + 28.0;
        }
        let max = self.max_scroll();
        let scroll = self.scroll.get().min(max);
        self.scroll.set(scroll);
        let list = RectF::new(r.x, y - 8.0, r.width, (r.bottom() - y + 8.0).max(0.0));
        if max > 0.0 {
            canvas.save();
            canvas.clip_rect(list);
            y -= scroll;
        }
        let icons = split(&self.icons);
        let (pill, on) = (token(ctx, "secondary_container", "primary_soft"), token(ctx, "on_secondary_container", "primary"));
        for (i, item) in split(&self.items).iter().enumerate() {
            let selected = i as i64 == self.item_index;
            let p = RectF::new(cx - 28.0, y, 56.0, 32.0);
            if selected {
                canvas.fill_rect(p, 16.0, &Brush::Solid(pill));
                if ctx.state.focused {
                    canvas.stroke_rect(p.inflate(2.0), 18.0, &Stroke::new(theme.color("focus_ring"), 2.0));
                }
            }
            if let Some(icon) = icons.get(i).filter(|s| !s.is_empty()) {
                ctx.draw_icon(canvas, icon, RectF::new(cx - 12.0, y + 4.0, 24.0, 24.0), if selected { on } else { theme.color("text_muted") });
            }
            let mut t = ctx.text_style();
            t.h_align = TextAlign::Center;
            t.font.size = 12.0;
            t.font.weight = if selected { FontWeight::SemiBold } else { FontWeight::Normal };
            t.color = if selected { theme.color("text") } else { theme.color("text_muted") };
            canvas.draw_text(item, RectF::new(r.x, p.bottom() + 4.0, r.width, 16.0), &t);
            let hit = RectF::new(r.x, y - 4.0, r.width, 60.0);
            if max <= 0.0 {
                hits.push((hit, i as i64));
            } else if let Some(shown) = hit.intersect(list) {
                // Só o pedaço à vista pega o clique.
                hits.push((shown, i as i64));
            }
            y += RAIL_ROW;
        }
        if max > 0.0 {
            canvas.restore();
        }
        *self.hits.borrow_mut() = hits;
    }
}

impl NavigationRail {
    /// Onde a lista de destinos começa (depois do botão de ação).
    fn list_top(&self) -> f32 {
        if self.fab_icon.is_empty() { 16.0 } else { 16.0 + 56.0 + 28.0 }
    }

    /// Quanto a lista pode rolar.
    fn max_scroll(&self) -> f32 {
        (self.list_top() + self.items.len() as f32 * RAIL_ROW - self.base.bounds().height).max(0.0)
    }

    /// Rola o mínimo para o destino `i` ficar à vista.
    fn reveal(&self, i: i64) {
        let (row, view) = (i as f32 * RAIL_ROW, self.base.bounds().height - self.list_top());
        let scroll = self.scroll.get();
        if row < scroll {
            self.scroll.set(row);
        } else if row + RAIL_ROW > scroll + view {
            self.scroll.set((row + RAIL_ROW - view).clamp(0.0, self.max_scroll()));
        }
    }

    /// Escolhe o destino `i` (limitado à lista) e avisa.
    fn select(&mut self, ctx: &mut EventCtx<'_>, i: i64) {
        let n = split(&self.items).len() as i64;
        if n == 0 {
            return;
        }
        let i = i.clamp(0, n - 1);
        if i != self.item_index {
            self.item_index = i;
            ctx.fire("on_change", EventArgs::Value(i.into()));
        }
        self.reveal(i);
        ctx.repaint();
    }
}

/// Os destinos para o leitor de tela (e o botão de ação, se tem).
impl aylis_core::AccessibleItems for NavigationRail {
    fn access_items(&self, _ui: &Ui, _id: ComponentId) -> Vec<AccessItem> {
        let hits = self.hits.borrow();
        let rect_of = |i: i64, item: AccessItem| match hits.iter().find(|(_, h)| *h == i) {
            Some((r, _)) => item.rect(*r),
            None => item,
        };
        let mut out: Vec<AccessItem> =
            split(&self.items).iter().enumerate().map(|(i, name)| rect_of(i as i64, AccessItem::new(ItemRole::Tab, *name).selected(i as i64 == self.item_index))).collect();
        if !self.fab_icon.is_empty() {
            out.push(rect_of(-1, AccessItem::new(ItemRole::Button, self.fab_icon.clone())));
        }
        out
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: ItemAction) -> bool {
        let n = split(&self.items).len();
        if index < n {
            self.select(ctx, index as i64);
        } else if !self.fab_icon.is_empty() && index == n {
            ctx.fire("on_fab", EventArgs::None);
        } else {
            return false;
        }
        true
    }
}

// ===========================================================================
// SideSheet
// ===========================================================================

/// Folha lateral (o "side sheet" do Material 3): um contêiner à direita com título e
/// botão de fechar (`on_close`, que também desliga `open`). Coloque os controles dentro.
pub struct SideSheet {
    pub base: ControlBase,
    /// O título no alto da folha.
    pub title: String,
    /// Aberta (visível); o botão de fechar desliga.
    pub open: bool,
    /// A largura da folha, em pontos.
    pub sheet_width: f32,
    /// Aberta, fecha também com o clique fora dela (a folha modal); o Esc fecha sempre que o
    /// foco está nela. Desligado por padrão.
    pub light_dismiss: bool,
    /// Aberta, fica por cima do form inteiro, com o fundo escurecido, em vez de encaixada ao lado
    /// do conteúdo (o que está atrás não recebe o clique nem o foco). Com `light_dismiss`, o
    /// clique no fundo e o Esc fecham.
    pub modal: bool,
    /// Entra e sai deslizando.
    pub animated: bool,
    close: Cell<RectF>,
}

impl Default for SideSheet {
    fn default() -> Self {
        let mut base = ControlBase::new(320.0, 400.0);
        base.set_align(Align::Right).set_padding([24.0, 72.0, 24.0, 24.0]).set_cursor(CursorShape::Default);
        Self { base, title: "Filtros".into(), open: true, sheet_width: 320.0, light_dismiss: false, modal: false, animated: false, close: Cell::new(RectF::default()) }
    }
}

impl SideSheet {
    /// `sheet_width` e `width` andam juntos (a largura arrastada no designer fica); abrir e
    /// fechar só mostra e esconde.
    fn sync(&mut self, name: &str) {
        match name {
            "sheet_width" => {
                self.base.set_width(self.sheet_width);
            }
            "open" => {
                self.base.set_visible(self.open);
            }
            _ => {}
        }
    }
}

impl SideSheet {
    /// O modo modal e o deslize acompanham o que mudou (`opened`: o `open`).
    fn sheet_changed(&mut self, ctx: &mut EventCtx<'_>, opened: bool) {
        let sheet = crate::modal_sheet::Sheet { open: self.open, modal: self.modal, animated: self.animated };
        crate::modal_sheet::changed(ctx, &mut self.base, sheet, opened);
    }

    /// Fecha pelo usuário (o ×, o Esc, o clique fora) e avisa em `on_close`.
    fn close_by_user(&mut self, ctx: &mut EventCtx<'_>) {
        self.open = false;
        self.base.set_visible(false);
        self.sheet_changed(ctx, true);
        ctx.ui.forget_popup(ctx.id);
        ctx.fire("on_close", EventArgs::None);
        ctx.invalidate();
    }
}

impl aylis_core::Popup for SideSheet {
    fn dismissed(&mut self, ctx: &mut EventCtx<'_>) -> bool {
        self.close_by_user(ctx);
        true
    }
}

impl Component for SideSheet {
    leaf_control!("SideSheet");

    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    properties! {
        title: String => "Appearance",
        open: bool => "Behavior",
        sheet_width: f32 => "Layout",
        light_dismiss: bool => "Behavior",
        modal: bool => "Behavior",
        animated: bool => "Behavior";
        events: on_close: ();
        on_set: sync
    }

    fn message(&mut self, _ctx: &mut EventCtx<'_>, message: &dyn std::any::Any) {
        match message.downcast_ref::<crate::modal_sheet::SheetStep>() {
            Some(crate::modal_sheet::SheetStep::Leaving) => {
                self.base.set_visible(true);
            }
            Some(crate::modal_sheet::SheetStep::Settled) => self.sync("open"),
            None => {}
        }
    }

    fn popup(&self) -> Option<&dyn aylis_core::Popup> {
        Some(self)
    }

    fn popup_mut(&mut self) -> Option<&mut dyn aylis_core::Popup> {
        Some(self)
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if matches!(name, "open" | "light_dismiss") {
            crate::navigation::sync_light_dismiss(ctx, self.open, self.light_dismiss);
        }
        if matches!(name, "open" | "modal") {
            self.sheet_changed(ctx, name == "open");
        }
        if name == "width" {
            self.sheet_width = self.base.width();
        }
    }

    // O Esc com o foco num controle de dentro fecha (o da folha com `light_dismiss` chega ao
    // núcleo, que fecha e devolve o foco).
    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &aylis_core::KeyEvent) {
        if event.key == aylis_core::Key::Escape && self.open && !ctx.ui.is_popup_open(ctx.id) {
            self.close_by_user(ctx);
            ctx.set_handled();
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.close.get().contains(event.position) {
            self.close_by_user(ctx);
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let theme = ctx.theme;
        let radius = if ctx.look().is_material() { 16.0 } else { 12.0 };
        canvas.draw_shadow(r, radius, &Shadow::new(Color::rgba(0, 0, 0, 40), 16.0, -2.0, 0.0));
        // Cantos arredondados só do lado de dentro (esquerdo).
        canvas.save();
        canvas.clip_rect(r);
        canvas.fill_rect(RectF::new(r.x, r.y, r.width + radius, r.height), radius, &Brush::Solid(token(ctx, "surface", "surface")));
        canvas.restore();
        let mut t = ctx.text_style();
        t.font.size = 22.0;
        canvas.draw_text(&self.title, RectF::new(r.x + 24.0, r.y + 16.0, r.width - 80.0, 40.0), &t);
        let c = RectF::new(r.right() - 56.0, r.y + 12.0, 48.0, 48.0);
        ctx.draw_icon(canvas, "close", c.inflate(-12.0), theme.color("text_muted"));
        self.close.set(c);
    }
}

/// O botão de fechar para o leitor de tela.
impl aylis_core::AccessibleItems for SideSheet {
    fn access_items(&self, _ui: &Ui, _id: ComponentId) -> Vec<AccessItem> {
        vec![AccessItem::new(ItemRole::Button, aylis_core::messages::t("Fechar")).rect(self.close.get())]
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: ItemAction) -> bool {
        if index != 0 {
            return false;
        }
        self.close_by_user(ctx);
        true
    }
}

// ===========================================================================
// PageControl
// ===========================================================================

/// Pontos de página (o "page control" do iOS): `count` pontos, o atual (`index`)
/// destacado; clicar num lado anda uma página (`on_change`). No iOS 26 fica numa cápsula
/// de vidro; no Material, o atual vira um traço. O leitor de tela vê cada ponto ("2 de 5").
pub struct PageControl {
    pub base: ControlBase,
    /// Quantas páginas (pontos); 0: não desenha nada.
    pub count: i64,
    /// A página atual (0 = a primeira), destacada.
    pub index: i64,
}

impl Default for PageControl {
    fn default() -> Self {
        let mut base = ControlBase::new(140.0, 28.0);
        base.set_cursor(CursorShape::Pointer).set_can_focus(true);
        Self { base, count: 5, index: 0 }
    }
}

/// O diâmetro de um ponto e o vão entre eles.
const DOT: f32 = 8.0;

impl PageControl {
    /// A largura do ponto atual (no Material, um traço).
    fn current_width(material: bool) -> f32 {
        if material { 20.0 } else { DOT }
    }

    /// Onde fica cada ponto em `r`.
    fn dots(&self, r: RectF, material: bool) -> Vec<RectF> {
        let n = self.page_count();
        let wide = Self::current_width(material);
        let total = n.saturating_sub(1) as f32 * (DOT + DOT) + wide;
        let mut x = r.x + (r.width - total) / 2.0;
        (0..n)
            .map(|i| {
                let w = if i as i64 == self.current() { wide } else { DOT };
                let dot = RectF::new(x, r.y + r.height / 2.0 - DOT / 2.0, w, DOT);
                x += w + DOT;
                dot
            })
            .collect()
    }

    /// Vai à página `next` (limitada) e avisa, se mudou.
    fn go(&mut self, ctx: &mut EventCtx<'_>, next: i64) {
        let next = next.clamp(0, (self.page_count() as i64 - 1).max(0));
        if next != self.current() {
            self.index = next;
            ctx.fire("on_change", EventArgs::Value(next.into()));
            ctx.repaint();
        }
    }

    fn page_count(&self) -> usize {
        self.count.clamp(0, 1000) as usize
    }

    /// A página lida e pintada: de 0 à última (o código pode ter gravado fora).
    fn current(&self) -> i64 {
        self.index.clamp(0, (self.page_count() as i64 - 1).max(0))
    }
}

/// Cada ponto para o leitor de tela: "2 de 5", com o atual escolhido.
impl aylis_core::AccessibleItems for PageControl {
    fn access_items(&self, ui: &Ui, id: ComponentId) -> Vec<AccessItem> {
        let n = self.page_count();
        let material = ui.theme_of(id).look.is_material();
        self.dots(RectF::from_size(self.base.bounds().size()), material)
            .into_iter()
            .enumerate()
            .map(|(i, r)| AccessItem::new(ItemRole::Tab, aylis_core::messages::tf("{0} de {1}", &[&(i + 1), &n])).selected(i as i64 == self.current()).rect(r))
            .collect()
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: ItemAction) -> bool {
        if index >= self.page_count() {
            return false;
        }
        self.go(ctx, index as i64);
        true
    }
}

impl Component for PageControl {
    leaf_control!("PageControl");

    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    // Sem fundo: o `fill` próprio vira o fundo do controle.
    fn transparent_background(&self) -> bool {
        true
    }

    properties! {
        count: i64 [min(0.0), max(1000.0)] => "Data",
        index: i64 [index(page_count)] => "Data";
        events: on_change: i64
    }

    // Metade da esquerda volta, a da direita avança; soltar fora do controle não muda.
    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let b = self.base.bounds();
        if event.button != PointerButton::Primary || !RectF::new(0.0, 0.0, b.width, b.height).contains(event.position) {
            return;
        }
        let current = self.current();
        let next = if event.position.x < b.width / 2.0 { current - 1 } else { current + 1 };
        self.go(ctx, next);
    }

    // ←/→ trocam de página, Home/End vão às pontas.
    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let current = self.current();
        let next = match event.key {
            Key::Left | Key::Up => current - 1,
            Key::Right | Key::Down => current + 1,
            Key::Home => 0,
            Key::End => self.page_count() as i64 - 1,
            _ => return,
        };
        self.go(ctx, next);
        ctx.set_handled();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let n = self.page_count();
        if n == 0 {
            return;
        }
        let dots = self.dots(r, ctx.look().is_material());
        if let (true, Some(first), Some(last)) = (glass_look(ctx), dots.first(), dots.last()) {
            let cap = RectF::new(first.x - 12.0, first.center().y - 13.0, last.right() - first.x + 24.0, 26.0);
            paint_glass(canvas, ctx, cap, 13.0, None);
        }
        let on = if ctx.look().is_ios() { ctx.theme.color("text") } else { accent(ctx) };
        let off = on.with_opacity(0.3);
        for (i, dot) in dots.into_iter().enumerate() {
            let cur = i as i64 == self.current();
            canvas.fill_rect(dot, DOT / 2.0, &Brush::Solid(if cur { on } else { off }));
            if cur && ctx.state.focused {
                canvas.stroke_rect(dot.inflate(3.0), DOT / 2.0 + 3.0, &Stroke::new(on, 1.5));
            }
        }
    }
}

// ===========================================================================
// UpDown (o Stepper do iOS)
// ===========================================================================

/// Os botões − e + (o "stepper" do iOS): `value` entre `min` e
/// `max`, de `step` em `step`; segurar repete. `on_change` com o valor. Com o foco, as setas e a
/// roda andam um passo, e Home/End vão ao `min` e ao `max`.
pub struct UpDown {
    pub base: ControlBase,
    /// O valor atual, entre `min` e `max`.
    pub value: f64,
    /// O menor valor: nele o − fica apagado.
    pub min: f64,
    /// O maior valor: nele o + fica apagado.
    pub max: f64,
    /// Quanto cada toque no − ou no + soma ou tira.
    pub step: f64,
    pressed: Cell<Option<bool>>,
    /// Segurando, o ponteiro está sobre o botão apertado: fora dele, a repetição espera.
    over: Cell<bool>,
}

impl Default for UpDown {
    fn default() -> Self {
        let mut base = ControlBase::new(94.0, 32.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self { base, value: 1.0, min: 0.0, max: 10.0, step: 1.0, pressed: Cell::new(None), over: Cell::new(false) }
    }
}

impl UpDown {
    /// O valor lido e pintado: entre `min` e `max` (na ordem certa, mesmo com `min` > `max`).
    fn current(&self) -> f64 {
        aylis_core::clamp_f64(self.value, self.min, self.max)
    }

    fn bump(&mut self, ctx: &mut EventCtx<'_>, up: bool) {
        self.go_to(ctx, round_float_noise(self.current() + if up { self.step } else { -self.step }));
    }

    fn go_to(&mut self, ctx: &mut EventCtx<'_>, v: f64) {
        let v = aylis_core::clamp_f64(v, self.min, self.max);
        if v != self.value {
            self.value = v;
            ctx.fire("on_change", EventArgs::Value(v.into()));
        }
        ctx.repaint();
    }
}

/// `v` sem o resto da conta em ponto flutuante (0,1 × 3 dá 0,3, não 0,30000000000000004):
/// 10 casas bastam para qualquer passo que se digita e não mexem num valor fora da grade.
fn round_float_noise(v: f64) -> f64 {
    format!("{v:.10}").parse().unwrap_or(v)
}

impl Component for UpDown {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    leaf_control!("UpDown");

    properties! {
        value: f64 [between(min, max)] => "Data",
        min: f64 => "Data",
        max: f64 => "Data",
        step: f64 [min(0.0)] => "Data";
        events: on_change: f64
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button != PointerButton::Primary {
            return;
        }
        let up = event.position.x > self.base.bounds().width / 2.0;
        self.bump(ctx, up);
        self.pressed.set(Some(up));
        self.over.set(true);
    }

    /// Segurando: sair do botão apertado pausa a repetição; voltar retoma.
    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let Some(up) = self.pressed.get() else { return };
        let b = self.base.bounds();
        let p = event.position;
        let inside = p.x >= 0.0 && p.y >= 0.0 && p.x < b.width && p.y < b.height && (p.x > b.width / 2.0) == up;
        if inside != self.over.get() {
            self.over.set(inside);
            ctx.repaint();
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, _event: &PointerEvent) {
        self.pressed.set(None);
        self.over.set(false);
        ctx.repaint();
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        match event.key {
            Key::Up | Key::Right => self.bump(ctx, true),
            Key::Down | Key::Left => self.bump(ctx, false),
            Key::Home => self.go_to(ctx, self.min.min(self.max)),
            Key::End => self.go_to(ctx, self.max.max(self.min)),
            _ => return,
        }
        ctx.set_handled();
    }

    // Sem o foco, a roda rola a tela; a de lado (touchpad, roda inclinável) não muda o valor.
    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        if event.touch || !self.base.state().focused || event.delta.y == 0.0 || event.delta.x.abs() > event.delta.y.abs() {
            return;
        }
        self.bump(ctx, event.delta.y > 0.0);
        ctx.set_handled();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let theme = ctx.theme;
        let radius = if ctx.look().is_ios() { r.height / 2.0 } else { ctx.style.radius.max(8.0) };
        if glass_look(ctx) {
            paint_glass(canvas, ctx, r, radius, None);
        } else if ctx.look().is_material() {
            canvas.stroke_rect(r.inflate(-0.5), radius, &Stroke::new(theme.color("border"), 1.0));
        } else {
            canvas.fill_rect(r, radius, &Brush::Solid(theme.color("surface_2")));
        }
        let half = r.width / 2.0;
        if let Some(up) = self.pressed.get() {
            let pr = RectF::new(if up { r.x + half } else { r.x }, r.y, half, r.height);
            canvas.save();
            canvas.clip_rect(pr);
            canvas.fill_rect(r, radius, &Brush::Solid(theme.color("text").with_opacity(0.08)));
            canvas.restore();
        }
        canvas.draw_line(PointF::new(r.x + half, r.y + 7.0), PointF::new(r.x + half, r.bottom() - 7.0), &Stroke::new(theme.color("border"), 1.0));
        let fg = theme.color("text");
        let can_down = self.current() > self.min.min(self.max);
        let can_up = self.current() < self.max.max(self.min);
        ctx.draw_icon(canvas, "minus", RectF::new(r.x + half / 2.0 - 9.0, r.y + r.height / 2.0 - 9.0, 18.0, 18.0), if can_down { fg } else { fg.with_opacity(0.3) });
        ctx.draw_icon(canvas, "plus", RectF::new(r.x + half * 1.5 - 9.0, r.y + r.height / 2.0 - 9.0, 18.0, 18.0), if can_up { fg } else { fg.with_opacity(0.3) });
    }
}

impl aylis_core::Timed for UpDown {
    fn timer_interval(&self) -> Option<f64> {
        self.pressed.get().filter(|_| self.over.get()).map(|_| 0.12)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        if let Some(up) = self.pressed.get() {
            self.bump(ctx, up);
        }
    }
}

// ===========================================================================
// WheelPicker
// ===========================================================================

/// A roda de opções do iOS (o `UIPickerView`): arrastar ou rolar gira a roda; ao parar,
/// a opção do meio fica escolhida (`item_index`, `on_change` com o texto). As de longe
/// ficam menores e mais apagadas, como num cilindro.
pub struct WheelPicker {
    pub base: ControlBase,
    /// As opções da roda.
    pub items: Vec<String>,
    /// A opção escolhida, a do meio da roda (0 = a primeira).
    pub item_index: i64,
    /// A altura de cada linha da roda, em pontos.
    pub row_height: f32,
    /// Posição contínua (em linhas) enquanto gira.
    offset: Cell<f32>,
    drag: Cell<Option<(f32, f32)>>,
}

impl Default for WheelPicker {
    fn default() -> Self {
        let mut base = ControlBase::new(200.0, 180.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self {
            base,
            // Vazia: o exemplo (os meses) é do designer e da galeria, e não do app.
            items: Vec::new(),
            item_index: 0,
            row_height: 34.0,
            offset: Cell::new(0.0),
            drag: Cell::new(None),
        }
    }
}

impl WheelPicker {
    fn count(&self) -> usize {
        split(&self.items).len()
    }

    fn settle(&mut self, ctx: &mut EventCtx<'_>) {
        let n = self.count();
        if n == 0 {
            return;
        }
        let i = self.offset.get().round().clamp(0.0, (n - 1) as f32) as i64;
        self.offset.set(i as f32);
        if i != self.item_index {
            self.item_index = i;
            let text = split(&self.items).get(i as usize).map(|s| s.to_string()).unwrap_or_default();
            ctx.fire("on_change", EventArgs::Text(text));
        }
        ctx.repaint();
    }

    fn sync(&mut self, name: &str) {
        if matches!(name, "item_index" | "items") {
            let last = self.count().max(1) - 1;
            self.offset.set(self.item_index.clamp(0, last as i64) as f32);
        }
    }
}

impl Component for WheelPicker {
    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    // O `on_change` do valor mudado pelo código leva o mesmo que o do usuário: o texto da opção.
    fn change_args(&self, _name: &str, _value: &aylis_core::PropValue) -> Option<EventArgs> {
        Some(EventArgs::Text(split(&self.items).get(self.item_index.max(0) as usize).map(|s| s.to_string()).unwrap_or_default()))
    }

    leaf_control!("WheelPicker");

    properties! {
        items: Vec<String> => "Data",
        item_index: i64 [index(count)] => "Data",
        row_height: f32 [min(1.0), max(1000.0)] => "Appearance";
        events: on_change: String;
        on_set: sync
    }

    fn pointer_down(&mut self, _ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        self.drag.set(Some((event.position.y, self.offset.get())));
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if let Some((y0, o0)) = self.drag.get() {
            let n = self.count().max(1) as f32;
            self.offset.set((o0 - (event.position.y - y0) / self.row_height.max(1.0)).clamp(-0.4, n - 0.6));
            ctx.repaint();
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if let Some((y0, _)) = self.drag.take() {
            // Toque sem arrastar numa linha: vai para ela.
            if (event.position.y - y0).abs() < 4.0 {
                let mid = self.base.bounds().height / 2.0;
                let rows = ((event.position.y - mid) / self.row_height).round();
                self.offset.set(self.offset.get() + rows);
            }
            self.settle(ctx);
        }
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        let n = self.count().max(1) as f32;
        let step = if event.touch { -event.delta.y / self.row_height } else { -event.delta.y.signum() };
        self.offset.set((self.offset.get() + step).clamp(0.0, n - 1.0));
        if !event.touch {
            self.settle(ctx);
        } else {
            ctx.repaint();
        }
        ctx.set_handled();
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let last = (self.count().max(1) - 1) as f32;
        // Uma página: as linhas que cabem na roda.
        let page = (self.base.bounds().height / self.row_height.max(1.0)).floor().max(1.0);
        let to = match event.key {
            Key::Up => self.offset.get() - 1.0,
            Key::Down => self.offset.get() + 1.0,
            Key::PageUp => self.offset.get() - page,
            Key::PageDown => self.offset.get() + page,
            Key::Home => 0.0,
            Key::End => last,
            _ => return,
        };
        self.offset.set(to.clamp(0.0, last));
        self.settle(ctx);
        ctx.set_handled();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let theme = ctx.theme;
        let h = self.row_height;
        let mid = r.y + r.height / 2.0;
        // A faixa da escolha.
        canvas.fill_rect(RectF::new(r.x + 6.0, mid - h / 2.0, r.width - 12.0, h), 8.0, &Brush::Solid(theme.color("surface_2")));
        canvas.save();
        canvas.clip_rect(r);
        let off = self.offset.get();
        let half_rows = (r.height / h / 2.0).ceil() as i64 + 1;
        let items = split(&self.items);
        let center = off.round() as i64;
        for i in (center - half_rows)..=(center + half_rows) {
            let Some(item) = usize::try_from(i).ok().and_then(|i| items.get(i)) else { continue };
            let d = i as f32 - off;
            // No cilindro: a linha sobe/desce pelo seno e encolhe pelo cosseno.
            let angle = d * h / (r.height * 0.55);
            // Quase de lado no cilindro: não aparece.
            if angle.abs() > 1.25 {
                continue;
            }
            let y = mid + angle.sin() * r.height * 0.48;
            let k = angle.cos();
            let mut t = ctx.text_style();
            t.h_align = TextAlign::Center;
            t.font.size = (20.0 * (0.5 + 0.5 * k)).round();
            t.color = theme.color("text").with_opacity((k * k * k).clamp(0.1, 1.0));
            canvas.draw_text(item, RectF::new(r.x, y - h / 2.0, r.width, h), &t);
        }
        canvas.restore();
    }
}

// ===========================================================================
// ButtonGroup
// ===========================================================================

/// Grupo de botões do Material 3 Expressive: lado a lado (`connected` = colados, com os
/// cantos de dentro pequenos). O escolhido muda de forma (pílula → retângulo arredondado,
/// ou o contrário quando colados). Um (`multiple` desligado) ou vários; `selected` são os
/// itens marcados; `on_change`.
pub struct ButtonGroup {
    pub base: ControlBase,
    /// Os textos dos botões (`["Dia", "Semana", "Mês"]`).
    pub items: Vec<String>,
    /// Os ícones dos botões, na mesma ordem dos `items`; vazio: só texto.
    pub icons: Vec<String>,
    /// Os botões marcados: os textos (vazio: nenhum).
    pub selected: Vec<String>,
    /// Deixa marcar vários; desligado, marcar um desmarca o outro.
    pub multiple: bool,
    /// Os botões colados, com os cantos de dentro pequenos; desligado, separados.
    pub connected: bool,
    rects: RefCell<Vec<RectF>>,
    /// O botão do teclado (o anel do foco fica nele).
    cursor: Cell<usize>,
}

impl Default for ButtonGroup {
    fn default() -> Self {
        let mut base = ControlBase::new(320.0, 40.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self { base, items: aylis_core::texts(["Dia", "Semana", "Mês"]), icons: Vec::new(), selected: aylis_core::texts(["Semana"]), multiple: false, connected: true, rects: RefCell::new(Vec::new()), cursor: Cell::new(0) }
    }
}

impl ButtonGroup {
    /// Os botões sem os repetidos (o `selected` guarda textos, e dois botões com o mesmo texto
    /// marcariam juntos), com a posição de cada um nos `items` (para achar o ícone).
    fn options(&self) -> Vec<(usize, &str)> {
        let mut out: Vec<(usize, &str)> = Vec::new();
        for (i, item) in split(&self.items).into_iter().enumerate() {
            if !out.iter().any(|(_, o)| *o == item) {
                out.push((i, item));
            }
        }
        out
    }

    /// Aperta o botão `i`: marca (ou alterna, com `multiple`) e avisa no `on_change`.
    fn press(&mut self, ctx: &mut EventCtx<'_>, i: usize) {
        let items: Vec<&str> = self.options().into_iter().map(|(_, t)| t).collect();
        let Some(item) = items.get(i) else { return };
        self.cursor.set(i);
        let mut chosen = self.selected.clone();
        if self.multiple {
            if let Some(p) = chosen.iter().position(|c| c == item) {
                chosen.remove(p);
            } else {
                chosen.push(item.to_string());
                chosen.sort_by_key(|c| items.iter().position(|o| o == c));
            }
        } else {
            chosen = vec![item.to_string()];
        }
        if chosen != self.selected {
            self.selected = chosen;
            ctx.fire("on_change", EventArgs::List(self.selected.clone()));
        }
        ctx.repaint();
    }
}

impl Component for ButtonGroup {
    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    // O `on_change` do valor mudado pelo código leva o mesmo que o do usuário.
    fn change_args(&self, _name: &str, _value: &aylis_core::PropValue) -> Option<EventArgs> {
        Some(EventArgs::List(self.selected.clone()))
    }

    leaf_control!("ButtonGroup");

    properties! {
        items: Vec<String> => "Data",
        icons: Vec<String> => "Appearance",
        selected: Vec<String> => "Data",
        multiple: bool => "Behavior",
        connected: bool => "Appearance";
        events: on_change: Vec<String>
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let hit = self.rects.borrow().iter().position(|r| r.contains(event.position));
        if let Some(i) = hit {
            self.press(ctx, i);
        }
    }

    // As setas andam pelos botões e Home/End vão às pontas: com um só escolhido, já escolhem
    // (como os rádios); com `multiple`, só levam o anel, e Espaço/Enter alternam.
    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let n = self.options().len();
        if n == 0 {
            return;
        }
        let at = self.cursor.get().min(n - 1);
        let next = match event.key {
            Key::Left | Key::Up => at.saturating_sub(1),
            Key::Right | Key::Down => (at + 1).min(n - 1),
            Key::Home => 0,
            Key::End => n - 1,
            Key::Space | Key::Enter => {
                if !event.repeat {
                    self.press(ctx, at);
                }
                ctx.set_handled();
                return;
            }
            _ => return,
        };
        if self.multiple {
            self.cursor.set(next);
            ctx.repaint();
        } else {
            self.press(ctx, next);
        }
        ctx.set_handled();
    }

    fn focus_enter(&mut self, ctx: &mut EventCtx<'_>) {
        // Entra pelo primeiro escolhido.
        let chosen = split(&self.selected);
        if let Some(i) = self.options().iter().position(|(_, o)| chosen.contains(o)) {
            self.cursor.set(i);
        }
        ctx.repaint();
    }

    // Os botões para leitores de tela e automação: marcados ou não; clicar faz o mesmo que o
    // toque.

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let theme = ctx.theme;
        let options = self.options();
        let items: Vec<&str> = options.iter().map(|(_, t)| *t).collect();
        let icons = split(&self.icons);
        if items.is_empty() {
            return;
        }
        let chosen = split(&self.selected);
        // O espaço entre os botões: o `gap` do estilo, se o tema disser (0 cola; o relatório
        // do Tabernáculo, C38); senão 2 colados e 8 separados.
        let gap = ctx.style.gap.unwrap_or(if self.connected { 2.0 } else { 8.0 }).max(0.0);
        let w = (r.width - gap * (items.len() as f32 - 1.0)) / items.len() as f32;
        let full = r.height / 2.0;
        let (sel_fill, sel_fg) = (theme.color("primary"), theme.color("on_primary"));
        let (fill, fg) = (token(ctx, "secondary_container", "surface_2"), token(ctx, "on_secondary_container", "text"));
        let mut rects = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let b = RectF::new(r.x + i as f32 * (w + gap), r.y, w, r.height);
            let on = chosen.contains(item);
            let first = i == 0;
            let last = i + 1 == items.len();
            // Colados: cantos de fora redondos, de dentro pequenos; o escolhido fica todo
            // redondo. Separados: pílulas; o escolhido vira retângulo arredondado.
            let corner = |outer: bool| -> f32 {
                if self.connected { if on || outer { full } else { 6.0 } } else if on { 12.0 } else { full }
            };
            let (left_r, right_r) = (corner(first || !self.connected), corner(last || !self.connected));
            // Cantos diferentes por lado: dois retângulos arredondados recortados ao meio.
            let paint_half = |canvas: &mut dyn Canvas, rect: RectF, clip: RectF, radius: f32, color: Color| {
                canvas.save();
                canvas.clip_rect(clip);
                canvas.fill_rect(rect, radius, &Brush::Solid(color));
                canvas.restore();
            };
            let color = if on { sel_fill } else { fill };
            paint_half(canvas, b, RectF::new(b.x, b.y, b.width / 2.0 + 0.5, b.height), left_r, color);
            paint_half(canvas, b, RectF::new(b.x + b.width / 2.0, b.y, b.width / 2.0, b.height), right_r, color);
            let mut t = ctx.text_style();
            t.h_align = TextAlign::Center;
            t.color = if on { sel_fg } else { fg };
            t.font.weight = FontWeight::Medium;
            let mut tr = b;
            if let Some(icon) = icons.get(options[i].0).filter(|s| !s.is_empty()) {
                let tw = canvas.measure_text(item, &t).width;
                let x = b.x + (b.width - tw - 26.0) / 2.0;
                ctx.draw_icon(canvas, icon, RectF::new(x, b.y + (b.height - 18.0) / 2.0, 18.0, 18.0), t.color);
                tr = RectF::new(x + 24.0, b.y, tw + 4.0, b.height);
                t.h_align = TextAlign::Leading;
            }
            canvas.draw_text(item, tr, &t);
            // O anel do foco no botão do teclado.
            if ctx.state.focused && i == self.cursor.get().min(items.len() - 1) {
                canvas.stroke_rect(b.inflate(1.0), left_r.min(right_r), &Stroke::new(theme.color("focus_ring"), 2.0));
            }
            rects.push(b);
        }
        *self.rects.borrow_mut() = rects;
    }
}

impl aylis_core::AccessibleItems for ButtonGroup {
    fn access_items(&self, _: &aylis_core::Ui, _: aylis_core::ComponentId) -> Vec<aylis_core::automation::AccessItem> {
        use aylis_core::automation::{AccessItem, ItemRole};
        let rects = self.rects.borrow();
        let chosen = split(&self.selected);
        self.options()
            .into_iter()
            .enumerate()
            .map(|(i, (_, t))| {
                let on = chosen.contains(&t);
                let item = AccessItem::new(ItemRole::Button, t).checked(on).selected(on);
                match rects.get(i) {
                    Some(r) => item.rect(*r),
                    None => item,
                }
            })
            .collect()
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: aylis_core::automation::ItemAction) -> bool {
        if index >= self.options().len() {
            return false;
        }
        self.press(ctx, index);
        true
    }
}

// ===========================================================================
// Gauge
// ===========================================================================

/// Medidor (o `Gauge` do iOS e do watchOS): arco de 270° com o valor entre `min` e `max`,
/// em gradiente (`gradient` liga as cores verde → amarelo → vermelho); o número e o
/// `label` no meio.
pub struct Gauge {
    pub base: ControlBase,
    /// O valor mostrado: o tamanho do arco e o número no meio.
    pub value: f64,
    /// O valor do arco vazio.
    pub min: f64,
    /// O valor do arco cheio.
    pub max: f64,
    /// O texto pequeno embaixo do número (`bpm`, `km/h`).
    pub label: String,
    /// O arco em gradiente verde → amarelo → vermelho; desligado, na cor de destaque.
    pub gradient: bool,
    /// As casas decimais do número no meio; -1 (o padrão): pela faixa (0 a 1 mostra duas, 0 a
    /// 100, nenhuma).
    pub decimals: i64,
}

impl Default for Gauge {
    fn default() -> Self {
        let mut base = ControlBase::new(120.0, 120.0);
        base.set_hit_test(false);
        Self { base, value: 72.0, min: 0.0, max: 100.0, label: "bpm".into(), gradient: true, decimals: -1 }
    }
}

impl Gauge {
    /// O número do meio, no separador decimal do idioma: as casas de `decimals` ou as que a
    /// faixa pede (antes, sempre sem casas: 0,456 de 0 a 1 mostrava "0"). Sem valor (NaN), "–".
    pub fn value_text(&self, decimal_separator: char) -> String {
        if !self.value.is_finite() {
            return "–".into();
        }
        let places = if self.decimals >= 0 {
            self.decimals.min(6) as usize
        } else {
            let range = (self.max - self.min).abs();
            if range.is_finite() && range > 0.0 { (2.0 - range.log10().floor()).clamp(0.0, 4.0) as usize } else { 0 }
        };
        format!("{:.*}", places, self.value).replace('.', &decimal_separator.to_string())
    }
}

impl Component for Gauge {
    // O valor só muda a pintura: não refaz o layout da tela.
    fn paint_only_property(&self, name: &str) -> bool {
        matches!(name, "value")
    }

    leaf_control!("Gauge");

    // Sem fundo: o `fill` próprio vira o fundo do controle.
    fn transparent_background(&self) -> bool {
        true
    }

    properties! {
        value: f64 => "Data",
        min: f64 => "Data",
        max: f64 => "Data",
        label: String => "Appearance",
        gradient: bool => "Appearance",
        decimals: i64 [min(-1.0), max(6.0)] => "Appearance",
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let side = r.width.min(r.height);
        let w = (side * 0.1).max(4.0);
        let rad = (side - w) / 2.0;
        let c = PointF::new(r.x + r.width / 2.0, r.y + r.height / 2.0);
        let f = ((self.value - self.min) / (self.max - self.min).max(1e-9)).clamp(0.0, 1.0) as f32;
        let mut track = Path::new();
        track.arc(c, rad, rad, 135.0, 270.0);
        canvas.stroke_path(&track, &Stroke::new(ctx.theme.color("text").with_opacity(0.12), w).round());
        if f > 0.0 {
            let mut arc = Path::new();
            arc.arc(c, rad, rad, 135.0, 270.0 * f);
            let brush = if self.gradient {
                Brush::Sweep {
                    center: c,
                    start_angle: 135.0,
                    // As cores de sentido do tema (trocadas por `success_color`,
                    // `warning_color` e `danger_color`).
                    stops: vec![
                        GradientStop::new(0.0, ctx.theme.color("success")),
                        GradientStop::new(0.4, ctx.theme.color("warning")),
                        GradientStop::new(0.75, ctx.theme.color("danger")),
                        GradientStop::new(1.0, ctx.theme.color("danger")),
                    ],
                }
            } else {
                Brush::Solid(accent(ctx))
            };
            canvas.stroke_path(&arc, &Stroke::new(brush, w).round());
        }
        let mut t = ctx.text_style();
        t.h_align = TextAlign::Center;
        t.font.size = (side * 0.26).round();
        t.font.weight = FontWeight::Bold;
        canvas.draw_text(&self.value_text(ctx.ui.locale().decimal_separator), RectF::new(r.x, c.y - side * 0.2, r.width, side * 0.32), &t);
        let mut l = ctx.text_style();
        l.h_align = TextAlign::Center;
        l.color = ctx.theme.color("text_muted");
        l.font.size = (side * 0.12).max(9.0);
        canvas.draw_text(&self.label, RectF::new(r.x, c.y + side * 0.12, r.width, side * 0.16), &l);
    }
}

// ===========================================================================
// ActivityRings
// ===========================================================================

/// Os anéis de atividade da Apple: até três valores (`values`, frações; passando de 1 dá
/// outra volta, com a sombra na ponta), por fora vermelho (Mover), verde (Exercício) e
/// azul (Em pé). `ring_colors` troca as cores (`#FF0000;#00AA00;#0066FF`; vazio = as da
/// Apple); o `accent_color` troca a do anel de fora.
pub struct ActivityRings {
    pub base: ControlBase,
    /// Até três frações, de fora para dentro, separadas por `;` (`0.8;1.25;0.5`); passando de 1 dá outra volta.
    pub values: String,
    /// As cores dos anéis, de fora para dentro, separadas por `;` (`#FF0000;#00AA00`); vazio: as da Apple.
    pub ring_colors: String,
}

impl Default for ActivityRings {
    fn default() -> Self {
        let mut base = ControlBase::new(120.0, 120.0);
        base.set_hit_test(false);
        Self { base, values: "0.82;1.25;0.5".into(), ring_colors: String::new() }
    }
}

impl ActivityRings {
    /// A cor de cada anel: a do começo do arco e a da ponta (mais clara).
    fn ring_color(&self, ctx: &PaintCtx<'_>, i: usize) -> (Color, Color) {
        let rgb = |v: u32| Color::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
        let own = self.ring_colors.split(';').nth(i).and_then(|c| Color::from_hex(c.trim()));
        let own = if i == 0 { ctx.colors.accent.or(own) } else { own };
        match own {
            Some(c) => (c, c.lerp(Color::WHITE, 0.3)),
            None => (rgb(RINGS[i].0), rgb(RINGS[i].1)),
        }
    }
}

const RINGS: [(u32, u32); 3] = [(0xFA114F, 0xF95C8A), (0x92E82A, 0xC9F94C), (0x1EEAEF, 0x75F7FA)];

impl Component for ActivityRings {
    leaf_control!("ActivityRings");

    // Sem fundo: o `fill` próprio vira o fundo do controle.
    fn transparent_background(&self) -> bool {
        true
    }

    properties! {
        values: String as NumberList => "Data",
        ring_colors: String as ColorList => "Appearance",
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let side = r.width.min(r.height);
        let w = side * 0.13;
        let c = PointF::new(r.x + r.width / 2.0, r.y + r.height / 2.0);
        for (i, v) in self.values.split(';').filter(|v| !v.trim().is_empty()).take(3).enumerate() {
            let value: f32 = v.trim().parse().unwrap_or(0.0);
            let rad = side / 2.0 - w / 2.0 - i as f32 * (w + 2.0);
            if rad <= w / 2.0 {
                break;
            }
            let (from, to) = self.ring_color(ctx, i);
            let mut track = Path::new();
            track.arc(c, rad, rad, -90.0, 360.0);
            canvas.stroke_path(&track, &Stroke::new(from.with_opacity(0.22), w));
            if value <= 0.0 {
                continue;
            }
            let sweep = (value.min(1.0) * 360.0).min(359.9);
            let mut arc = Path::new();
            arc.arc(c, rad, rad, -90.0, sweep);
            let stops = vec![GradientStop::new(0.0, from), GradientStop::new(1.0, to)];
            canvas.stroke_path(&arc, &Stroke::new(Brush::Sweep { center: c, start_angle: -90.0, stops: stops.clone() }, w).round());
            if value > 1.0 {
                // Outra volta: o resto por cima, com a sombra na ponta.
                let extra = ((value - 1.0) * 360.0).min(359.0);
                let end = (-90.0 + extra).to_radians();
                let tip = PointF::new(c.x + rad * end.cos(), c.y + rad * end.sin());
                canvas.fill_ellipse(RectF::new(tip.x - w / 2.0 - 1.0, tip.y - w / 2.0 + 1.5, w + 2.0, w + 2.0), &Brush::Solid(Color::BLACK.with_opacity(0.35)));
                let mut lap = Path::new();
                lap.arc(c, rad, rad, -90.0, extra);
                canvas.stroke_path(&lap, &Stroke::new(to, w).round());
            }
        }
    }
}

// ===========================================================================
// LoadingIndicator
// ===========================================================================

/// O indicador de carregamento do Material 3 Expressive: uma forma que gira e se
/// transforma (flor, biscoito, pentágono, pílula, sol...). `contained` põe um círculo de
/// fundo.
pub struct LoadingIndicator {
    pub base: ControlBase,
    /// Põe um círculo de fundo atrás da forma.
    pub contained: bool,
    /// Animando; desligado, a forma fica parada.
    pub active: bool,
}

impl Default for LoadingIndicator {
    fn default() -> Self {
        let mut base = ControlBase::new(48.0, 48.0);
        base.set_hit_test(false);
        Self { base, contained: false, active: true }
    }
}

/// As formas (raio pelo ângulo): número de pontas, quanto elas saem e o quanto arredondam.
const SHAPES: [(f32, f32, f32); 7] = [(8.0, 0.16, 1.0), (9.0, 0.10, 2.0), (5.0, 0.12, 1.0), (2.0, 0.22, 1.0), (12.0, 0.07, 1.0), (4.0, 0.16, 1.0), (6.0, 0.13, 1.0)];

fn shape_radius(shape: (f32, f32, f32), angle: f32) -> f32 {
    let (n, amp, sharp) = shape;
    let w = (n * angle).cos();
    // `sharp` > 1 deixa as pontas mais arredondadas (o "biscoito").
    let w = w.signum() * w.abs().powf(1.0 / sharp);
    1.0 - amp + amp * w
}

/// A forma no instante `t` (segundos), já no círculo de raio `r` em `c`.
pub fn loading_shape(c: PointF, r: f32, t: f64) -> Path {
    let period = 0.65;
    let phase = (t / period) as f32;
    let i = phase.floor() as usize;
    let k = phase - phase.floor();
    // Muda de forma no fim de cada período, com aceleração (o "spring" do Expressive).
    let ease = if k < 0.6 { 0.0 } else { let x = (k - 0.6) / 0.4; x * x * (3.0 - 2.0 * x) };
    let (a, b) = (SHAPES[i % SHAPES.len()], SHAPES[(i + 1) % SHAPES.len()]);
    let spin = (t as f32 * 140.0 + ease * 90.0 + i as f32 * 90.0).to_radians();
    let n = 96;
    let pts: Vec<PointF> = (0..n)
        .map(|j| {
            let ang = j as f32 / n as f32 * std::f32::consts::TAU;
            let rr = r * (shape_radius(a, ang) * (1.0 - ease) + shape_radius(b, ang) * ease);
            PointF::new(c.x + rr * (ang + spin).cos(), c.y + rr * (ang + spin).sin())
        })
        .collect();
    let mut p = Path::new();
    p.polygon(&pts, true);
    p
}

impl Component for LoadingIndicator {
    leaf_control!("LoadingIndicator");

    // Sem fundo: o `fill` próprio vira o fundo do controle.
    fn transparent_background(&self) -> bool {
        true
    }

    properties! {
        contained: bool => "Appearance",
        active: bool => "Behavior",
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let side = r.width.min(r.height);
        let c = PointF::new(r.x + r.width / 2.0, r.y + r.height / 2.0);
        let color = if self.contained { token(ctx, "on_primary_container", "primary") } else { accent(ctx) };
        if self.contained {
            canvas.fill_ellipse(RectF::new(c.x - side / 2.0, c.y - side / 2.0, side, side), &Brush::Solid(token(ctx, "primary_container", "primary_soft")));
        }
        let t = if self.active { ctx.time } else { 0.0 };
        canvas.fill_path(&loading_shape(c, side * if self.contained { 0.3 } else { 0.42 }, t), &Brush::Solid(color));
        if self.active {
            ctx.request_frame();
        }
    }
}


// As opções para leitores de tela e automação (a do meio escolhida); escolher gira a roda até
// ela.
impl aylis_core::AccessibleItems for WheelPicker {
    fn access_items(&self, _: &aylis_core::Ui, _: aylis_core::ComponentId) -> Vec<aylis_core::automation::AccessItem> {
        use aylis_core::automation::{AccessItem, ItemRole};
        let b = self.base.bounds();
        let h = self.row_height.max(1.0);
        split(&self.items)
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let mut a = AccessItem::new(ItemRole::ListItem, item.to_string()).selected(i as i64 == self.item_index);
                // Onde a pintura põe a linha no cilindro (as de lado não aparecem).
                let angle = (i as f32 - self.offset.get()) * h / (b.height * 0.55);
                if angle.abs() <= 1.25 {
                    let y = b.height / 2.0 + angle.sin() * b.height * 0.48;
                    a = a.rect(RectF::new(0.0, y - h / 2.0, b.width, h));
                }
                a
            })
            .collect()
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: aylis_core::automation::ItemAction) -> bool {
        if index >= self.count() {
            return false;
        }
        self.offset.set(index as f32);
        self.settle(ctx);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_and_shapes() {
        assert_eq!(AppBar::height_for(AppBarSize::Large, Look::Material3), 152.0);
        assert_eq!(AppBar::height_for(AppBarSize::Small, Look::Ios26), 52.0);
        let p = loading_shape(PointF::new(0.0, 0.0), 10.0, 0.3);
        let b = p.bounds();
        assert!(b.width > 15.0 && b.width <= 20.5, "{b:?}");
        // As formas ficam no círculo.
        for t in [0.0, 0.5, 1.3, 2.7] {
            let b = loading_shape(PointF::new(0.0, 0.0), 10.0, t).bounds();
            assert!(b.x >= -10.5 && b.right() <= 10.5, "{t}: {b:?}");
        }
    }
}
