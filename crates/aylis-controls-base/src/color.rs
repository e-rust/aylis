//! Cores: `ColorPicker` (quadro de saturação e brilho, matiz, transparência e as amostras)
//! e `ColorEdit` (amostra + `#rrggbb` digitável, abre o seletor ao clicar ou pelo teclado).

use std::cell::Cell;

use aylis_core::{
    Brush, Canvas, Color, Component, ComponentId, ControlBase, CursorShape, EventArgs, EventCtx, GradientStop, Key, KeyEvent, PaintCtx,
    PointF, PointerButton, PointerEvent, RectF, Stroke, TextAlign, properties,
};

use crate::{Edit, leaf_control};

/// Matiz (0–360), saturação e brilho (0–1).
pub fn to_hsv(c: Color) -> (f32, f32, f32) {
    let (r, g, b) = (c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, if max == 0.0 { 0.0 } else { d / max }, max)
}

pub fn from_hsv(h: f32, s: f32, v: f32, a: u8) -> Color {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h.rem_euclid(360.0) / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to = |f: f32| ((f + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Color::rgba(to(r), to(g), to(b), a)
}

/// `#rrggbb` (ou `#rrggbbaa` com transparência).
pub fn hex(c: Color) -> String {
    if c.a == 255 { format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b) } else { format!("#{:02X}{:02X}{:02X}{:02X}", c.r, c.g, c.b, c.a) }
}

const SWATCHES: [u32; 12] = [0xF44336, 0xE91E63, 0x9C27B0, 0x3F51B5, 0x2196F3, 0x00BCD4, 0x009688, 0x4CAF50, 0xFFC107, 0xFF9800, 0x795548, 0x607D8B];

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Square,
    Hue,
    Alpha,
}

// ===========================================================================
// ColorPicker
// ===========================================================================

/// Seletor de cor (o `v-color-picker`): quadro de saturação × brilho, faixa de matiz,
/// faixa de transparência (`alpha`), `#hex` e amostras prontas. `on_change` com a cor.
///
/// Recebe o foco (Tab) e mexe pelo teclado: ←/→ na matiz (1°), ↑/↓ no brilho e
/// PageUp/PageDown na saturação (1%); com Shift, passos de 10. Com `alpha`, Ctrl+←/→ na
/// transparência. As setas andam como o mouse no quadro e na faixa de matiz.
pub struct ColorPicker {
    pub base: ControlBase,
    /// A cor escolhida.
    pub color: Color,
    /// Mostra a faixa de transparência (sem ela, a cor fica opaca).
    pub alpha: bool,
    /// Mostra as amostras prontas embaixo.
    pub swatches: bool,
    /// Matiz guardado à parte (cinzas não têm matiz: mexer no quadro não o perde).
    hue: Cell<f32>,
    dragging: Cell<Option<Part>>,
    /// Quem abriu o seletor (o `ColorEdit`), que recebe a cor.
    pub(crate) owner: Option<ComponentId>,
}

impl Default for ColorPicker {
    fn default() -> Self {
        let mut base = ControlBase::new(260.0, 300.0);
        // O dedo escolhe a cor, em vez de rolar a tela.
        base.set_can_focus(true).set_cursor(CursorShape::Crosshair).set_pan_on_touch(false);
        let color = Color::rgb(0x21, 0x96, 0xF3);
        Self { base, color, alpha: true, swatches: true, hue: Cell::new(to_hsv(color).0), dragging: Cell::new(None), owner: None }
    }
}

struct Areas {
    square: RectF,
    hue: RectF,
    alpha: RectF,
    preview: RectF,
    swatches: RectF,
}

impl ColorPicker {
    fn areas(&self, w: f32) -> Areas {
        let pad = 10.0;
        let square = RectF::new(pad, pad, w - 2.0 * pad, 150.0);
        let bar_x = pad + 40.0;
        let hue = RectF::new(bar_x, square.bottom() + 12.0, w - bar_x - pad, 12.0);
        let alpha = RectF::new(bar_x, hue.bottom() + 10.0, w - bar_x - pad, if self.alpha { 12.0 } else { 0.0 });
        let preview = RectF::new(pad, hue.y - 2.0, 30.0, if self.alpha { 36.0 } else { 16.0 });
        let swatches = RectF::new(pad, alpha.bottom() + 36.0, w - 2.0 * pad, 24.0);
        Areas { square, hue, alpha, preview, swatches }
    }

