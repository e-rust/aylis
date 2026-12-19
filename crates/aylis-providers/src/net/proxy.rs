//! O proxy dos pedidos HTTP fora do navegador ([`HttpProxy`]): decidido por pedido e a cada
//! redirecionamento, porque as exceções dependem do host.
//!
//! O `system` lê, no Windows, as opções de internet do usuário no registro
//! (`HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings`: `ProxyEnable`,
//! `ProxyServer` e as exceções do `ProxyOverride`, com o `<local>` = nomes sem ponto); sem proxy
//! ligado ali, valem as variáveis de ambiente, como no Linux e no macOS (`HTTPS_PROXY`,
//! `HTTP_PROXY`, `ALL_PROXY` e `NO_PROXY`, em maiúsculas ou minúsculas). O registro é mais
//! simples e confiável que o WinHTTP (que guarda a própria configuração, à parte da que o usuário
//! vê). O arquivo de configuração automática (PAC, o `AutoConfigURL`) e a detecção automática
//! (WPAD) ficam de fora: pediriam rodar o JavaScript do arquivo.
//!
//! O `ureq` fala com o proxy por `CONNECT` (um túnel) também para `http://`; um proxy que só
//! aceita `CONNECT` para a porta 443 recusa os endereços `http://` de outras portas.

use aylis_core::providers::{HttpProxy, HttpRequest, url_host};

/// O proxy para `url` (`None`: direto).
pub(super) fn proxy_for(request: &HttpRequest, url: &str) -> Result<Option<ureq::Proxy>, String> {
    match request.proxy {
        HttpProxy::None => Ok(None),
        HttpProxy::Custom => {
            let address = request.proxy_url.trim();
            if address.is_empty() {
                return Err("HTTP: o proxy `custom` está sem o `proxy_url`".into());
            }
            parse(address).map(Some).ok_or_else(|| format!("HTTP: endereço de proxy inválido: '{}'", hide_password(address)))
        }
        HttpProxy::System => Ok(system_proxy(url).as_deref().and_then(parse)),
    }
}

fn parse(address: &str) -> Option<ureq::Proxy> {
    ureq::Proxy::new(address).ok()
}

/// O endereço sem a senha (para a mensagem de erro).
fn hide_password(address: &str) -> String {
    match address.rsplit_once('@') {
        Some((_, host)) => format!("***@{host}"),
        None => address.to_string(),
    }
}

/// O endereço do proxy do sistema para `url`, ou `None` (direto).
fn system_proxy(url: &str) -> Option<String> {
    let host = url_host(url).to_ascii_lowercase();
    // Este computador vai sempre direto.
    if host == "localhost" || host == "::1" || host.starts_with("127.") {
        return None;
    }
    let https = url.trim_start().get(..6).is_some_and(|s| s.eq_ignore_ascii_case("https:"));
    #[cfg(windows)]
    if let Some(settings) = windows_settings() {
        return settings.proxy_for(&host, https);
    }
    from_env(&host, https, &|name| std::env::var(name).ok())
}

/// As variáveis de ambiente (`env` lê uma; nos testes, um mapa).
pub(super) fn from_env(host: &str, https: bool, env: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let first = |names: &[&str]| names.iter().find_map(|n| env(n).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()));
    let no_proxy = first(&["NO_PROXY", "no_proxy"]).unwrap_or_default();
    if no_proxy.split(',').any(|rule| env_rule_matches(rule, host)) {
        return None;
    }
    if https {
        first(&["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"])
    } else {
        // O `http_proxy` em minúsculas primeiro (o `HTTP_PROXY` pode vir de um cabeçalho num CGI).
        first(&["http_proxy", "HTTP_PROXY", "ALL_PROXY", "all_proxy"])
    }
}

/// Uma regra do `NO_PROXY`: `*` (todos), `exemplo.com`, `.exemplo.com` ou `*.exemplo.com` (o
/// domínio e os subdomínios), com ou sem porta.
fn env_rule_matches(rule: &str, host: &str) -> bool {
    let rule = rule.trim().to_ascii_lowercase();
    if rule == "*" {
        return true;
    }
    let rule = rule.trim_start_matches('*').trim_start_matches('.');
    let rule = if rule.starts_with('[') { rule.split(']').next().unwrap_or_default().trim_start_matches('[') } else { rule.split(':').next().unwrap_or_default() };
    !rule.is_empty() && (host == rule || host.strip_suffix(rule).is_some_and(|p| p.ends_with('.')))
}

