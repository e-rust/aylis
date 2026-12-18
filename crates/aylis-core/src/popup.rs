//! O serviço de popup: o que todo componente que abre uma camada por cima do form usa (a lista
//! de um ComboBox, o calendário de um campo de data, o seletor de cor, as ações de um
//! SpeedDial, um Popover, uma folha que fecha por fora).
//!
//! Antes, cada componente abria a sua camada do seu jeito, e cada cópia esquecia um caso (a
//! auditoria de 12/2026, N1): abria fora da janela, não fechava com o clique fora, o teclado não
//! chegava nela, ficava órfã quando o dono saía. Aqui fica uma vez só:
//!
//! - **onde abre** ([`place_popup`], [`Ui::place_popup`]): do lado pedido; não cabendo, do
//!   oposto; não cabendo em nenhum, do lado com mais lugar (encolhendo, se a camada aceita) e
//!   presa à área do form ou do pedaço do form num monitor ([`Ui::popup_area`]);
//! - **o que fica aberto** ([`Ui::open_popup`], [`Ui::show_popup`]): o núcleo guarda a camada e
//!   o dono. O mouse apertado fora dos dois e o Esc que ninguém usou fecham; o teclado do dono
//!   passa antes pela camada que pede ([`PopupOptions::keys`]); liberar, esconder ou desligar o
//!   dono fecha; o foco que estava na camada volta para quem o tinha;
//! - **fechar** ([`Ui::close_popup`]): a camada guardada viva ([`Popup::dismissed`]) se esconde, a
//!   outra é liberada, e o dono fica sabendo pelo [`Component::notification`].
//!
//! O componente continua dono do que é dele (o valor escolhido, o Esc que desfaz a cor, a
//! seta que muda de linha): o serviço só cuida do ciclo da camada.
//!
//! [`Popup::dismissed`]: crate::Popup::dismissed
//! [`Component::notification`]: crate::Component::notification

use crate::component::{Component, ComponentId};
use crate::geometry::{RectF, SizeF};
use crate::ui::Ui;

/// De que lado da âncora a camada prefere abrir.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PopupSide {
    /// Embaixo (o padrão das listas e dos calendários).
    #[default]
    Below,
    Above,
    Right,
    Left,
}

impl PopupSide {
    /// O lado oposto.
    pub fn opposite(self) -> Self {
        match self {
            Self::Below => Self::Above,
            Self::Above => Self::Below,
            Self::Right => Self::Left,
            Self::Left => Self::Right,
        }
    }

    fn vertical(self) -> bool {
        matches!(self, Self::Below | Self::Above)
    }

    /// Abre depois da âncora (embaixo ou à direita).
    fn after(self) -> bool {
        matches!(self, Self::Below | Self::Right)
    }
}

/// Como a camada se alinha à âncora no outro eixo (na horizontal, para quem abre embaixo).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PopupAlign {
    /// No começo da âncora (a esquerda do campo).
    #[default]
    Start,
    Center,
    /// No fim da âncora (a direita do botão).
    End,
}

/// Onde a camada quer abrir em relação à âncora.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopupPlacement {
    pub side: PopupSide,
    pub align: PopupAlign,
    /// A distância até a âncora.
    pub gap: f32,
    /// A distância mínima até a borda da área.
    pub margin: f32,
    /// A camada pode encolher no eixo em que abre até este tamanho (a lista, o menu, que
    /// rolam): `None`, ela não encolhe e, sem lugar, desliza para dentro da área (cobrindo a
    /// âncora).
    pub min_length: Option<f32>,
    /// A camada pode estreitar no outro eixo até este tamanho, se a área for menor que ela.
    pub min_breadth: Option<f32>,
}

impl Default for PopupPlacement {
    fn default() -> Self {
        Self { side: PopupSide::Below, align: PopupAlign::Start, gap: 2.0, margin: 4.0, min_length: None, min_breadth: None }
    }
}

impl PopupPlacement {
    pub fn new(side: PopupSide) -> Self {
        Self { side, ..Default::default() }
    }

