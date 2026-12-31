//! Controles de marcar: CheckBox, RadioButton e Switch.
//!
//! Os três guardam `checked` também no estado do controle (`state.checked`), então o
//! tema (estilo `checked`) e as animações com `trigger: checked` funcionam sozinhos.

use aylis_core::{
    Canvas, Component, ControlBase, CursorShape, EventArgs, EventCtx, Key, KeyEvent, PaintCtx, PropEnum, RectF, TextAlign,
    properties,
};

use crate::leaf_control;

const GAP: f32 = 8.0;

fn toggle_base(width: f32) -> ControlBase {
    let mut base = ControlBase::new(width, 24.0);
    base.set_can_focus(true).set_cursor(CursorShape::Pointer);
    base
}

/// Espaço também clica (Enter fica para o botão padrão do form).
pub(crate) fn space_clicks(component: &mut dyn Component, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
    if event.key == Key::Space && !event.repeat {
        component.click(ctx);
        ctx.set_handled();
    }
}

/// Rótulo à direita da marca.
fn paint_caption(canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, text: &str, left: f32) {
    let mut style = ctx.text_style();
    style.h_align = TextAlign::Leading;
    let r = ctx.rect;
    // "&Aceito": Alt+A marca (o & some e a letra fica sublinhada).
    let (text, at) = crate::mnemonic::caption(text);
    crate::mnemonic::draw_text(canvas, &text, at, RectF::new(left, 0.0, (r.width - left).max(0.0), r.height), &style);
}

/// A largura de uma marca com o texto ao lado: a marca, o vão e o texto (o `auto_size` do
/// CheckBox e do RadioButton; C21 do Tabernáculo).
fn caption_width(ui: &aylis_core::Ui, id: aylis_core::ComponentId, text: &str, side: f32) -> f32 {
    let (plain, _) = crate::mnemonic::caption(text);
    if plain.is_empty() {
        return side + 2.0;
    }
    let style = aylis_core::TextStyle { font: ui.font_of(id), ..Default::default() };
    (1.0 + side + GAP + ui.measure_text(&plain, &style).width + 1.0).ceil()
}

fn mark_rect(ctx: &PaintCtx<'_>, width: f32, height: f32) -> RectF {
    RectF::new(1.0, ((ctx.rect.height - height) / 2.0).round(), width, height)
}

// ---------------------------------------------------------------------------

/// O estado de um [`CheckBox`] (a propriedade `state`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckState {
    /// Desmarcado.
    #[default]
    Unchecked,
    /// Marcado.
    Checked,
    /// Nem um, nem outro: parte dos itens marcada, ou sem resposta. O `checked` lê falso.
    Grayed,
}

impl PropEnum for CheckState {
    const NAMES: &'static [&'static str] = &["unchecked", "checked", "grayed"];

    fn from_index(index: usize) -> Option<Self> {
        [Self::Unchecked, Self::Checked, Self::Grayed].get(index).copied()
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// Caixa de marcação.
///
/// O terceiro estado (o "marcar todos" com só uma parte marcada, a pergunta sem resposta) é o
/// `grayed`: a caixa mostra um traço e o `checked` lê falso. O código lê e muda os três pelo
/// `state`; com `allow_grayed`, o clique também passa por ele (desmarcada, marcada, traço).
pub struct CheckBox {
    pub base: ControlBase,
    /// O texto ao lado da caixinha.
    pub text: String,
    /// Marcada.
    pub checked: bool,
    /// O terceiro estado, com o traço no lugar da marca: marcar ou desmarcar sai dele. É o que o
    /// form guarda; mudado pelo código, não dispara o `on_change` (o `state` dispara).
    pub grayed: bool,
    /// O clique passa também pelo terceiro estado: desmarcada, marcada e o traço.
    pub allow_grayed: bool,
    /// Lado da caixinha (0 = o do visual do tema).
    pub box_size: f32,
    /// O estado mudou pelo `state`: falta o `on_change`.
    changed: bool,
}

impl Default for CheckBox {
    fn default() -> Self {
        Self { base: toggle_base(160.0), text: String::new(), checked: false, grayed: false, allow_grayed: false, box_size: 0.0, changed: false }
    }
}

impl CheckBox {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into(), ..Default::default() }
    }

    /// O estado de agora: desmarcada, marcada ou o traço.
    pub fn check_state(&self) -> CheckState {
        match (self.checked, self.grayed) {
            (true, _) => CheckState::Checked,
            (_, true) => CheckState::Grayed,
            _ => CheckState::Unchecked,
        }
    }

    /// Muda o estado (o mesmo que gravar o `state`).
    pub fn set_check_state(&mut self, state: CheckState) {
        self.changed |= state != self.check_state();
        self.checked = state == CheckState::Checked;
        self.grayed = state == CheckState::Grayed;
        self.base.state_mut().checked = state != CheckState::Unchecked;
    }

    fn sync(&mut self, name: &str) {
        match name {
            // Marcar e desmarcar saem do traço.
            "checked" => self.grayed = false,
            "grayed" if self.grayed => self.checked = false,
            _ => {}
        }
        // O traço usa a caixa do estado marcado do tema.
        self.base.state_mut().checked = self.check_state() != CheckState::Unchecked;
    }
}

