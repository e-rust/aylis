//! Chart: gráfico como o do Chart.js. Linhas (retas, em degraus
//! ou suavizadas), barras (de pé ou deitadas), área, dispersão, bolhas, pizza, rosca, área
//! polar, radar, empilhados e o misto (cada série com o seu tipo); e os de BI: cascata,
//! funil, treemap, mapa de calor, sparkline, Sankey e waffle (em [`more`]).
//!
//! Escalas: dois eixos Y (a série vai para a direita), logarítmica, de tempo (rótulos com
//! datas), mínimo e máximo à mão, eixo invertido. Interação: clicar na legenda esconde ou
//! mostra a série, dica com o valor em todos os tipos, `on_click` com a série e o ponto,
//! animação ao trocar os dados, zoom (roda) e arrasto. Os eixos e as séries ficam em
//! [`cartesian`].

mod cartesian;

pub use cartesian::parse_time;
mod more;
mod pixels;

use std::cell::{Cell, RefCell};

use aylis_core::{
    Brush, Canvas, Color, Component, ComponentId, ControlBase, CursorShape, EventArgs, EventCtx, FontWeight, Key, KeyEvent, PaintCtx, Path, PointF,
    PointerEvent, PropEnum, PropValue, RectF, Stroke, TextAlign, TextStyle, WheelEvent, properties,
};

use crate::leaf_control;
use crate::sync::{ChartSync, SyncChanged, SyncKind, XKind};

/// Onde fica a legenda.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LegendPosition {
    #[default]
    TopRight,
    TopLeft,
    Top,
    Bottom,
}

impl PropEnum for LegendPosition {
    const NAMES: &'static [&'static str] = &["top_right", "top_left", "top", "bottom"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::TopRight, Self::TopLeft, Self::Top, Self::Bottom].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Onde fica o título.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TitleAlign {
    #[default]
    Left,
    Center,
    Right,
}

impl PropEnum for TitleAlign {
    const NAMES: &'static [&'static str] = &["left", "center", "right"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Left, Self::Center, Self::Right].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os números dos eixos e das dicas: `short` (60k, 1.2M), `full` (60.000, com o separador do
/// idioma) ou `percent` (60%).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ValueFormat {
    #[default]
    Short,
    Full,
    Percent,
}

impl PropEnum for ValueFormat {
    const NAMES: &'static [&'static str] = &["short", "full", "percent"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Short, Self::Full, Self::Percent].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
    /// Vazio é o `short` (o padrão de antes, quando era texto).
    fn from_name(name: &str) -> Option<Self> {
        if name.trim().is_empty() {
            return Some(Self::Short);
        }
        Self::NAMES.iter().position(|n| n.eq_ignore_ascii_case(name.trim())).and_then(Self::from_index)
    }
}

/// Tipo do gráfico.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChartKind {
    #[default]
    Line,
    Bar,
    Area,
    Pie,
    /// Pizza com furo, o total no meio.
    Donut,
    /// Linha pequena sem eixos nem legenda (o `v-sparkline`): a tendência num cantinho.
    Sparkline,
    /// Mapa de calor: uma linha por série, uma coluna por rótulo, a cor pelo valor.
    Heatmap,
    /// Dispersão: pontos X e Y (`x:y` nos valores; sem eles, a 1ª série é o X).
    Scatter,
    /// Barras com as séries empilhadas.
    StackedBar,
    /// Cascata: variações acumuladas até o total.
    Waterfall,
    /// Funil: etapas decrescentes com a conversão.
    Funnel,
    /// Retângulos de área proporcional ao valor.
    Treemap,
    /// Teia: um eixo por rótulo, um polígono por série.
    Radar,
    /// Barras deitadas: os rótulos no eixo vertical.
    HorizontalBar,
    /// Bolhas: X, Y e o raio (`x:y:r` nos valores).
    Bubble,
    /// Área polar: fatias iguais, o raio pelo valor.
    PolarArea,
    /// Linhas empilhadas (cada uma soma às de baixo).
    StackedLine,
    /// Áreas empilhadas.
    StackedArea,
    /// Misto: cada série com o seu tipo (barras e linha juntas, por exemplo).
    Mixed,
    /// Fluxos entre nós (Sankey): cada rótulo é um fluxo `origem>destino`, a 1ª série o valor;
    /// a largura da faixa é o valor.
    Sankey,
    /// Grade de 10x10 quadrados, cada um 1% do total, uma cor por rótulo (a 1ª série).
    Waffle,
}

impl ChartKind {
    /// Pizza, rosca ou área polar (sem eixos).
    pub fn is_round(self) -> bool {
        matches!(self, ChartKind::Pie | ChartKind::Donut | ChartKind::PolarArea)
    }

    /// A legenda mostra os rótulos (uma cor por item), não as séries.
    fn legend_by_label(self) -> bool {
        matches!(self, ChartKind::Pie | ChartKind::Donut | ChartKind::PolarArea | ChartKind::Funnel | ChartKind::Treemap | ChartKind::Waffle)
    }

    /// Com eixos X e Y (o resto do [`cartesian`]).
    fn is_cartesian(self) -> bool {
        matches!(
            self,
            ChartKind::Line
                | ChartKind::Bar
                | ChartKind::Area
                | ChartKind::Scatter
                | ChartKind::Bubble
                | ChartKind::StackedBar
                | ChartKind::StackedLine
                | ChartKind::StackedArea
                | ChartKind::HorizontalBar
                | ChartKind::Mixed
        )
    }
}

impl PropEnum for ChartKind {
    const NAMES: &'static [&'static str] = &[
        "line",
        "bar",
        "area",
        "pie",
        "donut",
        "sparkline",
        "heatmap",
        "scatter",
        "stacked_bar",
        "waterfall",
        "funnel",
        "treemap",
        "radar",
        "horizontal_bar",
        "bubble",
        "polar_area",
        "stacked_line",
        "stacked_area",
        "mixed",
        "sankey",
        "waffle",
    ];
    fn from_index(index: usize) -> Option<Self> {
        [
            Self::Line,
            Self::Bar,
            Self::Area,
            Self::Pie,
            Self::Donut,
            Self::Sparkline,
            Self::Heatmap,
            Self::Scatter,
            Self::StackedBar,
            Self::Waterfall,
            Self::Funnel,
            Self::Treemap,
            Self::Radar,
            Self::HorizontalBar,
            Self::Bubble,
            Self::PolarArea,
            Self::StackedLine,
            Self::StackedArea,
            Self::Mixed,
            Self::Sankey,
            Self::Waffle,
        ]
        .get(index)
        .copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// O tipo de uma série no gráfico misto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeriesKind {
    Line,
    Bar,
    Area,
    Scatter,
}

impl PropEnum for SeriesKind {
    const NAMES: &'static [&'static str] = &["line", "bar", "area", "scatter"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Line, Self::Bar, Self::Area, Self::Scatter].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

impl SeriesKind {
    fn parse(text: &str) -> Option<SeriesKind> {
        Self::from_name(text.trim())
    }
}

/// O desenho dos pontos de uma série.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PointStyle {
    #[default]
    Circle,
    Square,
    Triangle,
    Diamond,
    Cross,
    /// Sem pontos (só a linha).
    None,
}

impl PropEnum for PointStyle {
    const NAMES: &'static [&'static str] = &["circle", "square", "triangle", "diamond", "cross", "none"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Circle, Self::Square, Self::Triangle, Self::Diamond, Self::Cross, Self::None].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

impl PointStyle {
    /// Os nomes do Aylis e os do Chart.js (`rect`, `rectRot`, `crossRot`, `false`).
    fn parse(text: &str) -> Option<PointStyle> {
        Some(match text {
            "rect" => PointStyle::Square,
            "rectRot" => PointStyle::Diamond,
            "crossRot" => PointStyle::Cross,
            "false" => PointStyle::None,
            other => return Self::from_name(other.trim()),
        })
    }
}

/// Até onde a área vai, no registro da série (`fill`; com `series`, o índice em
/// `fill_series`).
const FILL_NAMES: &[&str] = &["none", "origin", "start", "end", "series"];

/// O registro de uma série do `Chart` (o `series`, em JSON). Os campos ausentes são o padrão:
/// a cor da paleta, o eixo da esquerda, a espessura 2,5, a linha contínua, o ponto redondo.
pub const CHART_SERIES: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "ChartSeries",
    fields: &[
        ("name", aylis_core::PropKind::String),
        ("values", aylis_core::PropKind::NumberList),
        ("x", aylis_core::PropKind::NumberList),
        ("radius", aylis_core::PropKind::NumberList),
        ("kind", aylis_core::PropKind::Enum(<SeriesKind as PropEnum>::NAMES)),
        ("right_axis", aylis_core::PropKind::Bool),
        ("color", aylis_core::PropKind::Color),
        ("width", aylis_core::PropKind::Float),
        ("dash", aylis_core::PropKind::NumberList),
        ("point", aylis_core::PropKind::Enum(<PointStyle as PropEnum>::NAMES)),
        ("fill", aylis_core::PropKind::Enum(FILL_NAMES)),
        ("fill_series", aylis_core::PropKind::Int),
        ("hidden", aylis_core::PropKind::Bool),
    ],
};

/// Uma série como vem no JSON do `series` ([`CHART_SERIES`]).
#[derive(Default, serde::Deserialize)]
#[serde(default)]
struct SeriesRecord {
    name: String,
    #[serde(deserialize_with = "numbers_or_missing")]
    values: Vec<f64>,
    #[serde(deserialize_with = "numbers_or_missing")]
    x: Vec<f64>,
    radius: Vec<f64>,
    kind: String,
    right_axis: bool,
    color: String,
    width: f64,
    dash: Vec<f64>,
    point: String,
    fill: String,
    fill_series: i64,
    hidden: bool,
}

/// Uma lista de números em que o `null` é o valor que falta ([`Series::MISSING`]).
fn numbers_or_missing<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<f64>, D::Error> {
    let list: Vec<Option<f64>> = serde::Deserialize::deserialize(d)?;
    Ok(list.into_iter().map(|v| v.unwrap_or(Series::MISSING)).collect())
}

impl SeriesRecord {
    fn into_series(self) -> Series {
        let color = self.color.trim();
        Series {
            name: self.name,
            values: self.values,
            x: self.x,
            radius: self.radius,
            kind: SeriesKind::parse(&self.kind),
            right_axis: self.right_axis,
            color: Color::from_hex(color),
            color_name: if color.starts_with('#') { String::new() } else { color.to_string() },
            width: (self.width > 0.0).then_some(self.width as f32),
            dash: self.dash.iter().map(|d| *d as f32).collect(),
            point: PointStyle::parse(&self.point).unwrap_or_default(),
            fill: match self.fill.trim() {
                "origin" => SeriesFill::Origin,
                "start" => SeriesFill::Start,
                "end" => SeriesFill::End,
                "series" => SeriesFill::Series(self.fill_series.max(0) as usize),
                _ => SeriesFill::None,
            },
            hidden: self.hidden,
        }
    }
}

/// Até onde a área de uma série é pintada (o `fill` do Chart.js).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SeriesFill {
    /// Só a linha (nas áreas, vale `Origin`).
    #[default]
    None,
    /// Até o zero.
    Origin,
    /// Até o fundo do eixo.
    Start,
    /// Até o topo do eixo.
    End,
    /// Até outra série (pelo índice).
    Series(usize),
}

impl SeriesFill {
    /// `origin`, `start`, `end`, um índice (`0`) ou relativo (`-1`, `+1`) à série `own`.
    fn parse(text: &str, own: usize) -> Option<SeriesFill> {
        Some(match text {
            "" | "false" | "none" => SeriesFill::None,
            "origin" | "true" => SeriesFill::Origin,
            "start" => SeriesFill::Start,
            "end" => SeriesFill::End,
            t if t.starts_with('+') || t.starts_with('-') => SeriesFill::Series(own.checked_add_signed(t.parse::<isize>().ok()?)?),
            t => SeriesFill::Series(t.parse().ok()?),
        })
    }

