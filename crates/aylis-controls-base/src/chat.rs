//! Conversa: lista de mensagens em bolhas ([`ChatView`]) e onda de áudio ([`Waveform`]).

use std::cell::{Cell, RefCell};

use aylis_core::{
    Brush, Canvas, Color, Component, ControlBase, EventArgs, EventCtx, FontWeight, PaintCtx, PointF, PointerButton,
    PointerEvent, PropEnum, RectF, Stroke, TextAlign, TextStyle, Trimming, WheelEvent, properties,
};

use crate::leaf_control;
use crate::widgets::name_color;

/// Situação de uma mensagem enviada.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MessageStatus {
    #[default]
    None,
    /// Enviando (relógio).
    Pending,
    Sent,
    Delivered,
    Read,
    Failed,
}

impl PropEnum for MessageStatus {
    const NAMES: &'static [&'static str] = &["none", "pending", "sent", "delivered", "read", "failed"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::None, Self::Pending, Self::Sent, Self::Delivered, Self::Read, Self::Failed].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Uma mensagem da conversa.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChatMessage {
    pub id: String,
    pub author: String,
    pub text: String,
    /// Horário já formatado ("14:32").
    pub time: String,
    /// Enviada por quem usa o app (bolha à direita).
    pub mine: bool,
    pub status: MessageStatus,
    /// Trecho citado (resposta a outra mensagem): (autor, texto).
    pub reply: Option<(String, String)>,
    /// Aviso do sistema no meio da conversa ("Hoje", "Ana entrou no grupo").
    pub system: bool,
}

impl ChatMessage {
    pub fn new(id: impl Into<String>, author: impl Into<String>, text: impl Into<String>) -> Self {
        Self { id: id.into(), author: author.into(), text: text.into(), ..Default::default() }
    }

    pub fn mine(mut self) -> Self {
        self.mine = true;
        self
    }

    pub fn at(mut self, time: impl Into<String>) -> Self {
        self.time = time.into();
        self
    }

    pub fn status(mut self, s: MessageStatus) -> Self {
        self.status = s;
        self
    }

    pub fn reply_to(mut self, author: impl Into<String>, text: impl Into<String>) -> Self {
        self.reply = Some((author.into(), text.into()));
        self
    }

    /// Aviso do sistema (centralizado, sem bolha).
    pub fn system(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self { id: id.into(), text: text.into(), system: true, ..Default::default() }
    }
}

/// O registro de uma mensagem nos métodos do [`ChatView`] (`add_messages`, `messages`): o que
/// o form, o Inspetor e o MCP usam no lugar do [`ChatMessage`].
pub const CHAT_MESSAGE: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "ChatMessageRecord",
    fields: &[
        ("id", aylis_core::PropKind::String),
        ("author", aylis_core::PropKind::String),
        ("text", aylis_core::PropKind::String),
        ("time", aylis_core::PropKind::String),
        ("mine", aylis_core::PropKind::Bool),
        ("status", aylis_core::PropKind::Enum(<MessageStatus as PropEnum>::NAMES)),
        ("reply_author", aylis_core::PropKind::String),
        ("reply_text", aylis_core::PropKind::String),
        ("system", aylis_core::PropKind::Bool),
    ],
};

/// Uma mensagem no JSON do [`CHAT_MESSAGE`] (os campos no padrão ficam de fora).
#[derive(serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
struct MessageRecord {
    id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    author: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    time: String,
    #[serde(skip_serializing_if = "crate::records::is_default")]
    mine: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    status: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    reply_author: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    reply_text: String,
    #[serde(skip_serializing_if = "crate::records::is_default")]
    system: bool,
}

impl MessageRecord {
    fn to_message(&self) -> ChatMessage {
        let reply = (!self.reply_author.is_empty() || !self.reply_text.is_empty()).then(|| (self.reply_author.clone(), self.reply_text.clone()));
        ChatMessage {
            id: self.id.clone(),
            author: self.author.clone(),
            text: self.text.clone(),
            time: self.time.clone(),
            mine: self.mine,
            status: MessageStatus::from_name(self.status.trim()).unwrap_or_default(),
            reply,
            system: self.system,
        }
    }

    fn from_message(m: &ChatMessage) -> Self {
        let (reply_author, reply_text) = m.reply.clone().unwrap_or_default();
        let status = if m.status == MessageStatus::None { String::new() } else { m.status.name().to_string() };
        Self { id: m.id.clone(), author: m.author.clone(), text: m.text.clone(), time: m.time.clone(), mine: m.mine, status, reply_author, reply_text, system: m.system }
    }
}

/// Medidas de uma mensagem já disposta.
#[derive(Clone, Debug, Default)]
struct Placed {
    top: f32,
    height: f32,
    bubble: RectF,
    lines: Vec<String>,
    /// Primeira de uma sequência do mesmo autor (mostra nome e avatar).
    first: bool,
    /// Onde começa a próxima (com o espaço entre elas): a mensagem que chega continua daqui.
    next_y: f32,
}

const PAD_X: f32 = 12.0;
const PAD_Y: f32 = 7.0;
const AVATAR: f32 = 30.0;

