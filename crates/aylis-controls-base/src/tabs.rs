//! Contêineres: TabControl e TabItem (abas), GroupBox, Expander, StatusBar e ToolBar.

use std::cell::{Cell, RefCell};

use aylis_core::{
    Align, Brush, Canvas, GradientStop, Component, ComponentId, ControlBase, CursorShape, EventArgs, EventCtx, Key, KeyEvent,
    PaintCtx, PointF, PointerButton, PointerEvent, PointerKind, PropEnum, RectF, Stroke, TRANSITION_MS, TextAlign, Transition, Ui, WheelEvent,
    properties,
};
use aylis_core::automation::{AccessItem, ItemAction, ItemRole};

use crate::leaf_control;
use crate::lists::paint_group_frame;

const TAB_BAR: f32 = 38.0;
/// Largura do esmaecido na borda da barra quando há abas escondidas daquele lado.
const FADE: f32 = 28.0;

/// De que lado do [`TabControl`] ficam as abas. Nas
/// laterais as abas se empilham numa coluna de `tab_width` de largura, com o texto deitado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabPosition {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

impl PropEnum for TabPosition {
    const NAMES: &'static [&'static str] = &["top", "bottom", "left", "right"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Top, Self::Bottom, Self::Left, Self::Right].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

impl TabPosition {
    /// As abas numa coluna (esquerda ou direita).
    pub fn is_vertical(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

/// Abas: os filhos são [`TabItem`]s, cada um uma página; só a de
/// `tab_index` aparece. Clique numa aba (ou Ctrl+Tab com o foco) troca; `on_change`
/// traz o índice. Uma aba com `tab_visible` desligado sai da barra (e da troca pelo teclado,
/// pelo dedo e pela acessibilidade), mas continua contando no `tab_index`. Sem `show_tabs`, só as páginas, sem barra nem moldura (como um
/// `PageControl` com as abas escondidas): a tela tem a própria navegação e troca a página
/// pelo `tab_index`; no designer aparece uma página por vez.
pub struct TabControl {
    pub base: ControlBase,
    /// A página que aparece, a partir de 0 (a ordem dos `TabItem` filhos).
    pub tab_index: i64,
    /// Mostra a barra de abas e a moldura; desligado, só as páginas (a tela troca pelo
    /// `tab_index`).
    pub show_tabs: bool,
    /// Como a aba nova entra (`slide_left`/`slide_right` deslizam na direção da ordem das
    /// abas, `fade` esmaece).
    pub transition: Transition,
    /// De que lado ficam as abas (`top`, `bottom`, `left`, `right`).
    pub tab_position: TabPosition,
    /// Largura da coluna de abas nas laterais (`left`/`right`); em cima e embaixo não conta.
    pub tab_width: f32,
    /// Deslizar o dedo para os lados troca de página (desligado: as páginas com mapa, grade ou
    /// controles que também arrastam para os lados não brigam com ele).
    pub swipe: bool,
    /// O × em cada aba (também o botão do meio e, com o foco nela, Ctrl+W e Ctrl+F4): dispara o
    /// `on_close` com o índice, e o app fecha liberando a página (o `TabItem`).
    pub closable: bool,
    /// O × fecha a página sozinho; o `on_close` vira a pergunta, e a recusa no handler deixa a
    /// aba.
    pub auto_close: bool,
    /// Arrastar uma aba com o mouse a põe noutro lugar da barra (o `on_reorder` diz de onde para
    /// onde); com o foco nas abas, Ctrl+Shift+PageUp e PageDown fazem o mesmo.
    pub reorder: bool,
    /// O ▾ na ponta da barra, com a lista de todas as abas (escolher uma vai até ela).
    pub show_list: bool,
    /// A barra das abas (da última pintura), para o clique e a roda.
    bar: Cell<RectF>,
    /// Retângulos das abas (da última pintura), para o clique.
    headers: RefCell<Vec<(ComponentId, RectF)>>,
    /// Quanto a barra de abas está rolada (abas que não cabem: o dedo ou a roda rolam).
    scroll: Cell<f32>,
    /// Na próxima pintura, rolar até a aba escolhida (ela mudou).
    reveal: Cell<bool>,
    /// A aba tocada com o dedo, escolhida ao soltar se ele não arrastou.
    pressed: Cell<Option<usize>>,
    /// O × de cada aba e o ▾ (da última pintura).
    closes: RefCell<Vec<(ComponentId, RectF)>>,
    list: Cell<Option<RectF>>,
    /// O × sob o mouse, e o que foi apertado (fecha ao soltar em cima dele).
    hover_close: Cell<Option<ComponentId>>,
    pressed_close: Option<ComponentId>,
    /// A aba arrastada.
    drag: Option<TabDrag>,
    /// O menu do ▾ (criado ao abrir).
    menu: Option<ComponentId>,
}

/// Uma aba arrastada na barra do [`TabControl`].
#[derive(Clone, Copy)]
struct TabDrag {
    tab: ComponentId,
    /// O índice de antes do arrasto.
    from: usize,
    /// Onde o mouse apertou: só depois de andar um pouco é arrasto.
    start: PointF,
    moving: bool,
}

/// O lugar do × no fim da aba e o do ▾ no fim da barra.
const TAB_CLOSE: f32 = 22.0;
const TAB_LIST: f32 = 30.0;
/// Quanto o mouse anda até a aba apertada virar arrasto.
const TAB_DRAG: f32 = 5.0;

/// A aba escolhida na lista do ▾.
struct PickedTab(ComponentId);

impl Default for TabControl {
    fn default() -> Self {
        let mut base = ControlBase::new(400.0, 300.0);
        base.set_padding([1.0, TAB_BAR, 1.0, 1.0]).set_can_focus(true).set_clip_children(true);
        Self {
            base,
            tab_index: 0,
            show_tabs: true,
            transition: Transition::None,
            tab_position: TabPosition::Top,
            tab_width: 140.0,
            swipe: false,
            closable: false,
            auto_close: false,
            reorder: false,
            show_list: false,
            bar: Cell::new(RectF::new(0.0, 0.0, 0.0, 0.0)),
            headers: RefCell::default(),
            scroll: Cell::new(0.0),
            reveal: Cell::new(true),
            pressed: Cell::new(None),
            closes: RefCell::default(),
            list: Cell::new(None),
            hover_close: Cell::new(None),
            pressed_close: None,
            drag: None,
            menu: None,
        }
    }
}

impl TabControl {
    /// O × da aba `tab`: pergunta (com `auto_close`) ou só avisa o app.
    fn close(&mut self, ctx: &mut EventCtx<'_>, tab: ComponentId) {
        use aylis_core::question::{Answer, Asked};
        let Some(index) = Self::tabs(ctx.ui, ctx.id).iter().position(|&t| t == tab) else { return };
        let args = EventArgs::Value((index as i64).into());
        if !self.auto_close {
            ctx.fire("on_close", args);
            return;
        }
        // Depois do evento em curso: a página sai com o TabControl de volta na árvore, que
        // mostra a vizinha.
        match ctx.ui.ask(ctx.id, "on_close", &args) {
            Asked::Answered(Answer::Refused(_)) => {}
            Asked::Answered(_) => ctx.ui.poster().post_to(tab, move |ui| {
                ui.free(tab);
            }),
            Asked::Deferred(token) => ctx.ui.on_answer(token, move |ui, answer| {
                if !matches!(answer, Answer::Refused(_)) && ui.contains(tab) {
                    ui.free(tab);
                }
            }),
        }
    }

    /// Põe a aba `tab` no lugar de índice `to`; a página à vista continua a mesma.
    fn move_tab(&mut self, ctx: &mut EventCtx<'_>, tab: ComponentId, to: usize) {
        let tabs = Self::tabs(ctx.ui, ctx.id);
        let shown = usize::try_from(self.tab_index).ok().and_then(|i| tabs.get(i)).copied();
        let Some(place) = tabs.get(to).and_then(|t| ctx.ui.children(ctx.id).iter().position(|c| c == t)) else { return };
        let _ = ctx.ui.set_child_index(tab, place);
        if let Some(i) = shown.and_then(|s| Self::tabs(ctx.ui, ctx.id).iter().position(|&t| t == s)) {
            self.tab_index = i as i64;
        }
        // Os lugares das abas são os da próxima pintura.
        self.headers.borrow_mut().clear();
        self.closes.borrow_mut().clear();
        ctx.repaint();
    }

    /// O mouse arrasta uma aba: ela troca de lugar com a vizinha ao passar do meio dela.
    fn drag_tab(&mut self, ctx: &mut EventCtx<'_>, p: PointF) {
        let Some(drag) = self.drag.as_mut() else { return };
        if !drag.moving {
            if (p.x - drag.start.x).abs().max((p.y - drag.start.y).abs()) < TAB_DRAG {
                return;
            }
            drag.moving = true;
        }
        let tab = drag.tab;
        let vertical = self.tab_position.is_vertical();
        let at = |p: PointF| if vertical { p.y } else { p.x };
        let tabs = Self::tabs(ctx.ui, ctx.id);
        let place = |t: ComponentId| tabs.iter().position(|&x| x == t);
        let Some(now) = place(tab) else { return };
        // A mais longe que o mouse já passou do meio.
        let headers = self.headers.borrow().clone();
        let passed = headers.iter().filter_map(|&(t, r)| place(t).map(|i| (i, at(r.center()))));
        let to = passed.filter(|&(i, middle)| (i > now && at(p) > middle) || (i < now && at(p) < middle)).map(|(i, _)| i).max_by_key(|&i| i.abs_diff(now));
        if let Some(to) = to {
            self.move_tab(ctx, tab, to);
        }
    }

    /// Acabou o arrasto: avisa o app se a aba mudou de lugar. `true` se era um arrasto.
    fn end_drag(&mut self, ctx: &mut EventCtx<'_>, keep: bool) -> bool {
        let Some(drag) = self.drag.take().filter(|d| d.moving) else { return false };
        let now = Self::tabs(ctx.ui, ctx.id).iter().position(|&t| t == drag.tab);
        if let Some(now) = now.filter(|&n| n != drag.from) {
            if keep {
                ctx.fire("on_reorder", crate::tab_strip::tab_move(drag.from, now));
            } else {
                self.move_tab(ctx, drag.tab, drag.from);
            }
        }
        true
    }

    /// A lista do ▾: todas as abas da barra, com a escolhida marcada.
    fn open_list(&mut self, ctx: &mut EventCtx<'_>, at: RectF) {
        let menu = crate::menus::reuse_menu(ctx, &mut self.menu);
        let me = ctx.id;
        for (i, tab) in Self::tabs(ctx.ui, me).into_iter().enumerate() {
            if !shown(ctx.ui, tab) {
                continue;
            }
            let caption = ctx.ui.get::<TabItem>(tab).map(|t| t.caption.clone()).unwrap_or_default();
            let item = ctx.ui.add(crate::MenuItem::new(caption), menu);
            let _ = ctx.ui.set_prop(item, "checked", i as i64 == self.tab_index);
            ctx.ui.on_click(item, move |ui, _| {
                ui.send_message(me, &PickedTab(tab));
            });
        }
        let b = self.base.bounds();
        let anchor = ctx.ui.to_form(me, at.offset(b.x, b.y));
        crate::PopupMenu::popup_beside(ctx.ui, menu, anchor, me);
    }

    /// O espaço das páginas: a barra fica do lado de `tab_position` (sem `show_tabs`, nada).
    fn page_padding(&self) -> [f32; 4] {
        if !self.show_tabs {
            return [0.0; 4];
        }
        let side = self.tab_width.max(TAB_BAR);
        match self.tab_position {
            TabPosition::Top => [1.0, TAB_BAR, 1.0, 1.0],
            TabPosition::Bottom => [1.0, 1.0, 1.0, TAB_BAR],
            TabPosition::Left => [side, 1.0, 1.0, 1.0],
            TabPosition::Right => [1.0, 1.0, side, 1.0],
        }
    }

    /// A barra das abas e o corpo (a moldura das páginas) dentro de `r`.
    fn bar_and_body(&self, r: RectF) -> (RectF, RectF) {
        let side = self.tab_width.max(TAB_BAR).min(r.width);
        match self.tab_position {
            TabPosition::Top => (RectF::new(r.x, r.y, r.width, TAB_BAR), RectF::new(r.x, r.y + TAB_BAR - 1.0, r.width, r.height - TAB_BAR + 1.0)),
            TabPosition::Bottom => (RectF::new(r.x, r.bottom() - TAB_BAR, r.width, TAB_BAR), RectF::new(r.x, r.y, r.width, r.height - TAB_BAR + 1.0)),
            TabPosition::Left => (RectF::new(r.x, r.y, side, r.height), RectF::new(r.x + side - 1.0, r.y, r.width - side + 1.0, r.height)),
            TabPosition::Right => (RectF::new(r.right() - side, r.y, side, r.height), RectF::new(r.x, r.y, r.width - side + 1.0, r.height)),
        }
    }

    /// A partir da aba `index`, andando de `step` (1 ou -1), a primeira que aparece na barra
    /// (`tab_visible`); `wrap` dá a volta nas pontas. Nenhuma: `None`.
    fn shown_from(ui: &Ui, tabs: &[ComponentId], index: i64, step: i64, wrap: bool) -> Option<i64> {
        let n = tabs.len() as i64;
        let step = if step < 0 { -1 } else { 1 };
        (0..n).find_map(|k| {
            let i = index + k * step;
            let i = if wrap { i.rem_euclid(n) } else { i };
            ((0..n).contains(&i) && shown(ui, tabs[i as usize])).then_some(i)
        })
    }

    /// O `tab_visible` de uma aba mudou: a barra se refaz e, se a aba escondida era a da
    /// página à vista, a página passa para a próxima que aparece (como o `on_change`).
    fn tab_visibility_changed(ui: &mut Ui, id: ComponentId) {
        let Some(index) = ui.get::<TabControl>(id).map(|t| t.tab_index) else { return };
        let tabs = Self::tabs(ui, id);
        if let Some(next) = Self::shown_from(ui, &tabs, index, 1, true).filter(|&n| n != index) {
            ui.with_component(id, |c, ctx| {
                let any: &mut dyn std::any::Any = c;
                if let Some(t) = any.downcast_mut::<TabControl>() {
                    t.change(ctx, next, 1);
                }
            });
        }
        if let Some(t) = ui.get::<TabControl>(id) {
            t.reveal.set(true);
        }
        ui.damage(id);
    }

    /// O índice da aba sob `p` (só as que estão à vista na barra).
    fn tab_at(&self, ui: &Ui, id: ComponentId, p: PointF) -> Option<usize> {
        let tab = self.headers.borrow().iter().find(|(_, r)| r.contains(p)).map(|(t, _)| *t)?;
        Self::tabs(ui, id).iter().position(|&t| t == tab)
    }

    /// Os TabItems (as abas), na ordem.
    pub fn tabs(ui: &Ui, id: ComponentId) -> Vec<ComponentId> {
        ui.children(id).iter().copied().filter(|&c| ui.get::<TabItem>(c).is_some()).collect()
    }

    /// Acrescenta uma aba e devolve o TabItem (para pôr os controles dentro).
    pub fn add_tab(ui: &mut Ui, id: ComponentId, caption: &str) -> ComponentId {
        let tab = ui.add(TabItem::new(caption), id);
        Self::show(ui, id);
        tab
    }

    /// Mostra a aba `index`.
    pub fn select(ui: &mut Ui, id: ComponentId, index: usize) {
        let _ = ui.set_prop(id, "tab_index", index as i64);
        Self::show(ui, id);
    }

    /// Deixa visível só a aba escolhida (depois de mudar as abas pelo código).
    pub fn show(ui: &mut Ui, id: ComponentId) {
        let index = ui.get::<TabControl>(id).map_or(0, |t| t.tab_index);
        let tabs = Self::tabs(ui, id);
        // Trocando com transição: ela mesma esconde a aba antiga no fim.
        if tabs.iter().any(|&t| ui.in_transition(t)) {
            return;
        }
        apply_visibility(ui, &tabs, index);
        // Logo depois, e não agora: quem cria as páginas pelo código ainda vai ligar o handler.
        ui.poster().post_to(id, move |ui| {
            let index = ui.get::<TabControl>(id).map_or(-1, |t| t.tab_index);
            let tabs = Self::tabs(ui, id);
            first_show(ui, &tabs, index);
        });
    }

    /// Escolhe a aba `index` (dando a volta nas pontas); escondida (`tab_visible`), a próxima
    /// que aparece andando de `step`.
    fn change(&mut self, ctx: &mut EventCtx<'_>, index: i64, step: i64) {
        let tabs = Self::tabs(ctx.ui, ctx.id);
        if tabs.is_empty() {
            return;
        }
        let Some(index) = Self::shown_from(ctx.ui, &tabs, index.rem_euclid(tabs.len() as i64), step, true) else { return };
        if index != self.tab_index {
            let old = self.tab_index;
            self.tab_index = index;
            switch(ctx.ui, &tabs, old, index, self.transition);
            ctx.fire("on_change", EventArgs::Value(index.into()));
            show_page(ctx.ui, &tabs, index);
        }
        self.reveal.set(true);
        ctx.invalidate();
    }
}

/// Troca da aba `old` para a `new`: com transição, as duas aparecem enquanto uma entra e a
/// outra sai (deslizando, a direção segue a ordem das abas).
fn switch(ui: &mut Ui, tabs: &[ComponentId], old: i64, new: i64, transition: Transition) {
    let (Some(&from), Some(&to)) = (tabs.get(old.max(0) as usize).filter(|_| old >= 0), tabs.get(new.max(0) as usize)) else {
        apply_visibility(ui, tabs, new);
        return;
    };
    if transition == Transition::None || from == to {
        apply_visibility(ui, tabs, new);
        return;
    }
    let kind = match transition {
        Transition::SlideLeft | Transition::SlideRight => {
            if new > old { Transition::SlideLeft } else { Transition::SlideRight }
        }
        other => other,
    };
    for &t in tabs {
        if t != from && t != to {
            if let Some(cb) = ui.control_mut(t) {
                cb.set_visible(false);
            }
        }
    }
    ui.transition(Some(from), Some(to), kind, TRANSITION_MS);
}

/// A aba aparece na barra (o `tab_visible` dela). No designer, todas: a escondida ainda é
/// editada lá.
fn shown(ui: &Ui, tab: ComponentId) -> bool {
    ui.design_mode() || ui.get::<TabItem>(tab).is_none_or(|t| t.tab_visible)
}

/// Acompanha a aba liberada em execução (o `child_freed`).
impl aylis_core::LayoutHooks for TabControl {
    fn tracks_children(&self) -> bool {
        true
    }
}

fn apply_visibility(ui: &mut Ui, tabs: &[ComponentId], index: i64) {
    for (i, &tab) in tabs.iter().enumerate() {
        if let Some(cb) = ui.control_mut(tab) {
            cb.set_visible(i as i64 == index);
        }
    }
    // O foco num campo da página que saiu vai para o próximo (a tecla seguinte não se perde).
    // Depois do handler: dentro dele, as páginas do TabControl ainda não contam na ordem do Tab.
    let hidden: Vec<ComponentId> = tabs.iter().enumerate().filter(|&(i, _)| i as i64 != index).map(|(_, &t)| t).collect();
    ui.poster().post(move |ui| hidden.iter().for_each(|&t| ui.drop_unusable_focus(t)));
    ui.invalidate();
}

impl Component for TabControl {
    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    leaf_control!("TabControl");

    fn layout_hooks(&self) -> Option<&dyn aylis_core::LayoutHooks> {
        Some(self)
    }

    // Com `swipe`, deslizar o dedo para os lados troca de página (sem dar a volta nas pontas).
    fn swipe(&mut self, ctx: &mut EventCtx<'_>, event: &aylis_core::SwipeEvent) {
        if !self.swipe {
            return;
        }
        let step = match event.direction {
            aylis_core::SwipeDirection::Left => 1,
            aylis_core::SwipeDirection::Right => -1,
            _ => return,
        };
        let tabs = Self::tabs(ctx.ui, ctx.id);
        if let Some(next) = Self::shown_from(ctx.ui, &tabs, self.tab_index + step, step, false) {
            self.change(ctx, next, step);
            ctx.set_handled();
        }
    }

    properties! {
        tab_index: i64 [min(-1.0)] => "Behavior",
        show_tabs: bool => "Appearance",
        transition: Transition => "Behavior",
        swipe: bool => "Behavior",
        tab_position: TabPosition => "Appearance",
        tab_width: f32 [min(0.0), max(10000.0)] => "Appearance",
        closable: bool => "Behavior",
        auto_close: bool => "Behavior",
        reorder: bool => "Behavior",
        show_list: bool => "Appearance";
        events: on_change: i64, on_close: i64, on_reorder: crate::tab_strip::TabMove
    }

    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn std::any::Any) {
        if let Some(PickedTab(tab)) = message.downcast_ref::<PickedTab>()
            && let Some(i) = Self::tabs(ctx.ui, ctx.id).iter().position(|t| t == tab)
        {
            self.change(ctx, i as i64, 1);
        }
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        // Sem a barra, as páginas vão até as bordas; com ela, a barra fica do lado escolhido.
        if matches!(name, "show_tabs" | "tab_position" | "tab_width") {
            self.base.set_padding(self.page_padding());
            self.scroll.set(0.0);
            self.reveal.set(true);
            ctx.invalidate();
        }
        // A aba à vista (a última) foi liberada: a vizinha aparece, como no `TabStrip::remove`.
        if name == "child_freed" {
            let tabs = Self::tabs(ctx.ui, ctx.id);
            let n = tabs.len() as i64;
            if self.tab_index >= n {
                self.tab_index = n - 1;
                let index = self.tab_index;
                ctx.fire("on_change", EventArgs::Value(index.into()));
            }
            if !tabs.iter().any(|&t| ctx.ui.in_transition(t)) {
                apply_visibility(ctx.ui, &tabs, self.tab_index);
            }
            first_show(ctx.ui, &tabs, self.tab_index);
            self.reveal.set(true);
            ctx.invalidate();
        }
        if name == "tab_index" {
            self.reveal.set(true);
            let tabs = Self::tabs(ctx.ui, ctx.id);
            // Fora da faixa, a última aba; sem abas ainda (o form traz o `tab_index` antes das
            // páginas), fica o pedido.
            if !tabs.is_empty() {
                self.tab_index = self.tab_index.clamp(-1, tabs.len() as i64 - 1);
            }
            // Uma aba escondida não é escolhida: vai a próxima que aparece.
            if let Some(i) = tabs.get(self.tab_index.max(0) as usize).filter(|&&t| !shown(ctx.ui, t)).and_then(|_| Self::shown_from(ctx.ui, &tabs, self.tab_index, 1, true)) {
                self.tab_index = i;
            }
            // A aba que estava à vista (para a transição sair dela).
            let old = tabs.iter().position(|&t| ctx.ui.control(t).is_some_and(|c| c.visible())).map_or(-1, |i| i as i64);
            switch(ctx.ui, &tabs, old, self.tab_index, self.transition);
            if old != self.tab_index {
                show_page(ctx.ui, &tabs, self.tab_index);
            }
        }
    }

    fn resized(&mut self, ctx: &mut EventCtx<'_>) {
        let tabs = Self::tabs(ctx.ui, ctx.id);
        let visible: Vec<bool> = tabs.iter().map(|&t| ctx.ui.control(t).is_some_and(|c| c.visible())).collect();
        let wanted: Vec<bool> = (0..tabs.len()).map(|i| i as i64 == self.tab_index).collect();
        if visible != wanted && !tabs.iter().any(|&t| ctx.ui.in_transition(t)) {
            apply_visibility(ctx.ui, &tabs, self.tab_index);
        }
        // A página do começo, no primeiro layout.
        first_show(ctx.ui, &tabs, self.tab_index);
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.drag.is_some() {
            return self.drag_tab(ctx, event.position);
        }
        let over = self.closes.borrow().iter().find(|(_, r)| r.contains(event.position)).map(|(t, _)| *t);
        if self.hover_close.replace(over) != over {
            ctx.repaint();
        }
    }

    fn pointer_leave(&mut self, ctx: &mut EventCtx<'_>) {
        if self.hover_close.take().is_some() {
            ctx.repaint();
        }
    }

    /// O arrasto cancelado pela plataforma: a aba volta.
    fn pointer_cancel(&mut self, ctx: &mut EventCtx<'_>) {
        self.pressed_close = None;
        self.end_drag(ctx, false);
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if !self.show_tabs || !matches!(event.button, PointerButton::Primary | PointerButton::Middle) || !self.bar.get().contains(event.position) {
            return;
        }
        if event.button == PointerButton::Primary
            && let Some(at) = self.list.get().filter(|r| r.contains(event.position))
        {
            return self.open_list(ctx, at);
        }
        let Some(i) = self.tab_at(ctx.ui, ctx.id, event.position) else { return };
        let tab = Self::tabs(ctx.ui, ctx.id)[i];
        if event.button == PointerButton::Middle {
            if self.closable {
                self.close(ctx, tab);
                ctx.set_handled();
            }
            return;
        }
        // O × fecha ao soltar, sem escolher a aba.
        if self.closes.borrow().iter().any(|(t, r)| *t == tab && r.contains(event.position)) {
            self.pressed_close = Some(tab);
            return;
        }
        if self.reorder && event.kind != PointerKind::Touch && !ctx.ui.design_mode() {
            self.drag = Some(TabDrag { tab, from: i, start: event.position, moving: false });
        }
        // Com o dedo, a aba é escolhida ao soltar: o toque pode ser o começo de uma rolagem.
        if event.kind == PointerKind::Touch {
            self.pressed.set(Some(i));
        } else {
            self.change(ctx, i as i64, 1);
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.end_drag(ctx, true) {
            return;
        }
        if let Some(tab) = self.pressed_close.take() {
            if self.closes.borrow().iter().any(|(t, r)| *t == tab && r.contains(event.position)) {
                self.close(ctx, tab);
            }
            return;
        }
        if let Some(i) = self.pressed.take()
            && self.tab_at(ctx.ui, ctx.id, event.position) == Some(i)
        {
            self.change(ctx, i as i64, 1);
        }
    }

    // Abas que não cabem: o dedo arrastando (ou a roda) sobre a barra rola as abas.
    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        if !self.show_tabs || !self.bar.get().contains(event.position) {
            return;
        }
        let delta = if event.delta.x != 0.0 { event.delta.x } else { event.delta.y };
        let before = self.scroll.get();
        // A pintura limita ao tamanho da barra (a largura das abas é medida lá).
        self.scroll.set((before - delta).max(0.0));
        self.reveal.set(false);
        // O dedo arrastou: não foi um toque na aba.
        self.pressed.set(None);
        ctx.repaint();
        ctx.set_handled();
    }

    // As abas para leitores de tela e automação: o título, onde está e qual está à vista.

    /// Ctrl+Tab e Ctrl+Shift+Tab dão a volta nas pontas (com o foco em qualquer controle das
    /// páginas); as setas e Home/End param nelas e só valem com o foco nas próprias abas: a tecla
    /// que um controle de dentro não usou (a seta numa lista sem item) não troca a página. Sem
    /// `show_tabs` (as abas viram páginas trocadas pelo código), nenhuma tecla troca.
    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if !self.show_tabs {
            return;
        }
        if event.key == Key::Tab && event.modifiers.ctrl {
            let delta = if event.modifiers.shift { -1 } else { 1 };
            self.change(ctx, self.tab_index.saturating_add(delta), delta);
            ctx.set_handled();
            return;
        }
        // O Esc no meio do arrasto devolve a aba.
        if event.key == Key::Escape && self.end_drag(ctx, false) {
            ctx.set_handled();
            return;
        }
        let m = event.modifiers;
        if m.ctrl && !m.alt && !m.meta {
            let tabs = Self::tabs(ctx.ui, ctx.id);
            let active = usize::try_from(self.tab_index).ok().filter(|&i| i < tabs.len());
            match (event.key, active) {
                (Key::Char('w' | 'W') | Key::F(4), Some(i)) if self.closable && !m.shift => self.close(ctx, tabs[i]),
                (Key::PageUp | Key::PageDown, Some(i)) if self.reorder && m.shift => {
                    let step = if event.key == Key::PageUp { -1 } else { 1 };
                    let to = Self::shown_from(ctx.ui, &tabs, i as i64 + step, step, false);
                    if let Some(to) = to {
                        self.move_tab(ctx, tabs[i], to as usize);
                        self.reveal.set(true);
                        ctx.fire("on_reorder", crate::tab_strip::tab_move(i, to as usize));
                    }
                }
                _ => return,
            }
            ctx.set_handled();
            return;
        }
        if event.modifiers.ctrl || event.modifiers.alt {
            return;
        }
        let root = ctx.ui.root_of(ctx.id);
        if ctx.ui.focused(root) != Some(ctx.id) {
            return;
        }
        let vertical = self.tab_position.is_vertical();
        let tabs = Self::tabs(ctx.ui, ctx.id);
        let last = tabs.len() as i64 - 1;
        // Somas saturadas: o `tab_index` gravado pelo código pode ser enorme.
        let (from, step) = match event.key {
            Key::Left => (self.tab_index.saturating_sub(1), -1),
            Key::Right => (self.tab_index.saturating_add(1), 1),
            Key::Up if vertical => (self.tab_index.saturating_sub(1), -1),
            Key::Down if vertical => (self.tab_index.saturating_add(1), 1),
            Key::Home => (0, 1),
            Key::End => (last, -1),
            _ => return,
        };
        if let Some(i) = Self::shown_from(ctx.ui, &tabs, from, step, false) {
            self.change(ctx, i, step);
        }
        ctx.set_handled();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        self.closes.borrow_mut().clear();
        self.list.set(None);
        if !self.show_tabs {
            self.headers.borrow_mut().clear();
            self.bar.set(RectF::new(0.0, 0.0, 0.0, 0.0));
            return;
        }
        let s = ctx.style;
        let r = ctx.rect;
        let theme = ctx.theme;
        let position = self.tab_position;
        let vertical = position.is_vertical();
        let (whole, body) = self.bar_and_body(r);
        self.bar.set(whole);
        // O ▾ fica no fim da barra, fora da rolagem.
        let end = if self.show_list { TAB_LIST } else { 0.0 };
        let bar = RectF::new(whole.x, whole.y, (whole.width - if vertical { 0.0 } else { end }).max(0.0), (whole.height - if vertical { end } else { 0.0 }).max(0.0));
        let close = if self.closable { TAB_CLOSE } else { 0.0 };
        canvas.fill_rect(body, s.radius, &Brush::Solid(s.fill));
        canvas.stroke_rect(body, s.radius, &Stroke::new(s.border_color, s.border_width.max(1.0)));
        let mut text = ctx.text_style();
        // Nas laterais o texto encosta à esquerda, como numa lista.
        text.h_align = if vertical { TextAlign::Leading } else { TextAlign::Center };
        // Só as abas que aparecem (`tab_visible`), com o índice de cada uma entre todas.
        let all = TabControl::tabs(ctx.ui, ctx.id);
        let (indexes, tabs): (Vec<i64>, Vec<ComponentId>) = all.iter().enumerate().filter(|(_, t)| shown(ctx.ui, **t)).map(|(i, t)| (i as i64, *t)).unzip();
        let captions: Vec<String> = tabs.iter().map(|&t| ctx.ui.get::<TabItem>(t).map(|t| t.caption.clone()).unwrap_or_default()).collect();
        // O tamanho de cada aba ao longo da barra: a largura do texto em cima e embaixo, a
        // altura da barra nas laterais.
        let sizes: Vec<f32> =
            if vertical { vec![TAB_BAR - 2.0; captions.len()] } else { captions.iter().map(|c| canvas.measure_text(c, &text).width + 28.0 + close).collect() };
        let along = if vertical { bar.height } else { bar.width };
        // Abas que não cabem: a barra rola (até a escolhida, quando ela muda).
        let total: f32 = sizes.iter().sum::<f32>() + 8.0;
        let max_scroll = (total - along).max(0.0);
        let mut scroll = self.scroll.get().min(max_scroll);
        if self.reveal.replace(false) {
            let index = indexes.iter().position(|&i| i == self.tab_index).unwrap_or(sizes.len());
            let first: f32 = sizes[..index].iter().sum::<f32>() + 4.0;
            let last = first + sizes.get(index).copied().unwrap_or(0.0);
            if first - 4.0 < scroll {
                scroll = (first - 4.0).max(0.0);
            } else if last + 4.0 > scroll + along {
                scroll = (last + 4.0 - along).min(max_scroll);
            }
        }
        self.scroll.set(scroll);
        canvas.save();
        canvas.clip_rect(bar);
        let mut headers = Vec::new();
        let mut at = 4.0 - scroll;
        // A aba pelo estilo `TabControl.tab` do tema, quando houver: normal, sob o mouse e
        // escolhida (`checked`), com fundo, texto, fonte, raio e borda (a borda de baixo faz o
        // sublinhado). Fora de cima, a variante do lado (`TabControl.tab.left`...) troca o que
        // precisar (a borda do lado das páginas). Sem o estilo, o visual de sempre. O
        // relatório do Tabernáculo, C17.
        let themed = theme.styles.contains_key("TabControl.tab");
        let variant = if position == TabPosition::Top { "" } else { TabPosition::NAMES[position.index()] };
        for (i, (&tab, caption)) in tabs.iter().zip(&captions).enumerate() {
            let size = sizes[i];
            let rect = match position {
                TabPosition::Top => RectF::new(bar.x + at, bar.y, size, TAB_BAR - 1.0),
                TabPosition::Bottom => RectF::new(bar.x + at, bar.y + 1.0, size, TAB_BAR - 1.0),
                TabPosition::Left => RectF::new(bar.x, bar.y + at, bar.width - 1.0, size),
                TabPosition::Right => RectF::new(bar.x + 1.0, bar.y + at, bar.width - 1.0, size),
            };
            let active = indexes[i] == self.tab_index;
            let mut style = text.clone();
            if themed {
                let state = aylis_core::ControlState { checked: active, focused: active && ctx.state.focused, ..Default::default() };
                let look = theme.resolve(&["TabControl.tab"], variant, state);
                if !look.fill.is_transparent() {
                    canvas.fill_rect(rect, look.radius, &Brush::Solid(look.fill));
                }
                crate::basic::stroke_style_border(canvas, rect, look.radius, look.border_color, look.border_width, &look);
                style.color = look.text;
                style.font = look.font.clone();
            } else if active {
                style.color = theme.color("primary");
                style.font.weight = aylis_core::FontWeight::Bold;
                // O sublinhado fica do lado das páginas.
                let mark = match position {
                    TabPosition::Top => RectF::new(rect.x + 6.0, rect.bottom() - 3.0, rect.width - 12.0, 3.0),
                    TabPosition::Bottom => RectF::new(rect.x + 6.0, rect.y, rect.width - 12.0, 3.0),
                    TabPosition::Left => RectF::new(rect.right() - 3.0, rect.y + 6.0, 3.0, rect.height - 12.0),
                    TabPosition::Right => RectF::new(rect.x, rect.y + 6.0, 3.0, rect.height - 12.0),
                };
                canvas.fill_rect(mark, 1.5, &Brush::Solid(theme.color("primary")));
            } else {
                style.color = theme.color("text_muted");
            }
            if active && ctx.state.focused {
                canvas.stroke_rect(rect.inflate(-3.0), 4.0, &Stroke::new(theme.color("focus_ring"), 1.5));
            }
            let caption_rect = if vertical { RectF::new(rect.x + 14.0, rect.y, (rect.width - 20.0).max(0.0), rect.height) } else { rect };
            let caption_rect = RectF { width: (caption_rect.width - close).max(0.0), ..caption_rect };
            canvas.draw_text(caption, caption_rect, &style);
            if self.closable {
                let c = PointF::new(rect.right() - 8.0 - 8.0, rect.y + rect.height / 2.0);
                let at = RectF::new(c.x - 8.0, c.y - 8.0, 16.0, 16.0);
                if self.hover_close.get() == Some(tab) {
                    canvas.fill_rect(at, 4.0, &Brush::Solid(style.color.with_opacity(0.12)));
                }
                let st = Stroke::new(style.color, 1.3);
                canvas.draw_line(PointF::new(c.x - 4.0, c.y - 4.0), PointF::new(c.x + 4.0, c.y + 4.0), &st);
                canvas.draw_line(PointF::new(c.x + 4.0, c.y - 4.0), PointF::new(c.x - 4.0, c.y + 4.0), &st);
                if let Some(at) = at.intersect(bar) {
                    self.closes.borrow_mut().push((tab, at));
                }
            }
            headers.push((tab, rect));
            at += size;
        }
        // Há abas escondidas de um lado: a borda esmaece para o fundo (dá para rolar).
        let back = theme.color("background");
        let fade = |canvas: &mut dyn Canvas, at_start: bool| {
            let rect = match (vertical, at_start) {
                (true, true) => RectF::new(bar.x, bar.y, bar.width, FADE),
                (true, false) => RectF::new(bar.x, bar.bottom() - FADE, bar.width, FADE),
                (false, true) => RectF::new(bar.x, bar.y, FADE, bar.height - 1.0),
                (false, false) => RectF::new(bar.right() - FADE, bar.y, FADE, bar.height - 1.0),
            };
            let (start, end) =
                if vertical { (PointF::new(0.0, rect.y), PointF::new(0.0, rect.bottom())) } else { (PointF::new(rect.x, 0.0), PointF::new(rect.right(), 0.0)) };
            let (from, to) = if at_start { (back, back.with_opacity(0.0)) } else { (back.with_opacity(0.0), back) };
            let stops = vec![GradientStop::new(0.0, from), GradientStop::new(1.0, to)];
            canvas.fill_rect(rect, 0.0, &Brush::Linear { start, end, stops });
        };
        if scroll > 0.5 {
            fade(canvas, true);
        }
        if scroll < max_scroll - 0.5 {
            fade(canvas, false);
        }
        canvas.restore();
        if self.show_list {
            let at = if vertical { RectF::new(whole.x, bar.bottom(), whole.width, end) } else { RectF::new(bar.right(), whole.y, end, whole.height) };
            let c = at.center();
            let st = Stroke::new(theme.color("text_muted"), 1.6);
            canvas.draw_line(PointF::new(c.x - 5.0, c.y - 2.5), PointF::new(c.x, c.y + 2.5), &st);
            canvas.draw_line(PointF::new(c.x, c.y + 2.5), PointF::new(c.x + 5.0, c.y - 2.5), &st);
            self.list.set(Some(at));
        }
        // Só as abas à vista recebem o clique.
        headers.retain(|(_, rect)| rect.intersects(bar));
        *self.headers.borrow_mut() = headers;
    }
}

