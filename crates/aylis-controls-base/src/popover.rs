//! Popover: um cartão flutuante ancorado num componente (a ficha de informação, a caixa de
//! opções de um botão), que fecha com o clique fora ou com o Escape. O relatório do
//! Tabernáculo, C15.

use aylis_core::{Component, ComponentId, EventArgs, EventCtx, Key, KeyEvent, PropEnum, PropValue, Ui, properties};

use crate::Rectangle;

/// De que lado do componente o [`Popover`] abre.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PopoverPlacement {
    /// Embaixo (em cima, se não couber).
    #[default]
    Bottom,
    Top,
    Right,
    Left,
}

impl PropEnum for PopoverPlacement {
    const NAMES: &'static [&'static str] = &["bottom", "top", "right", "left"];
    fn from_index(i: usize) -> Option<Self> {
        [Self::Bottom, Self::Top, Self::Right, Self::Left].get(i).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Cartão flutuante (o popover das bibliotecas web): desenhado no form
/// com os filhos, fica escondido até `popup(anchor)`, que o abre ao lado de `anchor`, por cima
/// de tudo e sem sair do form. Fecha com o clique fora, o Escape ou `close()`, e avisa em
/// `on_close`. A aparência é o estilo `Popover` do tema.
///
/// O `on_open` vem depois de ele achar o lugar e antes de aparecer: o handler pode mudar o
/// `left`/`top` (e o tamanho), e ele acompanha a âncora com essa distância. As animações
/// filhas com `trigger: open` rodam ao abrir e voltam ao fechar, e ele só some quando elas
/// terminam. O clique na âncora não conta como fora: o botão que abre também fecha (no
/// `on_click` dele, `close()` se `is_open`).
pub struct Popover {
    pub base: Rectangle,
    /// De que lado do componente abre: `bottom` (em cima, se não couber), `top`, `right` ou
    /// `left`.
    pub placement: PopoverPlacement,
    /// A distância até o componente.
    pub gap: f32,
    anchor: Option<ComponentId>,
    /// Aberto pelo `popup_hover` (sem o foco).
    hover: bool,
    /// Fechando: as animações `open` voltando; o timer que o esconde quando elas terminam.
    close_timer: Option<u64>,
}

impl Default for Popover {
    fn default() -> Self {
        let mut base = Rectangle::new(260.0, 160.0);
        base.base.set_visible(false).set_can_focus(true).set_tab_stop(false);
        Self { base, placement: PopoverPlacement::Bottom, gap: 6.0, anchor: None, hover: false, close_timer: None }
    }
}

impl Popover {
    /// Abre ao lado de `anchor` (do mesmo form).
    pub fn popup(ui: &mut Ui, id: ComponentId, anchor: ComponentId) -> Result<(), String> {
        Self::open_beside(ui, id, anchor, true)
    }

    /// Abre ao lado de `anchor` sem tomar o foco (o cartão de hover, `hover_card`): quem
    /// estava digitando continua no campo.
    pub fn popup_hover(ui: &mut Ui, id: ComponentId, anchor: ComponentId) -> Result<(), String> {
        Self::open_beside(ui, id, anchor, false)
    }

    /// Abre com o canto de cima e à esquerda em `point` (coordenadas da janela do form em que o
    /// popover está), sem sair do form: o menu de um ponto do gráfico, a ficha de um lugar do
    /// mapa.
    pub fn popup_at(ui: &mut Ui, id: ComponentId, point: aylis_core::PointF) -> Result<(), String> {
        if ui.get::<Popover>(id).is_none() {
            return Err("não é um Popover".into());
        }
        let root = ui.root_of(id);
        Self::move_to_root(ui, id, root)?;
        let (w, h) = ui.control(id).map(|cb| (cb.width(), cb.height())).unwrap_or((260.0, 160.0));
        // O ponto vira uma âncora sem tamanho: embaixo e à direita dele, sem sair do form.
        let anchor = aylis_core::RectF::new(point.x, point.y, 0.0, 0.0);
        let place = ui.place_popup(root, anchor, aylis_core::SizeF::new(w, h), &aylis_core::PopupPlacement::default().gap(0.0));
        let (x, y) = (place.rect.x, place.rect.y);
        ui.unfollow(id);
        if let Some(cb) = ui.control_mut(id) {
            cb.set_align(aylis_core::Align::None);
            cb.set_rect(x, y, w, h);
            cb.set_visible(true);
        }
        if let Some(p) = ui.get_mut::<Popover>(id) {
            p.anchor = None;
            p.hover = false;
        }
        Self::opened(ui, id);
        ui.show_popup(id, None, aylis_core::PopupOptions::default().focus_out(true));
        ui.set_focus(id);
        ui.play_open_animations(id, true);
        ui.invalidate();
        Ok(())
    }

    /// Na raiz do form, a última: por cima de tudo e fora do recorte dos contêineres. O nome e
    /// os handlers continuam os do lugar declarado (um frame, a linha de uma lista): o escopo
    /// de origem antes de mover.
    fn move_to_root(ui: &mut Ui, id: ComponentId, root: ComponentId) -> Result<(), String> {
        let declared = ui.parent(id).filter(|&p| p != root && ui.origin_scope(id).is_none());
        if declared.is_some() {
            ui.set_origin_scope(id, declared);
        }
        if let Err(e) = ui.set_parent(id, Some(root)) {
            if declared.is_some() {
                ui.set_origin_scope(id, None);
            }
            return Err(e.to_string());
        }
        Ok(())
    }

    fn open_beside(ui: &mut Ui, id: ComponentId, anchor: ComponentId, focus: bool) -> Result<(), String> {
        let (placement, gap) = ui.get::<Popover>(id).map(|p| (p.placement, p.gap)).ok_or("não é um Popover")?;
        let root = ui.root_of(anchor);
        Self::move_to_root(ui, id, root)?;
        let target = ui.anchor_rect(anchor);
        let (w, h) = ui.control(id).map(|cb| (cb.width(), cb.height())).unwrap_or((260.0, 160.0));
        // O serviço de popup: do lado pedido; sem lugar, do oposto (o `left` na borda esquerda
        // vira para a direita); sem lugar em nenhum, do lado com mais lugar, sem sair do form
        // (ou do pedaço dele num monitor).
        let side = match placement {
            PopoverPlacement::Bottom => aylis_core::PopupSide::Below,
            PopoverPlacement::Top => aylis_core::PopupSide::Above,
            PopoverPlacement::Right => aylis_core::PopupSide::Right,
            PopoverPlacement::Left => aylis_core::PopupSide::Left,
        };
        let place = ui.place_popup(anchor, target, aylis_core::SizeF::new(w, h), &aylis_core::PopupPlacement::new(side).gap(gap));
        let (x, y) = (place.rect.x, place.rect.y);
        if let Some(cb) = ui.control_mut(id) {
            cb.set_align(aylis_core::Align::None);
            cb.set_rect(x, y, w, h);
            cb.set_visible(true);
        }
        if let Some(p) = ui.get_mut::<Popover>(id) {
            p.anchor = Some(anchor);
            p.hover = !focus;
        }
        Self::opened(ui, id);
        // A borda do lado em que abriu fica presa: aberto acima, a de baixo (a lista que cresce
        // sobe, sem cobrir a âncora); à esquerda, a da direita.
        ui.follow_from(id, anchor, place.side == aylis_core::PopupSide::Left, place.side == aylis_core::PopupSide::Above);
        // Fecha com o clique fora, o Esc e a âncora escondida ou liberada; aberto com o foco,
        // também quando o foco sai dele (o Tab do último campo; a decisão D5 de 12/2026). O de
        // hover não tem o foco e não fecha por ele.
        ui.show_popup(id, Some(anchor), aylis_core::PopupOptions::default().focus_out(focus));
        if focus {
            ui.set_focus(id);
        }
        ui.play_open_animations(id, true);
        ui.invalidate();
        Ok(())
    }

    /// Já no lugar e visível: a saída que estava em andamento para (abriu de novo no meio
    /// dela) e o `on_open` decide o lugar final.
    fn opened(ui: &mut Ui, id: ComponentId) {
        if let Some(timer) = ui.get_mut::<Popover>(id).and_then(|p| p.close_timer.take()) {
            ui.clear_timeout(timer);
        }
        ui.fire(id, "on_open", &EventArgs::None);
    }

    /// Tem animação filha com `trigger: open`.
    fn animates_open(ui: &Ui, id: ComponentId) -> bool {
        ui.children(id).iter().any(|&c| ui.get::<aylis_core::PropertyAnimation>(c).is_some_and(|a| a.enabled && a.trigger == aylis_core::Trigger::Open))
    }

    /// Começa a fechar: as animações `open` voltam e ele some quando terminam (sem nenhuma, na
    /// hora).
    fn begin_close(ui: &mut Ui, id: ComponentId) {
        let Some(p) = ui.get::<Popover>(id) else { return };
        if p.close_timer.is_some() || !ui.control(id).is_some_and(|cb| cb.visible()) {
            return;
        }
        let ms = ui.play_open_animations(id, false);
        if ms <= 0.0 {
            Self::finish_close(ui, id);
            return;
        }
        let timer = ui.set_timeout(ms.ceil() as u64, move |ui| Self::finish_close(ui, id));
        if let Some(p) = ui.get_mut::<Popover>(id) {
            p.close_timer = Some(timer);
        }
    }

    /// Some e avisa em `on_close`.
    fn finish_close(ui: &mut Ui, id: ComponentId) {
        if let Some(p) = ui.get_mut::<Popover>(id) {
            p.close_timer = None;
        }
        let open = ui.control(id).is_some_and(|cb| cb.visible());
        if let Some(cb) = ui.control_mut(id) {
            cb.set_visible(false);
        }
        // Fechado, não acompanha mais a âncora (senão o layout o mostraria de novo).
        ui.unfollow(id);
        if open {
            ui.queue_event(id, "on_close", EventArgs::None);
        }
        ui.invalidate();
    }

    /// Fecha (esconde) e avisa em `on_close`; o foco que estava nele volta para quem o tinha.
    pub fn close(ui: &mut Ui, id: ComponentId) {
        if ui.is_popup_open(id) {
            ui.close_popup(id);
            return;
        }
        Self::begin_close(ui, id);
    }

    /// Esconde por dentro (o componente em uso: o clique fora, o Escape, o `close()`).
    fn hide(&mut self, ctx: &mut EventCtx<'_>) {
        ctx.ui.forget_popup(ctx.id);
        self.base.base.unfollow();
        if self.base.base.visible() && self.close_timer.is_none() && Self::animates_open(ctx.ui, ctx.id) {
            // A saída animada mexe nas propriedades dele, que está fora do `Ui` agora.
            let id = ctx.id;
            ctx.ui.poster().post(move |ui| Self::begin_close(ui, id));
            return;
        }
        if self.base.base.visible() {
            self.base.base.set_visible(false);
            ctx.ui.queue_event(ctx.id, "on_close", EventArgs::None);
            ctx.invalidate();
        }
    }

    /// Está aberto (fechando, com a saída animada ainda na tela, não está).
    pub fn is_open(ui: &Ui, id: ComponentId) -> bool {
        ui.control(id).is_some_and(|cb| cb.visible()) && ui.get::<Popover>(id).is_some_and(|p| p.close_timer.is_none())
    }
}

impl Component for Popover {
    fn popup(&self) -> Option<&dyn aylis_core::Popup> {
        Some(self)
    }

    fn popup_mut(&mut self) -> Option<&mut dyn aylis_core::Popup> {
        Some(self)
    }

    fn paint_is_pure(&self) -> bool {
        true
    }

    fn class_name(&self) -> &'static str {
        "Popover"
    }

    properties! {
        placement: PopoverPlacement => "Behavior",
        gap: f32 => "Behavior";
        events: on_open: (), on_close: ()
    }

    fn inner(&self) -> Option<&dyn Component> {
        Some(&self.base)
    }

    fn inner_mut(&mut self) -> Option<&mut dyn Component> {
        Some(&mut self.base)
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        use aylis_core::{MethodInfo, PropKind};
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("popup", &[PropKind::Component], None).params(&["anchor"]),
            MethodInfo::new("popup_hover", &[PropKind::Component], None).params(&["anchor"]),
            MethodInfo::new("popup_at", &[PropKind::Float, PropKind::Float], None).params(&["x", "y"]),
            MethodInfo::new("close", &[], None),
            MethodInfo::new("is_open", &[], Some(PropKind::Bool)),
        ];
        METHODS
    }

    /// `popup(anchor)` abre ao lado do componente; `popup_hover(anchor)` também, sem tomar o
    /// foco; `popup_at(x, y)` abre no ponto do form; `close()` fecha; `is_open()` diz se está
    /// aberto (o botão que abre e fecha).
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        let id = ctx.id;
        match method {
            "popup" => {
                let Some(PropValue::Component(Some(anchor))) = args.first().cloned() else { return Err("popup(anchor): falta o componente".into()) };
                ctx.ui.poster().post(move |ui| {
                    let _ = Popover::popup(ui, id, anchor);
                });
                Ok(PropValue::Null)
            }
            "popup_hover" => {
                let Some(PropValue::Component(Some(anchor))) = args.first().cloned() else { return Err("popup_hover(anchor): falta o componente".into()) };
                ctx.ui.poster().post(move |ui| {
                    let _ = Popover::popup_hover(ui, id, anchor);
                });
                Ok(PropValue::Null)
            }
            "popup_at" => {
                let coord = |i: usize| args.get(i).and_then(|v| v.to_f64().ok()).map(|v| v as f32);
                let (Some(x), Some(y)) = (coord(0), coord(1)) else { return Err("popup_at(x, y): faltam as coordenadas".into()) };
                ctx.ui.poster().post(move |ui| {
                    let _ = Popover::popup_at(ui, id, aylis_core::PointF::new(x, y));
                });
                Ok(PropValue::Null)
            }
            "close" => {
                // Pelo serviço (o foco volta), depois deste evento.
                if ctx.ui.is_popup_open(id) {
                    ctx.ui.close_popup(id);
                } else {
                    self.hide(ctx);
                }
                Ok(PropValue::Null)
            }
            "is_open" => Ok(PropValue::Bool(self.base.base.visible() && self.close_timer.is_none())),
            _ => Err(format!("método desconhecido: {method}")),
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        // Aberto pelo serviço de popup, o Esc chega ao núcleo, que fecha e devolve o foco a
        // quem o tinha (a âncora). Mostrado de outro jeito (`visible` pelo código), fecha aqui.
        if event.key == Key::Escape && !ctx.ui.is_popup_open(ctx.id) {
            self.hide(ctx);
            ctx.set_handled();
        }
    }
}

impl aylis_core::Popup for Popover {
    fn closes_on_outside_press(&self) -> bool {
        true
    }

    fn dismissed(&mut self, ctx: &mut EventCtx<'_>) -> bool {
        self.hide(ctx);
        true
    }
}
