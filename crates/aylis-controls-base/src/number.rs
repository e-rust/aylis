//! Números: NumberBox (campo com setas) e TrackBar (controle deslizante).

use aylis_core::{
    Brush, Canvas, Component, ControlBase, CursorShape, EventArgs, EventCtx, Key, KeyEvent, PaintCtx,
    PointF, PointerButton, PointerEvent, RectF, Stroke, WheelEvent, properties,
};

use crate::{Edit, leaf_control};

/// Largura da área das setas do NumberBox.
const SPIN: f32 = 22.0;

/// Campo numérico com setas.
///
/// - `value` entre `min` e `max`, com `decimals` casas (no formato do idioma: `1234,5`);
/// - setas, roda do mouse (com o foco), ↑/↓ e PageUp/PageDown somam `increment`;
/// - o texto digitado vale ao sair do campo ou com Enter; `on_change` traz o valor.
pub struct NumberBox {
    pub edit: Edit,
    /// O valor, sempre entre `min` e `max`.
    pub value: f64,
    /// O menor valor aceito.
    pub min: f64,
    /// O maior valor aceito.
    pub max: f64,
    /// Quanto as setas, a roda e ↑/↓ somam ou tiram.
    pub increment: f64,
    /// Casas decimais mostradas (0: inteiro).
    pub decimals: u32,
    /// Separador decimal do idioma (lido do `Ui` no primeiro layout).
    separator: char,
    /// Separador de milhar do idioma (o `.` no pt-BR: `1.234` é mil duzentos e trinta e quatro).
    thousands: char,
    /// A seta apertada.
    held: Option<HeldArrow>,
}

/// A seta do campo que o usuário está segurando.
struct HeldArrow {
    up: bool,
    /// O ponteiro está sobre ela: fora dela, a repetição espera.
    over: bool,
    /// Já repetiu: a primeira repetição demora mais, para um clique lento valer um passo só.
    repeating: bool,
}

impl Default for NumberBox {
    fn default() -> Self {
        let mut edit = Edit::default();
        edit.base.set_width(120.0);
        edit.filter = Some(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | '-' | '+'));
        edit.silent = true;
        edit.right_inset = SPIN;
        let mut n = Self { edit, value: 0.0, min: 0.0, max: 100.0, increment: 1.0, decimals: 0, separator: '.', thousands: ',', held: None };
        n.show();
        n
    }
}

impl NumberBox {
    pub fn new(value: f64, min: f64, max: f64) -> Self {
        let mut n = Self { min, max, ..Default::default() };
        n.value = n.clamp(value);
        n.show();
        n
    }

    fn clamp(&self, v: f64) -> f64 {
        let (lo, hi) = if self.min <= self.max { (self.min, self.max) } else { (self.max, self.min) };
        let factor = 10f64.powi(self.decimals.min(12) as i32);
        ((v * factor).round() / factor).clamp(lo, hi)
    }

    /// O valor formatado (`1234,50`).
    pub fn format(&self, v: f64) -> String {
        format!("{v:.*}", self.decimals.min(12) as usize).replace('.', &self.separator.to_string())
    }

    fn show(&mut self) {
        self.edit.text = self.format(self.value);
    }

    fn after_set(&mut self, name: &str) {
        if name != "text" {
            self.value = self.clamp(self.value);
            self.show();
        }
    }

    /// Lê o texto (aceita `,` ou `.` como decimal).
    pub fn parse(text: &str) -> Option<f64> {
        let t = text.trim().replace(' ', "");
        if t.is_empty() {
            return None;
        }
        // "1.234,5" (pt-BR) e "1,234.5" (en-US): o último separador é o decimal.
        let last = t.rfind([',', '.']);
        let normalized: String = match last {
            Some(i) => {
                let (int, frac) = t.split_at(i);
                format!("{}.{}", int.replace([',', '.'], ""), &frac[1..])
            }
            None => t,
        };
        normalized.parse().ok()
    }