    fn set(&mut self, ctx: &mut EventCtx<'_>, c: Color) {
        if c != self.color {
            self.color = c;
            ctx.fire("on_change", EventArgs::Value(hex(c).into()));
            if let Some(owner) = self.owner {
                let _ = ctx.ui.set_prop_quiet(owner, "color", c);
                ctx.ui.fire(owner, "on_change", &EventArgs::Value(hex(c).into()));
            }
        }
        ctx.repaint();
    }

    fn drag(&mut self, ctx: &mut EventCtx<'_>, part: Part, p: PointF) {
        let a = self.areas(self.base.bounds().width);
        let (_, s, v) = to_hsv(self.color);
        let frac = |r: RectF, x: f32| ((x - r.x) / r.width.max(1.0)).clamp(0.0, 1.0);
        let c = match part {
            Part::Square => {
                let s = frac(a.square, p.x);
                let v = 1.0 - ((p.y - a.square.y) / a.square.height).clamp(0.0, 1.0);
                from_hsv(self.hue.get(), s, v, self.color.a)
            }
            Part::Hue => {
                self.hue.set(frac(a.hue, p.x) * 360.0);
                from_hsv(self.hue.get(), s, v, self.color.a)
            }
            Part::Alpha => Color { a: (frac(a.alpha, p.x) * 255.0).round() as u8, ..self.color },
        };
        self.set(ctx, c);
    }

    /// O teclado (veja o comentário do tipo). Devolve se a tecla era dele.
    fn nudge(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) -> bool {
        let m = event.modifiers;
        let step = if m.shift { 0.1 } else { 0.01 };
        let sign = |up: bool| if up { 1.0 } else { -1.0 };
        let (_, s, v) = to_hsv(self.color);
        let c = match event.key {
            Key::Left | Key::Right if m.ctrl => {
                if !self.alpha {
                    return false;
                }
                let a = (self.color.a as f32 / 255.0 + step * sign(event.key == Key::Right)).clamp(0.0, 1.0);
                Color { a: (a * 255.0).round() as u8, ..self.color }
            }
            Key::Left | Key::Right if !m.alt => {
                let d = if m.shift { 10.0 } else { 1.0 } * sign(event.key == Key::Right);
                self.hue.set((self.hue.get() + d).rem_euclid(360.0));
                from_hsv(self.hue.get(), s, v, self.color.a)
            }
            Key::Up | Key::Down if !m.alt && !m.ctrl => from_hsv(self.hue.get(), s, (v + step * sign(event.key == Key::Up)).clamp(0.0, 1.0), self.color.a),
            Key::PageUp | Key::PageDown => from_hsv(self.hue.get(), (s + step * sign(event.key == Key::PageUp)).clamp(0.0, 1.0), v, self.color.a),
            _ => return false,
        };
        self.set(ctx, c);
        true
    }

    fn sync(&mut self, name: &str) {
        if name == "color" {
            let (h, s, _) = to_hsv(self.color);
            if s > 0.0 {
                self.hue.set(h);
            }
        }
    }
}

impl Component for ColorPicker {
    // O `on_change` do valor mudado pelo código leva o mesmo que o do usuário.
    fn change_args(&self, _name: &str, _value: &aylis_core::PropValue) -> Option<EventArgs> {
        Some(EventArgs::Value(hex(self.color).into()))
    }

    leaf_control!("ColorPicker");

    // Aberto por um `ColorEdit`, é uma camada do form: some com ele e fecha com o clique fora.
    fn popup(&self) -> Option<&dyn aylis_core::Popup> {
        self.owner.is_some().then_some(self as &dyn aylis_core::Popup)
    }

    fn popup_mut(&mut self) -> Option<&mut dyn aylis_core::Popup> {
        if self.owner.is_some() { Some(self) } else { None }
    }