    fn text(self) -> String {
        match self {
            SeriesFill::None => String::new(),
            SeriesFill::Origin => "origin".into(),
            SeriesFill::Start => "start".into(),
            SeriesFill::End => "end".into(),
            SeriesFill::Series(i) => i.to_string(),
        }
    }
}

/// Uma série de valores, com a aparência dela.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Series {
    pub name: String,
    /// Os valores, um por rótulo. O que falta é o [`Series::MISSING`] (no JSON, `null`): a linha e
    /// a área param nele e recomeçam no próximo (veja o `span_gaps`), e a escala, a dica e o
    /// `on_hover` o ignoram.
    pub values: Vec<f64>,
    /// Cor fixa; `None` usa a paleta (ou `color_name`).
    pub color: Option<Color>,
    /// A cor pelo nome do tema ou da paleta do projeto (`success`, `primary/60`), resolvida
    /// na pintura; vale quando `color` é `None`.
    pub color_name: String,
    /// No gráfico misto, o tipo desta série (`None`: linha).
    pub kind: Option<SeriesKind>,
    /// No eixo Y da direita.
    pub right_axis: bool,
    /// Espessura da linha (`None`: 2,5).
    pub width: Option<f32>,
    /// Tracejado da linha (traço, espaço...); vazio = contínua.
    pub dash: Vec<f32>,
    pub point: PointStyle,
    pub fill: SeriesFill,
    /// Escondida (clique na legenda).
    pub hidden: bool,
    /// Dispersão e bolhas: o X de cada ponto.
    pub x: Vec<f64>,
    /// Bolhas: o raio de cada ponto, em pixels.
    pub radius: Vec<f64>,
}

impl Series {
    /// O valor que falta (o mês sem medição): não é zero, e o gráfico deixa o lugar vazio.
    pub const MISSING: f64 = f64::NAN;

    /// O valor no índice `i`; `None` no que falta.
    pub fn value(&self, i: usize) -> Option<f64> {
        self.values.get(i).copied().filter(|v| v.is_finite())
    }

    pub fn new(name: impl Into<String>, values: Vec<f64>) -> Self {
        Self { name: name.into(), values, ..Default::default() }
    }

    /// Pontos X e Y (dispersão).
    pub fn points(name: impl Into<String>, points: &[(f64, f64)]) -> Self {
        Self { name: name.into(), x: points.iter().map(|p| p.0).collect(), values: points.iter().map(|p| p.1).collect(), ..Default::default() }
    }

    /// Bolhas: X, Y e o raio.
    pub fn bubbles(name: impl Into<String>, bubbles: &[(f64, f64, f64)]) -> Self {
        Self {
            name: name.into(),
            x: bubbles.iter().map(|b| b.0).collect(),
            values: bubbles.iter().map(|b| b.1).collect(),
            radius: bubbles.iter().map(|b| b.2).collect(),
            ..Default::default()
        }
    }

    pub fn with_kind(mut self, kind: SeriesKind) -> Self {
        self.kind = Some(kind);
        self
    }

    pub fn with_color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn on_right_axis(mut self) -> Self {
        self.right_axis = true;
        self
    }

    pub fn with_dash(mut self, dash: Vec<f32>) -> Self {
        self.dash = dash;
        self
    }

    pub fn with_point(mut self, point: PointStyle) -> Self {
        self.point = point;
        self
    }

    pub fn with_fill(mut self, fill: SeriesFill) -> Self {
        self.fill = fill;
        self
    }

    pub fn with_width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// A série no JSON do `series` ([`CHART_SERIES`]), só com o que não é o padrão.
    fn to_record(&self) -> serde_json::Value {
        use serde_json::{Value, json};
        let mut o = serde_json::Map::new();
        o.insert("name".into(), json!(self.name));
        o.insert("values".into(), json!(self.values));
        if !self.x.is_empty() {
            o.insert("x".into(), json!(self.x));
        }
        if !self.radius.is_empty() {
            o.insert("radius".into(), json!(self.radius));
        }
        if let Some(k) = self.kind {
            o.insert("kind".into(), json!(k.name()));
        }
        if self.right_axis {
            o.insert("right_axis".into(), Value::Bool(true));
        }
        match self.color {
            Some(c) => {
                o.insert("color".into(), json!(c.to_hex()));
            }
            None if !self.color_name.is_empty() => {
                o.insert("color".into(), json!(self.color_name));
            }
            None => {}
        }
        if let Some(w) = self.width {
            o.insert("width".into(), json!(w));
        }
        if !self.dash.is_empty() {
            o.insert("dash".into(), json!(self.dash));
        }
        if self.point != PointStyle::Circle {
            o.insert("point".into(), json!(self.point.name()));
        }
        match self.fill {
            SeriesFill::None => {}
            SeriesFill::Series(i) => {
                o.insert("fill".into(), json!("series"));
                o.insert("fill_series".into(), json!(i));
            }
            other => {
                o.insert("fill".into(), json!(other.text()));
            }
        }
        if self.hidden {
            o.insert("hidden".into(), Value::Bool(true));
        }
        Value::Object(o)
    }
}

/// O registro do ponto clicado (o `on_click` do [`Chart`]).
pub const CHART_CLICK: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "ChartClick",
    fields: &[
        ("series", aylis_core::PropKind::Int),
        ("index", aylis_core::PropKind::Int),
        ("series_name", aylis_core::PropKind::String),
        ("label", aylis_core::PropKind::String),
        ("value", aylis_core::PropKind::Float),
    ],
};

/// O que o `on_click` do [`Chart`] leva: a série (a partir de 0) e o índice do ponto, o nome da
/// série, o rótulo do ponto e o valor. Clicar fora de um ponto: `series` e `index` -1. Na coluna
/// de um rótulo (linha, barra, área), a série é a primeira visível.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct ChartClick {
    pub series: i64,
    pub index: i64,
    pub series_name: String,
    pub label: String,
    pub value: f64,
}

crate::records::record_event!(ChartClick, CHART_CLICK);

/// Paleta das séries (a primeira é a cor `primary` do tema).
const PALETTE: [&str; 7] = ["#F59E0B", "#10B981", "#EF4444", "#8B5CF6", "#06B6D4", "#EC4899", "#84CC16"];

/// Duração da animação ao trocar os dados, em segundos.
const ANIMATION: f64 = 0.45;

/// Até quantos pontos por série a troca dos dados anima.
const ANIMATE_UP_TO: usize = 100_000;

/// As datas dos rótulos (em dias) e se estão todas lá e em ordem crescente.
#[derive(Clone)]
pub(crate) struct Times {
    pub(crate) values: std::rc::Rc<Vec<Option<f64>>>,
    pub(crate) ordered: bool,
}

/// Uma área sensível do desenho: o que a dica mostra e o `on_click` informa.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hit {
    pub shape: Shape,
    pub series: usize,
    pub index: usize,
    /// Onde a dica aponta.
    pub at: PointF,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Shape {
    Rect(RectF),
    Circle(PointF, f32),
    /// Fatia: centro, raios de dentro e de fora, ângulo inicial e varredura (radianos).
    Wedge(PointF, f32, f32, f32, f32),
    /// A coluna (ou faixa) inteira de um rótulo: a dica mostra todas as séries nele.
    Column(RectF),
}

impl Hit {
    fn contains(&self, p: PointF) -> bool {
        match self.shape {
            Shape::Rect(r) | Shape::Column(r) => r.contains(p),
            Shape::Circle(c, r) => (p.x - c.x).powi(2) + (p.y - c.y).powi(2) <= (r + 3.0).powi(2),
            Shape::Wedge(c, r0, r1, a0, sweep) => {
                let (dx, dy) = (p.x - c.x, p.y - c.y);
                let d = (dx * dx + dy * dy).sqrt();
                let a = (dy.atan2(dx) - a0).rem_euclid(std::f32::consts::TAU);
                d >= r0 && d <= r1 && a <= sweep
            }
        }
    }

    fn is_column(&self) -> bool {
        matches!(self.shape, Shape::Column(_))
    }
}

