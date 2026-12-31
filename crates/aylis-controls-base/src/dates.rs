//! Datas e horas: Calendar, DateEdit (campo com calendário suspenso) e TimeEdit.
//!
//! As propriedades guardam datas como texto ISO (`2026-10-24`) e horas como `14:30`
//! (ou `14:30:15`): o mesmo no JSON, no Inspetor e no código. A tela mostra no formato
//! do idioma (`24/10/2026` em pt-BR).

use std::any::Any;

use aylis_core::{
    Brush, Canvas, Color, Component, ComponentId, ControlBase, CursorShape, EventArgs, EventCtx, Key, KeyEvent,
    PaintCtx, PointF, PointerButton, PointerEvent, PopupOptions, PopupPlacement, RectF, SizeF, Stroke, TextAlign, WheelEvent,
    properties,
};

use crate::{Edit, leaf_control};

// ---------------------------------------------------------------------------
// Data simples (sem fuso: o calendário civil)

/// Uma data do calendário.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl Day {
    pub fn new(year: i32, month: u32, day: u32) -> Option<Self> {
        ((1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month)).then_some(Self { year, month, day })
    }

    /// `2026-10-24`.
    pub fn parse_iso(text: &str) -> Option<Self> {
        let mut parts = text.trim().splitn(3, '-');
        let y = parts.next()?.parse().ok()?;
        let m = parts.next()?.parse().ok()?;
        let d = parts.next()?.get(..2).unwrap_or("").trim_end_matches(|c: char| !c.is_ascii_digit()).parse().ok()?;
        Self::new(y, m, d)
    }

    pub fn iso(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Hoje, no fuso do aparelho (a plataforma informa o fuso; sem ela, em UTC).
    pub fn today() -> Self {
        // web_time: no navegador o std::time::SystemTime não existe (entra em pânico).
        let secs = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
        Self::from_days((secs + aylis_core::platform::local_offset(secs)).div_euclid(86_400))
    }

    /// Dias desde 1970-01-01.
    pub fn days(&self) -> i64 {
        // Algoritmo de Howard Hinnant (calendário gregoriano proléptico).
        let (y, m, d) = (self.year as i64 - i64::from(self.month <= 2), self.month as i64, self.day as i64);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    pub fn from_days(days: i64) -> Self {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let y = (yoe + era * 400 + i64::from(m <= 2)) as i32;
        Self { year: y, month: m, day: d }
    }

    /// Dia da semana: 0 = domingo.
    pub fn weekday(&self) -> u32 {
        (self.days() + 4).rem_euclid(7) as u32
    }

    pub fn add_days(&self, n: i64) -> Self {
        Self::from_days(self.days() + n)
    }

    /// Soma meses (o dia fica no último do mês se não existir: 31/01 + 1 = 28/02).
    pub fn add_months(&self, n: i32) -> Self {
        // Em `i64`: o ano enorme vezes 12 estourava o `i32`.
        let total = self.year as i64 * 12 + self.month as i64 - 1 + n as i64;
        let year = total.div_euclid(12).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        let month = total.rem_euclid(12) as u32 + 1;
        Self { year, month, day: self.day.min(days_in_month(year, month)) }
    }

    /// No formato do idioma (`dd/mm/yyyy`, `mm/dd/yyyy`, `yyyy-mm-dd`).
    pub fn format(&self, pattern: &str) -> String {
        pattern
            .to_lowercase()
            .replace("yyyy", &format!("{:04}", self.year))
            .replace("mm", &format!("{:02}", self.month))
            .replace("dd", &format!("{:02}", self.day))
    }

    /// Lê no formato do idioma (aceita `/`, `-` ou `.`). Também aceita:
    /// - o ISO (`2026-10-24`) em qualquer idioma (colado de outro sistema, não é ambíguo);
    /// - sem o ano (`24/10`): o ano atual;
    /// - o ano com 1 ou 2 dígitos: o mais perto de hoje, até 50 anos para trás ou para a frente
    ///   (em 2026, `99` é 1999 e `30` é 2030).
    pub fn parse(text: &str, pattern: &str) -> Option<Self> {
        let parts: Vec<&str> = text.split(['/', '-', '.', ' ']).filter(|s| !s.is_empty()).collect();
        let nums: Vec<i64> = parts.iter().map(|s| s.parse().ok()).collect::<Option<_>>()?;
        let order: Vec<char> = pattern.to_lowercase().chars().filter(|c| matches!(c, 'y' | 'm' | 'd')).fold(Vec::new(), |mut v, c| {
            if v.last() != Some(&c) {
                v.push(c);
            }
            v
        });
        // O ISO: o ano de 4 dígitos primeiro, separado por `-`.
        let iso = nums.len() == 3 && parts[0].len() == 4 && text.trim().split('-').count() == 3;
        let order: Vec<char> = if iso { vec!['y', 'm', 'd'] } else { order };
        let (nums, order) = match nums.len() {
            3 => (nums, order),
            // Sem o ano: o dia e o mês na ordem do idioma, no ano atual.
            2 => {
                let year = i64::from(Self::today().year);
                let mut full = Vec::new();
                let mut it = nums.iter();
                for c in &order {
                    full.push(if *c == 'y' { year } else { *it.next()? });
                }
                (full, order)
            }
            _ => return None,
        };
        let get = |k: char| order.iter().position(|&c| c == k).and_then(|i| nums.get(i).copied());
        let mut y = get('y')?;
        let typed = order.iter().position(|&c| c == 'y').and_then(|i| parts.get(i)).map_or(4, |p| p.len());
        if y < 100 && typed <= 2 {
            // A janela de 100 anos em volta de hoje (os sistemas de mesa usam uma fixa, que envelhece).
            let now = i64::from(Self::today().year);
            y += now - now.rem_euclid(100);
            if y > now + 50 {
                y -= 100;
            } else if y <= now - 50 {
                y += 100;
            }
        }
        // O ano de quatro dígitos, como os outros calendários (o ano 999999999 digitado
        // estourava as contas de mês).
        if !(1..=9999).contains(&y) {
            return None;
        }
        Self::new(y as i32, get('m')? as u32, get('d')? as u32)
    }
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        _ => 0,
    }
}

// ---------------------------------------------------------------------------
// Calendar

const HEADER: f32 = 36.0;
const NAMES: f32 = 24.0;

/// Calendário de um mês: clique num dia escolhe; ‹ › e a roda trocam o mês. Pelo teclado, as
/// setas andam o destaque pelos dias, PageUp/PageDown pelos meses, Home/End vão ao começo e ao
/// fim da semana e Ctrl+Home a hoje; só Enter ou Espaço escolhem (e disparam `on_change`). No
/// modo mês, as setas andam pelos meses e PageUp/PageDown pelos anos. `on_change` traz a data ISO.
pub struct Calendar {
    pub base: ControlBase,
    /// Data escolhida (ISO, `2026-10-24`); vazia = nenhuma.
    pub date: String,
    /// Intervalo (o `v-date-picker` com `multiple="range"`): o 1º clique é `date`, o 2º
    /// `end_date`; `on_change` recebe `início;fim`.
    pub range: bool,
    /// O fim do intervalo, com `range` (ISO); vazia = só o início escolhido.
    pub end_date: String,
    /// Escolhe o mês (o `v-month-picker`): `date` fica no dia 1.
    pub month_mode: bool,
    /// Dias com eventos (ISO): ganham um ponto embaixo do número.
    pub events: Vec<String>,
    /// O primeiro dia que se escolhe (ISO); os de antes ficam apagados. Vazio = sem limite.
    pub min: String,
    /// O último dia que se escolhe (ISO); os de depois ficam apagados. Vazio = sem limite.
    pub max: String,
    /// A hora embaixo dos dias (o `time_in_popup` do `DateTimeEdit`).
    clock: Option<ClockRow>,
    /// Mês mostrado (primeiro dia).
    shown: Day,
    hovered: Option<Day>,
    /// O dia destacado pelo teclado (o Enter escolhe); `None`: o escolhido, ou o mês mostrado.
    cursor: Option<Day>,
    /// Aberto por um DateEdit: avisa ele em vez de disparar `on_change`.
    owner: Option<ComponentId>,
}

impl Default for Calendar {
    fn default() -> Self {
        let mut base = ControlBase::new(280.0, 280.0);
        base.set_can_focus(true).set_cursor(CursorShape::Pointer);
        let today = Day::today();
        Self {
            base,
            date: String::new(),
            range: false,
            end_date: String::new(),
            month_mode: false,
            events: Vec::new(),
            min: String::new(),
            max: String::new(),
            clock: None,
            shown: Day { day: 1, ..today },
            hovered: None,
            cursor: None,
            owner: None,
        }
    }
}

/// Mensagem do calendário suspenso para o campo: o dia escolhido (o clique, o Enter). As setas
/// só andam o destaque no calendário; o campo muda na escolha.
#[derive(Debug)]
struct PickedDay(Day);

