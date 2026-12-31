//! Componentes no estilo do Quasar (quasar.dev) que o aylis ainda não tinha: o cartão
//! (`QCard`), o botão giratório (`QKnob`), o carregando por cima (`QInnerLoading`), a
//! tabela simples (`QMarkupTable`), o item deslizante (`QSlideItem`), o fundo com
//! paralaxe (`QParallax`), o envio de arquivos (`QUploader`), a edição no lugar
//! (`QPopupEdit`), o grupo de opções (`QOptionGroup`), a barra de carregamento do topo
//! (`QAjaxBar`) e o balão de conversa (`QChatMessage`, aqui `ChatBubble`). Os estilos de
//! spinner do Quasar (`QSpinnerDots`, `QSpinnerBars`...) são o `kind` do
//! [`ActivityIndicator`](crate::ActivityIndicator) e do `InnerLoading`.
//!
//! As cores vêm do tema (`primary`, `surface`, `text_muted`...); com o tema "Quasar 2", são
//! as da marca do Quasar.

use std::cell::{Cell, RefCell};

use aylis_core::{
    Brush, Canvas, Color, Component, ComponentId, ControlBase, CursorShape, EventArgs, EventCtx, FontWeight, Image, Key, KeyEvent,
    PaintCtx, Path, PointF, PointerButton, PointerEvent, PropEnum, PropValue, RectF, Stroke, TextAlign, Trimming, WheelEvent,
    properties,
};

use crate::basic::Panel;
use crate::leaf_control;

fn split(items: &[String]) -> Vec<&str> {
    items.iter().map(String::as_str).collect()
}

/// O texto em negrito (ou não) num retângulo.
fn text(canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, s: &str, rect: RectF, size: f32, color: Color, align: TextAlign, bold: bool) {
    let mut style = ctx.text_style();
    style.font = ctx.font(size);
    if bold {
        style.font.weight = FontWeight::SemiBold;
    }
    style.color = color;
    style.h_align = align;
    style.v_align = TextAlign::Center;
    style.trimming = Trimming::Character;
    canvas.draw_text(s, rect, &style);
}

/// Uma cor do tema, ou a outra se o tema não tiver.
fn token(ctx: &PaintCtx<'_>, name: &str, fallback: &str) -> Color {
    ctx.theme.colors.get(name).copied().unwrap_or_else(|| ctx.theme.color(fallback))
}

/// A cor de destaque: a própria do controle (`accent_color`) ou a `primary` do tema.
fn accent(ctx: &PaintCtx<'_>) -> Color {
    ctx.colors.accent.unwrap_or_else(|| ctx.theme.color("primary"))
}

// ===========================================================================
// Spinners
// ===========================================================================

/// Os desenhos de "carregando" do Quasar (`QSpinner`, `QSpinnerDots`, `QSpinnerBars`...).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpinnerKind {
    /// O anel que gira e "respira" (o `QSpinner` padrão).
    #[default]
    Ring,
    Dots,
    Bars,
    Audio,
    Ball,
    Oval,
    Puff,
    Grid,
    Ios,
    Pie,
    Tail,
    Hourglass,
    Rings,
    Orbit,
}

