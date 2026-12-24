//! As páginas que a própria API mostra (a documentação e as estatísticas). Cada uma é um projeto web
//! do Aylis (`pages/ApiDocs` e `pages/ApiStats`): a pronta vai compactada dentro do programa, e a do
//! usuário, nos `assets` do projeto dele (`docs_page`, `stats_page`).

use crate::ApiResponse;
use crate::compression::{Accepts, Encoding};
use crate::files::{Root, Site, Wanted, script_hashes};
use crate::model::ApiCompression;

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
    /// `packs`: o servidor compacta o que entrega. As páginas prontas já vêm em gzip, e vão assim
    /// também com o Brotli ligado: abrir e compactar de novo não compensa.
    pub fn new(path: &str, root: Root, packs: bool) -> Page {
        let compression = if packs { ApiCompression::Gzip } else { ApiCompression::None };
        let site = Site { path: path.to_string(), root, store: Default::default(), index: "index.html".into(), single_page: false, max_age: 0, csp: Default::default(), compression, counters: None };
        let html = site.text("index.html").unwrap_or_default();
        let scripts = script_hashes(&html);
        // Só o código da própria página roda, e ela só fala com esta API: a credencial digitada nela
        // não tem para onde ir. Sem o service worker: a página é sempre a deste programa.
        let policy = format!(
            "default-src 'none'; script-src 'self' 'wasm-unsafe-eval' {scripts}; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; media-src 'self' blob:; \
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

    /// Como vai o que a página pede.
    pub fn encoding(&self, accepts: Accepts) -> Option<Encoding> {
        accepts.choose(self.site.compression)
    }

    /// Um arquivo dela; `None`: não existe.
    pub fn answer(&self, path: &str, query: Option<&str>, accepts: Accepts) -> Option<ApiResponse> {
        let wanted = Wanted { path: path.to_string(), query: query.map(str::to_string), page: false, accepts, ranged: false };
        self.site.answer(&wanted).ok().map(|r| r.with_header("content-security-policy", &self.policy).with_header("referrer-policy", "no-referrer"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_scripts_of_the_page_run() {
        let html = "<script src=\"x.js\"></script><script type=\"module\">a()</script><p>x</p><script>b()</script>";
        let page = Page::new("/docs", Root::memory([("index.html".to_string(), html.as_bytes().to_vec())]), true);
        let r = page.answer("/docs/", None, Accepts::default()).unwrap();
        let policy = &r.headers.iter().find(|(n, _)| n == "content-security-policy").unwrap().1;
        assert_eq!(policy.matches("sha256-").count(), 2);
        assert_eq!(page.answer("/docs", None, Accepts::default()).unwrap().status, 308);
        assert!(page.answer("/docs/nada.js", None, Accepts::default()).is_none());
        assert_eq!((page.rest("/docs/openapi.json"), page.rest("/docs2")), (Some("/openapi.json"), None));
    }
}
