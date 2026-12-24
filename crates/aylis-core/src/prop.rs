//! Sistema de propriedades publicadas (o "RTTI" do aylis).
//!
//! Cada componente declara suas propriedades com [`PropInfo`] e as lê/grava por nome
//! com [`PropValue`]. É isso que permite carregar e salvar layouts, o Object Inspector
//! da IDE, animações por nome, o Inspetor, os roteiros de teste e o MCP.

use crate::align::Anchors;
use crate::color::Color;
use crate::component::ComponentId;
use crate::error::{Error, Result};
use crate::geometry::Bounds;

/// Enum que pode ser usado como propriedade (lido e gravado pelo nome).
pub trait PropEnum: Sized + Copy + 'static {
    /// Nomes de todos os valores, na ordem de [`PropEnum::index`].
    const NAMES: &'static [&'static str];

    fn from_index(index: usize) -> Option<Self>;
    fn index(self) -> usize;

    fn name(self) -> &'static str {
        Self::NAMES[self.index()]
    }

    /// Procura pelo nome, sem diferenciar maiúsculas.
    fn from_name(name: &str) -> Option<Self> {
        Self::NAMES
            .iter()
            .position(|n| n.eq_ignore_ascii_case(name))
            .and_then(Self::from_index)
    }
}

/// Tipo de uma propriedade; define o editor no Object Inspector.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PropKind {
    Bool,
    Int,
    Float,
    String,
    Color,
    /// Um valor entre os nomes dados.
    Enum(&'static [&'static str]),
    /// Zero ou mais valores entre os nomes dados.
    Set(&'static [&'static str]),
    Bounds,
    /// Referência a outro componente (gravada pelo nome).
    Component,
    /// Evento (gravado pelo nome do handler).
    Event,
    /// Ângulo em graus (valor `Float`). Na IDE: o relógio de ângulo.
    Angle,
    /// Duração em milissegundos (valor `Float`). Na IDE: a linha do tempo da animação.
    Duration,
    /// Sombra `"dx dy desfoque [espalhamento] #cor"` (valor `String`; vazio = sem sombra).
    /// Na IDE: o editor de sombra.
    Shadow,
    /// Curva de suavização: um nome (`out_quad`, `ease-in`...) ou
    /// `cubic-bezier(x1, y1, x2, y2)` (valor `String`). Na IDE: o editor da curva.
    Easing,
    /// Data do calendário em ISO (`2026-10-24`; valor `String`, vazio = nenhuma): o acesso
    /// tipado usa o [`crate::Date`].
    Date,
    /// Hora `HH:MM` ou `HH:MM:SS` (valor `String`, vazio = nenhuma).
    Time,
    /// Dia e hora em ISO sem fuso (`2026-11-12T14:30`; valor `String`, vazio = nenhum).
    DateTime,
    /// Lista de textos (valor `List`; no JSON, um array): cada item vai inteiro, com `;` ou não.
    List,
    /// Lista de números separados por `;` (`0.4;0.9`; valor `String`).
    NumberList,
    /// Lista de cores separadas por `;` (`#FF0000;#00AA00`; valor `String`).
    ColorList,
    /// Pontos `x,y` separados por espaço (`0.5,0 1,1 0,1`; valor `String`).
    PointList,
    /// Um registro (valor `String` com o JSON dele; no form, o objeto): o resultado de um método
    /// com campos, como o `Screen.monitor`. Cada linguagem ganha um tipo com os campos
    /// ([`RecordInfo`]).
    Record(&'static RecordInfo),
    /// Uma lista de registros (valor `String` com o JSON da lista; no form, a lista de objetos):
    /// os itens do `ListView`, as colunas do `DataGrid`, os nós do `TreeView`...
    RecordList(&'static RecordInfo),
    /// O nome de uma variante do tema para a classe (o `style`: `primary`, `outline`...; valor
    /// `String`, vazio = o estilo da classe). No acesso tipado, um enum por classe com as
    /// variantes do Aylis e as dos temas do projeto.
    StyleName,
    /// O nome de um tema (os de plataforma do Aylis e os do projeto; valor `String`, vazio = o
    /// do pai). No acesso tipado, um enum com eles.
    ThemeName,
    /// O nome de um form do projeto (valor `String`, vazio = nenhum). No acesso tipado, um enum
    /// com os forms do projeto.
    FormName,
}

/// Um registro do acesso tipado: o nome do tipo e os campos (no fio, um objeto JSON com os
/// mesmos nomes). Os campos: `String`, `Int`, `Float`, `Bool`, `Color` (`"#RRGGBB"` ou um
/// nome), `Date`/`DateTime` (ISO), `List` (lista de textos), `NumberList` (lista de números),
/// `Record` e `RecordList` (outro registro, ou o mesmo: os filhos de um nó). Um registro que
/// se contém é um `static` (`&TREE_NODE` dentro dele mesmo).
pub struct RecordInfo {
    pub name: &'static str,
    pub fields: &'static [(&'static str, PropKind)],
}