impl PropEnum for SpinnerKind {
    const NAMES: &'static [&'static str] =
        &["ring", "dots", "bars", "audio", "ball", "oval", "puff", "grid", "ios", "pie", "tail", "hourglass", "rings", "orbit"];
    fn from_index(index: usize) -> Option<Self> {
        use SpinnerKind::*;
        [Ring, Dots, Bars, Audio, Ball, Oval, Puff, Grid, Ios, Pie, Tail, Hourglass, Rings, Orbit].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Desenha o spinner `kind` centralizado em `rect`, no instante `t` (segundos).
pub fn paint_spinner(canvas: &mut dyn Canvas, rect: RectF, kind: SpinnerKind, color: Color, t: f32) {
    let side = rect.width.min(rect.height).max(4.0);
    let c = PointF::new(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
    let r = side / 2.0;
    let tau = std::f32::consts::TAU;
    let dot = |canvas: &mut dyn Canvas, p: PointF, radius: f32, opacity: f32| {
        canvas.fill_ellipse(RectF::new(p.x - radius, p.y - radius, radius * 2.0, radius * 2.0), &Brush::Solid(color.with_opacity(opacity)));
    };
    match kind {
        SpinnerKind::Ring => {
            let width = (side / 9.0).max(2.0);
            let rr = r - width / 2.0;
            canvas.stroke_ellipse(RectF::new(c.x - rr, c.y - rr, rr * 2.0, rr * 2.0), &Stroke::new(color.with_opacity(0.18), width));
            let mut arc = Path::new();
            arc.arc(c, rr, rr, (t * 360.0) % 360.0, 60.0 + 200.0 * (0.5 + 0.5 * (t * 2.6).sin()));
            canvas.stroke_path(&arc, &Stroke::new(color, width).round());
        }
        SpinnerKind::Dots => {
            // Três bolinhas que crescem uma depois da outra.
            for i in 0..3 {
                let phase = ((t * 2.0 - i as f32 * 0.18) * tau).sin() * 0.5 + 0.5;
                let x = c.x + (i as f32 - 1.0) * r * 0.66;
                dot(canvas, PointF::new(x, c.y), r * (0.12 + 0.12 * phase), 0.4 + 0.6 * phase);
            }
        }
        SpinnerKind::Bars => {
            // Barras verticais que sobem e descem em onda.
            let n = 5;
            let w = side / (n as f32 * 1.7);
            for i in 0..n {
                let phase = ((t * 1.6 - i as f32 * 0.12) * tau).sin() * 0.5 + 0.5;
                let h = side * (0.35 + 0.6 * phase);
                let x = c.x - side / 2.0 + i as f32 * (side / n as f32) + (side / n as f32 - w) / 2.0;
                canvas.fill_rect(RectF::new(x, c.y - h / 2.0, w, h), w / 3.0, &Brush::Solid(color));
            }
        }
        SpinnerKind::Audio => {
            // Barras do fundo, como um equalizador.
            let n = 4;
            let w = side / (n as f32 * 1.8);
            for i in 0..n {
                let phase = ((t * (1.1 + i as f32 * 0.37)) * tau).sin() * 0.5 + 0.5;
                let h = side * (0.25 + 0.7 * phase);
                let x = c.x - side / 2.0 + i as f32 * (side / n as f32) + (side / n as f32 - w) / 2.0;
                canvas.fill_rect(RectF::new(x, c.y + side / 2.0 - h, w, h), w / 3.0, &Brush::Solid(color));
            }
        }
        SpinnerKind::Ball => {
            // A bola que quica, com a sombra.
            let bounce = ((t * 1.8 * tau).sin()).abs();
            let y = c.y + r * 0.45 - bounce * r * 0.9;
            dot(canvas, PointF::new(c.x, c.y + r * 0.85), r * (0.3 - 0.12 * bounce), 0.18);
            dot(canvas, PointF::new(c.x, y), r * 0.28, 1.0);
        }
        SpinnerKind::Oval => {
            let width = (side / 10.0).max(2.0);
            let rr = r - width / 2.0;
            canvas.stroke_ellipse(RectF::new(c.x - rr, c.y - rr, rr * 2.0, rr * 2.0), &Stroke::new(color.with_opacity(0.25), width));
            let mut arc = Path::new();
            arc.arc(c, rr, rr, (t * 300.0) % 360.0, 90.0);
            canvas.stroke_path(&arc, &Stroke::new(color, width).round());
        }
        SpinnerKind::Puff => {
            // Anéis que nascem no centro e se apagam ao crescer.
            for i in 0..2 {
                let phase = (t * 0.8 + i as f32 * 0.5).fract();
                let rr = r * phase;
                canvas.stroke_ellipse(RectF::new(c.x - rr, c.y - rr, rr * 2.0, rr * 2.0), &Stroke::new(color.with_opacity(1.0 - phase), (side / 14.0).max(1.5)));
            }
        }
        SpinnerKind::Grid => {
            // Nove quadradinhos que piscam em diagonal.
            let cell = side / 3.0;
            for row in 0..3 {
                for col in 0..3 {
                    let phase = ((t * 1.4 - (row + col) as f32 * 0.12) * tau).sin() * 0.5 + 0.5;
                    let x = c.x - side / 2.0 + col as f32 * cell;
                    let y = c.y - side / 2.0 + row as f32 * cell;
                    let rr = cell * 0.32;
                    dot(canvas, PointF::new(x + cell / 2.0, y + cell / 2.0), rr, 0.25 + 0.75 * phase);
                }
            }
        }
        SpinnerKind::Ios => {
            // Os doze raios do iOS, um apagando atrás do outro.
            let head = ((t * 12.0) as usize) % 12;
            for i in 0..12 {
                let a = i as f32 / 12.0 * tau;
                let age = (head + 12 - i) % 12;
                let from = PointF::new(c.x + a.sin() * r * 0.45, c.y - a.cos() * r * 0.45);
                let to = PointF::new(c.x + a.sin() * r * 0.92, c.y - a.cos() * r * 0.92);
                canvas.draw_line(from, to, &Stroke::new(color.with_opacity(1.0 - age as f32 / 13.0), (side / 12.0).max(1.5)).round());
            }
        }
        SpinnerKind::Pie => {
            canvas.fill_ellipse(RectF::new(c.x - r, c.y - r, r * 2.0, r * 2.0), &Brush::Solid(color.with_opacity(0.2)));
            let mut slice = Path::new();
            slice.move_to(c.x, c.y);
            slice.arc(c, r, r, (t * 360.0) % 360.0 - 90.0, 90.0);
            slice.close();
            canvas.fill_path(&slice, &Brush::Solid(color));
        }
        SpinnerKind::Tail => {
            // O arco com rastro: segmentos cada vez mais claros atrás da ponta.
            let width = (side / 9.0).max(2.0);
            let rr = r - width / 2.0;
            let head = (t * 360.0) % 360.0;
            for i in 0..12 {
                let mut arc = Path::new();
                arc.arc(c, rr, rr, head - i as f32 * 18.0, 18.0);
                canvas.stroke_path(&arc, &Stroke::new(color.with_opacity(1.0 - i as f32 / 12.0), width));
            }
        }
        SpinnerKind::Hourglass => {
            // A ampulheta que vira a cada ciclo.
            let phase = (t * 0.6).fract();
            canvas.save();
            canvas.translate(c.x, c.y);
            canvas.rotate(if phase > 0.8 { (phase - 0.8) / 0.2 * 180.0 } else { 0.0 });
            let w = r * 0.8;
            let h = r * 0.95;
            let mut glass = Path::new();
            glass.polygon(&[PointF::new(-w, -h), PointF::new(w, -h), PointF::new(0.0, 0.0), PointF::new(w, h), PointF::new(-w, h), PointF::new(0.0, 0.0)], true);
            canvas.stroke_path(&glass, &Stroke::new(color, (side / 16.0).max(1.5)));
            let sand = (phase / 0.8).min(1.0);
            let mut top = Path::new();
            let tw = w * (1.0 - sand);
            top.polygon(&[PointF::new(-tw, -h * (1.0 - sand)), PointF::new(tw, -h * (1.0 - sand)), PointF::new(0.0, 0.0)], true);
            canvas.fill_path(&top, &Brush::Solid(color));
            let mut bottom = Path::new();
            let bw = w * sand;
            bottom.polygon(&[PointF::new(-bw, h), PointF::new(bw, h), PointF::new(0.0, h * (1.0 - sand))], true);
            canvas.fill_path(&bottom, &Brush::Solid(color));
            canvas.restore();
        }
        SpinnerKind::Rings => {
            // Dois arcos girando em sentidos contrários.
            let width = (side / 12.0).max(1.5);
            for (i, (rr, speed)) in [(r - width, 300.0), (r * 0.55, -420.0)].into_iter().enumerate() {
                let mut arc = Path::new();
                arc.arc(c, rr, rr, (t * speed) % 360.0, 220.0 - i as f32 * 40.0);
                canvas.stroke_path(&arc, &Stroke::new(color, width).round());
            }
        }
        SpinnerKind::Orbit => {
            // Uma bolinha grande no centro e duas em órbita.
            dot(canvas, c, r * 0.2, 1.0);
            canvas.stroke_ellipse(RectF::new(c.x - r * 0.75, c.y - r * 0.75, r * 1.5, r * 1.5), &Stroke::new(color.with_opacity(0.2), 1.0));
            for (i, speed) in [1.0f32, 1.6].into_iter().enumerate() {
                let a = t * speed * tau + i as f32 * 2.0;
                let rr = r * (0.75 - i as f32 * 0.25);
                dot(canvas, PointF::new(c.x + a.cos() * rr, c.y + a.sin() * rr), r * 0.12, 0.9);
            }
        }
    }
}

// ===========================================================================
// Card
// ===========================================================================

/// O cartão (`QCard`): um painel com a cara de cartão do tema (fundo, borda fina, cantos e
/// sombra), que recebe outros componentes. As variantes `flat` (sem sombra) e `bordered` (só a
/// borda, sem sombra).
pub struct Card {
    pub base: Panel,
}

impl Default for Card {
    fn default() -> Self {
        let mut base = Panel::new(300.0, 200.0);
        if let Some(cb) = base.control_mut() {
            cb.set_padding(16.0);
        }
        Self { base }
    }
}

impl Component for Card {
    fn layout_hooks(&self) -> Option<&dyn aylis_core::LayoutHooks> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "Card"
    }

    fn inner(&self) -> Option<&dyn Component> {
        Some(&self.base)
    }

    fn inner_mut(&mut self) -> Option<&mut dyn Component> {
        Some(&mut self.base)
    }
}

// ===========================================================================
// Knob
// ===========================================================================

/// O botão giratório (`QKnob`): o valor de `min` a `max` num círculo, que se arrasta com o
/// mouse (ou o dedo), a roda e o teclado (setas, PgUp/PgDn de 10 em 10, Home/End). `thickness` é a grossura do arco (de 0 a 1 do
/// raio); `show_value` escreve o valor no meio, com `suffix` (`%`, `°C`).
pub struct Knob {
    pub base: ControlBase,
    /// O valor escolhido, entre `min` e `max`.
    pub value: f32,
    /// O valor do começo do arco.
    pub min: f32,
    /// O valor do fim do arco.
    pub max: f32,
    /// O passo do valor ao arrastar, na roda e nas setas (0: de 1 em 1).
    pub step: f32,
    /// A grossura do arco, de 0 a 1 do raio.
    pub thickness: f32,
    /// Escreve o valor no meio do círculo.
    pub show_value: bool,
    /// O texto depois do valor escrito no meio (`%`, `°C`).
    pub suffix: String,
    /// Só mostra: o mouse, a roda e as setas não mudam o valor.
    pub read_only: bool,
    dragging: Cell<bool>,
}

impl Default for Knob {
    fn default() -> Self {
        let mut base = ControlBase::new(96.0, 96.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self { base, value: 40.0, min: 0.0, max: 100.0, step: 1.0, thickness: 0.22, show_value: true, suffix: String::new(), read_only: false, dragging: Cell::new(false) }
    }
}

impl Knob {
    fn face(&self) -> (PointF, f32) {
        let b = self.base.bounds();
        (PointF::new(b.width / 2.0, b.height / 2.0), (b.width.min(b.height) / 2.0 - 2.0).max(4.0))
    }

    /// O valor lido e pintado: entre `min` e `max` (grava-se o pedido, como no TrackBar).
    fn current(&self) -> f32 {
        aylis_core::clamp_f32(self.value, self.min, self.max)
    }

    fn fraction(&self) -> f32 {
        if self.max > self.min { aylis_core::clamp_f32((self.current() - self.min) / (self.max - self.min), 0.0, 1.0) } else { 0.0 }
    }

    fn set(&mut self, ctx: &mut EventCtx<'_>, value: f32) {
        let step = if self.step > 0.0 { self.step } else { 1.0 };
        self.put(ctx, aylis_core::clamp_f32(((value - self.min) / step).round() * step + self.min, self.min, self.max));
    }

    /// Grava o valor já acertado e dispara o `on_change`, se ele mudou.
    fn put(&mut self, ctx: &mut EventCtx<'_>, v: f32) {
        if v != self.value {
            self.value = v;
            ctx.fire("on_change", EventArgs::Value(PropValue::Float(v as f64)));
        }
        ctx.repaint();
    }

    /// `first`: o aperto, que pula para onde tocou. Arrastando, passar pelo topo não pula do
    /// fim ao começo (nem do começo ao fim): o valor para na ponta, como num botão de mixer.
    fn drag_to(&mut self, ctx: &mut EventCtx<'_>, p: PointF, first: bool) {
        let (c, _) = self.face();
        // 0 em cima, crescendo no sentido horário, como o QKnob.
        let mut a = (p.x - c.x).atan2(-(p.y - c.y)).to_degrees();
        if a < 0.0 {
            a += 360.0;
        }
        let mut target = self.min + a / 360.0 * (self.max - self.min);
        let current = self.current();
        if !first && (target - current).abs() > (self.max - self.min).abs() / 2.0 {
            target = if current > (self.min + self.max) / 2.0 { self.max } else { self.min };
        }
        self.set(ctx, target);
    }
}

/// As casas decimais que o passo pede (0,25: duas; 0,5: uma; 1: nenhuma), até quatro.
fn step_decimals(step: f32) -> usize {
    (0..=4).find(|&d| {
        let k = 10f32.powi(d as i32);
        ((step * k).round() - step * k).abs() < 1e-3
    })
    .unwrap_or(4)
}

impl Component for Knob {
    // O valor só muda a pintura: não refaz o layout da tela.
    fn paint_only_property(&self, name: &str) -> bool {
        matches!(name, "value")
    }

    leaf_control!("Knob");

    properties! {
        value: f32 [between(min, max)] => "Data",
        min: f32 => "Data",
        max: f32 => "Data",
        step: f32 [min(0.0)] => "Data",
        thickness: f32 [min(0.0), max(1.0)] => "Appearance",
        show_value: bool => "Appearance",
        suffix: String => "Appearance",
        read_only: bool => "Behavior";
        events: on_change: f64
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.read_only || event.button != PointerButton::Primary {
            return;
        }
        self.dragging.set(true);
        self.drag_to(ctx, event.position, true);
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.dragging.get() {
            self.drag_to(ctx, event.position, false);
        }
    }

    /// Cancelado o toque (a janela perdeu o foco): o giro termina onde está.
    fn pointer_cancel(&mut self, _ctx: &mut EventCtx<'_>) {
        self.dragging.set(false);
    }

    fn pointer_up(&mut self, _ctx: &mut EventCtx<'_>, _event: &PointerEvent) {
        self.dragging.set(false);
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        // Como o TrackBar: o dedo rolando a página e a roda sem foco passam para os pais (a
        // página rola); a roda só na horizontal não gira.
        if self.read_only || event.touch || !self.base.state().focused || event.delta.y == 0.0 {
            return;
        }
        let step = if self.step > 0.0 { self.step } else { 1.0 };
        self.set(ctx, self.current() + event.delta.y.signum() * step);
        ctx.set_handled();
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if self.read_only {
            return;
        }
        let step = if self.step > 0.0 { self.step } else { 1.0 };
        let v = match event.key {
            Key::Right | Key::Up => self.current() + step,
            Key::Left | Key::Down => self.current() - step,
            Key::PageUp => self.current() + step * 10.0,
            Key::PageDown => self.current() - step * 10.0,
            // As pontas do arco, mesmo fora do passo, como no TrackBar.
            Key::Home | Key::End => {
                let (lo, hi) = (self.min.min(self.max), self.min.max(self.max));
                self.put(ctx, if event.key == Key::Home { lo } else { hi });
                ctx.set_handled();
                return;
            }
            _ => return,
        };
        self.set(ctx, v);
        ctx.set_handled();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let (c, r) = self.face();
        let width = (r * self.thickness.clamp(0.05, 1.0)).max(2.0);
        let rr = r - width / 2.0;
        let color = accent(ctx);
        canvas.stroke_ellipse(RectF::new(c.x - rr, c.y - rr, rr * 2.0, rr * 2.0), &Stroke::new(token(ctx, "track", "border"), width));
        let sweep = self.fraction() * 360.0;
        if sweep > 0.0 {
            let mut arc = Path::new();
            arc.arc(c, rr, rr, -90.0, sweep);
            canvas.stroke_path(&arc, &Stroke::new(color, width));
        }
        if self.show_value && r >= 18.0 {
            let shown = format!("{:.*}{}", step_decimals(self.step), self.current(), self.suffix);
            text(canvas, ctx, &shown, RectF::new(c.x - r, c.y - r * 0.4, r * 2.0, r * 0.8), (r * 0.36).clamp(10.0, 28.0), ctx.colors.text.unwrap_or(color), TextAlign::Center, true);
        }
        if self.base.state().focused {
            canvas.stroke_ellipse(RectF::new(c.x - r - 2.0, c.y - r - 2.0, r * 2.0 + 4.0, r * 2.0 + 4.0), &Stroke::new(color.with_opacity(0.4), 2.0));
        }
    }
}

// ===========================================================================
// InnerLoading
// ===========================================================================

/// O carregando por cima (`QInnerLoading`): cobre o contêiner onde está (ocupa a área
/// toda) com um véu e um spinner enquanto `showing`; bloqueia os cliques embaixo. Escondido,
/// não aparece nem atrapalha, e é como nasce: ligue o `showing` ao começar a carregar.
pub struct InnerLoading {
    pub base: ControlBase,
    /// Mostra o véu e o spinner e bloqueia os cliques; desligado, some e deixa os cliques passarem.
    pub showing: bool,
    /// O desenho do spinner (anel, pontos, barras...).
    pub kind: SpinnerKind,
    /// O texto embaixo do spinner (`Carregando...`); vazio: só o spinner.
    pub label: String,
    /// O tamanho do spinner.
    pub size: f32,
    /// A opacidade do véu (0 = só o spinner).
    pub dim: f32,
}

impl Default for InnerLoading {
    fn default() -> Self {
        let mut base = ControlBase::new(200.0, 120.0);
        base.set_align(aylis_core::Align::Client);
        base.set_hit_test(false);
        Self { base, showing: false, kind: SpinnerKind::Ring, label: String::new(), size: 42.0, dim: 0.6 }
    }
}

impl aylis_core::PlatformHooks for InnerLoading {
    fn drawn_areas(&self, _size: aylis_core::SizeF) -> Option<Vec<RectF>> {
        (!self.showing).then(Vec::new)
    }
}

impl Component for InnerLoading {
    fn platform_hooks(&self) -> Option<&dyn aylis_core::PlatformHooks> {
        Some(self)
    }

    fn platform_hooks_mut(&mut self) -> Option<&mut dyn aylis_core::PlatformHooks> {
        Some(self)
    }

    leaf_control!("InnerLoading");

    fn transparent_background(&self) -> bool {
        true
    }

    properties! {
        showing: bool => "Behavior",
        kind: SpinnerKind => "Appearance",
        label: String => "Appearance",
        size: f32 => "Appearance",
        dim: f32 => "Appearance",
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if name == "showing" {
            // Escondido, os cliques passam para o que está embaixo.
            self.base.set_hit_test(self.showing);
            ctx.repaint();
        }
    }

    fn contains_point(&self, _local: PointF, _size: aylis_core::SizeF) -> bool {
        self.showing
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        if !self.showing {
            if ctx.design {
                canvas.stroke_rect(ctx.rect.deflate(aylis_core::Bounds::all(1.0)), 4.0, &Stroke::new(ctx.theme.color("border"), 1.0));
            }
            return;
        }
        let veil = ctx.colors.fill.unwrap_or_else(|| ctx.theme.color("surface"));
        canvas.fill_rect(ctx.rect, ctx.style.radius, &Brush::Solid(veil.with_opacity(self.dim.clamp(0.0, 1.0))));
        let side = self.size.min(ctx.rect.width).min(ctx.rect.height).max(8.0);
        let label_h = if self.label.is_empty() { 0.0 } else { 24.0 };
        let top = ctx.rect.y + (ctx.rect.height - side - label_h) / 2.0;
        let spot = RectF::new(ctx.rect.x + (ctx.rect.width - side) / 2.0, top, side, side);
        paint_spinner(canvas, spot, self.kind, accent(ctx), ctx.time as f32);
        if !self.label.is_empty() {
            text(canvas, ctx, &self.label, RectF::new(ctx.rect.x, spot.bottom() + 4.0, ctx.rect.width, 20.0), 13.0, ctx.theme.color("text_muted"), TextAlign::Center, false);
        }
        ctx.request_frame();
    }
}

// ===========================================================================
// MarkupTable
// ===========================================================================

/// As linhas de separação da tabela (o `separator` do `QMarkupTable`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TableSeparator {
    #[default]
    Horizontal,
    Vertical,
    Cell,
    None,
}

impl PropEnum for TableSeparator {
    const NAMES: &'static [&'static str] = &["horizontal", "vertical", "cell", "none"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Horizontal, Self::Vertical, Self::Cell, Self::None].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// A tabela simples (`QMarkupTable`): `columns` com os títulos (`Nome;Idade;Cidade`) e
/// `rows` com as linhas, o registro [`MARKUP_TABLE_ROW`] (`[{"cells": ["Café", "2", "12,50"]}]`).
/// Os números ficam à direita. `dense` aperta as linhas, `striped` alterna o fundo e `separator` escolhe
/// as linhas de separação. Para dados de banco, use o `DataGrid`.
pub struct MarkupTable {
    pub base: ControlBase,
    /// Os títulos das colunas (`["Nome", "Idade", "Cidade"]`).
    pub columns: Vec<String>,
    /// As linhas da tabela, em JSON: `[{"cells": ["Café", "2", "12,50"]}]`.
    pub rows: String,
    /// Linhas mais baixas (28 pontos em vez de 44).
    pub dense: bool,
    /// Alterna o fundo das linhas (zebrado).
    pub striped: bool,
    /// As linhas de separação: horizontais, verticais, em volta de cada célula ou nenhuma.
    pub separator: TableSeparator,
    /// As células lidas do `rows` (refeitas só quando ele muda).
    cells: Vec<Vec<String>>,
    /// Por que o `rows` não foi lido (vazio: foi).
    problem: String,
}

/// Uma linha do `MarkupTable`: as células, na ordem das colunas.
pub const MARKUP_TABLE_ROW: aylis_core::RecordInfo = aylis_core::RecordInfo { name: "MarkupTableRow", fields: &[("cells", aylis_core::PropKind::List)] };

/// Uma linha no JSON do `rows` (o [`MARKUP_TABLE_ROW`]).
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct MarkupTableRowRecord {
    /// O número sem aspas (`["Café", 2]`) também vale.
    cells: Vec<serde_json::Value>,
}

impl Default for MarkupTable {
    fn default() -> Self {
        let mut t = Self {
            base: ControlBase::new(420.0, 200.0),
            columns: aylis_core::texts(["Produto", "Qtde", "Preço"]),
            rows: r#"[{"cells":["Café","2","12,50"]},{"cells":["Pão de queijo","6","18,00"]},{"cells":["Suco","1","8,90"]}]"#.into(),
            dense: false,
            striped: false,
            separator: TableSeparator::Horizontal,
            cells: Vec::new(),
            problem: String::new(),
        };
        t.sync("rows");
        t
    }
}

impl MarkupTable {
    fn cells(&self) -> &[Vec<String>] {
        &self.cells
    }

    fn sync(&mut self, name: &str) {
        if name == "rows" {
            let text = self.rows.trim();
            let rows = if text.is_empty() { Ok(Vec::new()) } else { serde_json::from_str::<Vec<MarkupTableRowRecord>>(text) };
            self.problem = rows.as_ref().err().map(|e| e.to_string()).unwrap_or_default();
            let cell = |c: serde_json::Value| match c {
                serde_json::Value::String(s) => s.trim().to_string(),
                serde_json::Value::Null => String::new(),
                other => other.to_string(),
            };
            self.cells = rows.unwrap_or_default().into_iter().map(|r| r.cells.into_iter().map(cell).collect()).collect();
        }
    }
}

/// O texto é um número escrito para pessoas (`12,50`, `R$ 1.234,56`, `1,234.56`, `-3%`)? A versão
/// `1.2.3` e a data `12.10.2024` não: o separador que se repete é o de milhar, em grupos de três.
fn numeric(s: &str) -> bool {
    let t = s.trim().trim_start_matches(['R', '$', ' ', '-', '+']).trim_end_matches('%');
    if !t.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.') {
        return false;
    }
    let marks: Vec<char> = t.chars().filter(|c| !c.is_ascii_digit()).collect();
    let parts: Vec<&str> = t.split([',', '.']).collect();
    let (Some(last), Some(first)) = (parts.last().filter(|p| !p.is_empty()), parts.first()) else { return false };
    if marks.len() <= 1 {
        return true;
    }
    // O último separador diferente dos outros é o decimal; os outros, iguais, são os de milhar.
    let decimal = marks[marks.len() - 1] != marks[0];
    let groups = if decimal { &parts[1..parts.len() - 1] } else { &parts[1..] };
    let same = marks[..marks.len() - usize::from(decimal)].iter().all(|m| *m == marks[0]);
    same && !last.is_empty() && (1..=3).contains(&first.len()) && groups.iter().all(|g| g.len() == 3)
}

