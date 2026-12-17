//! Os modos de autenticação do servidor: um ou mais ao mesmo tempo.

use aylis_core::prop::{PropKind, PropType};
use aylis_core::{Error, PropEnum, PropValue};

use crate::model::ApiAuth;

/// Como quem chama pode se identificar (o `auth` do [`ApiServer`](crate::ApiServer)): as pessoas com
/// o token e os sistemas com a chave, por exemplo. O servidor usa a credencial que vier no pedido.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ApiAuthModes(u8);

impl ApiAuthModes {
    /// Nenhum: só os provedores dos [`ApiOpenId`](crate::ApiOpenId).
    pub const NONE: ApiAuthModes = ApiAuthModes(0);
    /// `Authorization: Bearer` com o token assinado por este servidor.
    pub const JWT: ApiAuthModes = ApiAuthModes(1);
    /// Uma chave num cabeçalho; quem confere é o `auth_handler`.
    pub const API_KEY: ApiAuthModes = ApiAuthModes(1 << 1);
    /// Usuário e senha; quem confere é o `auth_handler`.
    pub const BASIC: ApiAuthModes = ApiAuthModes(1 << 2);
    /// O pedido que não traz nenhuma das outras: o `auth_handler` o lê como quiser.
    pub const CUSTOM: ApiAuthModes = ApiAuthModes(1 << 3);

    /// Na ordem dos bits, que é a do [`ApiAuth`].
    pub const NAMES: [&'static str; 4] = ["jwt", "api_key", "basic", "custom"];

    pub const fn contains(self, other: ApiAuthModes) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn union(self, other: ApiAuthModes) -> ApiAuthModes {
        ApiAuthModes(self.0 | other.0)
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn has(self, mode: ApiAuth) -> bool {
        self.0 & (1 << mode.index()) != 0
    }

    /// Os modos ligados, um por um.
    pub fn modes(self) -> Vec<ApiAuth> {
        (0..Self::NAMES.len()).filter_map(ApiAuth::from_index).filter(|m| self.has(*m)).collect()
    }

    pub fn names(self) -> Vec<String> {
        self.modes().into_iter().map(|m| m.name().to_string()).collect()
    }

    /// A partir dos nomes (`"jwt"`, `"api_key"`...). `None` se algum for inválido.
    pub fn from_names<S: AsRef<str>>(names: impl IntoIterator<Item = S>) -> Option<ApiAuthModes> {
        names.into_iter().try_fold(Self::NONE, |all, n| Some(all.union(ApiAuth::from_name(n.as_ref().trim())?.into())))
    }

    /// Um texto com os nomes separados por vírgula ou ponto e vírgula.
    pub fn parse(text: &str) -> Option<ApiAuthModes> {
        Self::from_names(text.split([',', ';']).filter(|p| !p.trim().is_empty()))
    }
}

impl Default for ApiAuthModes {
    fn default() -> Self {
        Self::JWT
    }
}

impl From<ApiAuth> for ApiAuthModes {
    fn from(mode: ApiAuth) -> Self {
        ApiAuthModes(1 << mode.index())
    }
}

impl std::ops::BitOr for ApiAuthModes {
    type Output = ApiAuthModes;
    fn bitor(self, other: ApiAuthModes) -> ApiAuthModes {
        self.union(other)
    }
}

impl From<ApiAuthModes> for PropValue {
    fn from(v: ApiAuthModes) -> Self {
        PropValue::Set(v.names())
    }
}

impl PropType for ApiAuthModes {
    const KIND: PropKind = PropKind::Set(&ApiAuthModes::NAMES);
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
        parsed.ok_or_else(|| Error::InvalidValue { property: String::new(), message: format!("modos de autenticação inválidos; use: {}", Self::NAMES.join(", ")) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bits_follow_the_enum() {
        assert_eq!(<ApiAuth as PropEnum>::NAMES, ApiAuthModes::NAMES);
        for (mode, one) in [(ApiAuth::Jwt, ApiAuthModes::JWT), (ApiAuth::ApiKey, ApiAuthModes::API_KEY), (ApiAuth::Basic, ApiAuthModes::BASIC), (ApiAuth::Custom, ApiAuthModes::CUSTOM)] {
            assert_eq!(ApiAuthModes::from(mode), one);
        }
        let two = ApiAuthModes::JWT | ApiAuthModes::API_KEY;
        assert_eq!((two.names(), ApiAuthModes::parse("api_key, jwt"), ApiAuthModes::parse("x")), (vec!["jwt".into(), "api_key".into()], Some(two), None));
    }
}