impl aylis_core::AccessibleItems for TabControl {
    fn access_items(&self, ui: &Ui, id: ComponentId) -> Vec<AccessItem> {
        let headers = self.headers.borrow();
        TabControl::tabs(ui, id)
            .iter()
            .enumerate()
            .filter(|(_, tab)| shown(ui, **tab))
            .map(|(i, &tab)| {
                let caption = ui.get::<TabItem>(tab).map(|t| t.caption.clone()).unwrap_or_default();
                let mut item = AccessItem::new(ItemRole::Tab, caption).selected(i as i64 == self.tab_index);
                if let Some((_, r)) = headers.iter().find(|(t, _)| *t == tab) {
                    item = item.rect(*r);
                }
                item
            })
            .collect()
    }

    // O índice é o da lista acima (só as abas que aparecem).
    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: ItemAction) -> bool {
        let tabs = TabControl::tabs(ctx.ui, ctx.id);
        let Some(i) = tabs.iter().enumerate().filter(|(_, t)| shown(ctx.ui, **t)).nth(index).map(|(i, _)| i) else { return false };
        self.change(ctx, i as i64, 1);
        true
    }
}

/// Uma página do [`TabControl`]: um contêiner com o título da aba.
pub struct TabItem {
    pub base: ControlBase,
    /// O título da aba.
    pub caption: String,
    /// A aba aparece na barra. Desligado, ela sai da barra e não é escolhida (nem pelo
    /// teclado, pelo dedo ou pela acessibilidade; o `tab_index` pula para a próxima), mas
    /// continua contando no `tab_index`. O `visible` não serve para isso: é o `TabControl`
    /// que o liga só na página à vista.
    pub tab_visible: bool,
    /// A página já apareceu uma vez (o `on_first_show` já saiu).
    seen: bool,
}

