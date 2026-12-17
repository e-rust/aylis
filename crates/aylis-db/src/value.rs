//! Os valores: do Rust para o banco ([`ToDb`]), do banco para o Rust ([`FromDb`]) e uma linha
//! inteira para uma `struct` ou para JSON.

use std::sync::Arc;

use aylis_core::providers::{DbError, DbErrorKind, DbValue};
use aylis_core::{Date, DateTime, Time};
use serde::de::{self, DeserializeOwned, IntoDeserializer, MapAccess, SeqAccess, Visitor};
use serde::ser::{SerializeMap, Serializer};
use serde::{Deserializer, Serialize, forward_to_deserialize_any};
use serde_json::{Map, Value};

// ---------------------------------------------------------------------------
// Para o banco

/// O que pode ir num parâmetro. O `None` vai nulo; uma lista abre num `in (:codigos)`.
pub trait ToDb {
    fn to_db(&self) -> DbValue;
}

macro_rules! to_db {
    ($($type:ty: $v:ident => $value:expr),* $(,)?) => {
        $(impl ToDb for $type {
            fn to_db(&self) -> DbValue {
                let $v = self;
                $value
            }
        })*
    };
}

to_db! {
    bool: v => DbValue::Bool(*v),
    i8: v => DbValue::Int(i64::from(*v)),
    i16: v => DbValue::Int(i64::from(*v)),
    i32: v => DbValue::Int(i64::from(*v)),
    i64: v => DbValue::Int(*v),
    u8: v => DbValue::Int(i64::from(*v)),
    u16: v => DbValue::Int(i64::from(*v)),
    u32: v => DbValue::Int(i64::from(*v)),
    // O que não cabe no inteiro com sinal segue exato.
    u64: v => i64::try_from(*v).map_or_else(|_| DbValue::Decimal(v.to_string()), DbValue::Int),
    usize: v => (*v as u64).to_db(),
    f32: v => DbValue::Float(f64::from(*v)),
    f64: v => DbValue::Float(*v),
    str: v => DbValue::Text(v.to_string()),
    String: v => DbValue::Text(v.clone()),
    Vec<u8>: v => DbValue::Bytes(v.clone()),
    [u8]: v => DbValue::Bytes(v.to_vec()),
    Date: v => DbValue::Date(*v),
    Time: v => DbValue::Time(format!("{v}.{:03}", v.millisecond())),
    DateTime: v => DbValue::DateTime(format!("{v}.{:03}", v.time.millisecond())),
    DbValue: v => v.clone(),
    Map<String, Value>: v => DbValue::Json(Value::Object(v.clone()).to_string()),
    Value: v => match v {
        Value::Null => DbValue::Null,
        Value::Bool(b) => DbValue::Bool(*b),
        Value::Number(n) => n.as_i64().map(DbValue::Int).or_else(|| n.as_f64().map(DbValue::Float)).unwrap_or_default(),
        Value::String(s) => DbValue::Text(s.clone()),
        other => DbValue::Json(other.to_string()),
    },
}

impl<T: ToDb + ?Sized> ToDb for &T {
    fn to_db(&self) -> DbValue {
        (*self).to_db()
    }
}

impl<T: ToDb> ToDb for Option<T> {
    fn to_db(&self) -> DbValue {
        self.as_ref().map_or(DbValue::Null, ToDb::to_db)
    }
}

/// Os tipos que abrem numa lista (o `Vec<u8>` são bytes).
macro_rules! lists {
    ($($type:ty),*) => {
        $(
            impl ToDb for Vec<$type> {
                fn to_db(&self) -> DbValue {
                    self.as_slice().to_db()
                }
            }
            impl ToDb for [$type] {
                fn to_db(&self) -> DbValue {
                    DbValue::List(self.iter().map(ToDb::to_db).collect())
                }
            }
        )*
    };
}

lists!(bool, i16, i32, i64, u32, u64, f64, String, &str, Date, DateTime, DbValue, Value);

// ---------------------------------------------------------------------------
// Do banco

