//! [`DataNavigator`]: botões de navegação e edição de um dataset.

use std::any::Any;

use aylis_core::automation::{AccessItem, ItemAction, ItemRole};
use aylis_core::messages::t;
use aylis_core::{
    Brush, Canvas, Color, Component, ComponentId, ControlBase, CursorShape, EventArgs, EventCtx, Key, KeyEvent, PaintCtx,
    PointF, PointerEvent, PropEnum, RectF, Stroke, Ui, properties,
};
use aylis_data::{DataEvent, DataMessage, DataSource, data_set, view};

/// Botões do navegador, na ordem em que aparecem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavButton {
    First,
    Prior,
    Next,
    Last,
    Insert,
    Delete,
    Edit,
    Post,
    Cancel,
    /// Atualizar: só aparece quando o `visible_buttons` o pede.
    Refresh,
}

/// Os botões que o navegador mostra (`visible_buttons`).
pub type NavButtons = aylis_core::providers::EnumSet<NavButton>;

impl PropEnum for NavButton {
    const NAMES: &'static [&'static str] = &["first", "prior", "next", "last", "insert", "delete", "edit", "post", "cancel", "refresh"];

    fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    fn index(self) -> usize {
        self as usize
    }
}

impl NavButton {
    pub const ALL: [NavButton; 10] = [
        NavButton::First,
        NavButton::Prior,
        NavButton::Next,
        NavButton::Last,
        NavButton::Insert,
        NavButton::Delete,
        NavButton::Edit,
        NavButton::Post,
        NavButton::Cancel,
        NavButton::Refresh,
    ];

    /// O nome do botão no `before_action` (`"first"`, `"post"`...).
    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }

    /// O grupo do botão (um traço separa os grupos): andar, mudar, gravar e atualizar.
    fn group(self) -> u8 {
        match self {
            NavButton::First | NavButton::Prior | NavButton::Next | NavButton::Last => 0,
            NavButton::Insert | NavButton::Delete | NavButton::Edit => 1,
            NavButton::Post | NavButton::Cancel => 2,
            NavButton::Refresh => 3,
        }
    }

    /// O texto do botão para o leitor de tela e a automação, na língua do app.
    pub fn caption(self) -> String {
        t(match self {
            NavButton::First => "Primeiro",
            NavButton::Prior => "Anterior",
            NavButton::Next => "Próximo",
            NavButton::Last => "Último",
            NavButton::Insert => "Incluir",
            NavButton::Delete => "Excluir",
            NavButton::Edit => "Editar",
            NavButton::Post => "Gravar",
            NavButton::Cancel => "Cancelar",
            NavButton::Refresh => "Atualizar",
        })
    }
}

/// Situação do dataset, guardada para a pintura (que não acessa o `Ui`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct NavState {
    active: bool,
    empty: bool,
    at_first: bool,
    at_last: bool,
    editing: bool,
    /// A gravação espera o backend: nada se mexe até a resposta.
    waiting: bool,
    read_only: bool,
}

/// Navegador: primeiro, anterior, próximo, último, incluir,
/// excluir, editar, gravar e cancelar. Os botões se habilitam conforme o estado do
/// dataset. Erros (por exemplo um campo obrigatório no `post`) disparam `on_error`.
/// Como o `TDBNavigator`, nasce sem o foco: clicar num botão deixa o foco no campo que está
/// sendo editado. Com `can_focus` e `tab_stop` ligados, o Tab chega nele, as setas escolhem o
/// botão e Enter ou Espaço o aciona.
pub struct DataNavigator {
    pub base: ControlBase,
    /// O `DataSource` do dataset que os botões movem e editam.
    pub data_source: Option<ComponentId>,
    /// O "Excluir" pergunta antes (ligado por padrão). O [`press`](Self::press)
    /// chamado por código não pergunta.
    pub confirm_delete: bool,
    /// Os botões que aparecem, sempre na ordem de sempre; vazio (o padrão): todos, menos o
    /// `refresh`. O `refresh` (atualizar) dispara o `on_refresh`, em que o app busca os dados de
    /// novo; ele fica desligado durante uma edição.
    pub visible_buttons: NavButtons,
    /// Mostra o nome do botão que está embaixo do mouse ("Primeiro", "Gravar"), na língua do
    /// app, no lugar da `hint` do navegador.
    pub hints: bool,
    state: NavState,
    hovered: Option<usize>,
    pressed: Option<usize>,
    /// O botão escolhido pelo teclado.
    focused: usize,
    /// A `hint` do app, enquanto a do botão está no lugar dela.
    own_hint: Option<String>,
}