/// Pelo nome: mostrar os campos entraria sem fim num registro que se contém.
impl std::fmt::Debug for RecordInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RecordInfo({})", self.name)
    }
}

/// Pelo nome: comparar os campos entraria sem fim num registro que se contém.
impl PartialEq for RecordInfo {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

/// O tipo da propriedade: o do campo, ou o dado com `as` no [`properties!`].
#[doc(hidden)]
pub const fn kind_or(default: PropKind, over: &[PropKind]) -> PropKind {
    if let [k] = over { *k } else { default }
}

/// Metadados de uma propriedade publicada.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropInfo {
    pub name: &'static str,
    pub kind: PropKind,
    /// Agrupamento no Object Inspector ("Layout", "Appearance", "Events"...).
    pub category: &'static str,
    pub read_only: bool,
    /// Só em execução: lida e gravada pelo código e pelo
    /// protocolo, mas não vai para o JSON do form, não é copiada ao duplicar e não aparece
    /// no Object Inspector.
    pub runtime: bool,
    /// O tipo Rust do valor (`WindowState`, `Align`), quando é um enum: o acesso tipado gerado
    /// usa o mesmo tipo. Vazio nos outros.
    pub rust_type: &'static str,
    /// O que o evento leva (só nos eventos; veja [`crate::EventValue`]).
    pub event_arg: crate::EventArg,
    /// A faixa de um número (veja [`PropLimits`]); [`PropLimits::NONE`] nas outras.
    pub limits: PropLimits,
}

/// A faixa de uma propriedade numérica, declarada no [`properties!`] entre colchetes
/// (`sides: i64 [min(3.0), max(1000.0)] => "Appearance"`).
///
/// - `min`/`max` são fixos: o [`Ui::set_prop`](crate::Ui::set_prop) corta o valor (ou recusa
///   com erro, com `reject`), e o catálogo leva a faixa ao Object Inspector e aos clientes;
/// - `index(contagem)` é um índice numa lista do componente: grava-se o pedido (o form pode
///   trazer o `item_index` antes dos `items`) e a leitura sai cortada, de -1 (nenhum) ao último;
/// - `between(min, max)` é um valor entre duas propriedades da classe (o `value` de um
///   TrackBar; com `min` > `max`, as pontas trocadas): grava-se o pedido e a leitura sai
///   cortada, para a ordem `value` e depois `max` dar o mesmo que `max` e depois `value`;
/// - `read(metodo)`: a leitura é o que o método da classe devolve (o valor já cortado e
///   arredondado ao passo, quando a conta é da classe).
///
/// NaN e infinito nunca entram numa propriedade de número com vírgula: o `set_prop` recusa.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropLimits {
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// Fora de `min..=max`, recusa com erro em vez de cortar.
    pub reject: bool,
    /// Índice numa lista: lido de -1 ao último.
    pub index: bool,
    /// Entre as duas propriedades dadas: lido cortado.
    pub between: Option<(&'static str, &'static str)>,
}

impl PropLimits {
    pub const NONE: Self = Self { min: None, max: None, reject: false, index: false, between: None };

    pub const fn min(mut self, min: f64) -> Self {
        self.min = Some(min);
        self
    }

    pub const fn max(mut self, max: f64) -> Self {
        self.max = Some(max);
        self
    }

    pub const fn reject(mut self) -> Self {
        self.reject = true;
        self
    }

    /// Um índice: nunca menor que -1 (a leitura corta pelo fim da lista).
    pub const fn index(mut self) -> Self {
        self.index = true;
        if self.min.is_none() {
            self.min = Some(-1.0);
        }
        self
    }

    pub const fn between(mut self, low: &'static str, high: &'static str) -> Self {
        self.between = Some((low, high));
        self
    }

    pub const fn is_none(&self) -> bool {
        self.min.is_none() && self.max.is_none() && !self.index && self.between.is_none()
    }