    /// Lê o texto no idioma: o separador de milhar seguido de três dígitos é milhar (`1.234` no
    /// pt-BR); fora disso, vale o [`NumberBox::parse`] (o último separador é o decimal).
    pub fn parse_in(text: &str, decimal: char, thousands: char) -> Option<f64> {
        let t: String = text.trim().chars().filter(|c| !c.is_whitespace()).collect();
        if decimal != thousands && t.contains(thousands) {
            let chars: Vec<char> = t.chars().collect();
            let grouped = chars.iter().enumerate().filter(|(_, c)| **c == thousands).all(|(i, _)| {
                let digits = chars[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
                digits == 3 && chars.get(i + 4).is_none_or(|c| *c == decimal || *c == thousands)
            });
            if grouped {
                let plain: String = t.chars().filter(|c| *c != thousands).map(|c| if c == decimal { '.' } else { c }).collect();
                return plain.parse().ok();
            }
        }
        Self::parse(&t)
    }

    fn parse_here(&self, text: &str) -> Option<f64> {
        Self::parse_in(text, self.separator, self.thousands)
    }

    fn set(&mut self, ctx: &mut EventCtx<'_>, v: f64) {
        let v = self.clamp(v);
        let changed = (v - self.value).abs() > f64::EPSILON;
        self.value = v;
        self.show();
        if changed {
            ctx.fire("on_change", EventArgs::Value(v.into()));
        }
        ctx.repaint();
    }

    /// Confirma o que foi digitado.
    fn commit(&mut self, ctx: &mut EventCtx<'_>) {
        match self.parse_here(&self.edit.text) {
            Some(v) => self.set(ctx, v),
            None => {
                self.show();
                ctx.repaint();
            }
        }
    }

    /// A seta em `p` (`true`: a de cima), ou `None` fora delas.
    fn arrow_at(&self, p: PointF) -> Option<bool> {
        let b = self.edit.base.bounds();
        (p.x >= b.width - SPIN && p.x < b.width && p.y >= 0.0 && p.y < b.height).then_some(p.y < b.height / 2.0)
    }

    fn step(&mut self, ctx: &mut EventCtx<'_>, times: f64) {
        let current = self.parse_here(&self.edit.text).unwrap_or(self.value);
        self.set(ctx, current + self.increment * times);
    }
}

// Segurar uma seta repete o passo, como no `UpDown`.
impl aylis_core::Timed for NumberBox {
    fn timer_interval(&self) -> Option<f64> {
        self.held.as_ref().filter(|h| h.over).map(|h| if h.repeating { 0.08 } else { 0.4 })
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        let Some(held) = self.held.as_mut() else { return };
        held.repeating = true;
        let times = if held.up { 1.0 } else { -1.0 };
        self.step(ctx, times);
    }
}

impl Component for NumberBox {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    // O `on_change` do valor mudado pelo código leva o mesmo que o do usuário.
    // O `text` só vale ao confirmar: o número é o valor.
    fn change_args(&self, name: &str, _value: &aylis_core::PropValue) -> Option<EventArgs> {
        (name == "value").then(|| EventArgs::Value(self.value.into()))
    }

    fn class_name(&self) -> &'static str {
        "NumberBox"
    }

    fn inner(&self) -> Option<&dyn Component> {
        Some(&self.edit)
    }

    fn inner_mut(&mut self) -> Option<&mut dyn Component> {
        Some(&mut self.edit)
    }

    properties! {
        value: f64 => "Data",
        min: f64 => "Behavior",
        max: f64 => "Behavior",
        increment: f64 => "Behavior",
        decimals: u32 [max(12.0)] => "Behavior";
        events: on_change: f64;
        on_set: after_set
    }

