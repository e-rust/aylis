//! Os arquivos que a API entrega ao navegador (o [`ApiFiles`](crate::ApiFiles)): de uma pasta, dos
//! `assets` do projeto (embutidos no executável) ou postos na memória pelo código.

use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use hyper::body::Bytes;

use crate::context::{Source, content_type_of};
use crate::metrics::Counters;
use crate::{ApiError, ApiResponse};

/// Menor que isto, compactar não compensa.
const PACK_ABOVE: usize = 1024;
/// De um arquivo maior, numa pasta, vai o original: compactar exigiria lê-lo inteiro.
const PACK_BELOW: u64 = 16 * 1024 * 1024;
/// A memória para os compactados de uma pasta.
const PACKED_SIZE: usize = 32 * 1024 * 1024;

/// Um arquivo na memória.
pub(crate) struct Loaded {
    /// Vazio até alguém pedir, num que veio já compactado.
    bytes: OnceLock<Bytes>,
    /// Sem as aspas.
    etag: String,
    /// Compactado no primeiro pedido; `None`: não compensa.
    packed: OnceLock<Option<Bytes>>,
}

impl Loaded {
    fn new(bytes: Vec<u8>) -> Arc<Loaded> {
        Arc::new(Loaded { etag: Self::etag(&bytes), bytes: OnceLock::from(Bytes::from(bytes)), packed: OnceLock::new() })
    }

    /// De um conteúdo em gzip dentro do programa: vai assim para o navegador, sem abrir na memória.
    fn packed(bytes: &'static [u8]) -> Arc<Loaded> {
        Arc::new(Loaded { etag: Self::etag(bytes), bytes: OnceLock::new(), packed: OnceLock::from(Some(Bytes::from_static(bytes))) })
    }

    fn etag(bytes: &[u8]) -> String {
        ring::digest::digest(&ring::digest::SHA256, bytes).as_ref()[..12].iter().map(|b| format!("{b:02x}")).collect()
    }

    fn bytes(&self) -> &Bytes {
        self.bytes.get_or_init(|| {
            let mut out = Vec::new();
            if let Some(Some(packed)) = self.packed.get() {
                let _ = flate2::read::GzDecoder::new(&packed[..]).read_to_end(&mut out);
            }
            out.into()
        })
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

/// De onde vêm os arquivos, além dos postos pelo código.
pub(crate) enum Root {
    /// Com os compactados dela: o `ETag` do original e os bytes.
    Folder { path: PathBuf, packed: Mutex<HashMap<String, (String, Bytes)>> },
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
        Root::Memory(files.into_iter().map(|(name, bytes)| (name, Loaded::new(bytes))).collect())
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
    pub gzip: bool,
    /// Pediu só uma parte (um vídeo, um download que continua).
    pub ranged: bool,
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
        let pack = wanted.gzip && !wanted.ranged && can_pack(kind);
        let found = match (self.store.get(key), &self.root) {
            (Some(f), _) => Some(from_memory(&f, pack, wanted.ranged)),
            (None, Root::Memory(files)) => files.get(key).map(|f| from_memory(f, pack, wanted.ranged)),
            (None, Root::Folder { path, packed }) => from_folder(path, packed, key, pack)?,
        };
        let Some((source, etag, zipped)) = found else { return Ok(None) };
        let mut r = ApiResponse { status: 200, headers: vec![("content-type".into(), kind.into())], body: Vec::new(), source: Some(source) };
        // O compactado é outro conteúdo, com outro `ETag`.
        r = if zipped { r.with_header("content-encoding", "gzip").with_header("etag", format!("\"{etag}-gz\"")) } else { r.with_header("etag", format!("\"{etag}\"")) };
        if can_pack(kind) {
            r = r.with_header("vary", "Accept-Encoding");
        }
        // A página aponta para os outros arquivos: confere sempre se mudou.
        let fixed = self.max_age > 0 && !kind.starts_with("text/html");
        Ok(Some(r.with_header("cache-control", if fixed { format!("public, max-age={}", self.max_age) } else { "no-cache".into() })))
    }
}

/// O conteúdo, o `ETag` do original e se vai compactado.
type Content = (Source, String, bool);

fn from_memory(f: &Loaded, pack: bool, ranged: bool) -> Content {
    let packed = if pack { f.packed.get_or_init(|| gzip(f.bytes())).clone() } else { None };
    let zipped = packed.is_some();
    let source = if ranged { Source::Seek(Box::new(Cursor::new(f.bytes().clone())), f.bytes().len() as u64) } else { Source::Shared(packed.unwrap_or_else(|| f.bytes().clone())) };
    (source, f.etag.clone(), zipped)
}

fn from_folder(root: &Path, packed: &Mutex<HashMap<String, (String, Bytes)>>, key: &str, pack: bool) -> Result<Option<Content>, ApiError> {
    let Some(file) = inside(root, key) else { return Ok(None) };
    let r = match ApiResponse::file(&file) {
        Ok(r) => r,
        Err(e) if e.status == 404 => return Ok(None),
        Err(e) => return Err(e),
    };
    let etag = r.headers.iter().find(|(n, _)| n == "etag").map(|(_, v)| v.trim_matches('"').to_string()).unwrap_or_default();
    let Some(Source::Seek(mut content, size)) = r.source else { return Ok(None) };
    if !pack || !(PACK_ABOVE as u64..=PACK_BELOW).contains(&size) {
        return Ok(Some((Source::Seek(content, size), etag, false)));
    }
    let all = || packed.lock().unwrap_or_else(|e| e.into_inner());
    let ready = all().get(key).filter(|(tag, _)| *tag == etag).map(|(_, b)| b.clone());
    if let Some(bytes) = ready {
        return Ok(Some((Source::Shared(bytes), etag, true)));
    }
    let mut whole = Vec::new();
    content.read_to_end(&mut whole)?;
    let Some(bytes) = gzip(&whole) else { return Ok(Some((Source::Shared(whole.into()), etag, false))) };
    let mut all = all();
    if all.values().map(|(_, b)| b.len()).sum::<usize>() + bytes.len() > PACKED_SIZE {
        all.clear();
    }
    all.insert(key.to_string(), (etag.clone(), bytes.clone()));
    Ok(Some((Source::Shared(bytes), etag, true)))
}

/// Os formatos que ainda não vêm compactados.
pub(crate) fn can_pack(kind: &str) -> bool {
    kind.starts_with("text/") && !kind.starts_with("text/event-stream") || ["json", "xml", "wasm", "font/ttf", "font/otf", "x-icon"].iter().any(|k| kind.contains(k)) && !kind.contains("openxml")
}

pub(crate) fn gzip(bytes: &[u8]) -> Option<Bytes> {
    if bytes.len() < PACK_ABOVE {
        return None;
    }
    let mut out = flate2::write::GzEncoder::new(Vec::with_capacity(bytes.len() / 3), flate2::Compression::default());
    out.write_all(bytes).ok()?;
    let out = out.finish().ok()?;
    (out.len() < bytes.len() / 10 * 9).then(|| out.into())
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