    pub fn align(mut self, align: PopupAlign) -> Self {
        self.align = align;
        self
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    pub fn margin(mut self, margin: f32) -> Self {
        self.margin = margin;
        self
    }

    /// Encolhe no eixo em que abre até `min` (as listas e os menus, que rolam).
    pub fn shrink(mut self, min: f32) -> Self {
        self.min_length = Some(min);
        self
    }

    /// Estreita no outro eixo até `min`, se a área for menor.
    pub fn narrow(mut self, min: f32) -> Self {
        self.min_breadth = Some(min);
        self
    }
}

/// Onde a camada ficou e de que lado da âncora (para quem arredonda o tamanho, como a lista em
/// linhas inteiras, e mantém a ponta encostada na âncora).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub rect: RectF,
    pub side: PopupSide,
}

/// Onde fica uma camada de tamanho `size` aberta ao lado de `anchor`, dentro de `area` (tudo
/// nas coordenadas do form): do lado pedido, se couber; senão do oposto, se couber; senão do
/// lado com mais lugar. Sem lugar, a camada que encolhe ([`PopupPlacement::shrink`]) fica do
/// tamanho do lugar, e a que não encolhe desliza para dentro da área, cobrindo a âncora. No
/// outro eixo, alinhada à âncora e presa à área. Nunca sai da área, a não ser que seja maior
/// que ela (aí fica no começo).
pub fn place_popup(area: RectF, anchor: RectF, size: SizeF, p: &PopupPlacement) -> Placed {
    let vertical = p.side.vertical();
    // O eixo em que abre (`main`) e o outro (`cross`), como (início, tamanho).
    let (area_main, area_cross) = if vertical { ((area.y, area.height), (area.x, area.width)) } else { ((area.x, area.width), (area.y, area.height)) };
    let (anchor_main, anchor_cross) = if vertical { ((anchor.y, anchor.height), (anchor.x, anchor.width)) } else { ((anchor.x, anchor.width), (anchor.y, anchor.height)) };
    let (want_main, want_cross) = if vertical { (size.height, size.width) } else { (size.width, size.height) };

    let lo = area_main.0 + p.margin;
    let hi = area_main.0 + area_main.1 - p.margin;
    let room_after = hi - (anchor_main.0 + anchor_main.1 + p.gap);
    let room_before = (anchor_main.0 - p.gap) - lo;
    let (room_pref, room_opp) = if p.side.after() { (room_after, room_before) } else { (room_before, room_after) };
    let side = if want_main <= room_pref || (want_main > room_opp && room_pref >= room_opp) { p.side } else { p.side.opposite() };
    let room = if side.after() { room_after } else { room_before };

    let mut main = want_main;
    if let Some(min) = p.min_length {
        main = main.min(room.max(min)).min(area_main.1.max(0.0));
    }
    let start = if side.after() { anchor_main.0 + anchor_main.1 + p.gap } else { anchor_main.0 - p.gap - main };
    let main_pos = clamp_into(start, main, area_main, p.margin);

    let mut cross = want_cross;
    if let Some(min) = p.min_breadth {
        cross = cross.min((area_cross.1 - 2.0 * p.margin).max(min));
    }
    let cross_start = match p.align {
        PopupAlign::Start => anchor_cross.0,
        PopupAlign::Center => anchor_cross.0 + (anchor_cross.1 - cross) / 2.0,
        PopupAlign::End => anchor_cross.0 + anchor_cross.1 - cross,
    };
    let cross_pos = clamp_into(cross_start, cross, area_cross, p.margin);

    let rect = if vertical { RectF::new(cross_pos, main_pos, cross, main) } else { RectF::new(main_pos, cross_pos, main, cross) };
    Placed { rect, side }
}

/// `pos` (com o tamanho `len`) preso a `(início, tamanho)` com a margem; maior que a área, fica
/// no começo (a margem cede primeiro).
fn clamp_into(pos: f32, len: f32, (start, size): (f32, f32), margin: f32) -> f32 {
    let lo = start + margin.min((size - len).max(0.0));
    let hi = start + size - margin - len;
    pos.min(hi).max(lo)
}

