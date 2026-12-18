//! O que é do navegador: o endereço da página e baixar um arquivo. Fora dele (o Executar da IDE),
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

/// O começo do endereço (`http://127.0.0.1:8080`) de uma página.
pub fn origin_of(url: &str) -> String {
    let host = url.find("://").map_or(0, |i| i + 3);
    let end = url[host..].find('/').map_or(url.len(), |i| host + i);
    url[..end].to_string()
}

/// O que vem depois do `#` no endereço.
pub fn page_anchor() -> String {
    #[cfg(target_arch = "wasm32")]
    if let Some(hash) = location().and_then(|l| l.hash().ok()) {
        return hash.trim_start_matches('#').to_string();
    }
    String::new()
}

/// O link de uma rota colado com a página já aberta: abre de novo, nela (o [`set_page_anchor`] não
/// passa por aqui).
pub fn follow_page_anchor() {
    #[cfg(target_arch = "wasm32")]
    if let Some(window) = web_sys::window() {
        use web_sys::wasm_bindgen::{JsCast, closure::Closure};
        let reload = Closure::<dyn Fn()>::new(|| {
            let _ = location().map(|l| l.reload());
        });
        window.set_onhashchange(Some(reload.as_ref().unchecked_ref()));
        // A página inteira vive com ele.
        reload.forget();
    }
}

/// Põe a rota no endereço, para copiar e voltar a ela.
pub fn set_page_anchor(anchor: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(history) = web_sys::window().and_then(|w| w.history().ok()) {
        let _ = history.replace_state_with_url(&web_sys::wasm_bindgen::JsValue::NULL, "", Some(&format!("#{anchor}")));
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = anchor;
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

/// Baixa um arquivo (fora do navegador, na pasta atual).
pub fn download(name: &str, bytes: &[u8]) -> Result<(), String> {
    let name: String = name.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
    let path = if cfg!(target_arch = "wasm32") { format!("download:/{name}") } else { name };
    aylis::core::files::write(&path, bytes).map_err(|e| format!("{path}: {e}"))
}