#[test]
fn versions_and_dates_are_not_numbers() {
    for yes in ["12", "1,5", "R$ 1.234,56", "1,234,567.8", "-3", "40%"] {
        assert!(numeric(yes), "{yes}");
    }
    for no in ["1.2.3", "31.12.2026", "12/10", "", "abc", "1."] {
        assert!(!numeric(no), "{no}");
    }
}

impl Component for MarkupTable {
    fn layout_hooks(&self) -> Option<&dyn aylis_core::LayoutHooks> {
        Some(self)
    }

    leaf_control!("MarkupTable");

    properties! {
        columns: Vec<String> => "Data",
        rows: String as RecordList(&MARKUP_TABLE_ROW) => "Data",
        dense: bool => "Appearance",
        striped: bool => "Appearance",
        separator: TableSeparator => "Appearance";
        on_set: sync
    }

    /// O `rows` que não se lê deixava a tabela vazia sem dizer nada: o aviso sai no app compilado
    /// para depurar (o que a IDE roda), e o designer o mostra na própria tabela.
    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if name == "rows" && !self.problem.is_empty() && !ctx.ui.design_mode() && cfg!(debug_assertions) {
            aylis_core::stderr_line!("aylis: aviso: MarkupTable {}: o rows não é uma lista de linhas ({})", ctx.ui.name(ctx.id).unwrap_or_default(), self.problem);
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let radius = ctx.style.radius.max(4.0);
        canvas.fill_rect(r, radius, &Brush::Solid(ctx.colors.fill.unwrap_or_else(|| ctx.theme.color("surface"))));
        canvas.stroke_rect(r, radius, &Stroke::new(ctx.theme.color("border"), 1.0));
        let head: Vec<&str> = split(&self.columns);
        let rows = self.cells();
        let n = head.len().max(rows.iter().map(Vec::len).max().unwrap_or(0)).max(1);
        let row_h = if self.dense { 28.0 } else { 44.0 };
        let col_w = r.width / n as f32;
        let line = Stroke::new(ctx.theme.color("border"), 1.0);
        let pad = if self.dense { 8.0 } else { 16.0 };
        canvas.save();
        canvas.clip_round_rect(r, radius);
        // O cabeçalho: menor e discreto, como no Quasar.
        for (i, h) in head.iter().enumerate() {
            let right = rows.iter().all(|row| row.get(i).is_none_or(|c| numeric(c))) && !rows.is_empty();
            let cell = RectF::new(r.x + i as f32 * col_w + pad, r.y, col_w - pad * 2.0, row_h);
            text(canvas, ctx, h, cell, 12.0, ctx.theme.color("text_muted"), if right { TextAlign::Trailing } else { TextAlign::Leading }, true);
        }
        let mut y = r.y + row_h;
        canvas.draw_line(PointF::new(r.x, y), PointF::new(r.right(), y), &line);
        if ctx.design && !self.problem.is_empty() {
            let at = RectF::new(r.x + pad, y, (r.width - pad * 2.0).max(0.0), row_h);
            let message = format!("{}: {}", aylis_core::messages::t("As linhas (rows) não são um JSON válido"), self.problem);
            text(canvas, ctx, &message, at, 12.0, ctx.theme.color("danger"), TextAlign::Leading, false);
        }
        for (k, row) in rows.iter().enumerate() {
            if y >= r.bottom() {
                break;
            }
            if self.striped && k % 2 == 1 {
                canvas.fill_rect(RectF::new(r.x, y, r.width, row_h), 0.0, &Brush::Solid(ctx.theme.color("hover_overlay")));
            }
            for i in 0..n {
                let value = row.get(i).map(String::as_str).unwrap_or("");
                let cell = RectF::new(r.x + i as f32 * col_w + pad, y, col_w - pad * 2.0, row_h);
                text(canvas, ctx, value, cell, 14.0, ctx.theme.color("text"), if numeric(value) { TextAlign::Trailing } else { TextAlign::Leading }, false);
            }
            y += row_h;
            if matches!(self.separator, TableSeparator::Horizontal | TableSeparator::Cell) && k + 1 < rows.len() {
                canvas.draw_line(PointF::new(r.x, y), PointF::new(r.right(), y), &line);
            }
        }
        if matches!(self.separator, TableSeparator::Vertical | TableSeparator::Cell) {
            for i in 1..n {
                let x = r.x + i as f32 * col_w;
                canvas.draw_line(PointF::new(x, r.y), PointF::new(x, y.min(r.bottom())), &line);
            }
        }
        canvas.restore();
    }
}

impl aylis_core::LayoutHooks for MarkupTable {
    fn auto_height(&self, _ui: &aylis_core::Ui, _id: ComponentId, _width: f32) -> Option<f32> {
        let row = if self.dense { 28.0 } else { 44.0 };
        Some(row * (self.cells().len() as f32 + 1.0) + 2.0)
    }
}

// ===========================================================================
// SlideItem
// ===========================================================================

