//! O modo modal e a animação das folhas (a gaveta, o `BottomSheet`, o `SideSheet`): com `modal`,
//! a folha aberta sai do lugar dela no layout e fica por cima do form inteiro, encaixada no mesmo
//! lado, dentro de um véu que escurece o resto e segura o mouse e o foco. Fechada, volta ao pai e
//! à posição de antes. Com `animated`, ela entra e sai deslizando.

use aylis_core::{Align, Brush, Canvas, Color, Component, ComponentId, ControlBase, EventCtx, PaintCtx, PointerEvent, RectF, TRANSITION_MS, Transition, Ui};

use crate::leaf_control;

/// O que a folha faz com o próprio tamanho e a visibilidade em cada passo.
pub(crate) enum SheetStep {
    /// Vai sair deslizando: aparece com o tamanho de aberta até o fim da saída.
    Leaving,
    /// Entrou ou terminou de sair: o tamanho e a visibilidade do `open`.
    Settled,
}

/// O que a folha pede ([`changed`]).
#[derive(Clone, Copy)]
pub(crate) struct Sheet {
    pub open: bool,
    pub modal: bool,
    pub animated: bool,
}

/// O `open`, o `modal` ou o `animated` da folha mudou: o resto (sair do lugar, o véu, o deslize)
/// é feito logo depois, com ela de volta à árvore. Sem `modal` nem `animated` (e fora do véu),
/// nada: ela só aparece e some, como sempre. `opened`: foi o `open` que mudou (desliza).
pub(crate) fn changed(ctx: &mut EventCtx<'_>, base: &mut ControlBase, sheet: Sheet, opened: bool) {
    let lifted = veil_of(ctx.ui, ctx.id).is_some();
    if ctx.ui.design_mode() || !(sheet.modal || sheet.animated || lifted) {
        return;
    }
    // Sem piscar no lugar de antes até o próximo passo.
    if !lifted && sheet.open {
        base.set_visible(false);
    }
    let (id, slide) = (ctx.id, sheet.animated && opened);
    ctx.ui.poster().post(move |ui| apply(ui, id, slide));
}

/// O véu em que a folha está, com `modal`.
fn veil_of(ui: &Ui, sheet: ComponentId) -> Option<ComponentId> {
    ui.parent(sheet).filter(|&p| ui.get::<SheetVeil>(p).is_some())
}

/// Para que lado a folha entra (e sai, no contrário): o do encaixe dela.
fn entrance(ui: &Ui, sheet: ComponentId) -> Transition {
    match ui.control(sheet).map(|cb| cb.align()) {
        Some(Align::Left | Align::MostLeft) => Transition::SlideRight,
        Some(Align::Right | Align::MostRight) => Transition::SlideLeft,
        Some(Align::Top | Align::MostTop) => Transition::SlideDown,
        _ => Transition::SlideUp,
    }
}

fn apply(ui: &mut Ui, sheet: ComponentId, slide: bool) {
    if !ui.contains(sheet) {
        return;
    }
    let on = |ui: &Ui, name: &str| ui.get_prop(sheet, name).ok().and_then(|v| v.to_bool().ok()).unwrap_or(false);
    let (open, modal) = (on(ui, "open"), on(ui, "modal"));
    let veil = veil_of(ui, sheet);
    if open {
        let veil = match (modal, veil) {
            (true, None) => lift(ui, sheet),
            (false, Some(veil)) => {
                put_back(ui, sheet, veil);
                None
            }
            (_, veil) => veil,
        };
        ui.send_message(sheet, &SheetStep::Settled);
        if slide {
            ui.invalidate_form(sheet);
            ui.update_layout();
            let kind = entrance(ui, sheet);
            ui.transition(None, Some(sheet), kind, TRANSITION_MS);
        }
        if let Some(veil) = veil {
            shade(ui, veil, false, slide);
        }
        ui.invalidate_form(sheet);
        return;
    }
    if slide {
        ui.send_message(sheet, &SheetStep::Leaving);
        ui.invalidate_form(sheet);
        ui.update_layout();
        let kind = entrance(ui, sheet).reversed();
        ui.transition(Some(sheet), None, kind, TRANSITION_MS);
        if let Some(veil) = veil.filter(|_| ui.in_transition(sheet)) {
            shade(ui, veil, true, true);
            return; // o véu devolve a folha no fim da saída
        }
    }
    if let Some(veil) = veil {
        put_back(ui, sheet, veil);
    }
    if !ui.in_transition(sheet) {
        ui.send_message(sheet, &SheetStep::Settled);
    }
    ui.invalidate_form(sheet);
}