/// O que fecha a camada aberta e o que ela recebe ([`Ui::open_popup`], [`Ui::show_popup`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PopupOptions {
    /// O mouse apertado fora dela e fora do dono fecha (padrão: sim).
    pub outside_press: bool,
    /// O Esc que nem o foco nem os pais dele usaram fecha (padrão: sim).
    pub escape: bool,
    /// As teclas do dono (com o foco nele) passam antes por ela: o calendário de um campo de
    /// data anda com as setas (padrão: não; o dono trata).
    pub keys: bool,
    /// Fecha quando o dono é escondido ou desligado (padrão: sim).
    pub with_owner: bool,
    /// Fecha quando o foco sai dela (o Popover aberto com o foco: o Tab que sai do último
    /// campo; padrão: não).
    pub focus_out: bool,
}

impl Default for PopupOptions {
    fn default() -> Self {
        Self { outside_press: true, escape: true, keys: false, with_owner: true, focus_out: false }
    }
}

impl PopupOptions {
    pub fn keys(mut self, keys: bool) -> Self {
        self.keys = keys;
        self
    }

    pub fn outside_press(mut self, on: bool) -> Self {
        self.outside_press = on;
        self
    }

    pub fn escape(mut self, on: bool) -> Self {
        self.escape = on;
        self
    }

    pub fn focus_out(mut self, on: bool) -> Self {
        self.focus_out = on;
        self
    }
}

/// Uma camada aberta.
#[derive(Clone, Copy, Debug)]
struct OpenPopup {
    popup: ComponentId,
    owner: Option<ComponentId>,
    /// Quem tinha o foco quando ela abriu (o recebe de volta, se o foco estava nela).
    focus_before: Option<ComponentId>,
    options: PopupOptions,
    /// Criada pelo serviço ([`Ui::open_popup`]): ao fechar, é sempre liberada.
    transient: bool,
}

/// As camadas abertas pelo serviço (de todos os forms), na ordem em que abriram.
#[derive(Default)]
struct OpenPopups(Vec<OpenPopup>);

impl Ui {
    /// Onde fica uma camada de tamanho `size` que `owner` abre ao lado de `anchor` (nas
    /// coordenadas do form): [`place_popup`] na área do form ou do pedaço dele em que a âncora
    /// está ([`Ui::popup_area`]).
    pub fn place_popup(&self, owner: ComponentId, anchor: RectF, size: SizeF, placement: &PopupPlacement) -> Placed {
        let area = self.popup_area(self.root_of(owner), anchor.center());
        place_popup(area, anchor, size, placement)
    }

    /// O retângulo de `id` nas coordenadas do form (a âncora para [`Ui::place_popup`]).
    pub fn anchor_rect(&self, id: ComponentId) -> RectF {
        self.absolute_rect(id).unwrap_or_default()
    }

    /// Abre `popup` como camada do form de `owner`, ao lado de `anchor` (no form), do tamanho
    /// `size` posto por [`place_popup`]: a camada fica por cima de tudo, acompanha o dono na
    /// rolagem ([`Ui::follow`]) e fecha como [`PopupOptions`] diz. O dono continua com o foco.
    /// Devolve a camada e onde ela ficou.
    pub fn open_popup<C: Component>(&mut self, owner: ComponentId, popup: C, anchor: RectF, size: SizeF, placement: &PopupPlacement, options: PopupOptions) -> (ComponentId, Placed) {
        let placed = self.place_popup(owner, anchor, size, placement);
        let id = self.open_popup_at(owner, popup, placed.rect, options);
        (id, placed)
    }

    /// O mesmo que [`Ui::open_popup`], no retângulo `rect` (no form) que o componente já
    /// calculou com [`Ui::place_popup`] (a lista arredondada em linhas inteiras).
    pub fn open_popup_at<C: Component>(&mut self, owner: ComponentId, popup: C, rect: RectF, options: PopupOptions) -> ComponentId {
        let root = self.root_of(owner);
        let id = self.add(popup, root);
        if let Some(cb) = self.control_mut(id) {
            cb.set_align(crate::Align::None);
            cb.set_rect(rect.x, rect.y, rect.width, rect.height);
        }
        self.follow(id, owner);
        self.register_popup(id, Some(owner), options, true);
        id
    }

