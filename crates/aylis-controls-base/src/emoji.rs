//! EmojiPicker: o seletor de emoji (como o painel de emoji do teclado ou o do WhatsApp).
//! Busca em português ou inglês, categorias, grade rolável e os usados por último.

use std::cell::{Cell, RefCell};
use std::sync::OnceLock;

use aylis_core::{
    Anchors, Brush, Canvas, Component, ComponentId, ControlBase, CursorShape, Error, EventArgs, EventCtx, Key, KeyEvent, PaintCtx, PointF,
    PointerButton, PointerEvent, PropKind, PropValue, RectF, Stroke, TextAlign, TextStyle, Ui, WheelEvent, properties,
};
use aylis_core::prop::PropType;

use crate::leaf_control;

/// Um emoji da lista (`data/emoji.tsv` deste crate, gerada por `aylis-tool emoji`; dentro do
/// crate para ir junto no pacote do crates.io).
pub struct EmojiInfo {
    pub group: usize,
    pub emoji: &'static str,
    /// Nome em português (o do CLDR).
    pub name: &'static str,
    /// Palavras de busca (português e inglês), já sem acento e em minúsculas.
    words: String,
}

const DATA: &str = include_str!("../data/emoji.tsv");

/// O nome do `emoji` em português (o do CLDR), com ou sem o seletor de variação (U+FE0F);
/// `None` se não está na lista.
pub fn emoji_name(emoji: &str) -> Option<&'static str> {
    let plain = |s: &str| s.replace('\u{FE0F}', "");
    let list = emoji_list();
    list.iter().find(|i| i.emoji == emoji).or_else(|| list.iter().find(|i| plain(i.emoji) == plain(emoji))).map(|i| i.name)
}

/// O emoji sob o mouse e o nome dele (o `on_emoji_hint`).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EmojiHint {
    pub emoji: String,
    pub name: String,
}

/// O registro do [`EmojiHint`] no acesso tipado.
pub const EMOJI_HINT: aylis_core::RecordInfo = aylis_core::RecordInfo { name: "EmojiHint", fields: &[("emoji", PropKind::String), ("name", PropKind::String)] };

impl aylis_core::EventValue for EmojiHint {
    const ARG: aylis_core::EventArg = aylis_core::EventArg::Value(PropKind::Record(&EMOJI_HINT));
    fn from_args(args: &EventArgs) -> Option<Self> {
        crate::records::from_event(args)
    }
}

/// Os grupos (categorias), na ordem.
pub fn emoji_groups() -> &'static [&'static str] {
    static GROUPS: OnceLock<Vec<&'static str>> = OnceLock::new();
    GROUPS.get_or_init(|| DATA.lines().next().and_then(|l| l.strip_prefix("# grupos: ")).map(|g| g.split(';').collect()).unwrap_or_default())
}

/// Todos os emojis, na ordem do Unicode.
pub fn emoji_list() -> &'static [EmojiInfo] {
    static LIST: OnceLock<Vec<EmojiInfo>> = OnceLock::new();
    LIST.get_or_init(|| {
        DATA.lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let mut p = l.split('\t');
                let group = p.next()?.parse().ok()?;
                let emoji = p.next()?;
                let name = p.next()?;
                let words = crate::fold(&format!("{name} {}", p.next().unwrap_or("")));
                Some(EmojiInfo { group, emoji, name, words })
            })
            .collect()
    })
}

/// O ícone de cada categoria na barra (o "recentes" é o primeiro), quando o `group_icons` não
/// dá outro.
const GROUP_ICONS: [&str; 10] = ["🕘", "😀", "🧑", "🐻", "🍔", "✈️", "⚽", "💡", "❤️", "🏁"];

/// Quantos resultados a busca mostra, por padrão (o `max_results`).
pub const EMOJI_MAX_RESULTS: i64 = 200;

/// As seções do seletor como conjunto (o `hidden_groups`): os recentes e os grupos de
/// [`emoji_groups`], na ordem da barra.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct EmojiGroups(u16);

impl EmojiGroups {
    pub const NONE: EmojiGroups = EmojiGroups(0);
    pub const RECENT: EmojiGroups = EmojiGroups(1);
    pub const SMILEYS: EmojiGroups = EmojiGroups(1 << 1);
    pub const PEOPLE: EmojiGroups = EmojiGroups(1 << 2);
    pub const ANIMALS: EmojiGroups = EmojiGroups(1 << 3);
    pub const FOOD: EmojiGroups = EmojiGroups(1 << 4);
    pub const TRAVEL: EmojiGroups = EmojiGroups(1 << 5);
    pub const ACTIVITIES: EmojiGroups = EmojiGroups(1 << 6);
    pub const OBJECTS: EmojiGroups = EmojiGroups(1 << 7);
    pub const SYMBOLS: EmojiGroups = EmojiGroups(1 << 8);
    pub const FLAGS: EmojiGroups = EmojiGroups(1 << 9);