    /// Confere um valor gravado: NaN e infinito recusados nos números com vírgula; fora de
    /// `min..=max`, cortado (ou recusado com `reject`). O que não é número passa como veio.
    pub fn check(&self, kind: PropKind, value: PropValue) -> Result<PropValue> {
        let float = matches!(kind, PropKind::Float | PropKind::Angle | PropKind::Duration);
        let v = match value {
            PropValue::Float(v) if !v.is_finite() && (float || matches!(kind, PropKind::Int)) => {
                return Err(Error::invalid(format!("o valor tem de ser um número finito (veio {v})")));
            }
            PropValue::Float(v) => v,
            PropValue::Int(v) => v as f64,
            other => return Ok(other),
        };
        if !float && !matches!(kind, PropKind::Int) {
            return Ok(value);
        }
        let low = self.min.unwrap_or(f64::NEG_INFINITY);
        let high = self.max.unwrap_or(f64::INFINITY).max(low);
        if v >= low && v <= high {
            return Ok(value);
        }
        if self.reject {
            return Err(Error::invalid(format!("valor {v} fora da faixa {}", self.describe())));
        }
        let cut = v.clamp(low, high);
        Ok(match value {
            PropValue::Int(_) => PropValue::Int(cut as i64),
            _ => PropValue::Float(cut),
        })
    }

    /// A faixa em texto (`0..100`, `>= 3`), para as mensagens.
    pub fn describe(&self) -> String {
        match (self.min, self.max) {
            (Some(a), Some(b)) => format!("{a}..{b}"),
            (Some(a), None) => format!(">= {a}"),
            (None, Some(b)) => format!("<= {b}"),
            (None, None) => String::new(),
        }
    }
}

/// `v` entre `a` e `b` sem nunca entrar em pânico (o `f64::clamp` entra com `a > b` ou com uma
/// ponta NaN): as pontas trocadas valem na ordem certa (`min` > `max` de um TrackBar), uma ponta
/// NaN não limita e o `v` NaN vira a ponta de baixo.
pub fn clamp_f64(v: f64, a: f64, b: f64) -> f64 {
    let (low, high) = match (a.is_nan(), b.is_nan()) {
        (true, true) => return if v.is_nan() { 0.0 } else { v },
        (true, false) => (f64::NEG_INFINITY, b),
        (false, true) => (a, f64::INFINITY),
        _ if a <= b => (a, b),
        _ => (b, a),
    };
    if v.is_nan() {
        return if low.is_finite() { low } else if high.is_finite() { high } else { 0.0 };
    }
    v.max(low).min(high)
}

/// O [`clamp_f64`] em `f32`.
pub fn clamp_f32(v: f32, a: f32, b: f32) -> f32 {
    clamp_f64(v as f64, a as f64, b as f64) as f32
}

/// Corta um valor lido entre as faixas dadas pela classe (as de `index`, `between` e `read`,
/// que dependem de outras propriedades); usada pelo `get_prop` que o [`properties!`] gera.
#[doc(hidden)]
pub fn limit_read(value: PropValue, ranges: &[Option<(f64, f64)>]) -> PropValue {
    let mut value = value;
    for (low, high) in ranges.iter().flatten().copied() {
        value = match value {
            PropValue::Int(v) => PropValue::Int(clamp_f64(v as f64, low, high) as i64),
            PropValue::Float(v) => PropValue::Float(clamp_f64(v, low, high)),
            other => other,
        };
    }
    value
}

/// Um item da faixa no [`properties!`]: o que vai para o [`PropInfo`].
#[doc(hidden)]
#[macro_export]
macro_rules! __prop_limit_static {
    ($l:expr, index ( $count:ident )) => { $l.index() };
    ($l:expr, between ( $low:ident, $high:ident )) => { $l.between(stringify!($low), stringify!($high)) };
    ($l:expr, read ( $method:ident )) => { $l };
    ($l:expr, $name:ident $( ( $( $arg:expr ),* ) )?) => { $l.$name( $( $( $arg ),* )? ) };
}

/// Um item da faixa no [`properties!`]: a faixa que depende do componente (lida no `get_prop`).
#[doc(hidden)]
#[macro_export]
macro_rules! __prop_limit_range {
    ($s:ident, index ( $count:ident )) => {
        ::core::option::Option::Some((-1.0_f64, $s.$count() as f64 - 1.0))
    };
    ($s:ident, between ( $low:ident, $high:ident )) => {
        ::core::option::Option::Some(($s.$low as f64, $s.$high as f64))
    };
    ($s:ident, read ( $method:ident )) => {{
        let v = $s.$method() as f64;
        ::core::option::Option::Some((v, v))
    }};
    ($s:ident, $name:ident $( ( $( $arg:tt )* ) )?) => {
        ::core::option::Option::None
    };
}

impl PropInfo {
    pub const fn new(name: &'static str, kind: PropKind, category: &'static str) -> Self {
        Self { name, kind, category, read_only: false, runtime: false, rust_type: "", event_arg: crate::EventArg::Unknown, limits: PropLimits::NONE }
    }

    /// A faixa do valor (veja [`PropLimits`]).
    pub const fn limits(mut self, limits: PropLimits) -> Self {
        self.limits = limits;
        self
    }