    /// Guarda `popup` (um componente que já existe e se mostra sozinho: um Popover, a paleta de
    /// comandos, uma folha) como camada aberta de `owner` (ou de ninguém): o clique fora e o Esc
    /// passam a fechá-la ([`Ui::close_popup`], que chama o [`Popup::dismissed`] dela).
    ///
    /// [`Popup::dismissed`]: crate::Popup::dismissed
    pub fn show_popup(&mut self, popup: ComponentId, owner: Option<ComponentId>, options: PopupOptions) {
        self.register_popup(popup, owner, options, false);
    }

    fn register_popup(&mut self, popup: ComponentId, owner: Option<ComponentId>, options: PopupOptions, transient: bool) {
        let focus_before = self.focused(self.root_of(popup)).filter(|&f| f != popup);
        let list = &mut self.extension::<OpenPopups>().0;
        list.retain(|p| p.popup != popup);
        list.push(OpenPopup { popup, owner, focus_before, options, transient });
    }

    /// A camada fechou por dentro (o componente se escondeu sozinho): o núcleo a esquece, sem
    /// mexer nela.
    pub fn forget_popup(&mut self, popup: ComponentId) {
        if let Some(list) = self.open_list_mut() {
            list.0.retain(|p| p.popup != popup);
        }
    }

    /// A camada aberta por `owner` pelo serviço, se houver.
    pub fn popup_of(&self, owner: ComponentId) -> Option<ComponentId> {
        self.extension_ref::<OpenPopups>()?.0.iter().rev().find(|p| p.owner == Some(owner) && self.contains(p.popup)).map(|p| p.popup)
    }

    /// `popup` está aberta pelo serviço.
    /// (A camada que se esconde sozinha sai da lista com [`Ui::forget_popup`]; no meio de um
    /// evento dela, o componente está fora do `Ui`, e só a lista responde.)
    pub fn is_popup_open(&self, popup: ComponentId) -> bool {
        self.extension_ref::<OpenPopups>().is_some_and(|l| l.0.iter().any(|p| p.popup == popup)) && self.contains(popup)
    }

    /// O dono de uma camada: o guardado pelo serviço ou o que ela diz ([`Popup::dies_with`]).
    ///
    /// [`Popup::dies_with`]: crate::Popup::dies_with
    pub fn popup_owner(&self, popup: ComponentId) -> Option<ComponentId> {
        self.open_entry(popup).and_then(|p| p.owner).or_else(|| self.component(popup).and_then(|c| c.popup()).and_then(|p| p.dies_with()))
    }

    fn open_entry(&self, popup: ComponentId) -> Option<OpenPopup> {
        self.extension_ref::<OpenPopups>()?.0.iter().find(|p| p.popup == popup).copied()
    }

    /// As camadas do serviço abertas no form `root`, da mais antiga à mais nova.
    pub(crate) fn service_popups(&self, root: ComponentId) -> Vec<(ComponentId, Option<ComponentId>, PopupOptions)> {
        let Some(list) = self.extension_ref::<OpenPopups>() else { return Vec::new() };
        list.0.iter().filter(|p| self.contains(p.popup) && self.root_of(p.popup) == root).map(|p| (p.popup, p.owner, p.options)).collect()
    }