    /// Nomes na mesma ordem dos bits (a das seções).
    pub const NAMES: [&'static str; 10] = ["recent", "smileys", "people", "animals", "food", "travel", "activities", "objects", "symbols", "flags"];

    pub const fn contains(self, other: EmojiGroups) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn union(self, other: EmojiGroups) -> EmojiGroups {
        EmojiGroups(self.0 | other.0)
    }

    /// Tem a seção `index` (0: os recentes; daí em diante, o grupo `index - 1` de
    /// [`emoji_groups`])?
    pub const fn has_section(self, index: usize) -> bool {
        index < Self::NAMES.len() && self.0 & (1 << index) != 0
    }

    pub fn names(self) -> Vec<String> {
        Self::NAMES.iter().enumerate().filter(|(i, _)| self.has_section(*i)).map(|(_, n)| n.to_string()).collect()
    }

    /// Monta a partir dos nomes (`"flags"`, `"people"`...). `None` se algum nome for inválido.
    pub fn from_names<I, S>(names: I) -> Option<EmojiGroups>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut bits = 0u16;
        for name in names {
            let i = Self::NAMES.iter().position(|n| n.eq_ignore_ascii_case(name.as_ref().trim()))?;
            bits |= 1 << i;
        }
        Some(EmojiGroups(bits))
    }
}

impl std::ops::BitOr for EmojiGroups {
    type Output = EmojiGroups;
    fn bitor(self, other: EmojiGroups) -> EmojiGroups {
        self.union(other)
    }
}

impl From<EmojiGroups> for PropValue {
    fn from(v: EmojiGroups) -> Self {
        PropValue::Set(v.names())
    }
}

/// Uma lista de nomes ou um texto separado por vírgulas (`"flags,people"`), como as âncoras.
impl PropType for EmojiGroups {
    const KIND: PropKind = PropKind::Set(&EmojiGroups::NAMES);
    fn to_value(&self) -> PropValue {
        (*self).into()
    }
    fn from_value(value: PropValue) -> aylis_core::Result<Self> {
        let parsed = match &value {
            PropValue::Null => Some(EmojiGroups::NONE),
            PropValue::Set(names) => EmojiGroups::from_names(names),
            PropValue::String(s) | PropValue::Enum(s) => EmojiGroups::from_names(s.split(',').map(str::trim).filter(|p| !p.is_empty())),
            _ => return Err(Error::TypeMismatch { property: String::new(), expected: "set", got: value.kind_name() }),
        };
        parsed.ok_or_else(|| Error::InvalidValue { property: String::new(), message: format!("grupos inválidos; use: {}", EmojiGroups::NAMES.join(", ")) })
    }
}

/// As palavras de um texto já dobrado (sem acento, minúsculas), partidas no que não é letra
/// nem número.
fn words_of(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty())
}

const SEARCH: f32 = 40.0;
const BAR: f32 = 40.0;
const CELL: f32 = 44.0;
const TITLE: f32 = 26.0;

