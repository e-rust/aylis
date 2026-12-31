//! Retorno e progresso: `Snackbar` (aviso com ação), `ToastStack` (avisos empilhados no
//! canto, [`notify`]), `SkeletonLoader` (esqueleto enquanto
//! carrega), `ProgressCircle` (progresso redondo), `EmptyState` (tela vazia), `Pagination`,
//! `Stepper` (etapas) e `Timeline` (linha do tempo).

use std::cell::{Cell, RefCell};

use aylis_core::{
    Brush, Canvas, Color, Component, ControlBase, CursorShape, EventArgs, EventCtx, FontWeight, GradientStop, Key, KeyEvent,
    PaintCtx, Path, PointF, PointerEvent, RectF, Stroke, TextAlign, Ui, properties,
};

use aylis_core::automation::{AccessItem, ItemAction, ItemRole};

use crate::leaf_control;

fn split(items: &[String]) -> Vec<&str> {
    items.iter().map(String::as_str).collect()
}

fn accent(ctx: &PaintCtx<'_>) -> Color {
    let v = ctx.variant();
    ctx.theme.color(match v {
        "success" | "warning" | "danger" | "info" => v,
        _ => "primary",
    })
}

// ===========================================================================
// Snackbar
// ===========================================================================

/// O que roda ao clicar na ação de uma mensagem.
pub type SnackAction = Box<dyn FnMut(&mut Ui)>;

/// Aviso no rodapé com uma ação opcional (o `v-snackbar`): "Item apagado · DESFAZER".
/// Aparece com `active` (ou [`Snackbar::show`]) e some sozinho depois de `timeout` ms
/// (0 = fica); mostrar de novo (o `show`, o `active` ou o `text` com o aviso na tela) recomeça o
/// prazo. `on_action` no clique da ação; `on_close` quando cada mensagem some.
///
/// Teclado: com a ação, o aviso entra no Tab (sem tomar o foco de quem digita); Enter ou Espaço
/// acionam, Esc fecha. Pelo nome: `show(texto)` e `enqueue(texto, ação)`.
///
/// Fila (o `v-snackbar-queue`): [`Snackbar::enqueue`] com uma mensagem já na tela deixa
/// a nova esperando; ela aparece quando a atual some. Para um aviso rápido sem colocar o
/// componente no form, veja [`snackbar`] (que também usa a fila).
pub struct Snackbar {
    pub base: ControlBase,
    /// A mensagem do aviso.
    pub text: String,
    /// O texto do botão de ação ("DESFAZER"); vazio: sem botão.
    pub action: String,
    /// Quanto tempo o aviso fica na tela, em ms; 0: fica até fechar.
    pub timeout: u32,
    /// Mostra o aviso; desliga sozinho quando ele some.
    pub active: bool,
    action_rect: Cell<RectF>,
    queue: std::collections::VecDeque<(String, String, Option<SnackAction>)>,
    current: Option<SnackAction>,
    /// Criado por [`snackbar`]: sai do form quando a fila acaba.
    transient: bool,
    /// Mostrado de novo: o prazo recomeça (o núcleo pergunta no `timer_take_restart`).
    restart: bool,
    /// A ação foi apertada: vale se soltar nela.
    pressed: bool,
}

impl Default for Snackbar {
    fn default() -> Self {
        let mut base = ControlBase::new(360.0, 48.0);
        base.set_cursor(CursorShape::Default);
        Self {
            base,
            text: "Item apagado".into(),
            action: "Desfazer".into(),
            timeout: 4000,
            active: false,
            action_rect: Cell::new(RectF::default()),
            queue: Default::default(),
            current: None,
            transient: false,
            restart: false,
            pressed: false,
        }
    }
}

impl Snackbar {
    /// Mostra com outro texto (e reinicia o tempo).
    pub fn show(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.shown();
    }

    /// Ligou (ou foi mostrado de novo): o prazo recomeça, e o Tab alcança a ação.
    fn shown(&mut self) {
        self.active = true;
        self.restart = true;
        self.sync_focus();
    }

    /// No Tab só enquanto há uma ação na tela.
    fn sync_focus(&mut self) {
        let can = self.active && !self.action.is_empty();
        self.base.set_can_focus(can);
    }

    /// O `active` e o `text` pelo código (o JSON, o Inspetor): ligar ou trocar o texto com o
    /// aviso na tela recomeça o prazo.
    fn after_set(&mut self, name: &str) {
        match name {
            "active" if self.active => self.shown(),
            "text" if self.active => self.restart = true,
            "active" | "action" => self.sync_focus(),
            _ => {}
        }
    }

    /// Aciona a ação da mensagem de agora (o clique, Enter ou Espaço).
    fn run_action(&mut self, ctx: &mut EventCtx<'_>) {
        if let Some(mut run) = self.current.take() {
            run(ctx.ui);
        }
        ctx.fire("on_action", EventArgs::None);
        self.close(ctx);
    }

    /// Mostra agora ou, se já há uma mensagem na tela, põe na fila. `on_action` roda no
    /// clique da ação desta mensagem.
    pub fn enqueue(&mut self, text: impl Into<String>, action: impl Into<String>, on_action: Option<SnackAction>) {
        let (text, action) = (text.into(), action.into());
        if self.active {
            self.queue.push_back((text, action, on_action));
        } else {
            self.text = text;
            self.action = action;
            self.current = on_action;
            self.shown();
        }
    }

    /// Quantas mensagens esperam a vez.
    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    /// A mensagem atual sai; a próxima da fila (se houver) entra.
    fn close(&mut self, ctx: &mut EventCtx<'_>) {
        if !self.active {
            return;
        }
        ctx.fire("on_close", EventArgs::None);
        match self.queue.pop_front() {
            Some((text, action, on_action)) => {
                self.text = text;
                self.action = action;
                self.current = on_action;
                self.sync_focus();
            }
            None => {
                self.active = false;
                self.current = None;
                self.sync_focus();
                // Fechou com o foco nele: o foco volta ao form (o Tab segue de lá). Depois do
                // evento, fora do componente.
                let (id, root) = (ctx.id, ctx.ui.root_of(ctx.id));
                if ctx.ui.focused(root) == Some(id) {
                    ctx.ui.poster().post(move |ui| {
                        if ui.focused(root) == Some(id) {
                            ui.clear_focus(root);
                        }
                    });
                }
                if self.transient {
                    let id = ctx.id;
                    ctx.ui.poster().post(move |ui| {
                        ui.free(id);
                    });
                }
            }
        }
        ctx.repaint();
    }
}

/// A ação para o leitor de tela.
impl aylis_core::AccessibleItems for Snackbar {
    fn access_items(&self, ui: &Ui, _id: aylis_core::ComponentId) -> Vec<AccessItem> {
        if !self.active || self.action.is_empty() {
            return Vec::new();
        }
        let item = AccessItem::new(ItemRole::Button, ui.tr(&self.action).to_string());
        let r = self.action_rect.get();
        vec![if r.width > 0.0 { item.rect(r) } else { item }]
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, _index: usize, _: ItemAction) -> bool {
        let on = self.active && !self.action.is_empty();
        if on {
            self.run_action(ctx);
        }
        on
    }
}

impl aylis_core::PlatformHooks for Snackbar {
    fn drawn_areas(&self, _size: aylis_core::SizeF) -> Option<Vec<RectF>> {
        (!self.active).then(Vec::new)
    }
}

impl Component for Snackbar {
    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn platform_hooks(&self) -> Option<&dyn aylis_core::PlatformHooks> {
        Some(self)
    }

    fn platform_hooks_mut(&mut self) -> Option<&mut dyn aylis_core::PlatformHooks> {
        Some(self)
    }

    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    leaf_control!("Snackbar");

    properties! {
        text: String => "Appearance",
        action: String => "Appearance",
        timeout: u32 as Duration => "Behavior",
        active: bool => "Behavior";
        events: on_action: (), on_close: ();
        on_set: after_set
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        use aylis_core::{MethodInfo, PropKind};
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("show", &[PropKind::String], None).params(&["text"]),
            MethodInfo::new("enqueue", &[PropKind::String, PropKind::String], None).params(&["text", "action"]),
        ];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[aylis_core::PropValue]) -> Result<aylis_core::PropValue, String> {
        let text = |i: usize| args.get(i).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        match method {
            "show" => self.show(text(0)),
            "enqueue" => self.enqueue(text(0), text(1), None),
            _ => return Err(format!("Snackbar não tem o método '{method}'")),
        }
        // O núcleo sincroniza o timer depois do método (aqui o componente está fora do `Ui`).
        ctx.repaint();
        Ok(aylis_core::PropValue::Null)
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if !self.active {
            return;
        }
        match event.key {
            Key::Enter | Key::Space if !self.action.is_empty() => self.run_action(ctx),
            Key::Escape => self.close(ctx),
            _ => return,
        }
        ctx.set_handled();
    }

    /// Inativo, não aparece e deixa o clique passar para o que está embaixo (antes, o retângulo
    /// invisível engolia os cliques: o "enquadrar" do NodeGraph no audioroute, 29/11). O
    /// designer da IDE seleciona pelo retângulo, sem passar por aqui.
    fn contains_point(&self, _local: PointF, _size: aylis_core::SizeF) -> bool {
        self.active
    }

    fn pointer_down(&mut self, _ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        self.pressed = self.active && !self.action.is_empty() && self.action_rect.get().contains(event.position);
    }

    // A ação vale se apertou e soltou nela.
    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if std::mem::take(&mut self.pressed) && self.active && !self.action.is_empty() && self.action_rect.get().contains(event.position) {
            self.run_action(ctx);
        }
    }

    fn pointer_cancel(&mut self, _ctx: &mut EventCtx<'_>) {
        self.pressed = false;
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        if !self.active && !ctx.design {
            return;
        }
        let r = ctx.rect;
        // O "inverse surface" do Material: o fundo na cor do texto do tema e o texto na da
        // superfície (escuro no tema claro, claro no escuro); o tema pode trocar pelos tokens.
        let token = |name: &str, fallback: &str| ctx.theme.colors.get(name).copied().unwrap_or_else(|| ctx.theme.color(fallback));
        let (bg, fg) = (token("inverse_surface", "text"), token("on_inverse_surface", "surface"));
        canvas.draw_shadow(r, 6.0, &aylis_core::Shadow::new(Color::rgba(0, 0, 0, 60), 12.0, 0.0, 4.0));
        canvas.fill_rect(r, 6.0, &Brush::Solid(bg));
        if ctx.state.focused {
            canvas.stroke_rect(r.inflate(2.0), 8.0, &Stroke::new(ctx.theme.color("primary"), 2.0));
        }
        let mut t = ctx.text_style();
        t.color = fg;
        // O texto longo quebra em até duas linhas e termina em "…" (antes cortava no meio).
        t.wrap = true;
        t.trimming = aylis_core::Trimming::Word;
        let mut right = r.right() - 16.0;
        if !self.action.is_empty() {
            let mut a = t.clone();
            // A cor de destaque "invertida": escura sobre o fundo claro do tema escuro.
            a.color = ctx.theme.colors.get("primary_inverse").copied().unwrap_or_else(|| ctx.theme.color("primary").lerp(bg, 0.45).lerp(fg, 0.25));
            a.font.weight = FontWeight::SemiBold;
            let label = ctx.ui.tr(&self.action).to_uppercase();
            let w = canvas.measure_text(&label, &a).width + 16.0;
            let ar = RectF::new(right - w, r.y + 6.0, w, r.height - 12.0);
            a.h_align = TextAlign::Center;
            canvas.draw_text(&label, ar, &a);
            self.action_rect.set(ar);
            right = ar.x - 8.0;
        }
        canvas.draw_text(&self.text, RectF::new(r.x + 16.0, r.y, (right - r.x - 16.0).max(0.0), r.height), &t);
    }
}

