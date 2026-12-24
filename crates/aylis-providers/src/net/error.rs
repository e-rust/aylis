//! Por que um pedido HTTP não deu certo ([`HttpError`]), o endereço com parâmetros
//! ([`HttpRequestQuery`], [`percent_encode`]) e o endereço relativo no navegador.

use std::fmt;

use aylis_core::PropEnum;
use aylis_core::providers::{HTTP_CANCELLED, HttpRequest};
use serde::{Deserialize, Serialize};

/// O tipo da falha de um pedido HTTP.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HttpErrorKind {
    /// Não houve falha.
    #[default]
    None,
    /// Sem rede, o servidor fora do ar ou a conexão que caiu no meio. No navegador, também o CORS e
    /// o certificado recusado: ele não diz qual foi.
    Network,
    /// O prazo acabou (o do pedido ou o de conectar).
    Timeout,
    /// A conexão segura falhou: o certificado vencido, de outro endereço ou de quem não se conhece.
    Tls,
    /// O servidor respondeu com um erro (4xx ou 5xx): veja o `status`.
    Status,
    /// O app cancelou.
    Cancelled,
    /// A resposta passou do `max_response_size`.
    TooLarge,
    /// O pedido não saiu: o endereço, um cabeçalho ou o proxy não servem, ou o `http://` sem o
    /// `allow_http`.
    Invalid,
    /// O arquivo do `download` não pôde ser gravado.
    File,
    /// Outra falha, ou a de um provedor que não diz qual foi.
    Other,
}

impl PropEnum for HttpErrorKind {
    const NAMES: &'static [&'static str] = &["none", "network", "timeout", "tls", "status", "cancelled", "too_large", "invalid", "file", "other"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::None, Self::Network, Self::Timeout, Self::Tls, Self::Status, Self::Cancelled, Self::TooLarge, Self::Invalid, Self::File, Self::Other].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// A falha de um pedido HTTP: o tipo, para o app decidir, e o texto, para mostrar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HttpError {
    pub kind: HttpErrorKind,
    pub message: String,
}

impl HttpError {
    pub fn new(kind: HttpErrorKind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into() }
    }

    pub(super) fn invalid(message: impl Into<String>) -> Self {
        Self::new(HttpErrorKind::Invalid, message)
    }

    pub(super) fn cancelled() -> Self {
        Self::new(HttpErrorKind::Cancelled, HTTP_CANCELLED)
    }

    pub(super) fn too_large(limit: u64) -> Self {
        Self::new(HttpErrorKind::TooLarge, format!("HTTP: resposta maior que o limite ({limit} bytes)"))
    }

    /// O erro em texto de um provedor do app.
    pub(super) fn of_provider(message: String) -> Self {
        if message == HTTP_CANCELLED { Self::cancelled() } else { Self::new(HttpErrorKind::Other, message) }
    }

    /// Tentar de novo mais tarde pode dar certo (a rede ou o prazo).
    pub fn is_temporary(&self) -> bool {
        matches!(self.kind, HttpErrorKind::Network | HttpErrorKind::Timeout)
    }
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for HttpError {}

impl From<HttpError> for String {
    fn from(e: HttpError) -> String {
        e.message
    }
}

/// Um texto para dentro de um endereço: o que não é letra, número nem `-_.~` vira `%XX` (em UTF-8).
pub fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Os parâmetros do endereço de um [`HttpRequest`], codificados.
///
/// ```
/// use aylis_core::providers::HttpRequest;
/// use aylis_providers::net::HttpRequestQuery;
/// let r = HttpRequest::get("/busca?pagina=1#fim").query("texto", "café & pão").query("limite", 10);
/// assert_eq!(r.url, "/busca?pagina=1&texto=caf%C3%A9%20%26%20p%C3%A3o&limite=10#fim");
/// ```
pub trait HttpRequestQuery: Sized {
    /// Acrescenta um parâmetro; o mesmo nome outra vez manda os dois.
    fn query(self, name: &str, value: impl fmt::Display) -> Self;

    /// Como [`query`](Self::query); `None` não vai.
    fn query_opt(self, name: &str, value: Option<impl fmt::Display>) -> Self {
        match value {
            Some(v) => self.query(name, v),
            None => self,
        }
    }
}

impl HttpRequestQuery for HttpRequest {
    fn query(mut self, name: &str, value: impl fmt::Display) -> Self {
        add_query(&mut self.url, name, &value.to_string());
        self
    }
}

/// Acrescenta um parâmetro codificado, antes do `#`.
pub(super) fn add_query(url: &mut String, name: &str, value: &str) {
    let at = url.find('#').unwrap_or(url.len());
    let mark = match url[..at].find('?') {
        None => "?",
        Some(_) if url[..at].ends_with(['?', '&']) => "",
        Some(_) => "&",
    };
    url.insert_str(at, &format!("{mark}{}={}", percent_encode(name), percent_encode(value)));
}