    /// O tipo Rust do enum (veja [`PropInfo::rust_type`]): o último nome do caminho
    /// (`crate::Align` → `Align`).
    pub const fn rust_type(mut self, name: &'static str) -> Self {
        self.rust_type = name;
        self
    }

    /// O que o evento leva (`EventArg::None`: nada; veja [`crate::EventValue`]).
    pub const fn event_arg(mut self, arg: crate::EventArg) -> Self {
        self.event_arg = arg;
        self
    }

    pub const fn read_only(mut self) -> Self {
        self.read_only = true;
        self
    }

    pub const fn runtime(mut self) -> Self {
        self.runtime = true;
        self
    }
}

/// Valor de uma propriedade.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum PropValue {
    #[default]
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Color(Color),
    Enum(String),
    Set(Vec<String>),
    /// Uma lista de textos (os itens de um `ComboBox`).
    List(Vec<String>),
    Bounds(Bounds),
    Component(Option<ComponentId>),
    Event(Option<String>),
}

impl PropValue {
    pub fn kind_name(&self) -> &'static str {
        match self {
            PropValue::Null => "null",
            PropValue::Bool(_) => "bool",
            PropValue::Int(_) => "int",
            PropValue::Float(_) => "float",
            PropValue::String(_) => "string",
            PropValue::Color(_) => "color",
            PropValue::Enum(_) => "enum",
            PropValue::Set(_) => "set",
            PropValue::List(_) => "list",
            PropValue::Bounds(_) => "bounds",
            PropValue::Component(_) => "component",
            PropValue::Event(_) => "event",
        }
    }

    pub fn to_bool(&self) -> Result<bool> {
        match self {
            PropValue::Bool(b) => Ok(*b),
            _ => Err(Error::type_mismatch("bool", self)),
        }
    }

    pub fn to_i64(&self) -> Result<i64> {
        match self {
            PropValue::Int(v) => Ok(*v),
            PropValue::Float(v) if v.fract() == 0.0 => Ok(*v as i64),
            _ => Err(Error::type_mismatch("int", self)),
        }
    }

    pub fn to_f64(&self) -> Result<f64> {
        match self {
            PropValue::Float(v) => Ok(*v),
            PropValue::Int(v) => Ok(*v as f64),
            _ => Err(Error::type_mismatch("float", self)),
        }
    }

    pub fn to_f32(&self) -> Result<f32> {
        // Um `f64` finito além do `f32` vira o maior `f32`, não infinito (N7 da auditoria).
        self.to_f64().map(|v| if v.is_finite() { v.clamp(-f32::MAX as f64, f32::MAX as f64) as f32 } else { v as f32 })
    }

    pub fn to_str(&self) -> Result<&str> {
        match self {
            PropValue::String(s) | PropValue::Enum(s) => Ok(s),
            _ => Err(Error::type_mismatch("string", self)),
        }
    }

    /// Os itens de uma lista. Aceita também o texto (veja [`list_from_text`]) e, com `Null`,
    /// nenhum item.
    pub fn to_list(&self) -> Result<Vec<String>> {
        match self {
            PropValue::List(items) | PropValue::Set(items) => Ok(items.clone()),
            PropValue::String(s) => Ok(list_from_text(s)),
            PropValue::Null => Ok(Vec::new()),
            _ => Err(Error::type_mismatch("list", self)),
        }
    }

    /// Aceita uma cor ou um texto `#RRGGBB[AA]`.
    pub fn to_color(&self) -> Result<Color> {
        match self {
            PropValue::Color(c) => Ok(*c),
            PropValue::String(s) => s.parse(),
            _ => Err(Error::type_mismatch("color", self)),
        }
    }

    /// Aceita `Bounds` ou um número (o mesmo valor nos quatro lados).
    /// Aceita também o texto, como no JSON: `"8"` (todos), `"16, 12"` (horizontal, vertical)
    /// ou `"12, 4, 12, 0"` (esquerda, cima, direita, baixo); vírgula ou espaço separam. É como
    /// o acesso tipado das linguagens manda `margins` e `padding`.
    pub fn to_bounds(&self) -> Result<Bounds> {
        match self {
            PropValue::Bounds(b) => Ok(*b),
            PropValue::Int(_) | PropValue::Float(_) => Ok(Bounds::all(self.to_f32()?)),
            PropValue::String(s) => {
                let numbers: Option<Vec<f32>> = s.split([',', ' ', ';']).filter(|p| !p.trim().is_empty()).map(|p| p.trim().parse::<f32>().ok()).collect();
                match numbers.as_deref() {
                    Some([all]) => Ok(Bounds::all(*all)),
                    Some([h, v]) => Ok(Bounds::symmetric(*h, *v)),
                    Some([l, t, r, b]) => Ok(Bounds::new(*l, *t, *r, *b)),
                    _ => Err(Error::invalid(format!("margens inválidas '{s}'; use 1, 2 (h, v) ou 4 (esquerda, cima, direita, baixo) números"))),
                }
            }
            _ => Err(Error::type_mismatch("bounds", self)),
        }
    }

    /// Aceita o nome do valor (como `Enum` ou `String`).
    pub fn to_enum<T: PropEnum>(&self) -> Result<T> {
        let name = match self {
            PropValue::Enum(s) | PropValue::String(s) => s,
            _ => return Err(Error::type_mismatch("enum", self)),
        };
        T::from_name(name).ok_or_else(|| {
            Error::invalid(format!("valor '{name}' inválido; use um de: {}", T::NAMES.join(", ")))
        })
    }

    /// Aceita uma lista de nomes ou um texto separado por vírgulas (`"left,right"`).
    pub fn to_anchors(&self) -> Result<Anchors> {
        let parsed = match self {
            PropValue::Set(names) => Anchors::from_names(names),
            PropValue::String(s) | PropValue::Enum(s) => {
                Anchors::from_names(s.split(',').map(str::trim).filter(|p| !p.is_empty()))
            }
            _ => return Err(Error::type_mismatch("set", self)),
        };
        parsed.ok_or_else(|| {
            Error::invalid(format!("âncoras inválidas; use: {}", Anchors::NAMES.join(", ")))
        })
    }

    pub fn to_component(&self) -> Result<Option<ComponentId>> {
        match self {
            PropValue::Component(c) => Ok(*c),
            PropValue::Null => Ok(None),
            _ => Err(Error::type_mismatch("component", self)),
        }
    }

    /// Nome do handler de um evento (`None` desliga o evento).
    pub fn to_event(&self) -> Result<Option<String>> {
        match self {
            PropValue::Event(e) => Ok(e.clone()),
            PropValue::String(s) => Ok((!s.is_empty()).then(|| s.clone())),
            PropValue::Null => Ok(None),
            _ => Err(Error::type_mismatch("event", self)),
        }
    }
}