    // As setas mexem no valor, sem virar a navegação do form.
    fn captures_key(&self, event: &KeyEvent) -> bool {
        !event.modifiers.alt && matches!(event.key, Key::Left | Key::Right | Key::Up | Key::Down | Key::PageUp | Key::PageDown)
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if self.nudge(ctx, event) {
            ctx.set_handled();
        }
    }

    properties! {
        color: Color => "Data",
        alpha: bool => "Appearance",
        swatches: bool => "Appearance";
        events: on_change: aylis_core::Color;
        on_set: sync
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button != PointerButton::Primary {
            return;
        }
        let a = self.areas(self.base.bounds().width);
        let p = event.position;
        let part = if a.square.contains(p) {
            Some(Part::Square)
        } else if a.hue.inflate(4.0).contains(p) {
            Some(Part::Hue)
        } else if self.alpha && a.alpha.inflate(4.0).contains(p) {
            Some(Part::Alpha)
        } else {
            None
        };
        if let Some(part) = part {
            self.dragging.set(Some(part));
            self.drag(ctx, part, p);
        } else if self.swatches && a.swatches.contains(p) {
            let w = a.swatches.width / SWATCHES.len() as f32;
            let i = ((p.x - a.swatches.x) / w) as usize;
            if let Some(v) = SWATCHES.get(i) {
                let c = Color::rgb((v >> 16) as u8, (v >> 8) as u8, *v as u8);
                self.hue.set(to_hsv(c).0);
                self.set(ctx, c);
            }
        }
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if let Some(part) = self.dragging.get() {
            self.drag(ctx, part, event.position);
        }
    }