impl Component for CheckBox {
    fn layout_hooks(&self) -> Option<&dyn aylis_core::LayoutHooks> {
        Some(self)
    }

    // O valor só muda a pintura: não refaz o layout da tela.
    fn paint_only_property(&self, name: &str) -> bool {
        matches!(name, "checked" | "grayed" | "state")
    }

    leaf_control!("CheckBox");

    fn checked_state(&self) -> Option<bool> {
        Some(self.checked)
    }

    fn mnemonic_text(&self) -> Option<&str> {
        Some(&self.text)
    }

    // Sem fundo: o `fill` próprio vira o fundo do controle.
    fn transparent_background(&self) -> bool {
        true
    }

    properties! {
        text: String => "Appearance",
        checked: bool => "Data",
        grayed: bool => "Data",
        allow_grayed: bool => "Behavior",
        box_size: f32 => "Appearance";
        events: on_change: bool;
        computed: state: CheckState => check_state / set_check_state;
        on_set: sync
    }

    /// O `checked` mudado pelo código já dispara o `on_change`; o `state`, aqui.
    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if matches!(name, "checked" | "grayed") {
            // Sair do traço com o `checked` já falso não conta como mudança para o núcleo.
            ctx.repaint();
        }
        if std::mem::take(&mut self.changed) && ctx.ui.change_events_enabled() {
            ctx.fire("on_change", EventArgs::Value(self.checked.into()));
        }
    }

    /// Passa ao estado seguinte (inverte a marca; com `allow_grayed`, os três), dispara
    /// `on_change` e depois `on_click`.
    fn click(&mut self, ctx: &mut EventCtx<'_>) {
        self.set_check_state(match self.check_state() {
            CheckState::Unchecked => CheckState::Checked,
            CheckState::Checked if self.allow_grayed => CheckState::Grayed,
            CheckState::Checked => CheckState::Unchecked,
            // O traço posto pelo código (o "marcar todos" com uma parte): o clique marca.
            CheckState::Grayed if !self.allow_grayed => CheckState::Checked,
            CheckState::Grayed => CheckState::Unchecked,
        });
        self.changed = false;
        ctx.fire("on_change", EventArgs::Value(self.checked.into()));
        ctx.fire("on_click", EventArgs::None);
        ctx.repaint();
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        space_clicks(self, ctx, event);
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let side = if self.box_size > 0.0 { self.box_size } else { crate::looks::mark_size(ctx.look()) };
        let b = mark_rect(ctx, side, side);
        if self.check_state() == CheckState::Grayed {
            crate::looks::paint_check_grayed(canvas, ctx, b);
        } else {
            crate::looks::paint_check(canvas, ctx, b, self.checked);
        }
        paint_caption(canvas, ctx, &self.text, side + GAP);
    }
}

impl aylis_core::LayoutHooks for CheckBox {
    /// `auto_size`: uma linha de texto (ou a caixinha, se for maior).
    fn auto_height(&self, ui: &aylis_core::Ui, id: aylis_core::ComponentId, _width: f32) -> Option<f32> {
        let style = aylis_core::TextStyle { font: ui.font_of(id), ..Default::default() };
        Some(ui.measure_text("Ág", &style).height.max(self.box_size))
    }

    fn auto_width(&self, ui: &aylis_core::Ui, id: aylis_core::ComponentId) -> Option<f32> {
        let side = if self.box_size > 0.0 { self.box_size } else { crate::looks::mark_size(ui.theme().look) };
        Some(caption_width(ui, id, &self.text, side))
    }
}

// ---------------------------------------------------------------------------

/// Opção exclusiva. Ao ser clicado, desmarca os irmãos (mesmo
/// pai) que tenham o mesmo `group`.
pub struct RadioButton {
    pub base: ControlBase,
    /// O texto ao lado da bolinha.
    pub text: String,
    /// Escolhida; marcar desmarca as outras do mesmo `group` no mesmo pai.
    pub checked: bool,
    /// O nome do grupo: só uma opção por grupo (no mesmo pai) fica marcada. Vazio é um grupo
    /// também.
    pub group: String,
}