impl Default for TabItem {
    fn default() -> Self {
        let mut base = ControlBase::new(200.0, 200.0);
        base.set_align(Align::Client).set_padding(8.0);
        Self { base, caption: "Aba".into(), tab_visible: true, seen: false }
    }
}

impl TabItem {
    pub fn new(caption: &str) -> Self {
        Self { caption: caption.into(), ..Default::default() }
    }
}

impl Component for TabItem {
    leaf_control!("TabItem");

    properties! {
        caption: String => "Appearance",
        tab_visible: bool => "Behavior";
        events: on_show: (), on_first_show: ()
    }

    // A aba entrou ou saiu da barra: o `TabControl` se acerta logo depois (aqui a aba está
    // fora da árvore, emprestada para esta chamada).
    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if name == "tab_visible"
            && let Some(parent) = ctx.ui.parent(ctx.id).filter(|&p| ctx.ui.get::<TabControl>(p).is_some())
        {
            ctx.ui.poster().post_to(parent, move |ui| TabControl::tab_visibility_changed(ui, parent));
            ctx.ui.damage(parent);
        }
    }

    fn paint(&self, _canvas: &mut dyn Canvas, _ctx: &PaintCtx<'_>) {}
}

// ---------------------------------------------------------------------------

/// Moldura com título que agrupa controles.
pub struct GroupBox {
    pub base: ControlBase,
    /// O título; com `&` antes de uma letra, Alt+letra leva ao primeiro campo do grupo.
    pub caption: String,
    /// Os caracteres dos campos dentro do grupo (veja o `Form`).
    pub allowed_chars: String,
    /// Os caracteres que os campos do grupo não aceitam (digitados ou colados); faixas como
    /// `a-z`. Vazio: nenhum.
    pub blocked_chars: String,
    /// Só os caracteres de `allowed_chars` entram nos campos do grupo.
    pub only_allowed: bool,
    /// O filtro de caracteres do grupo manda nos campos de dentro (sem ele, o do campo decide
    /// primeiro).
    pub chars_override: bool,
    /// Trocas do que o teclado produz nos campos de dentro (`",."`: vírgula por ponto), com a
    /// mesma herança dos filtros.
    pub char_map: String,
}