/// Mensagem do calendário suspenso com a hora: o dia, os minutos desde a meia-noite e se é para
/// fechar (o OK, o Enter).
struct PickedDayTime(Day, u32, bool);

/// A linha da hora embaixo dos dias do calendário suspenso.
struct ClockRow {
    /// Minutos desde a meia-noite.
    minutes: u32,
    /// Quanto as setas do minuto somam.
    step: u32,
    /// Onde está o teclado: nos dias, na hora ou no minuto (o Tab troca).
    part: ClockPart,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClockPart {
    Days,
    Hour,
    Minute,
}

/// A altura da linha da hora.
const CLOCK_ROW: f32 = 46.0;

/// A faixa aceita por um campo de data ou de hora: `min` e `max`, cada um opcional.
struct Limits<T> {
    min: Option<T>,
    max: Option<T>,
    /// A faixa passa da meia-noite (`22:00` a `06:00`): vale de `min` em diante e até `max`.
    overnight: bool,
}

impl<T: Copy + PartialOrd> Limits<T> {
    /// Datas: `min` e `max` trocados valem na ordem certa.
    fn new(min: Option<T>, max: Option<T>) -> Self {
        match (min, max) {
            (Some(a), Some(b)) if a > b => Self { min: Some(b), max: Some(a), overnight: false },
            _ => Self { min, max, overnight: false },
        }
    }

    /// Horas: `min` depois de `max` é a faixa que passa da meia-noite.
    fn of_day(min: Option<T>, max: Option<T>) -> Self {
        let overnight = matches!((min, max), (Some(a), Some(b)) if a > b);
        Self { min, max, overnight }
    }

    fn contains(&self, v: T) -> bool {
        let (after, before) = (self.min.is_none_or(|m| v >= m), self.max.is_none_or(|m| v <= m));
        if self.overnight { after || before } else { after && before }
    }

    /// Onde a seta para, indo de `from` para `to`: `to`, ou a ponta da faixa que estava no caminho.
    fn step(&self, from: T, to: T, up: bool) -> T {
        if self.contains(to) {
            return to;
        }
        // Dentro da faixa, para na ponta desse lado; de fora, entra pela mais perto.
        let (low, high) = (self.min.unwrap_or(to), self.max.unwrap_or(to));
        if self.contains(from) || self.overnight {
            return if up == self.contains(from) { high } else { low };
        }
        if from < low { low } else { high }
    }

    fn message(&self, show: impl Fn(T) -> String) -> String {
        use aylis_core::messages::tf;
        match (self.min, self.max) {
            (Some(a), Some(b)) => tf("Fora da faixa: de {0} a {1}", &[&show(a), &show(b)]),
            (Some(a), None) => tf("O mínimo é {0}", &[&show(a)]),
            (None, Some(b)) => tf("O máximo é {0}", &[&show(b)]),
            (None, None) => String::new(),
        }
    }
}

/// O calendário ou o relógio aberto por um dos campos (DateEdit, TimeEdit, DateTimeEdit): o
/// código comum dos três, pelo serviço de popup do núcleo ([`aylis_core::Ui::open_popup`]). A
/// camada abre embaixo do campo (em cima, ou do lado com mais lugar, sem sair do form), fecha
/// com o clique fora, com o Esc e com o campo liberado, escondido ou desligado, e recebe as
/// teclas do campo antes dele (as setas andam pela grade).
#[derive(Default)]
pub(crate) struct Dropdown(Option<ComponentId>);

impl Dropdown {
    pub(crate) fn is_open(&self) -> bool {
        self.0.is_some()
    }

    /// Abre `picker` (de tamanho `size`) embaixo do campo, cujo retângulo no pai é `field`.
    pub(crate) fn open<C: Component>(&mut self, ctx: &mut EventCtx<'_>, field: RectF, picker: C, size: SizeF) {
        if self.0.is_some() {
            return;
        }
        let anchor = ctx.ui.to_form(ctx.id, field);
        // Num form mais estreito ou mais baixo que ela, a camada encolhe (a grade e o mostrador
        // se ajustam) em vez de cobrir o campo.
        let placement = PopupPlacement::default().narrow(200.0).shrink(220.0);
        let (id, _) = ctx.ui.open_popup(ctx.id, picker, anchor, size, &placement, PopupOptions::default().keys(true));
        self.0 = Some(id);
        ctx.repaint();
    }

    pub(crate) fn close(&mut self, ctx: &mut EventCtx<'_>) {
        if let Some(p) = self.0.take() {
            ctx.ui.close_popup(p);
            ctx.repaint();
        }
    }

    /// O núcleo liberou a camada (o clique fora, o Esc, o campo escondido).
    pub(crate) fn freed(&mut self, freed: ComponentId) {
        if self.0 == Some(freed) {
            self.0 = None;
        }
    }
}

/// O tamanho do calendário aberto por um campo.
const CALENDAR_POPUP: SizeF = SizeF { width: 280.0, height: 290.0 };

impl Calendar {
    pub fn new(date: &str) -> Self {
        let mut c = Self { date: date.to_string(), ..Default::default() };
        c.sync("date");
        c
    }

    /// O calendário suspenso de um campo (`owner`): avisa o campo em vez de disparar o
    /// `on_change`, e não toma o foco (o teclado chega pelo serviço de popup).
    fn popup_for(owner: ComponentId, date: &str) -> Self {
        let mut calendar = Self::new(date);
        calendar.owner = Some(owner);
        calendar.base.set_can_focus(false);
        calendar
    }

    /// A data escolhida.
    pub fn selected(&self) -> Option<Day> {
        Day::parse_iso(&self.date)
    }

    fn sync(&mut self, _name: &str) {
        // Valor inválido pelo código não fica gravado (o mesmo que o usuário não consegue digitar).
        if !self.date.is_empty() && self.selected().is_none() {
            self.date.clear();
        }
        if !self.end_date.is_empty() && Day::parse_iso(&self.end_date).is_none() {
            self.end_date.clear();
        }
        for limit in [&mut self.min, &mut self.max] {
            if Day::parse_iso(limit).is_none() {
                limit.clear();
            }
        }
        if let Some(d) = self.selected() {
            self.shown = Day { day: 1, ..d };
        }
        self.cursor = None;
    }

    fn limits(&self) -> Limits<Day> {
        Limits::new(Day::parse_iso(&self.min), Day::parse_iso(&self.max))
    }

    /// O dia (ou o mês, no modo mês) está fora do `min` e do `max`: não se escolhe.
    fn is_blocked(&self, day: Day) -> bool {
        let limits = self.limits();
        if !self.month_mode {
            return !limits.contains(day);
        }
        let last = Day { day: days_in_month(day.year, day.month), ..day };
        limits.min.is_some_and(|m| last < m) || limits.max.is_some_and(|m| Day { day: 1, ..day } > m)
    }

    fn grid(&self) -> (RectF, f32, f32) {
        let b = self.base.bounds();
        let foot = if self.clock.is_some() { CLOCK_ROW } else { 0.0 };
        let area = RectF::new(6.0, HEADER + NAMES, b.width - 12.0, (b.height - HEADER - NAMES - 6.0 - foot).max(0.0));
        (area, area.width / 7.0, area.height / 6.0)
    }

    /// Na linha da hora: a caixa da hora, a do minuto e o botão OK. Estreito, sem o recuo.
    fn clock_boxes(&self) -> [RectF; 3] {
        let b = self.base.bounds();
        let y = b.height - CLOCK_ROW + 4.0;
        let h = CLOCK_ROW - 12.0;
        let x = if b.width < 250.0 { 8.0 } else { 40.0 };
        [RectF::new(x, y, 54.0, h), RectF::new(x + 64.0, y, 54.0, h), RectF::new(b.width - 60.0, y, 50.0, h)]
    }

    /// Soma na hora ou no minuto (cada um dá a volta sozinho) e avisa o campo.
    fn step_clock(&mut self, ctx: &mut EventCtx<'_>, part: ClockPart, up: bool) {
        let Some(clock) = self.clock.as_mut() else { return };
        let (hour, minute) = (clock.minutes / 60, clock.minutes % 60);
        clock.minutes = match (part, up) {
            (ClockPart::Hour, true) => (hour + 1) % 24 * 60 + minute,
            (ClockPart::Hour, false) => (hour + 23) % 24 * 60 + minute,
            (_, true) => hour * 60 + (minute + clock.step) % 60,
            (_, false) => hour * 60 + (minute + 60 - clock.step % 60) % 60,
        };
        clock.part = part;
        self.send_day_time(ctx, false);
    }

    /// O dia e a hora de agora para o campo (sem dia escolhido: hoje, dentro da faixa).
    fn send_day_time(&mut self, ctx: &mut EventCtx<'_>, done: bool) {
        let (Some(owner), Some(clock)) = (self.owner, self.clock.as_ref()) else { return };
        let minutes = clock.minutes;
        let day = self.selected().unwrap_or_else(|| {
            let today = Day::today();
            self.limits().step(today, today, true)
        });
        self.date = day.iso();
        ctx.ui.send_message(owner, &PickedDayTime(day, minutes, done));
        ctx.repaint();
    }