    fn pointer_up(&mut self, _ctx: &mut EventCtx<'_>, _event: &PointerEvent) {
        self.dragging.set(None);
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        canvas.fill_rect(r, 8.0, &Brush::Solid(ctx.theme.color("surface")));
        // A borda na cor de destaque com o foco (o teclado mexe no valor).
        let border = if ctx.state.focused { ctx.theme.color("primary") } else { ctx.theme.color("border") };
        canvas.stroke_rect(r.inflate(-0.5), 8.0, &Stroke::new(border, 1.0));
        let a = self.areas(r.width);
        let (_, s, v) = to_hsv(self.color);
        let hue = self.hue.get();
        // Quadro: branco → matiz na horizontal, transparente → preto na vertical.
        let pure = from_hsv(hue, 1.0, 1.0, 255);
        canvas.fill_rect(a.square, 6.0, &Brush::Linear { start: PointF::new(a.square.x, 0.0), end: PointF::new(a.square.right(), 0.0), stops: vec![GradientStop::new(0.0, Color::WHITE), GradientStop::new(1.0, pure)] });
        canvas.fill_rect(a.square, 6.0, &Brush::Linear { start: PointF::new(0.0, a.square.y), end: PointF::new(0.0, a.square.bottom()), stops: vec![GradientStop::new(0.0, Color::TRANSPARENT), GradientStop::new(1.0, Color::BLACK)] });
        let knob = PointF::new(a.square.x + s * a.square.width, a.square.y + (1.0 - v) * a.square.height);
        canvas.stroke_ellipse(RectF::new(knob.x - 7.0, knob.y - 7.0, 14.0, 14.0), &Stroke::new(Color::WHITE, 2.0));
        canvas.stroke_ellipse(RectF::new(knob.x - 8.0, knob.y - 8.0, 16.0, 16.0), &Stroke::new(Color::rgba(0, 0, 0, 90), 1.0));
        // Matiz.
        let stops = (0..=6).map(|i| GradientStop::new(i as f32 / 6.0, from_hsv(i as f32 * 60.0, 1.0, 1.0, 255))).collect();
        canvas.fill_rect(a.hue, 6.0, &Brush::Linear { start: PointF::new(a.hue.x, 0.0), end: PointF::new(a.hue.right(), 0.0), stops });
        let thumb = |canvas: &mut dyn Canvas, bar: RectF, f: f32| {
            let c = PointF::new(bar.x + f * bar.width, bar.y + bar.height / 2.0);
            canvas.fill_ellipse(RectF::new(c.x - 8.0, c.y - 8.0, 16.0, 16.0), &Brush::Solid(Color::WHITE));
            canvas.stroke_ellipse(RectF::new(c.x - 8.0, c.y - 8.0, 16.0, 16.0), &Stroke::new(Color::rgba(0, 0, 0, 70), 1.0));
        };
        thumb(canvas, a.hue, hue / 360.0);
        // Transparência, sobre o xadrez.
        let checker = |canvas: &mut dyn Canvas, rect: RectF| {
            canvas.save();
            canvas.clip_round_rect(rect, 6.0);
            canvas.fill_rect(rect, 0.0, &Brush::Solid(Color::WHITE));
            let n = (rect.width / 6.0).ceil() as i32;
            let m = (rect.height / 6.0).ceil() as i32;
            for i in 0..n {
                for j in 0..m {
                    if (i + j) % 2 == 0 {
                        canvas.fill_rect(RectF::new(rect.x + i as f32 * 6.0, rect.y + j as f32 * 6.0, 6.0, 6.0), 0.0, &Brush::Solid(Color::rgb(0xDD, 0xDD, 0xDD)));
                    }
                }
            }
            canvas.restore();
        };
        if self.alpha {
            checker(canvas, a.alpha);
            let solid = Color { a: 255, ..self.color };
            canvas.fill_rect(a.alpha, 6.0, &Brush::Linear { start: PointF::new(a.alpha.x, 0.0), end: PointF::new(a.alpha.right(), 0.0), stops: vec![GradientStop::new(0.0, Color { a: 0, ..solid }), GradientStop::new(1.0, solid)] });
            thumb(canvas, a.alpha, self.color.a as f32 / 255.0);
        }
        checker(canvas, a.preview);
        canvas.fill_rect(a.preview, 6.0, &Brush::Solid(self.color));
        // O hex embaixo.
        let mut t = ctx.text_style();
        t.h_align = TextAlign::Center;
        t.font = ctx.monospace_font(t.font.size);
        canvas.draw_text(&hex(self.color), RectF::new(r.x, a.alpha.bottom().max(a.preview.bottom()) + 6.0, r.width, 22.0), &t);
        if self.swatches {
            let w = a.swatches.width / SWATCHES.len() as f32;
            for (i, v) in SWATCHES.iter().enumerate() {
                let c = Color::rgb((v >> 16) as u8, (v >> 8) as u8, *v as u8);
                let sr = RectF::new(a.swatches.x + i as f32 * w + 2.0, a.swatches.y, w - 4.0, a.swatches.height);
                canvas.fill_rect(sr, 4.0, &Brush::Solid(c));
            }
        }
    }
}

// ===========================================================================
// ColorEdit
// ===========================================================================

/// A largura do seletor que o `ColorEdit` abre.
const PICKER_WIDTH: f32 = 260.0;
/// A área da seta, à direita do campo.
const ARROW_ROOM: f32 = 28.0;

/// A cor de um texto digitado ou colado: `#RRGGBB`, `#RGB` e, com `alpha`, `#RRGGBBAA` (o `#`
/// é opcional). Sem `alpha`, o `#RRGGBBAA` só vale opaco (`FF`).
pub fn parse_hex(text: &str, alpha: bool) -> Option<Color> {
    let t = text.trim();
    let t = t.strip_prefix('#').unwrap_or(t);
    let c = Color::from_hex(&format!("#{t}"))?;
    (alpha || c.a == 255).then_some(c)
}