/// Gráfico (como o do Chart.js): veja os tipos em [`ChartKind`].
///
/// Pelas propriedades (JSON, Object Inspector): `labels` = `Jan;Fev;Mar` e `series` = a lista
/// de séries ([`CHART_SERIES`]): `[{"name": "Vendas", "values": [10, 20, 30]}, {"name":
/// "Custos", "values": [5, 8, 9], "kind": "line", "right_axis": true, "color": "#EF4444",
/// "dash": [4, 2]}]`; na dispersão, o `x` de cada ponto, e nas bolhas, também o `radius`. Ou
/// `json`, no formato do Chart.js (`{"labels": [...], "datasets": [{"label": ..., "data":
/// [...], "type": "bar", ...}]}`). Pelo código: [`Chart::set_data`].
pub struct Chart {
    pub base: ControlBase,
    /// O tipo do gráfico: barras, linhas, área, pizza, rosca, dispersão...
    pub kind: ChartKind,
    /// O título em cima do gráfico; vazio: sem título.
    pub title: String,
    /// Os rótulos do eixo X, ou das fatias (`["Jan", "Fev", "Mar"]`).
    pub labels: Vec<String>,
    /// As séries, em JSON ([`CHART_SERIES`]): `[{"name": "Custos", "values": [5, 8, 9],
    /// "kind": "line", "right_axis": true, "color": "#EF4444"}]`.
    pub series: String,
    /// Os dados no formato do Chart.js (vazio: `labels` e `series`).
    pub json: String,
    /// Mostra a legenda com o nome de cada série.
    pub legend: bool,
    /// Linhas em degraus.
    pub stepped: bool,
    /// Liga os pontos por cima dos valores que faltam (`null`). Desligado (o padrão), a linha e a
    /// área param no que falta e recomeçam no próximo valor; o ponto sozinho entre dois vazios
    /// aparece como um marcador.
    pub span_gaps: bool,
    /// Linhas suavizadas (0 = retas; até 1), sem passar dos pontos (monotônica).
    pub tension: f32,
    /// Animação ao trocar os dados.
    pub animate: bool,
    /// Roda do mouse aproxima, arrastar anda, duplo clique volta (eixo X).
    pub zoom: bool,
    /// Eixo Y automático; sem ele, de `y_min` a `y_max`.
    pub auto_scale: bool,
    /// O começo do eixo Y quando o `auto_scale` está desligado.
    pub y_min: f64,
    /// O fim do eixo Y quando o `auto_scale` está desligado.
    pub y_max: f64,
    /// Escala logarítmica no eixo Y.
    pub log_scale: bool,
    /// Eixo Y invertido (o menor em cima).
    pub reverse: bool,
    /// Os rótulos são datas (`2026-10-27`, `2026-10-27 14:30`): o eixo X é de tempo.
    pub time_axis: bool,
    /// O último ponto clicado (série e índice; -1 = nenhum).
    pub clicked_series: i64,
    /// O índice do último ponto clicado na série (-1 = nenhum).
    pub clicked_index: i64,
    // As escolhas de aparência; os padrões são o desenho de antes.
    /// Números dos eixos e das dicas: vazio ou `short` (60k, 1.2M), `full` (60.000, com o
    /// separador do idioma) ou `percent` (60%).
    pub value_format: ValueFormat,
    /// Ângulo dos rótulos do eixo X, em graus (45: inclinados, para nomes longos).
    pub label_angle: f32,
    /// Onde fica o título: `left`, `center` ou `right`.
    pub title_align: TitleAlign,
    /// O título em negrito.
    pub title_bold: bool,
    /// Opacidade do preenchimento das áreas (0 a 1).
    pub area_opacity: f32,
    /// Onde fica a legenda: `top_right`, `top_left`, `top` ou `bottom`.
    pub legend_position: LegendPosition,
    /// A dica de cada item da legenda, na ordem deles (as séries ou, nos tipos por rótulo, os
    /// rótulos): o nome por extenso, a fonte do dado. Sem texto, vale a dica do controle.
    pub legend_hints: Vec<String>,
    /// Barras deitadas empilhadas (com o tipo `horizontal_bar`).
    pub stacked: bool,
    /// Escreve o valor de cada barra (no formato do `value_format`): na ponta dela, ou dentro,
    /// nas empilhadas e onde não há lugar depois da ponta. O que não cabe na barra não aparece.
    pub show_values: bool,
    /// As cores, em ordem (`#2563EB;#16A34A`): das séries e, na pizza e na rosca, das fatias (sem
    /// elas, as fatias usam a paleta do gráfico, não a cor das séries).
    pub colors: String,
    /// O texto no meio da rosca: vazio = o total; `-` = nada; ou um texto (`{total}` vira o total).
    pub center_text: String,
    /// Os rótulos das fatias: `percent` (dentro), `outside` (nome e percentual fora, com uma
    /// linha) ou `none`.
    pub slice_labels: String,
    /// O [`ChartSync`] que liga este gráfico a outros pelo eixo X: o mouse aqui move o cursor
    /// de todos, e o zoom e a seleção por faixa mudam a janela de todos.
    pub sync: Option<ComponentId>,
    /// Destaca o ponto (a coluna) deste índice pelo código, com a dica, como o mouse em cima
    /// (-1: nenhum; o mouse no gráfico vale mais).
    pub highlight_index: i64,
    /// A largura da moldura (vazia: a do estilo do tema).
    pub border_width: Option<f32>,
    /// Arrastar no gráfico seleciona uma faixa do eixo X e aproxima nela (com o `sync`, muda a
    /// janela dos ligados); duplo clique volta ao eixo todo, e Shift com o arrasto anda no eixo
    /// aproximado. Sem ele, com o `zoom`, arrastar anda.
    pub select_range: bool,
    data_labels: Vec<String>,
    data: Vec<Series>,
    /// Itens escondidos pela legenda, nos tipos em que ela mostra os rótulos.
    hidden_labels: Vec<usize>,
    hovered: Cell<Option<Hit>>,
    pressed: Cell<Option<Hit>>,
    hits: RefCell<Vec<Hit>>,
    legend_hits: RefCell<Vec<(RectF, usize)>>,
    /// O item da legenda sob o mouse, e a dica do controle enquanto a do item está no lugar.
    legend_hover: Option<usize>,
    own_hint: Option<String>,
    plot: Cell<RectF>,
    /// Zoom: a parte visível do eixo X (de 0 a 1).
    window: Cell<(f64, f64)>,
    drag: Cell<Option<(f32, (f64, f64))>>,
    /// Animação: os valores de antes e quando começou (no primeiro quadro depois da troca).
    anim_from: RefCell<Vec<Vec<f64>>>,
    anim_start: Cell<Option<f64>>,
    painted: Cell<bool>,
    /// O eixo X da última pintura (para traduzir o mouse e a janela em valores do X).
    x_axis: Cell<Option<cartesian::XAxis>>,
    /// O índice destacado sem o mouse: o cursor do `sync` ou o `highlight_index`.
    lit: Cell<Option<usize>>,
    /// A faixa sendo selecionada (`select_range`): o começo e o fim em x.
    selecting: Cell<Option<(f32, f32)>>,
    /// O último índice avisado no `on_hover`.
    hover_index: Cell<Option<usize>>,
    /// Já avisou (em debug) que o eixo X não é do tipo do `sync`.
    warned: Cell<bool>,
    /// A janela que este gráfico mandou ao `sync` (ao voltar, não a refaz pelos valores: no
    /// eixo de categorias, arredondar travaria a roda).
    published_range: RefCell<Option<(String, String)>>,
    /// Sobe a cada troca das séries (a redução guardada das linhas enormes vale até a troca).
    data_version: u64,
    /// As linhas enormes reduzidas por pixel na última pintura ([`cartesian::Reduced`]).
    reduced: RefCell<Vec<cartesian::Reduced>>,
    /// A soma ponto a ponto dos empilhados ([`cartesian::Stacks`]), refeita só quando os dados
    /// ou as séries visíveis mudam.
    stacks: RefCell<Option<std::rc::Rc<cartesian::Stacks>>>,
    /// O que os gráficos sem o eixo de linhas desenham com muito mais valores do que pixels.
    pixels: RefCell<pixels::PixelCache>,
    /// As datas dos rótulos (`time_axis`) lidas uma vez por versão dos dados, e se estão todas
    /// lá e em ordem (a linha no eixo de datas pode ser reduzida por pixel).
    times: RefCell<Option<(u64, Times)>>,
    /// O aperto foi na legenda ou foi cancelado pelo Esc: o clique que vem não é no gráfico.
    skip_click: Cell<bool>,
}

impl Default for Chart {
    fn default() -> Self {
        let mut base = ControlBase::new(420.0, 280.0);
        base.set_cursor(CursorShape::Default);
        // O espaço de dentro de sempre, agora o `padding` do controle.
        base.set_padding(aylis_core::Bounds::new(12.0, 12.0, 12.0, 10.0));
        let mut c = Self {
            base,
            kind: ChartKind::Line,
            title: String::new(),
            labels: aylis_core::texts(["Jan", "Fev", "Mar", "Abr", "Mai", "Jun"]),
            series: r#"[{"name":"Vendas","values":[12,19,15,24,28,33]},{"name":"Custos","values":[8,11,10,14,15,18]}]"#.into(),
            json: String::new(),
            legend: true,
            stepped: false,
            span_gaps: false,
            tension: 0.0,
            animate: true,
            zoom: false,
            auto_scale: true,
            y_min: 0.0,
            y_max: 100.0,
            log_scale: false,
            reverse: false,
            time_axis: false,
            clicked_series: -1,
            clicked_index: -1,
            value_format: ValueFormat::Short,
            show_values: false,
            label_angle: 0.0,
            title_align: TitleAlign::Left,
            title_bold: true,
            area_opacity: 0.22,
            legend_position: LegendPosition::TopRight,
            legend_hints: Vec::new(),
            stacked: false,
            colors: String::new(),
            center_text: String::new(),
            slice_labels: "percent".into(),
            sync: None,
            highlight_index: -1,
            border_width: None,
            select_range: false,
            data_labels: Vec::new(),
            data: Vec::new(),
            hidden_labels: Vec::new(),
            hovered: Cell::new(None),
            pressed: Cell::new(None),
            hits: RefCell::new(Vec::new()),
            legend_hits: RefCell::new(Vec::new()),
            legend_hover: None,
            own_hint: None,
            plot: Cell::new(RectF::default()),
            window: Cell::new((0.0, 1.0)),
            drag: Cell::new(None),
            anim_from: RefCell::new(Vec::new()),
            anim_start: Cell::new(None),
            painted: Cell::new(false),
            x_axis: Cell::new(None),
            lit: Cell::new(None),
            selecting: Cell::new(None),
            hover_index: Cell::new(None),
            warned: Cell::new(false),
            published_range: RefCell::new(None),
            data_version: 0,
            reduced: RefCell::new(Vec::new()),
            stacks: RefCell::new(None),
            pixels: RefCell::default(),
            times: RefCell::new(None),
            skip_click: Cell::new(false),
        };
        // O teclado: as setas andam pelos pontos, Enter clica, + e - aproximam e Esc desiste.
        c.base.set_can_focus(true);
        c.sync("series");
        c
    }
}

impl Chart {
    pub fn new(kind: ChartKind) -> Self {
        Self { kind, ..Default::default() }
    }

    /// Troca rótulos e séries pelo código (com a animação, se ligada).
    pub fn set_data(&mut self, labels: Vec<String>, series: Vec<Series>) {
        self.start_animation();
        self.labels = labels.clone();
        self.series = series_text(&series);
        self.json.clear();
        self.data_labels = labels;
        self.data = series;
        self.data_version += 1;
        self.hidden_labels.clear();
    }

    pub fn data(&self) -> &[Series] {
        &self.data
    }

    pub fn data_labels(&self) -> &[String] {
        &self.data_labels
    }

    /// Esconde ou mostra a série `index` (como clicar na legenda).
    pub fn set_series_visible(&mut self, index: usize, visible: bool) {
        if let Some(s) = self.data.get_mut(index) {
            s.hidden = !visible;
            self.series = series_text(&self.data);
        }
    }

    /// Nos tipos com a legenda por rótulo (pizza, rosca, área polar, funil, treemap): o item
    /// `index` escondido.
    pub fn label_hidden(&self, index: usize) -> bool {
        self.hidden_labels.contains(&index)
    }

    /// Volta o zoom do eixo X ao todo.
    pub fn reset_zoom(&mut self) {
        self.window.set((0.0, 1.0));
    }

    /// A parte visível do eixo X, de 0 a 1.
    pub fn zoom_window(&self) -> (f64, f64) {
        self.window.get()
    }

    fn start_animation(&mut self) {
        // Uma série enorme não anima: interpolar milhões de valores a cada quadro seguraria a
        // tela (e a linha reduzida por pixel já não mostra cada ponto andando).
        let huge = self.data.iter().any(|s| s.values.len() > ANIMATE_UP_TO);
        if self.animate && self.painted.get() && !self.data.is_empty() && !huge {
            *self.anim_from.borrow_mut() = self.data.iter().map(|s| s.values.clone()).collect();
            self.anim_start.set(None);
        }
    }

    fn sync(&mut self, name: &str) {
        match name {
            "labels" | "series" => {
                self.start_animation();
                self.data_labels = self.labels.iter().map(|s| s.trim().to_string()).collect();
                self.data = parse_series(&self.series);
                if self.data.is_empty() && !self.series.trim().is_empty() {
                    aylis_core::stderr_line!("aylis: Chart com `series` que não é uma lista de séries em JSON: nenhuma série");
                }
                self.data_version += 1;
                self.hidden_labels.clear();
            }
            "json" if !self.json.trim().is_empty() => {
                if let Some((labels, series)) = parse_json(&self.json) {
                    self.start_animation();
                    self.data_labels = labels;
                    self.data = series;
                    self.data_version += 1;
                    self.hidden_labels.clear();
                }
            }
            _ => {}
        }
    }

    pub(crate) fn color(&self, ctx: &PaintCtx<'_>, index: usize) -> Color {
        if let Some(s) = self.data.get(index) {
            if let Some(c) = s.color.or_else(|| (!s.color_name.is_empty()).then(|| ctx.theme.resolve_color(&s.color_name)).flatten()) {
                return c;
            }
        }
        self.palette_color(ctx, index)
    }

    /// A cor de uma fatia (ou de um item da legenda pelos rótulos): `colors`, senão a paleta;
    /// nunca a cor da série de mesmo índice (a fatia 2 pegava a cor da série 2).
    pub(crate) fn slice_color(&self, ctx: &PaintCtx<'_>, index: usize) -> Color {
        self.palette_color(ctx, index)
    }

    fn palette_color(&self, ctx: &PaintCtx<'_>, index: usize) -> Color {
        let own: Vec<Color> = self.colors.split([';', ',']).filter_map(|c| Color::from_hex(c.trim())).collect();
        if !own.is_empty() {
            return own[index % own.len()];
        }
        if index == 0 {
            return ctx.theme.color("primary");
        }
        Color::from_hex(PALETTE[(index - 1) % PALETTE.len()]).unwrap_or(Color::BLACK)
    }

