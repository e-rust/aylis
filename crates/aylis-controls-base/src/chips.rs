//! Entradas compactas: `Chip` e `ChipGroup` (etiquetas e filtros), `Rating` (estrelas),
//! `RangeSlider` (intervalo), `OtpInput` (código de verificação) e `SplitButton` (ação
//! com menu).

use std::cell::{Cell, RefCell};

use aylis_core::{
    Brush, Canvas, Color, Component, ControlBase, CursorShape, EventArgs, EventCtx, Key, KeyEvent, PaintCtx, Path, PointF,
    PointerButton, PointerEvent, RectF, Stroke, TextAlign, properties,
};

use crate::leaf_control;

fn split(items: &[String]) -> Vec<&str> {
    items.iter().map(String::as_str).collect()
}

/// Cor de destaque da variante (`primary`, `success`...); sem variante, `primary`.
fn accent(ctx: &PaintCtx<'_>) -> Color {
    let v = ctx.variant();
    let token = match v {
        "success" | "warning" | "danger" | "info" => v,
        _ => "primary",
    };
    ctx.theme.color(token)
}

/// Desenha um chip: fundo, ícone, texto e o "x". Devolve o retângulo do "x".
#[allow(clippy::too_many_arguments)]
fn paint_chip(canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, r: RectF, text: &str, icon: &str, selected: bool, closable: bool, outlined: bool) -> RectF {
    let theme = ctx.theme;
    let color = accent(ctx);
    // O Material 3 usa chips de cantos 8, não pílulas.
    let radius = if ctx.look() == aylis_core::Look::Material3 { 8.0 } else { r.height / 2.0 };
    let toned = matches!(ctx.variant(), "success" | "warning" | "danger" | "info");
    let (fill, fg) = if selected || toned {
        (color.with_opacity(0.16), color)
    } else if outlined {
        (Color::TRANSPARENT, theme.color("text"))
    } else {
        (theme.color("surface_2"), theme.color("text"))
    };
    canvas.fill_rect(r, radius, &Brush::Solid(fill));
    if outlined || selected {
        canvas.stroke_rect(r.inflate(-0.5), radius, &Stroke::new(if selected { color.with_opacity(0.5) } else { theme.color("border") }, 1.0));
    }
    let mut x = r.x + 12.0;
    let side = (r.height * 0.55).round();
    let icon = if selected && icon.is_empty() { "check" } else { icon };
    if !icon.is_empty() {
        ctx.draw_icon(canvas, icon, RectF::new(x - 2.0, r.y + (r.height - side) / 2.0, side, side), fg);
        x += side + 4.0;
    }
    let close = RectF::new(r.right() - side - 8.0, r.y + (r.height - side) / 2.0, side, side);
    let right = if closable { close.x - 4.0 } else { r.right() - 12.0 };
    let mut t = ctx.text_style();
    t.color = fg;
    canvas.draw_text(text, RectF::new(x, r.y, (right - x).max(0.0), r.height), &t);
    if closable {
        ctx.draw_icon(canvas, "close", close, fg.with_opacity(0.7));
    }
    close
}

fn chip_width(canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, text: &str, icon: bool, closable: bool, height: f32) -> f32 {
    let side = (height * 0.55).round();
    let tw = canvas.measure_text(text, &ctx.text_style()).width;
    28.0 + tw.ceil() + if icon { side + 4.0 } else { 0.0 } + if closable { side + 4.0 } else { 0.0 }
}

// ===========================================================================
// Chip
// ===========================================================================

/// Etiqueta compacta (o `v-chip`): texto, ícone opcional, marcável (`checkable`) e com
/// botão de fechar (`closable`, evento `on_close`). Variantes: `outline`, `success`...
pub struct Chip {
    pub base: ControlBase,
    /// O texto da etiqueta.
    pub text: String,
    /// Ícone pelo nome, antes do texto; vazio: sem ícone.
    pub icon: String,
    /// Mostra o "×" de fechar, que dispara o `on_close`.
    pub closable: bool,
    /// Cada clique alterna o `checked` (e dispara o `on_change`).
    pub checkable: bool,
    /// Marcado, com `checkable`.
    pub checked: bool,
    close_rect: Cell<RectF>,
    /// O clique do mouse foi no "×": o `click` que o núcleo manda depois do `pointer_up` não
    /// marca nem dispara o `on_click`.
    closing: Cell<bool>,
}

impl Default for Chip {
    fn default() -> Self {
        let mut base = ControlBase::new(96.0, 32.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self { base, text: "Etiqueta".into(), icon: String::new(), closable: false, checkable: false, checked: false, close_rect: Cell::new(RectF::default()), closing: Cell::new(false) }
    }
}

impl Chip {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into(), ..Default::default() }
    }
}

impl Component for Chip {
    leaf_control!("Chip");

    properties! {
        text: String => "Appearance",
        icon: String => "Appearance",
        closable: bool => "Behavior",
        checkable: bool => "Behavior",
        checked: bool => "Data";
        events: on_close: (), on_change: bool
    }

