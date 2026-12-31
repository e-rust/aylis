//! Contêineres: ScrollBox e Splitter.

use aylis_core::{
    Align, Brush, Canvas, Component, ComponentId, ControlBase, CursorShape, EventArgs, EventCtx, Key, KeyEvent, PaintCtx,
    PointF, PointerButton, PointerEvent, RectF, Ui, WheelEvent, properties,
};

use crate::leaf_control;

const BAR: f32 = 8.0;

/// Se a roda desliza no [`ScrollBox`]: como o app manda ([`Ui::scroll_options`](aylis_core::Ui::scroll_options)), sempre ou nunca.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SmoothScroll {
    #[default]
    Default,
    On,
    Off,
}

impl aylis_core::PropEnum for SmoothScroll {
    const NAMES: &'static [&'static str] = &["default", "on", "off"];
    fn from_index(i: usize) -> Option<Self> {
        [SmoothScroll::Default, SmoothScroll::On, SmoothScroll::Off].get(i).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Área com rolagem vertical. Os filhos usam o layout normal
/// (por exemplo `align: top`, empilhados); o que passar da altura rola com a roda do
/// mouse ou arrastando a barra. `on_scroll` avisa quando o usuário rola (roda, dedo, barra),
/// com a posição nova; o que o código posiciona não avisa. `scroll_position` lê e grava a
/// posição, `scroll_to(componente)` rola o mínimo para ele ficar inteiro à vista e
/// `visible_components(lista, inteiros)` diz quais filhos da lista estão à vista (os caminhos;
/// em Rust, `ScrollBox::visible_children`).
///
/// Teclado: com o foco em qualquer controle de dentro, as teclas que ele não usa rolam a
/// caixa (PgUp/PgDn uma página, Home/End até as pontas, as setas do eixo um passo da roda); o
/// clique no trilho, fora do polegar, anda uma página para o lado do clique. Rola num eixo só
/// (`horizontal`) ou, com `both`, nos dois ao mesmo tempo (uma planta, uma imagem grande): uma
/// barra em cada lado que sobra, Shift+roda e as setas para os lados; `scroll_position` continua
/// sendo a vertical e `scroll_x`, a dos lados.
///
/// Com `horizontal` rola para os lados: filhos
/// com `align: left` lado a lado; a roda comum também rola para os lados.
///
/// A roda anda `wheel_step` pontos por dente (0 = o do app) e desliza conforme `smooth`.
pub struct ScrollBox {
    pub base: ControlBase,
    /// Rola para os lados em vez de para baixo (filhos com `align: left`, lado a lado).
    pub horizontal: bool,
    /// Rola nos dois eixos (o `horizontal` não conta). O `on_scroll` avisa nos dois, com a
    /// posição vertical; a dos lados está no `scroll_x`.
    pub both: bool,
    /// Puxar para baixo no topo atualiza (o `v-pull-to-refresh`): dispara `on_refresh` e
    /// mostra o indicador enquanto `refreshing` estiver ligado (quem atualiza desliga).
    pub pull_to_refresh: bool,
    /// Mostra o indicador de atualização no topo; quem atualiza desliga ao terminar.
    pub refreshing: bool,
    /// Pontos por dente da roda (0 = o do app, [`Ui::scroll_options`](aylis_core::Ui::scroll_options)).
    pub wheel_step: f32,
    /// Deslizar na roda: `default` (o do app), `on` ou `off`.
    pub smooth: SmoothScroll,
    /// A calha da barra: `true` (o padrão) reserva o lugar dela sempre (o `scrollbar-gutter:
    /// stable`); `false`, a barra passa por cima do conteúdo, que usa a largura toda (L01 do
    /// Tabernáculo).
    pub gutter: bool,
    /// O deslize da roda em andamento.
    glide: Option<crate::wheel_glide::WheelGlide>,
    dragging: Option<f32>,
    /// O arrasto é da barra dos lados do `both`.
    dragging_x: Option<f32>,
    /// Posição sem arredondar: passos menores que um ponto (dedo devagar, fim da
    /// inércia) se somam em vez de se perder.
    exact: f32,
    /// Como a `exact`, a dos lados do `both`.
    exact_x: f32,
    /// Quanto foi puxado no topo e quando (some se parar de puxar).
    pull: std::cell::Cell<(f32, f64)>,
    /// `on_end_reached` já avisou para este tamanho de conteúdo.
    end_fired_at: Option<f32>,
    /// Os caracteres dos campos dentro da caixa (veja o `Form`).
    pub allowed_chars: String,
    /// Os caracteres que os campos de dentro não aceitam (digitados ou colados); faixas como
    /// `a-z`. Vazio: nenhum.
    pub blocked_chars: String,
    /// Só os caracteres de `allowed_chars` entram nos campos de dentro.
    pub only_allowed: bool,
    /// O filtro de caracteres da caixa manda nos campos de dentro (sem ele, o do campo decide
    /// primeiro).
    pub chars_override: bool,
    /// Trocas do que o teclado produz nos campos de dentro (`",."`: vírgula por ponto), com a
    /// mesma herança dos filtros.
    pub char_map: String,
    /// O efeito de fim da rolagem no toque (`auto`: o do sistema; veja `aylis_core::overscroll`).
    pub overscroll: aylis_core::Overscroll,
    /// A cor do que aparece ao puxar além do começo com a mola do iOS (`bounce`): a do cabeçalho,
    /// numa tela de topo escuro. Transparente (o padrão): o que está atrás da caixa.
    pub overscroll_start_color: aylis_core::Color,
    /// Como `overscroll_start_color`, ao puxar além do fim.
    pub overscroll_end_color: aylis_core::Color,
    /// A largura da barra: a do tema (`ScrollBar`, ou o `scroll_bar` do estilo) ou [`BAR`].
    /// Guardada para a calha, o clique e a repintura usarem a mesma.
    bar: f32,
    /// O mouse sobre o polegar (o `hover` do estilo `ScrollBar`).
    bar_hover: bool,
    /// A última pintura desenhou um trilho: a rolagem repinta a faixa inteira (a cópia dos
    /// pixels levaria as pontas dele junto).
    bar_track: std::cell::Cell<bool>,
}

impl Default for ScrollBox {
    fn default() -> Self {
        let mut base = ControlBase::new(200.0, 200.0);
        base.set_clip_children(true).set_padding([0.0, 0.0, BAR + 2.0, 0.0]);
        Self { overscroll: aylis_core::Overscroll::Auto, overscroll_start_color: aylis_core::Color::TRANSPARENT, overscroll_end_color: aylis_core::Color::TRANSPARENT, base, horizontal: false, both: false, pull_to_refresh: false, refreshing: false, wheel_step: 0.0, smooth: SmoothScroll::Default, gutter: true, glide: None, dragging: None, dragging_x: None, exact: 0.0, exact_x: 0.0, pull: std::cell::Cell::new((0.0, 0.0)), end_fired_at: None, allowed_chars: String::new(), blocked_chars: String::new(), only_allowed: false, chars_override: false, char_map: String::new(), bar: BAR, bar_hover: false, bar_track: std::cell::Cell::new(false) }
    }
}

impl ScrollBox {
    /// O eixo principal é o dos lados (com `both`, é sempre o vertical).
    fn sideways(&self) -> bool {
        self.horizontal && !self.both
    }

    /// A rolagem do eixo principal em `y`, sem mexer na do outro (o `both`).
    fn offset_at(&self, y: f32) -> PointF {
        if self.sideways() { PointF::new(y, 0.0) } else { PointF::new(if self.both { self.scroll_x() } else { 0.0 }, y) }
    }

    /// Quanto está rolado para os lados.
    pub fn scroll_x(&self) -> f32 {
        self.base.scroll_offset().x
    }

    /// Quanto dá para rolar para os lados com `both` (sem ele, nada: o outro eixo é o principal).
    fn max_x(&self) -> f32 {
        let over = self.base.content_size().width - self.base.bounds().width;
        if !self.both || over < 0.5 { 0.0 } else { over }
    }

    /// O canto que a outra barra ocupa no trilho desta (`both` com as duas à vista).
    fn corner(&self, other: f32) -> f32 {
        if self.both && other > 0.0 { self.bar + 2.0 } else { 0.0 }
    }

    /// O polegar da barra dos lados do `both`.
    fn thumb_x(&self) -> Option<RectF> {
        let max = self.max_x();
        let b = self.base.bounds();
        if max <= 0.0 || b.width <= 0.0 {
            return None;
        }
        let track = (b.width - self.corner(self.max_scroll())).max(1.0);
        let len = (track * b.width / self.base.content_size().width).max(24.0).min(track);
        Some(RectF::new((track - len) * self.scroll_x() / max, b.height - self.bar - 1.0, len, self.bar))
    }

    /// Rola para os lados (o `both`) até `x`; `user`: avisa pelo `on_scroll`.
    fn set_x(&mut self, ctx: &mut EventCtx<'_>, x: f32, user: bool) -> bool {
        let x = x.clamp(0.0, self.max_x()).round();
        if x == self.scroll_x() {
            return false;
        }
        let before = self.scroll_x();
        let to = PointF::new(x, self.scroll());
        ctx.ui.scroll_content(ctx.id, &mut self.base, to);
        self.repaint_bars(ctx, PointF::new(before - self.scroll_x(), 0.0));
        if user {
            ctx.fire("on_scroll", EventArgs::Value(aylis_core::PropValue::Float(f64::from(self.scroll()))));
        }
        true
    }

    /// As duas barras do `both`, onde estão e onde a cópia dos pixels da rolagem as levou.
    fn repaint_bars(&self, ctx: &mut EventCtx<'_>, moved: PointF) {
        let (b, w) = (self.base.bounds(), self.bar + 2.0);
        for band in [RectF::new(0.0, b.height - w, b.width, w), RectF::new(b.width - w, 0.0, w, b.height)] {
            ctx.repaint_part(band.union(band.offset(moved.x, moved.y)));
        }
    }

    /// Tamanho do conteúdo e da área visível no eixo da rolagem.
    fn axis(&self) -> (f32, f32) {
        let (c, b) = (self.base.content_size(), self.base.bounds());
        if self.sideways() { (c.width, b.width) } else { (c.height, b.height) }
    }

    /// Quanto dá para rolar. Menos de meio ponto (o arredondamento das medidas) é nada: a
    /// barra não aparece sem ter o que rolar.
    pub fn max_scroll(&self) -> f32 {
        let (content, view) = self.axis();
        if content - view < 0.5 { 0.0 } else { content - view }
    }

    /// O padding do lado da barra: a calha, ou nada.
    fn apply_gutter(&mut self) {
        let room = if self.gutter { self.bar + 2.0 } else { 0.0 };
        self.base.set_padding(if self.sideways() { [0.0, 0.0, 0.0, room] } else { [0.0, 0.0, room, if self.both { room } else { 0.0 }] });
    }

    /// Posição atual da rolagem.
    pub fn scroll(&self) -> f32 {
        let o = self.base.scroll_offset();
        if self.sideways() { o.x } else { o.y }
    }

    /// Rola até `y` (arredondado). `user`: quem rolou foi o usuário (a roda, o dedo, a barra),
    /// e o `on_scroll` avisa; o que o próprio aylis ajusta (o tamanho mudou) não avisa.
    fn set_scroll(&mut self, ctx: &mut EventCtx<'_>, y: f32, user: bool) -> bool {
        self.set_scroll_exact(ctx, y.round(), user)
    }

    /// Como [`set_scroll`](Self::set_scroll), sem arredondar (o meio do deslize).
    fn set_scroll_exact(&mut self, ctx: &mut EventCtx<'_>, y: f32, user: bool) -> bool {
        let y = y.clamp(0.0, self.max_scroll());
        if y == self.scroll() {
            return false;
        }
        // Só os filhos andam (sem refazer o layout do form a cada passo), e os pixels deles
        // com eles. A barra é pintada por cima: a cópia leva a imagem velha dela junto, e só
        // ela e a nova são repintadas (a faixa inteira da barra cruza quase todos os filhos
        // de uma página e os repintava a cada passo).
        let before = (self.thumb(), self.scroll());
        let offset = self.offset_at(y);
        ctx.ui.scroll_content(ctx.id, &mut self.base, offset);
        let b = self.base.bounds();
        let moved = before.1 - self.scroll();
        let bar = match (before.0, self.thumb()) {
            (Some(old), Some(new)) if !self.bar_track.get() => {
                let ghost = if self.sideways() { old.offset(moved, 0.0) } else { old.offset(0.0, moved) };
                ghost.union(old).union(new).inflate(1.0)
            }
            _ if self.sideways() => RectF::new(0.0, b.height - self.bar - 2.0, b.width, self.bar + 2.0),
            _ => RectF::new(b.width - self.bar - 2.0, 0.0, self.bar + 2.0, b.height),
        };
        if self.max_x() > 0.0 {
            self.repaint_bars(ctx, PointF::new(0.0, moved));
        } else {
            ctx.repaint_part(bar);
        }
        // Chegou perto do fim: avisa uma vez por tamanho de conteúdo (rolagem infinita).
        let max = self.max_scroll();
        if max > 0.0 && y >= max - END_MARGIN && self.end_fired_at != Some(max) {
            self.end_fired_at = Some(max);
            ctx.fire("on_end_reached", EventArgs::None);
        }
        if user {
            ctx.fire("on_scroll", EventArgs::Value(aylis_core::PropValue::Float(f64::from(y))));
        }
        true
    }

    fn thumb(&self) -> Option<RectF> {
        let b = self.base.bounds();
        let (content, view) = self.axis();
        if content - view < 0.5 || view <= 0.0 {
            return None;
        }
        let track = view - self.corner(self.max_x());
        let len = (track * view / content).max(24.0);
        let at = (track - len) * self.scroll() / self.max_scroll().max(1.0);
        let bar = self.bar;
        Some(if self.sideways() { RectF::new(at, b.height - bar - 1.0, len, bar) } else { RectF::new(b.width - bar - 1.0, at, bar, len) })
    }

    /// Relê a largura da barra no tema; mudou: a calha acompanha e o layout é refeito.
    fn refresh_bar(&mut self, ctx: &mut EventCtx<'_>) {
        let width = crate::scroll_bar::look_of(ctx.ui, ctx.id, &*self, false).width.unwrap_or(BAR);
        if width != self.bar {
            self.bar = width;
            self.apply_gutter();
            ctx.invalidate();
        }
    }

    fn sync(&mut self, name: &str) {
        if matches!(name, "horizontal" | "both") {
            // A barra fica embaixo (horizontal) ou à direita (vertical).
            self.apply_gutter();
            self.base.set_scroll_offset(PointF::ZERO);
            (self.exact, self.exact_x) = (0.0, 0.0);
        }
        if name == "gutter" {
            self.apply_gutter();
        }
    }

    /// O intervalo que `id` (qualquer componente dentro da caixa) ocupa no conteúdo, no eixo
    /// da rolagem: a posição dele relativa à caixa no último layout mais a rolagem que esse
    /// layout usou. Não lê a própria caixa no `Ui` (no `invoke` ela está fora dele).
    fn span_in(&self, ui: &Ui, scroll_box: ComponentId, id: ComponentId) -> Option<(f32, f32)> {
        let r = self.rect_in(ui, scroll_box, id)?;
        Some(if self.sideways() { (r.x, r.width) } else { (r.y, r.height) })
    }

    /// O retângulo de `id` no conteúdo da caixa.
    fn rect_in(&self, ui: &Ui, scroll_box: ComponentId, id: ComponentId) -> Option<RectF> {
        let mut r = ui.laid_out_bounds(id)?;
        let mut parent = ui.parent(id);
        loop {
            let p = parent?;
            if p == scroll_box {
                break;
            }
            let b = ui.laid_out_bounds(p)?;
            r = r.offset(b.x, b.y);
            parent = ui.parent(p);
        }
        let o = self.base.laid_out_scroll();
        Some(r.offset(o.x, o.y))
    }

    /// A rolagem dos lados que deixa `id` à vista (só com `both`).
    fn x_for(&self, ui: &Ui, scroll_box: ComponentId, id: ComponentId) -> Option<f32> {
        let max = self.max_x();
        let r = self.rect_in(ui, scroll_box, id).filter(|_| max > 0.0)?;
        let (now, view) = (self.scroll_x(), self.base.bounds().width);
        let target = if r.x < now || r.width > view {
            r.x
        } else if r.right() > now + view {
            r.right() - view
        } else {
            return None;
        };
        Some(target.clamp(0.0, max).round())
    }

    /// A rolagem que deixa o intervalo `(start, len)` inteiro à vista andando o mínimo (o maior
    /// que a área mostra o começo); `None` se ele já está.
    fn scroll_for(&self, (start, len): (f32, f32)) -> Option<f32> {
        let (_, view) = self.axis();
        let now = self.scroll();
        let target = if start < now || len > view {
            start
        } else if start + len > now + view {
            start + len - view
        } else {
            return None;
        };
        Some(target.clamp(0.0, self.max_scroll()).round())
    }

    /// `id` aparece na área visível: inteiro (`full`) ou ao menos uma parte.
    fn shows(&self, (start, len): (f32, f32), full: bool) -> bool {
        let (_, view) = self.axis();
        let now = self.scroll();
        if full { start >= now - 0.5 && start + len <= now + view + 0.5 } else { start + len > now && start < now + view }
    }

    /// Rola o mínimo para `child` (qualquer componente dentro da caixa, não só os filhos
    /// diretos) ficar inteiro à vista; o método `scroll_to`. Não dispara o `on_scroll`: quem
    /// rolou foi o código.
    pub fn scroll_into_view(ui: &mut Ui, scroll_box: ComponentId, child: ComponentId) {
        ui.update_layout();
        let Some(sb) = ui.get::<ScrollBox>(scroll_box) else { return };
        let target = sb.span_in(ui, scroll_box, child).and_then(|span| sb.scroll_for(span));
        let x = sb.x_for(ui, scroll_box, child);
        if target.is_none() && x.is_none() {
            return;
        }
        let mut offset = sb.offset_at(target.unwrap_or(sb.scroll()));
        if let Some(x) = x {
            offset.x = x;
        }
        if let Some(cb) = ui.control_mut(scroll_box) {
            cb.set_scroll_offset(offset);
        }
        // Só o form da caixa (antes, o layout de todos, e todas as janelas pediam quadro).
        ui.invalidate_form(scroll_box);
    }

    /// Os filhos de `list` (um componente dentro da caixa, ou a própria caixa) que estão à
    /// vista, na ordem: inteiros (`full`) ou ao menos uma parte. É o método
    /// `visible_components`; a lista que acompanha uma posição (a fala atual) usa para saber
    /// se o item está à vista.
    pub fn visible_children(ui: &mut Ui, scroll_box: ComponentId, list: ComponentId, full: bool) -> Vec<ComponentId> {
        ui.update_layout();
        let Some(sb) = ui.get::<ScrollBox>(scroll_box) else { return Vec::new() };
        ui.children(list)
            .iter()
            .copied()
            .filter(|&c| ui.control(c).is_some_and(|cb| cb.visible()))
            .filter(|&c| sb.span_in(ui, scroll_box, c).is_some_and(|span| sb.shows(span, full)))
            .collect()
    }

    /// A propriedade `scroll_position`: gravar rola pelo código (sem `on_scroll`).
    fn set_scroll_position(&mut self, y: f32) {
        let y = y.clamp(0.0, self.max_scroll()).round();
        self.exact = y;
        self.glide = None;
        self.base.set_scroll_offset(self.offset_at(y));
    }

    /// A propriedade `scroll_x`: gravar rola para os lados pelo código (sem `on_scroll`). Sem
    /// `both` nem `horizontal`, nada.
    fn set_scroll_x(&mut self, x: f32) {
        if self.sideways() {
            self.set_scroll_position(x);
        } else {
            let x = x.clamp(0.0, self.max_x()).round();
            self.exact_x = x;
            self.base.set_scroll_offset(PointF::new(x, self.scroll()));
        }
    }
}

/// `id` está dentro de `ancestor`.
fn is_inside(ui: &Ui, id: ComponentId, ancestor: ComponentId) -> bool {
    let mut current = ui.parent(id);
    while let Some(c) = current {
        if c == ancestor {
            return true;
        }
        current = ui.parent(c);
    }
    false
}

/// A que distância do fim a rolagem avisa `on_end_reached`.
const END_MARGIN: f32 = 48.0;
/// Quanto puxar no topo para atualizar.
const PULL: f32 = 64.0;

impl Component for ScrollBox {
    fn layout_hooks(&self) -> Option<&dyn aylis_core::LayoutHooks> {
        Some(self)
    }

    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    /// Só fundo e borda pelo estilo: o ensaio do desenho (`Ui::drawing_unchanged`) vale.
    fn paint_is_pure(&self) -> bool {
        true
    }

    leaf_control!("ScrollBox");

    properties! {
        overscroll: aylis_core::Overscroll => "Behavior",
        overscroll_start_color: aylis_core::Color => "Appearance",
        overscroll_end_color: aylis_core::Color => "Appearance",
        horizontal: bool => "Behavior",
        both: bool => "Behavior",
        pull_to_refresh: bool => "Behavior",
        refreshing: bool => "Behavior",
        wheel_step: f32 => "Behavior",
        smooth: SmoothScroll => "Behavior",
        gutter: bool => "Appearance",
        allowed_chars: String => "Keyboard",
        blocked_chars: String => "Keyboard",
        only_allowed: bool => "Keyboard",
        chars_override: bool => "Keyboard",
        char_map: String => "Keyboard";
        events: on_end_reached: (), on_refresh: (), on_scroll: f64;
        computed: scroll_position: f32 => scroll / set_scroll_position, scroll_x: f32 => scroll_x / set_scroll_x;
        on_set: sync
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        use aylis_core::{MethodInfo, PropKind};
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("scroll_to", &[PropKind::Component], None).params(&["component"]),
            MethodInfo::new("visible_components", &[PropKind::Component, PropKind::Bool], Some(PropKind::List)).params(&["list", "fully"]),
        ];
        METHODS
    }

    /// `scroll_to(componente)`: rola o mínimo para ele ficar inteiro à vista (sem `on_scroll`).
    /// `visible_components(lista, inteiros)`: os caminhos dos filhos de `lista` (vazio: a
    /// própria caixa) à vista, só os inteiros ou também os cortados.
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[aylis_core::PropValue]) -> Result<aylis_core::PropValue, String> {
        use aylis_core::PropValue;
        let component = |i: usize| match args.get(i) {
            Some(PropValue::Component(c)) => Ok(*c),
            Some(PropValue::String(path)) if path.is_empty() => Ok(None),
            Some(PropValue::String(path)) => ctx.ui.find_path(path).map(Some).ok_or_else(|| format!("não há o componente '{path}'")),
            None | Some(PropValue::Null) => Ok(None),
            Some(other) => Err(format!("esperava um componente, veio {}", other.kind_name())),
        };
        match method {
            "scroll_to" => {
                let child = component(0)?.ok_or("scroll_to pede o componente")?;
                let x = self.x_for(ctx.ui, ctx.id, child);
                if let Some(target) = self.span_in(ctx.ui, ctx.id, child).and_then(|span| self.scroll_for(span)) {
                    self.set_scroll_position(target);
                    ctx.invalidate();
                }
                if let Some(x) = x {
                    self.set_scroll_x(x);
                    ctx.invalidate();
                }
                Ok(PropValue::Null)
            }
            "visible_components" => {
                let list = component(0)?.unwrap_or(ctx.id);
                let full = args.get(1).and_then(|v| v.to_bool().ok()).unwrap_or(false);
                let ui = &*ctx.ui;
                let shown: Vec<String> = ui
                    .children(list)
                    .iter()
                    .copied()
                    .filter(|&c| ui.control(c).is_some_and(|cb| cb.visible()))
                    .filter(|&c| self.span_in(ui, ctx.id, c).is_some_and(|span| self.shows(span, full)))
                    .map(|c| ui.path_of(c))
                    .collect();
                Ok(PropValue::List(shown))
            }
            _ => Err(format!("ScrollBox não tem o método '{method}'")),
        }
    }

    fn scroll_axes(&self) -> (bool, bool) {
        (self.horizontal || self.both, !self.sideways())
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        if self.exact.round() != self.scroll() {
            self.exact = self.scroll(); // rolado por outro caminho (barra, scroll_into_view)
        }
        // Roda com dentes: o passo configurado (no controle ou no app) e, se pedido, o deslize.
        let options = ctx.ui.scroll_options();
        let step = if self.wheel_step > 0.0 { self.wheel_step } else { options.wheel_step };
        // Com `both`, cada deslocamento no eixo dele; Shift+roda anda para os lados.
        if self.both {
            let turned = event.modifiers.shift && event.delta.x == 0.0;
            let dx = if turned { event.delta.y } else { event.delta.x };
            let dx = if event.lines && self.wheel_step > 0.0 { dx * step / options.wheel_step.max(1.0) } else { dx };
            if dx != 0.0 {
                if self.exact_x.round() != self.scroll_x() {
                    self.exact_x = self.scroll_x();
                }
                let x = (self.exact_x - dx).clamp(0.0, self.max_x());
                if x != self.exact_x {
                    self.exact_x = x;
                    self.set_x(ctx, x, true);
                    ctx.set_handled();
                }
            }
            if turned || event.delta.y == 0.0 {
                return;
            }
        }
        // Na horizontal vale o deslocamento lateral; sem ele (roda comum), o vertical.
        let delta = if self.sideways() && event.delta.x != 0.0 { event.delta.x } else { event.delta.y };
        let delta = if event.lines && self.wheel_step > 0.0 { delta * step / options.wheel_step.max(1.0) } else { delta };
        let smooth = event.lines
            && match self.smooth {
                SmoothScroll::Default => ctx.ui.smooth_scrolling(),
                SmoothScroll::On => true,
                SmoothScroll::Off => false,
            };
        if smooth && !self.pull_to_refresh {
            // Soma ao destino do deslize em andamento (dentes seguidos aceleram).
            let from = self.exact;
            let base = self.glide.map_or(from, |g| g.to);
            let target = (base - delta).clamp(0.0, self.max_scroll());
            if (target - base).abs() < 0.5 {
                return; // no limite: a roda sobe para os pais
            }
            // Um dente seguido muda o destino na velocidade de agora (sem tranco).
            let (now, ms) = (ctx.ui.time(), options.smooth_ms);
            self.glide = Some(match self.glide {
                Some(g) => g.retarget(target, now, ms),
                None => crate::wheel_glide::WheelGlide::start(from, target, now, ms),
            });
            ctx.ui.request_frames(ctx.id);
            ctx.set_handled();
            return;
        }
        self.glide = None;
        let target = (self.exact - delta).clamp(0.0, self.max_scroll());
        if !self.sideways() && self.pull_to_refresh && !self.refreshing && self.exact <= 0.0 && event.delta.y > 0.0 {
            // No topo e puxando para baixo: estica até o limite e atualiza.
            let now = ctx.ui.time();
            let (pulled, at) = self.pull.get();
            let pulled = if now - at > 0.4 { 0.0 } else { pulled } + event.delta.y * 0.5;
            if pulled >= PULL {
                self.pull.set((0.0, now));
                self.refreshing = true;
                ctx.fire("on_refresh", EventArgs::None);
            } else {
                self.pull.set((pulled, now));
            }
            ctx.repaint();
            ctx.set_handled();
            return;
        }
        if target == self.exact {
            return; // no limite: não trata (a roda sobe para os pais, a inércia para)
        }
        self.exact = target;
        self.set_scroll(ctx, target, true);
        ctx.set_handled();
    }

    fn resized(&mut self, ctx: &mut EventCtx<'_>) {
        self.refresh_bar(ctx);
        let mut y = self.scroll();
        if self.sideways() {
            self.set_scroll(ctx, y, false);
            return;
        }
        if self.both {
            let x = self.scroll_x();
            self.set_x(ctx, x, false);
        }
        // Encolheu (no celular, o teclado virtual abriu): mantém à vista o campo com foco.
        let root = ctx.ui.root_of(ctx.id);
        if let Some(focused) = ctx.ui.focused(root).filter(|&f| is_inside(ctx.ui, f, ctx.id)) {
            let view = ctx.ui.to_form(ctx.id, self.base.bounds());
            if let Some(r) = ctx.ui.absolute_rect(focused) {
                const GAP: f32 = 8.0;
                if r.bottom() + GAP > view.bottom() {
                    y += r.bottom() + GAP - view.bottom();
                } else if r.y - GAP < view.y {
                    y -= view.y - (r.y - GAP);
                }
            }
        }
        self.set_scroll(ctx, y, false);
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if let Some(thumb) = self.thumb_x()
            && event.position.y >= thumb.y - 2.0
        {
            let at = event.position.x;
            if at < thumb.x || at > thumb.right() {
                let view = self.base.bounds().width;
                let target = if at < thumb.x { self.scroll_x() - view } else { self.scroll_x() + view };
                self.set_x(ctx, target, true);
            } else {
                self.dragging_x = Some(at - thumb.x);
            }
            ctx.set_handled();
            return;
        }
        if let Some(thumb) = self.thumb() {
            let on_bar = if self.sideways() { event.position.y >= thumb.y - 2.0 } else { event.position.x >= thumb.x - 2.0 };
            if on_bar {
                let (at, start, len) =
                    if self.sideways() { (event.position.x, thumb.x, thumb.width) } else { (event.position.y, thumb.y, thumb.height) };
                if at < start || at > start + len {
                    // No trilho, fora do polegar: uma página para o lado do clique.
                    let (_, view) = self.axis();
                    let target = if at < start { self.scroll() - view } else { self.scroll() + view };
                    self.glide = None;
                    self.set_scroll(ctx, target, true);
                    self.exact = self.scroll();
                } else {
                    self.dragging = Some(at - start);
                }
                ctx.set_handled();
            }
        }
    }

    /// As teclas que o controle com foco (dentro da caixa) não usou rolam: PgUp/PgDn, Home/End
    /// e as setas do eixo.
    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let m = event.modifiers;
        if m.alt || m.meta || m.shift {
            return;
        }
        let (_, view) = self.axis();
        let step = if self.wheel_step > 0.0 { self.wheel_step } else { ctx.ui.scroll_options().wheel_step };
        let now = self.scroll();
        let sideways = self.sideways();
        if self.both && !m.ctrl && matches!(event.key, Key::Left | Key::Right) {
            let x = self.scroll_x() + if event.key == Key::Right { step } else { -step };
            if self.set_x(ctx, x, true) {
                ctx.set_handled();
            }
            return;
        }
        let target = match event.key {
            Key::PageDown if !m.ctrl => now + view,
            Key::PageUp if !m.ctrl => now - view,
            Key::Home => 0.0,
            Key::End => self.max_scroll(),
            Key::Down if !sideways && !m.ctrl => now + step,
            Key::Up if !sideways && !m.ctrl => now - step,
            Key::Right if sideways && !m.ctrl => now + step,
            Key::Left if sideways && !m.ctrl => now - step,
            _ => return,
        };
        self.glide = None;
        if self.set_scroll(ctx, target, true) {
            self.exact = self.scroll();
            ctx.set_handled();
        }
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let over = self.dragging.is_none() && self.thumb().is_some_and(|t| t.inflate(2.0).contains(event.position));
        if over != self.bar_hover {
            self.bar_hover = over;
            if let Some(t) = self.thumb() {
                ctx.repaint_part(t.inflate(1.0));
            }
        }
        let b = self.base.bounds();
        if let (Some(offset), Some(thumb)) = (self.dragging_x, self.thumb_x()) {
            let room = b.width - self.corner(self.max_scroll()) - thumb.width;
            let fraction = ((event.position.x - offset) / room.max(1.0)).clamp(0.0, 1.0);
            self.set_x(ctx, fraction * self.max_x(), true);
            return;
        }
        let (Some(offset), Some(thumb)) = (self.dragging, self.thumb()) else { return };
        let corner = self.corner(self.max_x());
        let (room, pos) = if self.sideways() { (b.width - thumb.width, event.position.x) } else { (b.height - corner - thumb.height, event.position.y) };
        let fraction = ((pos - offset) / room.max(1.0)).clamp(0.0, 1.0);
        self.set_scroll(ctx, fraction * self.max_scroll(), true);
    }

    fn pointer_up(&mut self, _ctx: &mut EventCtx<'_>, _event: &PointerEvent) {
        self.dragging = None;
        self.dragging_x = None;
    }

    fn pointer_leave(&mut self, ctx: &mut EventCtx<'_>) {
        if std::mem::take(&mut self.bar_hover) {
            if let Some(t) = self.thumb() {
                ctx.repaint_part(t.inflate(1.0));
            }
        }
    }

    // Outro estilo ou tema: a barra pode ter outra largura.
    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if matches!(name, "style" | "theme") {
            self.refresh_bar(ctx);
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        if !ctx.style.fill.is_transparent() {
            canvas.fill_rect(ctx.rect, ctx.style.radius, &Brush::Solid(ctx.style.fill));
        }
    }

    fn paint_after(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let (pulled, at) = self.pull.get();
        let pulled = if ctx.time - at > 0.4 { 0.0 } else { pulled };
        if self.refreshing || pulled > 0.0 {
            // O indicador do "puxar para atualizar": desce com o dedo e gira atualizando.
            let d = 32.0;
            let y = if self.refreshing { 12.0 } else { (pulled / PULL) * 12.0 - 8.0 };
            let c = PointF::new(ctx.rect.width / 2.0, y + d / 2.0);
            canvas.fill_ellipse(RectF::new(c.x - d / 2.0, c.y - d / 2.0, d, d), &Brush::Solid(ctx.theme.color("surface")));
            canvas.stroke_ellipse(RectF::new(c.x - d / 2.0, c.y - d / 2.0, d, d), &aylis_core::Stroke::new(ctx.theme.color("border"), 1.0));
            let (start, sweep) = if self.refreshing { ((ctx.time as f32 * 360.0) % 360.0, 270.0) } else { (-90.0, 300.0 * pulled / PULL) };
            let mut arc = aylis_core::Path::new();
            arc.arc(c, 9.0, 9.0, start, sweep);
            canvas.stroke_path(&arc, &aylis_core::Stroke::new(ctx.theme.color("primary"), 2.5).round());
            ctx.request_frame();
        }
        if let Some(thumb) = self.thumb() {
            let dragging = self.dragging.is_some();
            let alpha = if dragging { 0.5 } else { 0.3 };
            let look = crate::scroll_bar::resolve(ctx, dragging || self.bar_hover, crate::scroll_bar::Defaults {
                width: self.bar,
                track: None,
                thumb: ctx.theme.color("text_muted").with_opacity(alpha),
            });
            let b = self.base.bounds();
            let track = if self.sideways() {
                RectF::new(0.0, b.height - self.bar - 1.0, b.width, self.bar)
            } else {
                RectF::new(b.width - self.bar - 1.0, 0.0, self.bar, b.height - self.corner(self.max_x()))
            };
            self.bar_track.set(look.track.is_some_and(|c| !c.is_transparent()));
            look.paint(canvas, Some(track), thumb, self.bar / 2.0);
        }
        if let Some(thumb) = self.thumb_x() {
            let dragging = self.dragging_x.is_some();
            let look = crate::scroll_bar::resolve(ctx, dragging, crate::scroll_bar::Defaults {
                width: self.bar,
                track: None,
                thumb: ctx.theme.color("text_muted").with_opacity(if dragging { 0.5 } else { 0.3 }),
            });
            let b = self.base.bounds();
            let track = RectF::new(0.0, b.height - self.bar - 1.0, b.width - self.corner(self.max_scroll()), self.bar);
            look.paint(canvas, Some(track), thumb, self.bar / 2.0);
        }
    }
}

