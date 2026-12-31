//! ComboBox: lista suspensa de opções, com a pesquisa na lista aberta (`search`) e o texto
//! livre com sugestões (`free_text`).

use std::any::Any;

use aylis_core::text::fold;
use aylis_core::{
    Brush, Canvas, Component, ComponentId, ControlBase, CursorShape, EventArgs, EventCtx, Key, KeyEvent, PaintCtx, Path,
    PointF, PointerEvent, PropEnum, RectF, Stroke, TextAlign, Trimming, properties,
};

use crate::Edit;

/// Quando a lista aberta do [`ComboBox`] tem a linha da pesquisa.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ComboSearch {
    /// Só com mais opções que o `search_threshold`: o combo de 3 opções fica como era, e o de
    /// 300 ganha a pesquisa.
    #[default]
    Auto,
    /// Sempre.
    Always,
    /// Nunca: a lista só escolhe.
    Never,
}

impl PropEnum for ComboSearch {
    const NAMES: &'static [&'static str] = &["auto", "always", "never"];
    fn from_index(i: usize) -> Option<Self> {
        [ComboSearch::Auto, ComboSearch::Always, ComboSearch::Never].get(i).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// O `search` de um ComboBox novo (o lugar único para trocar o padrão).
pub const DEFAULT_SEARCH: ComboSearch = ComboSearch::Auto;
/// O `search_threshold` de um ComboBox novo: com mais opções que isto, o `auto` pesquisa.
pub const DEFAULT_SEARCH_THRESHOLD: i64 = 10;
/// O convite na linha da pesquisa vazia, sem `search_placeholder` (traduzido pelo
/// [`aylis_core::messages::t`]).
pub const SEARCH_PLACEHOLDER: &str = "Digite para pesquisar";
/// A frase da lista com a pesquisa sem nenhuma opção (traduzida pelo `messages::t`).
pub const NOTHING_FOUND: &str = "Nada encontrado";

/// O desenho da seta do [`ComboBox`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ComboArrow {
    /// "v" de traço, que vira para cima com a lista aberta.
    #[default]
    Chevron,
    /// Triângulo cheio na cor do texto (o `<select>` das páginas web).
    Triangle,
}