    // Um chip é clicado; marcar (`on_change`) e fechar (`on_close`) são casos à parte.
    fn default_event(&self) -> Option<&'static str> {
        Some("on_click")
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button != PointerButton::Primary {
            return;
        }
        // O resto do clique vem pelo `click`, que o núcleo chama depois deste (uma vez só).
        let closing = self.closable && self.close_rect.get().inflate(4.0).contains(event.position);
        self.closing.set(closing);
        if closing {
            ctx.fire("on_close", EventArgs::None);
        }
    }

    fn pointer_down(&mut self, _ctx: &mut EventCtx<'_>, _event: &PointerEvent) {
        self.closing.set(false);
    }

    // O clique do mouse, do teclado e da acessibilidade: marca (com `checkable`) e clica.
    fn click(&mut self, ctx: &mut EventCtx<'_>) {
        if self.closing.replace(false) {
            return;
        }
        if self.checkable {
            self.checked = !self.checked;
            ctx.fire("on_change", EventArgs::Value(self.checked.into()));
            ctx.repaint();
        }
        ctx.fire("on_click", EventArgs::None);
    }

    // Espaço e Enter clicam; Delete e Backspace fecham o chip com `closable` (o "×").
    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        match event.key {
            Key::Space | Key::Enter if !event.repeat => self.click(ctx),
            Key::Delete | Key::Backspace if self.closable => ctx.fire("on_close", EventArgs::None),
            _ => return,
        }
        ctx.set_handled();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let outlined = ctx.variant() == "outline";
        let close = paint_chip(canvas, ctx, ctx.rect, &self.text, &self.icon, self.checked, self.closable, outlined);
        self.close_rect.set(close);
        if ctx.state.hover {
            canvas.fill_rect(ctx.rect, ctx.rect.height / 2.0, &Brush::Solid(ctx.theme.color("text").with_opacity(0.05)));
        }
        if ctx.state.focused {
            canvas.stroke_rect(ctx.rect, ctx.rect.height / 2.0, &Stroke::new(ctx.theme.color("focus_ring"), 2.0));
        }
    }
}

// ===========================================================================
// ChipGroup
// ===========================================================================

/// Grupo de chips para escolher (o `v-chip-group`): uma opção ou várias (`multiple`).
/// `selected` são os itens escolhidos. Quebra a linha sozinho; com
/// `wrap` desligado fica numa linha só e rola para os lados (o `v-slide-group`): roda do
/// mouse, arrasto no toque e setas nas pontas.
pub struct ChipGroup {
    pub base: ControlBase,
    /// As opções: um chip para cada.
    pub items: Vec<String>,
    /// Os itens escolhidos; vazio: nenhum.
    pub selected: Vec<String>,
    /// Deixa escolher vários (sem ele, escolher um desmarca o outro).
    pub multiple: bool,
    /// Quebra a linha quando os chips não cabem; desligado, fica numa linha só que rola para
    /// os lados.
    pub wrap: bool,
    /// A altura de cada chip, em pontos.
    pub chip_height: f32,
    rects: RefCell<Vec<RectF>>,
    /// Rolagem lateral (sem `wrap`) e a largura de tudo.
    offset: Cell<f32>,
    content: Cell<f32>,
    /// O chip do teclado (as setas andam, Espaço e Enter escolhem).
    cursor: Cell<usize>,
}

impl Default for ChipGroup {
    fn default() -> Self {
        let mut base = ControlBase::new(320.0, 40.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self {
            base,
            items: aylis_core::texts(["Todos", "Abertos", "Fechados"]),
            selected: aylis_core::texts(["Todos"]),
            multiple: false,
            wrap: true,
            chip_height: 32.0,
            rects: RefCell::new(Vec::new()),
            offset: Cell::new(0.0),
            content: Cell::new(0.0),
            cursor: Cell::new(0),
        }
    }
}

impl ChipGroup {
    pub fn is_selected(&self, item: &str) -> bool {
        split(&self.selected).contains(&item)
    }

    /// As opções sem as repetidas: o `selected` guarda textos, e dois chips com o mesmo texto
    /// marcariam juntos.
    pub fn options(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for item in split(&self.items) {
            if !out.contains(&item) {
                out.push(item);
            }
        }
        out
    }

    /// Onde fica cada chip, pelas larguras e pela largura do controle (com `wrap`, quebra a
    /// linha); a pintura e o `auto_size` usam a mesma conta.
    fn place(&self, widths: &[f32], width: f32, height: f32) -> Vec<RectF> {
        let h = self.chip_height;
        let (mut x, mut y) = (0.0f32, 0.0f32);
        widths
            .iter()
            .map(|&w| {
                if self.wrap && x > 0.0 && x + w > width {
                    x = 0.0;
                    y += h + 8.0;
                }
                let r = RectF::new(x, y + if self.wrap { 0.0 } else { (height - h) / 2.0 }, w, h);
                x += w + 8.0;
                r
            })
            .collect()
    }

    /// Sem `wrap`, rola até o chip `i` aparecer (fora das setas das pontas).
    fn reveal(&self, i: usize) {
        if self.wrap {
            return;
        }
        let Some(r) = self.rects.borrow().get(i).copied() else { return };
        let w = self.base.bounds().width;
        let max = (self.content.get() - w).max(0.0);
        let off = self.offset.get();
        let next = if r.x < off + ARROW_ZONE {
            r.x - ARROW_ZONE
        } else if r.right() > off + w - ARROW_ZONE {
            r.right() - w + ARROW_ZONE
        } else {
            off
        };
        self.offset.set(next.clamp(0.0, max));
    }

    /// O chip do teclado, dentro da faixa.
    fn cursor_index(&self) -> Option<usize> {
        let n = self.options().len();
        (n > 0).then(|| self.cursor.get().min(n - 1))
    }