    fn resized(&mut self, ctx: &mut EventCtx<'_>) {
        let locale = ctx.ui.locale();
        let (sep, thousands) = (locale.decimal_separator, locale.thousand_separator);
        self.thousands = thousands;
        if sep != self.separator {
            self.separator = sep;
            self.show();
        }
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let width = self.edit.base.bounds().width;
        if event.button == PointerButton::Primary && event.position.x >= width - SPIN {
            let up = event.position.y < self.edit.base.bounds().height / 2.0;
            if !self.edit.read_only {
                self.step(ctx, if up { 1.0 } else { -1.0 });
                self.held = Some(HeldArrow { up, over: true, repeating: false });
            }
            ctx.set_handled();
            return;
        }
        self.edit.pointer_down(ctx, event);
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let at = self.arrow_at(event.position);
        match self.held.as_mut() {
            Some(held) => held.over = at == Some(held.up),
            None => self.edit.pointer_move(ctx, event),
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.held.take().is_none() {
            self.edit.pointer_up(ctx, event);
        }
    }

    fn pointer_cancel(&mut self, ctx: &mut EventCtx<'_>) {
        self.held = None;
        self.edit.pointer_cancel(ctx);
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        if event.touch || !self.edit.base.state().focused {
            return; // sem o foco, a roda rola a tela
        }
        // A roda de lado (touchpad, roda inclinável) não muda o número.
        if event.delta.y == 0.0 || event.delta.x.abs() > event.delta.y.abs() {
            return;
        }
        if !self.edit.read_only {
            self.step(ctx, if event.delta.y > 0.0 { 1.0 } else { -1.0 });
        }
        ctx.set_handled();
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if matches!(event.key, Key::Up | Key::Down | Key::PageUp | Key::PageDown) && self.edit.read_only {
            ctx.set_handled();
            return;
        }
        match event.key {
            Key::Up => self.step(ctx, 1.0),
            Key::Down => self.step(ctx, -1.0),
            Key::PageUp => self.step(ctx, 10.0),
            Key::PageDown => self.step(ctx, -10.0),
            Key::Enter => {
                self.commit(ctx);
                return; // Enter continua (botão padrão do form)
            }
            // O Esc desfaz a digitação; sem nada digitado, é do form (o Cancelar).
            Key::Escape if self.edit.text != self.format(self.value) => {
                self.show();
                ctx.repaint();
            }
            Key::Escape => return,
            _ => return self.edit.key_down(ctx, event),
        }
        ctx.set_handled();
    }

    fn focus_exit(&mut self, ctx: &mut EventCtx<'_>) {
        self.held = None;
        self.commit(ctx);
        self.edit.focus_exit(ctx);
    }

    fn paint_after(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let x = r.right() - SPIN;
        let color = ctx.theme.color("text_muted");
        let line = Stroke::new(ctx.theme.color("border"), 1.0);
        canvas.draw_line(PointF::new(x, r.y + 5.0), PointF::new(x, r.bottom() - 5.0), &line);
        let stroke = Stroke::new(color, 1.5);
        let cx = x + SPIN / 2.0;
        for (cy, up) in [(r.y + r.height * 0.3, true), (r.y + r.height * 0.7, false)] {
            let d = if up { -2.0 } else { 2.0 };
            canvas.draw_line(PointF::new(cx - 4.0, cy - d), PointF::new(cx, cy + d), &stroke);
            canvas.draw_line(PointF::new(cx, cy + d), PointF::new(cx + 4.0, cy - d), &stroke);
        }
    }
}

// ---------------------------------------------------------------------------

/// Controle deslizante: arraste o polegar, clique no trilho, use as
/// setas, Home/End e PageUp/PageDown. `on_change` traz o valor (também durante o arrasto);
/// `on_commit`, o valor em que o usuário parou: ao soltar o mouse ou a tecla e a cada dente da
/// roda, só se o valor mudou (o que custa caro, como gravar ou pedir ao servidor, vai nele).
pub struct TrackBar {
    pub base: ControlBase,
    /// O valor, a posição do polegar entre `min` e `max`.
    pub value: f64,
    /// O valor da ponta esquerda (ou de baixo, na vertical).
    pub min: f64,
    /// O valor da ponta direita (ou de cima, na vertical).
    pub max: f64,
    /// Passo (0 = contínuo).
    pub frequency: f64,
    /// Vertical em vez de horizontal.
    pub vertical: bool,
    /// Diâmetro do polegar (0 = o do visual do tema).
    pub thumb_size: f32,
    /// Espessura do trilho (0 = a do visual do tema).
    pub track_size: f32,
    /// Polegar cheio na cor de destaque, sem anel (o `input[type=range]` das páginas web).
    pub solid_thumb: bool,
    /// Daqui para cima o trilho preenchido e o polegar ficam na cor de perigo, com uma
    /// marca fina no ponto (o volume acima de 100 %: amplificando). 0 = sem limite.
    pub limit: f64,
    dragging: bool,
    /// O gesto em curso (o arrasto, a tecla apertada) já mudou o valor: falta o `on_commit`.
    uncommitted: bool,
}

const THUMB: f32 = 18.0;

impl Default for TrackBar {
    fn default() -> Self {
        let mut base = ControlBase::new(200.0, 28.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer).set_pan_on_touch(false);
        Self { base, value: 0.0, min: 0.0, max: 100.0, frequency: 1.0, vertical: false, thumb_size: 0.0, track_size: 0.0, solid_thumb: false, limit: 0.0, dragging: false, uncommitted: false }
    }
}

impl TrackBar {
    pub fn new(value: f64, min: f64, max: f64) -> Self {
        let mut t = Self { min, max, ..Default::default() };
        t.value = t.clamp(value);
        t
    }