    /// As datas dos rótulos, lidas só quando os dados mudam (ler um milhão de datas a cada
    /// quadro levava segundos).
    pub(crate) fn times(&self) -> Times {
        if let Some((version, times)) = &*self.times.borrow() {
            if *version == self.data_version {
                return times.clone();
            }
        }
        let parsed: Vec<Option<f64>> = self.data_labels.iter().map(|l| cartesian::parse_time(l)).collect();
        let ordered = parsed.iter().all(Option::is_some) && parsed.windows(2).all(|w| w[0] <= w[1]);
        let times = Times { values: std::rc::Rc::new(parsed), ordered };
        *self.times.borrow_mut() = Some((self.data_version, times.clone()));
        times
    }

    pub(crate) fn points(&self) -> usize {
        self.data.iter().map(|s| s.values.len()).max().unwrap_or(0).max(self.data_labels.len())
    }

    /// As séries como aparecem neste quadro: no meio da animação, os valores vão dos de
    /// antes aos novos. Fora da animação, as próprias séries (sem copiar: com milhões de
    /// pontos, a cópia a cada quadro custava mais que a pintura).
    fn shown(&self, ctx: &PaintCtx<'_>) -> std::borrow::Cow<'_, [Series]> {
        let from = self.anim_from.borrow();
        if from.is_empty() {
            return std::borrow::Cow::Borrowed(&self.data);
        }
        let start = self.anim_start.get().unwrap_or_else(|| {
            self.anim_start.set(Some(ctx.time));
            ctx.time
        });
        let t = ((ctx.time - start) / ANIMATION).clamp(0.0, 1.0);
        // A série nova é enorme: sem animar (veja o `start_animation`).
        if t >= 1.0 || self.data.iter().any(|s| s.values.len() > ANIMATE_UP_TO) {
            drop(from);
            self.anim_from.borrow_mut().clear();
            return std::borrow::Cow::Borrowed(&self.data);
        }
        ctx.request_frame();
        // Desacelerando no fim (cúbica).
        let e = 1.0 - (1.0 - t).powi(3);
        self.data
            .iter()
            .enumerate()
            .map(|(si, s)| {
                let old = from.get(si);
                let mut s = s.clone();
                for (i, v) in s.values.iter_mut().enumerate() {
                    let a = old.and_then(|o| o.get(i)).copied().filter(|v| v.is_finite()).unwrap_or(0.0);
                    *v = a + (*v - a) * e;
                }
                s
            })
            .collect::<Vec<_>>()
            .into()
    }

    /// O item da legenda no ponto `p` (no último desenho).
    fn legend_at(&self, p: PointF) -> Option<usize> {
        self.legend_hits.borrow().iter().find(|(r, _)| r.contains(p)).map(|(_, i)| *i)
    }

    /// O registro de um item da legenda, para os eventos dela: a série (e o `index` -1) ou, nos
    /// tipos por rótulo, o rótulo da primeira série com o valor dele. `None`: nenhum item.
    fn legend_record(&self, item: Option<usize>) -> ChartClick {
        let Some(i) = item else { return ChartClick { series: -1, index: -1, ..Default::default() } };
        if !self.kind.legend_by_label() {
            return ChartClick { series: i as i64, index: -1, series_name: self.data.get(i).map(|s| s.name.clone()).unwrap_or_default(), ..Default::default() };
        }
        let first = self.data.first();
        ChartClick {
            series: 0,
            index: i as i64,
            series_name: first.map(|s| s.name.clone()).unwrap_or_default(),
            label: self.data_labels.get(i).cloned().unwrap_or_default(),
            value: first.and_then(|s| s.values.get(i)).copied().filter(|v| v.is_finite()).unwrap_or(0.0),
        }
    }

    /// O mouse entrou num item da legenda ou saiu dele: a dica do item no lugar da do controle e o
    /// `on_legend_hover`. `at`: o mouse (`None`: saiu do controle, e a dica já fechou).
    fn hover_legend(&mut self, ctx: &mut EventCtx<'_>, item: Option<usize>, at: Option<PointF>) {
        if item == self.legend_hover {
            return;
        }
        self.legend_hover = item;
        let hint = item.and_then(|i| self.legend_hints.get(i)).filter(|h| !h.is_empty()).cloned();
        let changed = match (hint, self.own_hint.is_some()) {
            (Some(hint), saved) => {
                if !saved {
                    self.own_hint = Some(self.base.hint().to_string());
                }
                self.base.set_hint(hint);
                true
            }
            (None, true) => {
                self.base.set_hint(self.own_hint.take().unwrap_or_default());
                true
            }
            (None, false) => false,
        };
        if let Some(at) = at.filter(|_| changed) {
            let shown = !self.base.hint().is_empty();
            ctx.ui.restart_hint(ctx.id, shown, at);
        }
        let args = EventArgs::Text(serde_json::to_string(&self.legend_record(item)).unwrap_or_default());
        ctx.fire("on_legend_hover", args);
    }

    /// Esconde ou mostra o item da legenda `index` (uma série ou, nos tipos por rótulo, um
    /// rótulo).
    fn toggle_legend(&mut self, index: usize) {
        if self.kind.legend_by_label() {
            match self.hidden_labels.iter().position(|i| *i == index) {
                Some(at) => {
                    self.hidden_labels.remove(at);
                }
                None => self.hidden_labels.push(index),
            }
        } else if let Some(s) = self.data.get_mut(index) {
            s.hidden = !s.hidden;
            self.series = series_text(&self.data);
        }
    }

    /// O texto da dica de `hit`: o título e as linhas (cor e texto).
    fn tooltip(&self, ctx: &PaintCtx<'_>, data: &[Series], hit: &Hit) -> (String, Vec<(Color, String)>) {
        let name = |s: &Series| if s.name.is_empty() { "valor".to_string() } else { s.name.clone() };
        let label = self.data_labels.get(hit.index).cloned().unwrap_or_default();
        if hit.is_column() {
            let lines = data
                .iter()
                .enumerate()
                .filter(|(_, s)| !s.hidden)
                .filter_map(|(si, s)| s.value(hit.index).map(|v| (self.color(ctx, si), format!("{}: {}", name(s), short(v)))))
                .collect();
            return (label, lines);
        }
        let Some(s) = data.get(hit.series) else { return (label, Vec::new()) };
        let v = s.values.get(hit.index).copied().unwrap_or(0.0);
        match self.kind {
            ChartKind::Pie | ChartKind::Donut | ChartKind::PolarArea | ChartKind::Funnel | ChartKind::Treemap | ChartKind::Waffle => {
                let total: f64 = s.values.iter().filter(|v| **v > 0.0).sum();
                let pct = if total > 0.0 { format!(" ({:.0}%)", v / total * 100.0) } else { String::new() };
                (label, vec![(self.color(ctx, hit.index), format!("{}: {}{pct}", name(s), short(v)))])
            }
            ChartKind::Scatter | ChartKind::Bubble => {
                let x = s.x.get(hit.index).copied().unwrap_or(hit.index as f64);
                let r = s.radius.get(hit.index).map(|r| format!(", r {}", short(*r))).unwrap_or_default();
                (name(s), vec![(self.color(ctx, hit.series), format!("({}, {}){r}", short(x), short(v)))])
            }
            _ => {
                let title = if self.kind == ChartKind::Heatmap { format!("{} · {label}", name(s)) } else { label };
                (title, vec![(self.color(ctx, hit.series), format!("{}: {}", name(s), short(v)))])
            }
        }
    }

    fn paint_tooltip(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, data: &[Series], hit: &Hit) {
        let (title, lines) = self.tooltip(ctx, data, hit);
        if lines.is_empty() {
            return;
        }
        let mut tip = small_text(ctx);
        tip.h_align = TextAlign::Leading;
        tip.color = ctx.theme.color("text");
        let width = lines.iter().map(|(_, l)| l).chain(std::iter::once(&title)).map(|l| canvas.measure_text(l, &tip).width).fold(0.0, f32::max) + 34.0;
        let rows = lines.len() + usize::from(!title.is_empty());
        let height = 12.0 + 18.0 * rows as f32;
        // A regra do serviço de popup, dentro do gráfico (que recorta o que pinta): à direita
        // do ponto, à esquerda sem lugar, e mais estreita que o gráfico (o texto é cortado nela).
        let anchor = RectF::new(hit.at.x, hit.at.y, 0.0, 0.0);
        let placement = aylis_core::PopupPlacement::new(aylis_core::PopupSide::Right).align(aylis_core::PopupAlign::Center).gap(12.0).narrow(height).margin(4.0);
        let mut rect = aylis_core::place_popup(ctx.rect, anchor, aylis_core::SizeF::new(width, height), &placement).rect;
        rect.width = rect.width.min((ctx.rect.width - 8.0).max(24.0));
        rect.x = rect.x.min(ctx.rect.right() - 4.0 - rect.width).max(ctx.rect.x + 4.0);
        let width = rect.width;
        canvas.save();
        canvas.clip_rect(rect.inflate(1.0));
        canvas.fill_rect(rect.offset(0.0, 2.0), 6.0, &Brush::Solid(Color::BLACK.with_opacity(0.12)));
        canvas.fill_rect(rect, 6.0, &Brush::Solid(ctx.theme.color("surface")));
        canvas.stroke_rect(rect, 6.0, &Stroke::new(grid_color(ctx), 1.0));
        let mut row = 0;
        if !title.is_empty() {
            let mut bold = tip.clone();
            bold.font.weight = FontWeight::Bold;
            canvas.draw_text(&title, RectF::new(rect.x + 12.0, rect.y + 6.0, width - 16.0, 18.0), &bold);
            row = 1;
        }
        for (color, line) in &lines {
            let y = rect.y + 6.0 + 18.0 * row as f32;
            canvas.fill_rect(RectF::new(rect.x + 10.0, y + 5.0, 8.0, 8.0), 2.0, &Brush::Solid(*color));
            canvas.draw_text(line, RectF::new(rect.x + 22.0, y, width - 26.0, 18.0), &tip);
            row += 1;
        }
        canvas.restore();
    }
}

/// O JSON do `series` ([`CHART_SERIES`]): uma lista de objetos, só com o que não é o padrão.
fn series_text(series: &[Series]) -> String {
    serde_json::Value::Array(series.iter().map(Series::to_record).collect()).to_string()
}

/// Lê o JSON do `series`; vazio ou inválido: nenhuma série.
fn parse_series(text: &str) -> Vec<Series> {
    crate::records::parse_list::<SeriesRecord>(text).into_iter().map(SeriesRecord::into_series).collect()
}

/// Os dados no formato do Chart.js: `labels` e `datasets` (com `label`, `data`, `type`,
/// `color`/`borderColor`/`backgroundColor`, `yAxisID`/`axis` = `right`/`y1`, `borderWidth`,
/// `borderDash`, `pointStyle`, `fill`, `hidden`). Os pontos podem ser números, objetos
/// `{x, y, r}` ou `null` (o valor que falta).
fn parse_json(text: &str) -> Option<(Vec<String>, Vec<Series>)> {
    let root: serde_json::Value = serde_json::from_str(text).ok()?;
    let root = root.get("data").filter(|d| d.get("datasets").is_some()).unwrap_or(&root);
    let labels = root
        .get("labels")
        .and_then(|l| l.as_array())
        .map(|a| a.iter().map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())).collect())
        .unwrap_or_default();
    let datasets = root.get("datasets")?.as_array()?;
    let series = datasets
        .iter()
        .enumerate()
        .map(|(own, d)| {
            let mut s = Series::new(d.get("label").and_then(|l| l.as_str()).unwrap_or_default(), Vec::new());
            // O `null` (o ponto inteiro ou o `y` dele) é o valor que falta: ocupa o lugar, para os
            // rótulos e os outros pontos continuarem nos seus.
            let points = d.get("data").and_then(|v| v.as_array()).map_or(&[][..], Vec::as_slice);
            let field = |p: &serde_json::Value, k: &str| p.get(k).and_then(|v| v.as_f64());
            s.values = points
                .iter()
                .map(|p| match p {
                    serde_json::Value::Null => Series::MISSING,
                    serde_json::Value::Object(_) => field(p, "y").unwrap_or(Series::MISSING),
                    other => other.as_f64().unwrap_or(0.0),
                })
                .collect();
            if points.iter().any(|p| field(p, "x").is_some()) {
                s.x = points.iter().map(|p| field(p, "x").unwrap_or(Series::MISSING)).collect();
            }
            if points.iter().any(|p| field(p, "r").is_some()) {
                s.radius = points.iter().map(|p| field(p, "r").unwrap_or(6.0)).collect();
            }
            let text = |k: &str| d.get(k).and_then(|v| v.as_str());
            s.kind = text("type").and_then(SeriesKind::parse);
            s.color = ["color", "borderColor", "backgroundColor"].iter().find_map(|k| text(k)).and_then(Color::from_hex);
            s.right_axis = matches!(text("yAxisID").or(text("axis")), Some("right" | "y1" | "y2"));
            s.width = d.get("borderWidth").or(d.get("width")).and_then(|v| v.as_f64()).map(|w| w as f32);
            s.dash = d.get("borderDash").or(d.get("dash")).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_f64()).map(|v| v as f32).collect()).unwrap_or_default();
            s.point = text("pointStyle").or(text("point")).and_then(PointStyle::parse).unwrap_or_default();
            s.fill = match d.get("fill") {
                Some(serde_json::Value::Bool(b)) => if *b { SeriesFill::Origin } else { SeriesFill::None },
                Some(serde_json::Value::Number(n)) => n.as_u64().map(|n| SeriesFill::Series(n as usize)).unwrap_or_default(),
                Some(serde_json::Value::String(t)) => SeriesFill::parse(t, own).unwrap_or_default(),
                _ => SeriesFill::None,
            };
            s.hidden = d.get("hidden").and_then(|v| v.as_bool()).unwrap_or(false);
            s
        })
        .collect();
    Some((labels, series))
}