impl Default for DataNavigator {
    fn default() -> Self {
        let mut base = ControlBase::new(9.0 * 34.0, 32.0);
        base.set_cursor(CursorShape::Pointer);
        Self { base, data_source: None, confirm_delete: true, visible_buttons: NavButtons::default(), hints: false, state: NavState::default(), hovered: None, pressed: None, focused: 0, own_hint: None }
    }
}

impl DataNavigator {
    pub fn new(data_source: ComponentId) -> Self {
        Self { data_source: Some(data_source), ..Default::default() }
    }

    /// Os botões que aparecem, na ordem.
    pub fn buttons(&self) -> Vec<NavButton> {
        let all = self.visible_buttons.is_empty();
        NavButton::ALL.into_iter().filter(|&b| if all { b != NavButton::Refresh } else { self.visible_buttons.contains(b) }).collect()
    }

    /// A dica do botão em cima do qual o mouse está (`hints`), ou a do app de volta.
    fn update_hint(&mut self) {
        let caption = self.hovered.filter(|_| self.hints).and_then(|i| self.buttons().get(i).copied()).map(NavButton::caption);
        match caption {
            Some(caption) => {
                if self.own_hint.is_none() {
                    self.own_hint = Some(self.base.hint().to_string());
                }
                if self.base.hint() != caption {
                    self.base.set_hint(caption);
                }
            }
            None => {
                if let Some(own) = self.own_hint.take() {
                    self.base.set_hint(own);
                }
            }
        }
    }

    fn data_set(&self, ui: &Ui) -> Option<ComponentId> {
        let source = ui.get::<DataSource>(self.data_source?)?;
        if source.enabled { source.data_set } else { None }
    }

    fn refresh(&mut self, ui: &Ui) {
        self.state = self.state_of(ui);
    }

    /// A situação do dataset agora (a pintura e a acessibilidade leem na hora: o navegador
    /// criado depois da carga não espera um aviso do dataset para ligar os botões).
    fn state_of(&self, ui: &Ui) -> NavState {
        match self.data_set(ui) {
            Some(ds) => {
                let v = view(ui, ds);
                NavState {
                    active: v.is_active(),
                    empty: v.is_empty(),
                    at_first: v.at_first(),
                    at_last: v.at_last(),
                    editing: v.state().is_editing(),
                    waiting: v.is_waiting(),
                    read_only: ui.get::<aylis_data::ClientDataSet>(ds).is_some_and(|c| c.read_only),
                }
            }
            None => NavState::default(),
        }
    }

    /// O botão está ligado (pela situação guardada no último aviso do dataset).
    pub fn is_enabled(&self, button: NavButton) -> bool {
        self.enabled_in(self.state, button)
    }

    fn enabled_in(&self, s: NavState, button: NavButton) -> bool {
        if !s.active || !self.base.enabled() || s.waiting {
            return false;
        }
        match button {
            NavButton::First | NavButton::Prior => !s.empty && !s.at_first && !s.editing,
            NavButton::Next | NavButton::Last => !s.empty && !s.at_last && !s.editing,
            NavButton::Insert => !s.read_only && !s.editing,
            NavButton::Delete | NavButton::Edit => !s.read_only && !s.empty && !s.editing,
            NavButton::Post | NavButton::Cancel => s.editing,
            NavButton::Refresh => !s.editing,
        }
    }

    fn index_at(&self, x: f32) -> Option<usize> {
        let count = self.buttons().len();
        let width = self.base.bounds().width / count as f32;
        (x >= 0.0 && width > 0.0).then(|| (x / width) as usize).filter(|&i| i < count)
    }