/// As opções de internet do Windows (o que importa delas).
#[derive(Debug, Default, PartialEq)]
#[cfg_attr(not(windows), allow(dead_code))] // fora do Windows, só os testes leem
pub(super) struct WindowsSettings {
    /// O `ProxyServer`: `host:porta` para tudo, ou `http=h:p;https=h:p;...` por esquema.
    pub server: String,
    /// O `ProxyOverride`: as exceções, separadas por `;`, com `*` e o `<local>`.
    pub bypass: String,
}

#[cfg_attr(not(windows), allow(dead_code))] // fora do Windows, só os testes leem
impl WindowsSettings {
    pub(super) fn proxy_for(&self, host: &str, https: bool) -> Option<String> {
        for rule in self.bypass.split(';').map(str::trim).filter(|r| !r.is_empty()) {
            if rule.eq_ignore_ascii_case("<local>") {
                // Os nomes da rede local, sem ponto (`intranet`, `servidor`).
                if !host.contains('.') && !host.contains(':') {
                    return None;
                }
            } else if glob(&rule.to_ascii_lowercase(), host) {
                return None;
            }
        }
        let server = self.server.trim();
        let address = if server.contains('=') {
            let pick = |scheme: &str| server.split(';').find_map(|p| p.split_once('=').filter(|(k, _)| k.trim().eq_ignore_ascii_case(scheme)).map(|(_, v)| v.trim().to_string()));
            if https { pick("https") } else { pick("http") }?
        } else {
            server.to_string()
        };
        if address.is_empty() {
            return None;
        }
        Some(if address.contains("://") { address } else { format!("http://{address}") })
    }
}

/// `*` vale qualquer sequência (as exceções do Windows: `*.empresa.com`, `10.*`).
#[cfg_attr(not(windows), allow(dead_code))] // fora do Windows, só os testes leem
fn glob(pattern: &str, text: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or_default();
    let Some(mut rest) = text.strip_prefix(first) else { return false };
    let parts: Vec<&str> = parts.collect();
    let Some((last, middle)) = parts.split_last() else { return rest.is_empty() };
    for part in middle {
        match rest.find(part) {
            Some(i) => rest = &rest[i + part.len()..],
            None => return false,
        }
    }
    rest.len() >= last.len() && rest.ends_with(last)
}

/// As opções de internet do usuário, se o proxy está ligado nelas.
#[cfg(windows)]
fn windows_settings() -> Option<WindowsSettings> {
    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    if registry::dword(KEY, "ProxyEnable")? == 0 {
        return None;
    }
    let server = registry::string(KEY, "ProxyServer")?;
    Some(WindowsSettings { server, bypass: registry::string(KEY, "ProxyOverride").unwrap_or_default() })
}

/// A leitura do registro pelo `RegGetValueW` (o `advapi32`, que todo programa do Windows já
/// carrega), sem uma dependência para isso.
#[cfg(windows)]
mod registry {
    use std::ffi::c_void;