    fn clamp(&self, v: f64) -> f64 {
        let v = if self.frequency > 0.0 { snap_to_step(v, self.min, self.frequency) } else { v };
        aylis_core::clamp_f64(v, self.min, self.max)
    }

    /// O valor lido e pintado. Grava-se o pedido e corta-se aqui (decisão D4 da auditoria):
    /// `value` e depois `max` dá o mesmo que `max` e depois `value`.
    pub fn current(&self) -> f64 {
        self.clamp(self.value)
    }

    fn after_set(&mut self, _name: &str) {}

    fn fraction(&self) -> f32 {
        let span = self.max - self.min;
        if span.abs() < f64::EPSILON { 0.0 } else { aylis_core::clamp_f64((self.current() - self.min) / span, 0.0, 1.0) as f32 }
    }

    /// Trilho (onde o centro do polegar anda), em coordenadas locais.
    fn track(&self) -> (PointF, PointF) {
        let b = self.base.bounds();
        let pad = if self.thumb_size > 0.0 { self.thumb_size } else { THUMB } / 2.0 + 1.0;
        if self.vertical {
            (PointF::new(b.width / 2.0, b.height - pad), PointF::new(b.width / 2.0, pad))
        } else {
            (PointF::new(pad, b.height / 2.0), PointF::new(b.width - pad, b.height / 2.0))
        }
    }

    fn value_at(&self, p: PointF) -> f64 {
        let (a, b) = self.track();
        let t = if self.vertical { (p.y - a.y) / (b.y - a.y) } else { (p.x - a.x) / (b.x - a.x) };
        self.min + (self.max - self.min) * t.clamp(0.0, 1.0) as f64
    }

    fn set(&mut self, ctx: &mut EventCtx<'_>, v: f64) {
        let v = self.clamp(v);
        let changed = (v - self.current()).abs() > f64::EPSILON;
        self.value = v;
        if changed {
            self.uncommitted = true;
            ctx.fire("on_change", EventArgs::Value(v.into()));
        }
        ctx.repaint();
    }

    /// O gesto terminou: o `on_commit`, se ele mudou o valor.
    fn commit(&mut self, ctx: &mut EventCtx<'_>) {
        if std::mem::take(&mut self.uncommitted) {
            ctx.fire("on_commit", EventArgs::Value(self.current().into()));
        }
    }

    fn step_size(&self) -> f64 {
        if self.frequency > 0.0 { self.frequency } else { (self.max - self.min) / 100.0 }
    }
}

impl Component for TrackBar {
    // O valor só muda a pintura: não refaz o layout da tela.
    fn paint_only_property(&self, name: &str) -> bool {
        matches!(name, "value")
    }

    leaf_control!("TrackBar");