/// Campo de cor (o `v-color-input`): amostra, o `#rrggbb` e a seta.
///
/// - O clique (fora de uma seleção de texto) abre um [`ColorPicker`] embaixo do campo; sem
///   lugar embaixo, em cima; sem lugar inteiro em nenhum dos dois, do lado com mais lugar,
///   sempre dentro da janela. Fecha ao clicar de novo, ao clicar fora ou ao sair do campo.
/// - Teclado: Enter, Espaço, F4 e Alt+↓ abrem; Enter e Alt+↑ fecham com a cor escolhida; Esc
///   fecha e volta à cor de quando abriu.
/// - O `#hex` é um campo de texto: digite ou cole `#RRGGBB`, `#RGB` e, com `alpha`,
///   `#RRGGBBAA` (o `#` é opcional). Vale ao teclar Enter, ao abrir o seletor e ao sair do
///   campo; um texto que não é cor não muda nada e volta ao valor de antes.
/// - `on_change` só quando a cor muda, com o `#hex`.
pub struct ColorEdit {
    pub base: ControlBase,
    /// A cor escolhida.
    pub color: Color,
    /// O seletor que abre mostra a faixa de transparência (sem ela, a cor fica opaca).
    pub alpha: bool,
    popup: Option<ComponentId>,
    /// A cor quando o seletor abriu: o Esc volta a ela.
    opened_with: Color,
    /// O campo do `#hex` (não publicado: o ColorEdit repassa a ele o teclado, o mouse e a
    /// pintura do texto, como o `ComboBox` com `free_text`).
    edit: Edit,
    /// Onde o botão principal desceu: soltar perto dali abre ou fecha o seletor (longe, foi
    /// uma seleção do texto).
    press: Option<PointF>,
}

impl Default for ColorEdit {
    fn default() -> Self {
        let mut base = ControlBase::new(180.0, 34.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        let color = Color::rgb(0x21, 0x96, 0xF3);
        let mut edit = Edit::default();
        edit.silent = true;
        edit.plain = true;
        edit.spellcheck = false;
        edit.autocomplete = false;
        edit.keyboard_suggestions = false;
        edit.max_length = 9;
        edit.filter = Some(|c| c.is_ascii_hexdigit() || c == '#');
        edit.frame_class = Some("ColorEdit");
        edit.right_inset = ARROW_ROOM;
        edit.text = hex(color);
        Self { base, color, alpha: false, popup: None, opened_with: color, edit, press: None }
    }
}

impl ColorEdit {
    /// O seletor está aberto.
    pub fn is_open(&self) -> bool {
        self.popup.is_some()
    }

    /// O texto do campo (o `#hex`, ou o que está sendo digitado).
    pub fn text(&self) -> &str {
        &self.edit.text
    }

    /// O campo de texto acompanha o tamanho do ColorEdit (a amostra à esquerda, a seta à
    /// direita).
    fn configure_edit(&mut self) {
        let b = self.base.bounds();
        self.edit.base.set_rect(b.x, b.y, b.width, b.height);
        self.edit.left_inset = b.height + 2.0;
    }

    /// O campo mostra a cor (tudo selecionado: digitar troca o valor).
    fn show(&mut self) {
        let text = hex(self.color);
        if self.edit.text != text {
            self.edit.text = text;
        }
        self.edit.select_all();
    }

    fn after_set(&mut self, name: &str) {
        if name == "color" {
            self.show();
        }
    }

    /// Troca a cor pelo usuário: o campo, o seletor aberto e o `on_change` (só se mudou).
    fn set_color(&mut self, ctx: &mut EventCtx<'_>, c: Color) {
        let changed = c != self.color;
        self.color = c;
        self.show();
        if let Some(p) = self.popup {
            let _ = ctx.ui.set_prop_quiet(p, "color", c);
            ctx.ui.damage(p);
        }
        if changed {
            ctx.fire("on_change", EventArgs::Value(hex(c).into()));
        }
        ctx.repaint();
    }

    /// Aplica o digitado: uma cor vira o valor; o resto volta ao valor de antes.
    fn commit(&mut self, ctx: &mut EventCtx<'_>) {
        if self.edit.text == hex(self.color) {
            return;
        }
        match parse_hex(&self.edit.text, self.alpha) {
            Some(c) => self.set_color(ctx, c),
            None => {
                self.show();
                ctx.repaint();
            }
        }
    }