impl aylis_core::Timed for ScrollBox {
    /// Um passo do deslize da roda (desacelerando no fim), em cada quadro e no tempo dele: anda
    /// junto com o monitor (60, 144, 160 Hz), sem degraus. No meio do caminho a posição fica no
    /// pixel da tela (com a escala do sistema, 1 ponto são 1,5 pixel): assim o quadro copia o
    /// que já estava pintado em vez de repintar tudo; no fim, no ponto inteiro.
    fn frame(&mut self, ctx: &mut EventCtx<'_>) -> bool {
        let Some(glide) = self.glide else { return false };
        let (y, done) = glide.position(ctx.ui.time());
        let y = if done { y } else { crate::wheel_glide::snap_to_pixel(ctx.ui, ctx.id, y) };
        self.exact = y;
        if done {
            self.glide = None;
            self.set_scroll(ctx, y, true);
            return false;
        }
        self.set_scroll_exact(ctx, y, true);
        true
    }
}

// ---------------------------------------------------------------------------

/// Divisória arrastável: redimensiona o controle encaixado antes
/// dela com o mesmo alinhamento (`left`, `right`, `top` ou `bottom`). O controle não passa de
/// `min_size`, e o outro lado (o `client`, ou o resto do pai) também guarda `min_size`: a
/// divisória nunca sai do form.
///
/// Ao soltar, `on_moved` leva o tamanho novo (para o app guardar). Com `collapsible`, o duplo
/// clique recolhe o controle e o traz de volta do tamanho que tinha (`collapsed`, `on_collapse`).
///
/// Teclado: não recebe foco por padrão (não entra no Tab de forms que já existem); com
/// `can_focus` (e `tab_stop`) ligados, as setas do eixo andam 10 pontos (Ctrl: 1) e o Enter
/// recolhe (com `collapsible`).
pub struct Splitter {
    pub base: ControlBase,
    /// Tamanho mínimo do controle redimensionado.
    pub min_size: f32,
    /// Tamanho máximo do controle redimensionado (0: sem limite, até o `min_size` do outro lado).
    pub max_size: f32,
    /// O duplo clique (ou o Enter, com o foco) recolhe e devolve o controle.
    pub collapsible: bool,
    /// O controle está recolhido (escondido, sem perder o tamanho dele).
    pub collapsed: bool,
    /// O arrasto: o controle, onde começou, o tamanho e o máximo dele.
    drag: Option<(ComponentId, f32, f32, f32)>,
}