    /// Fecha a camada: o foco que estava nela volta para quem o tinha antes dela (ou para o
    /// dono); a que se guarda viva ([`Popup::dismissed`]) se esconde, a outra é liberada (o
    /// dono fica sabendo pelo `notification`); o dono repinta. Devolve se havia o que fechar.
    ///
    /// [`Popup::dismissed`]: crate::Popup::dismissed
    pub fn close_popup(&mut self, popup: ComponentId) -> bool {
        if !self.contains(popup) {
            self.forget_popup(popup);
            return false;
        }
        // No meio de um evento dela mesma (o componente está fora do `Ui`): a criada pelo
        // serviço sai já (o `free` aceita quem está no meio de um evento: o clique no dia do
        // calendário fecha na hora); a que pode se guardar viva (o `dismissed`) fecha logo depois.
        let busy = self.component(popup).is_none();
        if busy && !self.open_entry(popup).is_some_and(|e| e.transient) {
            self.poster().post(move |ui| {
                ui.close_popup(popup);
            });
            return true;
        }
        let entry = self.open_entry(popup);
        self.forget_popup(popup);
        let owner = entry.and_then(|e| e.owner).or_else(|| self.component(popup).and_then(|c| c.popup()).and_then(|p| p.dies_with()));
        let root = self.root_of(popup);
        let focus_inside = self.focused(root).is_some_and(|f| self.is_ancestor(popup, f) || f == popup);
        if focus_inside {
            let back = entry.and_then(|e| e.focus_before).into_iter().chain(owner).find(|&c| c != popup && self.contains(c) && !self.is_ancestor(popup, c) && self.is_effectively_enabled(c));
            let moved = back.is_some_and(|b| self.return_focus(b));
            if !moved {
                self.clear_focus(root);
            }
        }
        let kept = !busy && self.with_component(popup, |c, ctx| c.popup_mut().is_some_and(|p| p.dismissed(ctx))).unwrap_or(false);
        if !kept {
            self.free(popup);
        } else {
            self.unfollow(popup);
            self.damage(popup);
        }
        if let Some(owner) = owner.filter(|&o| self.contains(o)) {
            self.damage(owner);
        }
        true
    }

    /// A tecla do dono `owner` vai antes para a camada dele que pede o teclado
    /// ([`PopupOptions::keys`]).
    pub(crate) fn key_popup_of(&self, owner: ComponentId) -> Option<ComponentId> {
        let list = self.extension_ref::<OpenPopups>()?;
        list.0.iter().rev().find(|p| p.options.keys && p.owner == Some(owner) && self.cb(p.popup).is_some_and(|cb| cb.visible())).map(|p| p.popup)
    }

    /// O Esc que ninguém usou: fecha a camada mais nova do form que fecha com ele.
    pub(crate) fn close_popup_on_escape(&mut self, root: ComponentId) -> bool {
        let top = self.service_popups(root).into_iter().rev().find(|&(p, _, o)| o.escape && self.cb(p).is_none_or(|cb| cb.visible()));
        match top {
            Some((p, _, _)) => self.close_popup(p),
            None => false,
        }
    }

    /// O foco foi para `focused`: as camadas que fecham quando o foco sai delas
    /// ([`PopupOptions::focus_out`]) e não o contêm fecham. O foco no dono (o botão que abriu o
    /// popover, clicado para fechá-lo) não fecha, como o clique nele: senão o popover fechava no
    /// apertar e o `on_click` do botão o abria de novo.
    pub(crate) fn close_popups_left_by_focus(&mut self, root: ComponentId, focused: ComponentId) {
        let Some(list) = self.extension_ref::<OpenPopups>() else { return };
        let doomed: Vec<ComponentId> = list
            .0
            .iter()
            .filter(|p| p.options.focus_out && p.popup != focused && !self.is_ancestor(p.popup, focused))
            .filter(|p| !p.owner.is_some_and(|o| o == focused || self.is_ancestor(o, focused)))
            .filter(|p| self.contains(p.popup) && self.root_of(p.popup) == root)
            .map(|p| p.popup)
            .collect();
        for p in doomed {
            self.close_popup(p);
        }
    }

    /// As camadas cujo dono saiu da tela (escondido ou desligado, nele ou num pai) fecham:
    /// chamada quando `changed` mudou o `visible` ou o `enabled`, e no layout.
    pub(crate) fn close_popups_of_unusable(&mut self, changed: Option<ComponentId>) {
        let Some(list) = self.extension_ref::<OpenPopups>() else { return };
        let doomed: Vec<ComponentId> = list
            .0
            .iter()
            .filter(|p| p.options.with_owner)
            .filter_map(|p| p.owner.map(|o| (p.popup, o)))
            .filter(|&(_, o)| changed.is_none_or(|c| c == o || self.is_ancestor(c, o)))
            .filter(|&(_, o)| !self.contains(o) || !self.is_effectively_enabled(o))
            .map(|(p, _)| p)
            .collect();
        for p in doomed {
            self.close_popup(p);
        }
    }