/// Tira a folha do lugar dela e a põe num véu novo, por cima do form. O nome e os handlers
/// continuam os do lugar declarado (o escopo de origem, como no `Popover`).
fn lift(ui: &mut Ui, sheet: ComponentId) -> Option<ComponentId> {
    let home = ui.parent(sheet)?;
    let index = ui.children(home).iter().position(|&c| c == sheet).unwrap_or(0);
    let root = ui.root_of(home);
    let focus_before = ui.focused(root);
    let origin_set = ui.origin_scope(sheet).is_none();
    let size = ui.control(root).map(|cb| cb.inner_size()).unwrap_or_default();
    let mut veil = SheetVeil { base: ControlBase::new(size.width, size.height), sheet, home, index, origin_set, focus_before, shade: 1.0, closing: false, since: None };
    let all = aylis_core::Anchors::LEFT.union(aylis_core::Anchors::TOP).union(aylis_core::Anchors::RIGHT).union(aylis_core::Anchors::BOTTOM);
    veil.base.set_rect(0.0, 0.0, size.width, size.height).set_anchors(all);
    let veil = ui.add(veil, root);
    if origin_set {
        ui.set_origin_scope(sheet, Some(home));
    }
    if ui.set_parent(sheet, Some(veil)).is_err() {
        if origin_set {
            ui.set_origin_scope(sheet, None);
        }
        ui.free(veil);
        return None;
    }
    ui.set_modal_layer(veil, true);
    // O foco entra na folha; sem nada que o receba nela, sai do que ficou atrás do véu.
    match ui.tab_order(root).into_iter().find(|&c| c == sheet || ui.is_ancestor(sheet, c)) {
        Some(first) => {
            ui.set_focus(first);
        }
        None => ui.clear_focus(root),
    }
    Some(veil)
}

/// Devolve a folha ao pai e à posição de antes e libera o véu.
fn put_back(ui: &mut Ui, sheet: ComponentId, veil: ComponentId) {
    let Some((home, index, origin_set, focus_before)) = ui.get::<SheetVeil>(veil).map(|v| (v.home, v.index, v.origin_set, v.focus_before)) else { return };
    let root = ui.root_of(veil);
    let had_focus = ui.focused(root).is_none_or(|f| f == sheet || ui.is_ancestor(sheet, f));
    ui.set_modal_layer(veil, false);
    let _ = ui.set_parent(sheet, Some(home));
    let _ = ui.set_child_index(sheet, index);
    if origin_set {
        ui.set_origin_scope(sheet, None);
    }
    ui.free(veil);
    if let Some(before) = focus_before.filter(|&f| had_focus && ui.contains(f)) {
        ui.return_focus(before);
    }
}

/// O véu escurece (ou clareia, `closing`), aos poucos com `slide`.
fn shade(ui: &mut Ui, veil: ComponentId, closing: bool, slide: bool) {
    let slide = slide && !ui.reduced_motion();
    if let Some(v) = ui.get_mut::<SheetVeil>(veil) {
        v.closing = closing;
        v.since = None;
        v.shade = if closing || slide { v.shade } else { 1.0 };
        if slide && !closing {
            v.shade = 0.0;
        }
    }
    if slide {
        ui.request_frames(veil);
    }
    ui.damage(veil);
}

/// O fundo escurecido de uma folha modal: cobre o form, com a folha dentro. O clique nele não
/// passa para trás (com `light_dismiss`, o serviço de popup fecha a folha). A cor é a do estilo
/// `ModalVeil` do tema, como no modal de contêiner.
struct SheetVeil {
    base: ControlBase,
    sheet: ComponentId,
    /// De onde a folha veio (o pai e a posição).
    home: ComponentId,
    index: usize,
    origin_set: bool,
    focus_before: Option<ComponentId>,
    /// Quanto escureceu, de 0 a 1.
    shade: f32,
    closing: bool,
    since: Option<f64>,
}

impl Component for SheetVeil {
    leaf_control!("ModalVeil");

    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn popup(&self) -> Option<&dyn aylis_core::Popup> {
        Some(self)
    }

    fn popup_mut(&mut self) -> Option<&mut dyn aylis_core::Popup> {
        Some(self)
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, _event: &PointerEvent) {
        ctx.set_handled();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let fill = if ctx.style.fill.is_transparent() { Color::BLACK.with_opacity(0.32) } else { ctx.style.fill };
        let fill = Color { a: (f32::from(fill.a) * self.shade).round() as u8, ..fill };
        canvas.fill_rect(RectF::from_size(ctx.rect.size()), 0.0, &Brush::Solid(fill));
    }
}

impl aylis_core::Popup for SheetVeil {
    /// O lugar da folha foi liberado (a tela refeita): ela vai junto, com o véu.
    fn dies_with(&self) -> Option<ComponentId> {
        Some(self.home)
    }
}

impl aylis_core::Timed for SheetVeil {
    fn frame(&mut self, ctx: &mut EventCtx<'_>) -> bool {
        let now = ctx.ui.time();
        let start = *self.since.get_or_insert(now);
        let t = (((now - start) * 1000.0) as f32 / TRANSITION_MS).clamp(0.0, 1.0);
        self.shade = if self.closing { 1.0 - t } else { t };
        ctx.repaint();
        if t < 1.0 {
            return true;
        }
        if self.closing {
            // A folha já saiu (a transição tem a mesma duração): volta ao lugar dela.
            let sheet = self.sheet;
            ctx.ui.poster().post(move |ui| apply(ui, sheet, false));
        }
        false
    }
}