    fn open(&mut self, ctx: &mut EventCtx<'_>) {
        if self.popup.is_some() {
            return;
        }
        self.commit(ctx);
        let rect = ctx.ui.to_form(ctx.id, self.base.bounds());
        let mut picker = ColorPicker { color: self.color, alpha: self.alpha, hue: Cell::new(to_hsv(self.color).0), owner: Some(ctx.id), ..Default::default() };
        // O foco fica no campo (o clique no seletor não o tira, e o teclado continua aqui: o Esc
        // do campo desfaz a cor).
        picker.base.set_can_focus(false);
        // O serviço de popup: embaixo, em cima ou do lado com mais lugar, sem sair do form (ou
        // do pedaço dele num monitor); fecha com o clique fora e com o campo liberado,
        // escondido ou desligado.
        let size = aylis_core::SizeF::new(PICKER_WIDTH, if self.alpha { 300.0 } else { 280.0 });
        let (id, _) = ctx.ui.open_popup(ctx.id, picker, rect, size, &aylis_core::PopupPlacement::default(), aylis_core::PopupOptions::default());
        self.popup = Some(id);
        self.opened_with = self.color;
        ctx.repaint();
    }

    fn close(&mut self, ctx: &mut EventCtx<'_>) {
        if let Some(p) = self.popup.take() {
            ctx.ui.close_popup(p);
            ctx.repaint();
        }
    }

    /// Esc: fecha e volta à cor de quando o seletor abriu.
    fn cancel(&mut self, ctx: &mut EventCtx<'_>) {
        self.close(ctx);
        if self.color != self.opened_with {
            self.set_color(ctx, self.opened_with);
        } else {
            self.show();
        }
    }

    fn toggle(&mut self, ctx: &mut EventCtx<'_>) {
        if self.popup.is_some() { self.close(ctx) } else { self.open(ctx) }
    }
}

impl Component for ColorEdit {
    // O `on_change` do valor mudado pelo código leva o mesmo que o do usuário.
    fn change_args(&self, _name: &str, _value: &aylis_core::PropValue) -> Option<EventArgs> {
        Some(EventArgs::Value(hex(self.color).into()))
    }

    leaf_control!("ColorEdit");

    properties! {
        color: Color => "Data",
        alpha: bool => "Appearance";
        events: on_change: aylis_core::Color;
        on_set: after_set
    }

    // O `#hex` recebe texto: o teclado virtual, o IME e o cursor do campo.
    fn accepts_text(&self) -> bool {
        true
    }

    fn text_caret(&self) -> Option<&dyn aylis_core::TextCaret> {
        Some(&self.edit as &dyn aylis_core::TextCaret)
    }

    fn captures_key(&self, event: &KeyEvent) -> bool {
        self.edit.captures_key(event)
    }

    fn context_menu(&mut self, ctx: &mut EventCtx<'_>, at: PointF, touch: bool) -> bool {
        self.configure_edit();
        self.edit.context_menu(ctx, at, touch)
    }

    fn hit_slop(&self) -> f32 {
        self.edit.hit_slop()
    }