impl Default for Splitter {
    fn default() -> Self {
        let mut base = ControlBase::new(6.0, 6.0);
        // No toque, arrastar o Splitter redimensiona (não rola a tela).
        base.set_align(Align::Left).set_cursor(CursorShape::ResizeHorizontal).set_pan_on_touch(false);
        Self { base, min_size: 60.0, max_size: 0.0, collapsible: false, collapsed: false, drag: None }
    }
}

impl Splitter {
    pub fn new(align: Align) -> Self {
        let mut s = Self::default();
        s.base.set_align(align).set_cursor(match align {
            Align::Top | Align::Bottom | Align::MostTop | Align::MostBottom => CursorShape::ResizeVertical,
            _ => CursorShape::ResizeHorizontal,
        });
        s
    }

    fn vertical_bar(&self) -> bool {
        matches!(self.base.align(), Align::Left | Align::Right | Align::MostLeft | Align::MostRight)
    }

    /// O controle encaixado imediatamente antes, com o mesmo alinhamento.
    fn target(&self, ui: &Ui, id: ComponentId) -> Option<ComponentId> {
        let parent = ui.parent(id)?;
        let siblings = ui.children(parent);
        let me = siblings.iter().position(|&c| c == id)?;
        // Recolhido, o controle está escondido: é ele mesmo, e não o encaixado antes dele.
        siblings[..me].iter().rev().copied().find(|&c| ui.control(c).is_some_and(|cb| cb.align() == self.base.align() && (cb.visible() || self.collapsed)))
    }

