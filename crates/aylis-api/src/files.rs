//! Os arquivos que a API entrega ao navegador (o [`ApiFiles`](crate::ApiFiles)): de uma pasta, dos
//! `assets` do projeto (embutidos no executável) ou postos na memória pelo código.

use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use base64::Engine;
use hyper::body::Bytes;

use crate::compression::{Accepts, Encoding, PACK_ABOVE, Packed, is_brotli_of, open_gzip, pack};
use crate::context::{Source, content_type_of};
use crate::metrics::Counters;
use crate::model::{ApiCompression, CSP_SCRIPTS};
use crate::{ApiError, ApiResponse};

/// De um arquivo maior, numa pasta, vai o original: compactar exigiria lê-lo inteiro.
const PACK_BELOW: u64 = 16 * 1024 * 1024;
/// A memória para os compactados de uma pasta.
const PACKED_SIZE: usize = 32 * 1024 * 1024;
/// O fim do nome do compactado que a publicação põe ao lado do arquivo.
const READY: &str = ".br";

/// Um arquivo na memória.
pub(crate) struct Loaded {
    /// Vazio até alguém pedir, num que veio já compactado.
    bytes: OnceLock<Bytes>,
    /// Sem as aspas.
    etag: String,
    /// Compactado no primeiro pedido de cada forma.
    packed: Packed,
    /// O Brotli que veio da publicação, ainda sem conferir (vazio: não veio).
    ready: Vec<u8>,
}

impl Loaded {
    fn new(bytes: Vec<u8>) -> Arc<Loaded> {
        Self::with_ready(bytes, Vec::new())
    }

    fn with_ready(bytes: Vec<u8>, ready: Vec<u8>) -> Arc<Loaded> {
        Arc::new(Loaded { etag: Self::etag(&bytes), bytes: OnceLock::from(Bytes::from(bytes)), packed: Packed::default(), ready })
    }

    /// De um conteúdo em gzip dentro do programa: vai assim para o navegador, sem abrir na memória.
    fn packed(bytes: &'static [u8]) -> Arc<Loaded> {
        Arc::new(Loaded { etag: Self::etag(bytes), bytes: OnceLock::new(), packed: [OnceLock::from(Some(Bytes::from_static(bytes))), OnceLock::new()], ready: Vec::new() })
    }

    fn etag(bytes: &[u8]) -> String {
        ring::digest::digest(&ring::digest::SHA256, bytes).as_ref()[..12].iter().map(|b| format!("{b:02x}")).collect()
    }

    fn bytes(&self) -> &Bytes {
        self.bytes.get_or_init(|| self.packed[0].get().and_then(|p| p.as_ref()).map(|p| open_gzip(p)).unwrap_or_default().into())
    }

    fn packed_as(&self, encoding: Encoding) -> Option<Bytes> {
        let make = || {
            if encoding == Encoding::Brotli && !self.ready.is_empty() && is_brotli_of(&self.ready, self.bytes()) {
                return Some(self.ready.clone().into());
            }
            pack(self.bytes(), encoding)
        };
        self.packed[encoding as usize].get_or_init(make).clone()
    }
}

type Files = HashMap<String, Arc<Loaded>>;

/// Os arquivos que o código põe na memória, com o caminho dentro do site. Pode ir para outra thread
/// (e para o [`set_state`](crate::set_state), para uma rota mudar um arquivo); o que muda já vale no
/// próximo pedido.
#[derive(Clone, Default)]
pub struct ApiFileStore(Arc<RwLock<Files>>);

impl ApiFileStore {
    /// Põe ou troca um arquivo (`index.html`, `js/app.js`). Vale mais que o de mesmo nome da pasta
    /// ou do projeto.
    pub fn put(&self, path: &str, content: impl Into<Vec<u8>>) -> Result<(), String> {
        let key = path.strip_prefix('/').unwrap_or(path);
        if !key.split('/').all(is_safe) {
            return Err(format!("caminho inválido: '{path}'"));
        }
        let file = Loaded::new(content.into());
        self.0.write().unwrap_or_else(|e| e.into_inner()).insert(key.to_string(), file);
        Ok(())
    }