    /// As teclas da linha da hora: o Tab passa pelos dias, a hora e o minuto (e depois sai do
    /// campo). Devolve se tratou.
    fn clock_key(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) -> bool {
        let Some(clock) = self.clock.as_mut() else { return false };
        let part = clock.part;
        match event.key {
            Key::Tab => {
                clock.part = match (part, event.modifiers.shift) {
                    (ClockPart::Days, false) => ClockPart::Hour,
                    (ClockPart::Hour, false) => ClockPart::Minute,
                    (ClockPart::Minute, true) => ClockPart::Hour,
                    (ClockPart::Hour, true) => ClockPart::Days,
                    _ => return false,
                };
            }
            _ if part == ClockPart::Days => return false,
            Key::Left => clock.part = ClockPart::Hour,
            Key::Right => clock.part = ClockPart::Minute,
            Key::Up | Key::Down => self.step_clock(ctx, part, event.key == Key::Up),
            Key::Enter => self.send_day_time(ctx, true),
            _ => return false,
        }
        ctx.repaint();
        true
    }

    fn paint_clock(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, clock: &ClockRow) {
        let r = ctx.rect;
        let theme = ctx.theme;
        let top = r.bottom() - CLOCK_ROW;
        canvas.draw_line(PointF::new(r.x + 8.0, top), PointF::new(r.right() - 8.0, top), &Stroke::new(theme.color("border"), 1.0));
        let boxes = self.clock_boxes().map(|b| b.offset(r.x, r.y));
        if boxes[0].x - r.x > 30.0 {
            ctx.draw_icon(canvas, "clock", RectF::new(r.x + 14.0, boxes[0].center().y - 9.0, 18.0, 18.0), theme.color("text_muted"));
        }
        let mut text = ctx.text_style();
        text.h_align = TextAlign::Center;
        let arrow = Stroke::new(theme.color("text_muted"), 1.5);
        for (b, value, part) in [(boxes[0], clock.minutes / 60, ClockPart::Hour), (boxes[1], clock.minutes % 60, ClockPart::Minute)] {
            let focused = clock.part == part;
            canvas.stroke_rect(b, 6.0, &Stroke::new(theme.color(if focused { "focus_ring" } else { "border" }), if focused { 2.0 } else { 1.0 }));
            canvas.draw_text(&format!("{value:02}"), RectF::new(b.x, b.y, b.width - 18.0, b.height), &text);
            let x = b.right() - 11.0;
            for (y, d) in [(b.y + b.height * 0.3, -2.0f32), (b.y + b.height * 0.7, 2.0)] {
                canvas.draw_line(PointF::new(x - 4.0, y - d), PointF::new(x, y + d), &arrow);
                canvas.draw_line(PointF::new(x, y + d), PointF::new(x + 4.0, y - d), &arrow);
            }
        }
        canvas.draw_text(":", RectF::new(boxes[0].right(), boxes[0].y, 10.0, boxes[0].height), &text);
        canvas.fill_rect(boxes[2], 6.0, &Brush::Solid(theme.color("primary")));
        text.color = theme.color("on_primary");
        canvas.draw_text(&aylis_core::messages::t("OK"), boxes[2], &text);
    }

    /// Primeira célula da grade (pode ser do mês anterior).
    fn first_cell(&self, first_weekday: u8) -> Day {
        let back = (self.shown.weekday() as i64 - first_weekday as i64).rem_euclid(7);
        self.shown.add_days(-back)
    }

    fn day_at(&self, p: PointF, first_weekday: u8) -> Option<Day> {
        let (area, cw, ch) = self.grid();
        if !area.contains(p) {
            return None;
        }
        let col = ((p.x - area.x) / cw) as i64;
        let row = ((p.y - area.y) / ch) as i64;
        Some(self.first_cell(first_weekday).add_days(row * 7 + col))
    }

    /// O mês na posição (modo mês: 3 colunas × 4 linhas).
    fn month_at(&self, p: PointF) -> Option<Day> {
        let b = self.base.bounds();
        let area = RectF::new(6.0, HEADER, b.width - 12.0, (b.height - HEADER - 6.0).max(0.0));
        if !area.contains(p) {
            return None;
        }
        let col = ((p.x - area.x) / (area.width / 3.0)) as u32;
        let row = ((p.y - area.y) / (area.height / 4.0)) as u32;
        Day::new(self.shown.year, (row * 3 + col + 1).min(12), 1)
    }

    /// Escolhe `day` (o clique, o Enter): dispara `on_change` só se a data mudou.
    fn choose(&mut self, ctx: &mut EventCtx<'_>, day: Day) {
        if self.is_blocked(day) {
            return;
        }
        self.cursor = Some(day);
        if self.range && self.owner.is_none() {
            let iso = day.iso();
            if self.date.is_empty() || !self.end_date.is_empty() {
                self.date = iso;
                self.end_date.clear();
            } else if iso < self.date {
                self.end_date = std::mem::replace(&mut self.date, iso);
            } else {
                self.end_date = iso;
            }
            ctx.fire("on_change", EventArgs::Text(format!("{};{}", self.date, self.end_date)));
            ctx.repaint();
            return;
        }
        let changed = self.date != day.iso();
        self.date = day.iso();
        self.shown = Day { day: 1, ..day };
        match self.owner {
            // Com a hora embaixo, o clique no dia não fecha: falta acertar a hora.
            Some(_) if self.clock.is_some() => self.send_day_time(ctx, false),
            Some(owner) => {
                ctx.ui.send_message(owner, &PickedDay(day));
            }
            None if changed => ctx.fire("on_change", EventArgs::Text(self.date.clone())),
            None => {}
        }
        ctx.repaint();
    }
}

impl Component for Calendar {
    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    // O `on_change` do valor mudado pelo código leva o mesmo que o do usuário.
    fn change_args(&self, _name: &str, _value: &aylis_core::PropValue) -> Option<EventArgs> {
        match (self.owner, self.range) {
            (Some(_), _) => None,
            (None, true) => Some(EventArgs::Text(format!("{};{}", self.date, self.end_date))),
            (None, false) => Some(EventArgs::Text(self.date.clone())),
        }
    }

    leaf_control!("Calendar");

    properties! {
        date: String as Date => "Data",
        range: bool => "Behavior",
        end_date: String as Date => "Data",
        month_mode: bool => "Behavior",
        events: Vec<String> => "Data",
        min: String as Date => "Behavior",
        max: String as Date => "Behavior";
        events: on_change: aylis_core::DateRange;
        on_set: sync
    }

    // Para leitores de tela e automação: os botões de mês anterior e próximo e cada dia da
    // grade (o nome é a data ISO, `2026-10-27`; no modo mês, o nome do mês).

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button != PointerButton::Primary {
            return;
        }
        let w = self.base.bounds().width;
        let step = if self.month_mode { 12 } else { 1 };
        if event.position.y < HEADER {
            if event.position.x < 40.0 {
                self.shown = self.shown.add_months(-step);
            } else if event.position.x > w - 40.0 {
                self.shown = self.shown.add_months(step);
            }
            ctx.repaint();
            return;
        }
        if self.month_mode {
            if let Some(m) = self.month_at(event.position) {
                self.choose(ctx, m);
            }
            return;
        }
        if self.clock.is_some() && event.position.y >= self.base.bounds().height - CLOCK_ROW {
            let [hour, minute, ok] = self.clock_boxes();
            let p = event.position;
            if ok.contains(p) {
                self.send_day_time(ctx, true);
            } else if let Some((b, part)) = [(hour, ClockPart::Hour), (minute, ClockPart::Minute)].into_iter().find(|(b, _)| b.contains(p)) {
                if p.x >= b.right() - 22.0 {
                    self.step_clock(ctx, part, p.y < b.center().y);
                } else if let Some(clock) = self.clock.as_mut() {
                    clock.part = part;
                }
            }
            ctx.repaint();
            return;
        }
        let first = ctx.ui.locale().first_day_of_week;
        if let Some(day) = self.day_at(event.position, first) {
            if let Some(clock) = self.clock.as_mut() {
                clock.part = ClockPart::Days;
            }
            self.choose(ctx, day);
        }
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let first = ctx.ui.locale().first_day_of_week;
        let hovered = self.day_at(event.position, first).filter(|d| !self.is_blocked(*d));
        if hovered != self.hovered {
            self.hovered = hovered;
            ctx.repaint();
        }
    }