    /// Executa a ação de um botão (também pode ser chamado por código).
    pub fn press(&mut self, ui: &mut Ui, id: ComponentId, button: NavButton) {
        self.refresh(ui);
        if !self.is_enabled(button) {
            return;
        }
        if button == NavButton::Refresh {
            ui.queue_event(id, "on_refresh", EventArgs::None);
            return;
        }
        let Some(ds) = self.data_set(ui) else { return };
        let mut ds = data_set(ui, ds);
        let result = match button {
            NavButton::First => ds.first(),
            NavButton::Prior => ds.prior(),
            NavButton::Next => ds.next(),
            NavButton::Last => ds.last(),
            NavButton::Insert => ds.insert(),
            NavButton::Delete => ds.delete(),
            NavButton::Edit => ds.edit(),
            NavButton::Post => ds.post(),
            NavButton::Cancel | NavButton::Refresh => ds.cancel(),
        };
        if let Err(e) = result {
            ui.queue_event(id, "on_error", EventArgs::Text(e.message));
        }
        self.refresh(ui);
    }

    /// O botão acionado pela pessoa (clique, teclado, automação): pergunta o `before_action`
    /// e, no "Excluir" com `confirm_delete`, confirma antes de agir.
    fn activate(&mut self, ui: &mut Ui, id: ComponentId, button: NavButton) {
        // O `before_action` pergunta antes, e passa pelos
        // `EventInterceptor`: recusado, o botão não age. Sem ninguém para perguntar, age já.
        if ui.has_handler(id, "before_action") || ui.is_intercepted(id, "before_action") {
            ui.poster().post(move |ui| ask_before_action(ui, id, button));
        } else {
            self.confirm_and_press(ui, id, button);
        }
    }

    fn confirm_and_press(&mut self, ui: &mut Ui, id: ComponentId, button: NavButton) {
        self.refresh(ui);
        if !self.is_enabled(button) {
            return;
        }
        if button == NavButton::Delete && self.confirm_delete {
            aylis_controls::confirm(ui, &t("Excluir registro"), &t("Excluir o registro atual?"), &t("Excluir"), true, move |ui, ok| {
                if ok {
                    with_navigator(ui, id, |nav, ui, id| nav.press(ui, id, button));
                }
            });
        } else {
            self.press(ui, id, button);
        }
    }
}

/// Roda `f` com o navegador `id` (a resposta de uma pergunta chega depois, fora dele).
fn with_navigator(ui: &mut Ui, id: ComponentId, f: impl FnOnce(&mut DataNavigator, &mut Ui, ComponentId)) {
    ui.with_component(id, |c, ctx| {
        let any: &mut dyn Any = c;
        if let Some(nav) = any.downcast_mut::<DataNavigator>() {
            f(nav, ctx.ui, ctx.id);
            ctx.repaint();
        }
    });
}