impl aylis_core::Timed for Snackbar {
    fn timer_interval(&self) -> Option<f64> {
        (self.active && self.timeout > 0).then(|| f64::from(self.timeout) / 1000.0)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        self.close(ctx);
    }

    fn timer_take_restart(&mut self) -> bool {
        std::mem::take(&mut self.restart)
    }
}

/// Mostra um snackbar no rodapé do form da frente, sem colocar o componente no form: some
/// sozinho em 4 s; `on_action` (se houver ação) roda no clique. Com outro já na tela, a
/// mensagem entra na fila dele. Devolve o snackbar.
pub fn snackbar(ui: &mut Ui, text: &str, action: &str, on_action: impl FnMut(&mut Ui) + 'static) -> Option<aylis_core::ComponentId> {
    let form = ui.open_forms().last().copied().or_else(|| ui.roots().first().copied())?;
    let existing = ui.children(form).iter().copied().find(|&c| ui.get::<Snackbar>(c).is_some_and(|s| s.transient && s.active));
    if let Some(id) = existing {
        if let Some(bar) = ui.get_mut::<Snackbar>(id) {
            bar.enqueue(text, action, Some(Box::new(on_action)));
        }
        return Some(id);
    }
    let (w, h) = ui.bounds(form).map_or((360.0, 640.0), |b| (b.width, b.height));
    let width = (w - 32.0).clamp(200.0, 480.0);
    let mut bar = Snackbar { transient: true, ..Default::default() };
    bar.enqueue(text, action, Some(Box::new(on_action)));
    bar.base.set_rect((w - width) / 2.0, h - 48.0 - 24.0, width, 48.0);
    // Preso ao rodapé e centrado: acompanha o form redimensionado.
    bar.base.set_anchors(aylis_core::Anchors::BOTTOM);
    Some(ui.add(bar, form))
}

// ===========================================================================
// ToastStack
// ===========================================================================

/// O tipo de um aviso: a cor do cartão.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastKind {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

impl aylis_core::PropEnum for ToastKind {
    const NAMES: &'static [&'static str] = &["info", "success", "warning", "error"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Info, Self::Success, Self::Warning, Self::Error].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

struct ToastEntry {
    id: u64,
    title: String,
    message: String,
    kind: ToastKind,
    born: f64,
    expires: f64,
    /// O prazo pedido, em segundos (`INFINITY`: fica até o clique). Corre desde o `show` (com a
    /// pilha escondida também); o aviso que espera lugar na pilha tem o prazo adiado até entrar.
    ttl: f64,
    /// Fechado (pelo clique ou pelo prazo): sai com a animação e depois some.
    leaving: Option<f64>,
}

/// Avisos que não bloqueiam, empilhados de cima para baixo, encostados à direita da pilha (o
/// "toast"): título, mensagem e a cor do tipo. Cada um some no prazo (ou no clique); um aviso
/// com o mesmo título de um que está na tela só renova o prazo dele. Entra deslizando e
/// esmaecendo.
///
/// O prazo 0 deixa o aviso até o clique (como o `timeout` 0 do `Snackbar`). Os que não cabem na
/// altura da pilha esperam, sem perder o prazo, e entram quando abre lugar. Teclado: com avisos na
/// tela, a pilha entra no Tab; ↑/↓ escolhem o aviso e Enter, Delete ou Esc fecham.
///
/// Pode ir no form pelo designer, onde o app quiser (abaixo da barra própria, num canto): o
/// [`notify`] usa a pilha que achar no form. Sem ela, o `notify` cria uma no canto de cima à
/// direita, abaixo da `TitleBar` quando o form tem uma. Pelo nome:
/// `show(título, mensagem, tipo, prazo_ms)` devolve o número do aviso, `dismiss(número)`
/// fecha, `count()` e `clear()`. `on_dismiss` avisa o aviso fechado pelo clique.
pub struct ToastStack {
    pub base: ControlBase,
    /// A largura máxima de um cartão (ele encolhe até o texto, e nunca passa da pilha).
    pub card_width: f32,
    /// Quantos avisos aparecem ao mesmo tempo; os outros esperam a vez, sem perder o prazo. 0:
    /// quantos couberem na altura.
    pub max_visible: i64,
    entries: RefCell<Vec<ToastEntry>>,
    /// Onde cada cartão foi desenhado (o clique só vale neles; fora, passa para baixo).
    cards: RefCell<Vec<(u64, RectF)>>,
    next_id: Cell<u64>,
    /// O aviso apertado: fecha se soltar nele.
    pressed: Option<u64>,
    /// O aviso escolhido pelo teclado (a posição entre os que estão na tela).
    selected: usize,
}

impl Default for ToastStack {
    fn default() -> Self {
        let mut base = ControlBase::new(380.0, 600.0);
        base.set_cursor(CursorShape::Pointer);
        Self { base, card_width: TOAST_WIDTH, max_visible: 0, entries: RefCell::new(Vec::new()), cards: RefCell::new(Vec::new()), next_id: Cell::new(1), pressed: None, selected: 0 }
    }
}

/// Entrada e saída, em segundos.
const TOAST_FADE: f64 = 0.2;
/// Largura máxima de um cartão e o espaço entre eles.
const TOAST_WIDTH: f32 = 380.0;
const TOAST_GAP: f32 = 8.0;

impl ToastStack {
    /// Mostra um aviso (ou renova o de mesmo título, com a mensagem e o tipo novos) por
    /// `ttl_ms` (0: até o clique). Devolve o número dele.
    pub fn show(&self, now: f64, title: &str, message: &str, kind: ToastKind, ttl_ms: u32) -> u64 {
        let ttl = if ttl_ms == 0 { f64::INFINITY } else { ttl_ms as f64 / 1000.0 };
        let mut entries = self.entries.borrow_mut();
        if let Some(e) = entries.iter_mut().find(|e| e.leaving.is_none() && e.title == title) {
            e.ttl = ttl;
            e.expires = now + ttl;
            e.message = message.to_string();
            e.kind = kind;
            return e.id;
        }
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        entries.push(ToastEntry { id, title: title.into(), message: message.into(), kind, born: now, expires: now + ttl, ttl, leaving: None });
        id
    }

    /// Quantos avisos estão na tela em `now` (sem os que estão saindo nem os vencidos, mesmo
    /// com a pilha escondida, que não pinta).
    pub fn count_at(&self, now: f64) -> usize {
        self.entries.borrow().iter().filter(|e| e.leaving.is_none() && now < e.expires).count()
    }

    /// Fecha um aviso (com a animação de saída).
    pub fn dismiss(&self, now: f64, id: u64) {
        if let Some(e) = self.entries.borrow_mut().iter_mut().find(|e| e.id == id && e.leaving.is_none()) {
            e.leaving = Some(now);
        }
    }

    /// Quantos avisos estão na tela (sem contar os que estão saindo).
    pub fn count(&self) -> usize {
        self.entries.borrow().iter().filter(|e| e.leaving.is_none()).count()
    }

    /// Fecha todos os avisos (com a animação de saída).
    pub fn clear(&self, now: f64) {
        for e in self.entries.borrow_mut().iter_mut().filter(|e| e.leaving.is_none()) {
            e.leaving = Some(now);
        }
    }

    fn colors(ctx: &PaintCtx<'_>, kind: ToastKind) -> (Color, Color, Color, Color) {
        let t = ctx.theme;
        let on = |token: &str, fallback: Color| t.colors.get(token).copied().unwrap_or(fallback);
        match kind {
            ToastKind::Info => (t.color("surface"), on("border_2", t.color("border")), t.color("text"), t.color("text_muted")),
            ToastKind::Success => (t.color("success"), t.color("success"), t.color("on_success"), t.color("on_success").with_opacity(0.85)),
            ToastKind::Error => (t.color("danger"), t.color("danger"), t.color("on_danger"), t.color("on_danger").with_opacity(0.85)),
            ToastKind::Warning => {
                let text = on("on_warning", Color::rgb(0x1C, 0x19, 0x17));
                (t.color("warning"), on("warning_border", t.color("warning")), text, text.with_opacity(0.8))
            }
        }
    }
}

impl aylis_core::PlatformHooks for ToastStack {
    fn drawn_areas(&self, _size: aylis_core::SizeF) -> Option<Vec<RectF>> {
        Some(self.cards.borrow().iter().map(|(_, r)| *r).collect())
    }
}

impl Component for ToastStack {
    fn platform_hooks(&self) -> Option<&dyn aylis_core::PlatformHooks> {
        Some(self)
    }