    fn toggle(&mut self, ctx: &mut EventCtx<'_>, item: &str) {
        let mut chosen: Vec<String> = split(&self.selected).into_iter().map(str::to_string).collect();
        if self.multiple {
            if let Some(i) = chosen.iter().position(|c| c == item) {
                chosen.remove(i);
            } else {
                // Na ordem dos itens.
                chosen.push(item.to_string());
                let order = split(&self.items);
                chosen.sort_by_key(|c| order.iter().position(|o| o == c));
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

impl Component for ChipGroup {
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
        Some(EventArgs::List(self.selected.clone()))
    }

    leaf_control!("ChipGroup");

    properties! {
        items: Vec<String> => "Data",
        selected: Vec<String> => "Data",
        multiple: bool => "Behavior",
        wrap: bool => "Appearance",
        chip_height: f32 => "Appearance";
        events: on_change: Vec<String>
    }

    // Os chips para leitores de tela e automação: botões que marcam; clicar alterna.

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &aylis_core::WheelEvent) {
        if self.wrap {
            return;
        }
        let max = (self.content.get() - self.base.bounds().width).max(0.0);
        let delta = if event.delta.x != 0.0 { event.delta.x } else { event.delta.y };
        let next = (self.offset.get() - delta).clamp(0.0, max);
        if next != self.offset.get() {
            self.offset.set(next);
            ctx.repaint();
            ctx.set_handled();
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if !self.wrap && self.content.get() > self.base.bounds().width {
            // As setas das pontas rolam meia largura.
            let w = self.base.bounds().width;
            let max = (self.content.get() - w).max(0.0);
            let step = w / 2.0;
            if event.position.x < ARROW_ZONE && self.offset.get() > 0.0 {
                self.offset.set((self.offset.get() - step).max(0.0));
                return ctx.repaint();
            }
            if event.position.x > w - ARROW_ZONE && self.offset.get() < max {
                self.offset.set((self.offset.get() + step).min(max));
                return ctx.repaint();
            }
        }
        let p = PointF::new(event.position.x + if self.wrap { 0.0 } else { self.offset.get() }, event.position.y);
        let hit = self.rects.borrow().iter().position(|r| r.contains(p));
        if let Some(i) = hit {
            let item = self.options().get(i).map(|s| s.to_string());
            if let Some(item) = item {
                self.cursor.set(i);
                self.toggle(ctx, &item);
            }
        }
    }

    // As setas andam pelos chips e Home/End vão às pontas: com um só escolhido, já escolhem
    // (como os rádios); com `multiple`, só levam o anel, e Espaço/Enter alternam.
    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let n = self.options().len();
        let Some(at) = self.cursor_index() else { return };
        let next = match event.key {
            Key::Left | Key::Up => at.saturating_sub(1),
            Key::Right | Key::Down => (at + 1).min(n - 1),
            Key::Home => 0,
            Key::End => n - 1,
            Key::Space | Key::Enter => {
                if !event.repeat {
                    let item = self.options()[at].to_string();
                    self.toggle(ctx, &item);
                }
                ctx.set_handled();
                return;
            }
            _ => return,
        };
        self.cursor.set(next);
        self.reveal(next);
        if !self.multiple {
            let item = self.options()[next].to_string();
            self.toggle(ctx, &item);
        }
        ctx.set_handled();
        ctx.repaint();
    }

    fn focus_enter(&mut self, ctx: &mut EventCtx<'_>) {
        // Entra pelo primeiro escolhido.
        if let Some(i) = self.options().iter().position(|o| self.is_selected(o)) {
            self.cursor.set(i);
        }
        ctx.repaint();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let h = self.chip_height;
        let offset = if self.wrap { 0.0 } else { self.offset.get() };
        let options = self.options();
        let widths: Vec<f32> = options.iter().map(|item| chip_width(canvas, ctx, item, self.is_selected(item), false, h)).collect();
        let rects = self.place(&widths, ctx.rect.width, ctx.rect.height);
        canvas.save();
        canvas.clip_rect(ctx.rect);
        canvas.translate(-offset, 0.0);
        for (item, r) in options.iter().zip(&rects) {
            paint_chip(canvas, ctx, *r, item, "", self.is_selected(item), false, true);
        }
        // O anel no chip do teclado.
        if ctx.state.focused {
            if let Some(r) = self.cursor_index().and_then(|i| rects.get(i)) {
                let radius = if ctx.look() == aylis_core::Look::Material3 { 8.0 } else { r.height / 2.0 };
                canvas.stroke_rect(r.inflate(1.0), radius, &Stroke::new(ctx.theme.color("focus_ring"), 2.0));
            }
        }
        canvas.restore();
        let right = rects.iter().map(|r| r.right()).fold(0.0f32, f32::max);
        self.content.set(right);
        // Setas nas pontas quando há mais para os lados.
        if !self.wrap {
            let max = (right - ctx.rect.width).max(0.0);
            let bg = ctx.theme.color("background");
            for (show, left, icon) in [(offset > 0.0, true, "chevron-left"), (offset < max - 0.5, false, "chevron-right")] {
                if !show {
                    continue;
                }
                let zone = if left { RectF::new(0.0, 0.0, ARROW_ZONE, ctx.rect.height) } else { RectF::new(ctx.rect.width - ARROW_ZONE, 0.0, ARROW_ZONE, ctx.rect.height) };
                canvas.fill_rect(zone, 0.0, &Brush::Solid(bg.with_opacity(0.92)));
                ctx.draw_icon(canvas, icon, RectF::new(zone.x + (zone.width - 18.0) / 2.0, zone.y + (zone.height - 18.0) / 2.0, 18.0, 18.0), ctx.theme.color("text"));
            }
        }
        *self.rects.borrow_mut() = rects;
    }
}

// `auto_size`: com `wrap`, a altura de todas as linhas de chips na largura do controle.
impl aylis_core::LayoutHooks for ChipGroup {
    fn auto_height(&self, ui: &aylis_core::Ui, id: aylis_core::ComponentId, width: f32) -> Option<f32> {
        if !self.wrap {
            return None;
        }
        let style = aylis_core::TextStyle { font: ui.font_of(id), ..Default::default() };
        let side = (self.chip_height * 0.55).round();
        let widths: Vec<f32> = self
            .options()
            .iter()
            .map(|item| 28.0 + ui.measure_text(item, &style).width.ceil() + if self.is_selected(item) { side + 4.0 } else { 0.0 })
            .collect();
        let bottom = self.place(&widths, width, 0.0).iter().map(|r| r.bottom()).fold(self.chip_height, f32::max);
        Some(bottom)
    }
}

impl aylis_core::AccessibleItems for ChipGroup {
    fn access_items(&self, _: &aylis_core::Ui, _: aylis_core::ComponentId) -> Vec<aylis_core::automation::AccessItem> {
        use aylis_core::automation::{AccessItem, ItemRole};
        let rects = self.rects.borrow();
        self.options()
            .into_iter()
            .enumerate()
            .map(|(i, t)| {
                let on = self.is_selected(t);
                let item = AccessItem::new(ItemRole::Button, t).checked(on).selected(on);
                match rects.get(i) {
                    Some(r) => item.rect(r.offset(if self.wrap { 0.0 } else { -self.offset.get() }, 0.0)),
                    None => item,
                }
            })
            .collect()
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: aylis_core::automation::ItemAction) -> bool {
        let Some(item) = self.options().get(index).map(|s| s.to_string()) else { return false };
        self.toggle(ctx, &item);
        true
    }
}

const ARROW_ZONE: f32 = 28.0;

// ===========================================================================
// Rating
// ===========================================================================

/// Avaliação em estrelas (o `v-rating`): `value` de 0 a `max`, com meia estrela
/// (`half`). Mostra a prévia ao passar o mouse, com o `on_hover` trazendo a nota dela (0 quando
/// o mouse sai: o rótulo "Ótimo" ao lado das estrelas); `read_only` só mostra.
pub struct Rating {
    pub base: ControlBase,
    /// A nota, de 0 (nenhuma estrela) a `max`.
    pub value: f32,
    /// Quantas estrelas aparecem.
    pub max: u32,
    /// Aceita meia estrela: o clique na metade esquerda e as setas andam de 0,5 em 0,5.
    pub half: bool,
    /// Só mostra a nota: o clique e o teclado não mudam.
    pub read_only: bool,
    hover: Cell<Option<f32>>,
    /// Última nota avisada no `on_hover`.
    hinted: f32,
}

impl Default for Rating {
    fn default() -> Self {
        let mut base = ControlBase::new(150.0, 30.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self { base, value: 3.0, max: 5, half: false, read_only: false, hover: Cell::new(None), hinted: 0.0 }
    }
}

fn star(c: PointF, r: f32) -> Path {
    let mut p = Path::new();
    let points: Vec<PointF> = (0..10)
        .map(|i| {
            let a = (i as f32 * 36.0 - 90.0).to_radians();
            let rr = if i % 2 == 0 { r } else { r * 0.45 };
            PointF::new(c.x + rr * a.cos(), c.y + rr * a.sin())
        })
        .collect();
    p.polygon(&points, true);
    p
}

impl Rating {
    /// A nota lida e pintada: entre 0 e `max` (o código pode ter gravado fora).
    fn current(&self) -> f32 {
        aylis_core::clamp_f32(self.value, 0.0, self.max.max(1) as f32)
    }

    /// Grava a nota e dispara o `on_change` só quando ela muda (a seta no limite não dispara).
    fn change(&mut self, ctx: &mut EventCtx<'_>, v: f32) {
        if (v - self.current()).abs() < f32::EPSILON {
            return;
        }
        self.value = v;
        ctx.fire("on_change", EventArgs::Value((v as f64).into()));
        ctx.repaint();
    }

    /// O `on_hover`: a nota da prévia, só quando muda (0: o mouse saiu).
    fn hint(&mut self, ctx: &mut EventCtx<'_>, v: f32) {
        if (v - self.hinted).abs() >= f32::EPSILON {
            self.hinted = v;
            ctx.fire("on_hover", EventArgs::Value((v as f64).into()));
        }
    }

    fn value_at(&self, x: f32) -> f32 {
        let w = self.base.bounds().width / self.max.max(1) as f32;
        let raw = x / w;
        let v = if self.half { (raw * 2.0).ceil() / 2.0 } else { raw.ceil() };
        v.clamp(0.0, self.max as f32)
    }
}

impl Component for Rating {
    // O valor só muda a pintura: não refaz o layout da tela.
    fn paint_only_property(&self, name: &str) -> bool {
        matches!(name, "value")
    }

    leaf_control!("Rating");

    // Sem fundo: o `fill` próprio vira o fundo do controle.
    fn transparent_background(&self) -> bool {
        true
    }

    properties! {
        value: f32 [min(0.0), read(current)] => "Data",
        max: u32 [min(1.0), max(100.0)] => "Data",
        half: bool => "Behavior",
        read_only: bool => "Behavior";
        events: on_change: f64, on_hover: f64
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if !self.read_only {
            let v = self.value_at(event.position.x);
            self.hover.set(Some(v));
            ctx.repaint();
            self.hint(ctx, v);
        }
    }

    fn pointer_leave(&mut self, ctx: &mut EventCtx<'_>) {
        self.hover.set(None);
        ctx.repaint();
        self.hint(ctx, 0.0);
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.read_only || event.button != PointerButton::Primary {
            return;
        }
        let v = self.value_at(event.position.x);
        // Clicar de novo na mesma nota zera.
        let next = if (v - self.current()).abs() < 0.01 { 0.0 } else { v };
        self.change(ctx, next);
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if self.read_only {
            return;
        }
        let step = if self.half { 0.5 } else { 1.0 };
        let v = match event.key {
            Key::Left | Key::Down => self.current() - step,
            Key::Right | Key::Up => self.current() + step,
            Key::Home => 0.0,
            Key::End => self.max as f32,
            _ => return,
        };
        self.change(ctx, aylis_core::clamp_f32(v, 0.0, self.max.max(1) as f32));
        ctx.set_handled();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let n = self.max.max(1);
        let w = ctx.rect.width / n as f32;
        let r = (w.min(ctx.rect.height) / 2.0 - 2.0).max(2.0);
        let shown = self.hover.get().unwrap_or(self.current());
        // A estrela acesa: o destaque próprio, a cor `rating` do tema ou a `warning` dele.
        let on = ctx.colors.accent.or_else(|| ctx.theme.colors.get("rating").copied()).unwrap_or_else(|| ctx.theme.color("warning"));
        let off = ctx.theme.color("border");
        for i in 0..n {
            let c = PointF::new(w * (i as f32 + 0.5), ctx.rect.height / 2.0);
            let s = star(c, r);
            canvas.fill_path(&s, &Brush::Solid(off));
            let fill = (shown - i as f32).clamp(0.0, 1.0);
            if fill > 0.0 {
                canvas.save();
                canvas.clip_rect(RectF::new(c.x - r, c.y - r, 2.0 * r * fill, 2.0 * r));
                canvas.fill_path(&s, &Brush::Solid(on));
                canvas.restore();
            }
        }
        if ctx.state.focused {
            canvas.stroke_rect(ctx.rect, 4.0, &Stroke::new(ctx.theme.color("focus_ring"), 2.0));
        }
    }
}

// ===========================================================================
// RangeSlider
// ===========================================================================

/// Controle deslizante de intervalo (o `v-range-slider`): `low` e `high` entre `min` e
/// `max`, com passo `step` (0 = contínuo). Arrasta o controle mais perto.
pub struct RangeSlider {
    pub base: ControlBase,
    /// O começo do intervalo escolhido (o controle da esquerda).
    pub low: f64,
    /// O fim do intervalo escolhido (o controle da direita).
    pub high: f64,
    /// O menor valor do trilho.
    pub min: f64,
    /// O maior valor do trilho.
    pub max: f64,
    /// O passo dos valores; 0 = contínuo.
    pub step: f64,
    dragging: Cell<Option<bool>>,
    /// A ponta do teclado: falso é a de baixo (`low`), verdadeiro a de cima. O Tab passa de
    /// uma à outra.
    active_high: bool,
}

impl Default for RangeSlider {
    fn default() -> Self {
        let mut base = ControlBase::new(240.0, 32.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self { base, low: 20.0, high: 80.0, min: 0.0, max: 100.0, step: 1.0, dragging: Cell::new(None), active_high: false }
    }
}

const RANGE_PAD: f32 = 12.0;

impl RangeSlider {
    /// O trilho: `min` e `max` na ordem certa (o código pode ter gravado `min` > `max`).
    fn track(&self) -> (f64, f64) {
        let lo = if self.min.is_finite() { self.min } else { 0.0 };
        let hi = if self.max.is_finite() { self.max } else { lo };
        (lo.min(hi), lo.max(hi))
    }

    /// O começo lido e pintado: no trilho e nunca depois do fim (grava-se o pedido; a ordem
    /// das propriedades no form não muda o resultado).
    pub fn low_value(&self) -> f64 {
        let (lo, hi) = self.track();
        aylis_core::clamp_f64(self.low, lo, aylis_core::clamp_f64(self.high, lo, hi))
    }

    /// O fim lido e pintado: no trilho e nunca antes do começo.
    pub fn high_value(&self) -> f64 {
        let (_, hi) = self.track();
        aylis_core::clamp_f64(self.high, self.low_value(), hi)
    }

    fn x_of(&self, v: f64) -> f32 {
        let (lo, hi) = self.track();
        let w = self.base.bounds().width - 2.0 * RANGE_PAD;
        let span = (hi - lo).max(1e-9);
        RANGE_PAD + aylis_core::clamp_f32(((v - lo) / span) as f32, 0.0, 1.0) * w
    }

    fn value_of(&self, x: f32) -> f64 {
        let (lo, hi) = self.track();
        let w = (self.base.bounds().width - 2.0 * RANGE_PAD).max(1.0);
        let mut v = lo + aylis_core::clamp_f32((x - RANGE_PAD) / w, 0.0, 1.0) as f64 * (hi - lo);
        if self.step > 0.0 {
            v = crate::number::snap_to_step(v, lo, self.step);
        }
        aylis_core::clamp_f64(v, lo, hi)
    }

    /// Anda `steps` passos na ponta (infinito: até o fim do trilho).
    fn move_active(&mut self, ctx: &mut EventCtx<'_>, high: bool, steps: f64) {
        let (lo, hi) = self.track();
        let step = if self.step > 0.0 { self.step } else { (hi - lo) / 100.0 };
        let base = if high { self.high_value() } else { self.low_value() };
        let v = if steps == f64::NEG_INFINITY {
            lo
        } else if steps == f64::INFINITY {
            hi
        } else {
            base + step * steps
        };
        let v = if self.step > 0.0 { crate::number::snap_to_step(v, lo, self.step) } else { v };
        self.set(ctx, high, aylis_core::clamp_f64(v, lo, hi));
    }

    fn set(&mut self, ctx: &mut EventCtx<'_>, high: bool, v: f64) {
        let (low, high_now) = (self.low_value(), self.high_value());
        (self.low, self.high) = (low, high_now);
        if high { self.high = v.max(low) } else { self.low = v.min(high_now) }
        if (self.low, self.high) != (low, high_now) {
            ctx.fire("on_change", EventArgs::None);
            ctx.repaint();
        }
    }
}

impl Component for RangeSlider {
    // O `on_change` do valor mudado pelo código leva o mesmo que o do usuário.
    fn change_args(&self, _name: &str, _value: &aylis_core::PropValue) -> Option<EventArgs> {
        Some(EventArgs::None)
    }

    leaf_control!("RangeSlider");

    properties! {
        low: f64 [between(min, max), read(low_value)] => "Data",
        high: f64 [between(min, max), read(high_value)] => "Data",
        min: f64 => "Data",
        max: f64 => "Data",
        step: f64 [min(0.0)] => "Data";
        events: on_change: ()
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button != PointerButton::Primary {
            return;
        }
        let x = event.position.x;
        let (low_v, high_v) = (self.low_value(), self.high_value());
        let high = (x - self.x_of(high_v)).abs() < (x - self.x_of(low_v)).abs() || (low_v == high_v && x > self.x_of(high_v));
        self.dragging.set(Some(high));
        self.active_high = high;
        self.set(ctx, high, self.value_of(x));
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if let Some(high) = self.dragging.get() {
            self.set(ctx, high, self.value_of(event.position.x));
        }
    }

    fn pointer_up(&mut self, _ctx: &mut EventCtx<'_>, _event: &PointerEvent) {
        self.dragging.set(None);
    }

    /// Com o foco, a roda anda um passo na ponta ativa, como no `TrackBar`.
    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &aylis_core::WheelEvent) {
        // Sem o foco a roda rola a tela; a roda de lado não mexe no valor.
        if event.touch || !self.base.state().focused || event.delta.y == 0.0 || event.delta.x.abs() > event.delta.y.abs() {
            return;
        }
        self.move_active(ctx, self.active_high, if event.delta.y > 0.0 { 1.0 } else { -1.0 });
        ctx.set_handled();
    }

    // O Tab passa da ponta de baixo à de cima (Shift+Tab volta) antes de sair do controle; as
    // setas mexem na ponta ativa (Shift+setas, na de cima), PgUp/PgDn de 10 em 10 passos e
    // Home/End levam às pontas do trilho.
    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if event.key == Key::Tab && !event.modifiers.ctrl && !event.modifiers.alt {
            if event.modifiers.shift == self.active_high {
                self.active_high = !self.active_high;
                ctx.set_handled();
                ctx.repaint();
            }
            return;
        }
        let high = self.active_high || event.modifiers.shift;
        let steps = match event.key {
            Key::Left | Key::Down => -1.0,
            Key::Right | Key::Up => 1.0,
            Key::PageDown => -10.0,
            Key::PageUp => 10.0,
            Key::Home => f64::NEG_INFINITY,
            Key::End => f64::INFINITY,
            _ => return,
        };
        self.move_active(ctx, high, steps);
        ctx.set_handled();
    }

    fn focus_enter(&mut self, ctx: &mut EventCtx<'_>) {
        // Pela ponta de baixo; voltando com o Shift+Tab, pela de cima, a última do controle.
        self.active_high = ctx.ui.focus_reason() == aylis_core::FocusReason::Backward;
        ctx.repaint();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let (thick, side) = crate::looks::slider_metrics(ctx.look());
        let y = ctx.rect.height / 2.0;
        let rail = RectF::new(RANGE_PAD, y - thick / 2.0, ctx.rect.width - 2.0 * RANGE_PAD, thick);
        canvas.fill_rect(rail, thick / 2.0, &Brush::Solid(ctx.theme.color("track")));
        let (a, b) = (self.x_of(self.low_value()), self.x_of(self.high_value()));
        canvas.fill_rect(RectF::new(a, rail.y, b - a, thick), thick / 2.0, &Brush::Solid(accent(ctx)));
        // O anel do foco só na ponta ativa.
        for (high, x) in [(false, a), (true, b)] {
            let focused = ctx.state.focused && high == self.active_high;
            crate::looks::paint_thumb_focus(canvas, ctx, PointF::new(x, y), side, false, focused);
        }
    }
}

// ===========================================================================
// OtpInput
// ===========================================================================

/// Código de verificação (o `v-otp-input`): `length` caixas de um caractere. `text` é o
/// código; `on_complete` quando todas as caixas estão cheias. `digits` aceita só números. As
/// setas, Home/End e o clique escolhem a caixa: digitar numa já cheia troca só o caractere dela.
pub struct OtpInput {
    pub base: ControlBase,
    /// O código digitado até agora.
    pub text: String,
    /// Quantas caixas (caracteres) o código tem.
    pub length: u32,
    /// Só aceita números.
    pub digits: bool,
    /// Mostra `•` no lugar dos caracteres.
    pub password: bool,
    /// A caixa já cheia onde o usuário pôs o cursor (`None`: depois do último caractere).
    caret: Option<usize>,
    /// O caractere da caixa do cursor acabou de sair: o próximo entra no lugar dele, sem
    /// apagar os de depois.
    inserting: bool,
}

/// O vão entre as caixas do `OtpInput`.
const OTP_GAP: f32 = 8.0;

impl Default for OtpInput {
    fn default() -> Self {
        let mut base = ControlBase::new(280.0, 48.0);
        base.set_can_focus(true).set_cursor(CursorShape::Text);
        Self { base, text: String::new(), length: 6, digits: true, password: false, caret: None, inserting: false }
    }
}

impl OtpInput {
    /// O que cabe no código: sem controle, só dígitos com `digits`, até `length` caracteres.
    fn accept(&self, text: &str) -> String {
        text.chars().filter(|c| !c.is_control() && !c.is_whitespace() && (!self.digits || c.is_ascii_digit())).take(self.length.max(1) as usize).collect()
    }

    /// O `text`, o `length` e o `digits` gravados pelo código também passam pela regra.
    fn after_set(&mut self, _name: &str) {
        self.text = self.accept(&self.text);
        self.move_caret(usize::MAX);
    }

    /// A caixa do cursor: de 0 ao número de caracteres digitados.
    fn caret(&self) -> usize {
        let len = self.text.chars().count();
        self.caret.map_or(len, |c| c.min(len))
    }

    /// Põe o cursor na caixa `to` (depois do último caractere, no fim).
    fn move_caret(&mut self, to: usize) {
        self.caret = (to < self.text.chars().count()).then_some(to);
        self.inserting = false;
    }

    /// A largura de uma caixa num controle de `width`.
    fn box_width(&self, width: f32) -> f32 {
        let n = self.length.max(1) as f32;
        ((width - OTP_GAP * (n - 1.0)) / n).max(8.0)
    }

    fn changed(&mut self, ctx: &mut EventCtx<'_>) {
        ctx.fire("on_change", EventArgs::Text(self.text.clone()));
        if self.text.chars().count() == self.length as usize {
            ctx.fire("on_complete", EventArgs::Text(self.text.clone()));
        }
        ctx.repaint();
    }
}

impl Component for OtpInput {
    // O `on_change` do valor mudado pelo código leva o mesmo que o do usuário.
    fn change_args(&self, _name: &str, _value: &aylis_core::PropValue) -> Option<EventArgs> {
        Some(EventArgs::Text(self.text.clone()))
    }

    leaf_control!("OtpInput");

    properties! {
        text: String => "Data",
        length: u32 [min(1.0), max(64.0)] => "Behavior",
        digits: bool => "Behavior",
        password: bool => "Behavior";
        events: on_change: String, on_complete: String;
        on_set: after_set
    }

    fn accepts_text(&self) -> bool {
        true
    }

    fn text_input(&mut self, ctx: &mut EventCtx<'_>, text: &str) {
        let new = self.accept(text);
        if new.is_empty() {
            return;
        }
        let mut chars: Vec<char> = self.text.chars().collect();
        let mut at = self.caret();
        for c in new.chars() {
            if at < chars.len() && !(self.inserting && chars.len() < self.length as usize) {
                chars[at] = c;
            } else {
                chars.insert(at, c);
            }
            at += 1;
        }
        let joined = self.accept(&chars.into_iter().collect::<String>());
        let changed = joined != self.text;
        self.text = joined;
        let inserting = self.inserting;
        self.move_caret(at);
        self.inserting = inserting && self.caret.is_some();
        if changed {
            self.changed(ctx);
        }
        ctx.repaint();
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let ctrl = event.modifiers.ctrl || event.modifiers.meta;
        match event.key {
            // Tira o caractere da caixa do cursor; numa vazia (ou depois de já ter tirado o
            // dela), o anterior.
            Key::Backspace | Key::Delete => {
                let caret = self.caret();
                let mut chars: Vec<char> = self.text.chars().collect();
                let own = caret < chars.len() && (event.key == Key::Delete || !self.inserting);
                let Some(at) = (if own { Some(caret) } else if event.key == Key::Backspace { caret.checked_sub(1) } else { None }) else {
                    ctx.set_handled();
                    return;
                };
                chars.remove(at);
                self.text = chars.into_iter().collect();
                self.move_caret(at);
                self.inserting = self.caret.is_some();
                self.changed(ctx);
            }
            Key::Left | Key::Right | Key::Home | Key::End if !ctrl => {
                let last = self.text.chars().count().min(self.length.max(1) as usize - 1);
                let caret = self.caret().min(last);
                self.move_caret(match event.key {
                    Key::Left => caret.saturating_sub(1),
                    Key::Right => (caret + 1).min(last),
                    Key::Home => 0,
                    _ => last,
                });
                ctx.repaint();
            }
            // Colar o código do SMS ou do e-mail ("123 456"): fica só o que cabe, no lugar do
            // que havia.
            Key::Char('v') if ctrl => {
                let Some(pasted) = aylis_core::clipboard::text(ctx.ui) else { return };
                let code = self.accept(&pasted);
                if !code.is_empty() && code != self.text {
                    self.text = code;
                    self.move_caret(usize::MAX);
                    self.changed(ctx);
                }
            }
            _ => return,
        }
        ctx.set_handled();
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        ctx.request_focus(ctx.id);
        let pitch = self.box_width(self.base.bounds().width) + OTP_GAP;
        self.move_caret((event.position.x / pitch).max(0.0) as usize);
        ctx.repaint();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let n = self.length.max(1) as usize;
        let gap = OTP_GAP;
        let w = self.box_width(ctx.rect.width);
        let chars: Vec<char> = self.text.chars().collect();
        let caret = self.caret().min(n - 1);
        let theme = ctx.theme;
        let mut t = ctx.text_style();
        t.h_align = TextAlign::Center;
        t.font.size = (ctx.rect.height * 0.45).max(12.0);
        for i in 0..n {
            let r = RectF::new(i as f32 * (w + gap), 0.0, w, ctx.rect.height);
            let current = ctx.state.focused && i == caret;
            canvas.fill_rect(r, 8.0, &Brush::Solid(theme.color("surface")));
            let (color, width) = if current { (theme.color("primary"), 2.0) } else { (theme.color("border"), 1.0) };
            canvas.stroke_rect(r.inflate(-width / 2.0), 8.0, &Stroke::new(color, width));
            if let Some(c) = chars.get(i) {
                let shown = if self.password { "•".to_string() } else { c.to_string() };
                canvas.draw_text(&shown, r, &t);
            } else if current {
                // Cursor piscando.
                if (ctx.time * 2.0) as i64 % 2 == 0 {
                    let x = r.x + r.width / 2.0;
                    canvas.draw_line(PointF::new(x, r.y + r.height * 0.28), PointF::new(x, r.bottom() - r.height * 0.28), &Stroke::new(t.color, 1.5));
                }
                ctx.request_frame_at((ctx.time * 2.0).floor() / 2.0 + 0.5);
            }
        }
    }
}

// ===========================================================================
// SplitButton
// ===========================================================================

/// Botão com ação principal e uma seta para mais opções (o `v-split-btn`): o clique no
/// texto dispara `on_click`; na seta, abre o `popup_menu` (se houver) e dispara
/// `on_dropdown`.
pub struct SplitButton {
    pub base: ControlBase,
    /// O texto da ação principal.
    pub text: String,
    /// Ícone pelo nome, antes do texto; vazio: sem ícone.
    pub icon: String,
    /// O botão do mouse soltou na seta: o `click` que o núcleo manda em seguida não é da ação
    /// principal.
    arrow_release: bool,
    /// O Espaço apertado com o foco aqui (clica ao soltar, como o Button).
    space_down: bool,
}

impl Default for SplitButton {
    fn default() -> Self {
        let mut base = ControlBase::new(150.0, 36.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self { base, text: "Salvar".into(), icon: String::new(), arrow_release: false, space_down: false }
    }
}

impl SplitButton {
    /// Abre o menu da seta (pelo serviço de popup: embaixo do botão ou, sem lugar, em cima).
    fn open_menu(&mut self, ctx: &mut EventCtx<'_>) {
        ctx.fire("on_dropdown", EventArgs::None);
        if let Some(menu) = self.base.popup_menu() {
            let b = self.base.bounds();
            let anchor = ctx.ui.to_form(ctx.id, RectF::new(b.x, b.y, b.width, b.height));
            let owner = ctx.id;
            ctx.ui.poster().post(move |ui| crate::PopupMenu::popup_beside(ui, menu, anchor, owner));
        }
    }
}

const ARROW_W: f32 = 34.0;

impl Component for SplitButton {
    leaf_control!("SplitButton");

    properties! {
        text: String => "Appearance",
        icon: String => "Appearance";
        events: on_dropdown: ()
    }

    /// A ação principal: o clique do mouse no texto, o Espaço e o Enter, o `ui.click` e o leitor
    /// de tela (o clique na seta abre o menu no `pointer_up`).
    fn click(&mut self, ctx: &mut EventCtx<'_>) {
        if std::mem::take(&mut self.arrow_release) {
            return;
        }
        ctx.fire("on_click", EventArgs::None);
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        self.arrow_release = false;
        if event.button != PointerButton::Primary {
            return;
        }
        if event.position.x >= self.base.bounds().width - ARROW_W {
            self.arrow_release = true;
            self.open_menu(ctx);
        }
    }

    // Enter clica; o Espaço clica ao soltar; Alt+↓ e F4 abrem o menu.
    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        self.arrow_release = false;
        match event.key {
            Key::Down if event.modifiers.alt => self.open_menu(ctx),
            Key::F(4) if !event.modifiers.alt => self.open_menu(ctx),
            Key::Enter if !event.repeat => self.click(ctx),
            Key::Space if !event.repeat => self.space_down = true,
            Key::Enter | Key::Space => {}
            _ => return,
        }
        ctx.set_handled();
    }

    fn key_up(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if event.key == Key::Space && std::mem::take(&mut self.space_down) {
            self.arrow_release = false;
            self.click(ctx);
            ctx.set_handled();
        }
    }

    fn focus_exit(&mut self, _ctx: &mut EventCtx<'_>) {
        self.space_down = false;
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        // O fundo próprio (`fill`) vale mais que o destaque.
        let color = ctx.colors.fill.unwrap_or_else(|| accent(ctx));
        let on = ctx.theme.color("on_primary");
        let radius = ctx.style.radius.max(4.0);
        if ctx.look() == aylis_core::Look::Material3 {
            // Material 3: duas peças com um vão; cantos de fora inteiros, de dentro 4.
            let full = r.height / 2.0;
            let lead = RectF::new(r.x, r.y, r.width - ARROW_W - 2.0, r.height);
            let trail = RectF::new(r.right() - ARROW_W, r.y, ARROW_W, r.height);
            // As duas peças numa cor (o fundo e, no hover, o clarear por cima).
            let pieces = |canvas: &mut dyn Canvas, color: Color| {
                let half = |canvas: &mut dyn Canvas, rect: RectF, clip: RectF, rad: f32| {
                    canvas.save();
                    canvas.clip_rect(clip);
                    canvas.fill_rect(rect, rad, &Brush::Solid(color));
                    canvas.restore();
                };
                half(canvas, lead, RectF::new(lead.x, lead.y, lead.width / 2.0 + 1.0, lead.height), full);
                half(canvas, lead, RectF::new(lead.x + lead.width / 2.0, lead.y, lead.width / 2.0, lead.height), 4.0);
                half(canvas, trail, RectF::new(trail.x, trail.y, trail.width / 2.0 + 1.0, trail.height), 4.0);
                half(canvas, trail, RectF::new(trail.x + trail.width / 2.0, trail.y, trail.width / 2.0, trail.height), full);
            };
            pieces(canvas, color);
            if ctx.state.hover {
                pieces(canvas, on.with_opacity(0.08));
            }
            let mut t = ctx.text_style();
            t.color = on;
            t.h_align = TextAlign::Center;
            t.font.weight = aylis_core::FontWeight::Medium;
            let mut left = lead.x;
            if !self.icon.is_empty() {
                ctx.draw_icon(canvas, &self.icon, RectF::new(lead.x + 14.0, r.y + (r.height - 18.0) / 2.0, 18.0, 18.0), on);
                left += 26.0;
            }
            canvas.draw_text(&self.text, RectF::new(left, r.y, lead.right() - left, r.height), &t);
            ctx.draw_icon(canvas, "chevron-down", RectF::new(trail.x + (ARROW_W - 18.0) / 2.0 - 1.0, r.y + (r.height - 18.0) / 2.0, 18.0, 18.0), on);
            // O anel de foco vale também aqui (antes este ramo saía sem ele e sem o hover).
            if ctx.state.focused {
                canvas.stroke_rect(r, full, &Stroke::new(ctx.theme.color("focus_ring"), 2.0));
            }
            return;
        }
        canvas.fill_rect(r, radius, &Brush::Solid(color));
        if ctx.state.hover {
            // O clarear na cor do texto do botão (do tema), não um branco fixo.
            canvas.fill_rect(r, radius, &Brush::Solid(on.with_opacity(0.08)));
        }
        let split_x = r.right() - ARROW_W;
        canvas.draw_line(PointF::new(split_x, r.y + 6.0), PointF::new(split_x, r.bottom() - 6.0), &Stroke::new(on.with_opacity(0.4), 1.0));
        let mut t = ctx.text_style();
        t.color = on;
        t.h_align = TextAlign::Center;
        let mut left = r.x;
        if !self.icon.is_empty() {
            ctx.draw_icon(canvas, &self.icon, RectF::new(r.x + 10.0, r.y + (r.height - 18.0) / 2.0, 18.0, 18.0), on);
            left += 24.0;
        }
        canvas.draw_text(&self.text, RectF::new(left, r.y, split_x - left, r.height), &t);
        ctx.draw_icon(canvas, "chevron-down", RectF::new(split_x + (ARROW_W - 16.0) / 2.0, r.y + (r.height - 16.0) / 2.0, 16.0, 16.0), on);
        if ctx.state.focused {
            canvas.stroke_rect(r, radius, &Stroke::new(ctx.theme.color("focus_ring"), 2.0));
        }
    }
}