    const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    const RRF_RT_REG_SZ: u32 = 0x0000_0002;
    const RRF_RT_REG_DWORD: u32 = 0x0000_0010;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(hkey: isize, sub_key: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, len: *mut u32) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    pub(super) fn dword(key: &str, name: &str) -> Option<u32> {
        let (key, name) = (wide(key), wide(name));
        let mut value = 0u32;
        let mut len = std::mem::size_of::<u32>() as u32;
        // SAFETY: as cadeias terminam em zero e vivem até o fim da chamada; `data` aponta para um
        // u32 e `len` diz o tamanho dele, que a função não passa.
        let status = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&raw mut value).cast(), &mut len) };
        (status == 0).then_some(value)
    }

    pub(super) fn string(key: &str, name: &str) -> Option<String> {
        let (key, name) = (wide(key), wide(name));
        let mut len = 0u32;
        // SAFETY: sem `data`, a função só devolve em `len` o tamanho do valor, em bytes.
        let status = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut len) };
        if status != 0 {
            return None;
        }
        let mut buffer = vec![0u16; (len as usize).div_ceil(2) + 1];
        let mut len = (buffer.len() * 2) as u32;
        // SAFETY: `buffer` tem `len` bytes, e a função não escreve além disso.
        let status = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buffer.as_mut_ptr().cast(), &mut len) };
        if status != 0 {
            return None;
        }
        let chars = &buffer[..(len as usize / 2).min(buffer.len())];
        let end = chars.iter().position(|&c| c == 0).unwrap_or(chars.len());
        Some(String::from_utf16_lossy(&chars[..end]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_windows_settings_pick_the_scheme_and_honor_the_exceptions() {
        let s = WindowsSettings { server: "proxy.empresa:3128".into(), bypass: "*.interno.com;10.*;<local>".into() };
        assert_eq!(s.proxy_for("api.exemplo.com", true).as_deref(), Some("http://proxy.empresa:3128"));
        assert_eq!(s.proxy_for("a.interno.com", true), None);
        assert_eq!(s.proxy_for("10.1.2.3", false), None);
        assert_eq!(s.proxy_for("intranet", false), None, "o <local>: nome sem ponto");
        let s = WindowsSettings { server: "http=h1:80;https=h2:443".into(), bypass: String::new() };
        assert_eq!(s.proxy_for("x.com", false).as_deref(), Some("http://h1:80"));
        assert_eq!(s.proxy_for("x.com", true).as_deref(), Some("http://h2:443"));
        let s = WindowsSettings { server: "ftp=h1:21".into(), bypass: String::new() };
        assert_eq!(s.proxy_for("x.com", true), None);
    }

    #[test]
    fn the_environment_variables_and_no_proxy() {
        let vars = |pairs: &'static [(&'static str, &'static str)]| move |name: &str| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| v.to_string());
        let env = vars(&[("https_proxy", "http://p:1"), ("HTTP_PROXY", "http://q:2"), ("NO_PROXY", "interno.com, .local, 10.0.0.5:8080")]);
        assert_eq!(from_env("api.com", true, &env).as_deref(), Some("http://p:1"));
        assert_eq!(from_env("api.com", false, &env).as_deref(), Some("http://q:2"));
        assert_eq!(from_env("interno.com", true, &env), None);
        assert_eq!(from_env("a.interno.com", true, &env), None);
        assert_eq!(from_env("xinterno.com", true, &env).as_deref(), Some("http://p:1"));
        assert_eq!(from_env("srv.local", true, &env), None);
        assert_eq!(from_env("10.0.0.5", false, &env), None);
        assert_eq!(from_env("api.com", true, &vars(&[("ALL_PROXY", "http://t:3"), ("no_proxy", "*")])), None);
        assert_eq!(from_env("api.com", true, &vars(&[("ALL_PROXY", "http://t:3")])).as_deref(), Some("http://t:3"));
        assert_eq!(from_env("api.com", true, &vars(&[])), None);
    }

    #[test]
    fn the_modes() {
        let request = |proxy, url: &str| HttpRequest::get("https://api.com/").proxy(proxy, url);
        assert!(proxy_for(&request(HttpProxy::None, "http://p:1"), "https://api.com/").unwrap().is_none());
        let p = proxy_for(&request(HttpProxy::Custom, "http://10.0.0.1:3128"), "https://api.com/").unwrap().unwrap();
        assert_eq!((p.host(), p.port()), ("10.0.0.1", 3128));
        assert!(proxy_for(&request(HttpProxy::Custom, ""), "https://api.com/").is_err());
        // O sistema nunca manda este computador para o proxy.
        assert!(proxy_for(&request(HttpProxy::System, ""), "http://127.0.0.1:8080/").unwrap().is_none());
    }

    #[test]
    fn glob_matches_like_the_windows_exceptions() {
        assert!(glob("*.a.com", "x.a.com"));
        assert!(!glob("*.a.com", "a.com"));
        assert!(glob("10.*", "10.0.0.1"));
        assert!(glob("a*c*e", "abcde"));
        assert!(!glob("a*c*e", "abcd"));
        assert!(glob("host", "host"));
        assert!(!glob("host", "host2"));
    }
}