    fn platform_hooks_mut(&mut self) -> Option<&mut dyn aylis_core::PlatformHooks> {
        Some(self)
    }

    leaf_control!("ToastStack");

    properties! {
        card_width: f32 [min(0.0), max(10000.0)] => "Appearance",
        max_visible: i64 [min(0.0)] => "Behavior";
        events: on_dismiss: i64
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        use aylis_core::{MethodInfo, PropEnum, PropKind};
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("show", &[PropKind::String, PropKind::String, PropKind::Enum(ToastKind::NAMES), PropKind::Int], Some(PropKind::Int))
                .params(&["title", "message", "kind", "ttl_ms"])
                .types(&["", "", "ToastKind", ""], ""),
            MethodInfo::new("dismiss", &[PropKind::Int], None).params(&["toast"]),
            MethodInfo::new("count", &[], Some(PropKind::Int)),
            MethodInfo::new("clear", &[], None),
        ];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[aylis_core::PropValue]) -> Result<aylis_core::PropValue, String> {
        use aylis_core::{PropEnum, PropValue};
        let text = |i: usize| args.get(i).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        let int = |i: usize| args.get(i).and_then(|v| v.to_i64().ok());
        let now = ctx.ui.time();
        let result = match method {
            "show" => {
                let kind = match args.get(2).and_then(|v| v.to_str().ok()).filter(|n| !n.is_empty()) {
                    Some(name) => ToastKind::from_name(name).ok_or_else(|| format!("tipo de aviso '{name}' inválido (use {})", ToastKind::NAMES.join(", ")))?,
                    None => ToastKind::Info,
                };
                let ttl = int(3).unwrap_or(4000);
                if ttl < 0 {
                    return Err(format!("prazo do aviso negativo ({ttl} ms): use 0 para ficar até o clique"));
                }
                let ttl = ttl.min(u32::MAX as i64) as u32;
                PropValue::Int(self.show(now, &text(0), &text(1), kind, ttl) as i64)
            }
            "dismiss" => {
                self.dismiss(now, int(0).unwrap_or(0).max(0) as u64);
                PropValue::Null
            }
            "count" => PropValue::Int(self.count_at(now) as i64),
            "clear" => {
                self.clear(now);
                PropValue::Null
            }
            _ => return Err(format!("ToastStack não tem o método '{method}'")),
        };
        // No Tab só com avisos na tela.
        self.base.set_can_focus(self.count_at(now) > 0);
        ctx.repaint();
        Ok(result)
    }

    fn contains_point(&self, local: PointF, _size: aylis_core::SizeF) -> bool {
        self.cards.borrow().iter().any(|(_, r)| r.contains(local))
    }

    fn pointer_down(&mut self, _ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        self.pressed = self.card_at(event.position);
    }

    // Fecha o aviso apertado e solto nele (o que já está saindo não fecha de novo).
    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if let Some(id) = self.pressed.take().filter(|id| self.card_at(event.position) == Some(*id)) {
            self.close_by_user(ctx, id);
        }
    }

    fn pointer_cancel(&mut self, _ctx: &mut EventCtx<'_>) {
        self.pressed = None;
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let live: Vec<u64> = self.cards.borrow().iter().map(|(id, _)| *id).filter(|id| self.entries.borrow().iter().any(|e| e.id == *id && e.leaving.is_none())).collect();
        if live.is_empty() {
            return;
        }
        self.selected = self.selected.min(live.len() - 1);
        match event.key {
            Key::Up => self.selected = self.selected.saturating_sub(1),
            Key::Down => self.selected = (self.selected + 1).min(live.len() - 1),
            Key::Enter | Key::Delete | Key::Escape => {
                let id = live[self.selected];
                self.close_by_user(ctx, id);
            }
            _ => return,
        }
        ctx.repaint();
        ctx.set_handled();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let now = ctx.time;
        let r = ctx.rect;
        // O prazo vencido vira saída (que começa no vencimento: a pilha escondida que reaparece
        // não mostra o vencido); a saída acabada sai da lista.
        {
            let mut entries = self.entries.borrow_mut();
            for e in entries.iter_mut().filter(|e| e.leaving.is_none() && now >= e.expires) {
                e.leaving = Some(e.expires);
            }
            entries.retain(|e| e.leaving.is_none_or(|t| now - t < TOAST_FADE));
        }
        let mut entries = self.entries.borrow_mut();
        let mut cards = Vec::new();
        let mut y = r.y;
        let mut next_wake = f64::INFINITY;
        let live: Vec<u64> = self.cards.borrow().iter().map(|(id, _)| *id).filter(|id| entries.iter().any(|e| e.id == *id && e.leaving.is_none())).collect();
        let selected = ctx.state.focused.then(|| live.get(self.selected.min(live.len().saturating_sub(1))).copied()).flatten();
        let mut waiting = false;
        for e in entries.iter_mut() {
            let (fill, border, text, text2) = Self::colors(ctx, e.kind);
            let mut title = ctx.text_style();
            title.font.weight = FontWeight::SemiBold;
            title.color = text;
            title.wrap = true;
            let mut body = ctx.text_style();
            body.font.size = (body.font.size - 1.0).max(9.0);
            body.color = text2;
            body.wrap = true;
            // Largura: o texto mais largo (até o máximo); altura: as linhas que couberem.
            let max_text = self.card_width.max(48.0).min(r.width) - 28.0;
            let tw = if e.title.is_empty() { 0.0 } else { canvas.measure_text(&e.title, &title).width };
            let bw = if e.message.is_empty() { 0.0 } else { canvas.measure_text(&e.message, &body).width };
            let text_w = tw.max(bw).min(max_text);
            let lines = |w: f32| if w <= 0.0 { 0.0 } else { (w / max_text).ceil().max(1.0) };
            let th = lines(tw) * title.font.size * 1.35;
            let bh = lines(bw) * body.font.size * 1.4;
            let h = 20.0 + th + bh + if th > 0.0 && bh > 0.0 { 2.0 } else { 0.0 };
            let w = text_w + 28.0;
            // Não cabe na pilha: espera (com o prazo adiado e a entrada recomeçando) até abrir
            // lugar; os de baixo também (antes, passavam da pilha).
            let full = usize::try_from(self.max_visible).is_ok_and(|max| max > 0 && cards.len() >= max);
            if waiting || full || (y + h > r.bottom() && y > r.y) {
                waiting = true;
                if e.leaving.is_none() {
                    e.born = now;
                    e.expires = now + e.ttl;
                }
                continue;
            }
            // Entrada: desce 12 px e aparece; saída: some.
            let k = match e.leaving {
                Some(t) => 1.0 - ((now - t) / TOAST_FADE).clamp(0.0, 1.0),
                None => ((now - e.born) / TOAST_FADE).clamp(0.0, 1.0),
            } as f32;
            if k < 1.0 {
                ctx.request_frame();
            }
            next_wake = next_wake.min(e.expires);
            let card = RectF::new(r.right() - w, y - 12.0 * (1.0 - k), w, h);
            canvas.save();
            canvas.save_layer(k);
            canvas.draw_shadow(card, 8.0, &aylis_core::Shadow { color: Color::rgb(0, 0, 0).with_opacity(0.35), blur: 24.0, offset: PointF::new(0.0, 8.0), spread: 0.0 });
            canvas.fill_rect(card, 8.0, &Brush::Solid(fill));
            canvas.stroke_rect(card.inflate(-0.5), 8.0, &Stroke::new(border, 1.0));
            if selected == Some(e.id) {
                canvas.stroke_rect(card.inflate(2.0), 10.0, &Stroke::new(ctx.theme.color("primary"), 2.0));
            }
            let mut ty = card.y + 10.0;
            if th > 0.0 {
                canvas.draw_text(&e.title, RectF::new(card.x + 14.0, ty, text_w, th), &title);
                ty += th + 2.0;
            }
            if bh > 0.0 {
                canvas.draw_text(&e.message, RectF::new(card.x + 14.0, ty, text_w, bh), &body);
            }
            canvas.restore();
            canvas.restore();
            cards.push((e.id, RectF::new(card.x - r.x, card.y - r.y, card.width, card.height)));
            y += (h + TOAST_GAP) * k.max(if e.leaving.is_some() { k } else { 1.0 });
        }
        *self.cards.borrow_mut() = cards;
        if next_wake.is_finite() {
            ctx.request_frame_at(next_wake);
        }
    }
}

impl ToastStack {
    /// O aviso (na tela, sem os que estão saindo) no ponto `p` (local).
    fn card_at(&self, p: PointF) -> Option<u64> {
        let leaving: Vec<u64> = self.entries.borrow().iter().filter(|e| e.leaving.is_some()).map(|e| e.id).collect();
        self.cards.borrow().iter().find(|(id, r)| r.contains(p) && !leaving.contains(id)).map(|(id, _)| *id)
    }

    /// O usuário fechou um aviso (o clique ou o teclado): sai e avisa o `on_dismiss`, uma vez.
    fn close_by_user(&mut self, ctx: &mut EventCtx<'_>, id: u64) {
        let now = ctx.ui.time();
        self.dismiss(now, id);
        self.base.set_can_focus(self.count_at(now) > 0);
        ctx.fire("on_dismiss", EventArgs::Value((id as i64).into()));
        ctx.repaint();
    }
}