/// Divisão "bonita" do eixo: (mínimo, máximo, passo).
pub(crate) fn nice_scale(min: f64, max: f64) -> (f64, f64, f64) {
    // Tudo no mesmo valor: uma faixa em volta dele; no zero, sem descer aos negativos, que ninguém tem.
    let (min, max) = match (max - min).abs() < f64::EPSILON {
        true if min == 0.0 => (0.0, 1.0),
        true => (min - 1.0, max + 1.0),
        false => (min, max),
    };
    let raw = (max - min) / 5.0;
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * mag).find(|s| *s >= raw).unwrap_or(raw);
    ((min / step).floor() * step, (max / step).ceil() * step, step)
}

thread_local! {
    /// O `value_format` do gráfico sendo pintado (e os separadores do idioma): a pintura é uma
    /// por vez, na thread da interface, e assim cada desenho de número (eixos, dicas, fatias)
    /// segue o formato sem levá-lo por todas as funções.
    static FORMAT: std::cell::RefCell<(String, char, char, [u8; 2])> = std::cell::RefCell::new((String::new(), ',', '.', [3, 3]));
}

/// Usa o formato do gráfico nos números desenhados a partir daqui.
fn set_format(format: &str, ui: &aylis_core::Ui) {
    // Só no formato `full`/`percent` o idioma importa (o `locale()` monta a informação inteira).
    let wanted = matches!(format.trim(), "full" | "percent");
    let (decimal, thousands, grouping) = ui.services().locale.as_ref().filter(|_| wanted).map_or((',', '.', [3, 3]), |l| {
        let info = l.locale();
        (info.decimal_separator, info.thousand_separator, info.grouping)
    });
    FORMAT.with(|f| *f.borrow_mut() = (format.trim().to_ascii_lowercase(), decimal, thousands, grouping));
}

/// O número inteiro com os milhares separados (os grupos do idioma: `[3, 2]` no hindi), e até
/// duas casas.
fn full(v: f64, decimal: char, thousands: char, grouping: [u8; 2]) -> String {
    let text = if v.fract().abs() < 1e-9 { format!("{:.0}", v.abs()) } else { format!("{:.2}", v.abs()) };
    let (int, frac) = text.split_once('.').unwrap_or((&text, ""));
    let info = aylis_core::platform::LocaleInfo { thousand_separator: thousands, grouping, ..Default::default() };
    let grouped = info.group_digits(int);
    let sign = if v < 0.0 { "-" } else { "" };
    if frac.is_empty() { format!("{sign}{grouped}") } else { format!("{sign}{grouped}{decimal}{frac}") }
}

pub(crate) fn short(v: f64) -> String {
    let (format, decimal, thousands, grouping) = FORMAT.with(|f| f.borrow().clone());
    match format.as_str() {
        "full" => return full(v, decimal, thousands, grouping),
        "percent" => return format!("{}%", full(v, decimal, thousands, grouping)),
        _ => {}
    }
    let a = v.abs();
    if a >= 1e6 {
        format!("{:.1}M", v / 1e6)
    } else if a >= 1e4 {
        format!("{:.0}k", v / 1e3)
    } else if v.fract().abs() < 1e-9 {
        format!("{v:.0}")
    } else if a < 0.1 && a > 0.0 {
        format!("{v:.3}")
    } else {
        format!("{v:.1}")
    }
}

/// A cor das linhas de dentro (grade, divisões, a moldura da dica): `grid_line` do tema, ou a
/// `border` quando o tema não a tem. O `border_color` do controle muda só a borda; a grade fica.
pub(crate) fn grid_color(ctx: &PaintCtx<'_>) -> Color {
    ctx.theme.colors.get("grid_line").copied().unwrap_or_else(|| ctx.theme.color("border"))
}

/// Texto pequeno e apagado (eixos, rótulos).
pub(crate) fn small_text(ctx: &PaintCtx<'_>) -> TextStyle {
    let mut t = ctx.text_style();
    t.font.size = (t.font.size - 3.0).max(9.0);
    t.color = ctx.theme.color("text_muted");
    t
}

impl Component for Chart {
    leaf_control!("Chart");

    properties! {
        kind: ChartKind => "Appearance",
        title: String => "Appearance",
        labels: Vec<String> => "Data",
        series: String as RecordList(&CHART_SERIES) => "Data",
        json: String => "Data",
        legend: bool => "Appearance",
        stepped: bool => "Appearance",
        span_gaps: bool => "Appearance",
        tension: f32 => "Appearance",
        animate: bool => "Behavior",
        zoom: bool => "Behavior",
        auto_scale: bool => "Layout",
        y_min: f64 => "Layout",
        y_max: f64 => "Layout",
        log_scale: bool => "Layout",
        reverse: bool => "Layout",
        time_axis: bool => "Layout",
        clicked_series: i64 [min(-1.0)] => "Data",
        clicked_index: i64 [min(-1.0)] => "Data",
        value_format: ValueFormat => "Appearance",
        label_angle: f32 => "Appearance",
        title_align: TitleAlign => "Appearance",
        title_bold: bool => "Appearance",
        area_opacity: f32 => "Appearance",
        legend_position: LegendPosition => "Appearance",
        legend_hints: Vec<String> => "Data",
        stacked: bool => "Appearance",
        show_values: bool => "Appearance",
        colors: String => "Appearance",
        center_text: String => "Appearance",
        slice_labels: String => "Appearance",
        sync: Option<ComponentId> => "Behavior",
        highlight_index: i64 [min(-1.0)] => "Data",
        border_width: Option<f32> => "Appearance",
        select_range: bool => "Behavior";
        events: on_hover: i64, on_click: ChartClick, on_legend_click: ChartClick, on_legend_hover: ChartClick;
        on_set: sync
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if let Some((from, _)) = self.selecting.get() {
            // Selecionando a faixa: o fim segue o mouse (dentro da área do gráfico).
            let plot = self.plot.get();
            self.selecting.set(Some((from, event.position.x.clamp(plot.x, plot.right()))));
            ctx.repaint();
            return;
        }
        if let Some((start_x, (w0, w1))) = self.drag.get() {
            // Arrastar: o eixo X anda junto com o mouse.
            let plot = self.plot.get();
            let span = w1 - w0;
            let shift = -((event.position.x - start_x) / plot.width.max(1.0)) as f64 * span;
            let shift = shift.clamp(-w0, 1.0 - w1);
            self.window.set((w0 + shift, w1 + shift));
            self.publish_window(ctx);
            ctx.repaint();
            return;
        }
        let hit = self.hits.borrow().iter().rev().find(|h| h.contains(event.position)).copied();
        let same = |a: Option<Hit>, b: Option<Hit>| match (a, b) {
            (Some(a), Some(b)) => a.series == b.series && a.index == b.index && a.is_column() == b.is_column(),
            (None, None) => true,
            _ => false,
        };
        if !same(hit, self.hovered.get()) {
            self.hovered.set(hit);
            ctx.repaint();
        }
        self.announce_hover(ctx, hit.map(|h| h.index));
        self.hover_legend(ctx, self.legend_at(event.position), Some(event.position));
        // Com o `sync`, o mouse move o cursor de todos os ligados.
        if self.sync.is_some() {
            let value = if self.plot.get().contains(event.position) { self.x_value_at(event.position.x, hit) } else { None };
            self.publish(ctx, SyncKind::Cursor, value.map(|v| (v, None)));
        }
    }

