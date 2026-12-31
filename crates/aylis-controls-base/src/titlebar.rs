//! TitleBar: a barra de título própria (com `border_style = custom` no form). Mostra o
//! título e os botões minimizar, maximizar/restaurar e fechar; os controles postos dentro
//! dela (botões, busca, abas) ficam à esquerda dos botões padrão. Arrastar a barra move a
//! janela e o duplo clique maximiza, como a do sistema. No Windows 11, o mouse parado no botão
//! maximizar abre o menu de layouts do próprio sistema (Snap), como na barra do Windows.
//!
//! Com `can_focus` ligado, a barra entra no Tab: as setas escolhem o botão e Enter ou Espaço o
//! apertam. Com `window_menu`, o botão direito na barra e o Alt+Espaço abrem o menu da janela do
//! sistema.

use std::cell::Cell;

use aylis_core::{
    Brush, Canvas, Color, Component, ControlBase, EventCtx, Key, KeyEvent, PaintCtx, PointF, PointerButton, PointerEvent, PropValue, RectF, Stroke,
    WindowCommand, properties,
};

use aylis_core::automation::{AccessItem, ItemAction, ItemRole};
use aylis_core::messages::t;

use crate::leaf_control;

const BUTTON: f32 = 46.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Minimize,
    Maximize,
    Close,
}

impl Part {
    fn command(self) -> WindowCommand {
        match self {
            Self::Minimize => WindowCommand::Minimize,
            Self::Maximize => WindowCommand::ToggleMaximize,
            Self::Close => WindowCommand::Close,
        }
    }
}

/// Barra de título própria.
pub struct TitleBar {
    pub base: ControlBase,
    /// Vazio: o `caption` do form.
    pub caption: String,
    /// O ícone na borda esquerda, antes dos filhos e do título: um ícone pelo nome
    /// (`material:home`), uma imagem do app pelo caminho (`images/logo.png`) ou `app`, o ícone
    /// do projeto (o da janela). Vazio: sem ícone (o padrão).
    pub icon: String,
    /// Mostra o botão minimizar.
    pub show_minimize: bool,
    /// Mostra o botão maximizar/restaurar.
    pub show_maximize: bool,
    /// Mostra o botão fechar.
    pub show_close: bool,
    /// O menu da janela do sistema (restaurar, mover, tamanho, minimizar, maximizar, fechar) no
    /// botão direito da barra e no Alt+Espaço, como na barra do Windows. Vale no Windows e no
    /// Wayland; o X11 e o macOS não deixam o app abri-lo.
    pub window_menu: bool,
    hover: Cell<Option<Part>>,
    pressed: Cell<Option<Part>>,
    /// O botão escolhido pelo teclado (a posição entre os visíveis).
    focus: usize,
}

impl Default for TitleBar {
    fn default() -> Self {
        let mut base = ControlBase::new(400.0, 36.0);
        base.set_align(aylis_core::Align::Top);
        let mut bar = Self {
            base,
            caption: String::new(),
            icon: String::new(),
            show_minimize: true,
            show_maximize: true,
            show_close: true,
            window_menu: false,
            hover: Cell::new(None),
            pressed: Cell::new(None),
            focus: 0,
        };
        bar.sync_padding();
        bar
    }
}

impl TitleBar {
    /// Os botões padrão visíveis, da esquerda para a direita, com o retângulo de cada um.
    fn buttons(&self, r: RectF) -> Vec<(Part, RectF)> {
        let parts: Vec<Part> = [(Part::Minimize, self.show_minimize), (Part::Maximize, self.show_maximize), (Part::Close, self.show_close)]
            .into_iter()
            .filter(|(_, on)| *on)
            .map(|(p, _)| p)
            .collect();
        let start = r.right() - BUTTON * parts.len() as f32;
        parts.into_iter().enumerate().map(|(i, p)| (p, RectF::new(start + BUTTON * i as f32, r.y, BUTTON, r.height))).collect()
    }

    fn part_at(&self, p: PointF) -> Option<Part> {
        let r = RectF::from_size(self.base.bounds().size());
        self.buttons(r).into_iter().find(|(_, b)| b.contains(p)).map(|(part, _)| part)
    }

    /// Diz ao `Ui` onde fica o botão maximizar (no lugar da barra): a plataforma o entrega ao
    /// sistema como o botão da janela, e no Windows 11 o mouse parado nele abre o menu de
    /// layouts (Snap), como na barra do sistema.
    fn report_maximize(&self, ctx: &mut EventCtx<'_>) {
        let r = RectF::from_size(self.base.bounds().size());
        let rect = self.buttons(r).into_iter().find(|(p, _)| *p == Part::Maximize).map(|(_, b)| b);
        ctx.ui.set_maximize_button(ctx.id, rect);
    }

    /// Pede à janela o menu do sistema no ponto `at` da barra.
    fn open_window_menu(&self, ctx: &mut EventCtx<'_>, at: PointF) {
        let b = self.base.bounds();
        let p = ctx.ui.to_form(ctx.id, RectF::new(b.x + at.x, b.y + at.y, 0.0, 0.0));
        ctx.ui.window_command(ctx.id, WindowCommand::ShowMenu(p.x.round() as i32, p.y.round() as i32));
    }