    /// Tira um arquivo posto pelo [`put`](Self::put); `false` se não havia.
    pub fn remove(&self, path: &str) -> bool {
        self.0.write().unwrap_or_else(|e| e.into_inner()).remove(path.strip_prefix('/').unwrap_or(path)).is_some()
    }

    /// Tira todos os postos pelo [`put`](Self::put).
    pub fn clear(&self) {
        self.0.write().unwrap_or_else(|e| e.into_inner()).clear();
    }

    fn get(&self, key: &str) -> Option<Arc<Loaded>> {
        self.0.read().unwrap_or_else(|e| e.into_inner()).get(key).cloned()
    }
}

/// Os compactados de uma pasta, por arquivo e forma: o `ETag` do original e os bytes.
type PackedFiles = Mutex<HashMap<(String, Encoding), (String, Bytes)>>;

/// De onde vêm os arquivos, além dos postos pelo código.
pub(crate) enum Root {
    Folder { path: PathBuf, packed: PackedFiles },
    Memory(Files),
}

impl Root {
    /// A pasta `folder`: um caminho relativo vale ao lado do executável ou, sem ela lá, na pasta de
    /// onde o programa foi aberto.
    pub fn folder(folder: &str) -> Result<Root, String> {
        let exe = std::env::current_exe().and_then(|p| p.canonicalize()).map_err(|e| e.to_string())?;
        let beside = exe.parent().map(|d| d.join(folder)).filter(|p| p.is_dir());
        let path = beside.unwrap_or_else(|| PathBuf::from(folder)).canonicalize().ok().filter(|p| p.is_dir()).ok_or_else(|| format!("a pasta '{folder}' não existe"))?;
        if exe.starts_with(&path) {
            return Err(format!("a pasta '{folder}' tem o próprio programa, e quem abrisse o site baixaria o executável e a configuração: use uma pasta só para o site"));
        }
        Ok(Root::Folder { path, packed: Mutex::default() })
    }

    pub fn memory(files: impl IntoIterator<Item = (String, Vec<u8>)>) -> Root {
        let mut files: HashMap<String, Vec<u8>> = files.into_iter().collect();
        // O compactado da publicação vai com o arquivo dele, e não como outro arquivo do site.
        let ready: Vec<String> = files.keys().filter(|n| n.strip_suffix(READY).is_some_and(|n| files.contains_key(n))).cloned().collect();
        let mut ready: HashMap<String, Vec<u8>> = ready.into_iter().filter_map(|n| Some((n.strip_suffix(READY)?.to_string(), files.remove(&n)?))).collect();
        Root::Memory(files.into_iter().map(|(name, bytes)| (name.clone(), Loaded::with_ready(bytes, ready.remove(&name).unwrap_or_default()))).collect())
    }