    fn pointer_leave(&mut self, ctx: &mut EventCtx<'_>) {
        self.hovered.set(None);
        self.announce_hover(ctx, None);
        self.hover_legend(ctx, None, None);
        if self.sync.is_some() {
            self.publish(ctx, SyncKind::Cursor, None);
        }
        ctx.repaint();
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let legend = self.legend_at(event.position);
        self.skip_click.set(false);
        if let Some(i) = legend {
            // O `on_legend_click` pergunta antes: o `ui.refuse` no handler deixa o item como está
            // (o app usa o clique para outra coisa).
            let args = EventArgs::Text(serde_json::to_string(&self.legend_record(Some(i))).unwrap_or_default());
            let refused = matches!(ctx.ui.ask(ctx.id, "on_legend_click", &args), aylis_core::question::Asked::Answered(aylis_core::question::Answer::Refused(_)));
            if !refused {
                self.toggle_legend(i);
            }
            self.pressed.set(None);
            self.skip_click.set(true);
            ctx.repaint();
            return;
        }
        self.pressed.set(self.hits.borrow().iter().rev().find(|h| h.contains(event.position)).copied());
        if (self.zoom || self.select_range) && self.kind.is_cartesian() && self.plot.get().contains(event.position) {
            if event.click_count >= 2 {
                self.window.set((0.0, 1.0));
                self.publish(ctx, SyncKind::Range, None);
                ctx.repaint();
            } else if self.select_range && !event.modifiers.shift {
                self.selecting.set(Some((event.position.x, event.position.x)));
            } else {
                self.drag.set(Some((event.position.x, self.window.get())));
            }
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if let Some((from, to)) = self.selecting.take() {
            // Selecionou uma faixa: aproxima nela (um clique parado não muda nada).
            if (to - from).abs() > 4.0 {
                self.pressed.set(None);
                let plot = self.plot.get();
                let (w0, w1) = self.window.get();
                let frac = |x: f32| w0 + ((x - plot.x) / plot.width.max(1.0)).clamp(0.0, 1.0) as f64 * (w1 - w0);
                let (a, b) = (frac(from.min(to)), frac(from.max(to)));
                self.window.set((a, b.max(a + 1e-4)));
                self.publish_window(ctx);
            }
            ctx.repaint();
        }
        if let Some((start_x, _)) = self.drag.take() {
            // Arrastou: não é um clique no ponto.
            if (event.position.x - start_x).abs() > 4.0 {
                self.pressed.set(None);
            }
        }
    }

    /// O `on_click` com o ponto ([`ChartClick`]); fora de um ponto, a série e o índice -1.
    fn click(&mut self, ctx: &mut EventCtx<'_>) {
        if self.skip_click.replace(false) {
            self.pressed.set(None);
            return;
        }
        let click = match self.pressed.take() {
            Some(hit) => {
                // Na coluna (todas as séries), a série é a primeira visível.
                // (com valor nesta coluna, se alguma tem).
                let series = if hit.is_column() {
                    let first = |with_value: bool| self.data.iter().position(|s| !s.hidden && (!with_value || s.value(hit.index).is_some()));
                    first(true).or_else(|| first(false)).unwrap_or(0)
                } else {
                    hit.series
                };
                self.clicked_series = series as i64;
                self.clicked_index = hit.index as i64;
                let s = self.data.get(series);
                ChartClick {
                    series: series as i64,
                    index: hit.index as i64,
                    series_name: s.map(|s| s.name.clone()).unwrap_or_default(),
                    label: self.data_labels.get(hit.index).cloned().unwrap_or_default(),
                    // Um valor que o JSON não tem (NaN, infinito) vai como 0.
                    value: s.and_then(|s| s.values.get(hit.index)).copied().filter(|v| v.is_finite()).unwrap_or(0.0),
                }
            }
            None => ChartClick { series: -1, index: -1, ..Default::default() },
        };
        ctx.fire("on_click", EventArgs::Text(serde_json::to_string(&click).unwrap_or_default()));
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        let plot = self.plot.get();
        if !self.zoom || !self.kind.is_cartesian() || plot.width <= 0.0 {
            return;
        }
        let at = ((event.position.x - plot.x) / plot.width).clamp(0.0, 1.0) as f64;
        self.zoom_by(ctx, if event.delta.y > 0.0 { 0.8 } else { 1.25 }, at);
        ctx.set_handled();
    }

    /// O teclado: ← → Home End andam pelo ponto destacado (com `on_hover`), Enter e Espaço
    /// clicam nele (`on_click`), + e - aproximam e afastam (com `zoom`) e Esc desiste da faixa
    /// ou do arrasto em curso (a janela volta à de antes).
    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let n = self.points();
        let current = usize::try_from(self.highlight_index).ok().filter(|i| *i < n);
        let go = |i: usize| Some(i.min(n.saturating_sub(1)));
        let next = match event.key {
            Key::Escape => {
                let busy = self.selecting.take().is_some();
                let dragged = self.drag.take();
                if let Some((_, window)) = dragged {
                    self.window.set(window);
                    self.publish_window(ctx);
                }
                if !busy && dragged.is_none() {
                    return;
                }
                self.pressed.set(None);
                self.skip_click.set(true);
                ctx.repaint();
                ctx.set_handled();
                return;
            }
            Key::Char('+' | '=') | Key::Char('-' | '_') if self.zoom && self.kind.is_cartesian() => {
                self.zoom_by(ctx, if matches!(event.key, Key::Char('+' | '=')) { 0.8 } else { 1.25 }, 0.5);
                ctx.set_handled();
                return;
            }
            Key::Enter | Key::Space => {
                if let Some(index) = current {
                    // Como o clique na coluna: a série é a primeira visível.
                    self.pressed.set(Some(Hit { shape: Shape::Column(RectF::default()), series: 0, index, at: PointF::ZERO }));
                    self.click(ctx);
                    ctx.set_handled();
                }
                return;
            }
            _ if n == 0 => return,
            Key::Left => current.map_or(go(n - 1), |i| go(i.saturating_sub(1))),
            Key::Right => current.map_or(go(0), |i| go(i + 1)),
            Key::Home => go(0),
            Key::End => go(n - 1),
            _ => return,
        };
        if next != current {
            self.highlight_index = next.map_or(-1, |i| i as i64);
            self.announce_hover(ctx, next);
            ctx.repaint();
        }
        ctx.set_handled();
    }

    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    /// O `sync` mudou (outro gráfico ou o app): repinta com o cursor e a janela novos.
    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn std::any::Any) {
        if message.downcast_ref::<SyncChanged>().is_some() {
            ctx.repaint();
        }
    }

    fn notification(&mut self, freed: ComponentId) {
        if self.sync == Some(freed) {
            self.sync = None;
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        self.painted.set(true);
        self.hits.borrow_mut().clear();
        self.legend_hits.borrow_mut().clear();
        let data = self.shown(ctx);
        // O formato dos números vale para a dica de todos os tipos (o heatmap e o sparkline
        // voltam antes: usavam o do último gráfico pintado).
        set_format(self.value_format.name(), ctx.ui);
        match self.kind {
            ChartKind::Sparkline => return self.paint_sparkline(canvas, ctx, &data),
            ChartKind::Heatmap => {
                self.paint_heatmap(canvas, ctx, &data);
                if let Some(h) = self.hovered.get() {
                    self.paint_tooltip(canvas, ctx, &data, &h);
                }
                return;
            }
            _ => {}
        }
        let s = ctx.style;
        let frame = ctx.rect;
        let theme = ctx.theme;
        canvas.fill_rect(frame, s.radius, &Brush::Solid(s.fill));
        let border_width = self.border_width.unwrap_or(s.border_width);
        if border_width > 0.0 {
            canvas.stroke_rect(frame, s.radius, &Stroke::new(s.border_color, border_width));
        }
        self.update_lit(ctx);
        // O conteúdo dentro do `padding` (os padrões dão o desenho de antes).
        let r = frame.deflate(self.base.padding());
        let small = small_text(ctx);
        let mut top = r.y;
        if !self.title.is_empty() {
            let mut t = ctx.text_style();
            if self.title_bold {
                t.font.weight = FontWeight::Bold;
            }
            t.h_align = match self.title_align {
                TitleAlign::Center => TextAlign::Center,
                TitleAlign::Right => TextAlign::Trailing,
                TitleAlign::Left => TextAlign::Leading,
            };
            canvas.draw_text(&self.title, RectF::new(r.x + 4.0, top, r.width - 8.0, 22.0), &t);
            top += 26.0;
        }
        // Legenda (`legend_position`: no alto à direita, à esquerda, no meio, ou embaixo);
        // clicar esconde ou mostra o item. No Sankey, os nomes já estão nos nós.
        let mut bottom = r.bottom();
        if self.legend && !data.is_empty() && self.kind != ChartKind::Sankey {
            let items: Vec<(usize, String, bool)> = if self.kind.legend_by_label() {
                self.data_labels.iter().enumerate().map(|(i, l)| (i, l.clone(), self.label_hidden(i))).collect()
            } else {
                data.iter().enumerate().map(|(i, s)| (i, s.name.clone(), s.hidden)).collect()
            };
            // Os nomes compridos são cortados na largura do gráfico, e os itens que não cabem
            // numa linha vão para a seguinte (antes saíam do controle, fora do alcance do clique).
            let room = (r.width - 8.0).max(40.0);
            let widths: Vec<f32> = items.iter().map(|(_, name, _)| canvas.measure_text(name, &small).width.min(room - 30.0).max(0.0)).collect();
            let mut lines: Vec<(usize, usize, f32)> = Vec::new();
            let (mut start, mut width) = (0, 0.0f32);
            for (k, w) in widths.iter().enumerate() {
                let item = w + 30.0;
                if k > start && width + item - 14.0 > room {
                    lines.push((start, k, width - 14.0));
                    (start, width) = (k, 0.0);
                }
                width += item;
            }
            lines.push((start, widths.len(), width - 14.0));
            // No máximo metade da altura: o resto do gráfico continua à vista.
            let max_lines = ((r.height / 2.0 / 20.0).floor() as usize).max(1);
            lines.truncate(max_lines);
            let position = self.legend_position;
            let block = 20.0 * lines.len() as f32;
            let mut hits = self.legend_hits.borrow_mut();
            for (line, &(from, to, total)) in lines.iter().enumerate() {
            let y = if position == LegendPosition::Bottom { r.bottom() - block + 4.0 + 20.0 * line as f32 } else { top + 20.0 * line as f32 };
            let mut x = match position {
                LegendPosition::TopLeft => r.x + 4.0,
                LegendPosition::Top | LegendPosition::Bottom => r.x + (r.width - total) / 2.0,
                LegendPosition::TopRight => r.right() - 4.0 - total,
            };
            for ((i, name, hidden), &w) in items[from..to].iter().zip(&widths[from..to]) {
                let color = if self.kind.legend_by_label() { self.slice_color(ctx, *i) } else { self.color(ctx, *i) };
                canvas.fill_rect(RectF::new(x, y + 4.0, 10.0, 10.0), 3.0, &Brush::Solid(if *hidden { color.with_opacity(0.3) } else { color }));
                hits.push((RectF::new(x - 2.0, y, w + 20.0, 18.0), *i));
                x += 16.0;
                let mut l = small.clone();
                l.h_align = TextAlign::Leading;
                l.color = if *hidden { theme.color("text_muted") } else { theme.color("text") };
                canvas.draw_text(name, RectF::new(x, y, w + 2.0, 18.0), &l);
                if *hidden {
                    // Riscado, como no Chart.js.
                    canvas.draw_line(PointF::new(x, y + 9.5), PointF::new(x + w, y + 9.5), &Stroke::new(theme.color("text_muted"), 1.0));
                }
                x += w + 14.0;
            }
            }
            if position == LegendPosition::Bottom {
                bottom -= block + 4.0;
            } else {
                top += block + 6.0;
            }
        }
        let area = RectF::new(r.x, top, r.width, bottom - top);
        if self.kind.is_cartesian() {
            cartesian::paint(self, canvas, ctx, area, &data);
        } else if self.kind.is_round() {
            self.paint_round(canvas, ctx, area, &data);
        } else {
            self.paint_more(canvas, ctx, area, &data);
        }
        if let Some(h) = self.hovered.get() {
            self.paint_tooltip(canvas, ctx, &data, &h);
        } else if let Some(h) = self.lit_hit() {
            self.paint_tooltip(canvas, ctx, &data, &h);
        }
        if ctx.state.focused {
            canvas.stroke_rect(frame, s.radius, &Stroke::new(theme.color("focus_ring"), 2.0));
        }
    }
}

/// O leitor de tela lê o ponto destacado (as setas, o `highlight_index`): um item por série com
/// valor nele. Os outros pontos ficam de fora: um gráfico pode ter milhões.
impl aylis_core::AccessibleItems for Chart {
    fn access_items(&self, ui: &aylis_core::Ui, _id: ComponentId) -> Vec<aylis_core::automation::AccessItem> {
        use aylis_core::automation::{AccessItem, ItemRole};
        let Some(index) = usize::try_from(self.highlight_index).ok().filter(|i| *i < self.points() && !(self.kind.legend_by_label() && self.label_hidden(*i))) else {
            return Vec::new();
        };
        let label = self.data_labels.get(index).map_or("", |l| l.as_str());
        let label = if label.is_empty() { (index + 1).to_string() } else { label.to_string() };
        set_format(self.value_format.name(), ui);
        let hits = self.hits.borrow();
        let rect = |series: usize| {
            let found = hits.iter().find(|h| h.index == index && (h.is_column() || h.series == series))?;
            Some(match found.shape {
                Shape::Column(r) | Shape::Rect(r) => r,
                _ => RectF::new(found.at.x - 6.0, found.at.y - 6.0, 12.0, 12.0),
            })
        };
        let item = |(i, s): (usize, &Series)| {
            let value = short(s.value(index)?);
            let name = if s.name.is_empty() { format!("{label}: {value}") } else { format!("{}, {label}: {value}", s.name) };
            let mut item = AccessItem::new(ItemRole::ListItem, name).selected(true);
            item.rect = rect(i);
            // O lugar na série: "3 de 12".
            item.row = Some(index);
            Some(item)
        };
        // Os de fatias só mostram a primeira série.
        let shown = if self.kind.is_round() { 1 } else { self.data.len() };
        self.data.iter().enumerate().take(shown).filter(|(_, s)| !s.hidden).filter_map(item).collect()
    }
}