/// O que se lê de uma coluna. Aceita o que dá para converter sem perder: um `sum()` que o banco
/// devolve decimal entra num `i64` se for inteiro.
pub trait FromDb: Sized {
    fn from_db(value: &DbValue) -> Option<Self>;
}

fn integer(value: &DbValue) -> Option<i64> {
    match value {
        DbValue::Int(i) => Some(*i),
        DbValue::Bool(b) => Some(i64::from(*b)),
        DbValue::Float(f) if f.fract() == 0.0 && f.abs() < 9e15 => Some(*f as i64),
        DbValue::Decimal(s) | DbValue::Text(s) => {
            let (whole, part) = s.trim().split_once('.').unwrap_or((s.trim(), ""));
            if part.bytes().all(|b| b == b'0') { whole.parse().ok() } else { None }
        }
        _ => None,
    }
}

impl FromDb for i64 {
    fn from_db(value: &DbValue) -> Option<Self> {
        integer(value)
    }
}

macro_rules! from_integer {
    ($($type:ty),*) => { $(impl FromDb for $type {
        fn from_db(value: &DbValue) -> Option<Self> {
            <$type>::try_from(integer(value)?).ok()
        }
    })* };
}

from_integer!(i8, i16, i32, u8, u16, u32, usize);

impl FromDb for u64 {
    fn from_db(value: &DbValue) -> Option<Self> {
        match value {
            DbValue::Decimal(s) => s.parse().ok().or_else(|| integer(value)?.try_into().ok()),
            _ => integer(value)?.try_into().ok(),
        }
    }
}

impl FromDb for f64 {
    fn from_db(value: &DbValue) -> Option<Self> {
        match value {
            DbValue::Float(f) => Some(*f),
            DbValue::Int(i) => Some(*i as f64),
            DbValue::Decimal(s) | DbValue::Text(s) => s.trim().parse().ok(),
            _ => None,
        }
    }
}

impl FromDb for bool {
    fn from_db(value: &DbValue) -> Option<Self> {
        match value {
            DbValue::Bool(b) => Some(*b),
            DbValue::Int(i @ (0 | 1)) => Some(*i == 1),
            DbValue::Bytes(b) if b.len() == 1 && b[0] < 2 => Some(b[0] == 1),
            _ => None,
        }
    }
}

impl FromDb for String {
    fn from_db(value: &DbValue) -> Option<Self> {
        Some(match value {
            DbValue::Null | DbValue::Bytes(_) | DbValue::List(_) => return None,
            DbValue::Bool(b) => b.to_string(),
            DbValue::Int(i) => i.to_string(),
            DbValue::Float(f) => f.to_string(),
            DbValue::Date(d) => d.to_string(),
            DbValue::Decimal(s) | DbValue::Text(s) | DbValue::Time(s) | DbValue::DateTime(s) | DbValue::Json(s) => s.clone(),
        })
    }
}

impl FromDb for Vec<u8> {
    fn from_db(value: &DbValue) -> Option<Self> {
        match value {
            DbValue::Bytes(b) => Some(b.clone()),
            DbValue::Text(s) | DbValue::Json(s) => Some(s.clone().into_bytes()),
            _ => None,
        }
    }
}

impl FromDb for Date {
    fn from_db(value: &DbValue) -> Option<Self> {
        match value {
            DbValue::Date(d) => Some(*d),
            DbValue::DateTime(_) => DateTime::from_db(value).map(|d| d.date),
            DbValue::Text(s) => Date::parse_iso(s),
            _ => None,
        }
    }
}

impl FromDb for Time {
    fn from_db(value: &DbValue) -> Option<Self> {
        match value {
            DbValue::Time(s) | DbValue::Text(s) => Time::parse_iso(s),
            DbValue::DateTime(_) => DateTime::from_db(value).map(|d| d.time),
            _ => None,
        }
    }
}

impl FromDb for DateTime {
    fn from_db(value: &DbValue) -> Option<Self> {
        match value {
            DbValue::DateTime(s) | DbValue::Text(s) => DateTime::parse_iso(s),
            DbValue::Date(d) => Some(DateTime::new(*d, Time::default())),
            _ => None,
        }
    }
}