    /// Esconde ou mostra o controle conforme o `collapsed` (no designer, ele fica à vista).
    fn apply_collapsed(&self, ctx: &mut EventCtx<'_>) {
        if ctx.ui.design_mode() {
            return;
        }
        let siblings = ctx.ui.parent(ctx.id).map(|p| ctx.ui.children(p).to_vec()).unwrap_or_default();
        let Some(me) = siblings.iter().position(|&c| c == ctx.id) else { return };
        let target = siblings[..me].iter().rev().copied().find(|&c| ctx.ui.control(c).is_some_and(|cb| cb.align() == self.base.align()));
        if let Some(cb) = target.and_then(|t| ctx.ui.control_mut(t)) {
            cb.set_visible(!self.collapsed);
        }
        ctx.invalidate();
    }

    fn toggle_collapsed(&mut self, ctx: &mut EventCtx<'_>) {
        // Sem um controle para recolher, nada muda.
        if self.target(ctx.ui, ctx.id).is_none() {
            return;
        }
        self.drag = None;
        self.collapsed = !self.collapsed;
        self.apply_collapsed(ctx);
        ctx.fire("on_collapse", EventArgs::Value(self.collapsed.into()));
    }

    /// Avisa o tamanho novo do controle (o arrasto terminou, ou a tecla o mudou).
    fn moved(&self, ctx: &mut EventCtx<'_>, target: ComponentId) {
        let Some(cb) = ctx.ui.control(target) else { return };
        let size = if self.vertical_bar() { cb.width() } else { cb.height() };
        ctx.fire("on_moved", EventArgs::Value(aylis_core::PropValue::Float(f64::from(size))));
    }