    /// O lado do ícone, quadrado, da altura do texto com folga, na altura `height` da barra.
    fn icon_side(height: f32) -> f32 {
        (height - 16.0).clamp(12.0, 20.0)
    }

    /// Os filhos (botões próprios) não invadem os botões padrão.
    fn sync_padding(&mut self) {
        let n = [self.show_minimize, self.show_maximize, self.show_close].iter().filter(|b| **b).count();
        let p = self.base.padding();
        self.base.set_padding([p.left, p.top, BUTTON * n as f32 + 4.0, p.bottom]);
    }
}

/// Os três botões para o leitor de tela.
impl aylis_core::AccessibleItems for TitleBar {
    fn access_items(&self, ui: &aylis_core::Ui, id: aylis_core::ComponentId) -> Vec<AccessItem> {
        let maximized = ui.is_maximized(ui.root_of(id));
        self.buttons(RectF::from_size(self.base.bounds().size()))
            .into_iter()
            .map(|(part, rect)| {
                let name = match part {
                    Part::Minimize => "Minimizar",
                    Part::Maximize if maximized => "Restaurar",
                    Part::Maximize => "Maximizar",
                    Part::Close => "Fechar",
                };
                AccessItem::new(ItemRole::Button, t(name)).rect(rect)
            })
            .collect()
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: ItemAction) -> bool {
        let Some((part, _)) = self.buttons(RectF::from_size(self.base.bounds().size())).into_iter().nth(index) else { return false };
        ctx.ui.window_command(ctx.id, part.command());
        true
    }
}

impl aylis_core::LayoutHooks for TitleBar {
    /// O lugar do ícone antes dos filhos.
    fn content_inset(&self, size: aylis_core::SizeF) -> aylis_core::Bounds {
        if self.icon.trim().is_empty() {
            return aylis_core::Bounds::ZERO;
        }
        aylis_core::Bounds::new(12.0 + Self::icon_side(size.height) + 8.0, 0.0, 0.0, 0.0)
    }
}

impl Component for TitleBar {
    leaf_control!("TitleBar");