/// Seletor de emoji. Tocar num emoji dispara `on_select` (o emoji em `EventArgs::Text`) e o
/// põe nos recentes (`recent`, separados por espaço; o app pode guardar e devolver).
pub struct EmojiPicker {
    pub base: ControlBase,
    /// A busca (o campo de cima; também dá para mudar pelo código).
    pub filter: String,
    /// Os usados por último, separados por espaço (o mais novo primeiro); o app pode guardar e
    /// devolver.
    pub recent: String,
    /// Quantos recentes guardar.
    pub max_recent: i64,
    /// As seções que não aparecem: somem da grade, da barra e da busca.
    pub hidden_groups: EmojiGroups,
    /// Os emojis que não aparecem, separados por espaço (como o `recent`): somem da grade, da
    /// busca e dos recentes, sem deixar a célula vazia. O seletor de variação (U+FE0F) não
    /// conta: `☺` e `☺️` são o mesmo.
    pub hidden_emojis: String,
    /// Quantos resultados a busca mostra (0: todos).
    pub max_results: i64,
    /// Esconde o emoji que a fonte do sistema não desenha (o quadradinho, ou a sequência com
    /// ZWJ que sai em partes). Onde o renderizador não sabe dizer (o navegador), mostra.
    pub hide_unsupported: bool,
    /// O ícone de cada seção na barra, na ordem de [`EmojiGroups::NAMES`]:
    /// o nome de um ícone do Aylis (`clock`, `material:pets`) ou um texto (um emoji). Vazio: o
    /// emoji de sempre.
    pub group_icons: Vec<String>,
    /// O texto quando a busca não acha nada (vazio: "Nenhum resultado", traduzido).
    pub empty_text: String,
    /// Mostra como dica o nome do emoji sob o mouse. O `on_emoji_hint` pergunta antes: responder
    /// `hint` troca o texto, e recusar deixa sem dica.
    pub emoji_hints: bool,
    /// O emoji da dica de agora e a dica do controle, que volta quando o mouse sai dele.
    hinted: Option<&'static str>,
    own_hint: Option<String>,
    scroll: f32,
    /// Da fonte de cada emoji de [`emoji_list`]: desenha (`true`) ou não, com a geração das
    /// fontes registradas em que foi consultado. Consultado aos poucos a partir da primeira
    /// pintura (veja `check_fonts`); o que falta consultar aparece.
    supported: RefCell<Option<(u64, Vec<bool>)>>,
    hover: Cell<Option<usize>>,
    /// O emoji do teclado, contado do primeiro da grade (as seções em seguida); `None`: o
    /// teclado está na busca.
    cursor: Option<usize>,
    /// Da última pintura: (retângulo, emoji) das células e (retângulo, seção) da barra.
    cells: RefCell<Vec<(RectF, &'static str)>>,
    tabs: RefCell<Vec<(RectF, usize)>>,
    /// Onde cada seção começa (no conteúdo rolável) e a altura total.
    sections: RefCell<(Vec<f32>, f32)>,
    /// O campo da busca: um `Edit` de verdade (cursor, seleção, colar, IME), criado quando o
    /// seletor ganha o foco fora do designer. Antes a busca era desenhada à mão e só escrevia
    /// no fim (item 110 de um app).
    search: Cell<Option<ComponentId>>,
    /// As chaves dos emojis já desenhados uma vez (no Direct2D, guardados como imagem por
    /// [`Canvas::begin_cached`]): o emoji colorido custa perto de 0,7 ms no primeiro desenho no
    /// Direct2D e ~1,5 ms no Skia, e a grade com ~40 à vista passava de 30 ms por quadro. Os
    /// novos entram aos poucos (veja `draw_emoji`).
    drawn: RefCell<std::collections::HashSet<u64>>,
}

impl Default for EmojiPicker {
    fn default() -> Self {
        let mut base = ControlBase::new(360.0, 360.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer).set_clip_children(true);
        Self {
            base,
            filter: String::new(),
            recent: String::new(),
            max_recent: 24,
            hidden_groups: EmojiGroups::NONE,
            hidden_emojis: String::new(),
            max_results: EMOJI_MAX_RESULTS,
            hide_unsupported: true,
            group_icons: Vec::new(),
            empty_text: String::new(),
            emoji_hints: false,
            hinted: None,
            own_hint: None,
            scroll: 0.0,
            supported: RefCell::default(),
            hover: Cell::new(None),
            cursor: None,
            cells: RefCell::default(),
            tabs: RefCell::default(),
            sections: RefCell::default(),
            search: Cell::new(None),
            drawn: RefCell::default(),
        }
    }
}

impl EmojiPicker {
    /// As seções a mostrar: (título, emojis). Com busca, uma seção só com o que combina. Os
    /// títulos saem pelo dicionário do app ([`aylis_core::tr`]), como o resto do controle.
    ///
    /// A busca acha o emoji em que cada termo digitado começa uma palavra do nome ou das
    /// palavras de busca (`cor` acha "coração", não "decorado"), até `max_results`. As seções de
    /// `hidden_groups` e os emojis que a fonte não desenha (`hide_unsupported`, depois da
    /// primeira pintura) ficam de fora.
    pub fn sections(&self) -> Vec<(String, Vec<&'static str>)> {
        self.section_list().into_iter().map(|(_, title, items)| (title, items)).collect()
    }

    /// As seções com o número de cada uma (0: recentes; 1 em diante: os grupos; a busca,
    /// `usize::MAX`).
    fn section_list(&self) -> Vec<(usize, String, Vec<&'static str>)> {
        let list = emoji_list();
        let supported = self.supported.borrow();
        let mask = supported.as_ref().filter(|_| self.hide_unsupported).map(|(_, m)| m.as_slice());
        let plain = |s: &str| s.replace('\u{FE0F}', "");
        let hidden: std::collections::HashSet<String> = self.hidden_emojis.split_whitespace().map(plain).collect();
        let shown = |i: usize, e: &EmojiInfo| {
            !self.hidden_groups.has_section(e.group + 1) && mask.is_none_or(|m| m.get(i).copied().unwrap_or(true)) && (hidden.is_empty() || !(if e.emoji.contains('\u{FE0F}') { hidden.contains(&plain(e.emoji)) } else { hidden.contains(e.emoji) }))
        };
        let query = crate::fold(self.filter.trim());
        if !query.is_empty() {
            let terms: Vec<&str> = words_of(&query).collect();
            let limit = if self.max_results > 0 { self.max_results as usize } else { usize::MAX };
            let found = list
                .iter()
                .enumerate()
                .filter(|(i, e)| shown(*i, e))
                .filter(|(_, e)| {
                    if terms.is_empty() {
                        // Só sinais (o próprio emoji colado): o emoji igual.
                        e.emoji == self.filter.trim()
                    } else {
                        terms.iter().all(|t| words_of(&e.words).any(|w| w.starts_with(t)))
                    }
                })
                .map(|(_, e)| e.emoji)
                .take(limit)
                .collect();
            return vec![(usize::MAX, aylis_core::tr("Resultados"), found)];
        }
        let mut out = Vec::new();
        if !self.hidden_groups.has_section(0) {
            let recent: Vec<&'static str> = self
                .recent
                .split_whitespace()
                .filter_map(|r| list.iter().enumerate().find(|(_, e)| e.emoji == r).filter(|(i, e)| shown(*i, e)).map(|(_, e)| e.emoji))
                .collect();
            out.push((0, aylis_core::tr("Recentes"), recent));
        }
        for (g, title) in emoji_groups().iter().enumerate() {
            if self.hidden_groups.has_section(g + 1) {
                continue;
            }
            let items = list.iter().enumerate().filter(|(i, e)| e.group == g && shown(*i, e)).map(|(_, e)| e.emoji).collect();
            out.push((g + 1, aylis_core::tr(title), items));
        }
        out
    }