impl Default for RadioButton {
    fn default() -> Self {
        Self { base: toggle_base(160.0), text: String::new(), checked: false, group: String::new() }
    }
}

impl RadioButton {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into(), ..Default::default() }
    }

    /// Desmarca os irmãos do mesmo `group` (no mesmo pai), cada um com o seu `on_change(false)`.
    fn uncheck_others(&self, ctx: &mut EventCtx<'_>) {
        let Some(parent) = ctx.ui.parent(ctx.id) else { return };
        for sibling in ctx.ui.children(parent).to_vec() {
            let same_group = ctx.ui.get::<RadioButton>(sibling).is_some_and(|r| r.checked && r.group == self.group);
            if sibling != ctx.id && same_group {
                let _ = ctx.ui.set_prop_quiet(sibling, "checked", false);
                ctx.ui.queue_event(sibling, "on_change", EventArgs::Value(false.into()));
            }
        }
    }

    fn sync(&mut self, _name: &str) {
        self.base.state_mut().checked = self.checked;
    }
}

impl Component for RadioButton {
    fn layout_hooks(&self) -> Option<&dyn aylis_core::LayoutHooks> {
        Some(self)
    }

    // O valor só muda a pintura: não refaz o layout da tela.
    fn paint_only_property(&self, name: &str) -> bool {
        matches!(name, "checked")
    }

    leaf_control!("RadioButton");

    fn checked_state(&self) -> Option<bool> {
        Some(self.checked)
    }

    fn mnemonic_text(&self) -> Option<&str> {
        Some(&self.text)
    }

    // Sem fundo: o `fill` próprio vira o fundo do controle.
    fn transparent_background(&self) -> bool {
        true
    }

    properties! {
        text: String => "Appearance",
        checked: bool => "Data",
        group: String => "Behavior";
        events: on_change: bool;
        on_set: sync
    }

    fn click(&mut self, ctx: &mut EventCtx<'_>) {
        if !self.checked {
            self.checked = true;
            self.sync("checked");
            ctx.fire("on_change", EventArgs::Value(true.into()));
            self.uncheck_others(ctx);
        }
        ctx.fire("on_click", EventArgs::None);
        ctx.repaint();
    }

    // Marcado pelo código (o acesso tipado, o Inspetor, o form que traz dois marcados): os
    // outros do grupo desmarcam como no clique.
    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if name == "checked" && self.checked {
            self.uncheck_others(ctx);
        }
    }

    // O Tab entra no grupo uma vez, pelo marcado (sem marcado, pelo primeiro); as setas andam
    // dentro, como nos grupos de opções do sistema e dos navegadores.
    fn tab_group_leader(&self, ui: &aylis_core::Ui, id: aylis_core::ComponentId) -> Option<aylis_core::ComponentId> {
        let parent = ui.parent(id)?;
        let usable = |c: aylis_core::ComponentId| ui.control(c).is_some_and(|cb| cb.visible() && cb.enabled() && cb.can_focus() && cb.tab_stop());
        let group: Vec<(aylis_core::ComponentId, bool)> = ui
            .children(parent)
            .iter()
            .copied()
            .filter_map(|c| {
                if c == id {
                    return Some((c, self.checked));
                }
                ui.get::<RadioButton>(c).filter(|r| r.group == self.group && usable(c)).map(|r| (c, r.checked))
            })
            .collect();
        group.iter().find(|(_, on)| *on).or(group.first()).map(|(c, _)| *c)
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        // As setas passam ao rádio seguinte (ou anterior) do grupo, dando a volta, e marcam
        // esse: como nos grupos de rádio do sistema (o caminho de quem usa só o teclado).
        let step = match event.key {
            Key::Down | Key::Right => 1isize,
            Key::Up | Key::Left => -1,
            _ => return space_clicks(self, ctx, event),
        };
        let Some(parent) = ctx.ui.parent(ctx.id) else { return };
        let group: Vec<aylis_core::ComponentId> = ctx
            .ui
            .children(parent)
            .iter()
            .copied()
            .filter(|&c| c == ctx.id || (ctx.ui.get::<RadioButton>(c).is_some_and(|r| r.group == self.group) && ctx.ui.control(c).is_some_and(|cb| cb.visible() && cb.enabled())))
            .collect();
        let Some(at) = group.iter().position(|&c| c == ctx.id) else { return };
        if group.len() < 2 {
            return;
        }
        let next = group[(at as isize + step).rem_euclid(group.len() as isize) as usize];
        ctx.ui.set_focus(next);
        ctx.ui.click(next);
        // Este está fora do `Ui` enquanto trata a tecla: o clique do outro não o desmarca.
        if self.checked && ctx.ui.get::<RadioButton>(next).is_some_and(|r| r.checked) {
            self.checked = false;
            self.sync("checked");
            ctx.fire("on_change", EventArgs::Value(false.into()));
            ctx.repaint();
        }
        ctx.set_handled();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let side = crate::looks::mark_size(ctx.look());
        let b = mark_rect(ctx, side, side);
        crate::looks::paint_radio(canvas, ctx, b, self.checked);
        paint_caption(canvas, ctx, &self.text, side + GAP);
    }
}