/// O cursor e a janela do eixo X ligados pelo [`ChartSync`].
impl Chart {
    /// O tipo do eixo X deste gráfico (`None`: sem eixo X de valores, como a pizza e as barras
    /// deitadas).
    pub(crate) fn x_kind(&self) -> Option<XKind> {
        if !self.kind.is_cartesian() || self.kind == ChartKind::HorizontalBar {
            return None;
        }
        Some(if matches!(self.kind, ChartKind::Scatter | ChartKind::Bubble) {
            XKind::Value
        } else if self.time_axis {
            XKind::Time
        } else {
            XKind::Category
        })
    }

    /// O `ChartSync` ligado, se o eixo dele serve (o valor posto por outro tipo de eixo é
    /// ignorado, com um aviso em debug).
    fn sync_of<'a>(&self, ui: &'a aylis_core::Ui, axis: impl Fn(&ChartSync) -> Option<XKind>) -> Option<&'a ChartSync> {
        let sync = ui.get::<ChartSync>(self.sync?)?;
        let mine = self.x_kind()?;
        match axis(sync) {
            Some(other) if other != mine => {
                if cfg!(debug_assertions) && !self.warned.replace(true) {
                    aylis_core::stderr_line!("aylis: Chart com o eixo X {mine:?} ignora o ChartSync mudado por um eixo {other:?}");
                }
                None
            }
            _ => Some(sync),
        }
    }

    /// O cursor do `sync` que vale para este gráfico.
    pub(crate) fn sync_cursor(&self, ui: &aylis_core::Ui) -> Option<String> {
        self.sync_of(ui, |s| s.cursor_axis)?.cursor().map(str::to_string)
    }

    /// A janela do `sync` que vale para este gráfico: `Some(None)` = o eixo todo; `None` = não
    /// segue o `sync` (sem ele, ou de outro tipo de eixo, ou foi este que mandou).
    pub(crate) fn sync_range(&self, ui: &aylis_core::Ui) -> Option<Option<(String, String)>> {
        let range = self.sync_of(ui, |s| s.range_axis)?.range().map(|(a, b)| (a.to_string(), b.to_string()));
        if range.is_some() && *self.published_range.borrow() == range {
            return None;
        }
        Some(range)
    }

    /// O índice do ponto de um valor do X (o rótulo igual; no eixo de tempo, o mais perto).
    pub(crate) fn index_of_x(&self, x: &str) -> Option<usize> {
        match self.x_kind()? {
            XKind::Category => self.data_labels.iter().position(|l| l == x.trim()),
            XKind::Time => {
                let t = parse_time(x)?;
                self.data_labels
                    .iter()
                    .enumerate()
                    .filter_map(|(i, l)| Some((i, (parse_time(l)? - t).abs())))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(i, _)| i)
            }
            XKind::Value => None,
        }
    }

    /// O valor do X na posição `x` do mouse: o rótulo do ponto (categorias e tempo) ou o
    /// número (dispersão).
    fn x_value_at(&self, x: f32, hit: Option<Hit>) -> Option<String> {
        let kind = self.x_kind()?;
        if let Some(h) = hit.filter(|h| h.is_column() && kind != XKind::Value) {
            return self.data_labels.get(h.index).cloned();
        }
        let plot = self.plot.get();
        let (w0, w1) = self.window.get();
        let t = w0 + ((x - plot.x) / plot.width.max(1.0)).clamp(0.0, 1.0) as f64 * (w1 - w0);
        match self.x_axis.get()? {
            cartesian::XAxis::Category(n) if n > 0 => self.data_labels.get(((t * n as f64).floor() as usize).min(n - 1)).cloned(),
            cartesian::XAxis::Category(_) => None,
            cartesian::XAxis::Time(lo, hi) => self.index_of_x(&cartesian::format_days(lo + t * (hi - lo))).and_then(|i| self.data_labels.get(i).cloned()),
            cartesian::XAxis::Value(lo, hi) => Some(number_text(lo + t * (hi - lo))),
        }
    }

    /// A janela do zoom (de 0 a 1) como valores do X.
    fn window_values(&self) -> Option<(String, String)> {
        let (w0, w1) = self.window.get();
        if w0 <= 1e-9 && w1 >= 1.0 - 1e-9 {
            return None;
        }
        match self.x_axis.get()? {
            cartesian::XAxis::Category(n) if n > 0 => {
                let a = ((w0 * n as f64).floor() as usize).min(n - 1);
                let b = (((w1 * n as f64).ceil() as usize).max(1) - 1).clamp(a, n - 1);
                Some((self.data_labels.get(a)?.clone(), self.data_labels.get(b)?.clone()))
            }
            cartesian::XAxis::Category(_) => None,
            cartesian::XAxis::Time(lo, hi) => Some((cartesian::format_days(lo + w0 * (hi - lo)), cartesian::format_days(lo + w1 * (hi - lo)))),
            cartesian::XAxis::Value(lo, hi) => Some((number_text(lo + w0 * (hi - lo)), number_text(lo + w1 * (hi - lo)))),
        }
    }

    /// A janela de um valor do `sync` neste eixo (de 0 a 1); `None` se os valores não estão
    /// nele.
    pub(crate) fn window_of(&self, axis: cartesian::XAxis, (from, to): (&str, &str)) -> Option<(f64, f64)> {
        let (a, b) = match axis {
            cartesian::XAxis::Category(n) => {
                let n = n.max(1) as f64;
                let (ia, ib) = (self.index_of_x(from)?, self.index_of_x(to)?);
                (ia.min(ib) as f64 / n, (ia.max(ib) + 1) as f64 / n)
            }
            cartesian::XAxis::Time(lo, hi) => ((parse_time(from)? - lo) / (hi - lo), (parse_time(to)? - lo) / (hi - lo)),
            cartesian::XAxis::Value(lo, hi) => ((from.trim().parse::<f64>().ok()? - lo) / (hi - lo), (to.trim().parse::<f64>().ok()? - lo) / (hi - lo)),
        };
        let (a, b) = (a.min(b).clamp(0.0, 1.0), a.max(b).clamp(0.0, 1.0));
        (b - a > 1e-6).then_some((a, b))
    }

    /// Manda ao `sync` o cursor ou a janela (o `on_sync` sai dele).
    fn publish(&self, ctx: &mut EventCtx<'_>, kind: SyncKind, value: Option<(String, Option<String>)>) {
        let (Some(sync), Some(axis)) = (self.sync, self.x_kind()) else { return };
        if kind == SyncKind::Range {
            *self.published_range.borrow_mut() = value.clone().and_then(|(a, b)| Some((a, b?)));
        }
        ChartSync::publish(ctx.ui, sync, ctx.id, kind, axis, value);
    }

    /// A janela do zoom mudou pelo usuário: vai para o `sync`.
    fn publish_window(&self, ctx: &mut EventCtx<'_>) {
        if self.sync.is_some() {
            let range = self.window_values();
            self.publish(ctx, SyncKind::Range, range.map(|(a, b)| (a, Some(b))));
        }
    }

    /// Avisa o `on_hover` quando o ponto sob o mouse muda (-1: nenhum).
    fn announce_hover(&self, ctx: &mut EventCtx<'_>, index: Option<usize>) {
        if self.hover_index.replace(index) != index {
            ctx.fire("on_hover", EventArgs::Value(PropValue::Int(index.map_or(-1, |i| i as i64))));
        }
    }

    /// O índice destacado sem o mouse neste quadro: o cursor do `sync` ou o `highlight_index`.
    fn update_lit(&self, ctx: &PaintCtx<'_>) {
        let from_sync = self.sync_cursor(ctx.ui).and_then(|x| self.index_of_x(&x));
        let own = usize::try_from(self.highlight_index).ok().filter(|i| *i < self.points());
        self.lit.set(if self.hovered.get().is_some() { None } else { from_sync.or(own) });
    }

    /// A coluna do índice destacado (para a dica), depois da pintura das séries.
    fn lit_hit(&self) -> Option<Hit> {
        let index = self.lit.get()?;
        self.hits.borrow().iter().find(|h| h.is_column() && h.index == index).copied()
    }

    /// O índice destacado agora (o mouse ou, sem ele, o código e o `sync`).
    pub(crate) fn lit_index(&self) -> Option<usize> {
        self.hovered.get().filter(Hit::is_column).map(|h| h.index).or(self.lit.get())
    }

    /// Aproxima (`factor` < 1) ou afasta em volta de `at` (de 0 a 1 na área do gráfico). O
    /// limite é 1/50 do eixo ou uns 10 pontos à vista, o que for menor (com muitos pontos, 1/50
    /// do eixo ainda era milhares).
    fn zoom_by(&self, ctx: &mut EventCtx<'_>, factor: f64, at: f64) {
        let (w0, w1) = self.window.get();
        let focus = w0 + (w1 - w0) * at;
        let least = (10.0 / self.points().max(1) as f64).clamp(1e-6, 0.02);
        let span = ((w1 - w0) * factor).clamp(least, 1.0);
        let start = (focus - span * at).clamp(0.0, 1.0 - span);
        self.window.set((start, start + span));
        self.publish_window(ctx);
        ctx.repaint();
    }

    /// A faixa sendo selecionada, em x.
    pub(crate) fn selecting(&self) -> Option<(f32, f32)> {
        self.selecting.get()
    }
}

/// Um número do eixo X como texto curto (sem casas a mais).
fn number_text(v: f64) -> String {
    let rounded = (v * 1e6).round() / 1e6;
    format!("{rounded}")
}

impl Chart {
    /// A primeira série como linha suave, com a área embaixo e o último ponto marcado.
    fn paint_sparkline(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, data: &[Series]) {
        let r = ctx.rect.deflate(aylis_core::Bounds::all(4.0));
        // Os que faltam ficam de fora, e a linha pula por cima deles (é um resumo, sem eixo).
        let Some(series) = data.first().filter(|s| s.values.iter().filter(|v| v.is_finite()).nth(1).is_some()) else { return };
        let n = series.values.len();
        // Muito mais valores do que pixels: só os extremos de cada coluna.
        let picks = Self::too_many(n, r.width).then(|| self.sparkline_picks(&series.values, r.width));
        let (min, max, _) = picks.as_ref().map_or_else(|| pixels::extent(series.values.iter()), |p| p.extent);
        let span = (max - min).max(1e-9);
        let point = |i: usize| PointF::new(r.x + r.width * i as f32 / (n - 1) as f32, r.bottom() - r.height * ((series.values[i] - min) / span) as f32);
        let pts: Vec<PointF> = match &picks {
            Some(p) => p.rows[0].iter().map(|&i| point(i)).collect(),
            None => (0..n).filter(|&i| series.values[i].is_finite()).map(point).collect(),
        };
        let color = self.color(ctx, 0);
        let mut line = Path::new();
        line.move_to(pts[0].x, pts[0].y);
        for w in pts.windows(2) {
            // Curva suave: controles no meio do caminho, na horizontal.
            let mx = (w[0].x + w[1].x) / 2.0;
            line.cubic_to(mx, w[0].y, mx, w[1].y, w[1].x, w[1].y);
        }
        let mut area = line.clone();
        let last = pts[pts.len() - 1];
        area.line_to(last.x, r.bottom()).line_to(pts[0].x, r.bottom()).close();
        canvas.fill_path(&area, &Brush::Linear {
            start: PointF::new(0.0, r.y),
            end: PointF::new(0.0, r.bottom()),
            stops: vec![aylis_core::GradientStop::new(0.0, color.with_opacity(0.3)), aylis_core::GradientStop::new(1.0, color.with_opacity(0.0))],
        });
        canvas.stroke_path(&line, &Stroke::new(color, 2.0).round());
        canvas.fill_ellipse(RectF::new(last.x - 3.0, last.y - 3.0, 6.0, 6.0), &Brush::Solid(color));
    }

