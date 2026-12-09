//! Os componentes dos forms com as propriedades tipadas e a struct de cada form, com os
//! componentes resolvidos ao abrir (`self.edtNome.set_text(ui, ...)`).
//! Gerado pela IDE do Aylis a cada "Gerar código": não edite.

#![allow(non_snake_case, dead_code, unused_imports, clippy::too_many_arguments)]

use aylis::prelude::handles::{self, Handle};
use aylis::prelude::{ComponentId, PropValue, Ui};

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonStyle {
    #[default]
    Default,
    Accent,
    Danger,
    Elevated,
    Fab,
    FabExtended,
    Flat,
    Ghost,
    Glass,
    GlassProminent,
    Glossy,
    Icon,
    IconFilled,
    IconOutlined,
    IconTonal,
    Info,
    Link,
    Negative,
    Outline,
    Pill,
    Positive,
    Push,
    Reveal,
    Round,
    Rounded,
    Secondary,
    Success,
    Text,
    Tonal,
    Unelevated,
    Warning,
}

impl aylis::prelude::PropEnum for ButtonStyle {
    const NAMES: &'static [&'static str] = &["", "accent", "danger", "elevated", "fab", "fab_extended", "flat", "ghost", "glass", "glass_prominent", "glossy", "icon", "icon_filled", "icon_outlined", "icon_tonal", "info", "link", "negative", "outline", "pill", "positive", "push", "reveal", "round", "rounded", "secondary", "success", "text", "tonal", "unelevated", "warning"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Accent, Self::Danger, Self::Elevated, Self::Fab, Self::FabExtended, Self::Flat, Self::Ghost, Self::Glass, Self::GlassProminent, Self::Glossy, Self::Icon, Self::IconFilled, Self::IconOutlined, Self::IconTonal, Self::Info, Self::Link, Self::Negative, Self::Outline, Self::Pill, Self::Positive, Self::Push, Self::Reveal, Self::Round, Self::Rounded, Self::Secondary, Self::Success, Self::Text, Self::Tonal, Self::Unelevated, Self::Warning].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CheckBoxStyle {
    #[default]
    Default,
    Round,
}

impl aylis::prelude::PropEnum for CheckBoxStyle {
    const NAMES: &'static [&'static str] = &["", "round"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Round].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ColumnSpecKind {
    #[default]
    Text,
    Icon,
    Image,
}

impl aylis::prelude::PropEnum for ColumnSpecKind {
    const NAMES: &'static [&'static str] = &["text", "icon", "image"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Text, Self::Icon, Self::Image].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DataGridStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for DataGridStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EditStyle {
    #[default]
    Default,
    Filled,
    Flat,
    Outlined,
    Search,
}

impl aylis::prelude::PropEnum for EditStyle {
    const NAMES: &'static [&'static str] = &["", "filled", "flat", "outlined", "search"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Filled, Self::Flat, Self::Outlined, Self::Search].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FormStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for FormStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridTotalFunction {
    #[default]
    Sum,
    Avg,
    Min,
    Max,
    Count,
}

impl aylis::prelude::PropEnum for GridTotalFunction {
    const NAMES: &'static [&'static str] = &["sum", "avg", "min", "max", "count"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Sum, Self::Avg, Self::Min, Self::Max, Self::Count].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GroupBoxStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for GroupBoxStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LabelStyle {
    #[default]
    Default,
    Caption,
    Error,
    Heading,
    Kbd,
    Link,
    Mono,
    Muted,
    Title,
}

impl aylis::prelude::PropEnum for LabelStyle {
    const NAMES: &'static [&'static str] = &["", "caption", "error", "heading", "kbd", "link", "mono", "muted", "title"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Caption, Self::Error, Self::Heading, Self::Kbd, Self::Link, Self::Mono, Self::Muted, Self::Title].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LayoutStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for LayoutStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PanelStyle {
    #[default]
    Default,
    Appbar,
    Card,
    Filled,
    Flat,
    Glass,
    Outlined,
    Overlay,
    Reveal,
    Sidebar,
}

impl aylis::prelude::PropEnum for PanelStyle {
    const NAMES: &'static [&'static str] = &["", "appbar", "card", "filled", "flat", "glass", "outlined", "overlay", "reveal", "sidebar"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Appbar, Self::Card, Self::Filled, Self::Flat, Self::Glass, Self::Outlined, Self::Overlay, Self::Reveal, Self::Sidebar].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SplitterStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for SplitterStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThemeName {
    #[default]
    Default,
    AylisLight,
    AylisDark,
    Material3Light,
    Material3Dark,
    Material2Light,
    Material2Dark,
    Android7Light,
    Android7Dark,
    IOS26Light,
    IOS26Dark,
    IOS13Light,
    IOS13Dark,
    IOS7Light,
    WinUI3Light,
    WinUI3Dark,
    Windows11Light,
    Windows11Dark,
    Windows10Light,
    Windows10Dark,
    Win32,
    Windows7,
    WindowsPhoneDark,
    WindowsPhoneLight,
    Vuetify3Light,
    Vuetify3Dark,
    Bootstrap5Light,
    Bootstrap5Dark,
    ShadcnUiLight,
    ShadcnUiDark,
    AntDesign5Light,
    AntDesign5Dark,
    ChakraUILight,
    ChakraUIDark,
    Quasar2Light,
    Quasar2Dark,
}

impl aylis::prelude::PropEnum for ThemeName {
    const NAMES: &'static [&'static str] = &["", "Aylis Light", "Aylis Dark", "Material 3 Light", "Material 3 Dark", "Material 2 Light", "Material 2 Dark", "Android 7 Light", "Android 7 Dark", "iOS 26 Light", "iOS 26 Dark", "iOS 13 Light", "iOS 13 Dark", "iOS 7 Light", "WinUI 3 Light", "WinUI 3 Dark", "Windows 11 Light", "Windows 11 Dark", "Windows 10 Light", "Windows 10 Dark", "Win32", "Windows 7", "Windows Phone Dark", "Windows Phone Light", "Vuetify 3 Light", "Vuetify 3 Dark", "Bootstrap 5 Light", "Bootstrap 5 Dark", "shadcn/ui Light", "shadcn/ui Dark", "Ant Design 5 Light", "Ant Design 5 Dark", "Chakra UI Light", "Chakra UI Dark", "Quasar 2 Light", "Quasar 2 Dark"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::AylisLight, Self::AylisDark, Self::Material3Light, Self::Material3Dark, Self::Material2Light, Self::Material2Dark, Self::Android7Light, Self::Android7Dark, Self::IOS26Light, Self::IOS26Dark, Self::IOS13Light, Self::IOS13Dark, Self::IOS7Light, Self::WinUI3Light, Self::WinUI3Dark, Self::Windows11Light, Self::Windows11Dark, Self::Windows10Light, Self::Windows10Dark, Self::Win32, Self::Windows7, Self::WindowsPhoneDark, Self::WindowsPhoneLight, Self::Vuetify3Light, Self::Vuetify3Dark, Self::Bootstrap5Light, Self::Bootstrap5Dark, Self::ShadcnUiLight, Self::ShadcnUiDark, Self::AntDesign5Light, Self::AntDesign5Dark, Self::ChakraUILight, Self::ChakraUIDark, Self::Quasar2Light, Self::Quasar2Dark].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnSpec {
    pub field: String,
    pub title: String,
    pub hint: String,
    pub width: Option<f64>,
    pub read_only: bool,
    pub color: Option<aylis::prelude::Color>,
    pub text_color: Option<aylis::prelude::Color>,
    pub kind: ColumnSpecKind,
}