impl aylis_core::LayoutHooks for RadioButton {
    /// `auto_size`: uma linha de texto (ou a bolinha, se for maior).
    fn auto_height(&self, ui: &aylis_core::Ui, id: aylis_core::ComponentId, _width: f32) -> Option<f32> {
        let style = aylis_core::TextStyle { font: ui.font_of(id), ..Default::default() };
        Some(ui.measure_text("Ág", &style).height.max(crate::looks::mark_size(ui.theme().look)))
    }

    fn auto_width(&self, ui: &aylis_core::Ui, id: aylis_core::ComponentId) -> Option<f32> {
        Some(caption_width(ui, id, &self.text, crate::looks::mark_size(ui.theme().look)))
    }
}

// ---------------------------------------------------------------------------

/// Chave liga/desliga. A bolinha desliza quando muda; o trilho muda
/// de cor pela transição do tema.
pub struct Switch {
    pub base: ControlBase,
    /// O texto ao lado da chave.
    pub text: String,
    /// Ligada.
    pub checked: bool,
    toggled_at: f64,
}

impl Default for Switch {
    fn default() -> Self {
        Self { base: toggle_base(180.0), text: String::new(), checked: false, toggled_at: f64::NEG_INFINITY }
    }
}

impl Switch {
    const SLIDE: f64 = 0.18;

    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into(), ..Default::default() }
    }

    fn sync(&mut self, _name: &str) {
        self.base.state_mut().checked = self.checked;
    }
}

impl Component for Switch {
    // O valor só muda a pintura: não refaz o layout da tela.
    fn paint_only_property(&self, name: &str) -> bool {
        matches!(name, "checked")
    }

    leaf_control!("Switch");

    fn layout_hooks(&self) -> Option<&dyn aylis_core::LayoutHooks> {
        Some(self)
    }

    fn checked_state(&self) -> Option<bool> {
        Some(self.checked)
    }

    fn mnemonic_text(&self) -> Option<&str> {
        Some(&self.text)
    }

    properties! {
        text: String => "Appearance",
        checked: bool => "Data";
        events: on_change: bool;
        on_set: sync
    }

    fn click(&mut self, ctx: &mut EventCtx<'_>) {
        self.checked = !self.checked;
        self.sync("checked");
        self.toggled_at = ctx.ui.time();
        ctx.fire("on_change", EventArgs::Value(self.checked.into()));
        ctx.fire("on_click", EventArgs::None);
        ctx.repaint();
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        space_clicks(self, ctx, event);
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let (w, h) = crate::looks::switch_track(ctx.look());
        // Cabe na altura do controle (mantendo a proporção do trilho).
        let k = (ctx.rect.height / h).min(1.0);
        let (w, h) = (w * k, h * k);
        let track = mark_rect(ctx, w, h);

        // Posição da bolinha: desliza nos primeiros instantes depois da troca.
        let elapsed = ((ctx.time - self.toggled_at) / Self::SLIDE) as f32;
        let progress = if elapsed < 1.0 {
            ctx.request_frame();
            aylis_core::Easing::OutCubic.apply(elapsed.max(0.0))
        } else {
            1.0
        };
        // 0 = desligado (esquerda), 1 = ligado (direita).
        let position = if self.checked { progress } else { 1.0 - progress };
        crate::looks::paint_switch(canvas, ctx, track, position, self.checked);
        paint_caption(canvas, ctx, &self.text, w + GAP + 2.0);
    }
}

impl aylis_core::LayoutHooks for Switch {
    /// `auto_size`: uma linha de texto (ou o trilho, se for maior).
    fn auto_height(&self, ui: &aylis_core::Ui, id: aylis_core::ComponentId, _width: f32) -> Option<f32> {
        let style = aylis_core::TextStyle { font: ui.font_of(id), ..Default::default() };
        Some(ui.measure_text("Ág", &style).height.max(crate::looks::switch_track(ui.theme().look).1))
    }

    fn auto_width(&self, ui: &aylis_core::Ui, id: aylis_core::ComponentId) -> Option<f32> {
        // O texto começa depois do trilho e de mais 1 ponto (veja `paint`).
        Some(caption_width(ui, id, &self.text, crate::looks::switch_track(ui.theme().look).0 + 1.0))
    }
}