    /// Os arquivos em gzip que vão dentro do programa.
    pub fn packed<const N: usize>(files: [(&str, &'static [u8]); N]) -> Root {
        Root::Memory(files.into_iter().map(|(name, bytes)| (name.to_string(), Loaded::packed(bytes))).collect())
    }
}

/// O pedido, no que interessa a um arquivo.
pub(crate) struct Wanted {
    pub path: String,
    pub query: Option<String>,
    /// É o navegador abrindo uma página, e não buscando uma imagem ou dados.
    pub page: bool,
    pub accepts: Accepts,
    /// Pediu só uma parte (um vídeo, um download que continua).
    pub ranged: bool,
}

/// O `Content-Security-Policy` de um site.
#[derive(Default)]
pub(crate) struct Csp {
    text: String,
    /// Os códigos dos scripts de cada página, com o `ETag` dela.
    scripts: Mutex<HashMap<String, (String, String)>>,
}

impl Csp {
    pub fn new(text: &str) -> Csp {
        Csp { text: text.trim().to_string(), scripts: Mutex::default() }
    }

    /// O cabeçalho de um arquivo; `html` lê a página (`None`: não é uma).
    fn header(&self, key: &str, etag: &str, html: Option<&dyn Fn() -> Option<Bytes>>) -> String {
        if !self.text.contains(CSP_SCRIPTS) {
            return self.text.clone();
        }
        let hashes = html.and_then(|read| {
            let mut all = self.scripts.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((_, hashes)) = all.get(key).filter(|(tag, _)| tag == etag) {
                return Some(hashes.clone());
            }
            let hashes = script_hashes(&String::from_utf8_lossy(&read()?));
            all.insert(key.to_string(), (etag.to_string(), hashes.clone()));
            Some(hashes)
        });
        self.text.replace(CSP_SCRIPTS, &hashes.unwrap_or_default())
    }
}

/// O código de cada `<script>` escrito na própria página, como o CSP os aceita.
pub(crate) fn script_hashes(html: &str) -> String {
    let all: Vec<String> = inline_scripts(html)
        // O navegador troca as quebras de linha antes de conferir.
        .map(|s| ring::digest::digest(&ring::digest::SHA256, s.replace("\r\n", "\n").as_bytes()))
        .map(|hash| format!("'sha256-{}'", base64::engine::general_purpose::STANDARD.encode(hash)))
        .collect();
    all.join(" ")
}

fn inline_scripts(html: &str) -> impl Iterator<Item = &str> {
    html.split("<script").skip(1).filter_map(|part| {
        let (tag, rest) = part.split_once('>')?;
        (!tag.contains("src=")).then(|| rest.split("</script>").next()).flatten()
    })
}

/// Um `ApiFiles` ligado.
pub(crate) struct Site {
    /// O começo do caminho, sem a barra do fim (vazio: a raiz).
    pub path: String,
    pub root: Root,
    pub store: ApiFileStore,
    pub index: String,
    pub single_page: bool,
    /// Segundos no navegador, para o que não é página.
    pub max_age: u32,
    pub csp: Csp,
    pub compression: ApiCompression,
    pub counters: Option<Arc<Counters>>,
}

impl Site {
    /// `path` está neste site.
    pub fn has(&self, path: &str) -> bool {
        path.strip_prefix(self.path.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    }

    /// O texto de um arquivo na memória.
    pub fn text(&self, key: &str) -> Option<String> {
        let Root::Memory(files) = &self.root else { return None };
        files.get(key).map(|f| String::from_utf8_lossy(f.bytes()).into_owned())
    }

    pub fn answer(&self, wanted: &Wanted) -> Result<ApiResponse, ApiError> {
        let missing = || ApiError::not_found("");
        let rest = wanted.path.strip_prefix(self.path.as_str()).ok_or_else(missing)?;
        let (names, slash) = segments(rest).ok_or_else(missing)?;
        let key = names.join("/");
        let index = if key.is_empty() { self.index.clone() } else { format!("{key}/{}", self.index) };
        let folder = slash || rest == "/";
        if let Some(r) = self.file(if folder { &index } else { &key }, wanted)? {
            return Ok(r);
        }
        if !folder && self.file(&index, wanted)?.is_some() {
            // Sem a barra no fim, a página acharia os arquivos dela na pasta de cima. O endereço é
            // relativo: vale também atrás de um proxy que muda o começo do caminho.
            let name = wanted.path.rsplit('/').next().unwrap_or_default();
            let query = wanted.query.as_ref().map(|q| format!("?{q}")).unwrap_or_default();
            return Ok(ApiResponse { status: 308, headers: vec![("location".into(), format!("./{name}/{query}"))], body: Vec::new(), source: None });
        }
        // O endereço é de uma tela do app (`/clientes/7`), que o código da página monta. Um arquivo
        // que falta continua sendo 404, para não chegar um HTML no lugar de um script.
        if self.single_page && wanted.page && names.last().is_none_or(|n| !n.contains('.')) {
            return self.file(&self.index, wanted)?.ok_or_else(missing);
        }
        Err(missing())
    }

    fn file(&self, key: &str, wanted: &Wanted) -> Result<Option<ApiResponse>, ApiError> {
        let kind = content_type_of(Path::new(key).extension().and_then(|e| e.to_str()).unwrap_or_default());
        // Uma parte sai sempre do original, com o `ETag` dele.
        let pack = if wanted.ranged || !can_pack(kind) { None } else { wanted.accepts.choose(self.compression) };
        let found = match (self.store.get(key), &self.root) {
            (Some(f), _) => Some(from_memory(&f, pack, wanted.ranged)),
            (None, Root::Memory(files)) => files.get(key).map(|f| from_memory(f, pack, wanted.ranged)),
            (None, Root::Folder { path, packed }) => from_folder(path, packed, key, pack)?,
        };
        let Some((source, etag, packed)) = found else { return Ok(None) };
        let mut r = ApiResponse { status: 200, headers: vec![("content-type".into(), kind.into())], body: Vec::new(), source: Some(source) };
        // O compactado é outro conteúdo, com outro `ETag`.
        r = match packed {
            Some(e) => r.with_header("content-encoding", e.name()).with_header("etag", format!("\"{etag}{}\"", e.mark())),
            None => r.with_header("etag", format!("\"{etag}\"")),
        };
        if !self.csp.text.is_empty() {
            let read = || self.whole(key);
            let policy = self.csp.header(key, &etag, kind.starts_with("text/html").then_some(&read as &dyn Fn() -> Option<Bytes>));
            r = r.with_header("content-security-policy", policy);
        }
        if can_pack(kind) && self.compression != ApiCompression::None {
            r = r.with_header("vary", "Accept-Encoding");
        }
        // A página aponta para os outros arquivos: confere sempre se mudou.
        let fixed = self.max_age > 0 && !kind.starts_with("text/html");
        Ok(Some(r.with_header("cache-control", if fixed { format!("public, max-age={}", self.max_age) } else { "no-cache".into() })))
    }

    /// O conteúdo inteiro de um arquivo, sem compactar.
    fn whole(&self, key: &str) -> Option<Bytes> {
        match (self.store.get(key), &self.root) {
            (Some(f), _) => Some(f.bytes().clone()),
            (None, Root::Memory(files)) => files.get(key).map(|f| f.bytes().clone()),
            (None, Root::Folder { path, .. }) => std::fs::read(inside(path, key)?).ok().map(Bytes::from),
        }
    }
}

/// O conteúdo, o `ETag` do original e como vai compactado.
type Content = (Source, String, Option<Encoding>);

fn from_memory(f: &Loaded, pack: Option<Encoding>, ranged: bool) -> Content {
    let packed = pack.and_then(|e| f.packed_as(e));
    let zipped = pack.filter(|_| packed.is_some());
    let source = if ranged { Source::Seek(Box::new(Cursor::new(f.bytes().clone())), f.bytes().len() as u64) } else { Source::Shared(packed.unwrap_or_else(|| f.bytes().clone())) };
    (source, f.etag.clone(), zipped)
}

fn from_folder(root: &Path, packed: &PackedFiles, key: &str, encoding: Option<Encoding>) -> Result<Option<Content>, ApiError> {
    let Some(file) = inside(root, key) else { return Ok(None) };
    let r = match ApiResponse::file(&file) {
        Ok(r) => r,
        Err(e) if e.status == 404 => return Ok(None),
        Err(e) => return Err(e),
    };
    let etag = r.headers.iter().find(|(n, _)| n == "etag").map(|(_, v)| v.trim_matches('"').to_string()).unwrap_or_default();
    let Some(Source::Seek(mut content, size)) = r.source else { return Ok(None) };
    let Some(encoding) = encoding.filter(|_| (PACK_ABOVE as u64..=PACK_BELOW).contains(&size)) else {
        return Ok(Some((Source::Seek(content, size), etag, None)));
    };
    let place = (key.to_string(), encoding);
    let all = || packed.lock().unwrap_or_else(|e| e.into_inner());
    let ready = all().get(&place).filter(|(tag, _)| *tag == etag).map(|(_, b)| b.clone());
    if let Some(bytes) = ready {
        return Ok(Some((Source::Shared(bytes), etag, Some(encoding))));
    }
    let mut whole = Vec::new();
    content.read_to_end(&mut whole)?;
    let ready = || {
        let file = inside(root, &format!("{key}{READY}")).filter(|_| encoding == Encoding::Brotli)?;
        std::fs::read(file).ok().filter(|b| is_brotli_of(b, &whole)).map(Bytes::from)
    };
    let Some(bytes) = ready().or_else(|| pack(&whole, encoding)) else { return Ok(Some((Source::Shared(whole.into()), etag, None))) };
    let mut all = all();
    if all.values().map(|(_, b)| b.len()).sum::<usize>() + bytes.len() > PACKED_SIZE {
        all.clear();
    }
    all.insert(place, (etag.clone(), bytes.clone()));
    Ok(Some((Source::Shared(bytes), etag, Some(encoding))))
}

/// Os formatos que ainda não vêm compactados.
pub(crate) fn can_pack(kind: &str) -> bool {
    kind.starts_with("text/") && !kind.starts_with("text/event-stream") || ["json", "xml", "wasm", "font/ttf", "font/otf", "x-icon"].iter().any(|k| kind.contains(k)) && !kind.contains("openxml")
}

/// Os nomes do caminho de um pedido (o `%XX` já desfeito) e se ele termina em barra. `None`: um
/// nome que não é [`is_safe`].
fn segments(path: &str) -> Option<(Vec<String>, bool)> {
    let path = path.strip_prefix('/').unwrap_or(path);
    if path.is_empty() {
        return Some((Vec::new(), false));
    }
    let (path, slash) = path.strip_suffix('/').map_or((path, false), |p| (p, true));
    let names = path.split('/').map(|part| crate::server::decode(part, false).filter(|n| is_safe(n))).collect::<Option<Vec<_>>>()?;
    Some((names, slash))
}

/// Um nome que fica na pasta, não é escondido (`.git`, `.env`) e que o Windows não lê de outro jeito
/// (`app.js::$DATA`, `nul`, `pagina.html.`).
fn is_safe(name: &str) -> bool {
    let hidden = name.starts_with('.') && name != ".well-known";
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_ascii_lowercase();
    let port = stem.strip_prefix("com").or_else(|| stem.strip_prefix("lpt")).is_some_and(|n| n.chars().count() == 1 && n.chars().all(|c| c.is_numeric()));
    let device = port || matches!(stem.as_str(), "con" | "prn" | "aux" | "nul" | "conin$" | "conout$");
    !name.is_empty() && !hidden && !device && !name.ends_with(['.', ' ']) && !name.contains(|c: char| c.is_control() || "/\\:*?\"<>|".contains(c))
}

/// O arquivo `key` da pasta, sem seguir um atalho para fora dela.
fn inside(root: &Path, key: &str) -> Option<PathBuf> {
    let file = root.join(key).canonicalize().ok()?;
    // Pelo nome verdadeiro: o curto do Windows (`GIT~1`) também chega a uma pasta escondida.
    let names = file.strip_prefix(root).ok()?;
    let safe = names.components().all(|c| c.as_os_str().to_str().is_some_and(is_safe));
    (safe && file.is_file()).then_some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scripts_written_in_the_page() {
        let html = "<script src=\"x.js\"></script><script type=\"module\">a()</script><p>x</p><script>b()</script>";
        assert_eq!(inline_scripts(html).collect::<Vec<_>>(), ["a()", "b()"]);
        // O de `alert(1)`, conferido por fora.
        assert_eq!(script_hashes("<script>alert(1)</script>"), "'sha256-bhHHL3z2vDgxUt0W3dWQOrprscmda2Y5pLsLg4GF+pI='");
        assert_eq!(script_hashes("<script>a\r\nb</script>"), script_hashes("<script>a\nb</script>"));
    }

    #[test]
    fn the_paths_that_never_leave_the_folder() {
        for bad in ["/../a", "/a/../b", "/%2e%2e/a", "/a%2fb", "/a%5cb", "//a", "//", "/a//b", "/.git/config", "/.env", "/a/%00", "/c:/x", "/app.js::$DATA", "/a.html.", "/a.html%20", "/nul", "/CON.txt", "/lpt1", "/%ff"] {
            assert!(segments(bad).is_none(), "{bad}");
        }
        let names = |p: &str| segments(p).map(|(n, slash)| (n.join("/"), slash));
        assert_eq!(names("/"), Some((String::new(), false)));
        assert_eq!(names("/js/app%20%C3%A9.js"), Some(("js/app é.js".into(), false)));
        assert_eq!(names("/ajuda/"), Some(("ajuda".into(), true)));
        assert_eq!(names("/.well-known/security.txt"), Some((".well-known/security.txt".into(), false)));
        assert_eq!(names("/comb.html"), Some(("comb.html".into(), false)));
    }
}