    fn pointer_leave(&mut self, ctx: &mut EventCtx<'_>) {
        self.hovered = None;
        ctx.repaint();
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        if event.touch {
            return;
        }
        // Sobre a hora ou o minuto, a roda muda o que está embaixo do mouse.
        if self.clock.is_some() {
            let [hour, minute, _] = self.clock_boxes();
            if let Some((_, part)) = [(hour, ClockPart::Hour), (minute, ClockPart::Minute)].into_iter().find(|(b, _)| b.contains(event.position)) {
                if event.delta.y != 0.0 {
                    self.step_clock(ctx, part, event.delta.y > 0.0);
                }
                ctx.set_handled();
                return;
            }
        }
        // No modo mês, a página é o ano (como os botões ‹ ›).
        let step = if self.month_mode { 12 } else { 1 };
        self.shown = self.shown.add_months(if event.delta.y > 0.0 { -step } else { step });
        ctx.repaint();
        ctx.set_handled();
    }

    // As teclas andam o destaque (`cursor`), sem escolher: só Enter ou Espaço escolhem, como o
    // clique. Assim o modo intervalo não fecha a faixa a cada seta, e o campo que abriu o
    // calendário só muda na escolha.
    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if self.clock_key(ctx, event) {
            ctx.set_handled();
            return;
        }
        let current = self.cursor.or_else(|| self.selected()).unwrap_or(self.shown);
        let ctrl = event.modifiers.ctrl;
        let next = if self.month_mode {
            let current = Day { day: 1, ..current };
            match event.key {
                Key::Left => current.add_months(-1),
                Key::Right => current.add_months(1),
                Key::Up => current.add_months(-3),
                Key::Down => current.add_months(3),
                Key::PageUp => current.add_months(-12),
                Key::PageDown => current.add_months(12),
                Key::Home if ctrl => Day { day: 1, ..Day::today() },
                Key::Home => Day { month: 1, ..current },
                Key::End => Day { month: 12, ..current },
                Key::Enter | Key::Space => {
                    self.choose(ctx, current);
                    ctx.set_handled();
                    return;
                }
                _ => return,
            }
        } else {
            // Quantos dias o destaque está do começo da semana do idioma.
            let back = (current.weekday() as i64 - ctx.ui.locale().first_day_of_week as i64).rem_euclid(7);
            match event.key {
                Key::Left => current.add_days(-1),
                Key::Right => current.add_days(1),
                Key::Up => current.add_days(-7),
                Key::Down => current.add_days(7),
                Key::PageUp => current.add_months(-1),
                Key::PageDown => current.add_months(1),
                Key::Home if ctrl => Day::today(),
                Key::Home => current.add_days(-back),
                Key::End => current.add_days(6 - back),
                Key::Enter | Key::Space => {
                    self.choose(ctx, current);
                    if event.key == Key::Enter && !self.is_blocked(current) {
                        self.send_day_time(ctx, true);
                    }
                    ctx.set_handled();
                    return;
                }
                _ => return,
            }
        };
        self.cursor = Some(next);
        self.shown = Day { day: 1, ..next };
        ctx.repaint();
        ctx.set_handled();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let s = ctx.style;
        let r = ctx.rect;
        let theme = ctx.theme;
        if self.owner.is_some() {
            canvas.fill_rect(r.offset(0.0, 3.0).inflate(1.0), s.radius + 1.0, &Brush::Solid(Color::BLACK.with_opacity(0.14)));
        }
        canvas.fill_rect(r, s.radius, &Brush::Solid(s.fill));
        if s.border_width > 0.0 {
            canvas.stroke_rect(r, s.radius, &Stroke::new(s.border_color, s.border_width));
        }
        let locale = ctx.ui.locale();
        let mut text = ctx.text_style();
        text.h_align = TextAlign::Center;
        // Cabeçalho: ‹ março de 2026 › (no modo mês, só o ano).
        let month = locale.month_names[(self.shown.month - 1) as usize];
        let mut title = text.clone();
        title.font.weight = aylis_core::FontWeight::Bold;
        let heading = if self.month_mode { self.shown.year.to_string() } else { format!("{month} {}", self.shown.year) };
        canvas.draw_text(&heading, RectF::new(r.x + 40.0, r.y, r.width - 80.0, HEADER), &title);
        let arrow = Stroke::new(theme.color("text_muted"), 1.8);
        for (x, d) in [(r.x + 20.0, 1.0f32), (r.right() - 20.0, -1.0)] {
            let cy = r.y + HEADER / 2.0;
            canvas.draw_line(PointF::new(x + 3.0 * d, cy - 5.0), PointF::new(x - 2.0 * d, cy), &arrow);
            canvas.draw_line(PointF::new(x - 2.0 * d, cy), PointF::new(x + 3.0 * d, cy + 5.0), &arrow);
        }
        if self.month_mode {
            let area = RectF::new(r.x + 6.0, r.y + HEADER, r.width - 12.0, (r.height - HEADER - 6.0).max(0.0));
            let (cw, ch) = (area.width / 3.0, area.height / 4.0);
            let chosen = self.selected().map(|d| (d.year, d.month));
            for m in 0..12u32 {
                let rect = RectF::new(area.x + (m % 3) as f32 * cw, area.y + (m / 3) as f32 * ch, cw, ch).inflate(-4.0);
                let mut style = text.clone();
                if Day::new(self.shown.year, m + 1, 1).is_some_and(|d| self.is_blocked(d)) {
                    style.color = theme.color("text_muted").with_opacity(0.35);
                }
                if chosen == Some((self.shown.year, m + 1)) {
                    canvas.fill_rect(rect, rect.height / 2.0, &Brush::Solid(theme.color("primary")));
                    style.color = theme.color("on_primary");
                }
                if self.cursor.is_some_and(|c| c.year == self.shown.year && c.month == m + 1) {
                    canvas.stroke_rect(rect.inflate(2.0), rect.height / 2.0 + 2.0, &Stroke::new(theme.color("focus_ring"), 2.0));
                }
                let name = locale.short_month_names[m as usize];
                canvas.draw_text(&name, rect, &style);
            }
            return;
        }
        let (area, cw, ch) = self.grid();
        let area = area.offset(r.x, r.y);
        let mut small = text.clone();
        small.font.size = (text.font.size - 2.0).max(9.0);
        small.color = theme.color("text_muted");
        for i in 0..7 {
            let name = locale.short_day_names[(i + locale.first_day_of_week as usize) % 7];
            canvas.draw_text(name, RectF::new(area.x + i as f32 * cw, r.y + HEADER, cw, NAMES), &small);
        }
        let first = self.first_cell(locale.first_day_of_week);
        let today = Day::today();
        let selected = self.selected();
        let end = if self.range { Day::parse_iso(&self.end_date) } else { None };
        let primary = theme.color("primary");
        let marked: Vec<&str> = self.events.iter().map(String::as_str).filter(|e| !e.is_empty()).collect();
        let limits = self.limits();
        for cell in 0..42 {
            let day = first.add_days(cell);
            let rect = RectF::new(area.x + (cell % 7) as f32 * cw, area.y + (cell / 7) as f32 * ch, cw, ch).inflate(-2.0);
            let mut style = text.clone();
            let iso = day.iso();
            // Os dias do meio do intervalo: uma faixa clara.
            if let (Some(a), Some(b)) = (selected, end) {
                if iso > a.iso() && iso < b.iso() {
                    canvas.fill_rect(RectF::new(rect.x - 2.0, rect.y, rect.width + 4.0, rect.height), 0.0, &Brush::Solid(primary.with_opacity(0.14)));
                }
            }
            let endpoint = Some(day) == selected || (end.is_some() && Some(day) == end);
            if marked.contains(&iso.as_str()) {
                let d = 4.0;
                let dot = RectF::new(rect.x + (rect.width - d) / 2.0, rect.bottom() - d - 2.0, d, d);
                canvas.fill_ellipse(dot, &Brush::Solid(if endpoint { theme.color("on_primary") } else { primary }));
            }
            if endpoint {
                canvas.fill_rect(rect, 6.0, &Brush::Solid(primary));
                style.color = theme.color("on_primary");
            } else if Some(day) == self.hovered {
                canvas.fill_rect(rect, 6.0, &Brush::Solid(theme.color("hover_overlay")));
            }
            if day == today && Some(day) != selected {
                canvas.stroke_rect(rect, 6.0, &Stroke::new(primary, 1.5));
            }
            // O destaque do teclado (o Enter escolhe este).
            if Some(day) == self.cursor {
                canvas.stroke_rect(rect.inflate(1.0), 7.0, &Stroke::new(theme.color("focus_ring"), 2.0));
            }
            if day.month != self.shown.month {
                style.color = theme.color("text_muted").with_opacity(0.6);
            }
            if !endpoint && !limits.contains(day) {
                style.color = theme.color("text_muted").with_opacity(0.35);
            }
            canvas.draw_text(&day.day.to_string(), rect, &style);
        }
        if let Some(clock) = &self.clock {
            self.paint_clock(canvas, ctx, clock);
        }
    }
}