/// Lista de mensagens de uma conversa (como um app de chat): bolhas à direita para as
/// suas e à esquerda para as dos outros, com nome e avatar no começo de cada sequência,
/// citação de resposta, horário e confirmação de leitura. Só desenha o que está na tela e só
/// dispõe a mensagem que chegou (milhares de mensagens sem custo), e acompanha o fim quando
/// chega mensagem nova, se já estava no fim.
///
/// Pelo nome (o form, o Inspetor e o MCP): `add_messages` com a lista de
/// registros [`CHAT_MESSAGE`], `set_status`, `remove_message`, `clear`, `scroll_to_end`,
/// `messages` e `count`.
pub struct ChatView {
    pub base: ControlBase,
    /// Nome e avatar dos outros (conversa em grupo).
    pub show_authors: bool,
    messages: Vec<ChatMessage>,
    layout: RefCell<(f32, Vec<Placed>, f32)>,
    /// A primeira mensagem a dispor de novo (`usize::MAX`: nada mudou): a que chega só
    /// dispõe ela mesma.
    dirty_from: Cell<usize>,
    scroll: Cell<f32>,
    stick_bottom: Cell<bool>,
    view_height: Cell<f32>,
    /// A barra de rolagem à direita, com o mouse. Desligada (o padrão): só a roda e o dedo.
    pub scroll_bar: bool,
    /// O texto das mensagens pode ser selecionado com o mouse e copiado (Ctrl+C; Ctrl+A, a
    /// mensagem inteira). O controle passa a receber o foco: o clique tira o cursor do campo de
    /// escrever, e as setas, PageUp, PageDown, Home e End rolam a conversa.
    pub selectable: bool,
    /// O texto selecionado: a mensagem e os bytes do `text` dela (de onde começou e até onde).
    selection: Cell<Option<(usize, usize, usize)>>,
    selecting: bool,
    /// Arrastando a barra: onde o polegar foi pego (distância do topo dele).
    bar_drag: Option<f32>,
    /// O efeito de fim da rolagem no toque (`auto`: o do sistema; veja `aylis_core::overscroll`).
    pub overscroll: aylis_core::Overscroll,
}

impl Default for ChatView {
    fn default() -> Self {
        let mut base = ControlBase::new(420.0, 480.0);
        base.set_clip_children(true);
        Self { overscroll: aylis_core::Overscroll::Auto,
            base,
            show_authors: true,
            messages: Vec::new(),
            layout: RefCell::new((0.0, Vec::new(), 0.0)),
            dirty_from: Cell::new(0),
            scroll: Cell::new(0.0),
            stick_bottom: Cell::new(true),
            view_height: Cell::new(0.0),
            scroll_bar: false,
            selectable: false,
            selection: Cell::new(None),
            selecting: false,
            bar_drag: None,
        }
    }
}

impl ChatView {
    /// Dispõe de novo a partir da mensagem `index` (as de antes ficam como estão).
    fn touch(&self, index: usize) {
        self.dirty_from.set(self.dirty_from.get().min(index));
        // A mensagem mudou (ou saiu): os índices da seleção não valem mais.
        if self.selection.get().is_some_and(|(m, _, _)| m >= index) {
            self.selection.set(None);
        }
    }

    pub fn add_message(&mut self, message: ChatMessage) {
        self.touch(self.messages.len());
        self.messages.push(message);
    }

    pub fn messages(&self) -> &[ChatMessage] {
        &self.messages
    }

    pub fn message_mut(&mut self, id: &str) -> Option<&mut ChatMessage> {
        let index = self.messages.iter().position(|m| m.id == id)?;
        self.touch(index);
        self.messages.get_mut(index)
    }

    pub fn remove_message(&mut self, id: &str) {
        if let Some(index) = self.messages.iter().position(|m| m.id == id) {
            self.touch(index);
            self.messages.retain(|m| m.id != id);
        }
    }

    pub fn clear(&mut self) {
        self.messages.clear();
        self.touch(0);
        self.scroll.set(0.0);
    }

    /// O tamanho do horário, do autor e da citação: um pouco menor que o texto (a fonte do
    /// tema ou a do controle).
    fn small_size(style: &TextStyle) -> f32 {
        (style.font.size * 0.82).max(8.0)
    }

    /// Rola até a última mensagem (e continua acompanhando as novas).
    pub fn scroll_to_end(&mut self) {
        self.stick_bottom.set(true);
    }

    fn text_style(ctx: &PaintCtx<'_>) -> TextStyle {
        let mut t = ctx.text_style();
        t.v_align = TextAlign::Leading;
        t.trimming = Trimming::None;
        t
    }

    fn line_height(style: &TextStyle) -> f32 {
        (style.font.size * 1.4).round()
    }