/// Mostra um aviso na pilha do form da frente: `title` em negrito, `message` embaixo, a cor
/// de `kind`, por `ttl_ms`. Com outro aviso de mesmo título na tela, só renova o prazo dele.
/// Clicar fecha.
///
/// A pilha é o `ToastStack` do form, onde quer que ele esteja (posto pelo designer, no lugar
/// que o app quiser). Sem ele, o `notify` cria uma no canto de cima à direita, a 16 px da
/// borda e abaixo da `TitleBar` à vista, quando o form tem uma (antes, ficava sobre os botões
/// da barra).
pub fn notify(ui: &mut Ui, title: &str, message: &str, kind: ToastKind, ttl_ms: u32) -> Option<aylis_core::ComponentId> {
    let form = ui.open_forms().last().copied().or_else(|| ui.roots().first().copied())?;
    let id = match find_in_form(ui, form, |ui, c| ui.get::<ToastStack>(c).is_some()) {
        Some(id) => id,
        None => {
            let (w, h) = ui.bounds(form).map_or((800.0, 600.0), |b| (b.width, b.height));
            let top = toast_top(ui, form);
            let mut stack = ToastStack::default();
            let width = TOAST_WIDTH.min(w - 32.0).max(120.0);
            stack.base.set_rect(w - width - 16.0, top, width, (h - top - 16.0).max(48.0));
            stack.base.set_anchors(aylis_core::Anchors::TOP.union(aylis_core::Anchors::RIGHT).union(aylis_core::Anchors::BOTTOM));
            let id = ui.add(stack, form);
            // Por cima do resto do form (a pilha criada aqui; a do designer fica onde o app pôs).
            let _ = ui.set_child_index(id, usize::MAX);
            id
        }
    };
    let now = ui.time();
    if let Some(stack) = ui.get_mut::<ToastStack>(id) {
        stack.show(now, title, message, kind, ttl_ms);
        stack.base.set_can_focus(true);
    }
    Some(id)
}

/// O primeiro controle do form (de cima para baixo, sem entrar em forms embutidos) que passa em
/// `pick`.
fn find_in_form(ui: &Ui, form: aylis_core::ComponentId, pick: impl Fn(&Ui, aylis_core::ComponentId) -> bool) -> Option<aylis_core::ComponentId> {
    // Pelo escopo: o que flutua fora do lugar (o Popover aberto na raiz) é do form de onde veio.
    let mut stack: Vec<_> = ui.scope_children(form).collect();
    stack.reverse();
    while let Some(id) = stack.pop() {
        if pick(ui, id) {
            return Some(id);
        }
        if ui.form_of(id) == form {
            let start = stack.len();
            stack.extend(ui.scope_children(id));
            stack[start..].reverse();
        }
    }
    None
}

/// Onde começa a pilha criada pelo `notify`: 16 px abaixo da `TitleBar` à vista do form, ou
/// 16 px do topo.
fn toast_top(ui: &mut Ui, form: aylis_core::ComponentId) -> f32 {
    let bar = find_in_form(ui, form, |ui, c| ui.class_name(c) == Some("TitleBar") && ui.control(c).is_some_and(|cb| cb.visible()));
    let Some(bar) = bar else { return 16.0 };
    ui.layout();
    let (form_rect, bar_rect) = (ui.absolute_rect(form).unwrap_or_default(), ui.absolute_rect(bar).unwrap_or_default());
    (bar_rect.bottom() - form_rect.y).max(0.0) + 16.0
}

// ===========================================================================
// SkeletonLoader
// ===========================================================================

/// Esqueleto do conteúdo enquanto carrega (o `v-skeleton-loader`), com brilho passando.
/// `layout` é a lista das peças, de cima para baixo: `avatar`, `heading`, `text`, `image`,
/// `button`, `chip`, `list-item` (avatar e duas linhas), `card` (imagem, título e texto),
/// `table-row`. Repita a peça para ter mais de uma (`text;text;text`: três linhas).
pub struct SkeletonLoader {
    pub base: ControlBase,
    /// As peças do esqueleto, de cima para baixo (`["avatar", "heading", "text", "text"]`, `card`,
    /// `list-item`, `table-row`...).
    pub layout: Vec<String>,
    /// Uma faixa de brilho passa pelas peças, mostrando que está carregando.
    pub animated: bool,
}

impl Default for SkeletonLoader {
    fn default() -> Self {
        let mut base = ControlBase::new(320.0, 180.0);
        base.set_hit_test(false);
        Self { base, layout: aylis_core::texts(["card"]), animated: true }
    }
}

impl Component for SkeletonLoader {
    leaf_control!("SkeletonLoader");

    properties! {
        layout: Vec<String> => "Appearance",
        animated: bool => "Appearance",
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let base = ctx.theme.color("text").with_opacity(0.10);
        let mut shapes: Vec<(RectF, f32)> = Vec::new();
        let mut y = r.y;
        let w = r.width;
        let line = |y: &mut f32, frac: f32, h: f32, shapes: &mut Vec<(RectF, f32)>, x: f32, width: f32| {
            shapes.push((RectF::new(x, *y, width * frac, h), h / 2.0));
            *y += h + 10.0;
        };
        for name in self.layout.iter().map(String::as_str).map(str::trim).filter(|t| !t.is_empty()) {
            match name {
                "avatar" => {
                    shapes.push((RectF::new(r.x, y, 40.0, 40.0), 20.0));
                    y += 50.0;
                }
                "heading" => line(&mut y, 0.55, 20.0, &mut shapes, r.x, w),
                "text" => line(&mut y, 0.92, 12.0, &mut shapes, r.x, w),
                "image" => {
                    shapes.push((RectF::new(r.x, y, w, 120.0), 6.0));
                    y += 130.0;
                }
                "button" => {
                    shapes.push((RectF::new(r.x, y, 96.0, 36.0), 6.0));
                    y += 46.0;
                }
                "chip" => {
                    shapes.push((RectF::new(r.x, y, 72.0, 30.0), 15.0));
                    y += 40.0;
                }
                "list-item" => {
                    shapes.push((RectF::new(r.x, y, 40.0, 40.0), 20.0));
                    shapes.push((RectF::new(r.x + 52.0, y + 4.0, (w - 52.0) * 0.6, 12.0), 6.0));
                    shapes.push((RectF::new(r.x + 52.0, y + 24.0, (w - 52.0) * 0.85, 10.0), 5.0));
                    y += 52.0;
                }
                "table-row" => {
                    for c in 0..4 {
                        let cw = w / 4.0;
                        shapes.push((RectF::new(r.x + c as f32 * cw + 4.0, y + 8.0, cw - 16.0, 12.0), 6.0));
                    }
                    y += 32.0;
                }
                _ => {
                    // card
                    shapes.push((RectF::new(r.x, y, w, 110.0), 6.0));
                    y += 120.0;
                    line(&mut y, 0.55, 18.0, &mut shapes, r.x, w);
                    line(&mut y, 0.92, 12.0, &mut shapes, r.x, w);
                    line(&mut y, 0.75, 12.0, &mut shapes, r.x, w);
                }
            }
        }
        canvas.save();
        canvas.clip_rect(r);
        for (s, radius) in &shapes {
            canvas.fill_rect(*s, *radius, &Brush::Solid(base));
        }
        if self.animated {
            // Uma faixa clara passa da esquerda para a direita a cada 1,5 s.
            let t = (ctx.time % 1.5 / 1.5) as f32;
            let x = r.x - r.width * 0.5 + t * r.width * 2.0;
            let shine = Brush::Linear {
                start: PointF::new(x - 80.0, 0.0),
                end: PointF::new(x + 80.0, 0.0),
                stops: vec![
                    GradientStop::new(0.0, Color::TRANSPARENT),
                    GradientStop::new(0.5, ctx.theme.color("surface").with_opacity(0.55)),
                    GradientStop::new(1.0, Color::TRANSPARENT),
                ],
            };
            for (s, radius) in &shapes {
                canvas.fill_rect(*s, *radius, &shine);
            }
            ctx.request_frame();
        }
        canvas.restore();
    }
}

// ===========================================================================
// ProgressCircle
// ===========================================================================

/// Progresso redondo (o `v-progress-circular`): `value` de 0 a 100 com o número no meio
/// (`show_value`), ou girando sem fim com `indeterminate`.
pub struct ProgressCircle {
    pub base: ControlBase,
    /// O progresso, entre `min` e `max` (de fábrica, de 0 a 100).
    pub value: f32,
    /// O valor do anel vazio.
    pub min: f32,
    /// O valor do anel cheio.
    pub max: f32,
    /// Gira sem fim, sem valor (quando não se sabe quanto falta).
    pub indeterminate: bool,
    /// A espessura do anel, em pontos.
    pub thickness: f32,
    /// Mostra o número no meio (com o controle de pelo menos 32 pontos).
    pub show_value: bool,
}

impl Default for ProgressCircle {
    fn default() -> Self {
        let mut base = ControlBase::new(56.0, 56.0);
        base.set_hit_test(false);
        Self { base, value: 65.0, min: 0.0, max: 100.0, indeterminate: false, thickness: 5.0, show_value: true }
    }
}

impl ProgressCircle {
    /// O valor lido e pintado: entre `min` e `max`. Grava-se o pedido e corta-se aqui, como no
    /// TrackBar: `value` e depois `max` dá o mesmo que `max` e depois `value`.
    pub fn current(&self) -> f32 {
        aylis_core::clamp_f32(self.value, self.min.min(self.max), self.min.max(self.max))
    }

    /// Fração preenchida, de 0 a 1 (`min == max`: vazio).
    pub fn fraction(&self) -> f32 {
        let span = self.max - self.min;
        if span.abs() > f32::EPSILON { ((self.current() - self.min) / span).clamp(0.0, 1.0) } else { 0.0 }
    }
}

impl Component for ProgressCircle {
    // O valor só muda a pintura: não refaz o layout da tela.
    fn paint_only_property(&self, name: &str) -> bool {
        matches!(name, "value" | "min" | "max")
    }

    leaf_control!("ProgressCircle");

    // Sem fundo: o `fill` próprio vira o fundo do controle.
    fn transparent_background(&self) -> bool {
        true
    }