impl FromDb for Value {
    fn from_db(value: &DbValue) -> Option<Self> {
        Some(to_json(value))
    }
}

impl FromDb for DbValue {
    fn from_db(value: &DbValue) -> Option<Self> {
        Some(value.clone())
    }
}

impl<T: FromDb> FromDb for Option<T> {
    fn from_db(value: &DbValue) -> Option<Self> {
        if *value == DbValue::Null { Some(None) } else { T::from_db(value).map(Some) }
    }
}

/// O valor em JSON. O decimal vai como número; com mais de 15 algarismos, que um número do
/// JavaScript não guarda exato, como texto. Os bytes vão em base64.
pub fn to_json(value: &DbValue) -> Value {
    match value {
        DbValue::Null => Value::Null,
        DbValue::Bool(b) => Value::Bool(*b),
        DbValue::Int(i) => Value::from(*i),
        DbValue::Float(f) => Value::from(*f),
        DbValue::Decimal(s) => {
            let digits = s.trim_start_matches(['-', '0', '.']).bytes().filter(u8::is_ascii_digit).count();
            if digits > 15 {
                return Value::String(s.clone());
            }
            // Inteiro, sai sem o `.0`.
            integer(value).map(Value::from).or_else(|| s.parse::<f64>().ok().filter(|f| f.is_finite()).map(Value::from)).unwrap_or_else(|| Value::String(s.clone()))
        }
        DbValue::Text(s) | DbValue::Time(s) | DbValue::DateTime(s) => Value::String(s.clone()),
        DbValue::Date(d) => Value::String(d.to_string()),
        DbValue::Bytes(b) => Value::String(aylis_core::image::encode_base64(b)),
        DbValue::Json(s) => serde_json::from_str(s).unwrap_or_else(|_| Value::String(s.clone())),
        DbValue::List(items) => Value::Array(items.iter().map(to_json).collect()),
    }
}

/// `hh:nn:ss`, com os microssegundos se houver.
#[allow(dead_code)]
pub(crate) fn time_text(micros: i64) -> String {
    let (seconds, part) = (micros / 1_000_000, micros % 1_000_000);
    let text = format!("{:02}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60);
    if part == 0 { text } else { format!("{text}.{part:06}").trim_end_matches('0').to_string() }
}

/// `aaaa-mm-ddThh:nn:ss`, com os microssegundos do dia; `utc` leva o `Z`.
#[allow(dead_code)]
pub(crate) fn stamp_text(date: Date, micros: i64, utc: bool) -> String {
    format!("{date}T{}{}", time_text(micros), if utc { "Z" } else { "" })
}

// ---------------------------------------------------------------------------
// Uma linha

/// Uma linha de uma consulta. Vira JSON sozinha (`ApiResponse::json(&db.query(...)?)`), com os nomes
/// das colunas e na ordem delas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DbRow {
    pub(crate) names: Arc<Vec<String>>,
    pub(crate) values: Vec<DbValue>,
}

impl DbRow {
    /// O valor de uma coluna. Uma que não existe, um nulo num tipo que não é `Option` ou um tipo
    /// que não serve é um erro.
    pub fn get<T: FromDb>(&self, name: &str) -> Result<T, DbError> {
        let value = self.value(name).ok_or_else(|| DbError::new(DbErrorKind::Other, format!("a consulta não tem a coluna '{name}' (tem: {})", self.names.join(", "))))?;
        T::from_db(value).ok_or_else(|| wrong_type::<T>(name, value))
    }

    /// O valor como veio; `None`: a coluna não existe. O nome vale com qualquer maiúscula: cada
    /// banco devolve de um jeito.
    pub fn value(&self, name: &str) -> Option<&DbValue> {
        let at = self.names.iter().position(|n| n == name).or_else(|| self.names.iter().position(|n| n.eq_ignore_ascii_case(name)))?;
        self.values.get(at)
    }

    pub fn columns(&self) -> &[String] {
        &self.names
    }

    /// Os valores, na ordem das colunas.
    pub fn values(&self) -> &[DbValue] {
        &self.values
    }