impl Default for GroupBox {
    fn default() -> Self {
        let mut base = ControlBase::new(220.0, 140.0);
        base.set_padding([12.0, 28.0, 12.0, 12.0]);
        Self { base, caption: "Grupo".into(), allowed_chars: String::new(), blocked_chars: String::new(), only_allowed: false, chars_override: false, char_map: String::new() }
    }
}

impl GroupBox {
    pub fn new(caption: &str) -> Self {
        Self { caption: caption.into(), ..Default::default() }
    }
}

impl Component for GroupBox {
    /// Só fundo e borda pelo estilo: o ensaio do desenho (`Ui::drawing_unchanged`) vale.
    fn paint_is_pure(&self) -> bool {
        true
    }

    leaf_control!("GroupBox");

    properties! {
        caption: String => "Appearance",
        allowed_chars: String => "Keyboard",
        blocked_chars: String => "Keyboard",
        only_allowed: bool => "Keyboard",
        chars_override: bool => "Keyboard",
        char_map: String => "Keyboard",
    }

    fn mnemonic_text(&self) -> Option<&str> {
        Some(&self.caption)
    }

    fn mnemonic_focuses_child(&self) -> bool {
        true
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        paint_group_frame(canvas, ctx, &self.caption);
    }
}

// ---------------------------------------------------------------------------