    /// O controle redimensionado, o tamanho dele e o máximo: o que sobra do outro lado acima de
    /// `min_size` (no irmão `client`; sem ele, até a borda de dentro do pai).
    fn limits(&self, ui: &Ui, id: ComponentId) -> Option<(ComponentId, f32, f32)> {
        let target = self.target(ui, id).filter(|_| !self.collapsed)?;
        let vertical = self.vertical_bar();
        let along = |r: RectF| if vertical { r.width } else { r.height };
        let size = along(ui.control(target)?.bounds());
        let parent = ui.parent(id)?;
        let client = ui.children(parent).iter().copied().find(|&c| ui.control(c).is_some_and(|cb| cb.align() == Align::Client && cb.visible()));
        let room = match client {
            Some(c) => along(ui.control(c)?.bounds()),
            None => {
                let (pb, pad, me) = (ui.control(parent)?.bounds(), ui.control(parent)?.padding(), self.base.bounds());
                match self.base.align() {
                    Align::Left | Align::MostLeft => pb.width - pad.right - me.right(),
                    Align::Right | Align::MostRight => me.x - pad.left,
                    Align::Top | Align::MostTop => pb.height - pad.bottom - me.bottom(),
                    _ => me.y - pad.top,
                }
            }
        };
        let max = (size + room - self.min_size).max(self.min_size.min(size));
        let max = if self.max_size > 0.0 { max.min(self.max_size.max(self.min_size)) } else { max };
        Some((target, size, max))
    }

