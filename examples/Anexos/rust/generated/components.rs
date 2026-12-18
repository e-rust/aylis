//! Os componentes dos forms com as propriedades tipadas e a struct de cada form, com os
//! componentes resolvidos ao abrir (`self.edtNome.set_text(ui, ...)`).
//! Gerado pela IDE do Aylis a cada "Gerar código": não edite.

#![allow(non_snake_case, dead_code, unused_imports, clippy::too_many_arguments)]

use aylis::prelude::handles::{self, Handle};
use aylis::prelude::{ComponentId, PropValue, Ui};

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ApiParamKind {
    #[default]
    Text,
    Integer,
    Number,
    Boolean,
    Date,
    List,
    Object,
    File,
    Files,
}

impl aylis::prelude::PropEnum for ApiParamKind {
    const NAMES: &'static [&'static str] = &["text", "integer", "number", "boolean", "date", "list", "object", "file", "files"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Text, Self::Integer, Self::Number, Self::Boolean, Self::Date, Self::List, Self::Object, Self::File, Self::Files].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ApiParamPlace {
    #[default]
    Path,
    Query,
    Header,
    Body,
}

impl aylis::prelude::PropEnum for ApiParamPlace {
    const NAMES: &'static [&'static str] = &["path", "query", "header", "body"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Path, Self::Query, Self::Header, Self::Body].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct ApiParam {
    pub name: String,
    pub place: ApiParamPlace,
    pub kind: ApiParamKind,
    pub required: bool,
    pub default: String,
    pub min: String,
    pub max: String,
    pub values: String,
    pub description: String,
}

impl ApiParam {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            name: v.get("name").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            place: v.get("place").and_then(|x| x.as_str()).and_then(<ApiParamPlace as aylis::prelude::PropEnum>::from_name).or_else(|| <ApiParamPlace as aylis::prelude::PropEnum>::from_index(0)).expect("enum"),
            kind: v.get("kind").and_then(|x| x.as_str()).and_then(<ApiParamKind as aylis::prelude::PropEnum>::from_name).or_else(|| <ApiParamKind as aylis::prelude::PropEnum>::from_index(0)).expect("enum"),
            required: v.get("required").and_then(|x| x.as_bool()).unwrap_or_default(),
            default: v.get("default").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            min: v.get("min").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            max: v.get("max").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            values: v.get("values").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            description: v.get("description").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("name".into(), aylis::json::serde_json::Value::from(self.name.clone()));
        m.insert("place".into(), aylis::json::serde_json::Value::from(aylis::prelude::PropEnum::name(self.place)));
        m.insert("kind".into(), aylis::json::serde_json::Value::from(aylis::prelude::PropEnum::name(self.kind)));
        m.insert("required".into(), aylis::json::serde_json::Value::from(self.required));
        m.insert("default".into(), aylis::json::serde_json::Value::from(self.default.clone()));
        m.insert("min".into(), aylis::json::serde_json::Value::from(self.min.clone()));
        m.insert("max".into(), aylis::json::serde_json::Value::from(self.max.clone()));
        m.insert("values".into(), aylis::json::serde_json::Value::from(self.values.clone()));
        m.insert("description".into(), aylis::json::serde_json::Value::from(self.description.clone()));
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

impl Default for ApiParam {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct ApiReply {
    pub status: i64,
    pub description: String,
    pub example: String,
}

impl ApiReply {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            status: v.get("status").and_then(|x| x.as_i64()).unwrap_or_default(),
            description: v.get("description").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            example: v.get("example").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("status".into(), aylis::json::serde_json::Value::from(self.status));
        m.insert("description".into(), aylis::json::serde_json::Value::from(self.description.clone()));
        m.insert("example".into(), aylis::json::serde_json::Value::from(self.example.clone()));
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

impl Default for ApiReply {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}
include!("components/classes/ApiFiles.rs");
include!("components/classes/ApiModule.rs");
include!("components/classes/ApiRoute.rs");
include!("components/classes/ApiServer.rs");
include!("components/classes/DataModule.rs");
include!("components/classes/Form.rs");
include!("components/classes/ServiceEvents.rs");
include!("components/forms/principal.rs");
include!("components/forms/status.rs");
include!("components/forms/conta.rs");
include!("components/forms/usuarios.rs");
include!("components/forms/anexos.rs");