/// Os itens de uma lista que veio como texto: o array do JSON (`["Fone; USB", "Caixa"]`), que é
/// como ela é gravada. O texto antigo, com `;` ou uma linha por item, ainda é convertido (só até
/// 30/12/2026: veja docs/ajustes-pendentes.md). Vazio: nenhum item.
pub fn list_from_text(text: &str) -> Vec<String> {
    let array = text.trim();
    if array.starts_with('[') && array.ends_with(']') {
        if let Some(items) = crate::system_state::parse_strings(array) {
            return items;
        }
    }
    if text.is_empty() {
        return Vec::new();
    }
    let items: Vec<&str> = text.split([';', '\n']).map(|s| s.trim_end_matches('\r')).collect();
    // `a; b; c`: o espaço é do separador. Só em alguns, é do item (um recuo).
    let spaced = items.len() > 1 && items[1..].iter().all(|s| s.starts_with(' '));
    items.iter().enumerate().map(|(i, s)| if spaced && i > 0 { s[1..].to_string() } else { s.to_string() }).collect()
}

/// A lista como texto: o array do JSON, que o [`list_from_text`] lê de volta.
pub fn list_to_text(items: &[String]) -> String {
    crate::system_state::strings_json(items)
}

/// A lista numa linha que uma pessoa edita (o Inspetor): os itens separados por `; ` ou, com um
/// item que tem `;`, o array do JSON.
pub fn list_to_line(items: &[String]) -> String {
    if items.iter().any(|i| i.contains(';') || i.trim() != i) || items.first().is_some_and(|i| i.is_empty() || i.starts_with('[')) { list_to_text(items) } else { items.join("; ") }
}

/// O que a pessoa escreveu na linha do [`list_to_line`].
pub fn list_from_line(line: &str) -> Vec<String> {
    let line = line.trim();
    if line.is_empty() {
        return Vec::new();
    }
    match crate::system_state::parse_strings(line) {
        Some(items) => items,
        None => line.split(';').map(|i| i.trim().to_string()).collect(),
    }
}

/// Uma lista de textos a partir de qualquer coisa que dê textos: `texts(["Dia", "Mês"])`.
pub fn texts<S: Into<String>>(items: impl IntoIterator<Item = S>) -> Vec<String> {
    items.into_iter().map(Into::into).collect()
}

impl From<Vec<String>> for PropValue {
    fn from(v: Vec<String>) -> Self {
        PropValue::List(v)
    }
}