impl aylis_core::AccessibleItems for Calendar {
    fn access_items(&self, ui: &aylis_core::Ui, _: ComponentId) -> Vec<aylis_core::automation::AccessItem> {
        use aylis_core::automation::{AccessItem, ItemRole};
        let w = self.base.bounds().width;
        let mut out = vec![
            AccessItem::new(ItemRole::Button, ui.tr(if self.month_mode { "Ano anterior" } else { "Mês anterior" })).rect(RectF::new(0.0, 0.0, 40.0, HEADER)),
            AccessItem::new(ItemRole::Button, ui.tr(if self.month_mode { "Próximo ano" } else { "Próximo mês" })).rect(RectF::new(w - 40.0, 0.0, 40.0, HEADER)),
        ];
        let chosen = self.selected();
        if self.month_mode {
            let names = ui.locale().month_names;
            for m in 0..12u32 {
                let selected = chosen.is_some_and(|d| d.year == self.shown.year && d.month == m + 1);
                let blocked = Day::new(self.shown.year, m + 1, 1).is_some_and(|d| self.is_blocked(d));
                out.push(AccessItem::new(ItemRole::Cell, names[m as usize].to_string()).selected(selected).disabled(blocked));
            }
            return out;
        }
        let (area, cw, ch) = self.grid();
        let first = self.first_cell(ui.locale().first_day_of_week);
        let end = Day::parse_iso(&self.end_date);
        for i in 0..42i64 {
            let day = first.add_days(i);
            let selected = chosen == Some(day) || (self.range && chosen.zip(end).is_some_and(|(a, b)| day >= a && day <= b));
            let rect = RectF::new(area.x + (i % 7) as f32 * cw, area.y + (i / 7) as f32 * ch, cw, ch);
            out.push(AccessItem::new(ItemRole::Cell, day.iso()).selected(selected).disabled(self.is_blocked(day)).cell((i / 7) as usize, (i % 7) as usize).rect(rect));
        }
        out
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: aylis_core::automation::ItemAction) -> bool {
        let step = if self.month_mode { 12 } else { 1 };
        match index {
            0 => self.shown = self.shown.add_months(-step),
            1 => self.shown = self.shown.add_months(step),
            i if self.month_mode => {
                let Some(m) = Day::new(self.shown.year, (i - 2 + 1).min(12) as u32, 1) else { return false };
                if self.is_blocked(m) {
                    return false;
                }
                self.choose(ctx, m);
            }
            i if i < 44 => {
                let day = self.first_cell(ctx.ui.locale().first_day_of_week).add_days(i as i64 - 2);
                if self.is_blocked(day) {
                    return false;
                }
                self.choose(ctx, day);
            }
            _ => return false,
        }
        ctx.repaint();
        true
    }
}

// ---------------------------------------------------------------------------
// DateEdit

const BUTTON: f32 = 28.0;

/// O texto que não é data (ou hora) fica no campo, marcado com `message` embaixo, para o
/// usuário corrigir em vez de perder o que digitou; o valor não muda.
fn mark_invalid(edit: &mut Edit, ctx: &mut EventCtx<'_>, message: &str) {
    edit.error = aylis_core::messages::t(message);
    ctx.repaint();
}

/// Tira a marca de [`mark_invalid`] e a da faixa (`range_mark`); um erro posto pelo app fica.
fn clear_invalid(edit: &mut Edit, message: &str, range_mark: &mut String) {
    if edit.error == aylis_core::messages::t(message) || (!range_mark.is_empty() && edit.error == *range_mark) {
        edit.error.clear();
    }
    range_mark.clear();
}

/// O valor fora do `min` e do `max`: marcado com a faixa embaixo do campo.
fn mark_range(edit: &mut Edit, message: String, range_mark: &mut String) {
    edit.error = message.clone();
    *range_mark = message;
}

const INVALID_DATE: &str = "Data inválida";
const INVALID_TIME: &str = "Hora inválida";

/// Campo de data com calendário suspenso. Digite no formato do
/// idioma ou escolha no calendário (clique no ícone, Alt+↓ ou F4). `date` é ISO;
/// `on_change` traz a data ISO (vazia ao apagar). Também aceita o ISO, a data sem o ano (o
/// atual) e o ano com 2 dígitos (o mais perto de hoje); o texto que não é data fica no campo,
/// marcado como erro, e a data não muda. No campo, ↑/↓ somam um dia ao valor; com o
/// calendário aberto, as setas andam o destaque nele (↑ volta uma semana) e o Enter escolhe.
///
/// Com `min` e `max`, a data digitada fora da faixa também fica marcada como erro sem mudar o
/// valor, as setas param nas pontas e o calendário apaga os outros dias.
pub struct DateEdit {
    pub edit: Edit,
    /// A data, em ISO (`2026-10-24`); a tela mostra no formato do idioma. Vazia = nenhuma.
    pub date: String,
    /// A primeira data aceita (ISO). Vazia = sem limite.
    pub min: String,
    /// A última data aceita (ISO). Vazia = sem limite.
    pub max: String,
    /// O erro posto por causa da faixa (para tirar só ele).
    range_mark: String,
    /// Mostra o botão do calendário (o padrão). Desligado, o campo é só de digitar: nem o
    /// clique na ponta nem F4 e Alt+↓ abrem o calendário.
    pub show_button: bool,
    pattern: String,
    popup: Dropdown,
}

impl Default for DateEdit {
    fn default() -> Self {
        let mut edit = Edit::default();
        edit.base.set_width(150.0);
        edit.filter = Some(|c| c.is_ascii_digit() || matches!(c, '/' | '-' | '.'));
        edit.silent = true;
        edit.right_inset = BUTTON - 6.0;
        Self { edit, date: String::new(), min: String::new(), max: String::new(), range_mark: String::new(), show_button: true, pattern: "dd/mm/yyyy".into(), popup: Dropdown::default() }
    }
}

impl DateEdit {
    pub fn new(date: &str) -> Self {
        let mut d = Self { date: date.to_string(), ..Default::default() };
        d.show();
        d
    }

    pub fn selected(&self) -> Option<Day> {
        Day::parse_iso(&self.date)
    }

    fn show(&mut self) {
        self.edit.text = self.selected().map(|d| d.format(&self.pattern)).unwrap_or_default();
    }

    fn after_set(&mut self, name: &str) {
        if name == "show_button" {
            self.edit.right_inset = if self.show_button { BUTTON - 6.0 } else { 0.0 };
        }
        if name == "date" {
            // Valor inválido pelo código não fica gravado (o mesmo que o usuário não consegue).
            self.date = self.selected().map(|d| d.iso()).unwrap_or_default();
            clear_invalid(&mut self.edit, INVALID_DATE, &mut self.range_mark);
            self.show();
        }
        if matches!(name, "min" | "max") {
            for limit in [&mut self.min, &mut self.max] {
                *limit = Day::parse_iso(limit).map(|d| d.iso()).unwrap_or_default();
            }
            if !self.range_mark.is_empty() {
                clear_invalid(&mut self.edit, INVALID_DATE, &mut self.range_mark);
            }
        }
        // O valor gravado pelo código fica, marcado como o digitado.
        if matches!(name, "date" | "min" | "max") && self.selected().is_some_and(|d| !self.limits().contains(d)) {
            let message = self.limits().message(|d| d.format(&self.pattern));
            mark_range(&mut self.edit, message, &mut self.range_mark);
        }
    }

    fn limits(&self) -> Limits<Day> {
        Limits::new(Day::parse_iso(&self.min), Day::parse_iso(&self.max))
    }

    /// A data escolhida pelo usuário: fora da faixa, só fica no campo, marcada.
    fn propose(&mut self, ctx: &mut EventCtx<'_>, day: Day) {
        let limits = self.limits();
        if limits.contains(day) {
            return self.set(ctx, Some(day));
        }
        self.edit.text = day.format(&self.pattern);
        let message = limits.message(|d| d.format(&self.pattern));
        mark_range(&mut self.edit, message, &mut self.range_mark);
        ctx.repaint();
    }

    fn set(&mut self, ctx: &mut EventCtx<'_>, day: Option<Day>) {
        let iso = day.map(|d| d.iso()).unwrap_or_default();
        let changed = iso != self.date;
        self.date = iso;
        clear_invalid(&mut self.edit, INVALID_DATE, &mut self.range_mark);
        self.show();
        if changed {
            ctx.fire("on_change", EventArgs::Text(self.date.clone()));
        }
        ctx.repaint();
    }

    fn commit(&mut self, ctx: &mut EventCtx<'_>) {
        let text = self.edit.text.trim().to_string();
        if text.is_empty() {
            self.set(ctx, None);
        } else {
            match Day::parse(&text, &self.pattern) {
                Some(d) => self.propose(ctx, d),
                None => mark_invalid(&mut self.edit, ctx, INVALID_DATE),
            }
        }
    }

    fn open(&mut self, ctx: &mut EventCtx<'_>) {
        let mut calendar = Calendar::popup_for(ctx.id, &self.date);
        (calendar.min, calendar.max) = (self.min.clone(), self.max.clone());
        self.popup.open(ctx, self.edit.base.bounds(), calendar, CALENDAR_POPUP);
    }

