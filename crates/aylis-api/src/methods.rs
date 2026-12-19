//! Os métodos que uma rota atende (o `methods` do [`ApiRoute`](crate::ApiRoute)): um só, como
//! quase sempre, ou vários para uma rota antiga que responde igual a GET e a POST, com um handler
//! só (relatado por um app, 18/12). `any` são todos.

use aylis_core::prop::{PropKind, PropType};
use aylis_core::{Error, PropEnum, PropValue};

use crate::model::ApiMethod;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ApiMethods(u8);

impl ApiMethods {
    pub const NONE: ApiMethods = ApiMethods(0);
    pub const GET: ApiMethods = ApiMethods(1);
    pub const POST: ApiMethods = ApiMethods(1 << 1);
    pub const PUT: ApiMethods = ApiMethods(1 << 2);
    pub const PATCH: ApiMethods = ApiMethods(1 << 3);
    pub const DELETE: ApiMethods = ApiMethods(1 << 4);
    /// Todos.
    pub const ANY: ApiMethods = ApiMethods(0b1_1111);

    /// Na ordem dos bits, que é a do [`ApiMethod`].
    pub const NAMES: [&'static str; 5] = ["get", "post", "put", "patch", "delete"];

    pub const fn contains(self, other: ApiMethods) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn union(self, other: ApiMethods) -> ApiMethods {
        ApiMethods(self.0 | other.0)
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn has(self, method: ApiMethod) -> bool {
        self.0 & (1 << method.index()) != 0
    }

    /// Os métodos ligados, na ordem do [`ApiMethod`] (o primeiro é o que a rota mostra).
    pub fn methods(self) -> Vec<ApiMethod> {
        (0..Self::NAMES.len()).filter_map(ApiMethod::from_index).filter(|m| self.has(*m)).collect()
    }

    /// O primeiro (GET quando não há nenhum).
    pub fn first(self) -> ApiMethod {
        self.methods().first().copied().unwrap_or_default()
    }

    pub fn names(self) -> Vec<String> {
        self.methods().into_iter().map(|m| m.name().to_string()).collect()
    }

    /// Como vai no HTTP, separados por vírgula (`GET, POST`).
    pub fn verbs(self) -> String {
        self.methods().into_iter().map(ApiMethod::verb).collect::<Vec<_>>().join(", ")
    }

    /// A partir dos nomes (`"get"`, `"post"`... ou `"any"`). `None` se algum for inválido.
    pub fn from_names<S: AsRef<str>>(names: impl IntoIterator<Item = S>) -> Option<ApiMethods> {
        names.into_iter().try_fold(Self::NONE, |all, n| match n.as_ref().trim().to_ascii_lowercase().as_str() {
            "any" => Some(Self::ANY),
            name => Some(all.union(ApiMethod::from_name(name)?.into())),
        })
    }

    /// Um texto com os nomes separados por vírgula ou ponto e vírgula.
    pub fn parse(text: &str) -> Option<ApiMethods> {
        Self::from_names(text.split([',', ';']).filter(|p| !p.trim().is_empty()))
    }
}

impl Default for ApiMethods {
    fn default() -> Self {
        Self::GET
    }
}

impl From<ApiMethod> for ApiMethods {
    fn from(method: ApiMethod) -> Self {
        ApiMethods(1 << method.index())
    }
}

impl std::ops::BitOr for ApiMethods {
    type Output = ApiMethods;
    fn bitor(self, other: ApiMethods) -> ApiMethods {
        self.union(other)
    }
}

impl From<ApiMethods> for PropValue {
    fn from(v: ApiMethods) -> Self {
        PropValue::Set(v.names())
    }
}

impl PropType for ApiMethods {
    const KIND: PropKind = PropKind::Set(&ApiMethods::NAMES);
    fn to_value(&self) -> PropValue {
        (*self).into()
    }
    fn from_value(value: PropValue) -> aylis_core::Result<Self> {
        let parsed = match &value {
            PropValue::Null => Some(Self::NONE),
            PropValue::Set(names) => Self::from_names(names),
            PropValue::String(s) | PropValue::Enum(s) => Self::parse(s),
            _ => return Err(Error::TypeMismatch { property: String::new(), expected: "set", got: value.kind_name() }),
        };
        parsed.ok_or_else(|| Error::InvalidValue { property: String::new(), message: format!("métodos inválidos; use: {} ou any", Self::NAMES.join(", ")) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bits_follow_the_enum() {
        assert_eq!(<ApiMethod as PropEnum>::NAMES, ApiMethods::NAMES);
        let two = ApiMethods::GET | ApiMethods::POST;
        assert_eq!((two.names(), two.verbs(), two.first()), (vec!["get".to_string(), "post".to_string()], "GET, POST".to_string(), ApiMethod::Get));
        assert_eq!(ApiMethods::parse("post; GET"), Some(two));
        assert_eq!(ApiMethods::parse("any"), Some(ApiMethods::ANY));
        assert_eq!(ApiMethods::ANY.methods().len(), 5);
        assert_eq!(ApiMethods::parse("head"), None);
    }
}