    properties! {
        value: f32 [read(current)] => "Data",
        min: f32 => "Data",
        max: f32 => "Data",
        indeterminate: bool => "Appearance",
        thickness: f32 => "Appearance",
        show_value: bool => "Appearance",
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let side = ctx.rect.width.min(ctx.rect.height);
        let w = self.thickness.max(1.0);
        let r = (side - w) / 2.0;
        let c = PointF::new(ctx.rect.width / 2.0, ctx.rect.height / 2.0);
        let color = accent(ctx);
        let ring = RectF::new(c.x - r - w / 2.0, c.y - r - w / 2.0, 2.0 * r + w, 2.0 * r + w);
        canvas.stroke_ellipse(ring, &Stroke::new(color.with_opacity(0.18), w));
        let (start, sweep) = if self.indeterminate {
            let t = ctx.time as f32;
            ((t * 300.0) % 360.0, 40.0 + 220.0 * (0.5 + 0.5 * (t * 2.2).sin()))
        } else {
            (-90.0, 360.0 * self.fraction())
        };
        if sweep > 0.1 {
            let mut arc = Path::new();
            arc.arc(c, r, r, start, sweep);
            canvas.stroke_path(&arc, &Stroke::new(color, w).round());
        }
        if self.indeterminate {
            ctx.request_frame();
        } else if self.show_value && side >= 32.0 {
            let mut t = ctx.text_style();
            t.h_align = TextAlign::Center;
            t.font.size = (side * 0.26).max(9.0);
            // O número do meio é a porcentagem (com `min` 0 e `max` 100, o próprio valor).
            canvas.draw_text(&format!("{:.0}", self.fraction() * 100.0), RectF::new(0.0, 0.0, ctx.rect.width, ctx.rect.height), &t);
        }
    }
}

// ===========================================================================
// EmptyState
// ===========================================================================

/// Tela vazia (o `v-empty-state`): ícone grande, título, texto e um botão de ação
/// (`on_action`). "Nenhum resultado", "Sem conexão", "Comece criando um item".
///
/// Pequeno, o ícone encolhe (ou sai) e o texto é cortado, mas o botão fica sempre dentro do
/// controle. O botão dispara apertado e solto nele; pelo teclado, com botão, o controle entra no
/// Tab e Enter ou Espaço acionam.
pub struct EmptyState {
    pub base: ControlBase,
    /// O ícone grande do topo (nome do ícone); vazio: sem ícone.
    pub icon: String,
    /// O título ("Nenhum resultado").
    pub title: String,
    /// O texto de explicação, embaixo do título.
    pub text: String,
    /// O texto do botão de ação (`on_action`); vazio: sem botão.
    pub action: String,
    action_rect: Cell<RectF>,
    /// O botão foi apertado: aciona se soltar nele.
    pressed: bool,
}

impl Default for EmptyState {
    fn default() -> Self {
        Self {
            base: ControlBase::new(320.0, 260.0),
            icon: "search".into(),
            title: "Nada por aqui".into(),
            text: "Nenhum item encontrado. Tente outra busca.".into(),
            // Sem botão por padrão: a maioria das telas vazias não tem ação; quem quer o botão
            // põe o texto dele.
            action: String::new(),
            action_rect: Cell::new(RectF::default()),
            pressed: false,
        }
    }
}

impl EmptyState {
    /// No Tab só com o botão.
    fn after_set(&mut self, name: &str) {
        if name == "action" {
            self.base.set_can_focus(!self.action.is_empty());
        }
    }

    fn on_button(&self, p: PointF) -> bool {
        !self.action.is_empty() && self.action_rect.get().contains(p)
    }
}

impl Component for EmptyState {
    leaf_control!("EmptyState");

    properties! {
        icon: String => "Appearance",
        title: String => "Appearance",
        text: String => "Appearance",
        action: String => "Appearance";
        events: on_action: ();
        on_set: after_set
    }

    fn pointer_down(&mut self, _ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        self.pressed = event.button == aylis_core::PointerButton::Primary && self.on_button(event.position);
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if std::mem::take(&mut self.pressed) && self.on_button(event.position) {
            ctx.fire("on_action", EventArgs::None);
        }
    }

    fn pointer_cancel(&mut self, _ctx: &mut EventCtx<'_>) {
        self.pressed = false;
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if !self.action.is_empty() && matches!(event.key, Key::Enter | Key::Space) {
            ctx.fire("on_action", EventArgs::None);
            ctx.set_handled();
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let muted = ctx.theme.color("text_muted");
        let mut t = ctx.text_style();
        t.h_align = TextAlign::Center;
        t.font.size += 4.0;
        t.font.weight = FontWeight::SemiBold;
        t.wrap = true;
        let mut b = ctx.text_style();
        b.h_align = TextAlign::Center;
        b.color = muted;
        b.wrap = true;
        b.trimming = aylis_core::Trimming::Word;
        let text_w = r.width - 32.0;
        // O título e o texto quebram na largura e descem o que vem embaixo (antes, caixas de
        // altura fixa cortavam o texto longo); o mínimo é a altura de antes.
        let title_h = canvas.measure_text_wrapped(&self.title, &t, r.width).height.ceil().max(26.0);
        let mut text_h = canvas.measure_text_wrapped(&self.text, &b, text_w.max(1.0)).height.ceil().max(40.0);
        let button_h = if self.action.is_empty() { 0.0 } else { 36.0 };
        let mut side = if self.icon.is_empty() { 0.0 } else { 64.0 };
        let height = |side: f32, text_h: f32| if side > 0.0 { side + 36.0 } else { 0.0 } + title_h + 4.0 + text_h + 8.0 + button_h;
        // Não cabe: o ícone encolhe (abaixo de 20 px, sai) e depois o texto é cortado; o botão
        // fica sempre dentro (antes, num controle pequeno, ia para fora e não dava para clicar).
        if height(side, text_h) > r.height && side > 0.0 {
            side = (r.height - height(0.0, text_h) - 36.0).min(64.0);
            if side < 20.0 {
                side = 0.0;
            }
        }
        if height(side, text_h) > r.height {
            text_h = (text_h - (height(side, text_h) - r.height)).max(0.0);
        }
        let mut y = r.y + (r.height - 220.0).max(0.0) / 2.0;
        if y + height(side, text_h) > r.bottom() {
            y = r.y + (r.height - height(side, text_h)).max(0.0) / 2.0;
        }
        canvas.save();
        canvas.clip_rect(r);
        if side > 0.0 {
            let ring = side * 24.0 / 64.0;
            canvas.fill_ellipse(RectF::new(r.x + (r.width - side - ring) / 2.0, y, side + ring, side + ring), &Brush::Solid(ctx.theme.color("surface_2")));
            ctx.draw_icon(canvas, &self.icon, RectF::new(r.x + (r.width - side) / 2.0, y + ring / 2.0, side, side), muted);
            y += side + 36.0;
        }
        canvas.draw_text(&self.title, RectF::new(r.x, y, r.width, title_h), &t);
        y += title_h + 4.0;
        if text_h > 0.0 {
            canvas.draw_text(&self.text, RectF::new(r.x + 16.0, y, text_w, text_h), &b);
        }
        y += text_h + 8.0;
        canvas.restore();
        if !self.action.is_empty() {
            let mut a = ctx.text_style();
            a.h_align = TextAlign::Center;
            a.color = ctx.theme.color("on_primary");
            a.trimming = aylis_core::Trimming::Character;
            let w = (canvas.measure_text(&self.action, &a).width + 32.0).min(r.width - 8.0).max(0.0);
            let ar = RectF::new(r.x + (r.width - w) / 2.0, y.min(r.bottom() - 36.0).max(r.y), w, 36.0);
            canvas.fill_rect(ar, 18.0, &Brush::Solid(accent(ctx)));
            canvas.draw_text(&self.action, ar, &a);
            if ctx.state.focused {
                canvas.stroke_rect(ar.inflate(3.0), 21.0, &Stroke::new(accent(ctx), 2.0));
            }
            self.action_rect.set(ar);
        }
    }
}

// ===========================================================================
// Pagination
// ===========================================================================

/// Paginação (o `v-pagination`): `page` de 1 a `length`, com no máximo `total_visible`
/// botões (o resto vira "…"; abaixo de 5, valem 5: a primeira, a última, a atual e as duas
/// reticências). `on_change` com a página nova. ←/→ andam uma página, Home/End vão à primeira e à
/// última.
pub struct Pagination {
    pub base: ControlBase,
    /// A página atual, de 1 a `length`.
    pub page: i64,
    /// Quantas páginas há.
    pub length: i64,
    /// Quantos botões de página aparecem no máximo (no mínimo 5); o resto vira "…".
    pub total_visible: u32,
    /// Destaca o botão sob o mouse. Desligado (o padrão), só o cursor muda.
    pub hover_highlight: bool,
    buttons: RefCell<Vec<(RectF, i64)>>,
    /// A página do botão apertado: vale se soltar nele.
    pressed: Option<i64>,
    /// Onde está o mouse (com `hover_highlight`).
    mouse: Option<PointF>,
}

impl Default for Pagination {
    fn default() -> Self {
        let mut base = ControlBase::new(360.0, 36.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        Self { base, page: 1, length: 10, total_visible: 7, hover_highlight: false, buttons: RefCell::new(Vec::new()), pressed: None, mouse: None }
    }
}

impl Pagination {
    /// A página lida e pintada: de 1 a `length` (o código pode ter gravado fora).
    fn current_page(&self) -> i64 {
        self.page.clamp(1, self.length.max(1))
    }

    /// Os números mostrados (0 = "…").
    pub fn visible_pages(&self) -> Vec<i64> {
        let (n, p) = (self.length.max(1), self.page.clamp(1, self.length.max(1)));
        let max = self.total_visible.max(5) as i64;
        if n <= max {
            return (1..=n).collect();
        }
        if p <= max - 3 {
            // Perto do começo: 1 2 3 4 5 … 20
            let mut out: Vec<i64> = (1..=max - 2).collect();
            out.extend([0, n]);
            out
        } else if p >= n - (max - 4) {
            // Perto do fim: 1 … 16 17 18 19 20
            let mut out = vec![1, 0];
            out.extend(n - (max - 3)..=n);
            out
        } else {
            // No meio: 1 … 5 6 7 … 20
            let side = (max - 5) / 2;
            let mut out = vec![1, 0];
            out.extend(p - side..=p + side);
            out.extend([0, n]);
            out
        }
    }

    /// O botão em `at` (a posição nos `buttons`).
    fn button_at(&self, at: Option<PointF>) -> Option<usize> {
        at.and_then(|p| self.buttons.borrow().iter().position(|(r, _)| r.contains(p)))
    }

    fn go(&mut self, ctx: &mut EventCtx<'_>, page: i64) {
        let page = page.clamp(1, self.length.max(1));
        if page != self.page {
            self.page = page;
            ctx.fire("on_change", EventArgs::Value(page.into()));
            ctx.repaint();
        }
    }
}

impl Component for Pagination {
    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    leaf_control!("Pagination");