impl ColumnSpec {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            field: v.get("field").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            title: v.get("title").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            hint: v.get("hint").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            width: v.get("width").and_then(|x| x.as_f64()),
            read_only: v.get("read_only").and_then(|x| x.as_bool()).unwrap_or_default(),
            color: v.get("color").and_then(|x| x.as_str()).and_then(aylis::prelude::Color::from_hex),
            text_color: v.get("text_color").and_then(|x| x.as_str()).and_then(aylis::prelude::Color::from_hex),
            kind: v.get("kind").and_then(|x| x.as_str()).and_then(<ColumnSpecKind as aylis::prelude::PropEnum>::from_name).or_else(|| <ColumnSpecKind as aylis::prelude::PropEnum>::from_index(0)).expect("enum"),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("field".into(), aylis::json::serde_json::Value::from(self.field.clone()));
        m.insert("title".into(), aylis::json::serde_json::Value::from(self.title.clone()));
        m.insert("hint".into(), aylis::json::serde_json::Value::from(self.hint.clone()));
        if let Some(x) = self.width {
            m.insert("width".into(), aylis::json::serde_json::Value::from(x));
        }
        m.insert("read_only".into(), aylis::json::serde_json::Value::from(self.read_only));
        if let Some(x) = self.color {
            m.insert("color".into(), aylis::json::serde_json::Value::from(x.to_hex()));
        }
        if let Some(x) = self.text_color {
            m.insert("text_color".into(), aylis::json::serde_json::Value::from(x.to_hex()));
        }
        m.insert("kind".into(), aylis::json::serde_json::Value::from(aylis::prelude::PropEnum::name(self.kind)));
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for ColumnSpec {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct FilterParam {
    pub name: String,
    pub value: String,
}

impl FilterParam {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            name: v.get("name").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            value: v.get("value").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("name".into(), aylis::json::serde_json::Value::from(self.name.clone()));
        m.insert("value".into(), aylis::json::serde_json::Value::from(self.value.clone()));
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for FilterParam {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct GridTotal {
    pub field: String,
    pub function: GridTotalFunction,
}

impl GridTotal {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            field: v.get("field").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            function: v.get("function").and_then(|x| x.as_str()).and_then(<GridTotalFunction as aylis::prelude::PropEnum>::from_name).or_else(|| <GridTotalFunction as aylis::prelude::PropEnum>::from_index(0)).expect("enum"),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("field".into(), aylis::json::serde_json::Value::from(self.field.clone()));
        m.insert("function".into(), aylis::json::serde_json::Value::from(aylis::prelude::PropEnum::name(self.function)));
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for GridTotal {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct IndexDef {
    pub name: String,
    pub fields: String,
}

impl IndexDef {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            name: v.get("name").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            fields: v.get("fields").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("name".into(), aylis::json::serde_json::Value::from(self.name.clone()));
        m.insert("fields".into(), aylis::json::serde_json::Value::from(self.fields.clone()));
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for IndexDef {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct MasterField {
    pub field: String,
    pub master_field: String,
}

impl MasterField {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            field: v.get("field").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            master_field: v.get("master_field").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("field".into(), aylis::json::serde_json::Value::from(self.field.clone()));
        m.insert("master_field".into(), aylis::json::serde_json::Value::from(self.master_field.clone()));
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for MasterField {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}
include!("components/classes/Button.rs");
include!("components/classes/CheckBox.rs");
include!("components/classes/ClientDataSet.rs");
include!("components/classes/DataGrid.rs");
include!("components/classes/DataSource.rs");
include!("components/classes/Edit.rs");
include!("components/classes/Field.rs");
include!("components/classes/Form.rs");
include!("components/classes/GroupBox.rs");
include!("components/classes/Label.rs");
include!("components/classes/Layout.rs");
include!("components/classes/Panel.rs");
include!("components/classes/Splitter.rs");
include!("components/forms/principal.rs");
include!("components/forms/rh_rh_funcionarios_cad.rs");
include!("components/forms/rh_rh_funcionarios_lista.rs");
include!("components/forms/rh_rh_funcionarios_consulta.rs");
include!("components/forms/rh_rh_funcionarios_hist.rs");
include!("components/forms/rh_rh_cargos_cad.rs");
include!("components/forms/rh_rh_cargos_lista.rs");
include!("components/forms/rh_rh_cargos_consulta.rs");
include!("components/forms/rh_rh_cargos_hist.rs");
include!("components/forms/rh_rh_departamentos_cad.rs");
include!("components/forms/rh_rh_departamentos_lista.rs");
include!("components/forms/rh_rh_departamentos_consulta.rs");
include!("components/forms/rh_rh_departamentos_hist.rs");
include!("components/forms/rh_rh_centros_de_custo_cad.rs");
include!("components/forms/rh_rh_centros_de_custo_lista.rs");
include!("components/forms/rh_rh_centros_de_custo_consulta.rs");
include!("components/forms/rh_rh_centros_de_custo_hist.rs");
include!("components/forms/rh_rh_sindicatos_cad.rs");
include!("components/forms/rh_rh_sindicatos_lista.rs");
include!("components/forms/rh_rh_sindicatos_consulta.rs");
include!("components/forms/rh_rh_sindicatos_hist.rs");
include!("components/forms/rh_rh_beneficios_cad.rs");
include!("components/forms/rh_rh_beneficios_lista.rs");
include!("components/forms/rh_rh_beneficios_consulta.rs");
include!("components/forms/rh_rh_beneficios_hist.rs");
include!("components/forms/rh_rh_planos_de_saude_cad.rs");
include!("components/forms/rh_rh_planos_de_saude_lista.rs");
include!("components/forms/rh_rh_planos_de_saude_consulta.rs");
include!("components/forms/rh_rh_planos_de_saude_hist.rs");
include!("components/forms/rh_rh_escalas_de_trabalho_cad.rs");
include!("components/forms/rh_rh_escalas_de_trabalho_lista.rs");
include!("components/forms/rh_rh_escalas_de_trabalho_consulta.rs");
include!("components/forms/rh_rh_escalas_de_trabalho_hist.rs");
include!("components/forms/rh_rh_turnos_cad.rs");
include!("components/forms/rh_rh_turnos_lista.rs");
include!("components/forms/rh_rh_turnos_consulta.rs");
include!("components/forms/rh_rh_turnos_hist.rs");
include!("components/forms/rh_rh_feriados_cad.rs");
include!("components/forms/rh_rh_feriados_lista.rs");
include!("components/forms/rh_rh_feriados_consulta.rs");
include!("components/forms/rh_rh_feriados_hist.rs");
include!("components/forms/rh_rh_cursos_cad.rs");
include!("components/forms/rh_rh_cursos_lista.rs");
include!("components/forms/rh_rh_cursos_consulta.rs");
include!("components/forms/rh_rh_cursos_hist.rs");
include!("components/forms/rh_rh_instrutores_cad.rs");
include!("components/forms/rh_rh_instrutores_lista.rs");
include!("components/forms/rh_rh_instrutores_consulta.rs");
include!("components/forms/rh_rh_instrutores_hist.rs");
include!("components/forms/rh_rh_competencias_cad.rs");
include!("components/forms/rh_rh_competencias_lista.rs");
include!("components/forms/rh_rh_competencias_consulta.rs");
include!("components/forms/rh_rh_competencias_hist.rs");
include!("components/forms/rh_rh_niveis_salariais_cad.rs");
include!("components/forms/rh_rh_niveis_salariais_lista.rs");
include!("components/forms/rh_rh_niveis_salariais_consulta.rs");
include!("components/forms/rh_rh_niveis_salariais_hist.rs");
include!("components/forms/rh_rh_eventos_da_folha_cad.rs");
include!("components/forms/rh_rh_eventos_da_folha_lista.rs");
include!("components/forms/rh_rh_eventos_da_folha_consulta.rs");
include!("components/forms/rh_rh_eventos_da_folha_hist.rs");
include!("components/forms/rh_rh_tipos_de_afastamento_cad.rs");
include!("components/forms/rh_rh_tipos_de_afastamento_lista.rs");
include!("components/forms/rh_rh_tipos_de_afastamento_consulta.rs");
include!("components/forms/rh_rh_tipos_de_afastamento_hist.rs");
include!("components/forms/rh_rh_motivos_de_desligamento_cad.rs");
include!("components/forms/rh_rh_motivos_de_desligamento_lista.rs");
include!("components/forms/rh_rh_motivos_de_desligamento_consulta.rs");
include!("components/forms/rh_rh_motivos_de_desligamento_hist.rs");
include!("components/forms/rh_rh_bancos_de_horas_cad.rs");
include!("components/forms/rh_rh_bancos_de_horas_lista.rs");
include!("components/forms/rh_rh_bancos_de_horas_consulta.rs");
include!("components/forms/rh_rh_bancos_de_horas_hist.rs");
include!("components/forms/rh_rh_epis_cad.rs");
include!("components/forms/rh_rh_epis_lista.rs");
include!("components/forms/rh_rh_epis_consulta.rs");
include!("components/forms/rh_rh_epis_hist.rs");
include!("components/forms/rh_rh_exames_ocupacionais_cad.rs");
include!("components/forms/rh_rh_exames_ocupacionais_lista.rs");
include!("components/forms/rh_rh_exames_ocupacionais_consulta.rs");
include!("components/forms/rh_rh_exames_ocupacionais_hist.rs");
include!("components/forms/rh_rh_vagas_cad.rs");
include!("components/forms/rh_rh_vagas_lista.rs");
include!("components/forms/rh_rh_vagas_consulta.rs");
include!("components/forms/rh_rh_vagas_hist.rs");
include!("components/forms/rh_rh_admissoes_cad.rs");
include!("components/forms/rh_rh_admissoes_lista.rs");
include!("components/forms/rh_rh_admissoes_consulta.rs");
include!("components/forms/rh_rh_admissoes_hist.rs");
include!("components/forms/rh_rh_desligamentos_cad.rs");
include!("components/forms/rh_rh_desligamentos_lista.rs");
include!("components/forms/rh_rh_desligamentos_consulta.rs");
include!("components/forms/rh_rh_desligamentos_hist.rs");
include!("components/forms/rh_rh_ferias_cad.rs");
include!("components/forms/rh_rh_ferias_lista.rs");
include!("components/forms/rh_rh_ferias_consulta.rs");
include!("components/forms/rh_rh_ferias_hist.rs");
include!("components/forms/rh_rh_folhas_de_pagamento_cad.rs");
include!("components/forms/rh_rh_folhas_de_pagamento_lista.rs");
include!("components/forms/rh_rh_folhas_de_pagamento_consulta.rs");
include!("components/forms/rh_rh_folhas_de_pagamento_hist.rs");
include!("components/forms/rh_rh_adiantamentos_salariais_cad.rs");
include!("components/forms/rh_rh_adiantamentos_salariais_lista.rs");
include!("components/forms/rh_rh_adiantamentos_salariais_consulta.rs");
include!("components/forms/rh_rh_adiantamentos_salariais_hist.rs");
include!("components/forms/rh_rh_decimo_terceiro_cad.rs");
include!("components/forms/rh_rh_decimo_terceiro_lista.rs");
include!("components/forms/rh_rh_decimo_terceiro_consulta.rs");
include!("components/forms/rh_rh_decimo_terceiro_hist.rs");
include!("components/forms/rh_rh_rescisoes_cad.rs");
include!("components/forms/rh_rh_rescisoes_lista.rs");
include!("components/forms/rh_rh_rescisoes_consulta.rs");
include!("components/forms/rh_rh_rescisoes_hist.rs");
include!("components/forms/rh_rh_afastamentos_cad.rs");
include!("components/forms/rh_rh_afastamentos_lista.rs");
include!("components/forms/rh_rh_afastamentos_consulta.rs");
include!("components/forms/rh_rh_afastamentos_hist.rs");
include!("components/forms/rh_rh_avaliacoes_de_desempenho_cad.rs");
include!("components/forms/rh_rh_avaliacoes_de_desempenho_lista.rs");
include!("components/forms/rh_rh_avaliacoes_de_desempenho_consulta.rs");
include!("components/forms/rh_rh_avaliacoes_de_desempenho_hist.rs");
include!("components/forms/rh_rh_treinamentos_realizados_cad.rs");
include!("components/forms/rh_rh_treinamentos_realizados_lista.rs");
include!("components/forms/rh_rh_treinamentos_realizados_consulta.rs");
include!("components/forms/rh_rh_treinamentos_realizados_hist.rs");
include!("components/forms/rh_rh_requisicoes_de_pessoal_cad.rs");
include!("components/forms/rh_rh_requisicoes_de_pessoal_lista.rs");
include!("components/forms/rh_rh_requisicoes_de_pessoal_consulta.rs");
include!("components/forms/rh_rh_requisicoes_de_pessoal_hist.rs");
include!("components/forms/rh_rh_entregas_de_epi_cad.rs");
include!("components/forms/rh_rh_entregas_de_epi_lista.rs");
include!("components/forms/rh_rh_entregas_de_epi_consulta.rs");
include!("components/forms/rh_rh_entregas_de_epi_hist.rs");
include!("components/forms/rh_rh_exames_realizados_cad.rs");
include!("components/forms/rh_rh_exames_realizados_lista.rs");
include!("components/forms/rh_rh_exames_realizados_consulta.rs");
include!("components/forms/rh_rh_exames_realizados_hist.rs");
include!("components/forms/rh_rh_lancamentos_de_ponto_cad.rs");
include!("components/forms/rh_rh_lancamentos_de_ponto_lista.rs");
include!("components/forms/rh_rh_lancamentos_de_ponto_consulta.rs");
include!("components/forms/rh_rh_lancamentos_de_ponto_hist.rs");
include!("components/forms/rh_rh_horas_extras_cad.rs");
include!("components/forms/rh_rh_horas_extras_lista.rs");
include!("components/forms/rh_rh_horas_extras_consulta.rs");
include!("components/forms/rh_rh_horas_extras_hist.rs");
include!("components/forms/rh_rh_promocoes_cad.rs");
include!("components/forms/rh_rh_promocoes_lista.rs");
include!("components/forms/rh_rh_promocoes_consulta.rs");
include!("components/forms/rh_rh_promocoes_hist.rs");
include!("components/forms/rh_rh_transferencias_cad.rs");
include!("components/forms/rh_rh_transferencias_lista.rs");
include!("components/forms/rh_rh_transferencias_consulta.rs");
include!("components/forms/rh_rh_transferencias_hist.rs");
include!("components/forms/rh_rh_advertencias_cad.rs");
include!("components/forms/rh_rh_advertencias_lista.rs");
include!("components/forms/rh_rh_advertencias_consulta.rs");
include!("components/forms/rh_rh_advertencias_hist.rs");
include!("components/forms/rh_rh_recrutamentos_cad.rs");
include!("components/forms/rh_rh_recrutamentos_lista.rs");
include!("components/forms/rh_rh_recrutamentos_consulta.rs");
include!("components/forms/rh_rh_recrutamentos_hist.rs");
include!("components/forms/rh_rh_entrevistas_cad.rs");
include!("components/forms/rh_rh_entrevistas_lista.rs");
include!("components/forms/rh_rh_entrevistas_consulta.rs");
include!("components/forms/rh_rh_entrevistas_hist.rs");
include!("components/forms/rh_rh_reembolsos_cad.rs");
include!("components/forms/rh_rh_reembolsos_lista.rs");
include!("components/forms/rh_rh_reembolsos_consulta.rs");
include!("components/forms/rh_rh_reembolsos_hist.rs");
include!("components/forms/fin_fin_bancos_cad.rs");
include!("components/forms/fin_fin_bancos_lista.rs");
include!("components/forms/fin_fin_bancos_consulta.rs");
include!("components/forms/fin_fin_bancos_hist.rs");
include!("components/forms/fin_fin_contas_bancarias_cad.rs");
include!("components/forms/fin_fin_contas_bancarias_lista.rs");
include!("components/forms/fin_fin_contas_bancarias_consulta.rs");
include!("components/forms/fin_fin_contas_bancarias_hist.rs");
include!("components/forms/fin_fin_formas_de_pagamento_cad.rs");
include!("components/forms/fin_fin_formas_de_pagamento_lista.rs");
include!("components/forms/fin_fin_formas_de_pagamento_consulta.rs");
include!("components/forms/fin_fin_formas_de_pagamento_hist.rs");
include!("components/forms/fin_fin_condicoes_de_pagamento_cad.rs");
include!("components/forms/fin_fin_condicoes_de_pagamento_lista.rs");
include!("components/forms/fin_fin_condicoes_de_pagamento_consulta.rs");
include!("components/forms/fin_fin_condicoes_de_pagamento_hist.rs");
include!("components/forms/fin_fin_plano_financeiro_cad.rs");
include!("components/forms/fin_fin_plano_financeiro_lista.rs");
include!("components/forms/fin_fin_plano_financeiro_consulta.rs");
include!("components/forms/fin_fin_plano_financeiro_hist.rs");
include!("components/forms/fin_fin_centros_de_resultado_cad.rs");
include!("components/forms/fin_fin_centros_de_resultado_lista.rs");
include!("components/forms/fin_fin_centros_de_resultado_consulta.rs");
include!("components/forms/fin_fin_centros_de_resultado_hist.rs");
include!("components/forms/fin_fin_carteiras_de_cobranca_cad.rs");
include!("components/forms/fin_fin_carteiras_de_cobranca_lista.rs");
include!("components/forms/fin_fin_carteiras_de_cobranca_consulta.rs");
include!("components/forms/fin_fin_carteiras_de_cobranca_hist.rs");
include!("components/forms/fin_fin_moedas_cad.rs");
include!("components/forms/fin_fin_moedas_lista.rs");
include!("components/forms/fin_fin_moedas_consulta.rs");
include!("components/forms/fin_fin_moedas_hist.rs");
include!("components/forms/fin_fin_indices_de_correcao_cad.rs");
include!("components/forms/fin_fin_indices_de_correcao_lista.rs");
include!("components/forms/fin_fin_indices_de_correcao_consulta.rs");
include!("components/forms/fin_fin_indices_de_correcao_hist.rs");
include!("components/forms/fin_fin_tipos_de_documento_cad.rs");
include!("components/forms/fin_fin_tipos_de_documento_lista.rs");
include!("components/forms/fin_fin_tipos_de_documento_consulta.rs");
include!("components/forms/fin_fin_tipos_de_documento_hist.rs");
include!("components/forms/fin_fin_portadores_cad.rs");
include!("components/forms/fin_fin_portadores_lista.rs");
include!("components/forms/fin_fin_portadores_consulta.rs");
include!("components/forms/fin_fin_portadores_hist.rs");
include!("components/forms/fin_fin_favorecidos_cad.rs");
include!("components/forms/fin_fin_favorecidos_lista.rs");
include!("components/forms/fin_fin_favorecidos_consulta.rs");
include!("components/forms/fin_fin_favorecidos_hist.rs");
include!("components/forms/fin_fin_cartoes_corporativos_cad.rs");
include!("components/forms/fin_fin_cartoes_corporativos_lista.rs");
include!("components/forms/fin_fin_cartoes_corporativos_consulta.rs");
include!("components/forms/fin_fin_cartoes_corporativos_hist.rs");
include!("components/forms/fin_fin_operadoras_de_cartao_cad.rs");
include!("components/forms/fin_fin_operadoras_de_cartao_lista.rs");
include!("components/forms/fin_fin_operadoras_de_cartao_consulta.rs");
include!("components/forms/fin_fin_operadoras_de_cartao_hist.rs");
include!("components/forms/fin_fin_tarifas_bancarias_cad.rs");
include!("components/forms/fin_fin_tarifas_bancarias_lista.rs");
include!("components/forms/fin_fin_tarifas_bancarias_consulta.rs");
include!("components/forms/fin_fin_tarifas_bancarias_hist.rs");
include!("components/forms/fin_fin_categorias_de_despesa_cad.rs");
include!("components/forms/fin_fin_categorias_de_despesa_lista.rs");
include!("components/forms/fin_fin_categorias_de_despesa_consulta.rs");
include!("components/forms/fin_fin_categorias_de_despesa_hist.rs");
include!("components/forms/fin_fin_categorias_de_receita_cad.rs");
include!("components/forms/fin_fin_categorias_de_receita_lista.rs");
include!("components/forms/fin_fin_categorias_de_receita_consulta.rs");
include!("components/forms/fin_fin_categorias_de_receita_hist.rs");
include!("components/forms/fin_fin_projetos_cad.rs");
include!("components/forms/fin_fin_projetos_lista.rs");
include!("components/forms/fin_fin_projetos_consulta.rs");
include!("components/forms/fin_fin_projetos_hist.rs");
include!("components/forms/fin_fin_contratos_financeiros_cad.rs");
include!("components/forms/fin_fin_contratos_financeiros_lista.rs");
include!("components/forms/fin_fin_contratos_financeiros_consulta.rs");
include!("components/forms/fin_fin_contratos_financeiros_hist.rs");
include!("components/forms/fin_fin_avalistas_cad.rs");
include!("components/forms/fin_fin_avalistas_lista.rs");
include!("components/forms/fin_fin_avalistas_consulta.rs");
include!("components/forms/fin_fin_avalistas_hist.rs");
include!("components/forms/fin_fin_agencias_cad.rs");
include!("components/forms/fin_fin_agencias_lista.rs");
include!("components/forms/fin_fin_agencias_consulta.rs");
include!("components/forms/fin_fin_agencias_hist.rs");
include!("components/forms/fin_fin_contas_a_pagar_cad.rs");
include!("components/forms/fin_fin_contas_a_pagar_lista.rs");
include!("components/forms/fin_fin_contas_a_pagar_consulta.rs");
include!("components/forms/fin_fin_contas_a_pagar_hist.rs");
include!("components/forms/fin_fin_contas_a_receber_cad.rs");
include!("components/forms/fin_fin_contas_a_receber_lista.rs");
include!("components/forms/fin_fin_contas_a_receber_consulta.rs");
include!("components/forms/fin_fin_contas_a_receber_hist.rs");
include!("components/forms/fin_fin_baixas_de_pagamento_cad.rs");
include!("components/forms/fin_fin_baixas_de_pagamento_lista.rs");
include!("components/forms/fin_fin_baixas_de_pagamento_consulta.rs");
include!("components/forms/fin_fin_baixas_de_pagamento_hist.rs");
include!("components/forms/fin_fin_baixas_de_recebimento_cad.rs");
include!("components/forms/fin_fin_baixas_de_recebimento_lista.rs");
include!("components/forms/fin_fin_baixas_de_recebimento_consulta.rs");
include!("components/forms/fin_fin_baixas_de_recebimento_hist.rs");
include!("components/forms/fin_fin_movimentos_bancarios_cad.rs");
include!("components/forms/fin_fin_movimentos_bancarios_lista.rs");
include!("components/forms/fin_fin_movimentos_bancarios_consulta.rs");
include!("components/forms/fin_fin_movimentos_bancarios_hist.rs");
include!("components/forms/fin_fin_conciliacoes_bancarias_cad.rs");
include!("components/forms/fin_fin_conciliacoes_bancarias_lista.rs");
include!("components/forms/fin_fin_conciliacoes_bancarias_consulta.rs");
include!("components/forms/fin_fin_conciliacoes_bancarias_hist.rs");
include!("components/forms/fin_fin_transferencias_entre_contas_cad.rs");
include!("components/forms/fin_fin_transferencias_entre_contas_lista.rs");
include!("components/forms/fin_fin_transferencias_entre_contas_consulta.rs");
include!("components/forms/fin_fin_transferencias_entre_contas_hist.rs");
include!("components/forms/fin_fin_borderos_de_pagamento_cad.rs");
include!("components/forms/fin_fin_borderos_de_pagamento_lista.rs");
include!("components/forms/fin_fin_borderos_de_pagamento_consulta.rs");
include!("components/forms/fin_fin_borderos_de_pagamento_hist.rs");
include!("components/forms/fin_fin_borderos_de_cobranca_cad.rs");
include!("components/forms/fin_fin_borderos_de_cobranca_lista.rs");
include!("components/forms/fin_fin_borderos_de_cobranca_consulta.rs");
include!("components/forms/fin_fin_borderos_de_cobranca_hist.rs");
include!("components/forms/fin_fin_remessas_cnab_cad.rs");
include!("components/forms/fin_fin_remessas_cnab_lista.rs");
include!("components/forms/fin_fin_remessas_cnab_consulta.rs");
include!("components/forms/fin_fin_remessas_cnab_hist.rs");
include!("components/forms/fin_fin_retornos_cnab_cad.rs");
include!("components/forms/fin_fin_retornos_cnab_lista.rs");
include!("components/forms/fin_fin_retornos_cnab_consulta.rs");
include!("components/forms/fin_fin_retornos_cnab_hist.rs");
include!("components/forms/fin_fin_adiantamentos_a_fornecedores_cad.rs");
include!("components/forms/fin_fin_adiantamentos_a_fornecedores_lista.rs");
include!("components/forms/fin_fin_adiantamentos_a_fornecedores_consulta.rs");
include!("components/forms/fin_fin_adiantamentos_a_fornecedores_hist.rs");
include!("components/forms/fin_fin_adiantamentos_de_clientes_cad.rs");
include!("components/forms/fin_fin_adiantamentos_de_clientes_lista.rs");
include!("components/forms/fin_fin_adiantamentos_de_clientes_consulta.rs");
include!("components/forms/fin_fin_adiantamentos_de_clientes_hist.rs");
include!("components/forms/fin_fin_emprestimos_cad.rs");
include!("components/forms/fin_fin_emprestimos_lista.rs");
include!("components/forms/fin_fin_emprestimos_consulta.rs");
include!("components/forms/fin_fin_emprestimos_hist.rs");
include!("components/forms/fin_fin_aplicacoes_financeiras_cad.rs");
include!("components/forms/fin_fin_aplicacoes_financeiras_lista.rs");
include!("components/forms/fin_fin_aplicacoes_financeiras_consulta.rs");
include!("components/forms/fin_fin_aplicacoes_financeiras_hist.rs");
include!("components/forms/fin_fin_fluxos_de_caixa_cad.rs");
include!("components/forms/fin_fin_fluxos_de_caixa_lista.rs");
include!("components/forms/fin_fin_fluxos_de_caixa_consulta.rs");
include!("components/forms/fin_fin_fluxos_de_caixa_hist.rs");
include!("components/forms/fin_fin_orcamentos_financeiros_cad.rs");
include!("components/forms/fin_fin_orcamentos_financeiros_lista.rs");
include!("components/forms/fin_fin_orcamentos_financeiros_consulta.rs");
include!("components/forms/fin_fin_orcamentos_financeiros_hist.rs");
include!("components/forms/fin_fin_cheques_emitidos_cad.rs");
include!("components/forms/fin_fin_cheques_emitidos_lista.rs");
include!("components/forms/fin_fin_cheques_emitidos_consulta.rs");
include!("components/forms/fin_fin_cheques_emitidos_hist.rs");
include!("components/forms/fin_fin_cheques_recebidos_cad.rs");
include!("components/forms/fin_fin_cheques_recebidos_lista.rs");
include!("components/forms/fin_fin_cheques_recebidos_consulta.rs");
include!("components/forms/fin_fin_cheques_recebidos_hist.rs");
include!("components/forms/fin_fin_renegociacoes_cad.rs");
include!("components/forms/fin_fin_renegociacoes_lista.rs");
include!("components/forms/fin_fin_renegociacoes_consulta.rs");
include!("components/forms/fin_fin_renegociacoes_hist.rs");
include!("components/forms/fin_fin_prestacoes_de_contas_cad.rs");
include!("components/forms/fin_fin_prestacoes_de_contas_lista.rs");
include!("components/forms/fin_fin_prestacoes_de_contas_consulta.rs");
include!("components/forms/fin_fin_prestacoes_de_contas_hist.rs");
include!("components/forms/ctb_ctb_plano_de_contas_cad.rs");
include!("components/forms/ctb_ctb_plano_de_contas_lista.rs");
include!("components/forms/ctb_ctb_plano_de_contas_consulta.rs");
include!("components/forms/ctb_ctb_plano_de_contas_hist.rs");
include!("components/forms/ctb_ctb_historicos_padrao_cad.rs");
include!("components/forms/ctb_ctb_historicos_padrao_lista.rs");
include!("components/forms/ctb_ctb_historicos_padrao_consulta.rs");
include!("components/forms/ctb_ctb_historicos_padrao_hist.rs");
include!("components/forms/ctb_ctb_centros_de_custo_contabeis_cad.rs");
include!("components/forms/ctb_ctb_centros_de_custo_contabeis_lista.rs");
include!("components/forms/ctb_ctb_centros_de_custo_contabeis_consulta.rs");
include!("components/forms/ctb_ctb_centros_de_custo_contabeis_hist.rs");
include!("components/forms/ctb_ctb_exercicios_cad.rs");
include!("components/forms/ctb_ctb_exercicios_lista.rs");
include!("components/forms/ctb_ctb_exercicios_consulta.rs");
include!("components/forms/ctb_ctb_exercicios_hist.rs");
include!("components/forms/ctb_ctb_periodos_contabeis_cad.rs");
include!("components/forms/ctb_ctb_periodos_contabeis_lista.rs");
include!("components/forms/ctb_ctb_periodos_contabeis_consulta.rs");
include!("components/forms/ctb_ctb_periodos_contabeis_hist.rs");
include!("components/forms/ctb_ctb_empresas_cad.rs");
include!("components/forms/ctb_ctb_empresas_lista.rs");
include!("components/forms/ctb_ctb_empresas_consulta.rs");
include!("components/forms/ctb_ctb_empresas_hist.rs");
include!("components/forms/ctb_ctb_filiais_cad.rs");
include!("components/forms/ctb_ctb_filiais_lista.rs");
include!("components/forms/ctb_ctb_filiais_consulta.rs");
include!("components/forms/ctb_ctb_filiais_hist.rs");
include!("components/forms/ctb_ctb_moedas_contabeis_cad.rs");
include!("components/forms/ctb_ctb_moedas_contabeis_lista.rs");
include!("components/forms/ctb_ctb_moedas_contabeis_consulta.rs");
include!("components/forms/ctb_ctb_moedas_contabeis_hist.rs");
include!("components/forms/ctb_ctb_grupos_de_contas_cad.rs");
include!("components/forms/ctb_ctb_grupos_de_contas_lista.rs");
include!("components/forms/ctb_ctb_grupos_de_contas_consulta.rs");
include!("components/forms/ctb_ctb_grupos_de_contas_hist.rs");
include!("components/forms/ctb_ctb_contas_referenciais_cad.rs");
include!("components/forms/ctb_ctb_contas_referenciais_lista.rs");
include!("components/forms/ctb_ctb_contas_referenciais_consulta.rs");
include!("components/forms/ctb_ctb_contas_referenciais_hist.rs");
include!("components/forms/ctb_ctb_responsaveis_contabeis_cad.rs");
include!("components/forms/ctb_ctb_responsaveis_contabeis_lista.rs");
include!("components/forms/ctb_ctb_responsaveis_contabeis_consulta.rs");
include!("components/forms/ctb_ctb_responsaveis_contabeis_hist.rs");
include!("components/forms/ctb_ctb_livros_contabeis_cad.rs");
include!("components/forms/ctb_ctb_livros_contabeis_lista.rs");
include!("components/forms/ctb_ctb_livros_contabeis_consulta.rs");
include!("components/forms/ctb_ctb_livros_contabeis_hist.rs");
include!("components/forms/ctb_ctb_naturezas_de_saldo_cad.rs");
include!("components/forms/ctb_ctb_naturezas_de_saldo_lista.rs");
include!("components/forms/ctb_ctb_naturezas_de_saldo_consulta.rs");
include!("components/forms/ctb_ctb_naturezas_de_saldo_hist.rs");
include!("components/forms/ctb_ctb_regras_de_rateio_cad.rs");
include!("components/forms/ctb_ctb_regras_de_rateio_lista.rs");
include!("components/forms/ctb_ctb_regras_de_rateio_consulta.rs");
include!("components/forms/ctb_ctb_regras_de_rateio_hist.rs");
include!("components/forms/ctb_ctb_criterios_de_depreciacao_cad.rs");
include!("components/forms/ctb_ctb_criterios_de_depreciacao_lista.rs");
include!("components/forms/ctb_ctb_criterios_de_depreciacao_consulta.rs");
include!("components/forms/ctb_ctb_criterios_de_depreciacao_hist.rs");
include!("components/forms/ctb_ctb_grupos_de_bens_cad.rs");
include!("components/forms/ctb_ctb_grupos_de_bens_lista.rs");
include!("components/forms/ctb_ctb_grupos_de_bens_consulta.rs");
include!("components/forms/ctb_ctb_grupos_de_bens_hist.rs");
include!("components/forms/ctb_ctb_locais_de_bens_cad.rs");
include!("components/forms/ctb_ctb_locais_de_bens_lista.rs");
include!("components/forms/ctb_ctb_locais_de_bens_consulta.rs");
include!("components/forms/ctb_ctb_locais_de_bens_hist.rs");
include!("components/forms/ctb_ctb_tipos_de_lancamento_cad.rs");
include!("components/forms/ctb_ctb_tipos_de_lancamento_lista.rs");
include!("components/forms/ctb_ctb_tipos_de_lancamento_consulta.rs");
include!("components/forms/ctb_ctb_tipos_de_lancamento_hist.rs");
include!("components/forms/ctb_ctb_agrupadores_de_dre_cad.rs");
include!("components/forms/ctb_ctb_agrupadores_de_dre_lista.rs");
include!("components/forms/ctb_ctb_agrupadores_de_dre_consulta.rs");
include!("components/forms/ctb_ctb_agrupadores_de_dre_hist.rs");
include!("components/forms/ctb_ctb_notas_explicativas_cad.rs");
include!("components/forms/ctb_ctb_notas_explicativas_lista.rs");
include!("components/forms/ctb_ctb_notas_explicativas_consulta.rs");
include!("components/forms/ctb_ctb_notas_explicativas_hist.rs");
include!("components/forms/ctb_ctb_calendarios_contabeis_cad.rs");
include!("components/forms/ctb_ctb_calendarios_contabeis_lista.rs");
include!("components/forms/ctb_ctb_calendarios_contabeis_consulta.rs");
include!("components/forms/ctb_ctb_calendarios_contabeis_hist.rs");
include!("components/forms/ctb_ctb_lancamentos_contabeis_cad.rs");
include!("components/forms/ctb_ctb_lancamentos_contabeis_lista.rs");
include!("components/forms/ctb_ctb_lancamentos_contabeis_consulta.rs");
include!("components/forms/ctb_ctb_lancamentos_contabeis_hist.rs");
include!("components/forms/ctb_ctb_lotes_de_lancamento_cad.rs");
include!("components/forms/ctb_ctb_lotes_de_lancamento_lista.rs");
include!("components/forms/ctb_ctb_lotes_de_lancamento_consulta.rs");
include!("components/forms/ctb_ctb_lotes_de_lancamento_hist.rs");
include!("components/forms/ctb_ctb_rateios_cad.rs");
include!("components/forms/ctb_ctb_rateios_lista.rs");
include!("components/forms/ctb_ctb_rateios_consulta.rs");
include!("components/forms/ctb_ctb_rateios_hist.rs");
include!("components/forms/ctb_ctb_encerramentos_cad.rs");
include!("components/forms/ctb_ctb_encerramentos_lista.rs");
include!("components/forms/ctb_ctb_encerramentos_consulta.rs");
include!("components/forms/ctb_ctb_encerramentos_hist.rs");
include!("components/forms/ctb_ctb_apuracoes_de_resultado_cad.rs");
include!("components/forms/ctb_ctb_apuracoes_de_resultado_lista.rs");
include!("components/forms/ctb_ctb_apuracoes_de_resultado_consulta.rs");
include!("components/forms/ctb_ctb_apuracoes_de_resultado_hist.rs");
include!("components/forms/ctb_ctb_balancetes_cad.rs");
include!("components/forms/ctb_ctb_balancetes_lista.rs");
include!("components/forms/ctb_ctb_balancetes_consulta.rs");
include!("components/forms/ctb_ctb_balancetes_hist.rs");
include!("components/forms/ctb_ctb_balancos_cad.rs");
include!("components/forms/ctb_ctb_balancos_lista.rs");
include!("components/forms/ctb_ctb_balancos_consulta.rs");
include!("components/forms/ctb_ctb_balancos_hist.rs");
include!("components/forms/ctb_ctb_dres_cad.rs");
include!("components/forms/ctb_ctb_dres_lista.rs");
include!("components/forms/ctb_ctb_dres_consulta.rs");
include!("components/forms/ctb_ctb_dres_hist.rs");
include!("components/forms/ctb_ctb_razoes_cad.rs");
include!("components/forms/ctb_ctb_razoes_lista.rs");
include!("components/forms/ctb_ctb_razoes_consulta.rs");
include!("components/forms/ctb_ctb_razoes_hist.rs");
include!("components/forms/ctb_ctb_diarios_cad.rs");
include!("components/forms/ctb_ctb_diarios_lista.rs");
include!("components/forms/ctb_ctb_diarios_consulta.rs");
include!("components/forms/ctb_ctb_diarios_hist.rs");
include!("components/forms/ctb_ctb_conciliacoes_contabeis_cad.rs");
include!("components/forms/ctb_ctb_conciliacoes_contabeis_lista.rs");
include!("components/forms/ctb_ctb_conciliacoes_contabeis_consulta.rs");
include!("components/forms/ctb_ctb_conciliacoes_contabeis_hist.rs");
include!("components/forms/ctb_ctb_bens_patrimoniais_cad.rs");
include!("components/forms/ctb_ctb_bens_patrimoniais_lista.rs");
include!("components/forms/ctb_ctb_bens_patrimoniais_consulta.rs");
include!("components/forms/ctb_ctb_bens_patrimoniais_hist.rs");
include!("components/forms/ctb_ctb_depreciacoes_cad.rs");
include!("components/forms/ctb_ctb_depreciacoes_lista.rs");
include!("components/forms/ctb_ctb_depreciacoes_consulta.rs");
include!("components/forms/ctb_ctb_depreciacoes_hist.rs");
include!("components/forms/ctb_ctb_baixas_de_bens_cad.rs");
include!("components/forms/ctb_ctb_baixas_de_bens_lista.rs");
include!("components/forms/ctb_ctb_baixas_de_bens_consulta.rs");
include!("components/forms/ctb_ctb_baixas_de_bens_hist.rs");
include!("components/forms/ctb_ctb_transferencias_de_bens_cad.rs");
include!("components/forms/ctb_ctb_transferencias_de_bens_lista.rs");
include!("components/forms/ctb_ctb_transferencias_de_bens_consulta.rs");
include!("components/forms/ctb_ctb_transferencias_de_bens_hist.rs");
include!("components/forms/ctb_ctb_inventarios_patrimoniais_cad.rs");
include!("components/forms/ctb_ctb_inventarios_patrimoniais_lista.rs");
include!("components/forms/ctb_ctb_inventarios_patrimoniais_consulta.rs");
include!("components/forms/ctb_ctb_inventarios_patrimoniais_hist.rs");
include!("components/forms/ctb_ctb_provisoes_cad.rs");
include!("components/forms/ctb_ctb_provisoes_lista.rs");
include!("components/forms/ctb_ctb_provisoes_consulta.rs");
include!("components/forms/ctb_ctb_provisoes_hist.rs");
include!("components/forms/ctb_ctb_ajustes_de_saldo_cad.rs");
include!("components/forms/ctb_ctb_ajustes_de_saldo_lista.rs");
include!("components/forms/ctb_ctb_ajustes_de_saldo_consulta.rs");
include!("components/forms/ctb_ctb_ajustes_de_saldo_hist.rs");
include!("components/forms/ctb_ctb_integracoes_contabeis_cad.rs");
include!("components/forms/ctb_ctb_integracoes_contabeis_lista.rs");
include!("components/forms/ctb_ctb_integracoes_contabeis_consulta.rs");
include!("components/forms/ctb_ctb_integracoes_contabeis_hist.rs");
include!("components/forms/ctb_ctb_fechamentos_mensais_cad.rs");
include!("components/forms/ctb_ctb_fechamentos_mensais_lista.rs");
include!("components/forms/ctb_ctb_fechamentos_mensais_consulta.rs");
include!("components/forms/ctb_ctb_fechamentos_mensais_hist.rs");
include!("components/forms/ctb_ctb_ecds_cad.rs");
include!("components/forms/ctb_ctb_ecds_lista.rs");
include!("components/forms/ctb_ctb_ecds_consulta.rs");
include!("components/forms/ctb_ctb_ecds_hist.rs");
include!("components/forms/com_com_fornecedores_cad.rs");
include!("components/forms/com_com_fornecedores_lista.rs");
include!("components/forms/com_com_fornecedores_consulta.rs");
include!("components/forms/com_com_fornecedores_hist.rs");
include!("components/forms/com_com_compradores_cad.rs");
include!("components/forms/com_com_compradores_lista.rs");
include!("components/forms/com_com_compradores_consulta.rs");
include!("components/forms/com_com_compradores_hist.rs");
include!("components/forms/com_com_produtos_cad.rs");
include!("components/forms/com_com_produtos_lista.rs");
include!("components/forms/com_com_produtos_consulta.rs");
include!("components/forms/com_com_produtos_hist.rs");
include!("components/forms/com_com_grupos_de_produtos_cad.rs");
include!("components/forms/com_com_grupos_de_produtos_lista.rs");
include!("components/forms/com_com_grupos_de_produtos_consulta.rs");
include!("components/forms/com_com_grupos_de_produtos_hist.rs");
include!("components/forms/com_com_unidades_de_medida_cad.rs");
include!("components/forms/com_com_unidades_de_medida_lista.rs");
include!("components/forms/com_com_unidades_de_medida_consulta.rs");
include!("components/forms/com_com_unidades_de_medida_hist.rs");
include!("components/forms/com_com_marcas_cad.rs");
include!("components/forms/com_com_marcas_lista.rs");
include!("components/forms/com_com_marcas_consulta.rs");
include!("components/forms/com_com_marcas_hist.rs");
include!("components/forms/com_com_categorias_de_compra_cad.rs");
include!("components/forms/com_com_categorias_de_compra_lista.rs");
include!("components/forms/com_com_categorias_de_compra_consulta.rs");
include!("components/forms/com_com_categorias_de_compra_hist.rs");
include!("components/forms/com_com_locais_de_entrega_cad.rs");
include!("components/forms/com_com_locais_de_entrega_lista.rs");
include!("components/forms/com_com_locais_de_entrega_consulta.rs");
include!("components/forms/com_com_locais_de_entrega_hist.rs");
include!("components/forms/com_com_transportadoras_cad.rs");
include!("components/forms/com_com_transportadoras_lista.rs");
include!("components/forms/com_com_transportadoras_consulta.rs");
include!("components/forms/com_com_transportadoras_hist.rs");
include!("components/forms/com_com_tabelas_de_preco_de_compra_cad.rs");
include!("components/forms/com_com_tabelas_de_preco_de_compra_lista.rs");
include!("components/forms/com_com_tabelas_de_preco_de_compra_consulta.rs");
include!("components/forms/com_com_tabelas_de_preco_de_compra_hist.rs");
include!("components/forms/com_com_condicoes_de_compra_cad.rs");
include!("components/forms/com_com_condicoes_de_compra_lista.rs");
include!("components/forms/com_com_condicoes_de_compra_consulta.rs");
include!("components/forms/com_com_condicoes_de_compra_hist.rs");
include!("components/forms/com_com_aprovadores_cad.rs");
include!("components/forms/com_com_aprovadores_lista.rs");
include!("components/forms/com_com_aprovadores_consulta.rs");
include!("components/forms/com_com_aprovadores_hist.rs");
include!("components/forms/com_com_alcadas_de_aprovacao_cad.rs");
include!("components/forms/com_com_alcadas_de_aprovacao_lista.rs");
include!("components/forms/com_com_alcadas_de_aprovacao_consulta.rs");
include!("components/forms/com_com_alcadas_de_aprovacao_hist.rs");
include!("components/forms/com_com_contratos_de_fornecimento_cad.rs");
include!("components/forms/com_com_contratos_de_fornecimento_lista.rs");
include!("components/forms/com_com_contratos_de_fornecimento_consulta.rs");
include!("components/forms/com_com_contratos_de_fornecimento_hist.rs");
include!("components/forms/com_com_homologacoes_cad.rs");
include!("components/forms/com_com_homologacoes_lista.rs");
include!("components/forms/com_com_homologacoes_consulta.rs");
include!("components/forms/com_com_homologacoes_hist.rs");
include!("components/forms/com_com_qualificacoes_de_fornecedor_cad.rs");
include!("components/forms/com_com_qualificacoes_de_fornecedor_lista.rs");
include!("components/forms/com_com_qualificacoes_de_fornecedor_consulta.rs");
include!("components/forms/com_com_qualificacoes_de_fornecedor_hist.rs");
include!("components/forms/com_com_tipos_de_frete_cad.rs");
include!("components/forms/com_com_tipos_de_frete_lista.rs");
include!("components/forms/com_com_tipos_de_frete_consulta.rs");
include!("components/forms/com_com_tipos_de_frete_hist.rs");
include!("components/forms/com_com_embalagens_cad.rs");
include!("components/forms/com_com_embalagens_lista.rs");
include!("components/forms/com_com_embalagens_consulta.rs");
include!("components/forms/com_com_embalagens_hist.rs");
include!("components/forms/com_com_almoxarifados_cad.rs");
include!("components/forms/com_com_almoxarifados_lista.rs");
include!("components/forms/com_com_almoxarifados_consulta.rs");
include!("components/forms/com_com_almoxarifados_hist.rs");
include!("components/forms/com_com_classes_de_material_cad.rs");
include!("components/forms/com_com_classes_de_material_lista.rs");
include!("components/forms/com_com_classes_de_material_consulta.rs");
include!("components/forms/com_com_classes_de_material_hist.rs");
include!("components/forms/com_com_catalogos_de_fornecedor_cad.rs");
include!("components/forms/com_com_catalogos_de_fornecedor_lista.rs");
include!("components/forms/com_com_catalogos_de_fornecedor_consulta.rs");
include!("components/forms/com_com_catalogos_de_fornecedor_hist.rs");
include!("components/forms/com_com_solicitacoes_de_compra_cad.rs");
include!("components/forms/com_com_solicitacoes_de_compra_lista.rs");
include!("components/forms/com_com_solicitacoes_de_compra_consulta.rs");
include!("components/forms/com_com_solicitacoes_de_compra_hist.rs");
include!("components/forms/com_com_cotacoes_cad.rs");
include!("components/forms/com_com_cotacoes_lista.rs");
include!("components/forms/com_com_cotacoes_consulta.rs");
include!("components/forms/com_com_cotacoes_hist.rs");
include!("components/forms/com_com_mapas_de_cotacao_cad.rs");
include!("components/forms/com_com_mapas_de_cotacao_lista.rs");
include!("components/forms/com_com_mapas_de_cotacao_consulta.rs");
include!("components/forms/com_com_mapas_de_cotacao_hist.rs");
include!("components/forms/com_com_pedidos_de_compra_cad.rs");
include!("components/forms/com_com_pedidos_de_compra_lista.rs");
include!("components/forms/com_com_pedidos_de_compra_consulta.rs");
include!("components/forms/com_com_pedidos_de_compra_hist.rs");
include!("components/forms/com_com_recebimentos_cad.rs");
include!("components/forms/com_com_recebimentos_lista.rs");
include!("components/forms/com_com_recebimentos_consulta.rs");
include!("components/forms/com_com_recebimentos_hist.rs");
include!("components/forms/com_com_notas_de_entrada_cad.rs");
include!("components/forms/com_com_notas_de_entrada_lista.rs");
include!("components/forms/com_com_notas_de_entrada_consulta.rs");
include!("components/forms/com_com_notas_de_entrada_hist.rs");
include!("components/forms/com_com_devolucoes_a_fornecedor_cad.rs");
include!("components/forms/com_com_devolucoes_a_fornecedor_lista.rs");
include!("components/forms/com_com_devolucoes_a_fornecedor_consulta.rs");
include!("components/forms/com_com_devolucoes_a_fornecedor_hist.rs");
include!("components/forms/com_com_avaliacoes_de_fornecedor_cad.rs");
include!("components/forms/com_com_avaliacoes_de_fornecedor_lista.rs");
include!("components/forms/com_com_avaliacoes_de_fornecedor_consulta.rs");
include!("components/forms/com_com_avaliacoes_de_fornecedor_hist.rs");
include!("components/forms/com_com_requisicoes_ao_almoxarifado_cad.rs");
include!("components/forms/com_com_requisicoes_ao_almoxarifado_lista.rs");
include!("components/forms/com_com_requisicoes_ao_almoxarifado_consulta.rs");
include!("components/forms/com_com_requisicoes_ao_almoxarifado_hist.rs");
include!("components/forms/com_com_entradas_de_estoque_cad.rs");
include!("components/forms/com_com_entradas_de_estoque_lista.rs");
include!("components/forms/com_com_entradas_de_estoque_consulta.rs");
include!("components/forms/com_com_entradas_de_estoque_hist.rs");
include!("components/forms/com_com_saidas_de_estoque_cad.rs");
include!("components/forms/com_com_saidas_de_estoque_lista.rs");
include!("components/forms/com_com_saidas_de_estoque_consulta.rs");
include!("components/forms/com_com_saidas_de_estoque_hist.rs");
include!("components/forms/com_com_transferencias_de_estoque_cad.rs");
include!("components/forms/com_com_transferencias_de_estoque_lista.rs");
include!("components/forms/com_com_transferencias_de_estoque_consulta.rs");
include!("components/forms/com_com_transferencias_de_estoque_hist.rs");
include!("components/forms/com_com_inventarios_cad.rs");
include!("components/forms/com_com_inventarios_lista.rs");
include!("components/forms/com_com_inventarios_consulta.rs");
include!("components/forms/com_com_inventarios_hist.rs");
include!("components/forms/com_com_ajustes_de_estoque_cad.rs");
include!("components/forms/com_com_ajustes_de_estoque_lista.rs");
include!("components/forms/com_com_ajustes_de_estoque_consulta.rs");
include!("components/forms/com_com_ajustes_de_estoque_hist.rs");
include!("components/forms/com_com_aprovacoes_de_compra_cad.rs");
include!("components/forms/com_com_aprovacoes_de_compra_lista.rs");
include!("components/forms/com_com_aprovacoes_de_compra_consulta.rs");
include!("components/forms/com_com_aprovacoes_de_compra_hist.rs");
include!("components/forms/com_com_ordens_de_servico_externas_cad.rs");
include!("components/forms/com_com_ordens_de_servico_externas_lista.rs");
include!("components/forms/com_com_ordens_de_servico_externas_consulta.rs");
include!("components/forms/com_com_ordens_de_servico_externas_hist.rs");
include!("components/forms/com_com_contratos_de_compra_cad.rs");
include!("components/forms/com_com_contratos_de_compra_lista.rs");
include!("components/forms/com_com_contratos_de_compra_consulta.rs");
include!("components/forms/com_com_contratos_de_compra_hist.rs");
include!("components/forms/com_com_previsoes_de_compra_cad.rs");
include!("components/forms/com_com_previsoes_de_compra_lista.rs");
include!("components/forms/com_com_previsoes_de_compra_consulta.rs");
include!("components/forms/com_com_previsoes_de_compra_hist.rs");
include!("components/forms/com_com_importacoes_cad.rs");
include!("components/forms/com_com_importacoes_lista.rs");
include!("components/forms/com_com_importacoes_consulta.rs");
include!("components/forms/com_com_importacoes_hist.rs");
include!("components/forms/com_com_despesas_de_importacao_cad.rs");
include!("components/forms/com_com_despesas_de_importacao_lista.rs");
include!("components/forms/com_com_despesas_de_importacao_consulta.rs");
include!("components/forms/com_com_despesas_de_importacao_hist.rs");
include!("components/forms/com_com_conferencias_de_recebimento_cad.rs");
include!("components/forms/com_com_conferencias_de_recebimento_lista.rs");
include!("components/forms/com_com_conferencias_de_recebimento_consulta.rs");
include!("components/forms/com_com_conferencias_de_recebimento_hist.rs");
include!("components/forms/ven_ven_clientes_cad.rs");
include!("components/forms/ven_ven_clientes_lista.rs");
include!("components/forms/ven_ven_clientes_consulta.rs");
include!("components/forms/ven_ven_clientes_hist.rs");
include!("components/forms/ven_ven_vendedores_cad.rs");
include!("components/forms/ven_ven_vendedores_lista.rs");
include!("components/forms/ven_ven_vendedores_consulta.rs");
include!("components/forms/ven_ven_vendedores_hist.rs");
include!("components/forms/ven_ven_representantes_cad.rs");
include!("components/forms/ven_ven_representantes_lista.rs");
include!("components/forms/ven_ven_representantes_consulta.rs");
include!("components/forms/ven_ven_representantes_hist.rs");
include!("components/forms/ven_ven_regioes_de_venda_cad.rs");
include!("components/forms/ven_ven_regioes_de_venda_lista.rs");
include!("components/forms/ven_ven_regioes_de_venda_consulta.rs");
include!("components/forms/ven_ven_regioes_de_venda_hist.rs");
include!("components/forms/ven_ven_tabelas_de_preco_cad.rs");
include!("components/forms/ven_ven_tabelas_de_preco_lista.rs");
include!("components/forms/ven_ven_tabelas_de_preco_consulta.rs");
include!("components/forms/ven_ven_tabelas_de_preco_hist.rs");
include!("components/forms/ven_ven_campanhas_cad.rs");
include!("components/forms/ven_ven_campanhas_lista.rs");
include!("components/forms/ven_ven_campanhas_consulta.rs");
include!("components/forms/ven_ven_campanhas_hist.rs");
include!("components/forms/ven_ven_promocoes_cad.rs");
include!("components/forms/ven_ven_promocoes_lista.rs");
include!("components/forms/ven_ven_promocoes_consulta.rs");
include!("components/forms/ven_ven_promocoes_hist.rs");
include!("components/forms/ven_ven_metas_de_venda_cad.rs");
include!("components/forms/ven_ven_metas_de_venda_lista.rs");
include!("components/forms/ven_ven_metas_de_venda_consulta.rs");
include!("components/forms/ven_ven_metas_de_venda_hist.rs");
include!("components/forms/ven_ven_canais_de_venda_cad.rs");
include!("components/forms/ven_ven_canais_de_venda_lista.rs");
include!("components/forms/ven_ven_canais_de_venda_consulta.rs");
include!("components/forms/ven_ven_canais_de_venda_hist.rs");
include!("components/forms/ven_ven_segmentos_de_cliente_cad.rs");
include!("components/forms/ven_ven_segmentos_de_cliente_lista.rs");
include!("components/forms/ven_ven_segmentos_de_cliente_consulta.rs");
include!("components/forms/ven_ven_segmentos_de_cliente_hist.rs");
include!("components/forms/ven_ven_comissoes_cad.rs");
include!("components/forms/ven_ven_comissoes_lista.rs");
include!("components/forms/ven_ven_comissoes_consulta.rs");
include!("components/forms/ven_ven_comissoes_hist.rs");
include!("components/forms/ven_ven_rotas_de_entrega_cad.rs");
include!("components/forms/ven_ven_rotas_de_entrega_lista.rs");
include!("components/forms/ven_ven_rotas_de_entrega_consulta.rs");
include!("components/forms/ven_ven_rotas_de_entrega_hist.rs");
include!("components/forms/ven_ven_motivos_de_perda_cad.rs");
include!("components/forms/ven_ven_motivos_de_perda_lista.rs");
include!("components/forms/ven_ven_motivos_de_perda_consulta.rs");
include!("components/forms/ven_ven_motivos_de_perda_hist.rs");
include!("components/forms/ven_ven_tipos_de_pedido_cad.rs");
include!("components/forms/ven_ven_tipos_de_pedido_lista.rs");
include!("components/forms/ven_ven_tipos_de_pedido_consulta.rs");
include!("components/forms/ven_ven_tipos_de_pedido_hist.rs");
include!("components/forms/ven_ven_prazos_de_entrega_cad.rs");
include!("components/forms/ven_ven_prazos_de_entrega_lista.rs");
include!("components/forms/ven_ven_prazos_de_entrega_consulta.rs");
include!("components/forms/ven_ven_prazos_de_entrega_hist.rs");
include!("components/forms/ven_ven_contatos_cad.rs");
include!("components/forms/ven_ven_contatos_lista.rs");
include!("components/forms/ven_ven_contatos_consulta.rs");
include!("components/forms/ven_ven_contatos_hist.rs");
include!("components/forms/ven_ven_concorrentes_cad.rs");
include!("components/forms/ven_ven_concorrentes_lista.rs");
include!("components/forms/ven_ven_concorrentes_consulta.rs");
include!("components/forms/ven_ven_concorrentes_hist.rs");
include!("components/forms/ven_ven_grupos_de_clientes_cad.rs");
include!("components/forms/ven_ven_grupos_de_clientes_lista.rs");
include!("components/forms/ven_ven_grupos_de_clientes_consulta.rs");
include!("components/forms/ven_ven_grupos_de_clientes_hist.rs");
include!("components/forms/ven_ven_descontos_cad.rs");
include!("components/forms/ven_ven_descontos_lista.rs");
include!("components/forms/ven_ven_descontos_consulta.rs");
include!("components/forms/ven_ven_descontos_hist.rs");
include!("components/forms/ven_ven_kits_de_produtos_cad.rs");
include!("components/forms/ven_ven_kits_de_produtos_lista.rs");
include!("components/forms/ven_ven_kits_de_produtos_consulta.rs");
include!("components/forms/ven_ven_kits_de_produtos_hist.rs");
include!("components/forms/ven_ven_pontos_de_venda_cad.rs");
include!("components/forms/ven_ven_pontos_de_venda_lista.rs");
include!("components/forms/ven_ven_pontos_de_venda_consulta.rs");
include!("components/forms/ven_ven_pontos_de_venda_hist.rs");
include!("components/forms/ven_ven_orcamentos_de_venda_cad.rs");
include!("components/forms/ven_ven_orcamentos_de_venda_lista.rs");
include!("components/forms/ven_ven_orcamentos_de_venda_consulta.rs");
include!("components/forms/ven_ven_orcamentos_de_venda_hist.rs");
include!("components/forms/ven_ven_pedidos_de_venda_cad.rs");
include!("components/forms/ven_ven_pedidos_de_venda_lista.rs");
include!("components/forms/ven_ven_pedidos_de_venda_consulta.rs");
include!("components/forms/ven_ven_pedidos_de_venda_hist.rs");
include!("components/forms/ven_ven_faturamentos_cad.rs");
include!("components/forms/ven_ven_faturamentos_lista.rs");
include!("components/forms/ven_ven_faturamentos_consulta.rs");
include!("components/forms/ven_ven_faturamentos_hist.rs");
include!("components/forms/ven_ven_notas_de_saida_cad.rs");
include!("components/forms/ven_ven_notas_de_saida_lista.rs");
include!("components/forms/ven_ven_notas_de_saida_consulta.rs");
include!("components/forms/ven_ven_notas_de_saida_hist.rs");
include!("components/forms/ven_ven_devolucoes_de_venda_cad.rs");
include!("components/forms/ven_ven_devolucoes_de_venda_lista.rs");
include!("components/forms/ven_ven_devolucoes_de_venda_consulta.rs");
include!("components/forms/ven_ven_devolucoes_de_venda_hist.rs");
include!("components/forms/ven_ven_expedicoes_cad.rs");
include!("components/forms/ven_ven_expedicoes_lista.rs");
include!("components/forms/ven_ven_expedicoes_consulta.rs");
include!("components/forms/ven_ven_expedicoes_hist.rs");
include!("components/forms/ven_ven_romaneios_cad.rs");
include!("components/forms/ven_ven_romaneios_lista.rs");
include!("components/forms/ven_ven_romaneios_consulta.rs");
include!("components/forms/ven_ven_romaneios_hist.rs");
include!("components/forms/ven_ven_entregas_cad.rs");
include!("components/forms/ven_ven_entregas_lista.rs");
include!("components/forms/ven_ven_entregas_consulta.rs");
include!("components/forms/ven_ven_entregas_hist.rs");
include!("components/forms/ven_ven_oportunidades_cad.rs");
include!("components/forms/ven_ven_oportunidades_lista.rs");
include!("components/forms/ven_ven_oportunidades_consulta.rs");
include!("components/forms/ven_ven_oportunidades_hist.rs");
include!("components/forms/ven_ven_propostas_comerciais_cad.rs");
include!("components/forms/ven_ven_propostas_comerciais_lista.rs");
include!("components/forms/ven_ven_propostas_comerciais_consulta.rs");
include!("components/forms/ven_ven_propostas_comerciais_hist.rs");
include!("components/forms/ven_ven_visitas_cad.rs");
include!("components/forms/ven_ven_visitas_lista.rs");
include!("components/forms/ven_ven_visitas_consulta.rs");
include!("components/forms/ven_ven_visitas_hist.rs");
include!("components/forms/ven_ven_pos_vendas_cad.rs");
include!("components/forms/ven_ven_pos_vendas_lista.rs");
include!("components/forms/ven_ven_pos_vendas_consulta.rs");
include!("components/forms/ven_ven_pos_vendas_hist.rs");
include!("components/forms/ven_ven_reclamacoes_cad.rs");
include!("components/forms/ven_ven_reclamacoes_lista.rs");
include!("components/forms/ven_ven_reclamacoes_consulta.rs");
include!("components/forms/ven_ven_reclamacoes_hist.rs");
include!("components/forms/ven_ven_trocas_cad.rs");
include!("components/forms/ven_ven_trocas_lista.rs");
include!("components/forms/ven_ven_trocas_consulta.rs");
include!("components/forms/ven_ven_trocas_hist.rs");
include!("components/forms/ven_ven_bonificacoes_cad.rs");
include!("components/forms/ven_ven_bonificacoes_lista.rs");
include!("components/forms/ven_ven_bonificacoes_consulta.rs");
include!("components/forms/ven_ven_bonificacoes_hist.rs");
include!("components/forms/ven_ven_consignacoes_cad.rs");
include!("components/forms/ven_ven_consignacoes_lista.rs");
include!("components/forms/ven_ven_consignacoes_consulta.rs");
include!("components/forms/ven_ven_consignacoes_hist.rs");
include!("components/forms/ven_ven_contratos_de_venda_cad.rs");
include!("components/forms/ven_ven_contratos_de_venda_lista.rs");
include!("components/forms/ven_ven_contratos_de_venda_consulta.rs");
include!("components/forms/ven_ven_contratos_de_venda_hist.rs");
include!("components/forms/ven_ven_assinaturas_cad.rs");
include!("components/forms/ven_ven_assinaturas_lista.rs");
include!("components/forms/ven_ven_assinaturas_consulta.rs");
include!("components/forms/ven_ven_assinaturas_hist.rs");
include!("components/forms/ven_ven_pedidos_de_e_commerce_cad.rs");
include!("components/forms/ven_ven_pedidos_de_e_commerce_lista.rs");
include!("components/forms/ven_ven_pedidos_de_e_commerce_consulta.rs");
include!("components/forms/ven_ven_pedidos_de_e_commerce_hist.rs");
include!("components/forms/ven_ven_apuracoes_de_comissao_cad.rs");
include!("components/forms/ven_ven_apuracoes_de_comissao_lista.rs");
include!("components/forms/ven_ven_apuracoes_de_comissao_consulta.rs");
include!("components/forms/ven_ven_apuracoes_de_comissao_hist.rs");
include!("components/forms/ven_ven_previsoes_de_venda_cad.rs");
include!("components/forms/ven_ven_previsoes_de_venda_lista.rs");
include!("components/forms/ven_ven_previsoes_de_venda_consulta.rs");
include!("components/forms/ven_ven_previsoes_de_venda_hist.rs");
include!("components/forms/fis_fis_cfops_cad.rs");
include!("components/forms/fis_fis_cfops_lista.rs");
include!("components/forms/fis_fis_cfops_consulta.rs");
include!("components/forms/fis_fis_cfops_hist.rs");
include!("components/forms/fis_fis_ncms_cad.rs");
include!("components/forms/fis_fis_ncms_lista.rs");
include!("components/forms/fis_fis_ncms_consulta.rs");
include!("components/forms/fis_fis_ncms_hist.rs");
include!("components/forms/fis_fis_cests_cad.rs");
include!("components/forms/fis_fis_cests_lista.rs");
include!("components/forms/fis_fis_cests_consulta.rs");
include!("components/forms/fis_fis_cests_hist.rs");
include!("components/forms/fis_fis_naturezas_de_operacao_cad.rs");
include!("components/forms/fis_fis_naturezas_de_operacao_lista.rs");
include!("components/forms/fis_fis_naturezas_de_operacao_consulta.rs");
include!("components/forms/fis_fis_naturezas_de_operacao_hist.rs");
include!("components/forms/fis_fis_regras_de_icms_cad.rs");
include!("components/forms/fis_fis_regras_de_icms_lista.rs");
include!("components/forms/fis_fis_regras_de_icms_consulta.rs");
include!("components/forms/fis_fis_regras_de_icms_hist.rs");
include!("components/forms/fis_fis_regras_de_ipi_cad.rs");
include!("components/forms/fis_fis_regras_de_ipi_lista.rs");
include!("components/forms/fis_fis_regras_de_ipi_consulta.rs");
include!("components/forms/fis_fis_regras_de_ipi_hist.rs");
include!("components/forms/fis_fis_regras_de_pis_cad.rs");
include!("components/forms/fis_fis_regras_de_pis_lista.rs");
include!("components/forms/fis_fis_regras_de_pis_consulta.rs");
include!("components/forms/fis_fis_regras_de_pis_hist.rs");
include!("components/forms/fis_fis_regras_de_cofins_cad.rs");
include!("components/forms/fis_fis_regras_de_cofins_lista.rs");
include!("components/forms/fis_fis_regras_de_cofins_consulta.rs");
include!("components/forms/fis_fis_regras_de_cofins_hist.rs");
include!("components/forms/fis_fis_regras_de_iss_cad.rs");
include!("components/forms/fis_fis_regras_de_iss_lista.rs");
include!("components/forms/fis_fis_regras_de_iss_consulta.rs");
include!("components/forms/fis_fis_regras_de_iss_hist.rs");
include!("components/forms/fis_fis_aliquotas_interestaduais_cad.rs");
include!("components/forms/fis_fis_aliquotas_interestaduais_lista.rs");
include!("components/forms/fis_fis_aliquotas_interestaduais_consulta.rs");
include!("components/forms/fis_fis_aliquotas_interestaduais_hist.rs");
include!("components/forms/fis_fis_beneficios_fiscais_cad.rs");
include!("components/forms/fis_fis_beneficios_fiscais_lista.rs");
include!("components/forms/fis_fis_beneficios_fiscais_consulta.rs");
include!("components/forms/fis_fis_beneficios_fiscais_hist.rs");
include!("components/forms/fis_fis_regimes_tributarios_cad.rs");
include!("components/forms/fis_fis_regimes_tributarios_lista.rs");
include!("components/forms/fis_fis_regimes_tributarios_consulta.rs");
include!("components/forms/fis_fis_regimes_tributarios_hist.rs");
include!("components/forms/fis_fis_municipios_cad.rs");
include!("components/forms/fis_fis_municipios_lista.rs");
include!("components/forms/fis_fis_municipios_consulta.rs");
include!("components/forms/fis_fis_municipios_hist.rs");
include!("components/forms/fis_fis_estados_cad.rs");
include!("components/forms/fis_fis_estados_lista.rs");
include!("components/forms/fis_fis_estados_consulta.rs");
include!("components/forms/fis_fis_estados_hist.rs");
include!("components/forms/fis_fis_paises_cad.rs");
include!("components/forms/fis_fis_paises_lista.rs");
include!("components/forms/fis_fis_paises_consulta.rs");
include!("components/forms/fis_fis_paises_hist.rs");
include!("components/forms/fis_fis_servicos_da_lc_116_cad.rs");
include!("components/forms/fis_fis_servicos_da_lc_116_lista.rs");
include!("components/forms/fis_fis_servicos_da_lc_116_consulta.rs");
include!("components/forms/fis_fis_servicos_da_lc_116_hist.rs");
include!("components/forms/fis_fis_obrigacoes_acessorias_cad.rs");
include!("components/forms/fis_fis_obrigacoes_acessorias_lista.rs");
include!("components/forms/fis_fis_obrigacoes_acessorias_consulta.rs");
include!("components/forms/fis_fis_obrigacoes_acessorias_hist.rs");
include!("components/forms/fis_fis_contabilistas_cad.rs");
include!("components/forms/fis_fis_contabilistas_lista.rs");
include!("components/forms/fis_fis_contabilistas_consulta.rs");
include!("components/forms/fis_fis_contabilistas_hist.rs");
include!("components/forms/fis_fis_certificados_digitais_cad.rs");
include!("components/forms/fis_fis_certificados_digitais_lista.rs");
include!("components/forms/fis_fis_certificados_digitais_consulta.rs");
include!("components/forms/fis_fis_certificados_digitais_hist.rs");
include!("components/forms/fis_fis_series_de_notas_cad.rs");
include!("components/forms/fis_fis_series_de_notas_lista.rs");
include!("components/forms/fis_fis_series_de_notas_consulta.rs");
include!("components/forms/fis_fis_series_de_notas_hist.rs");
include!("components/forms/fis_fis_mensagens_fiscais_cad.rs");
include!("components/forms/fis_fis_mensagens_fiscais_lista.rs");
include!("components/forms/fis_fis_mensagens_fiscais_consulta.rs");
include!("components/forms/fis_fis_mensagens_fiscais_hist.rs");
include!("components/forms/fis_fis_notas_fiscais_eletronicas_cad.rs");
include!("components/forms/fis_fis_notas_fiscais_eletronicas_lista.rs");
include!("components/forms/fis_fis_notas_fiscais_eletronicas_consulta.rs");
include!("components/forms/fis_fis_notas_fiscais_eletronicas_hist.rs");
include!("components/forms/fis_fis_notas_de_servico_cad.rs");
include!("components/forms/fis_fis_notas_de_servico_lista.rs");
include!("components/forms/fis_fis_notas_de_servico_consulta.rs");
include!("components/forms/fis_fis_notas_de_servico_hist.rs");
include!("components/forms/fis_fis_conhecimentos_de_transporte_cad.rs");
include!("components/forms/fis_fis_conhecimentos_de_transporte_lista.rs");
include!("components/forms/fis_fis_conhecimentos_de_transporte_consulta.rs");
include!("components/forms/fis_fis_conhecimentos_de_transporte_hist.rs");
include!("components/forms/fis_fis_manifestos_de_carga_cad.rs");
include!("components/forms/fis_fis_manifestos_de_carga_lista.rs");
include!("components/forms/fis_fis_manifestos_de_carga_consulta.rs");
include!("components/forms/fis_fis_manifestos_de_carga_hist.rs");
include!("components/forms/fis_fis_cartas_de_correcao_cad.rs");
include!("components/forms/fis_fis_cartas_de_correcao_lista.rs");
include!("components/forms/fis_fis_cartas_de_correcao_consulta.rs");
include!("components/forms/fis_fis_cartas_de_correcao_hist.rs");
include!("components/forms/fis_fis_cancelamentos_de_nota_cad.rs");
include!("components/forms/fis_fis_cancelamentos_de_nota_lista.rs");
include!("components/forms/fis_fis_cancelamentos_de_nota_consulta.rs");
include!("components/forms/fis_fis_cancelamentos_de_nota_hist.rs");
include!("components/forms/fis_fis_inutilizacoes_cad.rs");
include!("components/forms/fis_fis_inutilizacoes_lista.rs");
include!("components/forms/fis_fis_inutilizacoes_consulta.rs");
include!("components/forms/fis_fis_inutilizacoes_hist.rs");
include!("components/forms/fis_fis_apuracoes_de_icms_cad.rs");
include!("components/forms/fis_fis_apuracoes_de_icms_lista.rs");
include!("components/forms/fis_fis_apuracoes_de_icms_consulta.rs");
include!("components/forms/fis_fis_apuracoes_de_icms_hist.rs");
include!("components/forms/fis_fis_apuracoes_de_ipi_cad.rs");
include!("components/forms/fis_fis_apuracoes_de_ipi_lista.rs");
include!("components/forms/fis_fis_apuracoes_de_ipi_consulta.rs");
include!("components/forms/fis_fis_apuracoes_de_ipi_hist.rs");
include!("components/forms/fis_fis_apuracoes_de_pis_e_cofins_cad.rs");
include!("components/forms/fis_fis_apuracoes_de_pis_e_cofins_lista.rs");
include!("components/forms/fis_fis_apuracoes_de_pis_e_cofins_consulta.rs");
include!("components/forms/fis_fis_apuracoes_de_pis_e_cofins_hist.rs");
include!("components/forms/fis_fis_guias_de_recolhimento_cad.rs");
include!("components/forms/fis_fis_guias_de_recolhimento_lista.rs");
include!("components/forms/fis_fis_guias_de_recolhimento_consulta.rs");
include!("components/forms/fis_fis_guias_de_recolhimento_hist.rs");
include!("components/forms/fis_fis_sped_fiscal_cad.rs");
include!("components/forms/fis_fis_sped_fiscal_lista.rs");
include!("components/forms/fis_fis_sped_fiscal_consulta.rs");
include!("components/forms/fis_fis_sped_fiscal_hist.rs");
include!("components/forms/fis_fis_sped_contribuicoes_cad.rs");
include!("components/forms/fis_fis_sped_contribuicoes_lista.rs");
include!("components/forms/fis_fis_sped_contribuicoes_consulta.rs");
include!("components/forms/fis_fis_sped_contribuicoes_hist.rs");
include!("components/forms/fis_fis_livros_de_entrada_cad.rs");
include!("components/forms/fis_fis_livros_de_entrada_lista.rs");
include!("components/forms/fis_fis_livros_de_entrada_consulta.rs");
include!("components/forms/fis_fis_livros_de_entrada_hist.rs");
include!("components/forms/fis_fis_livros_de_saida_cad.rs");
include!("components/forms/fis_fis_livros_de_saida_lista.rs");
include!("components/forms/fis_fis_livros_de_saida_consulta.rs");
include!("components/forms/fis_fis_livros_de_saida_hist.rs");
include!("components/forms/fis_fis_livros_de_servico_cad.rs");
include!("components/forms/fis_fis_livros_de_servico_lista.rs");
include!("components/forms/fis_fis_livros_de_servico_consulta.rs");
include!("components/forms/fis_fis_livros_de_servico_hist.rs");
include!("components/forms/fis_fis_retencoes_na_fonte_cad.rs");
include!("components/forms/fis_fis_retencoes_na_fonte_lista.rs");
include!("components/forms/fis_fis_retencoes_na_fonte_consulta.rs");
include!("components/forms/fis_fis_retencoes_na_fonte_hist.rs");
include!("components/forms/fis_fis_creditos_tributarios_cad.rs");
include!("components/forms/fis_fis_creditos_tributarios_lista.rs");
include!("components/forms/fis_fis_creditos_tributarios_consulta.rs");
include!("components/forms/fis_fis_creditos_tributarios_hist.rs");
include!("components/forms/fis_fis_ajustes_de_apuracao_cad.rs");
include!("components/forms/fis_fis_ajustes_de_apuracao_lista.rs");
include!("components/forms/fis_fis_ajustes_de_apuracao_consulta.rs");
include!("components/forms/fis_fis_ajustes_de_apuracao_hist.rs");
include!("components/forms/fis_fis_escrituracoes_cad.rs");
include!("components/forms/fis_fis_escrituracoes_lista.rs");
include!("components/forms/fis_fis_escrituracoes_consulta.rs");
include!("components/forms/fis_fis_escrituracoes_hist.rs");
include!("components/forms/fis_fis_declaracoes_cad.rs");
include!("components/forms/fis_fis_declaracoes_lista.rs");
include!("components/forms/fis_fis_declaracoes_consulta.rs");
include!("components/forms/fis_fis_declaracoes_hist.rs");