    properties! {
        caption: String => "Appearance",
        icon: String => "Appearance",
        show_minimize: bool => "Appearance",
        show_maximize: bool => "Appearance",
        show_close: bool => "Appearance",
        window_menu: bool => "Behavior"
    }

    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    /// As setas, Home e End escolhem o botão; Enter ou Espaço o apertam.
    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let ours = ctx.ui.focused(ctx.ui.root_of(ctx.id)) == Some(ctx.id);
        let parts = self.buttons(RectF::from_size(self.base.bounds().size()));
        let m = event.modifiers;
        if !ours || parts.is_empty() || m.ctrl || m.alt || m.meta {
            return;
        }
        let last = parts.len() - 1;
        self.focus = self.focus.min(last);
        match event.key {
            Key::Left => self.focus = self.focus.saturating_sub(1),
            Key::Right => self.focus = (self.focus + 1).min(last),
            Key::Home => self.focus = 0,
            Key::End => self.focus = last,
            Key::Enter | Key::Space if !event.repeat => ctx.ui.window_command(ctx.id, parts[self.focus].0.command()),
            _ => return,
        }
        ctx.repaint();
        ctx.set_handled();
    }

    /// Alt+Espaço: o menu da janela, no canto da barra.
    fn shortcut(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let m = event.modifiers;
        if self.window_menu && event.key == Key::Space && m.alt && !m.ctrl && !m.shift && !m.meta {
            let size = self.base.bounds().size();
            self.open_window_menu(ctx, PointF::new(0.0, size.height));
            ctx.set_handled();
        }
    }

    fn layout_hooks(&self) -> Option<&dyn aylis_core::LayoutHooks> {
        Some(self)
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, _name: &str) {
        self.sync_padding();
        self.report_maximize(ctx);
        ctx.invalidate();
    }

    fn resized(&mut self, ctx: &mut EventCtx<'_>) {
        self.report_maximize(ctx);
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let part = self.part_at(event.position);
        if part != self.hover.get() {
            self.hover.set(part);
            ctx.repaint();
        }
    }

    fn pointer_leave(&mut self, ctx: &mut EventCtx<'_>) {
        self.hover.set(None);
        self.pressed.set(None);
        ctx.repaint();
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        // O menu abre ao soltar, e só se apertou aqui (nos botões, não).
        if event.button != PointerButton::Primary {
            return;
        }
        if let Some(part) = self.part_at(event.position) {
            self.pressed.set(Some(part));
            ctx.repaint();
        } else if event.click_count == 2 && self.show_maximize {
            ctx.ui.window_command(ctx.id, WindowCommand::ToggleMaximize);
        } else {
            ctx.ui.window_command(ctx.id, WindowCommand::StartDrag);
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let inside = RectF::from_size(self.base.bounds().size()).contains(event.position);
        if event.button == PointerButton::Secondary && self.window_menu && inside && self.part_at(event.position).is_none() {
            return self.open_window_menu(ctx, event.position);
        }
        if let Some(part) = self.pressed.take().filter(|&p| Some(p) == self.part_at(event.position)) {
            ctx.ui.window_command(ctx.id, part.command());
        }
        ctx.repaint();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let theme = ctx.theme;
        let fill = if ctx.style.fill.a > 0 { ctx.style.fill } else { theme.color("surface") };
        canvas.fill_rect(r, 0.0, &Brush::Solid(fill));
        let text_color = theme.color("text");
        // O título: o próprio ou o do form.
        let root = ctx.ui.root_of(ctx.id);
        let caption = if self.caption.is_empty() {
            match ctx.ui.get_prop(root, "caption") {
                Ok(PropValue::String(c)) => c,
                _ => String::new(),
            }
        } else {
            self.caption.clone()
        };
        let buttons = self.buttons(r);
        let first = buttons.first().map_or(r.right(), |(_, b)| b.x);
        let mut t = ctx.text_style();
        t.color = text_color;
        // O ícone na borda esquerda (os filhos ficam depois dele: o `content_inset`), os filhos
        // (botões próprios, partes do título) e o título depois deles.
        let mut left = r.x + self.base.padding().left + 12.0;
        let icon = self.icon.trim();
        if !icon.is_empty() {
            let side = Self::icon_side(r.height);
            let at = RectF::new(left, r.y + (r.height - side) / 2.0, side, side);
            let image = if icon == "app" {
                ctx.ui.app_icon()
            } else if ctx.ui.icon(icon).is_none() {
                ctx.resource_image(icon)
            } else {
                None
            };
            match image {
                Some(image) => {
                    let size = canvas.image_size(&image).unwrap_or(aylis_core::SizeF::new(side, side));
                    canvas.draw_image(&image, RectF::new(0.0, 0.0, size.width, size.height), at, 1.0);
                }
                None if icon != "app" => ctx.draw_icon(canvas, icon, at, text_color),
                None => {}
            }
            left = at.right() + 8.0;
        }
        let after_children = ctx.ui.children(ctx.id).iter().filter_map(|&c| ctx.ui.laid_out_bounds(c)).map(|b| b.right() + 12.0).fold(left, f32::max);
        canvas.draw_text(&ctx.ui.tr(&caption), RectF::new(after_children, r.y, (first - after_children - 8.0).max(0.0), r.height), &t);
        let maximized = ctx.ui.is_maximized(root);
        let focused = buttons.get(self.focus.min(buttons.len().saturating_sub(1))).map(|(p, _)| *p);
        for (part, b) in buttons {
            let hover = self.hover.get() == Some(part);
            let pressed = self.pressed.get() == Some(part);
            let red = part == Part::Close && (hover || pressed);
            // O vermelho do × é o da barra do sistema; o tema troca pelos tokens `window_close`,
            // `window_close_pressed` e `on_window_close`.
            let token = |name: &str, fallback: Color| ctx.theme.colors.get(name).copied().unwrap_or(fallback);
            if red {
                canvas.fill_rect(b, 0.0, &Brush::Solid(if pressed { token("window_close_pressed", Color::rgb(0xF1, 0x70, 0x7A)) } else { token("window_close", Color::rgb(0xC4, 0x2B, 0x1C)) }));
            } else if hover || pressed {
                canvas.fill_rect(b, 0.0, &Brush::Solid(text_color.with_opacity(if pressed { 0.14 } else { 0.08 })));
            }
            if ctx.state.focused && focused == Some(part) {
                canvas.stroke_rect(b.inflate(-3.0), 4.0, &Stroke::new(theme.color("focus_ring"), 2.0));
            }
            let stroke = Stroke::new(if red { token("on_window_close", Color::WHITE) } else { text_color }, 1.0);
            let c = PointF::new(b.x + b.width / 2.0, b.y + b.height / 2.0);
            match part {
                Part::Minimize => canvas.draw_line(PointF::new(c.x - 5.0, c.y), PointF::new(c.x + 5.0, c.y), &stroke),
                Part::Maximize if maximized => {
                    // Restaurar: dois quadrados.
                    canvas.stroke_rect(RectF::new(c.x - 5.0, c.y - 3.0, 8.0, 8.0), 1.0, &stroke);
                    canvas.draw_line(PointF::new(c.x - 3.0, c.y - 5.0), PointF::new(c.x + 5.0, c.y - 5.0), &stroke);
                    canvas.draw_line(PointF::new(c.x + 5.0, c.y - 5.0), PointF::new(c.x + 5.0, c.y + 3.0), &stroke);
                }
                Part::Maximize => canvas.stroke_rect(RectF::new(c.x - 5.0, c.y - 5.0, 10.0, 10.0), 1.0, &stroke),
                Part::Close => {
                    canvas.draw_line(PointF::new(c.x - 5.0, c.y - 5.0), PointF::new(c.x + 5.0, c.y + 5.0), &stroke);
                    canvas.draw_line(PointF::new(c.x + 5.0, c.y - 5.0), PointF::new(c.x - 5.0, c.y + 5.0), &stroke);
                }
            }
        }
    }
}