const EXPANDER_HEADER: f32 = 40.0;

/// Seção que abre e fecha: clique no cabeçalho (ou Espaço/Enter).
/// Fechada, fica só com o cabeçalho; `on_change` traz `expanded`.
pub struct Expander {
    pub base: ControlBase,
    /// O título no cabeçalho.
    pub caption: String,
    /// Aberta; fechada, fica só o cabeçalho.
    pub expanded: bool,
    /// Altura aberta (guardada ao fechar).
    full_height: f32,
    /// Fechado, os filhos que o app já tinha escondido: ao abrir, continuam escondidos.
    /// `None`: os filhos estão como o app deixou (aberto).
    kept_hidden: Option<Vec<ComponentId>>,
}

impl Default for Expander {
    fn default() -> Self {
        let mut base = ControlBase::new(260.0, 160.0);
        base.set_padding([10.0, EXPANDER_HEADER + 4.0, 10.0, 10.0]).set_can_focus(true).set_clip_children(true);
        Self { base, caption: "Detalhes".into(), expanded: true, full_height: 160.0, kept_hidden: None }
    }
}

impl Expander {
    pub fn new(caption: &str) -> Self {
        Self { caption: caption.into(), ..Default::default() }
    }

    fn apply(&mut self, ui: &mut Ui, id: ComponentId) {
        if self.expanded {
            let h = self.full_height.max(EXPANDER_HEADER + 20.0);
            self.base.set_height(h);
        } else {
            if self.base.height() > EXPANDER_HEADER + 1.0 {
                self.full_height = self.base.height();
            }
            self.base.set_height(EXPANDER_HEADER);
        }
        let children = ui.children(id).to_vec();
        if self.expanded {
            // Volta como o app deixou: o que ele tinha escondido continua escondido.
            if let Some(kept) = self.kept_hidden.take() {
                for child in children {
                    if let Some(cb) = ui.control_mut(child) {
                        cb.set_visible(!kept.contains(&child));
                    }
                }
            }
        } else {
            if self.kept_hidden.is_none() {
                self.kept_hidden = Some(children.iter().copied().filter(|&c| ui.control(c).is_some_and(|cb| !cb.visible())).collect());
            }
            for &child in &children {
                if let Some(cb) = ui.control_mut(child) {
                    cb.set_visible(false);
                }
            }
        }
        ui.invalidate();
    }