    /// Põe o tamanho do controle (`target`) entre o mínimo e `max`.
    fn resize(&self, ui: &mut Ui, target: ComponentId, size: f32, max: f32) -> bool {
        let size = size.min(max).max(self.min_size);
        let vertical = self.vertical_bar();
        let Some(cb) = ui.control_mut(target) else { return false };
        let old = if vertical { cb.width() } else { cb.height() };
        if (old - size).abs() < 0.01 {
            return false;
        }
        if vertical { cb.set_width(size) } else { cb.set_height(size) };
        true
    }

    fn grows(&self) -> bool {
        matches!(self.base.align(), Align::Left | Align::Top | Align::MostLeft | Align::MostTop)
    }

    fn absolute(&self, ctx: &EventCtx<'_>, local: PointF) -> f32 {
        let origin = ctx.ui.to_form(ctx.id, self.base.bounds()).origin();
        if self.vertical_bar() { origin.x + local.x } else { origin.y + local.y }
    }
}

impl Component for Splitter {
    leaf_control!("Splitter");

    properties! {
        min_size: f32 [min(0.0)] => "Behavior",
        max_size: f32 [min(0.0)] => "Behavior",
        collapsible: bool => "Behavior",
        collapsed: bool => "Behavior";
        events: on_moved: f64, on_collapse: bool
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if name == "collapsed" {
            self.apply_collapsed(ctx);
        }
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button != PointerButton::Primary {
            return;
        }
        if self.collapsible && event.click_count == 2 {
            self.toggle_collapsed(ctx);
            return;
        }
        let Some((target, size, max)) = self.limits(ctx.ui, ctx.id) else { return };
        self.drag = Some((target, self.absolute(ctx, event.position), size, max));
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let Some((target, start, size, max)) = self.drag else { return };
        let delta = self.absolute(ctx, event.position) - start;
        let new_size = if self.grows() { size + delta } else { size - delta };
        self.resize(ctx.ui, target, new_size, max);
    }