    /// Os liberados (`gone`) levam as camadas de que são donos, e as camadas liberadas saem da
    /// lista. Chamada pelo `free`.
    pub(crate) fn popups_dying_with(&mut self, gone: &dyn Fn(&ComponentId) -> bool) -> Vec<ComponentId> {
        let Some(list) = self.open_list_mut() else { return Vec::new() };
        let dying: Vec<ComponentId> = list.0.iter().filter(|p| p.owner.is_some_and(|o| gone(&o)) && !gone(&p.popup)).map(|p| p.popup).collect();
        list.0.retain(|p| !gone(&p.popup) && !p.owner.is_some_and(|o| gone(&o)));
        dying
    }

    /// A lista, se alguma camada já abriu (sem criá-la à toa).
    fn open_list_mut(&mut self) -> Option<&mut OpenPopups> {
        self.extension_ref::<OpenPopups>()?;
        Some(self.extension::<OpenPopups>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: RectF = RectF { x: 0.0, y: 0.0, width: 400.0, height: 300.0 };

    #[test]
    fn opens_on_the_preferred_side_when_it_fits() {
        let p = place_popup(AREA, RectF::new(20.0, 20.0, 100.0, 30.0), SizeF::new(200.0, 100.0), &PopupPlacement::default());
        assert_eq!(p.side, PopupSide::Below);
        assert_eq!(p.rect, RectF::new(20.0, 52.0, 200.0, 100.0));
    }

    #[test]
    fn flips_to_the_opposite_side() {
        let p = place_popup(AREA, RectF::new(20.0, 250.0, 100.0, 30.0), SizeF::new(200.0, 100.0), &PopupPlacement::default());
        assert_eq!(p.side, PopupSide::Above);
        assert_eq!(p.rect.bottom(), 248.0);
        let p = place_popup(AREA, RectF::new(10.0, 10.0, 30.0, 30.0), SizeF::new(100.0, 50.0), &PopupPlacement::new(PopupSide::Left));
        assert_eq!(p.side, PopupSide::Right, "sem lugar à esquerda, vira para a direita");
        assert_eq!(p.rect.x, 42.0);
    }

    #[test]
    fn no_side_fits_slides_inside_or_shrinks() {
        // 290 de altura num form de 300 com o campo no meio: nenhum lado cabe.
        let anchor = RectF::new(20.0, 120.0, 150.0, 30.0);
        let p = place_popup(AREA, anchor, SizeF::new(280.0, 290.0), &PopupPlacement::default());
        assert!(p.rect.y >= 4.0 && p.rect.bottom() <= 296.0, "{:?}", p.rect);
        let p = place_popup(AREA, anchor, SizeF::new(150.0, 600.0), &PopupPlacement::default().shrink(32.0));
        assert_eq!(p.side, PopupSide::Below, "o lado com mais lugar");
        assert_eq!(p.rect, RectF::new(20.0, 152.0, 150.0, 144.0));
    }

    #[test]
    fn bigger_than_the_area_stays_at_the_start() {
        let p = place_popup(RectF::new(0.0, 0.0, 240.0, 300.0), RectF::new(100.0, 20.0, 100.0, 30.0), SizeF::new(280.0, 100.0), &PopupPlacement::default());
        assert_eq!(p.rect.x, 0.0);
        let p = place_popup(RectF::new(0.0, 0.0, 240.0, 300.0), RectF::new(100.0, 20.0, 100.0, 30.0), SizeF::new(280.0, 100.0), &PopupPlacement::default().narrow(100.0));
        assert_eq!((p.rect.x, p.rect.width), (4.0, 232.0));
    }

    #[test]
    fn aligns_to_the_end_and_center() {
        let anchor = RectF::new(200.0, 20.0, 100.0, 30.0);
        let p = place_popup(AREA, anchor, SizeF::new(60.0, 40.0), &PopupPlacement::default().align(PopupAlign::End));
        assert_eq!(p.rect.right(), 300.0);
        let p = place_popup(AREA, anchor, SizeF::new(60.0, 40.0), &PopupPlacement::default().align(PopupAlign::Center));
        assert_eq!(p.rect.x, 220.0);
    }
}