    fn close(&mut self, ctx: &mut EventCtx<'_>) {
        self.popup.close(ctx);
    }
}

impl Component for DateEdit {
    // O `on_change` do valor mudado pelo código leva o mesmo que o do usuário.
    // O `text` (do campo de dentro) só vale ao confirmar: a data é o valor.
    fn change_args(&self, name: &str, _value: &aylis_core::PropValue) -> Option<EventArgs> {
        (name == "date").then(|| EventArgs::Text(self.date.clone()))
    }

    fn class_name(&self) -> &'static str {
        "DateEdit"
    }

    fn inner(&self) -> Option<&dyn Component> {
        Some(&self.edit)
    }

    fn inner_mut(&mut self) -> Option<&mut dyn Component> {
        Some(&mut self.edit)
    }

    properties! {
        date: String as Date => "Data",
        min: String as Date => "Behavior",
        max: String as Date => "Behavior",
        show_button: bool => "Appearance";
        events: on_change: Option<aylis_core::Date>;
        on_set: after_set
    }

    fn resized(&mut self, ctx: &mut EventCtx<'_>) {
        let pattern = ctx.ui.locale().short_date_format;
        if pattern != self.pattern {
            self.pattern = pattern;
            self.show();
        }
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let width = self.edit.base.bounds().width;
        if self.show_button && event.button == PointerButton::Primary && event.position.x >= width - BUTTON {
            if self.popup.is_open() {
                self.close(ctx);
            } else {
                self.commit(ctx);
                self.open(ctx);
            }
            ctx.set_handled();
            return;
        }
        self.edit.pointer_down(ctx, event);
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        match event.key {
            Key::F(4) if self.show_button => {}
            Key::Down if event.modifiers.alt && self.show_button => {}
            Key::F(4) => return self.edit.key_down(ctx, event),
            Key::Down if event.modifiers.alt => return self.edit.key_down(ctx, event),
            Key::Escape if self.popup.is_open() => {
                self.close(ctx);
                ctx.set_handled();
                return;
            }
            Key::Enter => {
                self.commit(ctx);
                self.close(ctx);
                return;
            }
            Key::Up | Key::Down => {
                let base = Day::parse(&self.edit.text, &self.pattern).or(self.selected()).unwrap_or_else(Day::today);
                let up = event.key == Key::Up;
                let next = self.limits().step(base, base.add_days(if up { 1 } else { -1 }), up);
                self.set(ctx, Some(next));
                ctx.set_handled();
                return;
            }
            _ => return self.edit.key_down(ctx, event),
        }
        // F4 / Alt+↓: abre ou fecha o calendário.
        if self.popup.is_open() {
            self.close(ctx);
        } else {
            self.commit(ctx);
            self.open(ctx);
        }
        ctx.set_handled();
    }

    fn focus_exit(&mut self, ctx: &mut EventCtx<'_>) {
        self.commit(ctx);
        self.close(ctx);
        self.edit.focus_exit(ctx);
    }

    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn Any) {
        if let Some(PickedDay(day)) = message.downcast_ref::<PickedDay>() {
            self.set(ctx, Some(*day));
            self.close(ctx);
        }
    }

    fn notification(&mut self, freed: ComponentId) {
        self.popup.freed(freed);
    }

    fn paint_after(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        if !self.show_button {
            return;
        }
        // Ícone de calendário.
        let r = ctx.rect;
        let icon = RectF::new(r.right() - BUTTON + 6.0, r.center().y - 7.0, 16.0, 14.0);
        let color = if self.popup.is_open() { ctx.theme.color("primary") } else { ctx.theme.color("text_muted") };
        let stroke = Stroke::new(color, 1.4);
        canvas.stroke_rect(icon, 2.5, &stroke);
        canvas.draw_line(PointF::new(icon.x, icon.y + 4.5), PointF::new(icon.right(), icon.y + 4.5), &stroke);
        for x in [icon.x + 4.0, icon.right() - 4.0] {
            canvas.draw_line(PointF::new(x, icon.y - 2.0), PointF::new(x, icon.y + 2.0), &stroke);
        }
    }
}

// ---------------------------------------------------------------------------
// TimeEdit

/// Campo de hora: `time` é `14:30` (ou `14:30:15` com `seconds`); digitado sem `:`, `1430` e
/// `143015` também valem. ↑/↓ e a roda (com o foco) somam `increment` minutos. `on_change` traz
/// a hora; Enter com o campo vazio apaga, e o texto que não é hora fica no campo, marcado como
/// erro. O botão do relógio (ou F4, Alt+↓) abre o [`TimePicker`](crate::TimePicker), que troca
/// a hora e o minuto e mantém os segundos.
///
/// Com `min` e `max`, a hora fora da faixa fica marcada como erro sem mudar o valor, e as setas
/// param nas pontas; `min` depois de `max` (`22:00` e `06:00`) é a faixa que passa da meia-noite.
pub struct TimeEdit {
    pub edit: Edit,
    /// A hora, `14:30` (ou `14:30:15` com `seconds`); vazia = nenhuma.
    pub time: String,
    /// A primeira hora aceita (`08:00`). Vazia = sem limite.
    pub min: String,
    /// A última hora aceita (`18:00`). Vazia = sem limite.
    pub max: String,
    /// O erro posto por causa da faixa (para tirar só ele).
    range_mark: String,
    /// Mostra e edita também os segundos (`14:30:15`).
    pub seconds: bool,
    /// Minutos somados pelas setas.
    pub increment: u32,
    popup: Dropdown,
}

impl Default for TimeEdit {
    fn default() -> Self {
        let mut edit = Edit::default();
        edit.base.set_width(110.0);
        edit.filter = Some(|c| c.is_ascii_digit() || c == ':');
        edit.silent = true;
        edit.right_inset = BUTTON - 6.0;
        let mut t = Self { edit, time: String::new(), min: String::new(), max: String::new(), range_mark: String::new(), seconds: false, increment: 1, popup: Dropdown::default() };
        t.show();
        t
    }
}

impl TimeEdit {
    pub fn new(time: &str) -> Self {
        let mut t = Self { time: time.to_string(), ..Default::default() };
        t.after_set("time");
        t
    }

    /// Segundos desde a meia-noite. Sem `:`, `1430` é 14:30 e `143015` é 14:30:15.
    pub fn parse(text: &str) -> Option<u32> {
        let parts: Vec<&str> = text.trim().split(':').collect();
        if parts.is_empty() || parts.len() > 3 || parts[0].is_empty() {
            return None;
        }
        let nums: Vec<u32> = parts.iter().map(|p| if p.is_empty() { Some(0) } else { p.parse().ok() }).collect::<Option<_>>()?;
        let (h, m, s) = (nums[0], nums.get(1).copied().unwrap_or(0), nums.get(2).copied().unwrap_or(0));
        // "1430" vira 14:30; "143015", 14:30:15.
        let (h, m, s) = match parts[0].len() {
            _ if parts.len() > 1 => (h, m, s),
            3 | 4 => (h / 100, h % 100, 0),
            5 | 6 => (h / 10_000, h / 100 % 100, h % 100),
            _ => (h, m, s),
        };
        (h < 24 && m < 60 && s < 60).then_some(h * 3600 + m * 60 + s)
    }

    fn format(&self, secs: u32) -> String {
        let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
        if self.seconds { format!("{h:02}:{m:02}:{s:02}") } else { format!("{h:02}:{m:02}") }
    }

    fn show(&mut self) {
        self.edit.text = Self::parse(&self.time).map(|s| self.format(s)).unwrap_or_default();
    }

    fn after_set(&mut self, _name: &str) {
        // Valor inválido pelo código não fica gravado (o mesmo que o usuário não consegue).
        self.time = Self::parse(&self.time).map(|s| self.format(s)).unwrap_or_default();
        self.min = Self::parse(&self.min).map(|s| self.format(s)).unwrap_or_default();
        self.max = Self::parse(&self.max).map(|s| self.format(s)).unwrap_or_default();
        clear_invalid(&mut self.edit, INVALID_TIME, &mut self.range_mark);
        self.show();
        // O valor gravado pelo código fica, marcado como o digitado.
        if Self::parse(&self.time).is_some_and(|s| !self.limits().contains(s)) {
            let message = self.limits().message(|s| self.format(s));
            mark_range(&mut self.edit, message, &mut self.range_mark);
        }
    }

    fn limits(&self) -> Limits<u32> {
        Limits::of_day(Self::parse(&self.min), Self::parse(&self.max))
    }

    /// A hora escolhida pelo usuário: fora da faixa, só fica no campo, marcada.
    fn propose(&mut self, ctx: &mut EventCtx<'_>, secs: u32) {
        let limits = self.limits();
        if limits.contains(secs) {
            return self.set(ctx, Some(secs));
        }
        self.edit.text = self.format(secs);
        let message = limits.message(|s| self.format(s));
        mark_range(&mut self.edit, message, &mut self.range_mark);
        ctx.repaint();
    }