impl From<&[&str]> for PropValue {
    fn from(v: &[&str]) -> Self {
        PropValue::List(texts(v.iter().copied()))
    }
}

impl<const N: usize> From<[&str; N]> for PropValue {
    fn from(v: [&str; N]) -> Self {
        PropValue::List(texts(v))
    }
}

impl From<bool> for PropValue {
    fn from(v: bool) -> Self {
        PropValue::Bool(v)
    }
}

impl From<i32> for PropValue {
    fn from(v: i32) -> Self {
        PropValue::Int(v as i64)
    }
}

impl From<i64> for PropValue {
    fn from(v: i64) -> Self {
        PropValue::Int(v)
    }
}

impl From<u32> for PropValue {
    fn from(v: u32) -> Self {
        PropValue::Int(v as i64)
    }
}

impl From<f32> for PropValue {
    fn from(v: f32) -> Self {
        PropValue::Float(v as f64)
    }
}

impl From<f64> for PropValue {
    fn from(v: f64) -> Self {
        PropValue::Float(v)
    }
}

impl From<&str> for PropValue {
    fn from(v: &str) -> Self {
        PropValue::String(v.to_string())
    }
}

impl From<String> for PropValue {
    fn from(v: String) -> Self {
        PropValue::String(v)
    }
}

impl From<Color> for PropValue {
    fn from(v: Color) -> Self {
        PropValue::Color(v)
    }
}

impl From<Bounds> for PropValue {
    fn from(v: Bounds) -> Self {
        PropValue::Bounds(v)
    }
}

impl From<Anchors> for PropValue {
    fn from(v: Anchors) -> Self {
        PropValue::Set(v.names())
    }
}

impl From<ComponentId> for PropValue {
    fn from(v: ComponentId) -> Self {
        PropValue::Component(Some(v))
    }
}

impl From<Option<ComponentId>> for PropValue {
    fn from(v: Option<ComponentId>) -> Self {
        PropValue::Component(v)
    }
}

impl From<crate::align::Align> for PropValue {
    fn from(v: crate::align::Align) -> Self {
        PropValue::enum_value(v)
    }
}

impl PropValue {
    /// Valor de enum a partir de qualquer [`PropEnum`].
    pub fn enum_value<T: PropEnum>(v: T) -> Self {
        PropValue::Enum(v.name().to_string())
    }
}

/// Tipo que pode ser campo de uma propriedade publicada (usado pelo [`properties!`]).
pub trait PropType: Sized {
    const KIND: PropKind;
    fn to_value(&self) -> PropValue;
    fn from_value(value: PropValue) -> Result<Self>;
}

impl PropType for bool {
    const KIND: PropKind = PropKind::Bool;
    fn to_value(&self) -> PropValue {
        PropValue::Bool(*self)
    }
    fn from_value(value: PropValue) -> Result<Self> {
        value.to_bool()
    }
}

impl PropType for i64 {
    const KIND: PropKind = PropKind::Int;
    fn to_value(&self) -> PropValue {
        PropValue::Int(*self)
    }
    fn from_value(value: PropValue) -> Result<Self> {
        value.to_i64()
    }
}

macro_rules! int_prop {
    ($($t:ty),*) => {$(
        impl PropType for $t {
            const KIND: PropKind = PropKind::Int;
            fn to_value(&self) -> PropValue {
                PropValue::Int(*self as i64)
            }
            fn from_value(value: PropValue) -> Result<Self> {
                let v = value.to_i64()?;
                <$t>::try_from(v).map_err(|_| Error::invalid(format!("valor {v} fora do intervalo")))
            }
        }
    )*};
}

int_prop!(i32, u32, usize);

impl PropType for f32 {
    const KIND: PropKind = PropKind::Float;
    fn to_value(&self) -> PropValue {
        PropValue::Float(*self as f64)
    }
    fn from_value(value: PropValue) -> Result<Self> {
        value.to_f32()
    }
}

impl PropType for f64 {
    const KIND: PropKind = PropKind::Float;
    fn to_value(&self) -> PropValue {
        PropValue::Float(*self)
    }
    fn from_value(value: PropValue) -> Result<Self> {
        value.to_f64()
    }
}

impl PropType for String {
    const KIND: PropKind = PropKind::String;
    fn to_value(&self) -> PropValue {
        PropValue::String(self.clone())
    }
    fn from_value(value: PropValue) -> Result<Self> {
        value.to_str().map(str::to_string)
    }
}

impl PropType for Vec<String> {
    const KIND: PropKind = PropKind::List;
    fn to_value(&self) -> PropValue {
        PropValue::List(self.clone())
    }
    fn from_value(value: PropValue) -> Result<Self> {
        value.to_list()
    }
}