    /// Uma linha por série, uma coluna por valor; a cor vai do fundo à cor da 1ª série.
    fn paint_heatmap(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, data: &[Series]) {
        let r = ctx.rect;
        let rows = data.len();
        let cols = data.iter().map(|s| s.values.len()).max().unwrap_or(0);
        if rows == 0 || cols == 0 {
            return;
        }
        let small = small_text(ctx);
        let left = data.iter().map(|s| canvas.measure_text(&s.name, &small).width).fold(0.0, f32::max) + 8.0;
        let bottom = if self.data_labels.is_empty() { 0.0 } else { 18.0 };
        let cell_w = (r.width - left) / cols as f32;
        let cell_h = (r.height - bottom) / rows as f32;
        // Mais colunas do que pixels: a célula mais quente de cada coluna de pixel, sem o vão.
        let picks = Self::too_many(cols, r.width - left).then(|| {
            let columns = ((r.width - left).floor() as usize).max(1);
            (columns, self.heatmap_picks(data, cols, columns))
        });
        let (min, max, _) = picks.as_ref().map_or_else(|| pixels::extent(data.iter().flat_map(|s| &s.values)), |(_, p)| p.extent);
        let span = (max - min).max(1e-9);
        let hot = self.color(ctx, 0);
        let cold = ctx.theme.color("surface_2");
        let mut hits = self.hits.borrow_mut();
        for (i, s) in data.iter().enumerate() {
            let y = r.y + i as f32 * cell_h;
            canvas.draw_text(&s.name, RectF::new(r.x, y, left - 6.0, cell_h), &small);
            let color = |v: f64| Brush::Solid(cold.lerp(hot, ((v - min) / span) as f32));
            if let Some((columns, picks)) = &picks {
                let width = (r.width - left) / *columns as f32;
                for &j in &picks.rows[i] {
                    let cell = RectF::new(r.x + left + (j * columns / cols) as f32 * width, y + 1.0, width, cell_h - 2.0);
                    canvas.fill_rect(cell, 0.0, &color(s.values[j]));
                    hits.push(Hit { shape: Shape::Rect(cell), series: i, index: j, at: cell.center() });
                }
                continue;
            }
            // O que falta não tem célula.
            for (j, v) in s.values.iter().enumerate().filter(|(_, v)| v.is_finite()) {
                let cell = RectF::new(r.x + left + j as f32 * cell_w + 1.0, y + 1.0, cell_w - 2.0, cell_h - 2.0);
                canvas.fill_rect(cell, 3.0, &color(*v));
                hits.push(Hit { shape: Shape::Rect(cell), series: i, index: j, at: cell.center() });
            }
        }
        let mut lab = small.clone();
        lab.h_align = TextAlign::Center;
        // Reduzido, só os rótulos que cabem (no eixo das barras também).
        let (every, room) = if picks.is_some() { (((50.0 / cell_w).ceil() as usize).max(1), 50.0) } else { (1, cell_w) };
        for (j, label) in self.data_labels.iter().enumerate().take(cols).step_by(every) {
            let x = r.x + left + (j as f32 + 0.5) * cell_w;
            canvas.draw_text(label, RectF::new(x - room / 2.0, r.bottom() - bottom, room, bottom), &lab);
        }
    }

    /// Pizza e rosca (fatias pelo valor) e área polar (fatias iguais, o raio pelo valor), da
    /// primeira série; os itens escondidos pela legenda ficam de fora.
    fn paint_round(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, area: RectF, data: &[Series]) {
        let Some(series) = data.first() else { return };
        // Com os nomes fora, sobra espaço em volta para eles.
        let outside = self.slice_labels == "outside";
        let room = if outside { area.width.min(area.height) * 0.18 + 30.0 } else { 0.0 };
        let radius = ((area.width - room * 2.0).min(area.height - room) / 2.0 - 4.0).max(10.0);
        let c = area.center();
        let polar = self.kind == ChartKind::PolarArea;
        let donut = self.kind == ChartKind::Donut;
        let hole = if donut { radius * 0.56 } else { 0.0 };
        let slices = self.slices(&series.values, radius, polar);
        let (total, max) = (slices.total, slices.max);
        if total <= 0.0 {
            return;
        }
        if polar {
            // Grade radial: círculos com os valores.
            let (_, top, step) = nice_scale(0.0, max);
            let grid = Stroke::new(grid_color(ctx), 1.0);
            let mut l = small_text(ctx);
            l.h_align = TextAlign::Leading;
            let mut v = step;
            while v <= top + step * 0.01 {
                let rr = radius * (v / top) as f32;
                canvas.stroke_ellipse(RectF::new(c.x - rr, c.y - rr, rr * 2.0, rr * 2.0), &grid);
                // Do lado de fora do círculo, à direita: não cobre as fatias do meio.
                canvas.draw_text(&short(v), RectF::new(c.x + rr + 3.0, c.y - 9.0, 40.0, 18.0), &l);
                v += step;
            }
        }
        let polar_top = if polar { nice_scale(0.0, max).1 } else { max };
        let mut angle = -std::f32::consts::FRAC_PI_2;
        let mut label = ctx.text_style();
        label.h_align = TextAlign::Center;
        label.color = Color::WHITE;
        label.font.size = (label.font.size - if donut { 3.0 } else { 2.0 }).max(9.0);
        label.font.weight = FontWeight::Bold;
        let hovered = self.hovered.get().map(|h| h.index);
        let mut hits = self.hits.borrow_mut();
        for pixels::Slice { index: i, value, sum: v, count } in &slices.list {
            let sweep = if polar { std::f32::consts::TAU * *count as f32 / slices.count as f32 } else { (*v / total) as f32 * std::f32::consts::TAU };
            let outer = if polar { radius * (*value / polar_top) as f32 } else { radius } + if hovered == Some(*i) { 4.0 } else { 0.0 };
            let color = self.slice_color(ctx, *i);
            // Fatia: arco de fora, volta pelo de dentro (ou pelo centro, na pizza).
            let (a0, sw) = (angle.to_degrees(), sweep.to_degrees());
            let mut wedge = Path::new();
            wedge.arc(c, outer, outer, a0, sw);
            if hole > 0.0 {
                wedge.arc(c, hole, hole, a0 + sw, -sw);
            } else {
                wedge.line_to(c.x, c.y);
            }
            wedge.close();
            canvas.fill_path(&wedge, &Brush::Solid(if polar { color.with_opacity(0.7) } else { color }));
            // Separação fina entre as fatias.
            canvas.stroke_path(&wedge, &Stroke::new(ctx.style.fill, 1.5));
            let mid = angle + sweep / 2.0;
            let at = if donut { (outer + hole) / 2.0 } else { outer * 0.62 };
            let p = PointF::new(c.x + at * mid.cos(), c.y + at * mid.sin());
            let percent = format!("{:.0}%", v / total * 100.0);
            if outside && !polar {
                // O nome e o percentual fora da fatia, ligados a ela por uma linha.
                let (from, to) = (outer + 2.0, outer + 14.0);
                let a = PointF::new(c.x + from * mid.cos(), c.y + from * mid.sin());
                let b = PointF::new(c.x + to * mid.cos(), c.y + to * mid.sin());
                let right = mid.cos() >= 0.0;
                let end = PointF::new(b.x + if right { 10.0 } else { -10.0 }, b.y);
                let line = Stroke::new(color, 1.0);
                canvas.draw_line(a, b, &line);
                canvas.draw_line(b, end, &line);
                let mut text = small_text(ctx);
                text.color = ctx.theme.color("text");
                text.h_align = if right { TextAlign::Leading } else { TextAlign::Trailing };
                let name = self.data_labels.get(*i).cloned().unwrap_or_default();
                let words = if name.is_empty() { percent.clone() } else { format!("{name} {percent}") };
                let w = room + 40.0;
                let rect = if right { RectF::new(end.x + 4.0, end.y - 9.0, w, 18.0) } else { RectF::new(end.x - 4.0 - w, end.y - 9.0, w, 18.0) };
                canvas.draw_text(&words, rect, &text);
            } else if !polar && self.slice_labels != "none" && sweep > if donut { 0.5 } else { 0.35 } {
                canvas.draw_text(&percent, RectF::new(p.x - 30.0, p.y - 10.0, 60.0, 20.0), &label);
            }
            hits.push(Hit { shape: Shape::Wedge(c, hole, outer, angle, sweep), series: 0, index: *i, at: p });
            angle += sweep;
        }
        // O meio da rosca: o total (o padrão), um texto (`center_text`, com `{total}`) ou nada (`-`).
        if donut && self.center_text.trim() != "-" {
            let mut big = ctx.text_style();
            big.h_align = TextAlign::Center;
            big.font.size = (hole * 0.42).clamp(12.0, 34.0);
            big.font.weight = FontWeight::Bold;
            let total_text = if total.fract() == 0.0 { format!("{total:.0}") } else { format!("{total:.1}") };
            let total_text = if self.center_text.trim().is_empty() { total_text } else { self.center_text.replace("{total}", &total_text) };
            canvas.draw_text(&total_text, RectF::new(c.x - hole, c.y - big.font.size * 0.8, hole * 2.0, big.font.size * 1.2), &big);
            let mut small = ctx.text_style();
            small.h_align = TextAlign::Center;
            small.color = ctx.theme.color("text_muted");
            small.font.size = (small.font.size - 2.0).max(9.0);
            canvas.draw_text(&series.name, RectF::new(c.x - hole, c.y + big.font.size * 0.45, hole * 2.0, small.font.size * 1.4), &small);
        }
    }
}

impl Chart {
    /// Onde está cada item da legenda (no último desenho) e o índice dele.
    pub fn legend_items(&self) -> Vec<(RectF, usize)> {
        self.legend_hits.borrow().clone()
    }

    /// A área dos eixos (no último desenho).
    pub fn plot_rect(&self) -> RectF {
        self.plot.get()
    }

    /// O ponto sob `p` (no último desenho): a série e o índice. Na coluna de um rótulo (linha,
    /// barra, área), a série é a primeira visível.
    pub fn item_at(&self, p: PointF) -> Option<(usize, usize)> {
        let hit = self.hits.borrow().iter().rev().find(|h| h.contains(p)).copied()?;
        let series = if hit.is_column() { self.data.iter().position(|s| !s.hidden).unwrap_or(0) } else { hit.series };
        Some((series, hit.index))
    }

    /// No meio da animação de troca dos dados.
    pub fn animating(&self) -> bool {
        !self.anim_from.borrow().is_empty()
    }
}

#[cfg(test)]
mod format_tests {
    /// `value_format: "full"`: os milhares separados pelo idioma, em vez de "60k".
    #[test]
    fn full_numbers_keep_the_digits() {
        assert_eq!(super::full(60000.0, ',', '.', [3, 3]), "60.000");
        assert_eq!(super::full(1234567.5, ',', '.', [3, 3]), "1.234.567,50");
        assert_eq!(super::full(-950.0, '.', ',', [3, 3]), "-950");
        assert_eq!(super::full(1000.0, '.', ',', [3, 3]), "1,000");
        // O hindi agrupa de dois em dois depois do primeiro milhar.
        assert_eq!(super::full(1234567.0, '.', ',', [3, 2]), "12,34,567");
    }
}