impl Component for DataNavigator {
    fn class_name(&self) -> &'static str {
        "DataNavigator"
    }

    fn control(&self) -> Option<&ControlBase> {
        Some(&self.base)
    }

    fn control_mut(&mut self) -> Option<&mut ControlBase> {
        Some(&mut self.base)
    }

    properties! {
        data_source: Option<ComponentId> => "Data",
        confirm_delete: bool => "Behavior",
        visible_buttons: NavButtons => "Appearance",
        hints: bool => "Behavior";
        events: before_action, on_refresh: (), on_error: String
    }

    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        // Ligado depois da carga (pela propriedade ou criado em execução): os botões
        // seguem o dataset já aberto.
        if matches!(name, "data_source" | "enabled") {
            self.refresh(ctx.ui);
            ctx.repaint();
        }
        // Outros botões: o do teclado e o do mouse podem ter saído.
        if name == "visible_buttons" {
            self.focused = self.focused.min(self.buttons().len().saturating_sub(1));
            self.hovered = None;
            self.pressed = None;
            ctx.repaint();
        }
        if matches!(name, "hints" | "visible_buttons") {
            self.update_hint();
        }
    }

    fn resized(&mut self, ctx: &mut EventCtx<'_>) {
        self.refresh(ctx.ui);
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let buttons = self.buttons();
        let last = buttons.len() - 1;
        let focused = match event.key {
            Key::Left | Key::Up => self.focused.saturating_sub(1),
            Key::Right | Key::Down => (self.focused + 1).min(last),
            Key::Home => 0,
            Key::End => last,
            Key::Enter | Key::Space => {
                let id = ctx.id;
                self.refresh(ctx.ui);
                self.activate(ctx.ui, id, buttons[self.focused.min(last)]);
                ctx.repaint();
                ctx.set_handled();
                return;
            }
            _ => return,
        };
        self.focused = focused;
        ctx.set_handled();
        ctx.repaint();
    }

    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn Any) {
        if crate::source_changed(message, self.data_source) {
            self.refresh(ctx.ui);
            ctx.repaint();
            return;
        }
        let Some(m) = message.downcast_ref::<DataMessage>() else { return };
        if self.data_set(ctx.ui) == Some(m.data_set) && m.event != DataEvent::UpdateData {
            self.refresh(ctx.ui);
            ctx.repaint();
        }
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let hovered = self.index_at(event.position.x);
        if hovered != self.hovered {
            self.hovered = hovered;
            self.update_hint();
            ctx.repaint();
        }
    }

    fn pointer_leave(&mut self, ctx: &mut EventCtx<'_>) {
        self.hovered = None;
        self.update_hint();
        ctx.repaint();
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        self.pressed = self.index_at(event.position.x);
        ctx.repaint();
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        // Apertou num botão e soltou em outro: nenhum age.
        if self.pressed != self.index_at(event.position.x) {
            self.pressed = None;
        }
        ctx.repaint();
    }

    fn pointer_cancel(&mut self, ctx: &mut EventCtx<'_>) {
        self.pressed = None;
        ctx.repaint();
    }

    fn click(&mut self, ctx: &mut EventCtx<'_>) {
        if let Some((i, button)) = self.pressed.take().and_then(|i| Some((i, *self.buttons().get(i)?))) {
            let id = ctx.id;
            self.focused = i;
            self.activate(ctx.ui, id, button);
            ctx.repaint();
        }
        ctx.fire("on_click", EventArgs::None);
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let theme = ctx.theme;
        canvas.fill_rect(r, 6.0, &Brush::Solid(theme.color("surface")));
        canvas.stroke_rect(r, 6.0, &Stroke::new(theme.color("border"), 1.0));
        let buttons = self.buttons();
        let width = r.width / buttons.len() as f32;
        let state = self.state_of(ctx.ui);
        for (i, &button) in buttons.iter().enumerate() {
            let cell = RectF::new(r.x + i as f32 * width, r.y, width, r.height);
            let enabled = self.enabled_in(state, button);
            if enabled && self.hovered == Some(i) {
                let overlay = if ctx.state.pressed && self.pressed == Some(i) { 0.16 } else { 0.08 };
                canvas.fill_rect(cell.inflate(-3.0), 4.0, &Brush::Solid(theme.color("text").with_opacity(overlay)));
            }
            if i > 0 && buttons[i - 1].group() != button.group() {
                let x = cell.x.round() + 0.5;
                canvas.draw_line(PointF::new(x, r.y + 6.0), PointF::new(x, r.bottom() - 6.0), &Stroke::new(theme.color("border"), 1.0));
            }
            let color = if enabled {
                match button {
                    NavButton::Delete => theme.color("danger"),
                    NavButton::Post => theme.color("primary"),
                    _ => theme.color("text"),
                }
            } else {
                theme.color("text_muted").with_opacity(0.45)
            };
            draw_icon(canvas, button, cell.center(), color);
            if ctx.state.focused && self.focused == i {
                canvas.stroke_rect(cell.inflate(-2.0), 4.0, &Stroke::new(theme.color("focus_ring"), 1.5));
            }
        }
    }
}