impl PropType for Color {
    const KIND: PropKind = PropKind::Color;
    fn to_value(&self) -> PropValue {
        PropValue::Color(*self)
    }
    fn from_value(value: PropValue) -> Result<Self> {
        value.to_color()
    }
}

impl PropType for Bounds {
    const KIND: PropKind = PropKind::Bounds;
    fn to_value(&self) -> PropValue {
        PropValue::Bounds(*self)
    }
    fn from_value(value: PropValue) -> Result<Self> {
        value.to_bounds()
    }
}

impl PropType for Anchors {
    const KIND: PropKind = PropKind::Set(&Anchors::NAMES);
    fn to_value(&self) -> PropValue {
        (*self).into()
    }
    fn from_value(value: PropValue) -> Result<Self> {
        value.to_anchors()
    }
}

/// `None` = usar o valor do tema. `Null` (ou texto vazio) volta para `None`.
impl PropType for Option<f32> {
    const KIND: PropKind = PropKind::Float;
    fn to_value(&self) -> PropValue {
        self.map_or(PropValue::Null, |v| PropValue::Float(v as f64))
    }
    fn from_value(value: PropValue) -> Result<Self> {
        match value {
            PropValue::Null => Ok(None),
            v => v.to_f32().map(Some),
        }
    }
}

/// `None` = o do tema (o raio do estilo). Número, `[h, v]` ou `[a, b, c, d]`.
impl PropType for Option<Bounds> {
    const KIND: PropKind = PropKind::Bounds;
    fn to_value(&self) -> PropValue {
        self.map_or(PropValue::Null, PropValue::Bounds)
    }
    fn from_value(value: PropValue) -> Result<Self> {
        match value {
            PropValue::Null => Ok(None),
            v => v.to_bounds().map(Some),
        }
    }
}

/// `None` = usar a cor do tema. `Null` (ou texto vazio) volta para `None`.
impl PropType for Option<Color> {
    const KIND: PropKind = PropKind::Color;
    fn to_value(&self) -> PropValue {
        self.map_or(PropValue::Null, PropValue::Color)
    }
    fn from_value(value: PropValue) -> Result<Self> {
        match value {
            PropValue::Null => Ok(None),
            PropValue::String(s) if s.is_empty() => Ok(None),
            v => v.to_color().map(Some),
        }
    }
}

/// `None` = sem sombra (a do tema, se houver). Texto: `"0 4 12 #00000040"`.
impl PropType for Option<crate::canvas::Shadow> {
    const KIND: PropKind = PropKind::Shadow;
    fn to_value(&self) -> PropValue {
        self.map_or(PropValue::Null, |s| PropValue::String(s.to_spec()))
    }
    fn from_value(value: PropValue) -> Result<Self> {
        match value {
            PropValue::Null => Ok(None),
            v => {
                let text = v.to_str()?;
                // Vazio: a sombra do tema. `none`: nenhuma, nem a do tema.
                if text.trim().is_empty() {
                    return Ok(None);
                }
                crate::canvas::Shadow::parse(text)
                    .map(Some)
                    .ok_or_else(|| Error::invalid(format!("sombra inválida: '{text}'; use \"dx dy desfoque [espalhamento] #cor\"")))
            }
        }
    }
}

/// Referência a outro componente.
impl PropType for Option<ComponentId> {
    const KIND: PropKind = PropKind::Component;
    fn to_value(&self) -> PropValue {
        PropValue::Component(*self)
    }
    fn from_value(value: PropValue) -> Result<Self> {
        value.to_component()
    }
}

impl<T: PropEnum> PropType for T {
    const KIND: PropKind = PropKind::Enum(T::NAMES);
    fn to_value(&self) -> PropValue {
        PropValue::enum_value(*self)
    }
    fn from_value(value: PropValue) -> Result<Self> {
        value.to_enum()
    }
}