    fn toggle(&mut self, ctx: &mut EventCtx<'_>) {
        self.expanded = !self.expanded;
        self.apply(ctx.ui, ctx.id);
        ctx.fire("on_change", EventArgs::Value(self.expanded.into()));
    }
}

impl Component for Expander {
    leaf_control!("Expander");

    properties! {
        caption: String => "Appearance",
        expanded: bool => "Behavior";
        events: on_change: bool
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        match name {
            "expanded" => self.apply(ctx.ui, ctx.id),
            "height" if self.expanded => self.full_height = self.base.height(),
            _ => {}
        }
    }

    fn resized(&mut self, ctx: &mut EventCtx<'_>) {
        // Layout carregado fechado: os filhos começam escondidos.
        if !self.expanded && ctx.ui.children(ctx.id).iter().any(|&c| ctx.ui.control(c).is_some_and(|cb| cb.visible())) {
            self.apply(ctx.ui, ctx.id);
        }
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button == PointerButton::Primary && event.position.y <= EXPANDER_HEADER {
            self.toggle(ctx);
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if matches!(event.key, Key::Space | Key::Enter) {
            self.toggle(ctx);
            ctx.set_handled();
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let s = ctx.style;
        let r = ctx.rect;
        canvas.fill_rect(r, s.radius, &Brush::Solid(s.fill));
        canvas.stroke_rect(r, s.radius, &Stroke::new(if ctx.state.focused { ctx.theme.color("focus_ring") } else { s.border_color }, s.border_width.max(1.0)));
        let mut text = ctx.text_style();
        text.h_align = TextAlign::Leading;
        text.font.weight = aylis_core::FontWeight::Bold;
        canvas.draw_text(&self.caption, RectF::new(r.x + 36.0, r.y, r.width - 44.0, EXPANDER_HEADER), &text);
        let c = PointF::new(r.x + 18.0, r.y + EXPANDER_HEADER / 2.0);
        let a = Stroke::new(ctx.theme.color("text_muted"), 1.8);
        if self.expanded {
            canvas.draw_line(PointF::new(c.x - 5.0, c.y - 2.5), PointF::new(c.x, c.y + 2.5), &a);
            canvas.draw_line(PointF::new(c.x, c.y + 2.5), PointF::new(c.x + 5.0, c.y - 2.5), &a);
            canvas.draw_line(PointF::new(r.x + 1.0, r.y + EXPANDER_HEADER), PointF::new(r.right() - 1.0, r.y + EXPANDER_HEADER), &Stroke::new(s.border_color, 1.0));
        } else {
            canvas.draw_line(PointF::new(c.x - 2.5, c.y - 5.0), PointF::new(c.x + 2.5, c.y), &a);
            canvas.draw_line(PointF::new(c.x + 2.5, c.y), PointF::new(c.x - 2.5, c.y + 5.0), &a);
        }
    }
}

// ---------------------------------------------------------------------------

/// Barra de status no rodapé: `text` à esquerda; aceita controles
/// dentro (labels alinhados à direita, por exemplo).
pub struct StatusBar {
    pub base: ControlBase,
    /// O texto à esquerda da barra.
    pub text: String,
}

impl Default for StatusBar {
    fn default() -> Self {
        let mut base = ControlBase::new(400.0, 28.0);
        base.set_align(Align::Bottom).set_padding([10.0, 2.0, 10.0, 2.0]);
        Self { base, text: String::new() }
    }
}

impl StatusBar {
    pub fn new(text: &str) -> Self {
        Self { text: text.into(), ..Default::default() }
    }
}

impl Component for StatusBar {
    leaf_control!("StatusBar");

    properties! {
        text: String => "Appearance"
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let s = ctx.style;
        let r = ctx.rect;
        canvas.fill_rect(r, 0.0, &Brush::Solid(s.fill));
        canvas.draw_line(PointF::new(r.x, r.y + 0.5), PointF::new(r.right(), r.y + 0.5), &Stroke::new(s.border_color, 1.0));
        let mut text = ctx.text_style();
        text.h_align = TextAlign::Leading;
        text.font.size = (text.font.size - 1.0).max(9.0);
        canvas.draw_text(&self.text, RectF::new(r.x + 10.0, r.y, r.width - 20.0, r.height), &text);
    }
}

/// Barra de ferramentas no topo: os botões dentro ficam lado a lado
/// (use `align: left`).
pub struct ToolBar {
    pub base: ControlBase,
    /// Os controles encostados à esquerda que não cabem na largura vão para um "»" na ponta, que
    /// abre um menu com eles: um botão vira um item com o texto (ou a dica) e o ícone dele, e os
    /// outros (um campo, uma lista) aparecem inteiros no menu. Desligado, eles passam da borda.
    pub overflow: bool,
    /// Os que estão no "»".
    hidden: Vec<ComponentId>,
    menu: Option<ComponentId>,
    hover: Cell<bool>,
}

/// O lugar do "»" na ponta da barra.
const TOOLBAR_MORE: f32 = 28.0;

impl ToolBar {
    /// Os encostados à esquerda que não cabem na largura de agora.
    fn left_out(&self, ui: &Ui, id: ComponentId) -> Vec<ComponentId> {
        let size = |c: ComponentId| ui.control(c).map_or(0.0, |cb| cb.width() + cb.margins().left + cb.margins().right);
        let wanted = |c: &ComponentId| self.hidden.contains(c) || ui.control(*c).is_some_and(|cb| cb.visible());
        let children: Vec<ComponentId> = ui.children(id).iter().copied().filter(wanted).collect();
        let with = |align: Align| children.iter().copied().filter(move |&c| ui.control(c).is_some_and(|cb| cb.align() == align));
        let p = self.base.padding();
        let room = self.base.bounds().width - p.left - p.right - with(Align::Right).map(size).sum::<f32>();
        let total: f32 = with(Align::Left).map(size).sum();
        if total <= room + 0.5 {
            return Vec::new();
        }
        let mut used = TOOLBAR_MORE;
        with(Align::Left)
            .skip_while(|&c| {
                used += size(c);
                used <= room + 0.5
            })
            .collect()
    }

    /// Esconde os que não cabem e mostra de volta os que voltaram a caber.
    fn fit(&mut self, ctx: &mut EventCtx<'_>) {
        // Com o menu aberto, um deles pode estar emprestado a ele: fica como está.
        let lent = self.hidden.iter().any(|&c| ctx.ui.contains(c) && ctx.ui.parent(c) != Some(ctx.id));
        if ctx.ui.design_mode() || lent {
            return;
        }
        let out = if self.overflow { self.left_out(ctx.ui, ctx.id) } else { Vec::new() };
        if out == self.hidden {
            return;
        }
        for (list, visible) in [(std::mem::take(&mut self.hidden), true), (out.clone(), false)] {
            for c in list {
                if let Some(cb) = ctx.ui.control_mut(c) {
                    cb.set_visible(visible);
                }
            }
        }
        self.hidden = out;
        // O teclado chega aos escondidos pelo "»".
        self.base.set_can_focus(!self.hidden.is_empty());
        ctx.invalidate();
    }

    /// O "»", na ponta direita.
    fn more_rect(&self) -> Option<RectF> {
        let b = self.base.bounds();
        (!self.hidden.is_empty()).then(|| RectF::new(b.width - self.base.padding().right - TOOLBAR_MORE + 4.0, 4.0, TOOLBAR_MORE - 4.0, b.height - 8.0))
    }

    /// Abre o menu com os que não couberam.
    fn open_more(&mut self, ctx: &mut EventCtx<'_>) {
        let Some(at) = self.more_rect() else { return };
        let menu = crate::menus::reuse_menu(ctx, &mut self.menu);
        for &c in &self.hidden {
            let text = |ui: &Ui, name: &str| ui.get_prop(c, name).ok().and_then(|v| v.to_str().ok().map(String::from)).filter(|t| !t.is_empty());
            let plain = !ctx.ui.component(c).is_some_and(|c| c.accepts_text());
            let hint = ctx.ui.control(c).map(|cb| cb.hint().to_string()).filter(|h| !h.is_empty());
            let caption = text(ctx.ui, "text").or_else(|| text(ctx.ui, "caption")).or(hint).filter(|_| plain && !has_items(ctx.ui, c));
            let mut item = crate::MenuItem::default();
            match caption {
                Some(caption) => {
                    item.text = caption;
                    item.icon = text(ctx.ui, "icon").unwrap_or_default();
                    // Só o dele: escondido na barra, ele não está habilitado "de verdade".
                    item.enabled = ctx.ui.control(c).is_some_and(|cb| cb.enabled());
                    item.checked = matches!(ctx.ui.get_prop(c, "checked"), Ok(aylis_core::PropValue::Bool(true)));
                }
                None => item.content = Some(c),
            }
            let clicks = item.content.is_none();
            let item = ctx.ui.add(item, menu);
            if clicks {
                ctx.ui.on_click(item, move |ui, _| {
                    ui.click(c);
                });
            }
        }
        let b = self.base.bounds();
        let anchor = ctx.ui.to_form(ctx.id, at.offset(b.x, b.y));
        crate::PopupMenu::popup_beside(ctx.ui, menu, anchor, ctx.id);
    }
}

/// O controle mostra uma lista de escolhas (`items`): no "»" ele aparece inteiro, e não como um
/// item com o texto dele.
fn has_items(ui: &Ui, id: ComponentId) -> bool {
    ui.get_prop(id, "items").is_ok()
}

/// O lugar do "»" e os filhos que mudam em execução.
impl aylis_core::LayoutHooks for ToolBar {
    fn content_inset(&self, _size: aylis_core::SizeF) -> aylis_core::Bounds {
        aylis_core::Bounds::new(0.0, 0.0, if self.hidden.is_empty() { 0.0 } else { TOOLBAR_MORE }, 0.0)
    }

    fn tracks_children(&self) -> bool {
        true
    }
}

/// O "»" para o leitor de tela.
impl aylis_core::AccessibleItems for ToolBar {
    fn access_items(&self, _ui: &Ui, _id: ComponentId) -> Vec<AccessItem> {
        self.more_rect().map(|r| AccessItem::new(ItemRole::Button, aylis_core::messages::t("Mais")).rect(r).has_popup(true)).into_iter().collect()
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, _index: usize, _: ItemAction) -> bool {
        self.open_more(ctx);
        true
    }
}

/// A largura de um filho mudou sem a barra mudar: refaz a conta.
struct FitAgain;

impl Default for ToolBar {
    fn default() -> Self {
        let mut base = ControlBase::new(400.0, 44.0);
        base.set_align(Align::Top).set_padding(6.0).set_cursor(CursorShape::Default);
        Self { base, overflow: false, hidden: Vec::new(), menu: None, hover: Cell::new(false) }
    }
}

impl Component for ToolBar {
    leaf_control!("ToolBar");

    properties! {
        overflow: bool => "Behavior"
    }

    fn layout_hooks(&self) -> Option<&dyn aylis_core::LayoutHooks> {
        Some(self)
    }

    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if matches!(name, "overflow" | "child_added" | "child_freed" | "padding") && (self.overflow || !self.hidden.is_empty()) {
            self.fit(ctx);
        }
    }

    fn resized(&mut self, ctx: &mut EventCtx<'_>) {
        self.fit(ctx);
    }

    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn std::any::Any) {
        if message.is::<FitAgain>() {
            self.fit(ctx);
        }
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let over = self.more_rect().is_some_and(|r| r.contains(event.position));
        if self.hover.replace(over) != over {
            ctx.repaint();
        }
    }