/// O item que desliza (`QSlideItem`): uma linha de lista (`text`, `detail`, `icon`) que se
/// arrasta para os lados e mostra a ação de baixo (`left_text`/`left_icon` na cor
/// `left_color`, ao puxar para a direita; `right_*` ao puxar para a esquerda). Soltando
/// depois de um terço, dispara `on_left` ou `on_right` e volta.
///
/// Pelo teclado: → mostra a ação da esquerda e ←, a da direita; Enter confirma a que está à
/// mostra (sem nenhuma, é o clique na linha) e Esc desiste. O leitor de tela recebe as duas ações
/// como botões.
pub struct SlideItem {
    pub base: ControlBase,
    /// O texto principal da linha.
    pub text: String,
    /// A segunda linha, menor e apagada; vazio: só o `text`, centrado.
    pub detail: String,
    /// O ícone à esquerda da linha (vazio: sem ícone).
    pub icon: String,
    /// O texto da ação que aparece ao puxar para a direita.
    pub left_text: String,
    /// O ícone da ação da esquerda; com ele e o `left_text` vazios, não puxa para a direita.
    pub left_icon: String,
    /// O fundo da ação da esquerda; vazio: a cor de sucesso do tema.
    pub left_color: Option<Color>,
    /// O texto da ação que aparece ao puxar para a esquerda.
    pub right_text: String,
    /// O ícone da ação da direita; com ele e o `right_text` vazios, não puxa para a esquerda.
    pub right_icon: String,
    /// O fundo da ação da direita; vazio: a cor de perigo do tema.
    pub right_color: Option<Color>,
    /// Onde o arrasto começou (x) e o quanto andou.
    drag: Cell<Option<f32>>,
    offset: Cell<f32>,
    /// Voltando ao lugar: de onde e quando começou.
    back: Cell<Option<(f32, f64)>>,
    /// O dedo arrastando para os lados (o núcleo entrega o arrasto do toque como roda com
    /// `touch`, e o fim no `touch_end`).
    touching: Cell<bool>,
    /// A ação mostrada pelo teclado: 1 a da esquerda, -1 a da direita, 0 nenhuma.
    revealed: Cell<i8>,
}

impl Default for SlideItem {
    fn default() -> Self {
        let mut base = ControlBase::new(320.0, 56.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self {
            base,
            text: "Mensagem".into(),
            detail: "Arraste para os lados".into(),
            icon: String::new(),
            left_text: "Arquivar".into(),
            left_icon: "check".into(),
            left_color: None,
            right_text: "Excluir".into(),
            right_icon: "trash".into(),
            right_color: None,
            drag: Cell::new(None),
            offset: Cell::new(0.0),
            back: Cell::new(None),
            touching: Cell::new(false),
            revealed: Cell::new(0),
        }
    }
}

impl SlideItem {
    /// As ações que existem, na ordem em que o leitor de tela as recebe: o lado (1: esquerda), o
    /// texto (sem ele, o nome do ícone) e o evento.
    fn actions(&self) -> Vec<(i8, &str, &'static str)> {
        [(1, &self.left_text, &self.left_icon, "on_left"), (-1, &self.right_text, &self.right_icon, "on_right")]
            .into_iter()
            .filter(|(_, text, icon, _)| !text.is_empty() || !icon.is_empty())
            .map(|(side, text, icon, event)| (side, if text.is_empty() { icon.as_str() } else { text.as_str() }, event))
            .collect()
    }

    /// Mostra a ação do lado `side` sem o mouse (0: a linha volta ao lugar).
    fn reveal(&self, ctx: &mut EventCtx<'_>, side: i8) {
        self.revealed.set(side);
        if side == 0 {
            self.back.set(Some((self.offset.get(), -1.0)));
        } else {
            self.back.set(None);
            self.offset.set(self.limit(self.base.bounds().width * 0.4 * f32::from(side)));
        }
        ctx.repaint();
    }

    /// O deslocamento possível: sem ação de um lado, não puxa para ele; no máximo a largura.
    fn limit(&self, mut dx: f32) -> f32 {
        let w = self.base.bounds().width;
        if self.left_text.is_empty() && self.left_icon.is_empty() {
            dx = dx.min(0.0);
        }
        if self.right_text.is_empty() && self.right_icon.is_empty() {
            dx = dx.max(0.0);
        }
        dx.clamp(-w, w)
    }

    /// O fim do arrasto: passou de um terço, a ação; quase parado e `tap`, o clique. Depois,
    /// volta ao lugar, animado.
    fn release(&mut self, ctx: &mut EventCtx<'_>, tap: bool) {
        let w = self.base.bounds().width.max(1.0);
        let dx = self.offset.get();
        if dx.abs() < 4.0 {
            self.offset.set(0.0);
            if tap {
                ctx.fire("on_click", EventArgs::None);
            }
        } else if dx > w / 3.0 {
            ctx.fire("on_left", EventArgs::None);
        } else if dx < -w / 3.0 {
            ctx.fire("on_right", EventArgs::None);
        }
        self.back.set(Some((self.offset.get(), -1.0)));
        ctx.repaint();
    }
}

impl Component for SlideItem {
    leaf_control!("SlideItem");

    properties! {
        text: String => "Appearance",
        detail: String => "Appearance",
        icon: String => "Appearance",
        left_text: String => "Appearance",
        left_icon: String => "Appearance",
        left_color: Option<Color> => "Appearance",
        right_text: String => "Appearance",
        right_icon: String => "Appearance",
        right_color: Option<Color> => "Appearance";
        events: on_left: (), on_right: (), on_click: ()
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button == PointerButton::Primary {
            // A ação mostrada pelo teclado fecha: o clique na linha não a confirma.
            if self.revealed.replace(0) != 0 {
                self.offset.set(0.0);
            }
            self.drag.set(Some(event.position.x - self.offset.get()));
            self.back.set(None);
            ctx.repaint();
        }
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if let Some(start) = self.drag.get() {
            self.offset.set(self.limit(event.position.x - start));
            ctx.repaint();
        }
    }