    /// Consulta, uma vez (e de novo só quando o app registra fontes), quais emojis a fonte do
    /// sistema desenha ([`aylis_core::TextService::has_glyphs`]); sem o serviço ou sem resposta,
    /// mostra. A consulta dos ~1.900 passa de um quadro na primeira vez (~150 ms no Skia), então
    /// vai aos poucos, no limite do quadro: devolve `true` se ainda falta consultar.
    fn check_fonts(&self, ui: &Ui, style: &TextStyle, start: web_time::Instant) -> bool {
        if !self.hide_unsupported {
            return false;
        }
        let generation = aylis_core::fonts::generation();
        let list = emoji_list();
        let mut supported = self.supported.borrow_mut();
        if supported.as_ref().is_some_and(|(g, m)| *g == generation && m.len() == list.len()) {
            return false;
        }
        let Some(service) = ui.services().text.as_deref() else { return false };
        if supported.as_ref().is_none_or(|(g, _)| *g != generation) {
            *supported = Some((generation, Vec::with_capacity(list.len())));
        }
        let Some((_, mask)) = supported.as_mut() else { return false };
        for e in &list[mask.len()..] {
            mask.push(service.has_glyphs(e.emoji, style).unwrap_or(true));
            if start.elapsed().as_secs_f64() * 1000.0 > frame_budget_ms(ui) {
                break;
            }
        }
        mask.len() < list.len()
    }

    /// O ícone da seção `index` na barra: o do `group_icons` ou o emoji de sempre.
    fn group_icon(&self, index: usize) -> &str {
        self.group_icons
            .get(index)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| GROUP_ICONS.get(index).copied().unwrap_or(""))
    }

    fn columns(&self) -> usize {
        ((self.base.bounds().width - 8.0) / CELL).floor().max(1.0) as usize
    }

    fn pick(&mut self, ctx: &mut EventCtx<'_>, emoji: &'static str) {
        let mut recent: Vec<&str> = self.recent.split_whitespace().filter(|r| *r != emoji).collect();
        recent.insert(0, emoji);
        recent.truncate(self.max_recent.max(0) as usize);
        self.recent = recent.join(" ");
        ctx.fire("on_select", EventArgs::Text(emoji.to_string()));
        ctx.repaint();
    }

    /// As linhas da grade: o topo no conteúdo, o primeiro emoji e quantos.
    fn grid_lines(&self) -> Vec<(f32, usize, usize)> {
        let cols = self.columns();
        let (mut y, mut index) = (0.0, 0);
        let mut out = Vec::new();
        for (_, _, items) in self.section_list().iter().filter(|(_, _, items)| !items.is_empty()) {
            y += TITLE;
            for line in items.chunks(cols) {
                out.push((y, index, line.len()));
                index += line.len();
                y += CELL;
            }
        }
        out
    }

    /// A tecla anda pela grade? Da busca, só a seta para baixo entra nela; o resto continua
    /// do campo.
    fn uses_key(&self, event: &KeyEvent) -> bool {
        let m = event.modifiers;
        if m.ctrl || m.alt || m.meta || m.shift {
            return false;
        }
        match self.cursor {
            None => event.key == Key::Down,
            Some(_) => matches!(event.key, Key::Down | Key::Up | Key::Left | Key::Right | Key::PageUp | Key::PageDown | Key::Enter),
        }
    }

    /// Anda pela grade (ou escolhe, no Enter). A seta para cima na primeira linha volta à busca.
    fn grid_key(&mut self, ctx: &mut EventCtx<'_>, key: Key) {
        let lines = self.grid_lines();
        let Some(&(last_top, last_first, last_len)) = lines.last() else { return };
        let count = last_first + last_len;
        let view = (self.base.bounds().height - SEARCH - BAR).max(CELL);
        let Some(at) = self.cursor.map(|c| c.min(count - 1)) else {
            // Entra pela primeira linha inteira à vista.
            let first = lines.iter().find(|l| l.0 >= self.scroll).map_or(last_first, |l| l.1);
            self.show_cursor(ctx, &lines, first, view, last_top);
            return;
        };
        let line = lines.iter().rposition(|l| l.1 <= at).unwrap_or(0);
        let column = at - lines[line].1;
        let in_line = |n: usize| lines[n].1 + column.min(lines[n].2 - 1);
        let page = ((view / CELL) as usize).max(1);
        let to = match key {
            Key::Enter => return self.pick_at(ctx, at),
            Key::Left => at.saturating_sub(1),
            Key::Right => (at + 1).min(count - 1),
            Key::Up if line == 0 => {
                self.cursor = None;
                self.scroll = 0.0;
                ctx.repaint();
                return;
            }
            Key::Up => in_line(line - 1),
            Key::Down => in_line((line + 1).min(lines.len() - 1)),
            Key::PageUp => in_line(line.saturating_sub(page)),
            _ => in_line((line + page).min(lines.len() - 1)),
        };
        self.show_cursor(ctx, &lines, to, view, last_top);
    }