    /// Dispõe as mensagens para a largura `width` (refaz só quando muda algo).
    fn relayout(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, width: f32) {
        let mut layout = self.layout.borrow_mut();
        // A largura mudou: tudo de novo; senão, só o que mudou (a mensagem que chegou).
        let from = if (layout.0 - width).abs() < 0.5 { self.dirty_from.get().min(layout.1.len()) } else { 0 };
        if from >= self.messages.len() && layout.1.len() == self.messages.len() && (layout.0 - width).abs() < 0.5 {
            self.dirty_from.set(usize::MAX);
            return;
        }
        let style = Self::text_style(ctx);
        let lh = Self::line_height(&style);
        let small = Self::small_size(&style);
        let mut placed = std::mem::take(&mut layout.1);
        placed.truncate(from);
        placed.reserve(self.messages.len().saturating_sub(from));
        let mut y = placed.last().map_or(10.0, |p| p.next_y);
        let mut prev: Option<&ChatMessage> = from.checked_sub(1).map(|i| &self.messages[i]).filter(|m| !m.system);
        let left = if self.show_authors { 12.0 + AVATAR + 8.0 } else { 12.0 };
        let max_w = ((width - left - 12.0) * 0.78).max(80.0);
        for m in &self.messages[from..] {
            if m.system {
                let h = 26.0;
                y += 6.0;
                let top = y;
                y += h + 8.0;
                placed.push(Placed { top, height: h, bubble: RectF::new(0.0, top, width, h), lines: vec![m.text.clone()], first: true, next_y: y });
                prev = None;
                continue;
            }
            let first = prev.is_none_or(|p| p.author != m.author || p.mine != m.mine);
            if first && prev.is_some() {
                y += 8.0;
            }
            let mut measure = |s: &str| canvas.measure_text(s, &style).width;
            let lines = aylis_core::text::layout_lines(&m.text, max_w - 2.0 * PAD_X, usize::MAX, true, Trimming::None, &mut measure);
            let text_w = lines.iter().map(|l| measure(l)).fold(0.0f32, f32::max);
            let mut small_style = style.clone();
            small_style.font.size = small;
            let footer_w = canvas.measure_text(&m.time, &small_style).width + if m.mine { 22.0 } else { 0.0 };
            let show_author = first && !m.mine && self.show_authors;
            let author_w = if show_author {
                let mut a = small_style.clone();
                a.font.weight = FontWeight::SemiBold;
                canvas.measure_text(&m.author, &a).width
            } else {
                0.0
            };
            let reply_h = if m.reply.is_some() { 44.0 } else { 0.0 };
            // O horário cabe na última linha se sobrar espaço; senão vai para baixo.
            let last_w = lines.last().map_or(0.0, |l| canvas.measure_text(l, &style).width);
            let inline_footer = last_w + footer_w + 10.0 <= max_w - 2.0 * PAD_X;
            let mut content_w = text_w.max(author_w).max(if inline_footer { last_w + footer_w + 10.0 } else { footer_w });
            if m.reply.is_some() {
                content_w = content_w.max(160.0f32.min(max_w - 2.0 * PAD_X));
            }
            let bubble_w = (content_w + 2.0 * PAD_X).min(max_w);
            let mut h = 2.0 * PAD_Y + lines.len() as f32 * lh + reply_h;
            if show_author {
                h += 18.0;
            }
            if !inline_footer {
                h += 16.0;
            }
            let x = if m.mine { width - 12.0 - bubble_w } else { left };
            let top = y;
            y += h + 3.0;
            placed.push(Placed { top, height: h, bubble: RectF::new(x, top, bubble_w, h), lines, first, next_y: y });
            prev = Some(m);
        }
        let total = y + 10.0;
        *layout = (width, placed, total);
        self.dirty_from.set(usize::MAX);
    }

    fn max_scroll(&self) -> f32 {
        (self.layout.borrow().2 - self.view_height.get()).max(0.0)
    }

    fn message_at(&self, p: PointF) -> Option<usize> {
        let y = p.y + self.scroll.get();
        self.layout.borrow().1.iter().position(|pl| pl.bubble.contains(PointF::new(p.x, y)))
    }

    /// O texto selecionado (vazio: nada).
    pub fn selected_text(&self) -> String {
        let Some((m, a, b)) = self.selection.get() else { return String::new() };
        self.messages.get(m).and_then(|m| m.text.get(a.min(b)..a.max(b))).unwrap_or_default().to_string()
    }

    /// A altura do que vem antes do texto na bolha: o autor e a citação.
    fn text_top(&self, m: &ChatMessage, pl: &Placed) -> f32 {
        let author = if pl.first && !m.mine && self.show_authors { 18.0 } else { 0.0 };
        pl.bubble.y + PAD_Y + author + if m.reply.is_some() { 44.0 } else { 0.0 }
    }

    /// O byte do texto da mensagem `index` sob o ponto (preso à linha mais perto).
    fn text_index(&self, ctx: &EventCtx<'_>, index: usize, p: PointF) -> usize {
        let layout = self.layout.borrow();
        let (Some(m), Some(pl)) = (self.messages.get(index), layout.1.get(index)) else { return 0 };
        let style = TextStyle { font: ctx.ui.font_of(ctx.id), ..Default::default() };
        let line = ((p.y + self.scroll.get() - self.text_top(m, pl)) / Self::line_height(&style)).max(0.0) as usize;
        let line = line.min(pl.lines.len().saturating_sub(1));
        let (Some(&start), Some(text)) = (line_starts(&m.text, &pl.lines).get(line), pl.lines.get(line)) else { return 0 };
        let x = p.x - pl.bubble.x - PAD_X;
        let mut before = 0.0;
        for (at, _) in text.char_indices().skip(1).chain([(text.len(), ' ')]) {
            let w = ctx.ui.measure_text(&text[..at], &style).width;
            if x < (before + w) / 2.0 {
                return start + text[..at].char_indices().last().map_or(0, |(i, _)| i);
            }
            before = w;
        }
        start + text.len()
    }

    /// O polegar da barra (topo e altura), se há o que rolar.
    fn bar(&self) -> Option<(f32, f32)> {
        let (view, max) = (self.view_height.get(), self.max_scroll());
        if !self.scroll_bar || max <= 0.5 || view <= 0.0 {
            return None;
        }
        let h = (view * view / (view + max)).max(24.0).min(view);
        Some(((view - h) * (self.scroll.get() / max).clamp(0.0, 1.0), h))
    }