    /// Cancelado o toque: a linha volta ao lugar, sem ação.
    fn pointer_cancel(&mut self, ctx: &mut EventCtx<'_>) {
        if self.drag.take().is_some() {
            self.back.set(Some((self.offset.get(), -1.0)));
            ctx.repaint();
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, _event: &PointerEvent) {
        if self.drag.take().is_some() {
            self.release(ctx, true);
        }
    }

    /// O `on_click` do mouse e do toque sai do `pointer_up` (só sem arrasto): o clique do
    /// núcleo, que viria também depois de um deslize, só vale pelo código (`ui.click`).
    fn click(&mut self, ctx: &mut EventCtx<'_>) {
        if ctx.ui.click_pointer().is_none() {
            ctx.fire("on_click", EventArgs::None);
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let has = |side: i8| self.actions().iter().any(|a| a.0 == side);
        match (event.key, self.revealed.get()) {
            // A seta para o outro lado primeiro fecha a que está à mostra.
            (Key::Right, -1) | (Key::Left, 1) | (Key::Escape, -1 | 1) => self.reveal(ctx, 0),
            (Key::Right, 0) if has(1) => self.reveal(ctx, 1),
            (Key::Left, 0) if has(-1) => self.reveal(ctx, -1),
            (Key::Enter, side) if !event.repeat => {
                if side != 0 {
                    self.reveal(ctx, 0);
                }
                ctx.fire(match side { 1 => "on_left", -1 => "on_right", _ => "on_click" }, EventArgs::None);
            }
            _ => return,
        }
        ctx.set_handled();
    }

    /// Sair da linha desiste da ação mostrada pelo teclado.
    fn focus_exit(&mut self, ctx: &mut EventCtx<'_>) {
        if self.revealed.get() != 0 {
            self.reveal(ctx, 0);
        }
    }

    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    /// O dedo: o núcleo entrega o arrasto como roda com `touch`. Para os lados, a linha segue
    /// o dedo; na vertical, não trata, e a lista em volta rola.
    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        if !event.touch {
            return;
        }
        let sideways = event.delta.x != 0.0 && event.delta.x.abs() > event.delta.y.abs() * 1.5;
        if !self.touching.get() && !sideways {
            return;
        }
        self.touching.set(true);
        self.revealed.set(0);
        self.drag.set(None);
        self.back.set(None);
        self.offset.set(self.limit(self.offset.get() + event.delta.x));
        ctx.repaint();
        ctx.set_handled();
    }

    fn touch_end(&mut self, ctx: &mut EventCtx<'_>) {
        let dragged = self.drag.take().is_some();
        if self.touching.replace(false) {
            self.release(ctx, false);
        } else if dragged && self.offset.get() != 0.0 {
            self.back.set(Some((self.offset.get(), -1.0)));
            ctx.repaint();
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        // A volta: 180 ms, desacelerando.
        if let Some((from, started)) = self.back.get() {
            let started = if started < 0.0 { ctx.time } else { started };
            let k = (((ctx.time - started) / 0.18) as f32).clamp(0.0, 1.0);
            let eased = 1.0 - (1.0 - k).powi(3);
            self.offset.set(from * (1.0 - eased));
            self.back.set(if k >= 1.0 { None } else { Some((from, started)) });
            ctx.request_frame();
        }
        let dx = self.offset.get();
        // A ação de baixo.
        if dx != 0.0 {
            let (label, icon, color, left) = if dx > 0.0 {
                (&self.left_text, &self.left_icon, self.left_color.unwrap_or_else(|| token(ctx, "positive", "success")), true)
            } else {
                (&self.right_text, &self.right_icon, self.right_color.unwrap_or_else(|| token(ctx, "negative", "danger")), false)
            };
            canvas.fill_rect(r, 0.0, &Brush::Solid(color));
            // O texto sobre a cor da ação: o `on_primary` do tema (branco nos temas do Aylis).
            let white = token(ctx, "on_primary", "background");
            let x = if left { r.x + 16.0 } else { r.right() - 16.0 - 20.0 };
            if !icon.is_empty() {
                ctx.draw_icon(canvas, icon, RectF::new(x, r.y + (r.height - 20.0) / 2.0, 20.0, 20.0), white);
            }
            let tx = if left { RectF::new(x + 28.0, r.y, r.width / 2.0, r.height) } else { RectF::new(r.right() - 44.0 - r.width / 2.0, r.y, r.width / 2.0, r.height) };
            text(canvas, ctx, label, tx, 14.0, white, if left { TextAlign::Leading } else { TextAlign::Trailing }, true);
        }
        // A linha, deslocada.
        let row = RectF::new(r.x + dx, r.y, r.width, r.height);
        canvas.fill_rect(row, 0.0, &Brush::Solid(ctx.colors.fill.unwrap_or_else(|| ctx.theme.color("surface"))));
        let mut x = row.x + 16.0;
        if !self.icon.is_empty() {
            ctx.draw_icon(canvas, &self.icon, RectF::new(x, row.y + (row.height - 22.0) / 2.0, 22.0, 22.0), ctx.theme.color("text_muted"));
            x += 38.0;
        }
        let w = (row.right() - x - 16.0).max(0.0);
        if self.detail.is_empty() {
            text(canvas, ctx, &self.text, RectF::new(x, row.y, w, row.height), 14.0, ctx.theme.color("text"), TextAlign::Leading, false);
        } else {
            text(canvas, ctx, &self.text, RectF::new(x, row.y + row.height * 0.14, w, row.height * 0.4), 14.0, ctx.theme.color("text"), TextAlign::Leading, false);
            text(canvas, ctx, &self.detail, RectF::new(x, row.y + row.height * 0.5, w, row.height * 0.36), 12.0, ctx.theme.color("text_muted"), TextAlign::Leading, false);
        }
        canvas.draw_line(PointF::new(r.x, r.bottom() - 0.5), PointF::new(r.right(), r.bottom() - 0.5), &Stroke::new(ctx.theme.color("border"), 1.0));
        if self.base.state().focused {
            canvas.stroke_rect(r.inflate(-1.0), 0.0, &Stroke::new(ctx.theme.color("focus_ring"), 2.0));
        }
    }
}

/// As ações escondidas embaixo da linha, como botões: quem não arrasta também chega a elas.
impl aylis_core::AccessibleItems for SlideItem {
    fn access_items(&self, _: &aylis_core::Ui, _: ComponentId) -> Vec<aylis_core::automation::AccessItem> {
        use aylis_core::automation::{AccessItem, ItemRole};
        self.actions().into_iter().map(|(_, name, _)| AccessItem::new(ItemRole::Button, name)).collect()
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: aylis_core::automation::ItemAction) -> bool {
        let Some(event) = self.actions().get(index).map(|a| a.2) else { return false };
        ctx.fire(event, EventArgs::None);
        true
    }
}

// ===========================================================================
// Parallax
// ===========================================================================

/// O fundo com paralaxe (`QParallax`): a imagem (`image`, um arquivo do app) anda mais
/// devagar que a página quando a tela rola (`speed` de 0 a 1), atrás dos componentes
/// colocados dentro dele (um título, um botão).
pub struct Parallax {
    pub base: ControlBase,
    /// A imagem do fundo (um arquivo do app); vazio: um degradê da cor de destaque.
    pub image: String,
    /// Quanto a imagem se desloca com a rolagem, de 0 (parada com o componente) a 1.
    pub speed: f32,
    loaded: RefCell<Option<(String, Option<Image>)>>,
}

impl Default for Parallax {
    fn default() -> Self {
        Self { base: ControlBase::new(480.0, 260.0), image: String::new(), speed: 0.5, loaded: RefCell::new(None) }
    }
}

impl Component for Parallax {
    fn layout_hooks(&self) -> Option<&dyn aylis_core::LayoutHooks> {
        Some(self)
    }

    // A imagem anda conforme o lugar na janela: a rolagem por cópia não serve.
    fn paints_by_position(&self) -> bool {
        true
    }

    leaf_control!("Parallax");

    properties! {
        image: String => "Appearance",
        speed: f32 => "Behavior",
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let image = {
            let mut loaded = self.loaded.borrow_mut();
            if loaded.as_ref().is_none_or(|(p, _)| *p != self.image) {
                let image = if self.image.is_empty() { None } else { ctx.resource_image(&self.image) };
                *loaded = Some((self.image.clone(), image));
            }
            loaded.as_ref().and_then(|(_, i)| i.clone())
        };
        canvas.save();
        canvas.clip_rect(r);
        // Onde o componente está na janela: no meio dela, a imagem fica centrada; acima ou
        // abaixo, ela se desloca na proporção da `speed`.
        let window = ctx.ui.absolute_rect(ctx.ui.root_of(ctx.id)).map_or(r.height, |w| w.height);
        let at = ctx.ui.absolute_rect(ctx.id).map_or(0.0, |a| a.y + a.height / 2.0);
        let shift = (at - window / 2.0) * self.speed.clamp(0.0, 1.0);
        let tall = r.height + window * self.speed.clamp(0.0, 1.0);
        match image.as_ref().and_then(|img| canvas.image_size(img).map(|s| (img, s))) {
            Some((img, size)) if size.width > 0.0 && size.height > 0.0 => {
                // Cobre a largura e a altura com folga para o deslocamento.
                let scale = (r.width / size.width).max(tall / size.height);
                let (w, h) = (size.width * scale, size.height * scale);
                let dest = RectF::new(r.x + (r.width - w) / 2.0, r.y + (r.height - h) / 2.0 - shift, w, h);
                canvas.draw_image(img, RectF::new(0.0, 0.0, size.width, size.height), dest, 1.0);
            }
            _ => {
                // Sem imagem: um degradê da cor primária, para ver o efeito no designer.
                let base = accent(ctx);
                let bands = 8;
                for i in 0..bands {
                    let y = r.y + i as f32 * r.height / bands as f32 - shift * 0.3;
                    canvas.fill_rect(RectF::new(r.x, y, r.width, r.height / bands as f32 + 1.0), 0.0, &Brush::Solid(base.with_opacity(0.35 + 0.08 * i as f32)));
                }
            }
        }
        canvas.restore();
    }
}

// ===========================================================================
// Uploader
// ===========================================================================

/// O envio de arquivos (`QUploader`): o cabeçalho com o título, o "+" (escolher, ou soltar
/// arquivos em cima) e o "enviar"; embaixo, os arquivos com o tamanho e a barra de
/// progresso. O envio é do app: `on_upload` traz os arquivos (`;`) e o app vai pondo o
/// andamento em `progress` (uma fração de 0 a 1 por arquivo, `0.5;1`). Tirar um arquivo (no x
/// dele ou no de limpar tudo) dispara o `on_remove` com o caminho, antes do `on_change`: o app
/// apaga o que já tinha enviado.
pub struct Uploader {
    pub base: ControlBase,
    /// O título do cabeçalho.
    pub title: String,
    /// Os caminhos dos arquivos escolhidos (vazio: nenhum).
    pub files: Vec<String>,
    /// O andamento de cada arquivo, de 0 a 1, separados por `;` na ordem dos `files` (`0.5;1`).
    pub progress: String,
    /// Os tipos aceitos no "+", como no diálogo de abrir (`Imagens|*.png;*.jpg`); vazio: todos.
    pub filter: String,
    /// Deixa escolher vários arquivos de uma vez.
    pub multiple: bool,
    /// Envia assim que os arquivos são escolhidos (no "+" ou soltos em cima); o `files`
    /// gravado pelo código não envia.
    pub auto_upload: bool,
    zones: RefCell<UploaderZones>,
    /// O tamanho de cada arquivo, lido do disco uma vez (a pintura não consulta o disco).
    sizes: RefCell<std::collections::HashMap<String, Option<u64>>>,
    /// Quanto a lista de arquivos rolou (pontos).
    scroll: Cell<f32>,
    /// Onde o botão foi apertado: só age se soltar na mesma zona.
    pressed: Cell<Option<UploaderZone>>,
}

#[derive(Default)]
struct UploaderZones {
    add: RectF,
    send: RectF,
    clear: RectF,
    /// O botão de remover de cada arquivo visível: (o índice, o retângulo).
    remove: Vec<(usize, RectF)>,
    /// A área da lista (onde a roda rola) e o quanto ela pode rolar.
    list: RectF,
    max_scroll: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum UploaderZone {
    Add,
    Send,
    Clear,
    Remove(usize),
}

impl Default for Uploader {
    fn default() -> Self {
        let mut base = ControlBase::new(320.0, 220.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self {
            base,
            title: "Enviar arquivos".into(),
            files: Vec::new(),
            progress: String::new(),
            filter: String::new(),
            multiple: true,
            auto_upload: false,
            zones: RefCell::new(UploaderZones::default()),
            sizes: RefCell::new(std::collections::HashMap::new()),
            scroll: Cell::new(0.0),
            pressed: Cell::new(None),
        }
    }
}

impl Uploader {
    fn send(&self, ctx: &mut EventCtx<'_>) {
        if !self.files.is_empty() {
            ctx.fire("on_upload", EventArgs::List(self.files.clone()));
        }
    }

    /// O "+": o diálogo de abrir; com `auto_upload`, envia o que foi escolhido.
    fn choose(&self, ctx: &mut EventCtx<'_>) {
        let (id, filter, multiple) = (ctx.id, self.filter.clone(), self.multiple);
        ctx.ui.poster().post(move |ui| {
            crate::files::choose_then(ui, id, &filter, multiple, multiple, |ui, id| {
                let files = ui.get::<Uploader>(id).filter(|u| u.auto_upload && !u.files.is_empty()).map(|u| u.files.clone());
                if let Some(files) = files {
                    ui.fire(id, "on_upload", &EventArgs::List(files));
                }
            })
        });
    }

    /// O tamanho do arquivo (lido do disco na primeira vez; sem disco, como na web, nenhum).
    fn size_of(&self, path: &str) -> Option<u64> {
        *self.sizes.borrow_mut().entry(path.to_string()).or_insert_with(|| std::fs::metadata(path).ok().map(|m| m.len()))
    }

    fn zone_at(&self, p: PointF) -> Option<UploaderZone> {
        let z = self.zones.borrow();
        if z.add.inflate(4.0).contains(p) {
            Some(UploaderZone::Add)
        } else if z.send.inflate(4.0).contains(p) {
            Some(UploaderZone::Send)
        } else if z.clear.inflate(4.0).contains(p) {
            Some(UploaderZone::Clear)
        } else {
            z.remove.iter().find(|(_, r)| r.inflate(4.0).contains(p)).map(|(i, _)| UploaderZone::Remove(*i))
        }
    }

    fn clear(&mut self, ctx: &mut EventCtx<'_>) {
        let removed = std::mem::take(&mut self.files);
        self.progress.clear();
        self.scroll.set(0.0);
        for path in removed {
            ctx.fire("on_remove", EventArgs::Text(path));
        }
        ctx.fire("on_change", EventArgs::Text(String::new()));
    }
}

impl Component for Uploader {
    // O `on_change` do valor mudado pelo código leva o mesmo que o do usuário.
    fn change_args(&self, _name: &str, _value: &aylis_core::PropValue) -> Option<EventArgs> {
        Some(EventArgs::List(self.files.clone()))
    }

    leaf_control!("Uploader");

    properties! {
        title: String => "Appearance",
        files: Vec<String> => "Data",
        progress: String as NumberList => "Data",
        filter: String => "Behavior",
        multiple: bool => "Behavior",
        auto_upload: bool => "Behavior";
        events: on_change: Vec<String>, on_upload: Vec<String>, on_remove: String
    }

    fn pointer_down(&mut self, _ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button == PointerButton::Primary {
            self.pressed.set(self.zone_at(event.position));
        }
    }

    fn pointer_cancel(&mut self, _ctx: &mut EventCtx<'_>) {
        self.pressed.set(None);
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button != PointerButton::Primary {
            return;
        }
        // Apertar num botão e soltar noutro lugar não faz nada.
        let pressed = self.pressed.take();
        let zone = self.zone_at(event.position).filter(|z| pressed == Some(*z));
        if zone == Some(UploaderZone::Add) {
            self.choose(ctx);
        } else if zone == Some(UploaderZone::Send) {
            self.send(ctx);
        } else if zone == Some(UploaderZone::Clear) {
            self.clear(ctx);
        } else if let Some(UploaderZone::Remove(i)) = zone {
            if i < self.files.len() {
                let removed = self.files.remove(i);
                let mut progress: Vec<&str> = self.progress.split(';').collect();
                if i < progress.len() {
                    progress.remove(i);
                }
                self.progress = progress.join(";");
                ctx.fire("on_remove", EventArgs::Text(removed));
                ctx.fire("on_change", EventArgs::List(self.files.clone()));
            }
        }
        ctx.repaint();
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        // Os tamanhos guardados só dos arquivos que ficaram; a rolagem dentro da lista nova.
        if name == "files" {
            let files: Vec<&str> = split(&self.files);
            self.sizes.borrow_mut().retain(|k, _| files.contains(&k.as_str()));
            ctx.repaint();
        }
    }

    /// A roda sobre a lista rola os arquivos que não cabem.
    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        let (list, max) = {
            let z = self.zones.borrow();
            (z.list, z.max_scroll)
        };
        if !list.contains(event.position) || max <= 0.0 {
            return;
        }
        let target = (self.scroll.get() - event.delta.y).clamp(0.0, max);
        if (target - self.scroll.get()).abs() < 0.01 {
            return; // no limite: a página em volta rola
        }
        self.scroll.set(target);
        ctx.repaint();
        ctx.set_handled();
    }

    /// O teclado: Enter ou Espaço abrem o "+"; Ctrl+Enter envia.
    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        match event.key {
            Key::Enter if event.modifiers.ctrl => self.send(ctx),
            Key::Enter | Key::Space => self.choose(ctx),
            _ => return,
        }
        ctx.set_handled();
    }

    fn platform_hooks(&self) -> Option<&dyn aylis_core::PlatformHooks> {
        Some(self)
    }

    fn platform_hooks_mut(&mut self) -> Option<&mut dyn aylis_core::PlatformHooks> {
        Some(self)
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let radius = ctx.style.radius.max(4.0);
        let color = accent(ctx);
        let on = token(ctx, "on_primary", "background");
        canvas.fill_rect(r, radius, &Brush::Solid(ctx.theme.color("surface")));
        canvas.stroke_rect(r, radius, &Stroke::new(ctx.theme.color("border"), 1.0));
        // O cabeçalho na cor primária.
        let head = RectF::new(r.x, r.y, r.width, 56.0_f32.min(r.height));
        canvas.save();
        canvas.clip_round_rect(r, radius);
        canvas.fill_rect(head, 0.0, &Brush::Solid(color));
        canvas.restore();
        let files: Vec<&str> = split(&self.files);
        let progress: Vec<f32> = self.progress.split(';').map(|p| p.trim().replace(',', ".").parse::<f32>().unwrap_or(0.0)).collect();
        let done = files.iter().enumerate().filter(|(i, _)| progress.get(*i).is_some_and(|p| *p >= 1.0)).count();
        let total: u64 = files.iter().filter_map(|f| self.size_of(f)).sum();
        text(canvas, ctx, &self.title, RectF::new(head.x + 14.0, head.y + 6.0, head.width - 140.0, 24.0), 14.0, on, TextAlign::Leading, true);
        let summary = if files.is_empty() { aylis_core::messages::t("Nenhum arquivo") } else { format!("{done}/{} · {}", files.len(), file_size_bytes(total)) };
        text(canvas, ctx, &summary, RectF::new(head.x + 14.0, head.y + 28.0, head.width - 140.0, 20.0), 12.0, on.with_opacity(0.8), TextAlign::Leading, false);
        let button = |i: usize| RectF::new(head.right() - 40.0 * (i as f32 + 1.0), head.y + (head.height - 32.0) / 2.0, 32.0, 32.0);
        let (clear, send, add) = (button(2), button(1), button(0));
        for (zone, icon, visible) in [(clear, "close", !files.is_empty()), (send, "upload", !files.is_empty()), (add, "plus", true)] {
            if visible {
                ctx.draw_icon(canvas, icon, zone.deflate(aylis_core::Bounds::all(6.0)), on);
            }
        }
        // Os arquivos: os que não cabem rolam com a roda.
        let mut remove = Vec::new();
        let list = RectF::new(r.x, head.bottom(), r.width, (r.bottom() - head.bottom()).max(0.0));
        let max_scroll = (files.len() as f32 * 48.0 + 6.0 - list.height).max(0.0);
        let scroll = self.scroll.get().min(max_scroll);
        self.scroll.set(scroll);
        let mut y = head.bottom() + 6.0 - scroll;
        if files.is_empty() {
            text(canvas, ctx, &aylis_core::messages::t("Clique no + ou solte os arquivos aqui"), RectF::new(r.x, y, r.width, (r.bottom() - y).max(0.0)), 13.0, ctx.theme.color("text_muted"), TextAlign::Center, false);
        }
        canvas.save();
        canvas.clip_rect(list);
        for (i, f) in files.iter().enumerate() {
            if y >= list.bottom() {
                break;
            }
            if y + 44.0 <= list.y {
                y += 48.0;
                continue;
            }
            let name = f.rsplit(['/', '\\']).next().unwrap_or(f);
            let p = progress.get(i).copied().unwrap_or(0.0).clamp(0.0, 1.0);
            ctx.draw_icon(canvas, if p >= 1.0 { "check" } else { "file" }, RectF::new(r.x + 12.0, y + 10.0, 20.0, 20.0), if p >= 1.0 { token(ctx, "positive", "success") } else { ctx.theme.color("text_muted") });
            let w = r.width - 44.0 - 44.0;
            text(canvas, ctx, name, RectF::new(r.x + 44.0, y + 2.0, w, 20.0), 13.0, ctx.theme.color("text"), TextAlign::Leading, false);
            let detail = format!("{}{}", self.size_of(f).map(file_size_bytes).unwrap_or_default(), if p > 0.0 && p < 1.0 { format!(" · {:.0}%", p * 100.0) } else { String::new() });
            text(canvas, ctx, &detail, RectF::new(r.x + 44.0, y + 20.0, w, 16.0), 11.0, ctx.theme.color("text_muted"), TextAlign::Leading, false);
            let bar = RectF::new(r.x + 44.0, y + 38.0, w, 3.0);
            canvas.fill_rect(bar, 1.5, &Brush::Solid(token(ctx, "track", "border")));
            if p > 0.0 {
                canvas.fill_rect(RectF::new(bar.x, bar.y, bar.width * p, bar.height), 1.5, &Brush::Solid(color));
            }
            let x = RectF::new(r.right() - 34.0, y + 10.0, 20.0, 20.0);
            ctx.draw_icon(canvas, "close", x, ctx.theme.color("text_muted"));
            // Só o botão inteiro dentro da lista vale (o de baixo, cortado, não).
            if x.y >= list.y && x.bottom() <= list.bottom() {
                remove.push((i, x));
            }
            y += 48.0;
        }
        canvas.restore();
        if self.base.state().focused {
            canvas.stroke_rect(r.inflate(-1.0), radius, &Stroke::new(color.with_opacity(0.6), 2.0));
        }
        *self.zones.borrow_mut() = UploaderZones { add, send: if files.is_empty() { RectF::default() } else { send }, clear: if files.is_empty() { RectF::default() } else { clear }, remove, list, max_scroll };
    }
}

fn file_size_bytes(b: u64) -> String {
    if b >= 1024 * 1024 {
        format!("{:.1} MB", b as f64 / 1048576.0)
    } else if b >= 1024 {
        format!("{:.1} KB", b as f64 / 1024.0)
    } else {
        format!("{b} B")
    }
}

// ===========================================================================
// PopupEdit
// ===========================================================================

/// A edição no lugar (`QPopupEdit`): mostra o `text` (como um rótulo com um lápis) e, ao
/// clicar (ou Enter), vira um campo; Enter (ou sair do campo) grava e dispara `on_save`
/// com o texto novo; Esc desiste. Bom para tabelas e fichas editáveis.
pub struct PopupEdit {
    pub base: ControlBase,
    /// O texto mostrado e editado; gravado ao confirmar a edição.
    pub text: String,
    /// O texto apagado que aparece com o `text` vazio; vazio: o do idioma ("Clique para
    /// editar").
    pub placeholder: String,
    editor: Cell<Option<ComponentId>>,
}

/// O texto do PopupEdit vazio, traduzido pelo `messages::t`.
pub const POPUP_EDIT_PLACEHOLDER: &str = "Clique para editar";

impl Default for PopupEdit {
    fn default() -> Self {
        let mut base = ControlBase::new(200.0, 32.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self { base, text: String::new(), placeholder: String::new(), editor: Cell::new(None) }
    }
}

impl PopupEdit {
    fn open(&self, ctx: &mut EventCtx<'_>) {
        if self.editor.get().is_some_and(|e| ctx.ui.contains(e)) || ctx.ui.design_mode() {
            return;
        }
        let me = ctx.id;
        let Ok(edit) = ctx.ui.create("Edit", Some(me)) else { return };
        if let Some(cb) = ctx.ui.control_mut(edit) {
            cb.set_align(aylis_core::Align::Client);
        }
        let _ = ctx.ui.set_prop(edit, "text", self.text.clone());
        self.editor.set(Some(edit));
        // Grava (ou desiste) e tira o campo; quem chama já sabe qual.
        let finish = move |ui: &mut aylis_core::Ui, save: bool| {
            if !ui.contains(edit) {
                return;
            }
            let value = match ui.get_prop(edit, "text") {
                Ok(PropValue::String(s)) => s,
                _ => String::new(),
            };
            ui.free(edit);
            if save {
                let _ = ui.set_prop(me, "text", value.clone());
                ui.fire(me, "on_save", &EventArgs::Text(value));
            }
            ui.set_focus(me);
            ui.request_repaint();
        };
        ctx.ui.on(edit, "on_key_down", move |ui, _, args| {
            if let EventArgs::Key(k) = args {
                match k.key {
                    Key::Enter => finish(ui, true),
                    Key::Escape => finish(ui, false),
                    _ => {}
                }
            }
        });
        ctx.ui.on(edit, "on_exit", move |ui, _, _| {
            let post = ui.poster();
            post.post(move |ui| finish(ui, true));
        });
        ctx.request_focus(edit);
        ctx.ui.invalidate();
        ctx.repaint();
    }
}

impl Component for PopupEdit {
    leaf_control!("PopupEdit");

    properties! {
        text: String => "Data",
        placeholder: String => "Appearance";
        events: on_save: String
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button == PointerButton::Primary {
            self.open(ctx);
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if matches!(event.key, Key::Enter | Key::Space) {
            self.open(ctx);
            ctx.set_handled();
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        if self.editor.get().is_some_and(|e| ctx.ui.contains(e)) {
            return;
        }
        let r = ctx.rect;
        let hovered = ctx.state.hover || ctx.state.focused;
        if hovered {
            canvas.fill_rect(r, 4.0, &Brush::Solid(ctx.theme.color("hover_overlay")));
        }
        let placeholder = || if self.placeholder.is_empty() { aylis_core::messages::t(POPUP_EDIT_PLACEHOLDER) } else { ctx.ui.tr(&self.placeholder).to_string() };
        let (shown, color) = if self.text.is_empty() { (placeholder(), ctx.theme.color("text_muted")) } else { (self.text.clone(), ctx.theme.color("text")) };
        // A fonte do tema (ou a do controle), como num rótulo.
        let mut style = ctx.text_style();
        style.color = color;
        style.h_align = TextAlign::Leading;
        style.v_align = TextAlign::Center;
        style.trimming = Trimming::Character;
        canvas.draw_text(&shown, RectF::new(r.x + 6.0, r.y, (r.width - 34.0).max(0.0), r.height), &style);
        ctx.draw_icon(canvas, "edit", RectF::new(r.right() - 24.0, r.y + (r.height - 16.0) / 2.0, 16.0, 16.0), ctx.theme.color("text_muted").with_opacity(if hovered { 1.0 } else { 0.5 }));
        // A linha pontilhada do "editável".
        let y = r.bottom() - 2.0;
        let mut x = r.x + 6.0;
        while x < r.right() - 30.0 {
            canvas.draw_line(PointF::new(x, y), PointF::new((x + 3.0).min(r.right() - 30.0), y), &Stroke::new(ctx.theme.color("text_muted").with_opacity(0.6), 1.0));
            x += 6.0;
        }
    }
}

// ===========================================================================
// OptionGroup
// ===========================================================================

/// O tipo de opção do grupo (o `type` do `QOptionGroup`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OptionKind {
    #[default]
    Radio,
    Checkbox,
    Toggle,
}

impl PropEnum for OptionKind {
    const NAMES: &'static [&'static str] = &["radio", "checkbox", "toggle"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Radio, Self::Checkbox, Self::Toggle].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// O grupo de opções (`QOptionGroup`): `items` (`Pequeno;Médio;Grande`) como botões de
/// rádio (uma escolha, `item_index`), caixas ou interruptores (várias). `selected` tem os
/// textos marcados nos três (no rádio, o escolhido). `inline` põe lado a lado. `on_change` a
/// cada mudança, sempre com a lista dos marcados (o `selected`), em qualquer `kind`.
pub struct OptionGroup {
    pub base: ControlBase,
    /// As opções (`["Pequeno", "Médio", "Grande"]`).
    pub items: Vec<String>,
    /// Botões de rádio (uma escolha), caixas de marcar ou interruptores (várias).
    pub kind: OptionKind,
    /// A opção escolhida no modo rádio (0 = a primeira; -1 = nenhuma).
    pub item_index: i64,
    /// As opções marcadas: os textos. No rádio, o texto do `item_index`
    /// (gravar um muda o outro).
    pub selected: Vec<String>,
    /// As opções lado a lado em vez de uma embaixo da outra.
    pub inline: bool,
    rows: RefCell<Vec<RectF>>,
    focus: Cell<usize>,
    /// A opção apertada: só ela muda ao soltar (apertar numa e soltar noutra não muda nada).
    pressed: Cell<Option<usize>>,
}

impl Default for OptionGroup {
    fn default() -> Self {
        let mut base = ControlBase::new(220.0, 110.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self {
            base,
            items: aylis_core::texts(["Pequeno", "Médio", "Grande"]),
            kind: OptionKind::Radio,
            item_index: 0,
            selected: aylis_core::texts(["Pequeno"]),
            inline: false,
            rows: RefCell::new(Vec::new()),
            focus: Cell::new(0),
            pressed: Cell::new(None),
        }
    }
}

impl OptionGroup {
    fn is_on(&self, i: usize, item: &str) -> bool {
        match self.kind {
            OptionKind::Radio => self.item_index == i as i64,
            _ => split(&self.selected).contains(&item),
        }
    }

    /// No rádio, `item_index` e `selected` dizem o mesmo: o que foi gravado acerta o outro.
    fn sync(&mut self, name: &str) {
        if self.kind != OptionKind::Radio {
            return;
        }
        let items = split(&self.items);
        match name {
            "selected" => {
                let first = split(&self.selected).first().map(|s| s.trim().to_string()).unwrap_or_default();
                self.item_index = items.iter().position(|s| *s == first).map_or(-1, |i| i as i64);
            }
            _ => {
                self.selected = usize::try_from(self.item_index).ok().and_then(|i| items.get(i)).map(|s| s.to_string()).into_iter().collect();
            }
        }
    }

    fn toggle(&mut self, ctx: &mut EventCtx<'_>, i: usize) {
        let items: Vec<String> = split(&self.items).into_iter().map(str::to_string).collect();
        let Some(item) = items.get(i) else { return };
        match self.kind {
            // O rádio já escolhido não muda: sem `on_change`.
            OptionKind::Radio if self.item_index == i as i64 => {}
            OptionKind::Radio => {
                self.item_index = i as i64;
                self.selected = vec![item.clone()];
                ctx.fire("on_change", EventArgs::List(self.selected.clone()));
            }
            _ => {
                let mut on: Vec<String> = self.selected.clone();
                if let Some(k) = on.iter().position(|s| s == item) {
                    on.remove(k);
                } else {
                    on.push(item.clone());
                }
                // Na ordem dos itens.
                on.sort_by_key(|s| items.iter().position(|x| x == s).unwrap_or(usize::MAX));
                self.selected = on;
                ctx.fire("on_change", EventArgs::List(self.selected.clone()));
            }
        }
        self.focus.set(i);
        ctx.repaint();
    }
}

impl Component for OptionGroup {
    fn layout_hooks(&self) -> Option<&dyn aylis_core::LayoutHooks> {
        Some(self)
    }

    // O `on_change` do valor mudado pelo código leva o mesmo que o do usuário: os marcados.
    fn change_args(&self, _name: &str, _value: &aylis_core::PropValue) -> Option<EventArgs> {
        Some(EventArgs::List(self.selected.clone()))
    }

    leaf_control!("OptionGroup");

    properties! {
        items: Vec<String> => "Data",
        kind: OptionKind => "Behavior",
        item_index: i64 => "Data",
        selected: Vec<String> => "Data",
        inline: bool => "Appearance";
        events: on_change: Vec<String>;
        on_set: sync
    }

    fn pointer_down(&mut self, _ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button == PointerButton::Primary {
            self.pressed.set(self.rows.borrow().iter().position(|r| r.contains(event.position)));
        }
    }

    fn pointer_cancel(&mut self, _ctx: &mut EventCtx<'_>) {
        self.pressed.set(None);
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button != PointerButton::Primary {
            return;
        }
        let pressed = self.pressed.take();
        let hit = self.rows.borrow().iter().position(|r| r.contains(event.position));
        if let Some(i) = hit.filter(|&i| pressed == Some(i)) {
            self.toggle(ctx, i);
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let n = split(&self.items).len();
        if n == 0 {
            return;
        }
        // No rádio, as setas partem do escolhido (o `item_index` pode ter vindo do código).
        let f = match usize::try_from(self.item_index) {
            Ok(i) if self.kind == OptionKind::Radio && i < n => i,
            _ => self.focus.get().min(n - 1),
        };
        match event.key {
            Key::Down | Key::Right => {
                self.focus.set((f + 1) % n);
                if self.kind == OptionKind::Radio {
                    self.toggle(ctx, (f + 1) % n);
                }
            }
            Key::Up | Key::Left => {
                self.focus.set((f + n - 1) % n);
                if self.kind == OptionKind::Radio {
                    self.toggle(ctx, (f + n - 1) % n);
                }
            }
            Key::Home | Key::End => {
                let i = if event.key == Key::Home { 0 } else { n - 1 };
                self.focus.set(i);
                if self.kind == OptionKind::Radio {
                    self.toggle(ctx, i);
                }
            }
            Key::Space | Key::Enter => self.toggle(ctx, f),
            _ => return,
        }
        ctx.set_handled();
        ctx.repaint();
    }

    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let color = accent(ctx);
        let border = ctx.theme.color("text_muted");
        let mut rows = Vec::new();
        let mut x = r.x;
        let mut y = r.y + 2.0;
        for (i, item) in split(&self.items).into_iter().enumerate() {
            let label_w = {
                let mut s = ctx.text_style();
                s.font = ctx.font(14.0);
                canvas.measure_text(item, &s).width
            };
            let mark_w = if self.kind == OptionKind::Toggle { 40.0 } else { 22.0 };
            let w = if self.inline { mark_w + 10.0 + label_w + 18.0 } else { r.width };
            if self.inline && x + w > r.right() && x > r.x {
                x = r.x;
                y += 36.0;
            }
            let row = RectF::new(x, y, w, 34.0);
            let on = self.is_on(i, item);
            let cy = row.y + row.height / 2.0;
            match self.kind {
                OptionKind::Radio => {
                    let c = RectF::new(row.x + 2.0, cy - 9.0, 18.0, 18.0);
                    canvas.stroke_ellipse(c, &Stroke::new(if on { color } else { border }, 2.0));
                    if on {
                        canvas.fill_ellipse(c.deflate(aylis_core::Bounds::all(4.5)), &Brush::Solid(color));
                    }
                }
                OptionKind::Checkbox => {
                    let c = RectF::new(row.x + 2.0, cy - 9.0, 18.0, 18.0);
                    if on {
                        canvas.fill_rect(c, 3.0, &Brush::Solid(color));
                        ctx.draw_icon(canvas, "check", c.deflate(aylis_core::Bounds::all(2.0)), token(ctx, "on_primary", "background"));
                    } else {
                        canvas.stroke_rect(c.deflate(aylis_core::Bounds::all(1.0)), 3.0, &Stroke::new(border, 2.0));
                    }
                }
                OptionKind::Toggle => {
                    let track = RectF::new(row.x + 2.0, cy - 7.0, 36.0, 14.0);
                    canvas.fill_rect(track, 7.0, &Brush::Solid(if on { color.with_opacity(0.5) } else { token(ctx, "track", "border") }));
                    let knob_x = if on { track.right() - 10.0 } else { track.x + 10.0 };
                    canvas.fill_ellipse(RectF::new(knob_x - 10.0, cy - 10.0, 20.0, 20.0), &Brush::Solid(if on { color } else { ctx.theme.color("surface") }));
                    if !on {
                        canvas.stroke_ellipse(RectF::new(knob_x - 10.0, cy - 10.0, 20.0, 20.0), &Stroke::new(ctx.theme.color("border"), 1.0));
                    }
                }
            }
            text(canvas, ctx, item, RectF::new(row.x + mark_w + 10.0, row.y, (row.width - mark_w - 10.0).max(0.0), row.height), 14.0, ctx.theme.color("text"), TextAlign::Leading, false);
            if self.base.state().focused && self.focus.get() == i {
                canvas.stroke_rect(row, 4.0, &Stroke::new(color.with_opacity(0.4), 1.5));
            }
            rows.push(row);
            if self.inline {
                x += w;
            } else {
                y += 36.0;
            }
        }
        *self.rows.borrow_mut() = rows;
    }
}

impl aylis_core::AccessibleItems for OptionGroup {
    fn access_items(&self, _: &aylis_core::Ui, _: ComponentId) -> Vec<aylis_core::automation::AccessItem> {
        use aylis_core::automation::{AccessItem, ItemRole};
        let role = if self.kind == OptionKind::Radio { ItemRole::Radio } else { ItemRole::CheckBox };
        let rows = self.rows.borrow();
        let item = |(i, name): (usize, &String)| {
            let mut item = AccessItem::new(role, name.clone()).checked(self.is_on(i, name));
            item.rect = rows.get(i).copied();
            item
        };
        self.items.iter().enumerate().map(item).collect()
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: aylis_core::automation::ItemAction) -> bool {
        if index >= self.items.len() {
            return false;
        }
        self.toggle(ctx, index);
        true
    }
}

impl aylis_core::LayoutHooks for OptionGroup {
    fn auto_height(&self, ui: &aylis_core::Ui, id: ComponentId, width: f32) -> Option<f32> {
        if !self.inline {
            return Some(36.0 * split(&self.items).len().max(1) as f32 + 4.0);
        }
        // Lado a lado, as linhas que quebram na largura (a mesma conta da pintura).
        let mut font = ui.font_of(id);
        font.size = self.base.font().size.unwrap_or(14.0);
        let style = aylis_core::TextStyle { font, ..Default::default() };
        let mark_w = if self.kind == OptionKind::Toggle { 40.0 } else { 22.0 };
        let (mut x, mut lines) = (0.0f32, 1usize);
        for item in split(&self.items) {
            let w = mark_w + 10.0 + ui.measure_text(item, &style).width + 18.0;
            if x + w > width && x > 0.0 {
                x = 0.0;
                lines += 1;
            }
            x += w;
        }
        Some(36.0 * lines as f32 + 4.0)
    }
}

// ===========================================================================
// AjaxBar
// ===========================================================================

/// A barra de carregamento do topo (`QAjaxBar`): fina, na borda de cima (ou de baixo) da
/// janela. Ligando `active`, ela anda devagar até perto do fim (sem saber quanto falta);
/// desligando, completa e some.
pub struct AjaxBar {
    pub base: ControlBase,
    /// Ligado: a barra aparece e anda devagar; desligado: completa e some.
    pub active: bool,
    /// Quando ligou (e, ao desligar, quando desligou), na escala de tempo da pintura.
    started: Cell<Option<f64>>,
    finished: Cell<Option<(f32, f64)>>,
    shown: Cell<f32>,
}

impl Default for AjaxBar {
    fn default() -> Self {
        let mut base = ControlBase::new(400.0, 3.0);
        base.set_align(aylis_core::Align::Top).set_hit_test(false);
        Self { base, active: false, started: Cell::new(None), finished: Cell::new(None), shown: Cell::new(0.0) }
    }
}

impl Component for AjaxBar {
    leaf_control!("AjaxBar");

    fn transparent_background(&self) -> bool {
        true
    }

    properties! {
        active: bool => "Behavior",
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if name == "active" {
            if self.active {
                self.started.set(None);
                self.finished.set(None);
            } else if self.shown.get() > 0.0 {
                self.finished.set(Some((self.shown.get(), -1.0)));
            }
            ctx.repaint();
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let color = accent(ctx);
        let (fraction, opacity) = if self.active {
            let start = *self.started.get().get_or_insert(ctx.time);
            self.started.set(Some(start));
            // Chega a 90% sem nunca parar de andar (cada vez mais devagar).
            let t = (ctx.time - start) as f32;
            (0.9 * (1.0 - (-t / 2.5).exp()), 1.0)
        } else if let Some((from, at)) = self.finished.get() {
            let at = if at < 0.0 { ctx.time } else { at };
            self.finished.set(Some((from, at)));
            let k = (((ctx.time - at) / 0.4) as f32).clamp(0.0, 1.0);
            if k >= 1.0 {
                self.finished.set(None);
                self.shown.set(0.0);
            }
            (from + (1.0 - from) * (k * 2.0).min(1.0), 1.0 - ((k - 0.5).max(0.0) * 2.0))
        } else {
            if ctx.design {
                canvas.fill_rect(r, 0.0, &Brush::Solid(color.with_opacity(0.3)));
            }
            return;
        };
        self.shown.set(fraction);
        canvas.fill_rect(RectF::new(r.x, r.y, r.width * fraction, r.height), 0.0, &Brush::Solid(color.with_opacity(opacity)));
        ctx.request_frame();
    }
}

// ===========================================================================
// ChatBubble
// ===========================================================================

/// O balão de conversa (`QChatMessage`; aqui `ChatBubble`, porque o `ChatMessage` do aylis é a
/// mensagem do `ChatView`): `author` em cima, o `text` (várias linhas), a hora
/// (`stamp`) e as iniciais (ou `avatar`, um arquivo) ao lado. `sent` põe o balão à direita
/// na cor primária (a mensagem de quem usa o app). Para a conversa toda, o `ChatView`.
pub struct ChatBubble {
    pub base: ControlBase,
    /// O nome de quem escreveu, em cima do balão (e as iniciais do avatar).
    pub author: String,
    /// A mensagem (pode ter várias linhas).
    pub text: String,
    /// A hora embaixo do balão (`há 2 minutos`, `14:05`); vazio: sem hora.
    pub stamp: String,
    /// Mensagem de quem usa o app: o balão à direita, na cor primária.
    pub sent: bool,
    /// A foto ao lado do balão (um arquivo do app); vazio: as iniciais do `author`.
    pub avatar: String,
    loaded: RefCell<Option<(String, Option<Image>)>>,
}

impl Default for ChatBubble {
    fn default() -> Self {
        Self {
            base: ControlBase::new(320.0, 80.0),
            author: "Ana".into(),
            text: "Oi! Tudo certo para amanhã?".into(),
            stamp: "há 2 minutos".into(),
            sent: false,
            avatar: String::new(),
            loaded: RefCell::new(None),
        }
    }
}

impl ChatBubble {
    /// As iniciais das duas primeiras palavras do `author`. As que começam por letra ou número
    /// valem antes do emoji de enfeite ("😀 Ana" é A); só com emoji, o primeiro, inteiro.
    pub fn initials(&self) -> String {
        let words: Vec<&str> = self.author.split_whitespace().collect();
        let letters: String = words.iter().filter(|w| w.starts_with(char::is_alphanumeric)).take(2).map(|w| crate::widgets::first_grapheme(w)).collect();
        if letters.is_empty() { words.first().map(|w| crate::widgets::first_grapheme(w)).unwrap_or_default() } else { letters }
    }
}

impl Component for ChatBubble {
    fn layout_hooks(&self) -> Option<&dyn aylis_core::LayoutHooks> {
        Some(self)
    }

    leaf_control!("ChatBubble");

    fn transparent_background(&self) -> bool {
        true
    }

    properties! {
        author: String => "Appearance",
        text: String => "Appearance",
        stamp: String => "Appearance",
        sent: bool => "Appearance",
        avatar: String => "Appearance",
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let side = 36.0;
        let avatar = if self.sent { RectF::new(r.right() - side, r.bottom() - side, side, side) } else { RectF::new(r.x, r.bottom() - side, side, side) };
        // O avatar: a imagem, ou as iniciais num círculo.
        let image = {
            let mut loaded = self.loaded.borrow_mut();
            if loaded.as_ref().is_none_or(|(p, _)| *p != self.avatar) {
                let image = if self.avatar.is_empty() { None } else { ctx.resource_image(&self.avatar) };
                *loaded = Some((self.avatar.clone(), image));
            }
            loaded.as_ref().and_then(|(_, i)| i.clone())
        };
        match image.as_ref().and_then(|img| canvas.image_size(img).map(|s| (img, s))) {
            Some((img, size)) => {
                canvas.save();
                let mut clip = Path::new();
                clip.ellipse(avatar);
                canvas.clip_path(&clip, false);
                canvas.draw_image(img, RectF::new(0.0, 0.0, size.width, size.height), avatar, 1.0);
                canvas.restore();
            }
            None => {
                let white = Color::rgb(0xFF, 0xFF, 0xFF);
                canvas.fill_ellipse(avatar, &Brush::Solid(crate::name_color(&self.author)));
                let initials = self.initials();
                if initials.is_empty() {
                    // Sem nome, a silhueta: o círculo vazio parecia uma foto que não carregou.
                    ctx.draw_icon(canvas, "user", avatar.inflate(-8.0), white);
                } else {
                    text(canvas, ctx, &initials, avatar, 13.0, white, TextAlign::Center, true);
                }
            }
        }
        let primary = accent(ctx);
        let (fill, fg) = if self.sent { (primary, token(ctx, "on_primary", "background")) } else { (token(ctx, "surface_2", "surface"), ctx.theme.color("text")) };
        let name_h = if self.author.is_empty() { 0.0 } else { 18.0 };
        let mut name_rect = RectF::new(r.x + side + 10.0, r.y, r.width - side - 20.0, name_h);
        if self.sent {
            name_rect.x = r.x + 10.0;
        }
        if name_h > 0.0 {
            text(canvas, ctx, &self.author, name_rect, 12.0, ctx.theme.color("text_muted"), if self.sent { TextAlign::Trailing } else { TextAlign::Leading }, false);
        }
        // O balão: até 75% da largura, a ponta no lado do avatar.
        let max_w = (r.width - side - 20.0).max(40.0) * 0.9;
        let mut body = ctx.text_style();
        body.font = ctx.font(14.0);
        body.color = fg;
        body.wrap = true;
        body.v_align = TextAlign::Leading;
        let measured = canvas.measure_text(&self.text, &body);
        let w = aylis_core::clamp_f32(measured.width + 24.0, 60.0, max_w);
        let bubble_top = r.y + name_h + 2.0;
        let h = (r.bottom() - bubble_top).max(24.0);
        let bubble = if self.sent { RectF::new(avatar.x - 10.0 - w, bubble_top, w, h) } else { RectF::new(avatar.right() + 10.0, bubble_top, w, h) };
        canvas.fill_rect(bubble, 8.0, &Brush::Solid(fill));
        let mut tail = Path::new();
        let ty = bubble.bottom() - 14.0;
        if self.sent {
            tail.polygon(&[PointF::new(bubble.right() - 2.0, ty), PointF::new(bubble.right() + 8.0, bubble.bottom()), PointF::new(bubble.right() - 10.0, bubble.bottom())], true);
        } else {
            tail.polygon(&[PointF::new(bubble.x + 2.0, ty), PointF::new(bubble.x - 8.0, bubble.bottom()), PointF::new(bubble.x + 10.0, bubble.bottom())], true);
        }
        canvas.fill_path(&tail, &Brush::Solid(fill));
        let stamp_h = if self.stamp.is_empty() { 0.0 } else { 16.0 };
        canvas.draw_text(&self.text, RectF::new(bubble.x + 12.0, bubble.y + 8.0, bubble.width - 24.0, (bubble.height - 12.0 - stamp_h).max(0.0)), &body);
        if stamp_h > 0.0 {
            text(canvas, ctx, &self.stamp, RectF::new(bubble.x + 12.0, bubble.bottom() - stamp_h - 4.0, bubble.width - 24.0, stamp_h), 11.0, fg.with_opacity(0.7), TextAlign::Trailing, false);
        }
    }
}

impl aylis_core::PlatformHooks for Uploader {
    fn files_dropped(&mut self, ctx: &mut EventCtx<'_>, paths: &[String]) -> bool {
        // Desligado (ele ou um pai) não aceita; e o `filter` vale também para o que é solto em
        // cima. Durante o evento ele está fora do `Ui`: o próprio `enabled` vem do `base`.
        if !self.base.enabled() || !ctx.ui.is_effectively_enabled(ctx.id) {
            return false;
        }
        let (paths, _) = crate::files::accepted(&self.filter, paths);
        if paths.is_empty() {
            return true;
        }
        let mut all: Vec<String> = if self.multiple { self.files.clone() } else { Vec::new() };
        for p in paths.iter().take(if self.multiple { usize::MAX } else { 1 }) {
            if !all.contains(p) {
                all.push(p.clone());
            }
        }
        self.files = all;
        ctx.fire("on_change", EventArgs::List(self.files.clone()));
        if self.auto_upload {
            self.send(ctx);
        }
        ctx.repaint();
        true
    }
}

/// `auto_size`: a altura que a mensagem pede, quebrada na largura do balão (a mesma conta da
/// pintura), com o nome em cima e a hora embaixo; no mínimo, a do avatar.
impl aylis_core::LayoutHooks for ChatBubble {
    fn auto_height(&self, ui: &aylis_core::Ui, id: ComponentId, width: f32) -> Option<f32> {
        let side = 36.0;
        let mut font = ui.font_of(id);
        font.size = self.base.font().size.unwrap_or(14.0);
        let style = aylis_core::TextStyle { font, wrap: true, ..Default::default() };
        let max_w = (width - side - 20.0).max(40.0) * 0.9;
        let w = aylis_core::clamp_f32(ui.measure_text(&self.text, &style).width + 24.0, 60.0, max_w);
        let text_h = ui.measure_text_wrapped(&self.text, &style, (w - 24.0).max(1.0)).height;
        let name_h = if self.author.is_empty() { 0.0 } else { 18.0 };
        let stamp_h = if self.stamp.is_empty() { 0.0 } else { 16.0 };
        Some((name_h + 2.0 + text_h + 12.0 + stamp_h).max(side).ceil())
    }
}

/// Contêiner: com `auto_size` e sem filhos, mede 0 (a altura sai dos filhos).
impl aylis_core::LayoutHooks for Card {
    fn holds_children(&self) -> bool {
        true
    }
}

/// Contêiner: com `auto_size` e sem filhos, mede 0 (a altura sai dos filhos).
impl aylis_core::LayoutHooks for Parallax {
    fn holds_children(&self) -> bool {
        true
    }
}
