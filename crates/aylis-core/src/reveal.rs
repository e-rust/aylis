//! Manter à vista: o teclado do celular (ou uma barra do sistema) cobre parte do form, e o
//! campo com foco tem de aparecer. [`Ui::reveal`] rola os contêineres em volta
//! (`ScrollBox`) e, se ainda não bastar, o próprio form; o form também rola com o dedo (ou a
//! roda) quando o conteúdo não cabe, como uma página. Nada a configurar: vale para todo
//! form.

use crate::component::ComponentId;
use crate::geometry::PointF;
use crate::ui::Ui;

/// Folga entre o controle mostrado e a borda da área visível.
const MARGIN: f32 = 8.0;

/// A rolagem pedida pelo "trazer à vista" a um contêiner com rolagem própria
/// ([`OwnScroll`](crate::component::OwnScroll)): quanto somar ao deslocamento (x, y), já
/// limitado ao máximo dele.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RevealScroll(pub PointF);

impl Ui {
    /// Quanto o form `root` pode rolar: o que o conteúdo passa da parte da janela que não
    /// está coberta (pelo teclado, pela barra de início...).
    pub(crate) fn form_scroll_max(&self, root: ComponentId) -> f32 {
        let Some(cb) = self.cb(root) else { return 0.0 };
        // O form que não rola nunca (`fixed_content`).
        if self.component(root).and_then(|c| c.layout_hooks()).is_some_and(|h| !h.scrolls_content()) {
            return 0.0;
        }
        let visible = cb.bounds().height - cb.safe_area.bottom;
        let content = cb.content_size().height;
        // Passando, sobra a folga embaixo (o último campo não encosta no teclado). Meio ponto de
        // tolerância: a conta em `f32` de um conteúdo do tamanho exato da tela (densidade 2,625)
        // passava 0,00003 dela, e a tela inteira rolava os 8 da folga.
        if content > visible + 0.5 { content + MARGIN - visible } else { 0.0 }
    }

    /// Rola o necessário (os contêineres que rolam em volta e, por último, o form) para o
    /// controle `id` ficar inteiro na área visível. O aylis chama sozinho quando o teclado
    /// do celular abre sobre o campo com foco.
    pub fn reveal(&mut self, id: ComponentId) {
        self.reveal_with(id, false);
    }

    /// Rola para o controle `id` ficar no alto da área visível (o menu de uma página que leva
    /// à seção), e não só o necessário para ele aparecer, como no [`Ui::reveal`].
    pub fn reveal_top(&mut self, id: ComponentId) {
        self.reveal_with(id, true);
    }

    /// Rola o mínimo, nas caixas que rolam em volta de `id` (as de dentro primeiro, e as de
    /// fora até a de dentro aparecer), para ele ficar inteiro à vista. Não rola o form nem dá
    /// o foco. O `set_focus` chama sozinho: o Tab para um campo fora da vista rola até ele.
    pub fn scroll_into_view(&mut self, id: ComponentId) {
        self.reveal_in_boxes(id);
    }

    /// Só as caixas que rolam (o [`Ui::scroll_into_view`]); sem nenhuma em volta, nem refaz o
    /// layout (o `set_focus` de todo dia não custa nada a mais).
    pub(crate) fn reveal_in_boxes(&mut self, id: ComponentId) {
        let root = self.root_of(id);
        let mut boxes = Vec::new();
        let mut current = self.parent(id);
        while let Some(a) = current.filter(|&a| a != root) {
            let axes = self.component(a).map_or((false, false), |c| c.scroll_axes());
            if axes.0 || axes.1 {
                boxes.push((a, axes));
            }
            current = self.parent(a);
        }
        if boxes.is_empty() {
            return;
        }
        self.update_layout();
        for (a, axes) in boxes {
            self.reveal_in(a, id, root, false, axes);
        }
    }

    fn reveal_with(&mut self, id: ComponentId, at_top: bool) {
        self.update_layout();
        let root = self.root_of(id);
        let mut current = self.parent(id);
        while let Some(a) = current {
            let axes = if a == root { (false, true) } else { self.component(a).map_or((false, false), |c| c.scroll_axes()) };
            if axes.1 {
                self.reveal_in(a, id, root, at_top, (false, true));
            }
            if a == root {
                break;
            }
            current = self.parent(a);
        }
    }

    /// Rola `container` nos eixos `axes` (horizontal, vertical) para `id` aparecer.
    fn reveal_in(&mut self, container: ComponentId, id: ComponentId, root: ComponentId, at_top: bool, axes: (bool, bool)) {
        let (Some(r), Some(area)) = (self.absolute_rect(id), self.absolute_rect(container)) else { return };
        let Some(form) = self.cb(root) else { return };
        let (safe, form_height) = (form.safe_area, form.bounds().height);
        let Some(cb) = self.cb(container) else { return };
        // A rolagem própria do contêiner (a `VirtualList`), ou a do `ControlBase`.
        let own = self.component(container).and_then(|c| c.own_scroll()).map(|o| (o.scroll_position(), o.scroll_max(self)));
        let offset = own.map_or(cb.scroll_offset(), |(at, _)| at);
        let mut to = offset;
        if axes.1 {
            let top = area.y.max(safe.top) + MARGIN;
            let bottom = area.bottom().min(form_height - safe.bottom) - MARGIN;
            let max = if let Some((_, max)) = own {
                max.y
            } else if container == root {
                self.form_scroll_max(root)
            } else {
                (cb.content_size().height - cb.bounds().height).max(0.0)
            };
            let delta = if at_top || r.height > bottom - top || r.y < top {
                r.y - top // no alto (pedido, ou maior que a área: mostra o começo)
            } else if r.bottom() > bottom {
                r.bottom() - bottom
            } else {
                0.0
            };
            if delta != 0.0 {
                to.y = (offset.y + delta).clamp(0.0, max);
            }
        }
        if axes.0 {
            let (left, right) = (area.x + MARGIN, area.right() - MARGIN);
            let max = own.map_or((cb.content_size().width - cb.bounds().width).max(0.0), |(_, max)| max.x);
            let delta = if r.width > right - left || r.x < left {
                r.x - left
            } else if r.right() > right {
                r.right() - right
            } else {
                0.0
            };
            if delta != 0.0 {
                to.x = (offset.x + delta).clamp(0.0, max);
            }
        }
        if (to.y - offset.y).abs() < 0.5 && (to.x - offset.x).abs() < 0.5 {
            return;
        }
        if own.is_some() {
            self.send_message(container, &RevealScroll(PointF::new(to.x - offset.x, to.y - offset.y)));
        } else if let Some(cb) = self.cb_mut(container) {
            cb.set_scroll_offset(to);
        }
        self.invalidate();
        self.update_layout();
        self.request_repaint();
    }

    /// A roda (ou o dedo) que nenhum controle tratou rola o form, se o conteúdo não cabe.
    pub(crate) fn scroll_form(&mut self, root: ComponentId, delta: f32) -> bool {
        let max = self.form_scroll_max(root);
        let Some(cb) = self.cb(root) else { return false };
        let offset = cb.scroll_offset();
        let y = (offset.y - delta).clamp(0.0, max);
        if (y - offset.y).abs() < 0.01 {
            return false;
        }
        if let Some(cb) = self.cb_mut(root) {
            cb.set_scroll_offset(PointF::new(offset.x, y));
        }
        self.invalidate();
        self.request_repaint();
        true
    }
}