    /// Arrastando a barra até `y`: rola junto.
    fn drag_bar(&mut self, ctx: &mut EventCtx<'_>, y: f32) {
        let (Some(grab), Some((_, h))) = (self.bar_drag, self.bar()) else { return };
        let room = (self.view_height.get() - h).max(1.0);
        self.scroll_to(ctx, ((y - grab) / room).clamp(0.0, 1.0) * self.max_scroll());
    }

    /// Rola até `to` (no fim, volta a acompanhar as mensagens novas). `false` se já estava lá.
    fn scroll_to(&mut self, ctx: &mut EventCtx<'_>, to: f32) -> bool {
        let max = self.max_scroll();
        let next = to.clamp(0.0, max);
        if (next - self.scroll.get()).abs() < 0.5 {
            return false;
        }
        self.scroll.set(next);
        self.stick_bottom.set(next >= max - 1.0);
        ctx.repaint();
        true
    }
}

/// A largura da faixa da barra que aceita o clique (a barra pintada é mais fina).
const BAR_HIT: f32 = 12.0;

/// Quanto cada seta do teclado rola a conversa.
const SCROLL_STEP: f32 = 40.0;

/// Onde cada linha da tela começa no `text`: a quebra come o espaço e o `\n` entre elas.
fn line_starts(text: &str, lines: &[String]) -> Vec<usize> {
    let mut at = 0;
    lines
        .iter()
        .map(|line| {
            let start = text[at..].find(line.as_str()).map_or(at, |p| at + p);
            at = (start + line.len()).min(text.len());
            // Uma linha vazia também passa pela quebra dela.
            if line.is_empty() && text[at..].starts_with('\n') {
                at += 1;
            }
            start
        })
        .collect()
}

impl Component for ChatView {
    /// Rola só na vertical (o fim da rolagem estica só em cima e embaixo).
    fn scroll_axes(&self) -> (bool, bool) {
        (false, true)
    }

    leaf_control!("ChatView");

    properties! {
        overscroll: aylis_core::Overscroll => "Behavior",
        show_authors: bool => "Appearance",
        scroll_bar: bool => "Appearance",
        selectable: bool => "Behavior";
        events: on_message_click: String
    }