    fn pointer_leave(&mut self, ctx: &mut EventCtx<'_>) {
        if self.hover.replace(false) {
            ctx.repaint();
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button == PointerButton::Primary && self.more_rect().is_some_and(|r| r.contains(event.position)) {
            self.open_more(ctx);
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let ours = ctx.ui.focused(ctx.ui.root_of(ctx.id)) == Some(ctx.id);
        if ours && !self.hidden.is_empty() && matches!(event.key, Key::Enter | Key::Space | Key::Down) {
            self.open_more(ctx);
            ctx.set_handled();
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let s = ctx.style;
        let r = ctx.rect;
        canvas.fill_rect(r, 0.0, &Brush::Solid(s.fill));
        canvas.draw_line(PointF::new(r.x, r.bottom() - 0.5), PointF::new(r.right(), r.bottom() - 0.5), &Stroke::new(s.border_color, 1.0));
        if self.overflow && !ctx.design && self.left_out(ctx.ui, ctx.id) != self.hidden {
            let me = ctx.id;
            ctx.ui.poster().post_to(me, move |ui| {
                ui.send_message(me, &FitAgain);
            });
        }
        let Some(more) = self.more_rect() else { return };
        if self.hover.get() {
            canvas.fill_rect(more, 5.0, &Brush::Solid(s.text.with_opacity(0.08)));
        }
        let c = more.center();
        let st = Stroke::new(s.text, 1.5);
        for x in [c.x - 4.0, c.x + 1.0] {
            canvas.draw_line(PointF::new(x, c.y - 4.0), PointF::new(x + 4.0, c.y), &st);
            canvas.draw_line(PointF::new(x + 4.0, c.y), PointF::new(x, c.y + 4.0), &st);
        }
        if ctx.state.focused {
            canvas.stroke_rect(more.inflate(-1.0), 5.0, &Stroke::new(ctx.theme.color("focus_ring"), 2.0));
        }
    }
}

/// A página `index` aparece pela primeira vez: `on_first_show`, uma vez só, antes do `on_show`.
/// É onde o app monta o conteúdo pesado (a criação adiada).
fn first_show(ui: &mut Ui, tabs: &[ComponentId], index: i64) {
    if ui.design_mode() {
        return;
    }
    let Some(&page) = usize::try_from(index).ok().and_then(|i| tabs.get(i)) else { return };
    if ui.get_mut::<TabItem>(page).is_some_and(|t| !std::mem::replace(&mut t.seen, true)) {
        ui.queue_event(page, "on_first_show", EventArgs::None);
    }
}

/// A página que ficou à vista avisa: `on_show` (C18 do Tabernáculo).
fn show_page(ui: &mut Ui, tabs: &[ComponentId], index: i64) {
    first_show(ui, tabs, index);
    if let Some(&page) = usize::try_from(index).ok().and_then(|i| tabs.get(i)) {
        ui.queue_event(page, "on_show", EventArgs::None);
    }
}