    properties! {
        page: i64 [min(1.0), read(current_page)] => "Data",
        length: i64 [min(0.0), max(1e9)] => "Data",
        total_visible: u32 [min(1.0), max(100.0)] => "Appearance",
        hover_highlight: bool => "Appearance";
        events: on_change: i64
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let before = self.button_at(self.mouse);
        self.mouse = self.hover_highlight.then_some(event.position);
        if self.button_at(self.mouse) != before {
            ctx.repaint();
        }
    }

    fn pointer_leave(&mut self, ctx: &mut EventCtx<'_>) {
        if self.mouse.take().is_some() {
            ctx.repaint();
        }
    }

    fn pointer_down(&mut self, _ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        self.pressed = self.buttons.borrow().iter().find(|(r, _)| r.contains(event.position)).map(|(_, p)| *p);
    }

    // Vai para a página do botão apertado e solto nele.
    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let hit = self.buttons.borrow().iter().find(|(r, _)| r.contains(event.position)).map(|(_, p)| *p);
        if let Some(p) = hit.filter(|p| self.pressed.take() == Some(*p)) {
            self.go(ctx, p);
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let to = match event.key {
            Key::Left => self.current_page() - 1,
            Key::Right => self.current_page() + 1,
            Key::Home => 1,
            Key::End => self.length,
            _ => return,
        };
        self.go(ctx, to);
        ctx.set_handled();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let pages = self.visible_pages();
        let gap = 4.0;
        let fit = (ctx.rect.width + gap) / (pages.len() as f32 + 2.0) - gap;
        let h = ctx.rect.height.min(40.0).min(fit).max(16.0);
        let mut buttons = Vec::new();
        let total = (pages.len() as f32 + 2.0) * (h + gap) - gap;
        let mut x = ((ctx.rect.width - total) / 2.0).max(0.0);
        let y = (ctx.rect.height - h) / 2.0;
        let color = accent(ctx);
        let mut t = ctx.text_style();
        t.h_align = TextAlign::Center;
        let muted = ctx.theme.color("text_muted");
        let mut button = |canvas: &mut dyn Canvas, x: f32, label: &str, icon: &str, target: Option<i64>, current: bool| {
            let r = RectF::new(x, y, h, h);
            if current {
                canvas.fill_rect(r, h / 2.0, &Brush::Solid(color));
            } else if self.hover_highlight && target.is_some() && self.mouse.is_some_and(|p| r.contains(p)) {
                canvas.fill_rect(r, h / 2.0, &Brush::Solid(ctx.theme.color("text").with_opacity(0.08)));
            }
            let fg = if current { ctx.theme.color("on_primary") } else if target.is_none() { muted } else { ctx.theme.color("text") };
            if icon.is_empty() {
                let mut tt = t.clone();
                tt.color = fg;
                canvas.draw_text(label, r, &tt);
            } else {
                ctx.draw_icon(canvas, icon, r.inflate(-h * 0.25), fg);
            }
            if let Some(p) = target {
                buttons.push((r, p));
            }
        };
        let prev = (self.current_page() > 1).then_some(self.current_page() - 1);
        button(canvas, x, "", "chevron-left", prev, false);
        x += h + gap;
        for p in &pages {
            if *p == 0 {
                button(canvas, x, "…", "", None, false);
            } else {
                button(canvas, x, &p.to_string(), "", Some(*p), *p == self.current_page());
            }
            x += h + gap;
        }
        let next = (self.current_page() < self.length).then_some(self.current_page() + 1);
        button(canvas, x, "", "chevron-right", next, false);
        *self.buttons.borrow_mut() = buttons;
    }
}

// ===========================================================================
// Stepper
// ===========================================================================

/// Etapas de um processo (o `v-stepper`): `items` com os nomes, `step` a atual (0 é a
/// primeira); as anteriores ficam com ✓. Horizontal ou `vertical`. Clicar numa etapa já
/// feita volta para ela (`on_change`); com `linear` desligado, qualquer etapa pode ser escolhida.
/// Teclado: as setas escolhem a etapa e Enter ou Espaço vão até ela.
pub struct Stepper {
    pub base: ControlBase,
    /// Os nomes das etapas.
    pub items: Vec<String>,
    /// A etapa atual (0 é a primeira); as anteriores aparecem com ✓.
    pub step: i64,
    /// As etapas uma embaixo da outra; desligado, lado a lado.
    pub vertical: bool,
    /// Só volta para as etapas feitas (o padrão); desligado, o clique vai a qualquer uma.
    pub linear: bool,
    hits: RefCell<Vec<RectF>>,
    /// A etapa escolhida pelo teclado.
    focus: usize,
    /// A etapa apertada: vai até ela se soltar nela.
    pressed: Option<usize>,
}

impl Default for Stepper {
    fn default() -> Self {
        let mut base = ControlBase::new(480.0, 64.0);
        base.set_cursor(CursorShape::Pointer).set_can_focus(true);
        Self {
            base,
            items: aylis_core::texts(["Dados", "Endereço", "Pagamento", "Confirmação"]),
            step: 1,
            vertical: false,
            linear: true,
            hits: RefCell::new(Vec::new()),
            focus: 0,
            pressed: None,
        }
    }
}

impl Stepper {
    /// O passo lido e pintado: de 0 a todos feitos (o código pode ter gravado fora).
    fn current_step(&self) -> i64 {
        self.step.clamp(0, split(&self.items).len() as i64)
    }

    pub fn next(&mut self) {
        self.step = (self.current_step() + 1).min(split(&self.items).len() as i64);
    }

    pub fn back(&mut self) {
        self.step = (self.current_step() - 1).max(0);
    }

    /// A etapa `i` pode ser escolhida pelo usuário (com `linear`, só as feitas).
    fn can_go(&self, i: usize) -> bool {
        (i as i64) != self.current_step() && (i < split(&self.items).len()) && (!self.linear || (i as i64) < self.current_step())
    }

    fn go(&mut self, ctx: &mut EventCtx<'_>, i: usize) {
        if self.can_go(i) {
            self.step = i as i64;
            self.focus = i;
            ctx.fire("on_change", EventArgs::Value((i as i64).into()));
            ctx.repaint();
        }
    }

    fn hit(&self, p: PointF) -> Option<usize> {
        self.hits.borrow().iter().position(|r| r.contains(p))
    }
}

/// As etapas para o leitor de tela, com a atual selecionada; as que não dá para escolher ficam
/// desligadas.
impl aylis_core::AccessibleItems for Stepper {
    fn access_items(&self, _ui: &Ui, _id: aylis_core::ComponentId) -> Vec<AccessItem> {
        let hits = self.hits.borrow();
        let current = self.current_step();
        self.items
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let now = i as i64 == current;
                let item = AccessItem::new(ItemRole::Tab, name.clone()).selected(now).disabled(!now && !self.can_go(i));
                match hits.get(i) {
                    Some(r) => item.rect(*r),
                    None => item,
                }
            })
            .collect()
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: ItemAction) -> bool {
        let can = self.can_go(index);
        self.go(ctx, index);
        can
    }
}

impl Component for Stepper {
    leaf_control!("Stepper");

    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    properties! {
        items: Vec<String> => "Data",
        step: i64 [min(0.0), read(current_step)] => "Data",
        vertical: bool => "Appearance",
        linear: bool => "Behavior";
        events: on_change: i64
    }

    fn pointer_down(&mut self, _ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        self.pressed = if event.button == aylis_core::PointerButton::Primary { self.hit(event.position) } else { None };
    }

    // Vai à etapa apertada e solta nela.
    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if let Some(i) = self.pressed.take().filter(|i| self.hit(event.position) == Some(*i)) {
            self.go(ctx, i);
        }
    }

    fn pointer_cancel(&mut self, _ctx: &mut EventCtx<'_>) {
        self.pressed = None;
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let n = split(&self.items).len();
        if n == 0 {
            return;
        }
        self.focus = self.focus.min(n - 1);
        let (back, forward) = if self.vertical { (Key::Up, Key::Down) } else { (Key::Left, Key::Right) };
        match event.key {
            k if k == back => self.focus = self.focus.saturating_sub(1),
            k if k == forward => self.focus = (self.focus + 1).min(n - 1),
            Key::Home => self.focus = 0,
            Key::End => self.focus = n - 1,
            Key::Enter | Key::Space => {
                let i = self.focus;
                self.go(ctx, i);
            }
            _ => return,
        }
        ctx.repaint();
        ctx.set_handled();
    }

    // O foco chega na etapa atual.
    fn focus_enter(&mut self, ctx: &mut EventCtx<'_>) {
        self.focus = self.current_step().clamp(0, split(&self.items).len().saturating_sub(1) as i64) as usize;
        ctx.repaint();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let items = split(&self.items);
        if items.is_empty() {
            return;
        }
        let color = accent(ctx);
        let muted = ctx.theme.color("text_muted");
        let border = ctx.theme.color("border");
        let d = 28.0;
        let n = items.len();
        let mut hits = Vec::new();
        let mut t = ctx.text_style();
        let circle = |canvas: &mut dyn Canvas, c: PointF, i: usize| {
            let r = RectF::new(c.x - d / 2.0, c.y - d / 2.0, d, d);
            if ctx.state.focused && i == self.focus {
                canvas.stroke_ellipse(r.inflate(3.0), &Stroke::new(color, 2.0));
            }
            let done = (i as i64) < self.current_step();
            let current = i as i64 == self.current_step();
            let fill = if done || current { color } else { ctx.theme.color("surface_2") };
            canvas.fill_ellipse(r, &Brush::Solid(fill));
            let fg = if done || current { ctx.theme.color("on_primary") } else { muted };
            if done {
                ctx.draw_icon(canvas, "check", r.inflate(-6.0), fg);
            } else {
                let mut tt = ctx.text_style();
                tt.h_align = TextAlign::Center;
                tt.color = fg;
                tt.font.weight = FontWeight::SemiBold;
                canvas.draw_text(&(i + 1).to_string(), r, &tt);
            }
        };
        if self.vertical {
            let gap = (ctx.rect.height / n as f32).max(d + 8.0);
            for (i, item) in items.iter().enumerate() {
                let c = PointF::new(d / 2.0 + 2.0, i as f32 * gap + d / 2.0);
                if i + 1 < n {
                    canvas.draw_line(PointF::new(c.x, c.y + d / 2.0 + 4.0), PointF::new(c.x, c.y + gap - d / 2.0 - 4.0), &Stroke::new(border, 1.0));
                }
                circle(canvas, c, i);
                t.color = if i as i64 > self.current_step() { muted } else { ctx.theme.color("text") };
                t.font.weight = if i as i64 == self.current_step() { FontWeight::SemiBold } else { FontWeight::Normal };
                let tr = RectF::new(d + 12.0, c.y - d / 2.0, ctx.rect.width - d - 12.0, d);
                canvas.draw_text(item, tr, &t);
                hits.push(RectF::new(0.0, c.y - d / 2.0, ctx.rect.width, d));
            }
        } else {
            let w = ctx.rect.width / n as f32;
            let cy = d / 2.0 + 4.0;
            for (i, item) in items.iter().enumerate() {
                let c = PointF::new(w * (i as f32 + 0.5), cy);
                if i + 1 < n {
                    let line = if (i as i64) < self.current_step() { color } else { border };
                    canvas.draw_line(PointF::new(c.x + d / 2.0 + 6.0, cy), PointF::new(c.x + w - d / 2.0 - 6.0, cy), &Stroke::new(line, if (i as i64) < self.current_step() { 2.0 } else { 1.0 }));
                }
                circle(canvas, c, i);
                t.h_align = TextAlign::Center;
                t.color = if i as i64 > self.current_step() { muted } else { ctx.theme.color("text") };
                t.font.weight = if i as i64 == self.current_step() { FontWeight::SemiBold } else { FontWeight::Normal };
                canvas.draw_text(item, RectF::new(c.x - w / 2.0, cy + d / 2.0 + 4.0, w, 20.0), &t);
                hits.push(RectF::new(c.x - w / 2.0, 0.0, w, ctx.rect.height));
            }
        }
        *self.hits.borrow_mut() = hits;
    }
}