    properties! {
        value: f64 [between(min, max), read(current)] => "Data",
        min: f64 => "Behavior",
        max: f64 => "Behavior",
        frequency: f64 [min(0.0)] => "Behavior",
        vertical: bool => "Appearance",
        thumb_size: f32 [min(0.0), max(1000.0)] => "Appearance",
        track_size: f32 [min(0.0), max(1000.0)] => "Appearance",
        solid_thumb: bool => "Appearance",
        limit: f64 => "Behavior";
        events: on_change: f64, on_commit: f64;
        on_set: after_set
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button == PointerButton::Primary {
            self.dragging = true;
            let v = self.value_at(event.position);
            self.set(ctx, v);
        }
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.dragging {
            let v = self.value_at(event.position);
            self.set(ctx, v);
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button == PointerButton::Primary && std::mem::take(&mut self.dragging) {
            self.commit(ctx);
        }
    }

    /// O arrasto cancelado (a janela perdeu o foco) deixa o valor onde está: é o valor final.
    fn pointer_cancel(&mut self, ctx: &mut EventCtx<'_>) {
        if std::mem::take(&mut self.dragging) {
            self.commit(ctx);
        }
    }

    fn key_up(&mut self, ctx: &mut EventCtx<'_>, _event: &KeyEvent) {
        if !self.dragging {
            self.commit(ctx);
        }
    }

    /// O foco saiu com a tecla ainda apertada: o soltar dela não chega mais aqui.
    fn focus_exit(&mut self, ctx: &mut EventCtx<'_>) {
        if !self.dragging {
            self.commit(ctx);
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let step = self.step_size();
        let v = match event.key {
            Key::Right | Key::Up => self.current() + step,
            Key::Left | Key::Down => self.current() - step,
            Key::PageUp => self.current() + step * 10.0,
            Key::PageDown => self.current() - step * 10.0,
            Key::Home => self.min,
            Key::End => self.max,
            _ => return,
        };
        self.set(ctx, v);
        ctx.set_handled();
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        // Sem o foco a roda rola a tela; a roda de lado não mexe no valor.
        if event.touch || !self.base.state().focused || event.delta.y == 0.0 || event.delta.x.abs() > event.delta.y.abs() {
            return;
        }
        let v = self.current() + if event.delta.y > 0.0 { self.step_size() } else { -self.step_size() };
        self.set(ctx, v);
        // A roda não tem um soltar: cada dente já é um gesto inteiro.
        if !self.dragging {
            self.commit(ctx);
        }
        ctx.set_handled();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let s = ctx.style;
        let (a, b) = self.track();
        let f = self.fraction();
        let thumb = PointF::new(a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f);
        // O Metro não arredonda o trilho.
        let (thick, side) = crate::looks::slider_metrics(ctx.look());
        let thick = if self.track_size > 0.0 { self.track_size } else { thick };
        let side = if self.thumb_size > 0.0 { self.thumb_size } else { side };
        let rail_radius = if ctx.look() == aylis_core::Look::WinPhone { 0.0 } else { thick / 2.0 };
        // O `input[type=range]` da web: o trilho vai de ponta a ponta (o polegar anda por dentro).
        let bounds = self.base.bounds();
        let rail = match (self.vertical, self.solid_thumb) {
            (true, true) => RectF::new(a.x - thick / 2.0, 0.0, thick, bounds.height),
            (true, false) => RectF::new(a.x - thick / 2.0, b.y, thick, a.y - b.y),
            (false, true) => RectF::new(0.0, a.y - thick / 2.0, bounds.width, thick),
            (false, false) => RectF::new(a.x, a.y - thick / 2.0, b.x - a.x, thick),
        };
        canvas.fill_rect(rail, rail_radius, &Brush::Solid(s.fill));
        let done = if self.vertical {
            RectF::new(rail.x, thumb.y, thick, rail.bottom() - thumb.y)
        } else {
            RectF::new(rail.x, rail.y, thumb.x - rail.x, thick)
        };
        let primary = ctx.theme.color("primary");
        canvas.fill_rect(done, rail_radius, &Brush::Solid(primary));
        let span = self.max - self.min;
        let over = self.limit > 0.0 && span.abs() > f64::EPSILON && self.current() > self.limit;
        if self.limit > 0.0 && span.abs() > f64::EPSILON {
            // A parte acima do limite, na cor de perigo, e a marca no limite.
            let lf = ((self.limit - self.min) / span).clamp(0.0, 1.0) as f32;
            let at = PointF::new(a.x + (b.x - a.x) * lf, a.y + (b.y - a.y) * lf);
            let danger = ctx.theme.color("danger");
            if over {
                let part = if self.vertical {
                    RectF::new(rail.x, thumb.y, thick, at.y - thumb.y)
                } else {
                    RectF::new(at.x, rail.y, thumb.x - at.x, thick)
                };
                canvas.fill_rect(part, 0.0, &Brush::Solid(danger));
            }
            let mark = if self.vertical {
                RectF::new(at.x - thick, at.y, thick * 2.0, 1.0)
            } else {
                RectF::new(at.x, at.y - thick, 1.0, thick * 2.0)
            };
            canvas.fill_rect(mark, 0.0, &Brush::Solid(ctx.theme.color("text").with_opacity(0.45)));
        }
        if self.solid_thumb {
            let knob = RectF::new(thumb.x - side / 2.0, thumb.y - side / 2.0, side, side);
            let color = if over { ctx.theme.color("danger") } else { primary };
            canvas.fill_ellipse(knob, &Brush::Solid(color));
        } else {
            crate::looks::paint_thumb(canvas, ctx, thumb, side, self.vertical);
        }
    }
}

/// `v` no passo `step` mais perto, contado a partir de `origin`, sem a sujeira do ponto
/// flutuante: com passo 0,1, três passos dão 0,3 e não 0,30000000000000004. Arredonda nas casas
/// do passo e da origem (até 12).
pub(crate) fn snap_to_step(v: f64, origin: f64, step: f64) -> f64 {
    let raw = origin + ((v - origin) / step).round() * step;
    let exact = |x: f64, f: f64| ((x * f).round() - x * f).abs() < 1e-6;
    match (0..=12).map(|d| 10f64.powi(d)).find(|&f| exact(step, f) && exact(origin, f)) {
        Some(f) => (raw * f).round() / f,
        None => raw,
    }
}