    /// A linha numa `struct` com os campos dos nomes das colunas, ou numa tupla, na ordem.
    pub fn to<T: DeserializeOwned>(&self) -> Result<T, DbError> {
        T::deserialize(RowReader(self)).map_err(|e| DbError::new(DbErrorKind::Other, e.0))
    }
}

pub(crate) fn wrong_type<T>(name: &str, value: &DbValue) -> DbError {
    let what = match value {
        DbValue::Null => "está nula (use Option)".to_string(),
        other => format!("é {} e não serve para {}", kind(other), std::any::type_name::<T>()),
    };
    DbError::new(DbErrorKind::Other, format!("a coluna '{name}' {what}"))
}

/// O tipo, para as mensagens: o valor não vai para o log.
fn kind(value: &DbValue) -> &'static str {
    match value {
        DbValue::Null => "nula",
        DbValue::Bool(_) => "lógica",
        DbValue::Int(_) => "inteira",
        DbValue::Float(_) => "número",
        DbValue::Decimal(_) => "decimal",
        DbValue::Text(_) => "texto",
        DbValue::Bytes(_) => "bytes",
        DbValue::Date(_) => "data",
        DbValue::Time(_) => "hora",
        DbValue::DateTime(_) => "data e hora",
        DbValue::Json(_) => "JSON",
        DbValue::List(_) => "lista",
    }
}

impl Serialize for DbRow {
    fn serialize<S: Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        let mut map = out.serialize_map(Some(self.names.len()))?;
        for (name, value) in self.names.iter().zip(&self.values) {
            map.serialize_entry(name, &to_json(value))?;
        }
        map.end()
    }
}

// ---------------------------------------------------------------------------
// A linha numa struct

#[derive(Debug)]
struct Wrong(String);

impl std::fmt::Display for Wrong {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Wrong {}

impl de::Error for Wrong {
    fn custom<T: std::fmt::Display>(m: T) -> Self {
        Self(m.to_string())
    }
}

struct RowReader<'a>(&'a DbRow);

struct Columns<'a> {
    row: &'a DbRow,
    at: usize,
    /// Os campos da `struct`: o nome da coluna vira o do campo, com as maiúsculas dele.
    fields: &'static [&'static str],
}

impl<'de> MapAccess<'de> for Columns<'_> {
    type Error = Wrong;

    fn next_key_seed<K: de::DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, Wrong> {
        let Some(name) = self.row.names.get(self.at) else { return Ok(None) };
        let name = self.fields.iter().find(|f| **f == name).or_else(|| self.fields.iter().find(|f| f.eq_ignore_ascii_case(name))).copied().unwrap_or(name);
        seed.deserialize(name.into_deserializer()).map(Some)
    }

    fn next_value_seed<V: de::DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Wrong> {
        let at = self.at;
        self.at += 1;
        seed.deserialize(Cell(&self.row.values[at])).map_err(|e| Wrong(format!("a coluna '{}': {}", self.row.names[at], e.0)))
    }
}

impl<'de> SeqAccess<'de> for Columns<'_> {
    type Error = Wrong;

    fn next_element_seed<T: de::DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>, Wrong> {
        if self.at >= self.row.values.len() { Ok(None) } else { self.next_value_seed(seed).map(Some) }
    }
}

impl<'de> Deserializer<'de> for RowReader<'_> {
    type Error = Wrong;

    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Wrong> {
        v.visit_map(Columns { row: self.0, at: 0, fields: &[] })
    }

    fn deserialize_struct<V: Visitor<'de>>(self, _: &'static str, fields: &'static [&'static str], v: V) -> Result<V::Value, Wrong> {
        v.visit_map(Columns { row: self.0, at: 0, fields })
    }

    fn deserialize_tuple<V: Visitor<'de>>(self, size: usize, v: V) -> Result<V::Value, Wrong> {
        if size != self.0.values.len() {
            return Err(Wrong(format!("a consulta tem {} colunas, e a tupla, {size}", self.0.values.len())));
        }
        v.visit_seq(Columns { row: self.0, at: 0, fields: &[] })
    }

    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Wrong> {
        v.visit_some(self)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(self, _: &'static str, v: V) -> Result<V::Value, Wrong> {
        v.visit_newtype_struct(self)
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf unit
        unit_struct seq tuple_struct map enum identifier ignored_any
    }
}