// ===========================================================================
// Timeline
// ===========================================================================

/// Linha do tempo (o `v-timeline`): `items` é a lista de registros [`TIMELINE_ITEM`]
/// (`[{"title": "Pedido entregue", "when": "hoje, 14:20", "text": "Recebido por Ana"}]`; o
/// `when` e o `text` são opcionais). Pontos na cor da variante; o primeiro em destaque.
pub struct Timeline {
    pub base: ControlBase,
    /// Os eventos, em JSON: `[{"title": "Pedido entregue", "when": "hoje, 14:20", "text": "..."}]`.
    pub items: String,
    /// A altura de cada evento na linha, em pontos.
    pub item_height: f32,
    /// Com mais eventos que a altura, a linha do tempo rola (a roda, o dedo e, com o foco, as
    /// setas, PageUp, PageDown, Home e End). Desligado, os que passam ficam fora da vista.
    pub scrollable: bool,
    scroll: f32,
    /// Os eventos lidos do `items` (refeitos só quando ele muda).
    list: Vec<TimelineRecord>,
}

/// Um evento do `Timeline` no JSON do `items`.
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct TimelineRecord {
    title: String,
    /// Quando, como texto livre para mostrar (`hoje, 14:20`).
    when: String,
    text: String,
}

impl Default for Timeline {
    fn default() -> Self {
        let mut base = ControlBase::new(320.0, 240.0);
        base.set_hit_test(false);
        let mut t = Self {
            base,
            items: r#"[{"title":"Pedido entregue","when":"hoje, 14:20","text":"Recebido por Ana"},{"title":"Saiu para entrega","when":"hoje, 08:05"},{"title":"Pedido enviado","when":"ontem, 17:40","text":"Transportadora XPTO"},{"title":"Pagamento aprovado","when":"ontem, 10:12"}]"#.into(),
            item_height: 60.0,
            scrollable: false,
            scroll: 0.0,
            list: Vec::new(),
        };
        t.sync("items");
        t
    }
}

impl Timeline {
    fn sync(&mut self, name: &str) {
        if name == "items" {
            self.list = crate::records::parse_list(&self.items);
        }
        // Só a que rola recebe o mouse e o teclado: a outra deixa passar o clique.
        if name == "scrollable" {
            self.base.set_hit_test(self.scrollable);
            self.base.set_can_focus(self.scrollable);
            self.scroll = 0.0;
        }
        self.scroll = self.scroll.min(self.max_scroll());
    }

    fn row(&self) -> f32 {
        self.item_height.max(24.0)
    }

    /// O quanto rola: a altura dos eventos que não aparece (com a folga do ponto do primeiro).
    fn max_scroll(&self) -> f32 {
        let height = self.base.bounds().height - 2.0 * TIMELINE_PAD;
        if self.scrollable { (self.list.len() as f32 * self.row() - height).max(0.0) } else { 0.0 }
    }

    fn scroll_to(&mut self, ctx: &mut EventCtx<'_>, y: f32) -> bool {
        let y = y.clamp(0.0, self.max_scroll());
        let moved = (y - self.scroll).abs() > 0.5;
        if moved {
            self.scroll = y;
            ctx.repaint();
        }
        moved
    }
}

/// A folga em cima e embaixo da que rola (o halo do primeiro ponto não é cortado).
const TIMELINE_PAD: f32 = 4.0;

/// Um evento do `Timeline`: o título, quando (texto livre, `hoje, 14:20`) e o texto embaixo.
pub const TIMELINE_ITEM: aylis_core::RecordInfo = aylis_core::RecordInfo { name: "TimelineItem", fields: &[("title", aylis_core::PropKind::String), ("when", aylis_core::PropKind::String), ("text", aylis_core::PropKind::String)] };

impl Component for Timeline {
    leaf_control!("Timeline");

    // À mão (não pelo `properties!`): o `items` que não é uma lista em JSON é recusado (antes,
    // a linha do tempo ficava vazia sem aviso). O núcleo só recusa o JSON que começa e não fecha.
    fn props(&self) -> &'static [aylis_core::PropInfo] {
        use aylis_core::{PropInfo, PropKind};
        const PROPS: &[PropInfo] = &[
            PropInfo::new("items", PropKind::RecordList(&TIMELINE_ITEM), "Data").rust_type("String"),
            PropInfo::new("item_height", PropKind::Float, "Appearance").rust_type("f32"),
            PropInfo::new("scrollable", PropKind::Bool, "Behavior").rust_type("bool"),
        ];
        PROPS
    }

    fn resized(&mut self, _ctx: &mut EventCtx<'_>) {
        self.scroll = self.scroll.min(self.max_scroll());
    }

    // O dedo arrastando também chega por aqui. Nas pontas, o de fora rola.
    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &aylis_core::WheelEvent) {
        if self.scroll_to(ctx, self.scroll - event.delta.y) {
            ctx.set_handled();
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let page = (self.base.bounds().height - self.row()).max(self.row());
        let to = match event.key {
            Key::Up => self.scroll - self.row(),
            Key::Down => self.scroll + self.row(),
            Key::PageUp => self.scroll - page,
            Key::PageDown => self.scroll + page,
            Key::Home => 0.0,
            Key::End => self.max_scroll(),
            _ => return,
        };
        if self.max_scroll() > 0.0 {
            self.scroll_to(ctx, to);
            ctx.set_handled();
        }
    }

    fn get_prop(&self, name: &str) -> Option<aylis_core::PropValue> {
        use aylis_core::prop::PropType;
        Some(match name {
            "items" => self.items.to_value(),
            "item_height" => self.item_height.to_value(),
            "scrollable" => self.scrollable.to_value(),
            _ => return None,
        })
    }

    fn set_prop(&mut self, name: &str, value: aylis_core::PropValue) -> aylis_core::Result<()> {
        use aylis_core::prop::PropType;
        match name {
            "items" => {
                let text = String::from_value(value)?;
                if !text.trim().is_empty() && serde_json::from_str::<Vec<TimelineRecord>>(&text).is_err() {
                    let message = "a lista de eventos em JSON ([{\"title\": ...}]) é inválida".to_string();
                    return Err(aylis_core::Error::InvalidValue { property: name.to_string(), message });
                }
                self.items = text;
            }
            "item_height" => self.item_height = f32::from_value(value)?,
            "scrollable" => self.scrollable = bool::from_value(value)?,
            _ => return Err(aylis_core::Error::UnknownProperty(name.into())),
        }
        self.sync(name);
        Ok(())
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let items = &self.list;
        let color = accent(ctx);
        let border = ctx.theme.color("border");
        let x = 10.0;
        let h = self.row();
        let pad = if self.scrollable { TIMELINE_PAD } else { 0.0 };
        if self.scrollable {
            canvas.save();
            canvas.clip_rect(ctx.rect);
        }
        // O lugar da barra que rola.
        let bar = if self.max_scroll() > 0.0 { 10.0 } else { 0.0 };
        for (i, item) in items.iter().enumerate() {
            let (title, when, text) = (item.title.as_str(), item.when.as_str(), item.text.as_str());
            let y = pad + i as f32 * h - self.scroll;
            if self.scrollable && (y + h < 0.0 || y > ctx.rect.height) {
                continue;
            }
            if i + 1 < items.len() {
                canvas.draw_line(PointF::new(x, y + 16.0), PointF::new(x, y + h + 2.0), &Stroke::new(border, 2.0));
            }
            let dot = RectF::new(x - 6.0, y + 2.0, 12.0, 12.0);
            if i == 0 {
                canvas.fill_ellipse(dot.inflate(3.0), &Brush::Solid(color.with_opacity(0.2)));
                canvas.fill_ellipse(dot, &Brush::Solid(color));
            } else {
                canvas.fill_ellipse(dot, &Brush::Solid(ctx.theme.color("surface")));
                canvas.stroke_ellipse(dot, &Stroke::new(color, 2.0));
            }
            let mut t = ctx.text_style();
            t.font.weight = FontWeight::SemiBold;
            t.trimming = aylis_core::Trimming::Character;
            let tx = x + 18.0;
            let tw = (ctx.rect.width - tx - bar).max(0.0);
            // A data à direita; o título termina antes dela ("…"), sem encavalar.
            let mut title_w = tw;
            if !when.is_empty() {
                let mut m = ctx.text_style();
                m.color = ctx.theme.color("text_muted");
                m.font.size = (m.font.size * 0.85).round();
                m.h_align = TextAlign::Trailing;
                let when_w = (canvas.measure_text(when, &m).width + 1.0).min(tw);
                canvas.draw_text(when, RectF::new(tx + tw - when_w, y - 2.0, when_w, 20.0), &m);
                title_w = (tw - when_w - 8.0).max(0.0);
            }
            canvas.draw_text(title, RectF::new(tx, y - 2.0, title_w, 20.0), &t);
            if !text.is_empty() {
                let mut b = ctx.text_style();
                b.color = ctx.theme.color("text_muted");
                b.trimming = aylis_core::Trimming::Character;
                canvas.draw_text(text, RectF::new(tx, y + 18.0, tw, 20.0), &b);
            }
        }
        if self.scrollable {
            let max = self.max_scroll();
            if max > 0.0 {
                let track = ctx.rect.height;
                let thumb = (track * track / (track + max)).max(24.0).min(track);
                let at = RectF::new(ctx.rect.right() - 6.0, (track - thumb) * self.scroll / max, 4.0, thumb);
                canvas.fill_rect(at, 2.0, &Brush::Solid(ctx.theme.color("text_muted").with_opacity(0.45)));
            }
            if ctx.state.focused {
                canvas.stroke_rect(ctx.rect.inflate(-1.0), 4.0, &Stroke::new(ctx.theme.color("focus_ring"), 2.0));
            }
            canvas.restore();
        }
    }
}