    fn set(&mut self, ctx: &mut EventCtx<'_>, secs: Option<u32>) {
        let text = secs.map(|s| self.format(s)).unwrap_or_default();
        let changed = text != self.time;
        self.time = text;
        clear_invalid(&mut self.edit, INVALID_TIME, &mut self.range_mark);
        self.show();
        if changed {
            ctx.fire("on_change", EventArgs::Text(self.time.clone()));
        }
        ctx.repaint();
    }

    fn open(&mut self, ctx: &mut EventCtx<'_>) {
        let current = Self::parse(&self.time).map(|s| format!("{:02}:{:02}", s / 3600, s / 60 % 60)).unwrap_or_else(|| "12:00".into());
        let mut picker = crate::TimePicker::new(&current);
        picker.owner = Some(ctx.id);
        picker.base.set_can_focus(false);
        self.popup.open(ctx, self.edit.base.bounds(), picker, SizeF::new(280.0, 340.0));
    }

    fn close(&mut self, ctx: &mut EventCtx<'_>) {
        self.popup.close(ctx);
    }

    /// Confirma o texto digitado: vazio apaga; o que não é hora fica no campo, marcado.
    fn commit(&mut self, ctx: &mut EventCtx<'_>) {
        let text = self.edit.text.trim().to_string();
        if text.is_empty() {
            return self.set(ctx, None);
        }
        match Self::parse(&text) {
            Some(secs) => self.propose(ctx, secs),
            None => mark_invalid(&mut self.edit, ctx, INVALID_TIME),
        }
    }

    fn step(&mut self, ctx: &mut EventCtx<'_>, minutes: i64) {
        let current = Self::parse(&self.edit.text).or(Self::parse(&self.time)).unwrap_or(0) as i64;
        let next = (current + minutes * 60).rem_euclid(86_400) as u32;
        let next = self.limits().step(current as u32, next, minutes > 0);
        self.set(ctx, Some(next));
    }
}

impl Component for TimeEdit {
    // O `on_change` do valor mudado pelo código leva o mesmo que o do usuário.
    // O `text` (do campo de dentro) só vale ao confirmar: a hora é o valor.
    fn change_args(&self, name: &str, _value: &aylis_core::PropValue) -> Option<EventArgs> {
        (name == "time").then(|| EventArgs::Text(self.time.clone()))
    }

    fn class_name(&self) -> &'static str {
        "TimeEdit"
    }

    fn inner(&self) -> Option<&dyn Component> {
        Some(&self.edit)
    }

    fn inner_mut(&mut self) -> Option<&mut dyn Component> {
        Some(&mut self.edit)
    }

    properties! {
        time: String as Time => "Data",
        min: String as Time => "Behavior",
        max: String as Time => "Behavior",
        seconds: bool => "Appearance",
        increment: u32 => "Behavior";
        events: on_change: Option<aylis_core::Time>;
        on_set: after_set
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let width = self.edit.base.bounds().width;
        if event.button == PointerButton::Primary && event.position.x >= width - BUTTON {
            if self.popup.is_open() { self.close(ctx) } else { self.open(ctx) }
            ctx.set_handled();
            return;
        }
        self.edit.pointer_down(ctx, event);
    }

    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn Any) {
        if let Some(crate::clock::PickedTime(secs, done)) = message.downcast_ref::<crate::clock::PickedTime>() {
            // O relógio escolhe hora e minuto: os segundos que o campo já tinha ficam.
            let kept = if self.seconds { Self::parse(&self.time).map_or(0, |s| s % 60) } else { 0 };
            self.propose(ctx, *secs - *secs % 60 + kept);
            if *done {
                self.close(ctx);
            }
        }
    }

    fn notification(&mut self, freed: ComponentId) {
        self.popup.freed(freed);
    }

    fn paint_after(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let color = if self.popup.is_open() { ctx.theme.color("primary") } else { ctx.theme.color("text_muted") };
        ctx.draw_icon(canvas, "clock", RectF::new(r.right() - BUTTON + 5.0, r.center().y - 8.0, 16.0, 16.0), color);
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        match event.key {
            Key::F(4) => {
                if self.popup.is_open() { self.close(ctx) } else { self.open(ctx) }
            }
            Key::Down if event.modifiers.alt => self.open(ctx),
            Key::Escape if self.popup.is_open() => self.close(ctx),
            Key::Up => self.step(ctx, self.increment.max(1) as i64),
            Key::Down => self.step(ctx, -(self.increment.max(1) as i64)),
            Key::PageUp => self.step(ctx, 60),
            Key::PageDown => self.step(ctx, -60),
            Key::Enter => {
                self.commit(ctx);
                self.close(ctx);
                return;
            }
            _ => return self.edit.key_down(ctx, event),
        }
        ctx.set_handled();
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        if event.touch || !self.edit.base.state().focused {
            return;
        }
        let step = self.increment.max(1) as i64;
        self.step(ctx, if event.delta.y > 0.0 { step } else { -step });
        ctx.set_handled();
    }

    fn focus_exit(&mut self, ctx: &mut EventCtx<'_>) {
        self.commit(ctx);
        self.close(ctx);
        self.edit.focus_exit(ctx);
    }
}

// ---------------------------------------------------------------------------
// DateTimeEdit

/// Campo de dia e hora juntos: `date_time` é
/// `2026-11-12T14:30` (ISO, sem fuso), e a tela mostra no formato do idioma
/// (`12/11/2026 14:30`). O botão (ou F4, Alt+↓) abre o calendário, que troca o dia e mantém a
/// hora; ↑/↓ somam um dia com o cursor na data e `increment` minutos com o cursor na hora.
/// `on_change` traz o valor ISO. O relatório do Tabernáculo, C30.
///
/// Com `time_in_popup`, o calendário ganha embaixo a hora e o minuto (as setas, a roda, ou o Tab
/// e ↑/↓): o clique num dia não fecha mais, e o OK ou o Enter fecham. Com `min` e `max`, o valor
/// fora da faixa fica marcado como erro sem mudar o anterior.
pub struct DateTimeEdit {
    pub edit: Edit,
    /// O dia e a hora, em ISO sem fuso (`2026-11-12T14:30`); vazio = nenhum.
    pub date_time: String,
    /// O primeiro dia e hora aceitos (ISO). Vazio = sem limite.
    pub min: String,
    /// O último dia e hora aceitos (ISO). Vazio = sem limite.
    pub max: String,
    /// O calendário mostra também a hora e o minuto. Desligado (o padrão), troca só o dia.
    pub time_in_popup: bool,
    /// O erro posto por causa da faixa (para tirar só ele).
    range_mark: String,
    /// Minutos somados pelas setas na parte da hora.
    pub increment: u32,
    /// Mostra o botão do calendário (o padrão). Desligado, o campo é só de digitar: nem o
    /// clique na ponta nem F4 e Alt+↓ abrem o calendário.
    pub show_button: bool,
    pattern: String,
    popup: Dropdown,
}

impl Default for DateTimeEdit {
    fn default() -> Self {
        let mut edit = Edit::default();
        edit.base.set_width(190.0);
        edit.filter = Some(|c| c.is_ascii_digit() || matches!(c, '/' | '-' | '.' | ':' | ' '));
        edit.silent = true;
        edit.right_inset = BUTTON - 6.0;
        Self {
            edit,
            date_time: String::new(),
            min: String::new(),
            max: String::new(),
            time_in_popup: false,
            range_mark: String::new(),
            increment: 1,
            show_button: true,
            pattern: "dd/mm/yyyy".into(),
            popup: Dropdown::default(),
        }
    }
}

impl DateTimeEdit {
    pub fn new(date_time: &str) -> Self {
        let mut d = Self::default();
        d.date_time = Self::normalize(date_time).unwrap_or_default();
        d.show();
        d
    }

    /// O dia e os minutos desde a meia-noite de um valor ISO (`2026-11-12T14:30` ou com espaço).
    pub fn parse_iso(text: &str) -> Option<(Day, u32)> {
        let text = text.trim();
        let (date, time) = text.split_once(['T', ' ']).unwrap_or((text, "00:00"));
        Some((Day::parse_iso(date)?, TimeEdit::parse(time)? / 60))
    }

    fn iso(day: Day, minutes: u32) -> String {
        format!("{}T{:02}:{:02}", day.iso(), minutes / 60, minutes % 60)
    }

    fn normalize(text: &str) -> Option<String> {
        Self::parse_iso(text).map(|(d, m)| Self::iso(d, m))
    }

    /// O dia e a hora escolhidos.
    pub fn selected(&self) -> Option<(Day, u32)> {
        Self::parse_iso(&self.date_time)
    }

    /// O valor como a tela mostra (`12/11/2026 14:30`).
    fn display(&self, (day, minutes): (Day, u32)) -> String {
        format!("{} {:02}:{:02}", day.format(&self.pattern), minutes / 60, minutes % 60)
    }