    fn property_changed(&mut self, _ctx: &mut EventCtx<'_>, name: &str) {
        if name == "show_authors" {
            self.touch(0);
        }
        if name == "selectable" {
            self.base.set_can_focus(self.selectable);
            self.selection.set(None);
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &aylis_core::KeyEvent) {
        use aylis_core::Key;
        let m = event.modifiers;
        let ctrl = m.ctrl || m.meta;
        match event.key {
            Key::Char('c' | 'C') if ctrl => {
                let text = self.selected_text();
                if text.is_empty() {
                    return;
                }
                aylis_core::clipboard::set_text(ctx.ui, &text);
            }
            // A mensagem inteira: a da seleção, que o clique põe.
            Key::Char('a' | 'A') if ctrl => {
                let Some((index, _, _)) = self.selection.get() else { return };
                self.selection.set(Some((index, 0, self.messages[index].text.len())));
                ctx.repaint();
            }
            Key::Escape if !self.selected_text().is_empty() => {
                self.selection.set(None);
                ctx.repaint();
            }
            _ => {
                if m.shift || m.alt || (ctrl && !matches!(event.key, Key::Home | Key::End)) {
                    return;
                }
                let (now, page) = (self.scroll.get(), self.view_height.get() * 0.9);
                let to = match event.key {
                    Key::Up => now - SCROLL_STEP,
                    Key::Down => now + SCROLL_STEP,
                    Key::PageUp => now - page,
                    Key::PageDown => now + page,
                    Key::Home => 0.0,
                    Key::End => f32::MAX,
                    _ => return,
                };
                if !self.scroll_to(ctx, to) {
                    return;
                }
            }
        }
        ctx.set_handled();
    }

    /// O foco saiu: a seleção sai junto, como num campo de texto.
    fn focus_exit(&mut self, ctx: &mut EventCtx<'_>) {
        self.selecting = false;
        if self.selection.take().is_some() {
            ctx.repaint();
        }
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        use aylis_core::{MethodInfo, PropKind};
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("add_messages", &[PropKind::RecordList(&CHAT_MESSAGE)], None).params(&["messages"]),
            MethodInfo::new("set_status", &[PropKind::String, PropKind::Enum(<MessageStatus as PropEnum>::NAMES)], Some(PropKind::Bool))
                .params(&["id", "status"])
                .types(&["", "MessageStatus"], ""),
            MethodInfo::new("remove_message", &[PropKind::String], None).params(&["id"]),
            MethodInfo::new("clear", &[], None),
            MethodInfo::new("scroll_to_end", &[], None),
            MethodInfo::new("messages", &[], Some(PropKind::RecordList(&CHAT_MESSAGE))),
            MethodInfo::new("count", &[], Some(PropKind::Int)),
            MethodInfo::new("selected_text", &[], Some(PropKind::String)),
        ];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[aylis_core::PropValue]) -> Result<aylis_core::PropValue, String> {
        use aylis_core::PropValue;
        let text = |i: usize| args.get(i).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        match method {
            "add_messages" => {
                // Uma lista (`[{...}, {...}]`) ou um registro só (`{...}`).
                let raw = text(0);
                let records: Vec<MessageRecord> = if raw.trim_start().starts_with('{') {
                    serde_json::from_str::<MessageRecord>(&raw).map(|r| vec![r]).map_err(|e| e.to_string())?
                } else {
                    serde_json::from_str(raw.trim()).or_else(|e| if raw.trim().is_empty() { Ok(Vec::new()) } else { Err(e.to_string()) })?
                };
                for r in &records {
                    self.add_message(r.to_message());
                }
            }
            "set_status" => {
                let name = text(1);
                let status = MessageStatus::from_name(name.trim()).ok_or_else(|| format!("situação de mensagem desconhecida: '{name}'"))?;
                let found = self.message_mut(&text(0)).map(|m| m.status = status).is_some();
                ctx.repaint();
                return Ok(PropValue::Bool(found));
            }
            "remove_message" => self.remove_message(&text(0)),
            "clear" => self.clear(),
            "scroll_to_end" => self.scroll_to_end(),
            "messages" => {
                let records: Vec<MessageRecord> = self.messages.iter().map(MessageRecord::from_message).collect();
                return Ok(PropValue::String(crate::records::to_json(&records)));
            }
            "count" => return Ok(PropValue::Int(self.messages.len() as i64)),
            "selected_text" => return Ok(PropValue::String(self.selected_text())),
            _ => return Err(format!("ChatView não tem o método '{method}'")),
        }
        ctx.repaint();
        Ok(PropValue::Null)
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        // O passo da roda já vem no `delta` (o `wheel_step` do app), como nas listas.
        let dy = event.delta.y;
        let max = self.max_scroll();
        let next = (self.scroll.get() - dy).clamp(0.0, max);
        if (next - self.scroll.get()).abs() < 0.5 {
            return;
        }
        self.scroll.set(next);
        self.stick_bottom.set(next >= max - 1.0);
        ctx.repaint();
        ctx.set_handled();
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button != PointerButton::Primary {
            return;
        }
        if let Some((top, h)) = self.bar().filter(|_| event.position.x >= self.base.bounds().width - BAR_HIT) {
            let y = event.position.y;
            self.bar_drag = Some(if y >= top && y <= top + h { y - top } else { h / 2.0 });
            self.drag_bar(ctx, y);
            ctx.repaint();
            ctx.set_handled();
            return;
        }
        let hit = self.message_at(event.position).filter(|&i| !self.messages[i].system);
        // No toque, arrastar rola; a seleção é do mouse.
        if self.selectable && event.kind != aylis_core::PointerKind::Touch {
            let selection = hit.map(|i| {
                let at = self.text_index(ctx, i, event.position);
                let text = &self.messages[i].text;
                match event.click_count {
                    0 | 1 => (i, at, at),
                    2 => word_around(text, at, i),
                    _ => (i, 0, text.len()),
                }
            });
            self.selecting = event.click_count < 2 && hit.is_some();
            if self.selection.replace(selection) != selection {
                ctx.repaint();
            }
        }
        if let Some(i) = hit {
            ctx.fire("on_message_click", EventArgs::Text(self.messages[i].id.clone()));
        }
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.bar_drag.is_some() {
            self.drag_bar(ctx, event.position.y);
        } else if let (true, Some((m, anchor, caret))) = (self.selecting, self.selection.get()) {
            let at = self.text_index(ctx, m, event.position);
            if at != caret {
                self.selection.set(Some((m, anchor, at)));
                ctx.repaint();
            }
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, _event: &PointerEvent) {
        self.selecting = false;
        if self.bar_drag.take().is_some() {
            ctx.repaint();
        }
    }

    fn pointer_cancel(&mut self, ctx: &mut EventCtx<'_>) {
        self.selecting = false;
        if self.bar_drag.take().is_some() {
            ctx.repaint();
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let theme = ctx.theme;
        canvas.fill_rect(r, 0.0, &Brush::Solid(theme.color("background")));
        self.view_height.set(r.height);
        self.relayout(canvas, ctx, r.width);
        if self.stick_bottom.get() {
            self.scroll.set(self.max_scroll());
        } else {
            self.scroll.set(self.scroll.get().clamp(0.0, self.max_scroll()));
        }
        let scroll = self.scroll.get();
        let layout = self.layout.borrow();
        let style = Self::text_style(ctx);
        let lh = Self::line_height(&style);
        let mut small = style.clone();
        small.font.size = Self::small_size(&style);
        canvas.save();
        canvas.clip_rect(r);
        canvas.translate(0.0, -scroll);
        for (index, (m, pl)) in self.messages.iter().zip(&layout.1).enumerate() {
            if pl.top + pl.height < scroll - 40.0 || pl.top > scroll + r.height + 40.0 {
                continue;
            }
            if m.system {
                let mut t = small.clone();
                t.h_align = TextAlign::Center;
                t.v_align = TextAlign::Center;
                t.color = theme.color("text_muted");
                let w = canvas.measure_text(&m.text, &t).width + 20.0;
                let pill = RectF::new((r.width - w) / 2.0, pl.top, w, pl.height);
                canvas.fill_rect(pill, pl.height / 2.0, &Brush::Solid(theme.color("surface_2")));
                canvas.draw_text(&m.text, pill, &t);
                continue;
            }
            let b = pl.bubble;
            let (fill, fg, muted) = if m.mine {
                let on = theme.color("on_primary");
                (theme.color("primary"), on, on.with_opacity(0.75))
            } else {
                (theme.color("surface"), theme.color("text"), theme.color("text_muted"))
            };
            if let (true, false, true) = (pl.first, m.mine, self.show_authors) {
                let a = RectF::new(12.0, b.y, AVATAR, AVATAR);
                canvas.fill_ellipse(a, &Brush::Solid(name_color(&m.author)));
                let mut ini = small.clone();
                ini.color = Color::WHITE;
                ini.h_align = TextAlign::Center;
                ini.v_align = TextAlign::Center;
                ini.font.weight = FontWeight::SemiBold;
                let initial: String = m.author.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
                canvas.draw_text(&initial, a, &ini);
            }
            if let Some(shadow) = theme.shadows.get("sm") {
                canvas.draw_shadow(b, 12.0, shadow);
            }
            canvas.fill_rect(b, 12.0, &Brush::Solid(fill));
            if !m.mine {
                canvas.stroke_rect(b, 12.0, &Stroke::new(theme.color("border"), 1.0));
            }
            let inner_w = b.width - 2.0 * PAD_X;
            let mut y = b.y + PAD_Y;
            if pl.first && !m.mine && self.show_authors {
                let mut a = small.clone();
                a.font.weight = FontWeight::SemiBold;
                a.color = name_color(&m.author);
                canvas.draw_text(&m.author, RectF::new(b.x + PAD_X, y, inner_w, 16.0), &a);
                y += 18.0;
            }
            if let Some((author, text)) = &m.reply {
                let q = RectF::new(b.x + PAD_X, y, inner_w, 38.0);
                canvas.fill_rect(q, 6.0, &Brush::Solid(if m.mine { Color::BLACK.with_opacity(0.15) } else { theme.color("surface_2") }));
                canvas.fill_rect(RectF::new(q.x, q.y, 3.0, q.height), 1.5, &Brush::Solid(if m.mine { fg } else { name_color(author) }));
                let mut qa = small.clone();
                qa.font.weight = FontWeight::SemiBold;
                qa.color = if m.mine { fg } else { name_color(author) };
                canvas.draw_text(author, RectF::new(q.x + 9.0, q.y + 3.0, q.width - 12.0, 15.0), &qa);
                let mut qt = small.clone();
                qt.color = muted;
                qt.trimming = Trimming::Character;
                canvas.draw_text(text, RectF::new(q.x + 9.0, q.y + 19.0, q.width - 12.0, 15.0), &qt);
                y += 44.0;
            }
            let mut t = style.clone();
            t.color = fg;
            if let Some((_, a, c)) = self.selection.get().filter(|(s, a, c)| *s == index && a != c) {
                // Na bolha minha, já na cor de destaque, o realce sai da cor do texto dela.
                let mark = Brush::Solid(if m.mine { fg.with_opacity(0.3) } else { theme.color("primary").with_opacity(0.28) });
                for (n, (line, start)) in pl.lines.iter().zip(line_starts(&m.text, &pl.lines)).enumerate() {
                    let (from, to) = (a.min(c).max(start), a.max(c).min(start + line.len()));
                    if from < to {
                        let x = canvas.measure_text(&line[..from - start], &t).width;
                        let w = canvas.measure_text(&line[..to - start], &t).width - x;
                        canvas.fill_rect(RectF::new(b.x + PAD_X + x, y + n as f32 * lh, w, lh), 2.0, &mark);
                    }
                }
            }
            for line in &pl.lines {
                canvas.draw_text(line, RectF::new(b.x + PAD_X, y, inner_w + 1.0, lh), &t);
                y += lh;
            }
            // Horário e confirmação, no canto de baixo.
            let mut f = small.clone();
            f.color = muted;
            f.h_align = TextAlign::Trailing;
            f.v_align = TextAlign::Center;
            let status_w = if m.mine { 20.0 } else { 0.0 };
            let fy = b.bottom() - PAD_Y - 14.0;
            canvas.draw_text(&m.time, RectF::new(b.x + PAD_X, fy, inner_w - status_w, 14.0), &f);
            if m.mine {
                let icon_r = RectF::new(b.right() - PAD_X - 16.0, fy - 1.0, 16.0, 16.0);
                match m.status {
                    MessageStatus::None => {}
                    MessageStatus::Pending => ctx.draw_icon(canvas, "clock", icon_r, muted),
                    MessageStatus::Sent => ctx.draw_icon(canvas, "check", icon_r, muted),
                    MessageStatus::Delivered | MessageStatus::Read => {
                        // Lida: na cor de informação do tema (na bolha minha, a do texto dela, cheia,
                        // para destacar do "entregue" apagado sobre o fundo de destaque).
                        let color = match (m.status == MessageStatus::Read, m.mine) {
                            (true, true) => fg,
                            (true, false) => theme.color("info"),
                            _ => muted,
                        };
                        ctx.draw_icon(canvas, "check", RectF::new(icon_r.x - 4.0, icon_r.y, 16.0, 16.0), color);
                        ctx.draw_icon(canvas, "check", icon_r, color);
                    }
                    MessageStatus::Failed => ctx.draw_icon(canvas, "warning", icon_r, theme.color("danger")),
                }
            }
        }
        canvas.restore();
        drop(layout);
        if let Some((y, h)) = self.bar() {
            let dragging = self.bar_drag.is_some();
            let look = crate::scroll_bar::resolve(ctx, dragging, crate::scroll_bar::Defaults {
                width: 4.0,
                track: None,
                thumb: theme.color("text_muted").with_opacity(if dragging { 0.7 } else { 0.45 }),
            });
            let w = look.width.clamp(0.0, BAR_HIT);
            let x = r.right() - 2.0 - w;
            look.paint(canvas, Some(RectF::new(x, r.y, w, r.height)), RectF::new(x, r.y + y + 2.0, w, h - 4.0), w / 2.0);
        }
    }
}

/// A palavra em volta do byte `at` do texto da mensagem `index` (o duplo clique).
fn word_around(text: &str, at: usize, index: usize) -> (usize, usize, usize) {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let start = text[..at].char_indices().rev().take_while(|(_, c)| word(*c)).last().map_or(at, |(i, _)| i);
    let end = text[at..].char_indices().find(|(_, c)| !word(*c)).map_or(text.len(), |(i, _)| at + i);
    (index, start, end)
}

// ===========================================================================
// Waveform
// ===========================================================================

/// Onda de um áudio (mensagem de voz, gravação): barras com a intensidade de cada trecho,
/// a parte já tocada em destaque. Arrastar dispara `on_change` (a posição nova, a cada passo);
/// soltar, ou clicar, `on_seek` (em segundos), como no `SeekBar`. Com o foco, ← e → andam 5 s
/// (com Shift, 10), Home e End vão às pontas.
pub struct Waveform {
    pub base: ControlBase,
    /// A posição tocada, em segundos: a onda fica em destaque até ela.
    pub position: f64,
    /// A duração do áudio, em segundos (a largura inteira da onda); 0: nada tocado em destaque.
    pub duration: f64,
    /// Barra de busca de player: trilho fino com o polegar e a onda embaixo, discreta
    /// (sem ela, a onda inteira é a barra, pintada até a posição).
    pub seek_bar: bool,
    /// Com `seek_bar`: pausado, o trilho e o polegar saem na cor do texto em vez do destaque.
    pub paused: bool,
    /// As intensidades de 0 a 1, uma por barra, separadas por `;` (`0.2;0.8;0.5`). Vazio: no
    /// designer, uma onda de exemplo; em execução, nada (até o app passar a verdadeira).
    pub peaks: String,
    /// O `peaks` lido (refeito quando ele muda).
    bars: Vec<f32>,
    /// A posição de antes do arraste (o `pointer_cancel` volta a ela).
    drag_from: Option<f64>,
}

impl Default for Waveform {
    fn default() -> Self {
        let mut base = ControlBase::new(220.0, 36.0);
        base.set_cursor(aylis_core::CursorShape::Pointer).set_pan_on_touch(false).set_can_focus(true);
        Self { base, position: 0.0, duration: 10.0, seek_bar: false, paused: false, peaks: String::new(), bars: Vec::new(), drag_from: None }
    }
}

/// A onda de exemplo do designer.
fn sample_peaks() -> Vec<f32> {
    (0..48).map(|i| 0.25 + 0.6 * ((i as f32 * 0.9).sin() * (i as f32 * 0.31).cos()).abs()).collect()
}

impl Waveform {
    /// Intensidades de 0 a 1, uma por barra (a propriedade `peaks`).
    pub fn set_peaks(&mut self, peaks: Vec<f32>) {
        self.peaks = peaks.iter().map(|p| format!("{p}")).collect::<Vec<_>>().join(";");
        self.bars = peaks;
    }

    /// O `peaks` mudou pelo nome (JSON, protocolo): as barras são lidas de novo.
    fn after_set(&mut self, name: &str) {
        if name == "peaks" {
            self.bars = self.peaks.split(';').filter_map(|p| p.trim().replace(',', ".").parse::<f32>().ok()).filter(|p| p.is_finite()).collect();
        }
    }

    /// Calcula as barras a partir das amostras (-1 a 1): o pico de cada trecho.
    pub fn set_samples(&mut self, samples: &[f32], bars: usize) {
        let bars = bars.max(1);
        let chunk = samples.len().div_ceil(bars).max(1);
        let mut peaks: Vec<f32> = samples.chunks(chunk).map(|c| c.iter().fold(0.0f32, |m, s| m.max(s.abs()))).collect();
        let max = peaks.iter().copied().fold(0.0f32, f32::max);
        if max > 0.0 {
            for p in &mut peaks {
                *p /= max;
            }
        }
        self.set_peaks(peaks);
    }

    pub fn peaks(&self) -> &[f32] {
        &self.bars
    }

    /// As barras a pintar: as do app ou, no designer e sem elas, a onda de exemplo.
    fn shown_bars(&self, design: bool) -> std::borrow::Cow<'_, [f32]> {
        if self.bars.is_empty() && design { std::borrow::Cow::Owned(sample_peaks()) } else { std::borrow::Cow::Borrowed(&self.bars) }
    }

    /// Trilho de 4 px no meio, polegar de 14 (com um halo de 26 sob o mouse) e a onda,
    /// com 14 px, logo abaixo do trilho, crescendo para baixo.
    fn paint_seek_bar(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let text = ctx.theme.color("text");
        let p = if self.duration > 0.0 { (self.position / self.duration).clamp(0.0, 1.0) as f32 } else { 0.0 };
        let cy = r.y + r.height / 2.0;
        let bars = self.shown_bars(ctx.design);
        let n = bars.len();
        if n > 0 {
            let wave = text.with_opacity(0.75 * 0.55);
            let slot = r.width / n as f32;
            for (i, h) in bars.iter().enumerate() {
                let bh = (14.0 * h.clamp(0.04, 1.0)).max(1.0);
                let x = r.x + i as f32 * slot;
                canvas.fill_rect(RectF::new(x, cy + 2.0, (slot * 0.88).max(0.75), bh), 0.0, &Brush::Solid(wave));
            }
        }
        let fill = if self.paused { text.with_opacity(0.55) } else { ctx.theme.color("primary") };
        canvas.fill_rect(RectF::new(r.x, cy - 2.0, r.width, 4.0), 2.0, &Brush::Solid(text.with_opacity(0.15)));
        canvas.fill_rect(RectF::new(r.x, cy - 2.0, r.width * p, 4.0), 2.0, &Brush::Solid(fill));
        let x = r.x + r.width * p;
        if ctx.state.hover || self.drag_from.is_some() || ctx.state.focused {
            let halo = if self.paused { text.with_opacity(0.18) } else { ctx.theme.color("primary").with_opacity(0.2) };
            canvas.fill_ellipse(RectF::new(x - 13.0, cy - 13.0, 26.0, 26.0), &Brush::Solid(halo));
        }
        let thumb = if self.paused { text.with_opacity(0.85) } else { ctx.theme.color("primary") };
        canvas.fill_ellipse(RectF::new(x - 7.0, cy - 7.0, 14.0, 14.0), &Brush::Solid(thumb));
    }

    /// Põe a posição em `to` (dentro da duração) e avisa `on_change` se ela mudou.
    fn move_to(&mut self, ctx: &mut EventCtx<'_>, to: f64) -> bool {
        let to = if to.is_finite() { to.clamp(0.0, self.duration.max(0.0)) } else { 0.0 };
        if (to - self.position).abs() <= 1e-6 {
            return false;
        }
        self.position = to;
        ctx.fire("on_change", EventArgs::Value(to.into()));
        ctx.repaint();
        true
    }

    fn at(&self, x: f32) -> f64 {
        let w = self.base.bounds().width.max(1.0);
        ((x / w).clamp(0.0, 1.0) as f64) * self.duration
    }
}

impl Component for Waveform {
    leaf_control!("Waveform");

