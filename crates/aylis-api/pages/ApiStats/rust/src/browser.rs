//! O que é do navegador: o endereço e o nome da página. Fora dele (o Executar da IDE),
//! a página fala com a API do `base_url` do `httpApi`.

#[cfg(target_arch = "wasm32")]
fn location() -> Option<web_sys::Location> {
    web_sys::window().map(|w| w.location())
}

/// A pasta desta página, com a barra do fim. `default`: a do form, fora do navegador.
pub fn page_url(default: &str) -> String {
    #[cfg(target_arch = "wasm32")]
    if let Some(url) = location().and_then(|l| Some(l.origin().ok()? + &l.pathname().ok()?)) {
        return url.rfind('/').map_or(url.clone(), |i| url[..=i].to_string());
    }
    default.to_string()
}

/// O nome na aba do navegador.
pub fn set_page_title(title: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(document) = web_sys::window().and_then(|w| w.document()) {
        document.set_title(title);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = title;
}

/// Um texto no valor de um endereço (`?route=`).
pub fn encode(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}