    fn show(&mut self) {
        self.edit.text = self.selected().map(|v| self.display(v)).unwrap_or_default();
    }

    fn limits(&self) -> Limits<(Day, u32)> {
        Limits::new(Self::parse_iso(&self.min), Self::parse_iso(&self.max))
    }

    /// O valor escolhido pelo usuário: fora da faixa, só fica no campo, marcado.
    fn propose(&mut self, ctx: &mut EventCtx<'_>, value: (Day, u32)) {
        let limits = self.limits();
        if limits.contains(value) {
            return self.set(ctx, Some(value));
        }
        self.edit.text = self.display(value);
        let message = limits.message(|v| self.display(v));
        mark_range(&mut self.edit, message, &mut self.range_mark);
        ctx.repaint();
    }

    fn after_set(&mut self, name: &str) {
        if name == "show_button" {
            self.edit.right_inset = if self.show_button { BUTTON - 6.0 } else { 0.0 };
        }
        if name == "date_time" {
            // Valor inválido pelo código não fica gravado (o mesmo que o usuário não consegue).
            self.date_time = Self::normalize(&self.date_time).unwrap_or_default();
            clear_invalid(&mut self.edit, INVALID_DATE, &mut self.range_mark);
            self.show();
        }
        if matches!(name, "min" | "max") {
            for limit in [&mut self.min, &mut self.max] {
                *limit = Self::normalize(limit).unwrap_or_default();
            }
            if !self.range_mark.is_empty() {
                clear_invalid(&mut self.edit, INVALID_DATE, &mut self.range_mark);
            }
        }
        // O valor gravado pelo código fica, marcado como o digitado.
        if matches!(name, "date_time" | "min" | "max") && self.selected().is_some_and(|v| !self.limits().contains(v)) {
            let message = self.limits().message(|v| self.display(v));
            mark_range(&mut self.edit, message, &mut self.range_mark);
        }
    }

    fn set(&mut self, ctx: &mut EventCtx<'_>, value: Option<(Day, u32)>) {
        let iso = value.map(|(d, m)| Self::iso(d, m)).unwrap_or_default();
        let changed = iso != self.date_time;
        self.date_time = iso;
        clear_invalid(&mut self.edit, INVALID_DATE, &mut self.range_mark);
        self.show();
        if changed {
            ctx.fire("on_change", EventArgs::Text(self.date_time.clone()));
        }
        ctx.repaint();
    }

    /// O texto digitado: o dia no formato do idioma e a hora depois de um espaço (sem hora,
    /// fica a que já estava, ou meia-noite).
    fn commit(&mut self, ctx: &mut EventCtx<'_>) {
        let text = self.edit.text.trim().to_string();
        if text.is_empty() {
            return self.set(ctx, None);
        }
        let (date, time) = text.split_once(' ').unwrap_or((&text, ""));
        let minutes = if time.trim().is_empty() { self.selected().map_or(Some(0), |(_, m)| Some(m)) } else { TimeEdit::parse(time).map(|s| s / 60) };
        match (Day::parse(date, &self.pattern), minutes) {
            (Some(d), Some(m)) => self.propose(ctx, (d, m)),
            _ => mark_invalid(&mut self.edit, ctx, INVALID_DATE),
        }
    }

    fn open(&mut self, ctx: &mut EventCtx<'_>) {
        let day = self.selected().map(|(d, _)| d.iso()).unwrap_or_default();
        let mut calendar = Calendar::popup_for(ctx.id, &day);
        let limits = self.limits();
        calendar.min = limits.min.map(|(d, _)| d.iso()).unwrap_or_default();
        calendar.max = limits.max.map(|(d, _)| d.iso()).unwrap_or_default();
        let mut size = CALENDAR_POPUP;
        if self.time_in_popup {
            let minutes = self.selected().map_or(12 * 60, |(_, m)| m);
            calendar.clock = Some(ClockRow { minutes, step: self.increment.clamp(1, 59), part: ClockPart::Days });
            size.height += CLOCK_ROW;
        }
        self.popup.open(ctx, self.edit.base.bounds(), calendar, size);
    }

    fn close(&mut self, ctx: &mut EventCtx<'_>) {
        self.popup.close(ctx);
    }

    fn toggle(&mut self, ctx: &mut EventCtx<'_>) {
        if self.popup.is_open() {
            self.close(ctx);
        } else {
            self.commit(ctx);
            self.open(ctx);
        }
    }
}

impl Component for DateTimeEdit {
    // O `text` (do campo de dentro) só vale ao confirmar: o dia e a hora são o valor.
    fn change_args(&self, name: &str, _value: &aylis_core::PropValue) -> Option<EventArgs> {
        (name == "date_time").then(|| EventArgs::Text(self.date_time.clone()))
    }

    fn class_name(&self) -> &'static str {
        "DateTimeEdit"
    }

    fn inner(&self) -> Option<&dyn Component> {
        Some(&self.edit)
    }

    fn inner_mut(&mut self) -> Option<&mut dyn Component> {
        Some(&mut self.edit)
    }

    properties! {
        date_time: String as DateTime => "Data",
        min: String as DateTime => "Behavior",
        max: String as DateTime => "Behavior",
        increment: u32 => "Behavior",
        time_in_popup: bool => "Behavior",
        show_button: bool => "Appearance";
        events: on_change: Option<aylis_core::DateTime>;
        on_set: after_set
    }

    fn resized(&mut self, ctx: &mut EventCtx<'_>) {
        let pattern = ctx.ui.locale().short_date_format;
        if pattern != self.pattern {
            self.pattern = pattern;
            self.show();
        }
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let width = self.edit.base.bounds().width;
        if self.show_button && event.button == PointerButton::Primary && event.position.x >= width - BUTTON {
            self.toggle(ctx);
            ctx.set_handled();
            return;
        }
        self.edit.pointer_down(ctx, event);
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        match event.key {
            Key::F(4) if self.show_button => self.toggle(ctx),
            Key::Down if event.modifiers.alt && self.show_button => self.toggle(ctx),
            Key::F(4) => return self.edit.key_down(ctx, event),
            Key::Down if event.modifiers.alt => return self.edit.key_down(ctx, event),
            Key::Escape if self.popup.is_open() => self.close(ctx),
            Key::Enter => {
                self.commit(ctx);
                self.close(ctx);
                return;
            }
            Key::Up | Key::Down => {
                self.commit(ctx);
                let (day, minutes) = self.selected().unwrap_or_else(|| (Day::today(), 12 * 60));
                let sign: i64 = if event.key == Key::Up { 1 } else { -1 };
                // O cursor depois do espaço: a hora; antes, o dia.
                let in_time = self.edit.text.find(' ').is_some_and(|space| self.edit.caret() > space);
                let next = if in_time {
                    let total = minutes as i64 + sign * self.increment.max(1) as i64;
                    (day.add_days(total.div_euclid(24 * 60)), total.rem_euclid(24 * 60) as u32)
                } else {
                    (day.add_days(sign), minutes)
                };
                let next = self.limits().step((day, minutes), next, sign > 0);
                let caret = self.edit.caret();
                self.set(ctx, Some(next));
                self.edit.select(caret, caret);
            }
            _ => return self.edit.key_down(ctx, event),
        }
        ctx.set_handled();
    }

    fn focus_exit(&mut self, ctx: &mut EventCtx<'_>) {
        self.commit(ctx);
        self.close(ctx);
        self.edit.focus_exit(ctx);
    }

    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn Any) {
        if let Some(PickedDay(day)) = message.downcast_ref::<PickedDay>() {
            let minutes = self.selected().map_or(0, |(_, m)| m);
            self.propose(ctx, (*day, minutes));
            self.close(ctx);
        }
        if let Some(PickedDayTime(day, minutes, done)) = message.downcast_ref::<PickedDayTime>() {
            self.propose(ctx, (*day, *minutes));
            if *done {
                self.close(ctx);
            }
        }
    }

    fn notification(&mut self, freed: ComponentId) {
        self.popup.freed(freed);
    }

    fn paint_after(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        if !self.show_button {
            return;
        }
        // O mesmo ícone de calendário do DateEdit.
        let r = ctx.rect;
        let icon = RectF::new(r.right() - BUTTON + 6.0, r.center().y - 7.0, 16.0, 14.0);
        let color = if self.popup.is_open() { ctx.theme.color("primary") } else { ctx.theme.color("text_muted") };
        let stroke = Stroke::new(color, 1.4);
        canvas.stroke_rect(icon, 2.5, &stroke);
        canvas.draw_line(PointF::new(icon.x, icon.y + 4.5), PointF::new(icon.right(), icon.y + 4.5), &stroke);
        for x in [icon.x + 4.0, icon.right() - 4.0] {
            canvas.draw_line(PointF::new(x, icon.y - 2.0), PointF::new(x, icon.y + 2.0), &stroke);
        }
    }
}