    /// Põe o cursor no emoji `index` e rola até a linha dele (com o título, na primeira).
    fn show_cursor(&mut self, ctx: &mut EventCtx<'_>, lines: &[(f32, usize, usize)], index: usize, view: f32, last_top: f32) {
        self.cursor = Some(index);
        let line = lines.iter().rposition(|l| l.1 <= index).unwrap_or(0);
        let top = lines[line].0;
        let titled = line == 0 || lines[line - 1].0 + CELL < top;
        let from = if titled { top - TITLE } else { top };
        let max = (last_top + CELL - view).max(0.0);
        self.scroll = self.scroll.min(from).max(top + CELL - view).clamp(0.0, max);
        ctx.repaint();
    }

    /// Escolhe o emoji do teclado. Os recentes crescem com ele: o cursor continua no mesmo.
    fn pick_at(&mut self, ctx: &mut EventCtx<'_>, at: usize) {
        let recents = |p: &Self| p.section_list().iter().find(|s| s.0 == 0).map_or(0, |s| s.2.len());
        let Some(emoji) = self.section_list().into_iter().flat_map(|(_, _, items)| items).nth(at) else { return };
        let before = recents(self);
        let lines = self.grid_lines().len();
        self.pick(ctx, emoji);
        self.cursor = Some(if at < before { 0 } else { at - before + recents(self) });
        // Uma linha a mais nos recentes: a grade não pula debaixo de quem está escolhendo.
        let extra = self.grid_lines().len() as f32 - lines as f32;
        if self.scroll > 0.0 && at >= before {
            self.scroll = (self.scroll + extra * CELL).max(0.0);
        }
    }

    /// O campo da busca (criado na primeira vez, fora do designer): fica sobre a pílula de
    /// cima, depois da lupa, e cada letra digitada vira o `filter`.
    fn search_edit(&self, ctx: &mut EventCtx<'_>) -> Option<ComponentId> {
        if let Some(edit) = self.search.get().filter(|&e| ctx.ui.contains(e)) {
            return Some(edit);
        }
        if ctx.ui.design_mode() {
            return None;
        }
        let me = ctx.id;
        let edit = ctx.ui.create("Edit", Some(me)).ok()?;
        let width = self.base.bounds().width;
        if let Some(cb) = ctx.ui.control_mut(edit) {
            cb.set_rect(40.0, 6.0, (width - 56.0).max(20.0), SEARCH - 10.0);
            cb.set_anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT);
        }
        let _ = ctx.ui.set_prop(edit, "plain", true);
        let _ = ctx.ui.set_prop(edit, "placeholder", ctx.ui.tr("Buscar emoji"));
        let _ = ctx.ui.set_prop(edit, "text", self.filter.clone());
        ctx.ui.on(edit, "on_change", move |ui, edit, _| {
            if let Ok(PropValue::String(text)) = ui.get_prop(edit, "text") {
                let _ = ui.set_prop(me, "filter", text);
            }
        });
        // Esc apaga a busca (como antes); com ela vazia, segue para quem estiver em volta.
        ctx.ui.on(edit, "on_key_down", move |ui, edit, args| {
            if let EventArgs::Key(k) = args {
                if k.key == Key::Escape && ui.get_prop(edit, "text").is_ok_and(|t| t != PropValue::String(String::new())) {
                    let _ = ui.set_prop(edit, "text", "");
                    let _ = ui.set_prop(me, "filter", "");
                }
                // As teclas da grade não chegam ao campo.
                if ui.get::<EmojiPicker>(me).is_some_and(|p| p.uses_key(k)) {
                    ui.refuse("");
                    ui.send_message(me, &GridKey(Some(k.key)));
                }
            }
        });
        ctx.ui.on(edit, "on_exit", move |ui, _, _| {
            ui.send_message(me, &GridKey(None));
        });
        self.search.set(Some(edit));
        Some(edit)
    }

    /// A dica do emoji sob o mouse (`None`: nenhum), no lugar da do controle.
    fn hint_emoji(&mut self, ctx: &mut EventCtx<'_>, emoji: Option<&'static str>, at: PointF) {
        let emoji = emoji.filter(|_| self.emoji_hints);
        if emoji == self.hinted {
            return;
        }
        self.hinted = emoji;
        let text = emoji.and_then(|e| {
            let name = emoji_name(e).unwrap_or(e).to_string();
            let args = EventArgs::Text(crate::records::to_json(&EmojiHint { emoji: e.to_string(), name: name.clone() }));
            match ctx.ui.ask(ctx.id, "on_emoji_hint", &args) {
                aylis_core::Asked::Answered(aylis_core::Answer::Refused(_)) => Some(String::new()),
                aylis_core::Asked::Answered(answer) => Some(answer.value("hint").and_then(|v| v.to_str().ok()).map_or(name, str::to_string)),
                aylis_core::Asked::Deferred(_) => Some(name),
            }
        });
        match text {
            Some(text) => {
                if self.own_hint.is_none() {
                    self.own_hint = Some(self.base.hint().to_string());
                }
                self.base.set_hint(text);
            }
            None => {
                if let Some(own) = self.own_hint.take() {
                    self.base.set_hint(own);
                }
            }
        }
        let shown = !self.base.hint().is_empty();
        ctx.ui.restart_hint(ctx.id, shown, at);
    }

    fn max_scroll(&self) -> f32 {
        let view = self.base.bounds().height - SEARCH - BAR;
        (self.sections.borrow().1 - view).max(0.0)
    }
}