    /// Com `can_focus` ligado: as setas do eixo andam a divisória.
    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let forward = match (event.key, self.vertical_bar()) {
            (Key::Right, true) | (Key::Down, false) => true,
            (Key::Left, true) | (Key::Up, false) => false,
            (Key::Enter, _) if self.collapsible => {
                self.toggle_collapsed(ctx);
                ctx.set_handled();
                return;
            }
            _ => return,
        };
        let Some((target, size, max)) = self.limits(ctx.ui, ctx.id) else { return };
        let step = if event.modifiers.ctrl { 1.0 } else { 10.0 };
        let delta = if forward == self.grows() { step } else { -step };
        if self.resize(ctx.ui, target, size + delta, max) {
            self.moved(ctx, target);
            ctx.invalidate();
        }
        ctx.set_handled();
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, _event: &PointerEvent) {
        let Some((target, _, size, _)) = self.drag.take() else { return };
        let now = ctx.ui.control(target).map(|cb| if self.vertical_bar() { cb.width() } else { cb.height() });
        // Um clique que não arrastou não avisa.
        if now.is_some_and(|n| (n - size).abs() > 0.01) {
            self.moved(ctx, target);
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let color = if self.drag.is_some() || ctx.state.hover {
            ctx.theme.color("primary").with_opacity(0.5)
        } else {
            ctx.theme.color("border")
        };
        let line = if self.vertical_bar() {
            RectF::new(r.center().x - 0.5, r.y, 1.0, r.height)
        } else {
            RectF::new(r.x, r.center().y - 0.5, r.width, 1.0)
        };
        canvas.fill_rect(line, 0.0, &Brush::Solid(color));
        if ctx.state.focused {
            canvas.stroke_rect(r.inflate(-0.5), 0.0, &aylis_core::Stroke::new(ctx.theme.color("focus_ring"), 1.0));
        }
    }
}

/// Contêiner: com `auto_size` e sem filhos, mede 0 (a altura sai dos filhos).
impl aylis_core::LayoutHooks for ScrollBox {
    fn holds_children(&self) -> bool {
        true
    }

    // Com `both`, o conteúdo passa por baixo das duas barras: sem isto, o clique ia para ele.
    fn over_children(&self, point: PointF) -> bool {
        let on = |thumb: Option<RectF>, beyond: fn(PointF, RectF) -> bool| thumb.is_some_and(|t| beyond(point, t));
        self.both && (on(self.thumb(), |p, t| p.x >= t.x - 2.0) || on(self.thumb_x(), |p, t| p.y >= t.y - 2.0))
    }
}