// ===========================================================================
// ActionSheet
// ===========================================================================

type PickAction = Box<dyn FnOnce(&mut Ui, Option<usize>)>;

/// A lista de ações por cima do form (o "action sheet" do iOS, a "bottom sheet" de
/// ações do Material). Feita por [`action_sheet`].
pub struct ActionSheet {
    pub base: ControlBase,
    pub title: String,
    pub actions: Vec<String>,
    /// Ação destrutiva (em vermelho), se houver.
    pub destructive: Option<usize>,
    pub cancel: String,
    rects: RefCell<Vec<(RectF, Option<usize>)>>,
    on_pick: Option<PickAction>,
}

impl ActionSheet {
    fn finish(&mut self, ctx: &mut EventCtx<'_>, choice: Option<usize>) {
        if let Some(pick) = self.on_pick.take() {
            pick(ctx.ui, choice);
        }
        let id = ctx.id;
        ctx.ui.poster().post(move |ui| {
            ui.free(id);
        });
    }
}

impl Component for ActionSheet {
    leaf_control!("ActionSheet");

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let hit = self.rects.borrow().iter().find(|(r, _)| r.contains(event.position)).map(|(_, c)| *c);
        match hit {
            Some(choice) => self.finish(ctx, choice),
            // Fora das ações: cancela.
            None => self.finish(ctx, None),
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if event.key == Key::Escape {
            self.finish(ctx, None);
            ctx.set_handled();
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let theme = ctx.theme;
        canvas.fill_rect(r, 0.0, &Brush::Solid(Color::BLACK.with_opacity(0.32)));
        let mut rects = Vec::new();
        let ios = ctx.look().is_ios();
        let glass = ctx.look() == aylis_core::Look::Ios26;
        let row = if ios { 56.0 } else { 52.0 };
        let danger = theme.color("danger");
        if ios {
            let w = (r.width - 16.0).min(420.0);
            let x = r.x + (r.width - w) / 2.0;
            let head = if self.title.is_empty() { 0.0 } else { 44.0 };
            let group_h = head + row * self.actions.len() as f32;
            let cancel_h = if self.cancel.is_empty() { 0.0 } else { row };
            let bottom = r.bottom() - 10.0;
            let group = RectF::new(x, bottom - cancel_h - (if cancel_h > 0.0 { 8.0 } else { 0.0 }) - group_h, w, group_h);
            let radius = if glass { 26.0 } else { 14.0 };
            let card = |canvas: &mut dyn Canvas, rect: RectF| {
                if glass {
                    crate::platform::paint_glass(canvas, ctx, rect, radius, None);
                } else {
                    canvas.fill_rect(rect, radius, &Brush::Solid(theme.color("surface").with_opacity(0.96)));
                }
            };
            card(canvas, group);
            let mut t = ctx.text_style();
            t.h_align = TextAlign::Center;
            if head > 0.0 {
                let mut h = t.clone();
                h.font.size = 13.0;
                h.color = theme.color("text_muted");
                canvas.draw_text(&self.title, RectF::new(group.x, group.y, w, head), &h);
            }
            for (i, a) in self.actions.iter().enumerate() {
                let rr = RectF::new(group.x, group.y + head + i as f32 * row, w, row);
                if i > 0 || head > 0.0 {
                    canvas.draw_line(PointF::new(rr.x, rr.y), PointF::new(rr.right(), rr.y), &Stroke::new(theme.color("border"), 0.5));
                }
                t.font.size = 20.0;
                t.color = if self.destructive == Some(i) { danger } else { theme.color("primary") };
                canvas.draw_text(a, rr, &t);
                rects.push((rr, Some(i)));
            }
            if cancel_h > 0.0 {
                let c = RectF::new(x, bottom - cancel_h, w, cancel_h);
                card(canvas, c);
                t.font.weight = FontWeight::SemiBold;
                t.color = theme.color("primary");
                canvas.draw_text(&self.cancel, c, &t);
                rects.push((c, None));
            }
        } else {
            // Material: folha no rodapé com a lista.
            let head = if self.title.is_empty() { 20.0 } else { 56.0 };
            let h = head + row * self.actions.len() as f32 + 16.0;
            let sheet = RectF::new(r.x, r.bottom() - h, r.width, h);
            canvas.save();
            canvas.clip_rect(sheet);
            canvas.fill_rect(RectF::new(sheet.x, sheet.y, sheet.width, sheet.height + 28.0), 28.0, &Brush::Solid(theme.color("surface")));
            canvas.restore();
            canvas.fill_rect(RectF::new(sheet.x + (sheet.width - 32.0) / 2.0, sheet.y + 10.0, 32.0, 4.0), 2.0, &Brush::Solid(theme.color("text_muted").with_opacity(0.4)));
            let mut t = ctx.text_style();
            if !self.title.is_empty() {
                t.color = theme.color("text_muted");
                canvas.draw_text(&self.title, RectF::new(sheet.x + 24.0, sheet.y + 22.0, sheet.width - 48.0, 28.0), &t);
            }
            for (i, a) in self.actions.iter().enumerate() {
                let rr = RectF::new(sheet.x, sheet.y + head + i as f32 * row, sheet.width, row);
                t.color = if self.destructive == Some(i) { danger } else { theme.color("text") };
                canvas.draw_text(a, RectF::new(rr.x + 24.0, rr.y, rr.width - 48.0, rr.height), &t);
                rects.push((rr, Some(i)));
            }
        }
        *self.rects.borrow_mut() = rects;
    }
}

/// Mostra as ações por cima do form da frente (iOS: cartões no rodapé com o Cancelar à
/// parte; Material: folha com a lista). `on_pick` recebe o índice da ação ou `None`
/// (cancelou, tocou fora ou Esc). `destructive` pinta uma ação de vermelho ("Apagar").
pub fn action_sheet(
    ui: &mut Ui,
    title: &str,
    actions: &[&str],
    destructive: Option<usize>,
    cancel: &str,
    on_pick: impl FnOnce(&mut Ui, Option<usize>) + 'static,
) -> Option<aylis_core::ComponentId> {
    let form = ui.open_forms().last().copied().or_else(|| ui.roots().first().copied())?;
    let mut base = ControlBase::new(10.0, 10.0);
    base.set_align(aylis_core::Align::Contents).set_can_focus(true);
    let sheet = ActionSheet {
        base,
        title: title.into(),
        actions: actions.iter().map(|a| a.to_string()).collect(),
        destructive,
        cancel: cancel.into(),
        rects: RefCell::new(Vec::new()),
        on_pick: Some(Box::new(on_pick)),
    };
    let id = ui.add(sheet, form);
    ui.set_focus(id);
    Some(id)
}


// Os botões para leitores de tela e automação: a página anterior, cada número (o atual
// escolhido) e a próxima; clicar vai para a página.
impl aylis_core::AccessibleItems for Pagination {
    fn access_items(&self, _: &Ui, _: aylis_core::ComponentId) -> Vec<aylis_core::automation::AccessItem> {
        use aylis_core::automation::{AccessItem, ItemRole};
        use aylis_core::messages::t;
        // A mesma conta da pintura.
        let b = self.base.bounds();
        let pages = self.visible_pages();
        let gap = 4.0;
        let fit = (b.width + gap) / (pages.len() as f32 + 2.0) - gap;
        let h = b.height.min(40.0).min(fit).max(16.0);
        let total = (pages.len() as f32 + 2.0) * (h + gap) - gap;
        let x0 = ((b.width - total) / 2.0).max(0.0);
        let at = |i: usize| RectF::new(x0 + i as f32 * (h + gap), (b.height - h) / 2.0, h, h);
        let current = self.current_page();
        let mut out = vec![AccessItem::new(ItemRole::Button, t("Página anterior")).disabled(current <= 1).rect(at(0))];
        for (i, p) in pages.iter().enumerate().filter(|(_, p)| **p != 0) {
            out.push(AccessItem::new(ItemRole::Button, p.to_string()).selected(*p == current).rect(at(i + 1)));
        }
        out.push(AccessItem::new(ItemRole::Button, t("Próxima página")).disabled(current >= self.length).rect(at(pages.len() + 1)));
        out
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: aylis_core::automation::ItemAction) -> bool {
        let current = self.current_page();
        let mut targets = vec![current - 1];
        targets.extend(self.visible_pages().into_iter().filter(|p| *p != 0));
        targets.push(current + 1);
        match targets.get(index) {
            Some(&p) if (1..=self.length.max(1)).contains(&p) => {
                self.go(ctx, p);
                true
            }
            _ => false,
        }
    }
}