impl Component for EmojiPicker {
    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    leaf_control!("EmojiPicker");

    properties! {
        filter: String => "Data",
        recent: String => "Data",
        max_recent: i64 [min(0.0), max(1000.0)] => "Behavior",
        hidden_groups: EmojiGroups => "Behavior",
        hidden_emojis: String => "Behavior",
        max_results: i64 [min(0.0), max(10000.0)] => "Behavior",
        hide_unsupported: bool => "Behavior",
        group_icons: Vec<String> => "Appearance",
        empty_text: String => "Appearance",
        emoji_hints: bool => "Behavior";
        events: on_select: String, on_emoji_hint: EmojiHint
    }

    fn accepts_text(&self) -> bool {
        true
    }

    /// Com o foco, o campo da busca recebe o teclado.
    fn focus_enter(&mut self, ctx: &mut EventCtx<'_>) {
        if let Some(edit) = self.search_edit(ctx) {
            ctx.request_focus(edit);
        }
    }

    /// Da busca: uma tecla para a grade, ou o foco que saiu (o cursor some).
    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn std::any::Any) {
        match message.downcast_ref::<GridKey>() {
            Some(GridKey(Some(key))) => self.grid_key(ctx, *key),
            Some(GridKey(None)) if self.cursor.take().is_some() => ctx.repaint(),
            _ => {}
        }
    }

    fn captures_key(&self, event: &KeyEvent) -> bool {
        event.key == Key::Enter && self.uses_key(event)
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if name == "filter" {
            // Pelo código ou pelo campo: a grade volta ao começo, e o campo mostra a busca.
            self.scroll = 0.0;
            self.cursor = None;
            if let Some(edit) = self.search.get().filter(|&e| ctx.ui.contains(e)) {
                if ctx.ui.get_prop(edit, "text").ok() != Some(PropValue::String(self.filter.clone())) {
                    let _ = ctx.ui.set_prop(edit, "text", self.filter.clone());
                }
            }
            ctx.repaint();
        }
    }

    /// Sem o campo (no designer, ou antes de ele existir): o texto vai direto para a busca.
    fn text_input(&mut self, ctx: &mut EventCtx<'_>, text: &str) {
        if let Some(edit) = self.search_edit(ctx) {
            let mut filter = self.filter.clone();
            filter.extend(text.chars().filter(|c| !c.is_control()));
            let _ = ctx.ui.set_prop(edit, "text", filter.clone());
            self.filter = filter;
            ctx.request_focus(edit);
        } else {
            self.filter.extend(text.chars().filter(|c| !c.is_control()));
        }
        self.scroll = 0.0;
        ctx.repaint();
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if self.uses_key(event) {
            self.grid_key(ctx, event.key);
            ctx.set_handled();
            return;
        }
        match event.key {
            Key::Backspace => {
                self.filter.pop();
            }
            Key::Escape => self.filter.clear(),
            _ => return,
        }
        self.scroll = 0.0;
        ctx.set_handled();
        ctx.repaint();
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        let target = (self.scroll - event.delta.y).clamp(0.0, self.max_scroll());
        if target != self.scroll {
            self.scroll = target;
            ctx.repaint();
            ctx.set_handled();
        }
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let hit = self.cells.borrow().iter().position(|(r, _)| r.contains(event.position));
        if hit != self.hover.get() {
            self.hover.set(hit);
            ctx.repaint();
        }
        // Pelo emoji, não pela célula: a rolagem troca o que está sob o mouse.
        let emoji = hit.and_then(|i| self.cells.borrow().get(i).map(|(_, e)| *e));
        self.hint_emoji(ctx, emoji, event.position);
    }

    fn pointer_leave(&mut self, ctx: &mut EventCtx<'_>) {
        self.hover.set(None);
        self.hinted = None;
        if let Some(own) = self.own_hint.take() {
            self.base.set_hint(own);
        }
        ctx.repaint();
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button != PointerButton::Primary {
            return;
        }
        ctx.request_focus(ctx.id);
        let tab = self.tabs.borrow().iter().find(|(r, _)| r.contains(event.position)).map(|(_, s)| *s);
        if let Some(section) = tab {
            self.filter.clear();
            let start = self.sections.borrow().0.get(section).copied().unwrap_or(0.0);
            self.scroll = start.min(self.max_scroll());
            ctx.repaint();
            return;
        }
        let cell = self.cells.borrow().iter().find(|(r, _)| r.contains(event.position)).map(|(_, e)| *e);
        if let Some(emoji) = cell {
            self.pick(ctx, emoji);
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let theme = ctx.theme;
        canvas.fill_rect(r, ctx.style.radius.max(8.0), &Brush::Solid(theme.color("surface")));
        canvas.stroke_rect(r.inflate(-0.5), ctx.style.radius.max(8.0), &Stroke::new(theme.color("border"), 1.0));

        // Busca.
        let search = RectF::new(r.x + 8.0, r.y + 6.0, r.width - 16.0, SEARCH - 10.0);
        canvas.fill_rect(search, search.height / 2.0, &Brush::Solid(theme.color("background")));
        ctx.draw_icon(canvas, "search", RectF::new(search.x + 8.0, search.y + (search.height - 16.0) / 2.0, 16.0, 16.0), theme.color("text_muted"));
        // Com o campo da busca (o `Edit` filho), ele desenha o texto, o cursor e a seleção; sem
        // ele (no designer), o texto pintado aqui.
        if self.search.get().is_none() {
            let mut t = ctx.text_style();
            let text_r = RectF::new(search.x + 32.0, search.y, search.width - 40.0, search.height);
            if self.filter.is_empty() {
                t.color = theme.color("text_muted");
                canvas.draw_text(&ctx.ui.tr("Buscar emoji"), text_r, &t);
            } else {
                canvas.draw_text(&self.filter, text_r, &t);
            }
            if ctx.state.focused {
                let w = canvas.measure_text(&self.filter, &ctx.text_style()).width;
                let x = text_r.x + w + 1.0;
                canvas.draw_line(PointF::new(x, search.y + 7.0), PointF::new(x, search.bottom() - 7.0), &Stroke::new(theme.color("text"), 1.5));
            }
        }

        // Seções: onde cada uma começa (para a barra e a rolagem).
        let mut et = ctx.text_style();
        et.h_align = TextAlign::Center;
        et.font.size = 28.0;
        // O limite do quadro (veja `draw_emoji`), dividido entre a consulta das fontes e os
        // emojis ainda não desenhados.
        let frame_start = web_time::Instant::now();
        let checking = self.check_fonts(ctx.ui, &et, frame_start);
        let listed = self.section_list();
        let ids: Vec<usize> = listed.iter().map(|(id, _, _)| *id).collect();
        let sections: Vec<(String, Vec<&'static str>)> = listed.into_iter().map(|(_, title, items)| (title, items)).collect();
        let cols = self.columns();
        let mut starts = Vec::with_capacity(sections.len());
        let mut y = 0.0;
        for (_, items) in &sections {
            starts.push(y);
            if !items.is_empty() {
                y += TITLE + (items.len().div_ceil(cols)) as f32 * CELL;
            }
        }
        *self.sections.borrow_mut() = (starts.clone(), y);

        let mut budget = Budget { start: frame_start, limit_ms: frame_budget_ms(ctx.ui), pending: false };

        // Barra das categorias (sem busca).
        let mut tabs = Vec::new();
        let bar = RectF::new(r.x, r.y + SEARCH, r.width, BAR);
        if self.filter.trim().is_empty() && !ids.is_empty() {
            let n = ids.len();
            let w = (bar.width - 8.0) / n as f32;
            let current = starts.iter().rposition(|&s| s <= self.scroll + 1.0).unwrap_or(0);
            let mut it = ctx.text_style();
            it.h_align = TextAlign::Center;
            it.font.size = 18.0;
            for (i, id) in ids.iter().enumerate() {
                let cell = RectF::new(bar.x + 4.0 + w * i as f32, bar.y + 4.0, w, BAR - 8.0);
                if i == current {
                    canvas.fill_rect(cell.inflate(-2.0), 8.0, &Brush::Solid(theme.color("primary").with_opacity(0.15)));
                }
                let icon = self.group_icon(*id);
                // O nome de um ícone do Aylis vira o ícone; o resto (um emoji), texto.
                if ctx.ui.icon(icon).is_some() {
                    let color = if i == current { theme.color("primary") } else { theme.color("text_muted") };
                    let side = 20.0f32.min(cell.height).min(cell.width);
                    ctx.draw_icon(canvas, icon, RectF::new(cell.x + (cell.width - side) / 2.0, cell.y + (cell.height - side) / 2.0, side, side), color);
                } else {
                    self.draw_emoji(canvas, icon, cell, &it, &mut budget);
                }
                tabs.push((cell, i));
            }
        }
        *self.tabs.borrow_mut() = tabs;
        canvas.draw_line(PointF::new(r.x, bar.bottom()), PointF::new(r.right(), bar.bottom()), &Stroke::new(theme.color("border"), 1.0));

        // Grade.
        let area = RectF::new(r.x + 4.0, bar.bottom(), r.width - 8.0, r.bottom() - bar.bottom());
        canvas.save();
        canvas.clip_rect(area);
        let mut cells = Vec::new();
        let mut title = ctx.text_style();
        title.color = theme.color("text_muted");
        title.font.size = (title.font.size - 1.0).max(10.0);
        let hover = self.hover.get();
        let mut next = 0;
        for ((name, items), start) in sections.iter().zip(&starts) {
            if items.is_empty() {
                continue;
            }
            let first = next;
            next += items.len();
            let top = area.y + start - self.scroll;
            let height = TITLE + items.len().div_ceil(cols) as f32 * CELL;
            if top + height < area.y || top > area.bottom() {
                continue; // fora da vista
            }
            canvas.draw_text(name, RectF::new(area.x + 6.0, top, area.width - 12.0, TITLE), &title);
            for (i, emoji) in items.iter().enumerate() {
                let cell = RectF::new(area.x + (i % cols) as f32 * CELL, top + TITLE + (i / cols) as f32 * CELL, CELL, CELL);
                if cell.bottom() < area.y || cell.y > area.bottom() {
                    continue;
                }
                if hover == Some(cells.len()) {
                    canvas.fill_rect(cell.inflate(-2.0), 8.0, &Brush::Solid(theme.color("text").with_opacity(0.08)));
                }
                if self.cursor == Some(first + i) {
                    let ring = cell.inflate(-2.0);
                    canvas.fill_rect(ring, 8.0, &Brush::Solid(theme.color("primary").with_opacity(0.15)));
                    canvas.stroke_rect(ring, 8.0, &Stroke::new(theme.color("primary"), 2.0));
                }
                self.draw_emoji(canvas, emoji, cell, &et, &mut budget);
                cells.push((cell, *emoji));
            }
        }
        if sections.iter().all(|(_, items)| items.is_empty()) {
            let mut nt = ctx.text_style();
            nt.h_align = TextAlign::Center;
            nt.color = theme.color("text_muted");
            let empty = if self.empty_text.is_empty() { ctx.ui.tr("Nenhum resultado") } else { self.empty_text.clone() };
            canvas.draw_text(&empty, RectF::new(area.x, area.y + 20.0, area.width, 30.0), &nt);
        }
        canvas.restore();
        *self.cells.borrow_mut() = cells;
        if budget.pending || checking {
            ctx.request_frame();
        }
    }
}

/// Da busca para a grade: a tecla que anda por ela, ou `None` quando o foco sai do campo.
struct GridKey(Option<Key>);

/// Quanto tempo um quadro gasta desenhando emojis ainda não guardados: passou disso, os outros
/// ficam para os quadros seguintes (a grade aparece aos poucos, sem travar a rolagem).
const EMOJI_FRAME_BUDGET_MS: f64 = 8.0;

/// O limite do quadro: o [`EMOJI_FRAME_BUDGET_MS`] só na pintura para janelas
/// ([`Ui::live_paint`]); na captura de um quadro só (o PNG, a documentação), sem limite, para a
/// grade sair inteira.
fn frame_budget_ms(ui: &Ui) -> f64 {
    if ui.live_paint() { EMOJI_FRAME_BUDGET_MS } else { f64::INFINITY }
}

struct Budget {
    start: web_time::Instant,
    limit_ms: f64,
    /// Ficou emoji sem desenhar: pede mais um quadro.
    pending: bool,
}

impl EmojiPicker {
    /// Desenha um emoji guardando o desenho como imagem pela chave (o texto, o tamanho, a cor e
    /// o tamanho da célula), onde o renderizador não guarda os glifos. O ainda não guardado só
    /// sai enquanto houver tempo no quadro.
    fn draw_emoji(&self, canvas: &mut dyn Canvas, emoji: &str, cell: RectF, style: &TextStyle, budget: &mut Budget) {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        // A geração das fontes: outra escolha de bandeiras (`aylis_core::emoji_flags`) redesenha.
        (aylis_core::fonts::generation(), emoji, style.font.size.to_bits(), style.font.family.as_str(), [style.color.r, style.color.g, style.color.b, style.color.a], cell.width.to_bits(), cell.height.to_bits()).hash(&mut h);
        let key = h.finish();
        let known = self.drawn.borrow().contains(&key);
        if !known && budget.start.elapsed().as_secs_f64() * 1000.0 > budget.limit_ms {
            budget.pending = true;
            return;
        }
        // O Skia guarda os glifos: guardar a imagem só encareceria o primeiro desenho. Mas o
        // primeiro desenho de cada emoji (~1,5 ms) também entra no limite do quadro.
        if canvas.caches_glyphs() {
            canvas.draw_text(emoji, cell, style);
            self.drawn.borrow_mut().insert(key);
            return;
        }
        if canvas.begin_cached(key, cell) {
            return;
        }
        canvas.draw_text(emoji, cell, style);
        canvas.end_cached();
        self.drawn.borrow_mut().insert(key);
    }
}


// As seções da barra e os emojis à vista (pelo nome) para leitores de tela e automação;
// clicar num emoji o escolhe, numa seção rola até ela.
impl aylis_core::AccessibleItems for EmojiPicker {
    fn access_items(&self, _: &Ui, _: ComponentId) -> Vec<aylis_core::automation::AccessItem> {
        use aylis_core::automation::{AccessItem, ItemRole};
        let names = EmojiGroups::NAMES;
        let mut out: Vec<AccessItem> = self.tabs.borrow().iter().map(|(r, s)| AccessItem::new(ItemRole::Tab, names.get(*s).copied().unwrap_or_default()).rect(*r)).collect();
        for (r, e) in self.cells.borrow().iter() {
            let name = emoji_list().iter().find(|i| i.emoji == *e).map_or(*e, |i| i.name);
            out.push(AccessItem::new(ItemRole::Button, name).rect(*r));
        }
        out
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: aylis_core::automation::ItemAction) -> bool {
        let tabs = self.tabs.borrow().len();
        if index < tabs {
            let section = self.tabs.borrow()[index].1;
            self.filter.clear();
            let start = self.sections.borrow().0.get(section).copied().unwrap_or(0.0);
            self.scroll = start.min(self.max_scroll());
            ctx.repaint();
            return true;
        }
        let Some(emoji) = self.cells.borrow().get(index - tabs).map(|(_, e)| *e) else { return false };
        self.pick(ctx, emoji);
        true
    }
}
