//! As páginas que a própria API mostra (a documentação e as estatísticas). Cada uma é um projeto web
//! do Aylis (`pages/ApiDocs` e `pages/ApiStats`): a pronta vai compactada dentro do programa, e a do
//! usuário, nos `assets` do projeto dele (`docs_page`, `stats_page`).

use base64::Engine;

use crate::ApiResponse;
use crate::files::{Root, Site, Wanted};

/// Uma página da pasta `resources/pages`, que o `aylis-tool api-pages` refaz.
macro_rules! ready {
    ($feature:literal, $folder:literal) => {{
        #[cfg(feature = $feature)]
        let files: Option<[(&str, &[u8]); 3]> = Some([
            ("index.html", include_bytes!(concat!("../resources/pages/", $folder, "/index.html.gz"))),
            ("app.js", include_bytes!(concat!("../resources/pages/", $folder, "/app.js.gz"))),
            ("app.wasm", include_bytes!(concat!("../resources/pages/", $folder, "/app.wasm.gz"))),
        ]);
        #[cfg(not(feature = $feature))]
        let files: Option<[(&str, &[u8]); 3]> = None;
        files.map(Root::packed).ok_or(concat!("a página pronta não está neste programa (falta a feature api-", $feature, ": gere o código de novo)"))
    }};
}

/// A página pronta da documentação.
pub(crate) fn docs() -> Result<Root, &'static str> {
    ready!("docs", "docs")
}

/// A página pronta das estatísticas.
pub(crate) fn stats() -> Result<Root, &'static str> {
    ready!("stats-page", "stats")
}

/// Uma página ligada num caminho.
pub(crate) struct Page {
    site: Site,
    /// O que o navegador pode fazer nela.
    policy: String,
}

impl Page {
    pub fn new(path: &str, root: Root) -> Page {
        let site = Site { path: path.to_string(), root, store: Default::default(), index: "index.html".into(), single_page: false, max_age: 0, counters: None };
        let html = site.text("index.html").unwrap_or_default();
        let scripts: String = inline_scripts(&html).map(|s| format!(" 'sha256-{}'", base64::engine::general_purpose::STANDARD.encode(ring::digest::digest(&ring::digest::SHA256, s.as_bytes())))).collect();
        // Só o código da própria página roda, e ela só fala com esta API: a credencial digitada nela
        // não tem para onde ir. Sem o service worker: a página é sempre a deste programa.
        let policy = format!(
            "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'{scripts}; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; media-src 'self' blob:; \
             connect-src 'self'; worker-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
        );
        Page { site, policy }
    }

    pub fn has(&self, path: &str) -> bool {
        self.site.has(path)
    }

    /// O resto do caminho dentro da página (`/openapi.json`).
    pub fn rest<'a>(&self, path: &'a str) -> Option<&'a str> {
        self.site.has(path).then(|| &path[self.site.path.len()..])
    }

    /// Um arquivo dela; `None`: não existe.
    pub fn answer(&self, path: &str, query: Option<&str>, gzip: bool) -> Option<ApiResponse> {
        let wanted = Wanted { path: path.to_string(), query: query.map(str::to_string), page: false, gzip, ranged: false };
        self.site.answer(&wanted).ok().map(|r| r.with_header("content-security-policy", &self.policy).with_header("referrer-policy", "no-referrer"))
    }
}

/// O código de cada `<script>` escrito na própria página.
fn inline_scripts(html: &str) -> impl Iterator<Item = &str> {
    html.split("<script").skip(1).filter_map(|part| {
        let (tag, rest) = part.split_once('>')?;
        (!tag.contains("src=")).then(|| rest.split("</script>").next()).flatten()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_scripts_of_the_page_run() {
        let html = "<script src=\"x.js\"></script><script type=\"module\">a()</script><p>x</p><script>b()</script>";
        assert_eq!(inline_scripts(html).collect::<Vec<_>>(), ["a()", "b()"]);
        let page = Page::new("/docs", Root::memory([("index.html".to_string(), html.as_bytes().to_vec())]));
        let r = page.answer("/docs/", None, false).unwrap();
        let policy = &r.headers.iter().find(|(n, _)| n == "content-security-policy").unwrap().1;
        assert_eq!(policy.matches("sha256-").count(), 2);
        assert_eq!(page.answer("/docs", None, false).unwrap().status, 308);
        assert!(page.answer("/docs/nada.js", None, false).is_none());
        assert_eq!((page.rest("/docs/openapi.json"), page.rest("/docs2")), (Some("/openapi.json"), None));
    }
}