    fn resized(&mut self, _ctx: &mut EventCtx<'_>) {
        self.configure_edit();
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        self.configure_edit();
        self.press = (event.button == PointerButton::Primary).then_some(event.position);
        self.edit.pointer_down(ctx, event);
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        self.edit.pointer_move(ctx, event);
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        self.edit.pointer_up(ctx, event);
        if event.button != PointerButton::Primary {
            return;
        }
        // Soltou longe de onde desceu: foi uma seleção do texto, não um clique.
        if let Some(at) = self.press.take() {
            let (dx, dy) = (event.position.x - at.x, event.position.y - at.y);
            if dx * dx + dy * dy <= 16.0 {
                self.toggle(ctx);
            }
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        self.configure_edit();
        let open = self.popup.is_some();
        let alt = event.modifiers.alt;
        match event.key {
            Key::F(4) | Key::Space => self.toggle(ctx),
            Key::Down if alt => self.open(ctx),
            Key::Up if alt && open => self.close(ctx),
            // Enter: aplica o digitado; sem nada digitado, abre ou fecha o seletor.
            Key::Enter => {
                let typed = self.edit.text != hex(self.color);
                self.commit(ctx);
                if open {
                    self.close(ctx);
                } else if !typed {
                    self.open(ctx);
                }
            }
            Key::Escape if open => self.cancel(ctx),
            Key::Escape if self.edit.text != hex(self.color) => {
                self.show();
                ctx.repaint();
            }
            _ => return self.edit.key_down(ctx, event),
        }
        ctx.set_handled();
    }

    fn text_input(&mut self, ctx: &mut EventCtx<'_>, text: &str) {
        self.configure_edit();
        self.edit.text_input(ctx, text);
    }

    fn focus_enter(&mut self, ctx: &mut EventCtx<'_>) {
        self.configure_edit();
        self.edit.focus_enter(ctx);
    }

    fn focus_exit(&mut self, ctx: &mut EventCtx<'_>) {
        // O foco foi para o menu de texto do campo: a digitação continua.
        if self.edit.menu_is_open() {
            return self.edit.focus_exit(ctx);
        }
        // O clique no seletor não tira o foco (ele não é focável); sair para outro campo
        // aplica o digitado e fecha.
        self.commit(ctx);
        self.close(ctx);
        self.edit.focus_exit(ctx);
    }

    fn notification(&mut self, freed: ComponentId) {
        // O clique fora liberou o seletor.
        if self.popup == Some(freed) {
            self.popup = None;
        }
        self.edit.notification(freed);
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let s = ctx.style;
        let r = ctx.rect;
        let radius = s.radius.max(4.0);
        canvas.fill_rect(r, radius, &Brush::Solid(ctx.theme.color("surface")));
        // O `#hex`, em monoespaçada, pelo campo de texto (cursor e seleção com o foco).
        let mut style = s.clone();
        style.font = ctx.monospace_font(style.font.size);
        self.edit.paint(canvas, &ctx.with_style(&style));
        canvas.stroke_rect(r.inflate(-0.5), radius, &Stroke::new(if ctx.state.focused { ctx.theme.color("primary") } else { ctx.theme.color("border") }, 1.0));
        let sw = RectF::new(r.x + 6.0, r.y + 6.0, r.height - 12.0, r.height - 12.0);
        canvas.fill_rect(sw, 4.0, &Brush::Solid(self.color));
        canvas.stroke_rect(sw, 4.0, &Stroke::new(ctx.theme.color("border"), 1.0));
        let chevron = if self.popup.is_some() { "chevron-up" } else { "chevron-down" };
        ctx.draw_icon(canvas, chevron, RectF::new(r.right() - 24.0, r.y + (r.height - 16.0) / 2.0, 16.0, 16.0), ctx.theme.color("text_muted"));
    }
}

impl aylis_core::Popup for ColorPicker {
    fn dies_with(&self) -> Option<ComponentId> {
        self.owner
    }

    fn closes_on_outside_press(&self) -> bool {
        self.owner.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_round_trip() {
        for c in [Color::rgb(0x21, 0x96, 0xF3), Color::rgb(255, 0, 0), Color::rgb(10, 200, 30), Color::rgb(128, 128, 128)] {
            let (h, s, v) = to_hsv(c);
            assert_eq!(from_hsv(h, s, v, 255), c);
        }
        assert_eq!(hex(Color::rgba(1, 2, 3, 4)), "#01020304");
    }

    #[test]
    fn parse_hex_takes_the_three_forms() {
        assert_eq!(parse_hex("#2196F3", false), Some(Color::rgb(0x21, 0x96, 0xF3)));
        assert_eq!(parse_hex(" 2196f3 ", false), Some(Color::rgb(0x21, 0x96, 0xF3)), "sem o #");
        assert_eq!(parse_hex("#abc", false), Some(Color::rgb(0xAA, 0xBB, 0xCC)));
        assert_eq!(parse_hex("#2196F380", true), Some(Color::rgba(0x21, 0x96, 0xF3, 0x80)));
        assert_eq!(parse_hex("#2196F380", false), None, "sem alpha, só opaca");
        assert_eq!(parse_hex("#2196F3FF", false), Some(Color::rgb(0x21, 0x96, 0xF3)));
        for bad in ["", "#", "#12", "#2196F", "#GGGGGG", "#2196F3A"] {
            assert_eq!(parse_hex(bad, true), None, "{bad}");
        }
    }
}