/// O valor de uma coluna num campo, com as mesmas conversões do [`FromDb`].
struct Cell<'a>(&'a DbValue);

impl Cell<'_> {
    fn read<T: FromDb>(&self) -> Result<T, Wrong> {
        T::from_db(self.0).ok_or_else(|| Wrong(if *self.0 == DbValue::Null { "está nula (use Option)".into() } else { format!("é {} e não serve para {}", kind(self.0), std::any::type_name::<T>()) }))
    }
}

macro_rules! cells {
    ($($method:ident $visit:ident $type:ty),* $(,)?) => {
        $(fn $method<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Wrong> {
            v.$visit(self.read::<$type>()?)
        })*
    };
}

impl<'de> Deserializer<'de> for Cell<'_> {
    type Error = Wrong;

    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Wrong> {
        to_json(self.0).deserialize_any(v).map_err(|e| Wrong(e.to_string()))
    }

    cells! {
        deserialize_bool visit_bool bool,
        deserialize_i8 visit_i64 i64,
        deserialize_i16 visit_i64 i64,
        deserialize_i32 visit_i64 i64,
        deserialize_i64 visit_i64 i64,
        deserialize_u8 visit_u64 u64,
        deserialize_u16 visit_u64 u64,
        deserialize_u32 visit_u64 u64,
        deserialize_u64 visit_u64 u64,
        deserialize_f32 visit_f64 f64,
        deserialize_f64 visit_f64 f64,
        deserialize_str visit_string String,
        deserialize_string visit_string String,
        deserialize_bytes visit_byte_buf Vec<u8>,
        deserialize_byte_buf visit_byte_buf Vec<u8>,
    }

    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Wrong> {
        if *self.0 == DbValue::Null { v.visit_none() } else { v.visit_some(self) }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(self, _: &'static str, v: V) -> Result<V::Value, Wrong> {
        v.visit_newtype_struct(self)
    }

    fn deserialize_seq<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Wrong> {
        match self.0 {
            DbValue::Bytes(b) => v.visit_seq(de::value::SeqDeserializer::<_, Wrong>::new(b.iter().copied())),
            _ => self.deserialize_any(v),
        }
    }

    fn deserialize_enum<V: Visitor<'de>>(self, name: &'static str, variants: &'static [&'static str], v: V) -> Result<V::Value, Wrong> {
        to_json(self.0).deserialize_enum(name, variants, v).map_err(|e| Wrong(e.to_string()))
    }

    forward_to_deserialize_any! { i128 u128 char unit unit_struct tuple tuple_struct map struct identifier ignored_any }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    fn row(cells: &[(&str, DbValue)]) -> DbRow {
        DbRow { names: Arc::new(cells.iter().map(|c| c.0.to_string()).collect()), values: cells.iter().map(|c| c.1.clone()).collect() }
    }

    #[test]
    fn only_what_does_not_lose_anything() {
        let dec = |s: &str| DbValue::Decimal(s.into());
        assert_eq!((i64::from_db(&dec("10.00")), i64::from_db(&dec("10.5")), i32::from_db(&DbValue::Int(1 << 40))), (Some(10), None, None));
        assert_eq!((u64::from_db(&dec("18446744073709551615")), u32::from_db(&DbValue::Int(-1))), (Some(u64::MAX), None));
        assert_eq!((u64::MAX.to_db(), 5u64.to_db()), (dec("18446744073709551615"), DbValue::Int(5)));
        assert_eq!((bool::from_db(&DbValue::Int(1)), bool::from_db(&DbValue::Int(2)), bool::from_db(&DbValue::Bytes(vec![1]))), (Some(true), None, Some(true)));
        assert_eq!((String::from_db(&dec("1.50")), String::from_db(&DbValue::Null), Option::<String>::from_db(&DbValue::Null)), (Some("1.50".into()), None, Some(None)));
        assert_eq!(Option::<i64>::from_db(&DbValue::Text("x".into())), None);
        assert_eq!(Date::from_db(&DbValue::DateTime("2026-12-16T23:59:59".into())), Date::new(2026, 12, 16));
    }

    #[test]
    fn the_json_of_each_value() {
        let dec = |s: &str| to_json(&DbValue::Decimal(s.into())).to_string();
        assert_eq!([dec("1234.50"), dec("10.00"), dec("-0.01"), dec("12345678901234567.89"), dec("NaN")], ["1234.5", "10", "-0.01", "\"12345678901234567.89\"", "\"NaN\""]);
        let r = row(&[("b", DbValue::Int(1)), ("a", DbValue::Json("{\"x\":[1]}".into())), ("c", DbValue::Null), ("d", DbValue::Bytes(vec![1, 2, 3]))]);
        assert_eq!(serde_json::to_string(&r).unwrap(), r#"{"b":1,"a":{"x":[1]},"c":null,"d":"AQID"}"#);
    }

    #[test]
    fn a_row_in_a_struct() {
        #[derive(Debug, Deserialize, PartialEq)]
        #[serde(rename_all = "lowercase")]
        enum Estado {
            Aberto,
        }
        #[derive(Debug, Deserialize, PartialEq)]
        struct Endereco {
            rua: String,
        }
        #[derive(Debug, Deserialize, PartialEq)]
        struct Pedido {
            id: i32,
            total: f64,
            soma: i64,
            pago: bool,
            nota: Option<String>,
            data: Date,
            estado: Estado,
            endereco: Endereco,
            dados: Vec<u8>,
            #[serde(default)]
            novo: i64,
        }
        let cells = [
            ("ID", DbValue::Int(7)),
            ("total", DbValue::Decimal("10.50".into())),
            ("soma", DbValue::Decimal("30".into())),
            ("pago", DbValue::Int(1)),
            ("nota", DbValue::Null),
            ("data", DbValue::Date(Date::new(2026, 12, 16).unwrap())),
            ("estado", DbValue::Text("aberto".into())),
            ("endereco", DbValue::Json(r#"{"rua":"A"}"#.into())),
            ("dados", DbValue::Bytes(vec![1, 2])),
            ("sobra", DbValue::Int(9)),
        ];
        let p: Pedido = row(&cells).to().unwrap();
        assert_eq!(p, Pedido { id: 7, total: 10.5, soma: 30, pago: true, nota: None, data: Date::new(2026, 12, 16).unwrap(), estado: Estado::Aberto, endereco: Endereco { rua: "A".into() }, dados: vec![1, 2], novo: 0 });
        let e = row(&cells[1..]).to::<Pedido>().unwrap_err().message;
        assert!(e.contains("id"), "{e}");
        let e = row(&[("id", DbValue::Null)]).to::<Pedido>().unwrap_err().message;
        assert!(e.contains("'id'") && e.contains("nula"), "{e}");
        let pair: (i64, Option<String>) = row(&[("a", DbValue::Int(1)), ("b", DbValue::Null)]).to().unwrap();
        assert_eq!(pair, (1, None));
        assert!(row(&[("a", DbValue::Int(1))]).to::<(i64, i64)>().is_err());
        let map: Map<String, Value> = row(&[("a", DbValue::Int(1))]).to().unwrap();
        assert_eq!(map["a"], 1);
    }

    #[test]
    fn a_column_by_name() {
        let r = row(&[("Nome", DbValue::Text("Ana".into())), ("idade", DbValue::Null)]);
        assert_eq!((r.get::<String>("nome").unwrap(), r.get::<Option<i64>>("idade").unwrap()), ("Ana".into(), None));
        assert!(r.get::<i64>("idade").unwrap_err().message.contains("Option"));
        assert!(r.get::<i64>("email").unwrap_err().message.contains("Nome, idade"));
        let e = r.get::<i64>("nome").unwrap_err().message;
        assert!(e.contains("texto") && !e.contains("Ana"), "{e}");
    }
}