/// `url` com os parâmetros de um JSON: um objeto (uma lista repete o nome; `null` não vai) ou a lista
/// de `{name, value}`.
pub(super) fn build_url(url: &str, params: &str) -> Result<String, String> {
    use serde_json::Value;
    let mut url = url.trim().to_string();
    if params.trim().is_empty() {
        return Ok(url);
    }
    let bad = || "os parâmetros vão num objeto JSON ({\"nome\": \"valor\"}) ou numa lista de {name, value}".to_string();
    let mut add = |name: &str, value: &Value| {
        match value {
            Value::Null => {}
            Value::String(s) => add_query(&mut url, name, s),
            Value::Bool(_) | Value::Number(_) => add_query(&mut url, name, &value.to_string()),
            _ => return Err(format!("{name}: o valor de um parâmetro é um texto, um número ou sim/não")),
        }
        Ok(())
    };
    match serde_json::from_str(params).map_err(|e| format!("{}: {e}", bad()))? {
        Value::Object(map) => {
            for (name, value) in &map {
                match value {
                    Value::Array(list) => list.iter().try_for_each(|v| add(name, v))?,
                    v => add(name, v)?,
                }
            }
        }
        Value::Array(list) => {
            for item in &list {
                let name = item["name"].as_str().filter(|n| !n.is_empty()).ok_or_else(bad)?;
                add(name, &item["value"])?;
            }
        }
        _ => return Err(bad()),
    }
    Ok(url)
}

/// O endereço relativo na origem da página (`https://app.exemplo.com`); `None`: já é completo.
pub(super) fn on_origin(url: &str, origin: &str) -> Option<String> {
    let url = url.trim();
    // Com um esquema (`https:`, `data:`) antes do caminho, já é completo.
    let scheme = url.split(['/', '?', '#']).next().is_some_and(|s| s.contains(':'));
    (!scheme && origin.contains("://")).then(|| format!("{}/{}", origin.trim_end_matches('/'), url.trim_start_matches(['/', '\\'])))
}

/// A origem da página (só no navegador, e só de uma página que veio de um servidor).
pub(super) fn page_origin() -> Option<String> {
    #[cfg(all(target_arch = "wasm32", feature = "http"))]
    return web_sys::window().and_then(|w| w.location().origin().ok()).filter(|o| o.starts_with("http"));
    #[cfg(not(all(target_arch = "wasm32", feature = "http")))]
    None
}

/// Completa o endereço relativo com a origem da página. Ela já veio de lá: o `http://` da origem
/// vale também para o pedido.
pub(super) fn complete(request: &mut HttpRequest) {
    if let Some(origin) = page_origin() {
        if let Some(url) = on_origin(&request.url, &origin) {
            request.url = url;
        }
        let same = request.url.strip_prefix(origin.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?', '#']));
        request.allow_http |= same;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parameters_go_encoded() {
        let q = |url: &str, name: &str, value: &str| HttpRequest::get(url).query(name, value).url;
        assert_eq!(q("/a", "x y", "á&b=c+d/é"), "/a?x%20y=%C3%A1%26b%3Dc%2Bd%2F%C3%A9");
        assert_eq!(q("/a?", "b", "1"), "/a?b=1");
        assert_eq!(q("/a?b=1&", "b", "2"), "/a?b=1&b=2");
        assert_eq!(q("/a#x?y", "b", "\r\n#"), "/a?b=%0D%0A%23#x?y");
        assert_eq!(HttpRequest::get("/a").query_opt("b", None::<i64>).query_opt("c", Some(2.5)).url, "/a?c=2.5");

        assert_eq!(build_url("/a", r#"{"id": [1, 2], "nome": "Zé", "sim": true, "vazio": null}"#).unwrap(), "/a?id=1&id=2&nome=Z%C3%A9&sim=true");
        assert_eq!(build_url("/a", r#"[{"name": "z", "value": "1"}, {"name": "a", "value": "2"}]"#).unwrap(), "/a?z=1&a=2");
        assert_eq!(build_url(" /a ", "").unwrap(), "/a");
        for bad in ["nome=1", "7", r#"{"a": {"b": 1}}"#, r#"[{"value": 1}]"#] {
            assert!(build_url("/a", bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_relative_address_goes_to_the_page_origin() {
        let on = |url: &str| on_origin(url, "http://10.0.0.5:8080");
        assert_eq!(on("/api/x?u=http://y").as_deref(), Some("http://10.0.0.5:8080/api/x?u=http://y"));
        assert_eq!(on("dados.json").as_deref(), Some("http://10.0.0.5:8080/dados.json"));
        assert_eq!(on("//outro.com/x").as_deref(), Some("http://10.0.0.5:8080/outro.com/x"), "nunca outro servidor");
        assert_eq!((on("https://a.com/x"), on("data:text/plain,x")), (None, None));
        assert_eq!(on_origin("/x", "null"), None, "uma página aberta do disco");
    }

    #[test]
    fn the_names_of_the_kinds() {
        for (i, name) in HttpErrorKind::NAMES.iter().enumerate() {
            let kind = HttpErrorKind::from_index(i).unwrap();
            assert_eq!(kind.index(), i);
            assert_eq!(serde_json::to_value(kind).unwrap(), *name);
        }
        assert_eq!(HttpError::of_provider(HTTP_CANCELLED.into()).kind, HttpErrorKind::Cancelled);
    }
}