    properties! {
        position: f64 [min(0.0)] => "Data",
        duration: f64 [min(0.0)] => "Data",
        seek_bar: bool => "Appearance",
        paused: bool => "Appearance",
        peaks: String as NumberList => "Data";
        events: on_change: f64, on_seek: f64;
        on_set: after_set
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button == PointerButton::Primary {
            self.drag_from = Some(self.position);
            let to = self.at(event.position.x);
            self.move_to(ctx, to);
            ctx.repaint();
        }
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.drag_from.is_some() {
            let to = self.at(event.position.x);
            self.move_to(ctx, to);
        }
    }

    /// Soltar busca onde a posição ficou (o `on_seek`, uma vez), se ela mudou.
    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, _event: &PointerEvent) {
        if let Some(from) = self.drag_from.take() {
            if (self.position - from).abs() > 1e-6 {
                ctx.fire("on_seek", EventArgs::Value(self.position.into()));
            }
            ctx.repaint();
        }
    }

    /// Cancelado o toque: a posição volta à de antes do arraste, sem buscar.
    fn pointer_cancel(&mut self, ctx: &mut EventCtx<'_>) {
        if let Some(from) = self.drag_from.take() {
            self.move_to(ctx, from);
            ctx.repaint();
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &aylis_core::KeyEvent) {
        use aylis_core::Key;
        let step = if event.modifiers.shift { 10.0 } else { 5.0 };
        let to = match event.key {
            Key::Left => self.position - step,
            Key::Right => self.position + step,
            Key::Home => 0.0,
            Key::End => self.duration,
            _ => return,
        };
        if self.move_to(ctx, to) {
            ctx.fire("on_seek", EventArgs::Value(self.position.into()));
        }
        ctx.set_handled();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        if self.seek_bar {
            self.paint_seek_bar(canvas, ctx);
            return;
        }
        let r = ctx.rect;
        let bars = self.shown_bars(ctx.design);
        let n = bars.len();
        if n == 0 {
            return;
        }
        let played = if self.duration > 0.0 { (self.position / self.duration).clamp(0.0, 1.0) as f32 } else { 0.0 };
        let slot = r.width / n as f32;
        let bar = (slot * 0.6).clamp(1.0, 4.0);
        let primary = ctx.theme.color(if ctx.variant() == "light" { "on_primary" } else { "primary" });
        let rest = ctx.theme.color("text_muted").with_opacity(0.45);
        for (i, p) in bars.iter().enumerate() {
            let h = (r.height * p.clamp(0.06, 1.0)).max(2.0);
            let x = r.x + i as f32 * slot + (slot - bar) / 2.0;
            let color = if (i as f32 + 0.5) / n as f32 <= played { primary } else { rest };
            canvas.fill_rect(RectF::new(x, r.y + (r.height - h) / 2.0, bar, h), bar / 2.0, &Brush::Solid(color));
        }
    }
}