impl aylis_core::AccessibleItems for DataNavigator {
    fn access_items(&self, ui: &Ui, _: ComponentId) -> Vec<AccessItem> {
        let state = self.state_of(ui);
        let buttons = self.buttons();
        let width = self.base.bounds().width / buttons.len() as f32;
        let height = self.base.bounds().height;
        buttons
            .iter()
            .enumerate()
            .map(|(i, &b)| {
                AccessItem::new(ItemRole::Button, b.caption())
                    .rect(RectF::new(i as f32 * width, 0.0, width, height))
                    .disabled(!self.enabled_in(state, b))
                    .selected(self.focused == i)
            })
            .collect()
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, action: ItemAction) -> bool {
        let Some(&button) = self.buttons().get(index) else { return false };
        self.focused = index;
        if action == ItemAction::Click {
            self.refresh(ctx.ui);
            if !self.is_enabled(button) {
                return false;
            }
            let id = ctx.id;
            self.activate(ctx.ui, id, button);
        }
        ctx.repaint();
        true
    }
}

/// Ícones desenhados com linhas (não dependem de fonte).
fn draw_icon(canvas: &mut dyn Canvas, button: NavButton, c: PointF, color: Color) {
    let stroke = Stroke::new(color, 1.8);
    let mut line = |x1: f32, y1: f32, x2: f32, y2: f32| {
        canvas.draw_line(PointF::new(c.x + x1, c.y + y1), PointF::new(c.x + x2, c.y + y2), &stroke);
    };
    match button {
        NavButton::First => {
            line(-5.0, -5.0, -5.0, 5.0);
            line(4.0, -5.0, -1.0, 0.0);
            line(-1.0, 0.0, 4.0, 5.0);
        }
        NavButton::Prior => {
            line(2.5, -5.0, -2.5, 0.0);
            line(-2.5, 0.0, 2.5, 5.0);
        }
        NavButton::Next => {
            line(-2.5, -5.0, 2.5, 0.0);
            line(2.5, 0.0, -2.5, 5.0);
        }
        NavButton::Last => {
            line(5.0, -5.0, 5.0, 5.0);
            line(-4.0, -5.0, 1.0, 0.0);
            line(1.0, 0.0, -4.0, 5.0);
        }
        NavButton::Insert => {
            line(-5.5, 0.0, 5.5, 0.0);
            line(0.0, -5.5, 0.0, 5.5);
        }
        NavButton::Delete => line(-5.5, 0.0, 5.5, 0.0),
        NavButton::Edit => {
            line(-5.0, 5.0, 4.0, -4.0);
            line(2.0, -6.0, 6.0, -2.0);
            line(-5.0, 5.0, -5.0, 2.0);
            line(-5.0, 5.0, -2.0, 5.0);
        }
        NavButton::Post => {
            line(-5.5, 0.5, -1.5, 4.5);
            line(-1.5, 4.5, 5.5, -4.5);
        }
        NavButton::Cancel => {
            line(-4.5, -4.5, 4.5, 4.5);
            line(4.5, -4.5, -4.5, 4.5);
        }
        // Um círculo aberto com a ponta da seta, em segmentos.
        NavButton::Refresh => {
            let point = |step: usize| {
                let a = (-40.0 + step as f32 * 28.0).to_radians();
                (5.2 * a.cos(), 5.2 * a.sin())
            };
            for step in 0..10 {
                let ((x1, y1), (x2, y2)) = (point(step), point(step + 1));
                line(x1, y1, x2, y2);
            }
            let (x, y) = point(0);
            line(x, y, x + 0.6, y - 4.0);
            line(x, y, x - 4.0, y - 0.6);
        }
    }
}

/// Pergunta o `before_action` e, aceito (agora ou quando o backend responder), executa o botão.
fn ask_before_action(ui: &mut Ui, id: ComponentId, button: NavButton) {
    let run = move |ui: &mut Ui, answer: aylis_core::Answer| {
        if let aylis_core::Answer::Refused(message) = answer {
            if !message.is_empty() {
                ui.queue_event(id, "on_error", EventArgs::Text(message));
            }
            return;
        }
        with_navigator(ui, id, |nav, ui, id| nav.confirm_and_press(ui, id, button));
    };
    match ui.ask(id, "before_action", &EventArgs::Text(button.name().into())) {
        aylis_core::Asked::Answered(answer) => run(ui, answer),
        aylis_core::Asked::Deferred(token) => ui.on_answer(token, run),
    }
}