/// Publica campos como propriedades, gerando `props`, `get_prop` e `set_prop` de um
/// [`Component`](crate::Component). Use dentro do `impl Component for ...`.
///
/// O nome da propriedade é o nome do campo. O tipo dela vem do tipo do campo; para trocar
/// o editor na IDE, use `as`: `giro: f32 as Angle`, `tempo: f32 as Duration`.
///
/// A faixa de um número vai entre colchetes, depois do tipo (veja [`PropLimits`]):
/// `lados: u32 [min(3.0), max(1000.0)]`, `item_index: i64 [index(count)]` (o método que conta a
/// lista), `value: f64 [between(min, max)]` (dois campos), `[read(metodo)]` (a leitura é o que o
/// método devolve) e `reject` (recusa com erro em vez de cortar). Vale também nos `computed:`
/// (só `min`, `max` e `reject`).
///
/// Seções opcionais, separadas por `;`:
/// - `events:` eventos próprios da classe (os comuns, como `on_click`, já existem em
///   todo controle);
/// - `on_set:` método `fn(&mut self, name: &str)` chamado depois que uma propriedade é
///   gravada (para manter outros dados em sincronia).
///
/// ```
/// use aylis_core::*;
///
/// #[derive(Default)]
/// struct Gauge { base: ControlBase, value: f32, caption: String, color: Option<Color> }
///
/// impl Component for Gauge {
///     fn class_name(&self) -> &'static str { "Gauge" }
///     fn control(&self) -> Option<&ControlBase> { Some(&self.base) }
///     fn control_mut(&mut self) -> Option<&mut ControlBase> { Some(&mut self.base) }
///
///     properties! {
///         value: f32 => "Data",
///         caption: String => "Appearance",
///         color: Option<Color> => "Appearance";
///         events: on_change
///     }
/// }
///
/// let mut ui = Ui::new();
/// let g = ui.add_root(Gauge::default());
/// ui.set_prop(g, "value", 42).unwrap();
/// assert_eq!(ui.get::<Gauge>(g).unwrap().value, 42.0);
/// assert!(ui.prop_info(g, "on_change").is_some());
/// ```
#[macro_export]
macro_rules! properties {
    (
        $( $field:ident : $ty:ty $( as $kind:ident $( ( $karg:expr ) )? )? $( [ $( $lim:ident $( ( $( $larg:tt )* ) )? ),* $(,)? ] )? => $category:literal ),* $(,)?
        $( ; events: $( $event:ident $( : $ety:ty )? ),* $(,)? )?
        $( ; computed: $( $cname:ident : $cty:ty $( as $ckind:ident $( ( $ckarg:expr ) )? )? $( [ $( $clim:ident $( ( $( $clarg:tt )* ) )? ),* $(,)? ] )? => $cget:ident / $cset:ident ),* $(,)? )?
        $( ; on_set: $hook:ident )?
    ) => {
        fn props(&self) -> &'static [$crate::PropInfo] {
            const PROPS: &[$crate::PropInfo] = &[
                $( $crate::PropInfo::new(
                    stringify!($field),
                    $crate::prop::kind_or(<$ty as $crate::prop::PropType>::KIND, &[$( $crate::PropKind::$kind $( ($karg) )? )?]),
                    $category,
                ).rust_type(stringify!($ty))
                 .limits({
                     #[allow(unused_mut)]
                     let mut l = $crate::PropLimits::NONE;
                     $( $( l = $crate::__prop_limit_static!(l, $lim $( ( $( $larg )* ) )?); )* )?
                     l
                 }), )*
                $( $( $crate::PropInfo::new(stringify!($event), $crate::PropKind::Event, "Events")
                    $( .event_arg(<$ety as $crate::EventValue>::ARG).rust_type(stringify!($ety)) )?, )* )?
                $( $( $crate::PropInfo::new(
                    stringify!($cname),
                    $crate::prop::kind_or(<$cty as $crate::prop::PropType>::KIND, &[$( $crate::PropKind::$ckind $( ($ckarg) )? )?]),
                    "Runtime",
                ).runtime().rust_type(stringify!($cty))
                 .limits({
                     #[allow(unused_mut)]
                     let mut l = $crate::PropLimits::NONE;
                     $( $( l = $crate::__prop_limit_static!(l, $clim $( ( $( $clarg )* ) )?); )* )?
                     l
                 }), )* )?
            ];
            PROPS
        }

        fn get_prop(&self, name: &str) -> ::core::option::Option<$crate::PropValue> {
            match name {
                $( stringify!($field) => ::core::option::Option::Some($crate::prop::limit_read(
                    $crate::prop::PropType::to_value(&self.$field),
                    &[ $( $( $crate::__prop_limit_range!(self, $lim $( ( $( $larg )* ) )?) ),* )? ],
                )), )*
                $( $( stringify!($cname) => ::core::option::Option::Some($crate::prop::PropType::to_value(&self.$cget())), )* )?
                _ => ::core::option::Option::None,
            }
        }

        fn set_prop(&mut self, name: &str, value: $crate::PropValue) -> $crate::Result<()> {
            match name {
                $( stringify!($field) => {
                    self.$field = <$ty as $crate::prop::PropType>::from_value(value)?;
                } )*
                $( $( stringify!($cname) => {
                    let v: $cty = <$cty as $crate::prop::PropType>::from_value(value)?;
                    self.$cset(v);
                } )* )?
                _ => return ::core::result::Result::Err($crate::Error::UnknownProperty(name.to_string())),
            }
            $( self.$hook(name); )?
            ::core::result::Result::Ok(())
        }
    };
}