impl PropEnum for ComboArrow {
    const NAMES: &'static [&'static str] = &["chevron", "triangle"];
    fn from_index(i: usize) -> Option<Self> {
        [ComboArrow::Chevron, ComboArrow::Triangle].get(i).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

use crate::leaf_control;

const ROW: f32 = 28.0;
/// A altura da linha da pesquisa, no topo da lista aberta.
const SEARCH_ROW: f32 = 32.0;
/// As opções à vista na lista aberta, sem `drop_down_count`.
const DEFAULT_ROWS: i64 = 10;
/// A largura da barra de rolagem da lista aberta.
const BAR: f32 = 6.0;
/// A folga da lista até a borda do form.
const EDGE: f32 = 4.0;
/// O lugar da seta, à direita do texto.
pub const ARROW_ROOM: f32 = 18.0;

/// Lista suspensa.
///
/// - `items`: a lista das opções (ou pela API, [`ComboBox::set_items`]);
/// - `item_index`: opção escolhida (-1 = nenhuma); `on_change` dispara ao mudar;
/// - clique ou Espaço/Enter abrem a lista; setas trocam a opção com a lista fechada;
/// - `drop_down_count`: quantas opções a lista aberta mostra de uma vez (10); com mais, ela
///   rola (roda, dedo, a barra à direita) e, sem lugar no form, encolhe para caber.
/// - `values`: o código de cada opção (uma lista, como `items`); `value` lê e escolhe
///   pelo código (sem `values`, pelo texto). Ligado a um dataset, `items` e `values` vêm da
///   lista e `value` grava o código.
/// - `label`, `clear_button` e o estilo `outlined` como no `Edit` (a mesma moldura,
///   [`crate::field`]): o rótulo no lugar do texto sem opção e, com foco ou opção, pequeno
///   sobre a borda; o "×" volta a nenhuma opção (`item_index` -1, com `on_change`).
/// - `search`: a linha da pesquisa no topo da lista aberta (`auto`, o padrão, só com mais
///   opções que o `search_threshold`; `always`; `never`). O foco fica no combo: uma letra abre a
///   lista já pesquisando, e o digitado filtra por palavras, em qualquer ordem, sem diferenciar
///   maiúsculas e acentos (as opções que começam com ele primeiro, cada grupo na ordem da lista).
///   A altura da lista não muda enquanto filtra; sem nenhuma, "Nada encontrado".
///   `search_placeholder` é o convite da linha vazia.
/// - `free_text`: o combo vira um campo de texto (o mesmo [`Edit`], com cursor, seleção,
///   colar, desfazer e IME) com as opções como sugestões, filtradas pela mesma regra; o digitado
///   vale mesmo sem ser opção (`value` e [`ComboBox::text`] são ele, `item_index` -1).
///   `placeholder` e `max_length` valem para o campo.
pub struct ComboBox {
    pub base: ControlBase,
    /// As opções da lista.
    pub items: Vec<String>,
    /// O código de cada opção (`;`); vazio: o código é o próprio texto.
    pub values: Vec<String>,
    /// A opção escolhida, a partir de 0; -1: nenhuma.
    pub item_index: i64,
    /// Alinhamento do texto escolhido.
    pub h_align: TextAlign,
    /// Reticências quando o texto escolhido não couber.
    pub trimming: Trimming,
    /// O desenho da seta.
    pub arrow: ComboArrow,
    /// Dado pessoal (LGPD): as gravações do `EventRecorder` mascaram o que é digitado aqui,
    /// a não ser com o `record_sensitive` dele ligado. Liga e desliga em tempo de execução.
    pub sensitive: bool,
    /// O grupo de cada opção (`;`, na ordem de `items`): a lista mostra o nome do grupo, sem
    /// clique, antes da primeira opção dele (o `<optgroup>`). Vazio: sem grupos.
    pub groups: Vec<String>,
    /// As opções desligadas, pelos índices (`["2", "5"]`): aparecem fracas e não se escolhem.
    pub disabled_items: Vec<String>,
    /// Quantas linhas a lista aberta mostra de uma vez (mínimo 1).
    /// Com mais opções, ela rola; sem lugar no form, mostra menos.
    pub drop_down_count: i64,
    /// O rótulo do campo (como o do `Edit`); vazio: sem rótulo.
    pub label: String,
    /// O "×" que limpa a escolha, com uma opção escolhida.
    pub clear_button: bool,
    /// Quando a lista aberta tem a linha da pesquisa.
    pub search: ComboSearch,
    /// Com `search` `auto`, a pesquisa liga com mais opções que isto.
    pub search_threshold: i64,
    /// O convite na linha da pesquisa vazia; vazio: "Digite para pesquisar" (traduzido).
    pub search_placeholder: String,
    /// O combo é um campo de texto com sugestões: o digitado vale mesmo sem ser opção.
    pub free_text: bool,
    /// Texto apagado no campo vazio (com `free_text`).
    pub placeholder: String,
    /// Limite de caracteres do texto digitado (com `free_text`); 0 = sem limite.
    pub max_length: usize,
    popup: Option<ComponentId>,
    /// Onde ficou o "×" na última pintura (local).
    clear_rect: std::cell::Cell<Option<RectF>>,
    /// O último aperto foi no "×" ou na seta: o clique que vem dele não abre a lista.
    clear_press: bool,
    /// O campo de texto do `free_text` (não publicado: o combo repassa a ele o teclado, o
    /// mouse e a pintura com foco).
    pub(crate) edit: Edit,
    /// O texto aceito no `free_text` que não é opção (`item_index` -1).
    accepted: String,
    /// No `free_text`, o usuário mudou o texto desde a última escolha: a lista mostra só o que
    /// casa com ele.
    typed: bool,
    /// O digitado na linha da pesquisa da lista aberta.
    query: String,
    /// O Espaço acabou de abrir a lista: o texto " " que vem com ele não entra na pesquisa.
    space_opened: bool,
    /// As letras digitadas em seguida na lista sem pesquisa, e quando veio a última.
    letters: (String, f64),
}

/// Quanto tempo as letras digitadas em seguida contam como uma palavra só, em segundos.
const LETTERS_TIME: f64 = 1.0;

impl Default for ComboBox {
    fn default() -> Self {
        let mut base = ControlBase::new(160.0, 32.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        let mut edit = Edit::default();
        edit.silent = true;
        edit.right_inset = ARROW_ROOM;
        edit.frame_class = Some("ComboBox");
        Self {
            base,
            items: Vec::new(),
            values: Vec::new(),
            item_index: -1,
            h_align: TextAlign::Leading,
            trimming: Trimming::Character,
            arrow: ComboArrow::Chevron,
            sensitive: false,
            groups: Vec::new(),
            disabled_items: Vec::new(),
            drop_down_count: DEFAULT_ROWS,
            label: String::new(),
            clear_button: false,
            search: DEFAULT_SEARCH,
            search_threshold: DEFAULT_SEARCH_THRESHOLD,
            search_placeholder: String::new(),
            free_text: false,
            placeholder: String::new(),
            max_length: 0,
            popup: None,
            clear_rect: std::cell::Cell::new(None),
            clear_press: false,
            edit,
            accepted: String::new(),
            typed: false,
            query: String::new(),
            space_opened: false,
            letters: (String::new(), f64::NEG_INFINITY),
        }
    }
}

/// Mensagem da lista aberta para o ComboBox dono.
#[derive(Debug)]
struct Picked(Option<usize>);

/// As opções de `items` que casam com `query`, pelo índice: cada palavra do digitado aparece
/// em qualquer ponto e em qualquer ordem, sem diferenciar maiúsculas e acentos
/// ([`fold`]). As que começam com o digitado inteiro vêm primeiro; `groups` (o grupo de cada
/// opção, pela ordem) mantém cada trecho de grupo no lugar. Vazio: todas, na ordem.
pub fn search_items(items: &[&str], groups: &[&str], query: &str) -> Vec<usize> {
    let q = fold(query.trim());
    let words: Vec<&str> = q.split_whitespace().collect();
    if words.is_empty() {
        return (0..items.len()).collect();
    }
    // (trecho de grupo, não começa com o digitado, índice): a ordem final.
    let mut found = Vec::new();
    let mut run = 0usize;
    let mut current: Option<&str> = None;
    for (i, text) in items.iter().enumerate() {
        let group = groups.get(i).copied().unwrap_or("");
        if current.is_some_and(|c| c != group) {
            run += 1;
        }
        current = Some(group);
        let f = fold(text);
        if words.iter().all(|w| f.contains(w)) {
            found.push((run, !f.starts_with(q.as_str()), i));
        }
    }
    found.sort_unstable();
    found.into_iter().map(|(_, _, i)| i).collect()
}

impl ComboBox {
    pub fn new(items: &[&str]) -> Self {
        Self { items: aylis_core::texts(items.iter().copied()), ..Default::default() }
    }

    pub fn set_items(&mut self, items: &[String]) {
        self.items = items.to_vec();
        if self.item_index >= items.len() as i64 {
            self.item_index = -1;
        }
        self.show_choice();
    }

    pub fn item_list(&self) -> Vec<&str> {
        self.items.iter().map(String::as_str).collect()
    }

    /// Texto da opção escolhida; no `free_text` sem opção, o texto aceito.
    pub fn text(&self) -> &str {
        match usize::try_from(self.item_index).ok().and_then(|i| self.item_list().get(i).copied()) {
            Some(text) => text,
            None if self.free_text => &self.accepted,
            None => "",
        }
    }

    /// O código da opção escolhida (o texto, sem `values`); no `free_text` sem opção, o texto
    /// aceito.
    pub fn value(&self) -> String {
        let Ok(i) = usize::try_from(self.item_index) else { return self.text().to_string() };
        if self.values.is_empty() {
            return self.text().to_string();
        }
        self.values.get(i).cloned().unwrap_or_default()
    }

    /// Escolhe a opção pelo código (sem `values`, pelo texto); código desconhecido: nenhuma
    /// (no `free_text`, ele vira o texto aceito).
    pub fn set_value(&mut self, value: String) {
        let list: Vec<&str> = if self.values.is_empty() { self.item_list() } else { self.values.iter().map(String::as_str).collect() };
        self.item_index = list.iter().position(|v| *v == value).map_or(-1, |i| i as i64);
        self.accepted = if self.item_index < 0 && self.free_text { value } else { String::new() };
        self.show_choice();
    }

    /// Escolhe a opção pelo texto. Devolve `false` se não existir.
    pub fn select_text(&mut self, text: &str) -> bool {
        match self.item_list().iter().position(|i| *i == text) {
            Some(i) => {
                self.item_index = i as i64;
                self.accepted.clear();
                self.show_choice();
                true
            }
            None => false,
        }
    }

    pub fn is_open(&self) -> bool {
        self.popup.is_some()
    }

    /// A lista aberta tem a linha da pesquisa: `search` (`auto` pelo `search_threshold`), fora do
    /// `free_text` (lá, o próprio campo pesquisa).
    pub fn searching(&self) -> bool {
        !self.free_text
            && match self.search {
                ComboSearch::Always => true,
                ComboSearch::Never => false,
                ComboSearch::Auto => self.item_list().len() as i64 > self.search_threshold,
            }
    }

    /// O digitado na linha da pesquisa (vazio com a lista fechada).
    pub fn search_text(&self) -> &str {
        &self.query
    }

    /// A opção `index` pode ser escolhida (não está em `disabled_items`).
    pub fn item_enabled(&self, index: usize) -> bool {
        !self.disabled_items.iter().any(|s| s.trim().parse::<usize>() == Ok(index))
    }

    /// Liga ou desliga a opção `index`.
    pub fn set_item_enabled(&mut self, index: usize, enabled: bool) {
        let mut off: Vec<usize> = self.disabled_items.iter().filter_map(|s| s.trim().parse().ok()).filter(|&i| i != index).collect();
        if !enabled {
            off.push(index);
            off.sort_unstable();
        }
        self.disabled_items = off.iter().map(usize::to_string).collect();
    }

    fn group_list(&self) -> Vec<&str> {
        self.groups.iter().map(String::as_str).collect()
    }

    /// As opções que casam com `query` (veja [`search_items`]), pelo índice na lista inteira.
    pub fn matches(&self, query: &str) -> Vec<usize> {
        search_items(&self.item_list(), &self.group_list(), query)
    }

    /// As linhas da lista aberta com as opções `order` (índices na lista inteira): a cabeça de
    /// cada grupo (sem índice), só antes de uma opção dele, e as opções.
    fn rows_of(&self, order: &[usize]) -> Vec<PopupRow> {
        let items = self.item_list();
        let groups = self.group_list();
        let mut rows = Vec::new();
        let mut current: Option<&str> = None;
        for &i in order {
            let Some(text) = items.get(i) else { continue };
            let group = groups.get(i).copied().unwrap_or("");
            if !group.is_empty() && current != Some(group) {
                rows.push(PopupRow { item: None, text: group.to_string(), enabled: false });
            }
            current = Some(group);
            rows.push(PopupRow { item: Some(i), text: text.to_string(), enabled: self.item_enabled(i) });
        }
        rows
    }

    /// A próxima opção ligada a partir de `from`, andando `step` (±1); nenhuma: `None`.
    fn next_enabled(&self, from: i64, step: i64) -> Option<usize> {
        let count = self.item_list().len() as i64;
        // Saturada: o `item_index` gravado pelo código pode ser enorme.
        let mut i = from.saturating_add(step);
        while (0..count).contains(&i) {
            if self.item_enabled(i as usize) {
                return Some(i as usize);
            }
            i += step;
        }
        None
    }

    /// A opção ligada a `step` linhas de `from`; com o alvo desligado, a mais perto dele no
    /// caminho (ou a primeira depois dele).
    fn enabled_near(&self, from: i64, step: i64) -> Option<usize> {
        let last = self.item_list().len() as i64 - 1;
        let target = from.saturating_add(step).clamp(0, last.max(0));
        let dir = step.signum();
        let (mut at, mut best) = (from, None);
        while let Some(i) = self.next_enabled(at, dir) {
            at = i as i64;
            if best.is_some() && (at - target) * dir > 0 {
                break;
            }
            best = Some(i);
            if (at - target) * dir >= 0 {
                break;
            }
        }
        best
    }

    /// As letras da lista sem pesquisa, como no `<select>`: a mesma letra repetida passa pelas
    /// opções que começam com ela, e letras diferentes em seguida formam o começo da palavra.
    fn jump_to(&mut self, ctx: &mut EventCtx<'_>, text: &str) {
        let now = ctx.ui.time();
        if now - self.letters.1 > LETTERS_TIME {
            self.letters.0.clear();
        }
        if self.letters.0.is_empty() && text.trim().is_empty() {
            return;
        }
        self.letters.0.push_str(&fold(text));
        self.letters.1 = now;
        let typed = &self.letters.0;
        let first = typed.chars().next().unwrap_or_default();
        let same = typed.chars().all(|c| c == first);
        let prefix = if same { first.to_string() } else { typed.clone() };
        let items = self.item_list();
        let count = items.len();
        // A mesma letra começa depois da escolhida; a palavra pode ainda ser a escolhida.
        let current = self.item_index.clamp(-1, count as i64 - 1);
        let start = if same { (current + 1) as usize } else { current.max(0) as usize };
        let hit = (0..count).map(|k| (start + k) % count).find(|&i| self.item_enabled(i) && fold(items[i]).trim_start().starts_with(&prefix));
        if let Some(i) = hit {
            self.choose(ctx, i);
            self.mark_chosen(ctx);
        }
    }

    fn choose(&mut self, ctx: &mut EventCtx<'_>, index: usize) {
        if index as i64 != self.item_index && index < self.item_list().len() && self.item_enabled(index) {
            self.item_index = index as i64;
            self.accepted.clear();
            ctx.fire("on_change", EventArgs::Text(self.text().to_string()));
        }
        self.show_choice();
        ctx.repaint();
    }

    /// O campo de texto do `free_text` com o que vale do combo (rótulo, alinhamento, limite...) e
    /// o tamanho dele.
    fn configure_edit(&mut self) {
        let e = &mut self.edit;
        if e.label != self.label {
            e.label.clone_from(&self.label);
        }
        if e.placeholder != self.placeholder {
            e.placeholder.clone_from(&self.placeholder);
        }
        e.max_length = self.max_length;
        e.h_align = self.h_align;
        e.trimming = self.trimming;
        e.sensitive = self.sensitive;
        e.clear_button = self.clear_button;
        let b = self.base.bounds();
        e.base.set_rect(b.x, b.y, b.width, b.height);
    }

    /// O campo do `free_text` mostra a escolha (fora da digitação).
    fn show_choice(&mut self) {
        self.typed = false;
        if !self.free_text {
            return;
        }
        let text = self.text().to_string();
        if self.edit.text != text {
            self.edit.text = text;
        }
        self.edit.select_all();
    }

    /// Escolhe a opção `index` da lista no `free_text` (Enter ou clique na lista).
    fn pick(&mut self, ctx: &mut EventCtx<'_>, index: usize) {
        if index >= self.item_list().len() || !self.item_enabled(index) {
            return;
        }
        let changed = index as i64 != self.item_index || !self.accepted.is_empty();
        self.item_index = index as i64;
        self.accepted.clear();
        self.show_choice();
        self.close(ctx);
        if changed {
            ctx.fire("on_change", EventArgs::Text(self.text().to_string()));
        }
        ctx.repaint();
    }

    /// Aceita o digitado no `free_text` (Enter sem opção marcada, ou ao sair): a opção com esse
    /// texto, ou o texto como está.
    fn commit(&mut self, ctx: &mut EventCtx<'_>) {
        if !self.typed {
            return self.show_choice();
        }
        let typed = self.edit.text.trim().to_string();
        let q = fold(&typed);
        let hit = if q.is_empty() { None } else { self.item_list().iter().enumerate().position(|(i, t)| self.item_enabled(i) && fold(t) == q) };
        let before = (self.item_index, self.accepted.clone());
        match hit {
            Some(i) => {
                self.item_index = i as i64;
                self.accepted.clear();
            }
            None => {
                self.item_index = -1;
                self.accepted = typed;
            }
        }
        self.show_choice();
        if (self.item_index, self.accepted.clone()) != before {
            ctx.fire("on_change", EventArgs::Text(self.text().to_string()));
        }
        ctx.repaint();
    }

    /// O texto do campo do `free_text` mudou pelo usuário: a lista abre (ou se refaz) filtrada.
    fn text_typed(&mut self, ctx: &mut EventCtx<'_>) {
        self.typed = true;
        self.refresh(ctx);
    }

    /// Abre ou refaz a lista com o que casa com o digitado: no `free_text`, o texto do campo
    /// (nada marcado, para o Enter aceitar o digitado); na pesquisa, a linha dela (a primeira
    /// opção ligada marcada; com ela vazia, a escolhida).
    fn refresh(&mut self, ctx: &mut EventCtx<'_>) {
        if self.free_text {
            let query = if self.typed { self.edit.text.clone() } else { String::new() };
            let order = self.matches(&query);
            let rows = self.rows_of(&order);
            let marked = if self.typed { None } else { usize::try_from(self.item_index).ok() };
            return self.show_rows(ctx, rows, marked, query, false);
        }
        let order = self.matches(&self.query);
        let rows = self.rows_of(&order);
        let chosen = usize::try_from(self.item_index).ok().filter(|i| self.query.trim().is_empty() && order.contains(i) && self.item_enabled(*i));
        let marked = chosen.or_else(|| order.iter().copied().find(|&i| self.item_enabled(i)));
        let query = self.query.clone();
        self.show_rows(ctx, rows, marked, query, true);
    }

    /// Mostra `rows` na lista (abre, ou troca as linhas da aberta), com o item `marked` marcado
    /// e o digitado `query` em negrito. Com a pesquisa (`search`), a linha dela no topo, e a
    /// altura é a da lista inteira, sem mudar enquanto filtra; sem ela, a lista sem linhas fecha.
    fn show_rows(&mut self, ctx: &mut EventCtx<'_>, rows: Vec<PopupRow>, marked: Option<usize>, query: String, search: bool) {
        let count = rows.len();
        if count == 0 && !search {
            return self.close(ctx);
        }
        let selected = rows.iter().position(|r| r.item.is_some_and(|i| i as i64 == self.item_index));
        let hovered = marked.and_then(|m| rows.iter().position(|r| r.item == Some(m)));
        // A pesquisa aberta: só as linhas mudam (a altura e o lugar ficam).
        if let Some(id) = self.popup.filter(|&p| ctx.ui.contains(p)) {
            let keep = ctx.ui.get::<ComboPopup>(id).is_some_and(|p| p.search && search);
            if keep {
                if let Some(p) = ctx.ui.get_mut::<ComboPopup>(id) {
                    p.items = rows;
                    p.selected = selected;
                    p.hovered = hovered;
                    p.first = hovered.unwrap_or(0).saturating_sub(p.visible - 1);
                    p.query = query;
                }
                ctx.ui.damage(id);
                ctx.repaint();
                return;
            }
        }
        // A altura: com a pesquisa, a da lista inteira (com as cabeças dos grupos).
        let size_rows = if search { self.rows_of(&(0..self.item_list().len()).collect::<Vec<_>>()).len().max(1) } else { count };
        let extra = if search { SEARCH_ROW } else { 0.0 };
        let rect = ctx.ui.to_form(ctx.id, self.base.bounds());
        // O serviço de popup: embaixo, se couber; senão em cima; senão do lado com mais lugar,
        // com as linhas que couberem (ao menos uma), sem sair do form (ou do pedaço dele num
        // monitor).
        let wanted = size_rows.min(self.drop_down_count.max(1) as usize);
        let width = self.list_width(ctx.ui, ctx.id, rect.width);
        let (left, top, width, visible) = drop_place(ctx.ui, ctx.id, rect, width, wanted, extra);
        let height = popup_height(visible) + extra;
        let first = hovered.or(selected).unwrap_or(0).saturating_sub(visible - 1);
        if let Some(id) = self.popup.filter(|&p| ctx.ui.contains(p)) {
            if let Some(p) = ctx.ui.get_mut::<ComboPopup>(id) {
                p.items = rows;
                p.selected = selected;
                p.hovered = hovered;
                p.visible = visible;
                p.first = first;
                p.query = query;
            }
            if let Some(cb) = ctx.ui.control_mut(id) {
                cb.set_rect(left, top, width, height);
            }
            ctx.ui.damage(id);
            ctx.repaint();
            return;
        }
        // A barra da lista: a do tema (`ScrollBar`) com o `scroll_bar` do estilo do ComboBox: o
        // estilo do campo muda a barra da lista dele.
        let theme = ctx.ui.theme_of(ctx.id);
        let mut classes = Vec::new();
        self.class_chain(&mut classes);
        let own_bar = theme.resolve(&classes, self.base.style(), self.base.state()).scroll_bar;
        let bar = theme.scroll_bar(own_bar.as_deref(), false).width.unwrap_or(BAR);
        let invite = if self.search_placeholder.is_empty() { aylis_core::messages::t(SEARCH_PLACEHOLDER) } else { ctx.ui.tr(&self.search_placeholder).to_string() };
        let popup = ComboPopup {
            base: ControlBase::new(width, height),
            owner: ctx.id,
            items: rows,
            selected,
            hovered,
            first,
            visible,
            touch_rest: 0.0,
            dragging: None,
            bar_press: false,
            bar,
            own_bar,
            bar_hover: false,
            query,
            search,
            invite,
        };
        // O Esc e as setas ficam com o ComboBox (que tem o foco); o clique fora e o ComboBox
        // liberado, escondido ou desligado fecham pelo núcleo.
        let id = ctx.ui.open_popup_at(ctx.id, popup, RectF::new(left, top, width, height), aylis_core::PopupOptions::default());
        self.popup = Some(id);
        ctx.repaint();
    }

    /// A largura da lista: a do campo ou, com uma opção mais comprida, a dela (o recuo, a
    /// margem e a barra), para a opção não sair cortada. Mede só as primeiras
    /// [`MEASURED_ITEMS`] (abrir não fica caro numa lista enorme).
    fn list_width(&self, ui: &aylis_core::Ui, id: ComponentId, field: f32) -> f32 {
        let style = aylis_core::TextStyle { font: ui.font_of(id), ..Default::default() };
        let indent = if self.groups.is_empty() { 10.0 } else { 18.0 };
        let widest = self.item_list().iter().take(MEASURED_ITEMS).map(|t| ui.measure_text(t, &style).width).fold(0.0f32, f32::max);
        field.max((widest + indent + 10.0 + 4.0 + BAR + 4.0).ceil())
    }

    fn open(&mut self, ctx: &mut EventCtx<'_>) {
        if self.popup.is_some() {
            return;
        }
        if self.free_text || self.searching() {
            return self.refresh(ctx);
        }
        let order: Vec<usize> = (0..self.item_list().len()).collect();
        let rows = self.rows_of(&order);
        self.show_rows(ctx, rows, None, String::new(), false);
    }

    fn close(&mut self, ctx: &mut EventCtx<'_>) {
        self.query.clear();
        self.space_opened = false;
        if let Some(popup) = self.popup.take() {
            ctx.ui.close_popup(popup);
            ctx.repaint();
        }
    }

    /// A lista aberta marca a opção escolhida (mudada pelo teclado com ela aberta) e a põe à vista.
    fn mark_chosen(&mut self, ctx: &mut EventCtx<'_>) {
        let Some(id) = self.popup else { return };
        let index = self.item_index;
        if let Some(p) = ctx.ui.get_mut::<ComboPopup>(id) {
            p.selected = p.items.iter().position(|r| r.item.is_some_and(|i| i as i64 == index));
            p.hovered = p.selected;
            if let Some(row) = p.selected {
                p.reveal(row);
            }
        }
        ctx.ui.damage(id);
    }

    /// O item marcado na lista aberta (pelas setas ou pelo mouse).
    fn marked(&self, ctx: &EventCtx<'_>) -> Option<usize> {
        let p = ctx.ui.get::<ComboPopup>(self.popup?)?;
        p.hovered.and_then(|h| p.items.get(h)).filter(|r| r.enabled).and_then(|r| r.item)
    }

    /// As setas na lista aberta: marca a linha ligada `step` linhas adiante (±1, ou uma página),
    /// ou a última ligada no caminho.
    fn move_mark(&mut self, ctx: &mut EventCtx<'_>, step: isize) {
        let Some(id) = self.popup else { return };
        let Some(p) = ctx.ui.get_mut::<ComboPopup>(id) else { return };
        let count = p.items.len() as isize;
        let dir = step.signum();
        let from = p.hovered.map_or(if dir > 0 { -1 } else { count }, |h| h as isize);
        let target = (from + step).clamp(0, (count - 1).max(0));
        // A ligada mais perto do alvo, sem passar de onde estava.
        let mut best = None;
        let mut row = from + dir;
        while (0..count).contains(&row) {
            if p.items[row as usize].enabled {
                best = Some(row as usize);
                if (dir > 0 && row >= target) || (dir < 0 && row <= target) {
                    break;
                }
            }
            row += dir;
        }
        if let Some(row) = best {
            p.hovered = Some(row);
            p.reveal(row);
        }
        ctx.ui.damage(id);
        ctx.repaint();
    }

    /// Uma página da lista aberta (as linhas à vista).
    fn page(&self, ctx: &EventCtx<'_>) -> isize {
        self.popup.and_then(|id| ctx.ui.get::<ComboPopup>(id)).map_or(1, |p| p.visible.max(1) as isize)
    }

    /// O digitado na linha da pesquisa mudou: filtra de novo.
    fn set_query(&mut self, ctx: &mut EventCtx<'_>, query: String) {
        self.query = query;
        if self.popup.is_some() {
            self.refresh(ctx);
        } else {
            self.open(ctx);
        }
    }

    /// Desenha a seta (o triângulo ou o "v", virado para cima com a lista aberta).
    fn paint_arrow(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        if self.arrow == ComboArrow::Triangle {
            // 10 × 5, a 8 px da direita.
            let (x, y) = (ctx.rect.right() - 18.0, ctx.rect.center().y - 3.5);
            let mut tri = Path::new();
            tri.move_to(x, y).line_to(x + 10.0, y).line_to(x + 5.0, y + 5.0).close();
            canvas.fill_path(&tri, &Brush::Solid(ctx.style.text));
            return;
        }
        let c = PointF::new(ctx.rect.right() - 16.0, ctx.rect.center().y);
        let stroke = Stroke::new(ctx.theme.color("text_muted"), 1.6);
        let (dy, up) = if self.popup.is_some() { (-2.0, true) } else { (2.0, false) };
        let tip = if up { c.y - 2.0 } else { c.y + 2.0 };
        canvas.draw_line(PointF::new(c.x - 4.5, tip - dy * 1.5), PointF::new(c.x, tip), &stroke);
        canvas.draw_line(PointF::new(c.x, tip), PointF::new(c.x + 4.5, tip - dy * 1.5), &stroke);
    }

    /// O campo de texto está em uso: o `free_text`, com foco (ou com o menu de texto dele aberto).
    fn editing(&self, focused: bool) -> bool {
        self.free_text && (focused || self.edit.menu_is_open())
    }

    /// Gravado pelo form, pelo código ou pelo Inspetor: o campo acompanha.
    fn after_set(&mut self, name: &str) {
        if matches!(name, "item_index" | "items" | "values" | "free_text" | "value") {
            if !matches!(name, "value" | "free_text") {
                self.accepted.clear();
            }
            self.show_choice();
        }
        self.configure_edit();
    }

    /// O teclado do `free_text`: a lista pelas setas, Enter, Esc; o resto vai ao campo.
    fn free_text_key(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        self.configure_edit();
        let open = self.popup.is_some();
        let alt = event.modifiers.alt;
        match event.key {
            Key::F(4) => {
                if open { self.close(ctx) } else { self.open(ctx) }
            }
            Key::Up if alt && open => self.close(ctx),
            Key::Down if alt || !open => self.open(ctx),
            Key::Down => self.move_mark(ctx, 1),
            Key::Up if open => self.move_mark(ctx, -1),
            Key::PageDown if open => self.move_mark(ctx, self.page(ctx)),
            Key::PageUp if open => self.move_mark(ctx, -self.page(ctx)),
            Key::Enter => match self.marked(ctx).filter(|_| open) {
                Some(i) => self.pick(ctx, i),
                None => {
                    self.commit(ctx);
                    self.close(ctx);
                }
            },
            // Esc: fecha a lista; fechada, limpa o texto.
            Key::Escape if open => self.close(ctx),
            Key::Escape if !self.edit.text.is_empty() => {
                self.edit.select_all();
                self.edit.set_sel_text(String::new());
                self.typed = true;
                ctx.repaint();
            }
            _ => {
                let before = self.edit.text.clone();
                self.edit.key_down(ctx, event);
                if self.edit.text != before {
                    self.text_typed(ctx);
                }
                return;
            }
        }
        ctx.set_handled();
    }

    /// O teclado com a lista aberta da pesquisa (as letras chegam pelo `text_input`).
    fn search_key(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) -> bool {
        match event.key {
            Key::Down if event.modifiers.alt => return false,
            Key::Up if event.modifiers.alt => self.close(ctx),
            Key::Down => self.move_mark(ctx, 1),
            Key::Up => self.move_mark(ctx, -1),
            Key::PageDown => self.move_mark(ctx, self.page(ctx)),
            Key::PageUp => self.move_mark(ctx, -self.page(ctx)),
            Key::Backspace => {
                let mut query = std::mem::take(&mut self.query);
                query.pop();
                self.set_query(ctx, query);
            }
            Key::Enter => {
                if let Some(i) = self.marked(ctx) {
                    self.choose(ctx, i);
                    self.close(ctx);
                }
            }
            Key::F(4) | Key::Escape => self.close(ctx),
            // O Tab aceita a opção marcada (quem digitou e viu a marcada espera que ela fique) e
            // continua: o foco passa adiante.
            Key::Tab => {
                if let Some(i) = self.marked(ctx) {
                    self.choose(ctx, i);
                }
                self.close(ctx);
                return false;
            }
            // O Espaço é texto (separa as palavras): vem pelo `text_input`.
            Key::Space => {
                self.space_opened = false;
                return true;
            }
            _ => return false,
        }
        true
    }
}

impl Component for ComboBox {
    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn layout_hooks(&self) -> Option<&dyn aylis_core::LayoutHooks> {
        Some(self)
    }

    // O `on_change` do valor mudado pelo código leva o mesmo que o do usuário.
    fn change_args(&self, _name: &str, _value: &aylis_core::PropValue) -> Option<EventArgs> {
        Some(EventArgs::Text(self.text().to_string()))
    }

    leaf_control!("ComboBox");

    properties! {
        items: Vec<String> => "Data",
        values: Vec<String> => "Data",
        item_index: i64 => "Data",
        h_align: TextAlign => "Text",
        trimming: Trimming => "Text",
        arrow: ComboArrow => "Appearance",
        sensitive: bool => "Behavior",
        groups: Vec<String> => "Data",
        disabled_items: Vec<String> => "Data",
        drop_down_count: i64 => "Behavior",
        label: String => "Appearance",
        clear_button: bool => "Behavior",
        search: ComboSearch => "Behavior",
        search_threshold: i64 => "Behavior",
        search_placeholder: String => "Appearance",
        free_text: bool => "Behavior",
        placeholder: String => "Appearance",
        max_length: usize => "Behavior";
        events: on_change: String;
        computed: value: String => value / set_value;
        on_set: after_set
    }

    // A pesquisa e o `free_text` recebem texto: o teclado virtual, o IME e o anel de foco do
    // campo. A lista não recebe foco: o combo manda nela.
    fn accepts_text(&self) -> bool {
        self.free_text || self.searching()
    }

    fn text_caret(&self) -> Option<&dyn aylis_core::TextCaret> {
        self.free_text.then_some(&self.edit as &dyn aylis_core::TextCaret)
    }

    fn captures_key(&self, event: &KeyEvent) -> bool {
        if self.free_text {
            return self.edit.captures_key(event);
        }
        // A pesquisa aberta: o Backspace apaga o digitado.
        self.popup.is_some() && self.searching() && event.key == Key::Backspace
    }

    fn context_menu(&mut self, ctx: &mut EventCtx<'_>, at: PointF, touch: bool) -> bool {
        if !self.free_text {
            return false;
        }
        self.configure_edit();
        self.edit.context_menu(ctx, at, touch)
    }

    fn hit_slop(&self) -> f32 {
        if self.free_text { self.edit.hit_slop() } else { 0.0 }
    }

    fn contains_point(&self, local: PointF, size: aylis_core::SizeF) -> bool {
        if self.free_text {
            return self.edit.contains_point(local, size);
        }
        true
    }

    fn resized(&mut self, _ctx: &mut EventCtx<'_>) {
        self.configure_edit();
    }

    fn click(&mut self, ctx: &mut EventCtx<'_>) {
        if std::mem::take(&mut self.clear_press) || self.free_text {
            ctx.fire("on_click", EventArgs::None);
            return;
        }
        if self.popup.is_some() { self.close(ctx) } else { self.open(ctx) }
        ctx.fire("on_click", EventArgs::None);
    }

    // O "×" limpa a escolha (como o do `Edit`), sem abrir a lista. No `free_text`, a seta abre e
    // fecha a lista, e o resto é do campo de texto.
    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        self.clear_press = false;
        if self.clear_rect.get().is_some_and(|r| r.inflate(4.0).contains(event.position)) {
            self.clear_press = true;
            self.close(ctx);
            if self.item_index >= 0 || !self.accepted.is_empty() {
                self.item_index = -1;
                self.accepted.clear();
                ctx.fire("on_change", EventArgs::Text(String::new()));
            }
            self.show_choice();
            ctx.repaint();
            ctx.set_handled();
            return;
        }
        if !self.free_text {
            return;
        }
        self.configure_edit();
        if event.position.x >= self.base.bounds().width - ARROW_ROOM - 6.0 {
            if self.popup.is_some() { self.close(ctx) } else { self.open(ctx) }
            ctx.set_handled();
            return;
        }
        let before = self.edit.text.clone();
        self.edit.pointer_down(ctx, event);
        if self.edit.text != before {
            self.text_typed(ctx);
        }
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.free_text {
            self.edit.pointer_move(ctx, event);
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.free_text {
            self.edit.pointer_up(ctx, event);
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if self.free_text {
            return self.free_text_key(ctx, event);
        }
        if self.popup.is_some() && self.searching() {
            if self.search_key(ctx, event) {
                ctx.set_handled();
            }
            return;
        }
        self.space_opened = false;
        // O Espaço no meio de uma palavra digitada ("São P") é parte dela, não abre a lista.
        if event.key == Key::Space && !self.searching() && !self.letters.0.is_empty() && ctx.ui.time() - self.letters.1 <= LETTERS_TIME {
            ctx.set_handled();
            return;
        }
        let plain = !event.modifiers.ctrl && !event.modifiers.alt && !event.modifiers.meta;
        // As setas pulam as opções desligadas (C20 do Tabernáculo).
        match event.key {
            Key::Home | Key::End | Key::PageUp | Key::PageDown if plain => {
                let count = self.item_list().len() as i64;
                let page = self.drop_down_count.max(1);
                let to = match event.key {
                    Key::Home => self.next_enabled(-1, 1),
                    Key::End => self.next_enabled(count, -1),
                    Key::PageDown => self.enabled_near(self.item_index.clamp(-1, count), page),
                    _ => self.enabled_near(self.item_index.clamp(0, count), -page),
                };
                if let Some(i) = to {
                    self.choose(ctx, i);
                    self.mark_chosen(ctx);
                }
            }
            Key::Up if !event.modifiers.alt => {
                if let Some(i) = self.next_enabled(self.item_index.max(0), -1).or_else(|| self.next_enabled(-1, 1).filter(|_| self.item_index < 0)) {
                    self.choose(ctx, i);
                    self.mark_chosen(ctx);
                }
            }
            Key::Down if !event.modifiers.alt => {
                if let Some(i) = self.next_enabled(self.item_index, 1) {
                    self.choose(ctx, i);
                    self.mark_chosen(ctx);
                }
            }
            Key::Enter | Key::Space | Key::F(4) | Key::Down | Key::Up => {
                if self.popup.is_some() {
                    self.close(ctx);
                } else {
                    // O " " que vem com o Espaço não é pesquisa.
                    self.space_opened = event.key == Key::Space;
                    self.open(ctx);
                }
            }
            Key::Escape if self.popup.is_some() => self.close(ctx),
            _ => return,
        }
        ctx.set_handled();
    }

    fn text_input(&mut self, ctx: &mut EventCtx<'_>, text: &str) {
        if self.free_text {
            self.configure_edit();
            let before = self.edit.text.clone();
            self.edit.text_input(ctx, text);
            if self.edit.text != before {
                self.text_typed(ctx);
            }
            return;
        }
        if std::mem::take(&mut self.space_opened) && text == " " {
            ctx.set_handled();
            return;
        }
        if !self.searching() {
            self.jump_to(ctx, text);
            ctx.set_handled();
            return;
        }
        // Fechada, só uma letra ou um número abre (o Espaço abre pela tecla).
        if self.popup.is_none() && text.trim().is_empty() {
            return;
        }
        let query = format!("{}{text}", self.query);
        self.set_query(ctx, query);
        ctx.set_handled();
    }

    fn focus_enter(&mut self, ctx: &mut EventCtx<'_>) {
        if self.free_text {
            self.configure_edit();
            if !self.edit.menu_is_open() {
                self.show_choice();
            }
            self.edit.focus_enter(ctx);
        }
    }

    fn focus_exit(&mut self, ctx: &mut EventCtx<'_>) {
        // O foco foi para o menu de texto do campo: a digitação continua.
        if self.free_text && self.edit.menu_is_open() {
            return self.edit.focus_exit(ctx);
        }
        self.close(ctx);
        if self.free_text {
            self.commit(ctx);
            self.edit.focus_exit(ctx);
        }
    }

    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn Any) {
        if let Some(Picked(choice)) = message.downcast_ref::<Picked>() {
            if let Some(i) = choice {
                if self.free_text {
                    return self.pick(ctx, *i);
                }
                self.choose(ctx, *i);
            }
            self.close(ctx);
        }
    }

    fn notification(&mut self, freed: ComponentId) {
        if self.popup == Some(freed) {
            self.popup = None;
            self.query.clear();
        }
        self.edit.notification(freed);
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        // Digitando no `free_text`: o campo de texto (a mesma moldura), com a seta por cima.
        if self.editing(ctx.state.focused) {
            self.clear_rect.set(None);
            self.edit.paint(canvas, ctx);
            return self.paint_arrow(canvas, ctx);
        }
        let s = ctx.style;
        // A moldura e o rótulo do `Edit`: a mesma peça, sem a linha de baixo dos looks (o
        // ComboBox não a tinha).
        let chosen = !self.text().is_empty();
        let frame = crate::field::FieldFrame {
            label: &self.label,
            error: false,
            has_value: chosen,
            border: true,
            underline: false,
            empty_style: None,
        };
        frame.paint_box(canvas, ctx, s, ctx.rect);
        let floating = frame.paint_label(canvas, ctx, s, ctx.rect);
        let mut inner = frame.inner(ctx, s, ctx.rect, floating);
        inner.width = (inner.width - ARROW_ROOM).max(0.0);
        if self.clear_button && chosen && !ctx.state.disabled {
            let icon = crate::field::FieldIcon::of(ctx, "ComboBox", false);
            self.clear_rect.set(Some(icon.paint_clear(canvas, ctx, &mut inner, false)));
        } else {
            self.clear_rect.set(None);
        }
        let mut text = ctx.text_style();
        text.h_align = self.h_align;
        text.trimming = self.trimming;
        if !chosen && !floating && !self.label.is_empty() {
            // Sem opção e sem foco: o rótulo no lugar do texto, como o placeholder do `Edit`.
            text.color = crate::edit::placeholder_color(ctx.theme);
            canvas.draw_text(&ctx.ui.tr(&self.label), inner, &text);
        } else if !chosen && self.free_text && !self.placeholder.is_empty() {
            text.color = crate::edit::placeholder_color(ctx.theme);
            canvas.draw_text(&ctx.ui.tr(&self.placeholder), inner, &text);
        } else {
            canvas.draw_text(self.text(), inner, &text);
        }
        self.paint_arrow(canvas, ctx);
    }
}

impl aylis_core::AccessibleItems for ComboBox {
    fn access_items(&self, _: &aylis_core::Ui, _: ComponentId) -> Vec<aylis_core::automation::AccessItem> {
        use aylis_core::automation::{AccessItem, ItemRole};
        self.item_list().iter().enumerate().map(|(i, t)| AccessItem::new(ItemRole::ListItem, *t).selected(i as i64 == self.item_index).disabled(!self.item_enabled(i))).collect()
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: aylis_core::automation::ItemAction) -> bool {
        if index >= self.item_list().len() || !self.item_enabled(index) {
            return false;
        }
        self.choose(ctx, index);
        self.close(ctx);
        true
    }
}

impl aylis_core::LayoutHooks for ComboBox {
    /// `auto_size`: a opção mais larga, o padding do estilo e o lugar da seta (C21 do
    /// Tabernáculo; antes, a conta à mão no app).
    fn auto_width(&self, ui: &aylis_core::Ui, id: ComponentId) -> Option<f32> {
        let style = aylis_core::TextStyle { font: ui.font_of(id), ..Default::default() };
        let widest = self.item_list().iter().chain(std::iter::once(&self.label.as_str())).map(|t| ui.measure_text(t, &style).width).fold(0.0f32, f32::max);
        let clear = if self.clear_button { crate::field::FieldIcon::of_ui(ui, id, "ComboBox", false).clear_side() + 4.0 } else { 0.0 };
        Some((widest + clear + ui.style_padding(id).horizontal() + ARROW_ROOM + 2.0).ceil())
    }

    fn auto_height(&self, ui: &aylis_core::Ui, id: ComponentId, _width: f32) -> Option<f32> {
        let style = aylis_core::TextStyle { font: ui.font_of(id), ..Default::default() };
        Some((ui.measure_text("Ág", &style).height + ui.style_padding(id).vertical()).ceil().max(24.0))
    }
}

/// A altura da lista aberta com `rows` linhas.
fn popup_height(rows: usize) -> f32 {
    ROW * rows as f32 + 4.0
}

/// Quantas opções o ComboBox mede para alargar a lista (veja `ComboBox::list_width`).
const MEASURED_ITEMS: usize = 1000;

/// Onde a lista abre (a esquerda e o topo, no form), com que largura e quantas linhas mostra,
/// para um ComboBox `owner` em `rect` (no form), querendo `width` de largura e `wanted` linhas
/// mais `extra` de altura (a linha da pesquisa): o
/// [`Ui::place_popup`](aylis_core::Ui::place_popup) com a lista que encolhe até uma linha (e,
/// na largura, até a do campo), e a altura arredondada em linhas inteiras (encostada no campo).
fn drop_place(ui: &aylis_core::Ui, owner: ComponentId, rect: RectF, width: f32, wanted: usize, extra: f32) -> (f32, f32, f32, usize) {
    let height = popup_height(wanted) + extra;
    let placement = aylis_core::PopupPlacement::default().gap(2.0).margin(EDGE).shrink(popup_height(1) + extra).narrow(rect.width);
    let placed = ui.place_popup(owner, rect, aylis_core::SizeF::new(width, height), &placement);
    let rows = (((placed.rect.height - extra - 4.0) / ROW).floor().max(1.0) as usize).min(wanted);
    let h = popup_height(rows) + extra;
    // Do lado de cima, a ponta de baixo fica encostada no campo (ou onde a área deixou).
    let top = if placed.side == aylis_core::PopupSide::Above { placed.rect.bottom() - h } else { placed.rect.y };
    (placed.rect.x, top, placed.rect.width, rows)
}

/// Uma linha da lista aberta: uma opção (com o índice dela) ou a cabeça de um grupo.
struct PopupRow {
    item: Option<usize>,
    text: String,
    enabled: bool,
}

/// A lista aberta (criada como filha do form, por cima de tudo).
struct ComboPopup {
    base: ControlBase,
    owner: ComponentId,
    items: Vec<PopupRow>,
    selected: Option<usize>,
    hovered: Option<usize>,
    first: usize,
    /// As linhas à vista (o `drop_down_count`, ou menos se o form não tem lugar).
    visible: usize,
    /// Arrasto do dedo ainda não convertido em linhas.
    touch_rest: f32,
    /// A barra sendo arrastada: onde o polegar foi pego (y dentro dele).
    dragging: Option<f32>,
    /// O último aperto foi na barra ou na linha da pesquisa: o clique que vem dele não escolhe
    /// a linha.
    bar_press: bool,
    /// A largura da barra (a do tema, ou [`BAR`]) e o `scroll_bar` do estilo do ComboBox.
    bar: f32,
    own_bar: Option<Box<aylis_core::theme::Style>>,
    /// O mouse sobre o polegar.
    bar_hover: bool,
    /// O digitado (a pesquisa ou o campo do `free_text`): as palavras dele ficam em negrito.
    query: String,
    /// A linha da pesquisa no topo (a lupa, o digitado e o cursor).
    search: bool,
    /// O convite da linha da pesquisa vazia, já traduzido.
    invite: String,
}

/// Desenha `text` em `place` com as palavras de `query` (sem diferenciar maiúsculas e acentos)
/// em negrito; sem `query`, ou com letras que mudam de tamanho ao dobrar, inteiro.
fn paint_match(canvas: &mut dyn Canvas, text: &str, query: &str, place: RectF, style: &aylis_core::TextStyle) {
    let q = fold(query.trim());
    let folded = fold(text);
    // Os trechos (em bytes) de cada palavra, juntos e em ordem; o `fold` guarda os bytes só
    // quando nenhuma letra muda de tamanho.
    let mut spans: Vec<(usize, usize)> = if folded.len() == text.len() {
        q.split_whitespace().filter_map(|w| folded.find(w).map(|at| (at, at + w.len()))).filter(|&(a, b)| text.is_char_boundary(a) && text.is_char_boundary(b)).collect()
    } else {
        Vec::new()
    };
    if spans.is_empty() {
        return canvas.draw_text(text, place, style);
    }
    spans.sort_unstable();
    let mut parts: Vec<(&str, bool)> = Vec::new();
    let mut at = 0;
    for (a, b) in spans {
        let a = a.max(at);
        if b <= a {
            continue;
        }
        parts.push((&text[at..a], false));
        parts.push((&text[a..b], true));
        at = b;
    }
    parts.push((&text[at..], false));
    let mut t = style.clone();
    let mut x = place.x;
    for (part, bold) in parts {
        if part.is_empty() {
            continue;
        }
        t.font.weight = if bold { aylis_core::FontWeight::Bold } else { style.font.weight };
        let w = canvas.measure_text(part, &t).width;
        let room = (place.right() - x).max(0.0);
        canvas.draw_text(part, RectF::new(x, place.y, (w + 1.0).min(room), place.height), &t);
        x += w;
    }
}

impl ComboPopup {
    /// Onde começam as opções (abaixo da linha da pesquisa).
    fn top(&self) -> f32 {
        if self.search { SEARCH_ROW } else { 0.0 }
    }

    /// Rola a lista para a linha `row` ficar à vista.
    fn reveal(&mut self, row: usize) {
        if row < self.first {
            self.first = row;
        } else if row >= self.first + self.visible {
            self.first = row + 1 - self.visible;
        }
    }

    fn index_at(&self, y: f32) -> Option<usize> {
        let row = ((y - self.top() - 2.0) / ROW).max(0.0) as usize;
        let i = self.first + row;
        (row < self.visible && i < self.items.len()).then_some(i)
    }

    /// A primeira linha mais alta possível (a lista no fim).
    fn max_first(&self) -> usize {
        self.items.len().saturating_sub(self.visible)
    }

    /// O polegar da barra de rolagem (no controle), se há mais linhas que as à vista.
    fn thumb(&self) -> Option<RectF> {
        let total = self.items.len();
        if total <= self.visible {
            return None;
        }
        let b = self.base.bounds();
        let track = b.height - self.top() - 4.0;
        let len = (track * self.visible as f32 / total as f32).max(20.0).min(track);
        let at = self.top() + 2.0 + (track - len) * self.first as f32 / self.max_first().max(1) as f32;
        Some(RectF::new(b.width - self.bar - 3.0, at, self.bar, len))
    }

    /// Põe o centro do polegar em `y` (no controle): a primeira linha proporcional. Devolve se
    /// mudou.
    fn drag_to(&mut self, y: f32) -> bool {
        let Some(thumb) = self.thumb() else { return false };
        let track = self.base.bounds().height - self.top() - 4.0;
        let fraction = ((y - self.top() - 2.0 - thumb.height / 2.0) / (track - thumb.height).max(1.0)).clamp(0.0, 1.0);
        let first = (fraction * self.max_first() as f32).round() as usize;
        let changed = first != self.first;
        self.first = first;
        changed
    }

    /// A linha da pesquisa: a lupa, o digitado (ou o convite), o cursor e o traço embaixo.
    fn paint_search(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, text: &aylis_core::TextStyle) {
        let theme = ctx.theme;
        let r = ctx.rect;
        let muted = theme.color("text_muted");
        let line = RectF::new(r.x + 2.0, r.y + 2.0, r.width - 4.0, SEARCH_ROW - 2.0);
        let stroke = Stroke::new(muted, 1.4);
        let c = PointF::new(line.x + 13.0, line.center().y - 1.0);
        canvas.stroke_ellipse(RectF::new(c.x - 5.0, c.y - 5.0, 10.0, 10.0), &stroke);
        canvas.draw_line(PointF::new(c.x + 3.6, c.y + 3.6), PointF::new(c.x + 7.0, c.y + 7.0), &stroke);
        let place = RectF::new(line.x + 28.0, line.y, line.width - 36.0, line.height);
        let mut t = text.clone();
        let width = if self.query.is_empty() {
            t.color = muted;
            canvas.draw_text(&self.invite, place, &t);
            0.0
        } else {
            canvas.draw_text(&self.query, place, &t);
            canvas.measure_text(&self.query, &t).width
        };
        // O cursor parado no fim do digitado (sem piscar: a lista parada não pede quadros).
        let x = (place.x + width + 1.0).min(place.right());
        let h = (t.font.size * 1.3).min(place.height);
        canvas.draw_line(PointF::new(x, place.center().y - h / 2.0), PointF::new(x, place.center().y + h / 2.0), &Stroke::new(text.color, 1.0));
        let y = r.y + SEARCH_ROW;
        canvas.draw_line(PointF::new(r.x + 1.0, y), PointF::new(r.right() - 1.0, y), &Stroke::new(theme.color("border"), 1.0));
    }
}

impl Component for ComboPopup {
    fn popup(&self) -> Option<&dyn aylis_core::Popup> {
        Some(self)
    }

    fn popup_mut(&mut self) -> Option<&mut dyn aylis_core::Popup> {
        Some(self)
    }

    leaf_control!("ComboPopup");

    // Some junto com quem a abriu (a tela refeita não deixa a lista órfã).

    // O clique fora fecha a lista, mesmo onde não recebe foco (o fundo da tela, um rótulo):
    // antes só a perda de foco do ComboBox fechava.

    // A barra: pegar o polegar e arrastar (na calha, fora do polegar, pula para lá). A linha da
    // pesquisa não escolhe nada.
    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        self.bar_press = event.position.y < self.top();
        if self.bar_press {
            ctx.set_handled();
            return;
        }
        let Some(thumb) = self.thumb() else { return };
        if event.position.x < thumb.x - 3.0 {
            return;
        }
        self.bar_press = true;
        if (thumb.y..thumb.bottom()).contains(&event.position.y) {
            self.dragging = Some(event.position.y - thumb.y);
        } else {
            self.dragging = Some(thumb.height / 2.0);
            self.drag_to(event.position.y);
        }
        ctx.repaint();
        ctx.set_handled();
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, _event: &PointerEvent) {
        if self.dragging.take().is_some() {
            ctx.repaint();
        }
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if let Some(grab) = self.dragging {
            if self.drag_to(event.position.y - grab + self.thumb().map_or(0.0, |t| t.height / 2.0)) {
                ctx.repaint();
            }
            return;
        }
        let over = self.thumb().is_some_and(|t| t.inflate(2.0).contains(event.position));
        if over != self.bar_hover {
            self.bar_hover = over;
            ctx.repaint();
        }
        // Na linha da pesquisa, a marca fica onde estava (o Enter ainda a escolhe).
        if event.position.y < self.top() {
            return;
        }
        if self.thumb().is_some_and(|t| event.position.x >= t.x - 3.0) {
            if self.hovered.take().is_some() {
                ctx.repaint();
            }
            return;
        }
        let hovered = self.index_at(event.position.y);
        if hovered != self.hovered {
            self.hovered = hovered;
            ctx.repaint();
        }
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &aylis_core::WheelEvent) {
        let max = self.max_first();
        // A roda de lado (touchpad, roda inclinável) não mexe na lista.
        if !event.touch && (event.delta.y == 0.0 || event.delta.x.abs() > event.delta.y.abs()) {
            return;
        }
        // Dedo: a lista anda junto (uma linha a cada ROW); roda: uma linha por passo.
        let step = if event.touch {
            self.touch_rest -= event.delta.y;
            let rows = (self.touch_rest / ROW).trunc();
            self.touch_rest -= rows * ROW;
            rows as isize
        } else if event.lines {
            // Uma linha por dente no passo padrão da roda; o `wheel_step` do app aumenta ou
            // diminui na mesma proporção, e o que sobra fica para o próximo dente.
            let turn = -event.delta.y / aylis_core::WHEEL_LINE;
            if turn * self.touch_rest < 0.0 {
                self.touch_rest = 0.0;
            }
            self.touch_rest += turn;
            let rows = (self.touch_rest + turn.signum() * 0.001).trunc();
            self.touch_rest -= rows;
            rows as isize
        } else if event.delta.y > 0.0 {
            -1
        } else {
            1
        };
        self.first = (self.first as isize + step).clamp(0, max as isize) as usize;
        ctx.repaint();
        ctx.set_handled();
    }

    fn click(&mut self, ctx: &mut EventCtx<'_>) {
        // Soltar a barra (ou a linha da pesquisa) não escolhe nada.
        if self.bar_press {
            return;
        }
        // A cabeça de um grupo e a opção desligada não escolhem nem fecham.
        let row = self.hovered.and_then(|h| self.items.get(h));
        if row.is_some_and(|r| !r.enabled) {
            return;
        }
        let choice = row.and_then(|r| r.item);
        let owner = self.owner;
        ctx.ui.send_message(owner, &Picked(choice));
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let theme = ctx.theme;
        let r = ctx.rect;
        canvas.fill_rect(r.offset(0.0, 3.0).inflate(1.0), 7.0, &Brush::Solid(aylis_core::Color::BLACK.with_opacity(0.12)));
        canvas.fill_rect(r, 6.0, &Brush::Solid(theme.color("surface")));
        canvas.stroke_rect(r, 6.0, &Stroke::new(theme.color("border"), 1.0));
        let mut text = ctx.text_style();
        text.color = theme.color("text");
        let top = self.top();
        if self.search {
            self.paint_search(canvas, ctx, &text);
            if self.items.is_empty() {
                let mut t = text.clone();
                t.color = theme.color("text_muted");
                let line = RectF::new(r.x + 12.0, r.y + top + 2.0, r.width - 24.0, ROW);
                canvas.draw_text(&aylis_core::messages::t(NOTHING_FOUND), line, &t);
            }
        }
        // Com a barra, as linhas param antes dela.
        let thumb = self.thumb();
        let room = if thumb.is_some() { self.bar + 4.0 } else { 0.0 };
        let grouped = self.items.iter().any(|r| r.item.is_none());
        for (row, i) in (self.first..self.items.len()).take(self.visible).enumerate() {
            let line = RectF::new(r.x + 2.0, r.y + top + 2.0 + row as f32 * ROW, r.width - 4.0 - room, ROW);
            let item = &self.items[i];
            if item.item.is_none() {
                let mut head = text.clone();
                head.color = theme.color("text_muted");
                head.font.weight = aylis_core::FontWeight::SemiBold;
                canvas.draw_text(&item.text, line.deflate(aylis_core::Bounds::symmetric(8.0, 0.0)), &head);
                continue;
            }
            if Some(i) == self.hovered && item.enabled {
                canvas.fill_rect(line, 4.0, &Brush::Solid(theme.color("primary").with_opacity(0.15)));
            } else if Some(i) == self.selected {
                canvas.fill_rect(line, 4.0, &Brush::Solid(theme.color("text").with_opacity(0.06)));
            }
            let mut t = text.clone();
            if !item.enabled {
                t.color = theme.color("text_muted");
            }
            // Num grupo, as opções ficam recuadas sob a cabeça.
            let indent = if grouped { 18.0 } else { 10.0 };
            let place = RectF::new(line.x + indent, line.y, line.width - indent - 10.0, line.height);
            paint_match(canvas, &item.text, &self.query, place, &t);
        }
        if let Some(thumb) = thumb {
            let dragging = self.dragging.is_some();
            let alpha = if dragging { 0.6 } else { 0.35 };
            let look = theme.scroll_bar(self.own_bar.as_deref(), dragging || self.bar_hover);
            let bar = crate::scroll_bar::Bar {
                width: self.bar,
                track: look.track,
                thumb: look.thumb.unwrap_or(theme.color("text_muted").with_opacity(alpha)),
                radius: look.radius,
            };
            let track = RectF::new(r.right() - self.bar - 3.0, r.y + top + 2.0, self.bar, r.height - top - 4.0);
            bar.paint(canvas, Some(track), thumb.offset(r.x, r.y), self.bar / 2.0);
        }
    }
}

impl aylis_core::Popup for ComboPopup {
    fn dies_with(&self) -> Option<ComponentId> {
        Some(self.owner)
    }

    fn closes_on_outside_press(&self) -> bool {
        true
    }
}

#[cfg(test)]
#[path = "combo_tests.rs"]
mod tests;
