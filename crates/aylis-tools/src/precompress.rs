//! Os arquivos já compactados na publicação, com o Brotli no máximo: o `app.js.br` ao lado do
//! `app.js`. Compactar assim demora segundos num arquivo grande, e a resposta de um servidor não pode
//! esperar; feito aqui, uma vez, ele só os entrega.

use std::io::Write;
use std::path::{Path, PathBuf};

use aylis_project::Project;
use sha2::{Digest, Sha256};

use crate::process::{Control, Event, LineKind, Sink};

const LEVEL: i32 = 11;
/// Menor que isto, compactar não compensa (o mesmo limite do `aylis-api`).
const ABOVE: u64 = 1024;
/// O que não vem compactado de fábrica.
const TEXTS: [&str; 16] = ["html", "htm", "js", "mjs", "css", "json", "map", "wasm", "svg", "xml", "txt", "csv", "md", "webmanifest", "ttf", "otf"];

fn brotli(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let params = brotli::enc::BrotliEncoderParams { quality: LEVEL, size_hint: bytes.len(), ..Default::default() };
    let mut out = Vec::with_capacity(bytes.len() / 4);
    brotli::BrotliCompress(&mut &*bytes, &mut out, &params).map_err(|e| format!("Brotli: {e}"))?;
    Ok(out)
}

fn beside(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".br");
    name.into()
}

/// Os arquivos de texto de uma pasta, com as subpastas.
fn texts(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(kind) = e.file_type() else { continue };
        let path = e.path();
        if kind.is_dir() {
            texts(&path, out);
        } else if kind.is_file()
            && path.extension().and_then(|x| x.to_str()).is_some_and(|x| TEXTS.contains(&x.to_ascii_lowercase().as_str()))
            && e.metadata().is_ok_and(|m| m.len() >= ABOVE)
        {
            out.push(path);
        }
    }
}

/// Os textos de `dir` que ainda não têm um `.br` ao lado: o que já tem, alguém pôs.
fn missing(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    texts(dir, &mut files);
    files.retain(|f| !beside(f).exists());
    files.sort();
    files
}

/// Põe o `.br` ao lado de cada arquivo e devolve os que gravou. O já feito vem de `cache`, pelo
/// conteúdo.
fn compress(files: Vec<PathBuf>, cache: &Path, control: &Control, sink: Sink) -> Result<Vec<PathBuf>, String> {
    let fault = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    let (mut placed, mut before, mut after) = (Vec::new(), 0u64, 0u64);
    for file in files {
        if control.is_cancelled() {
            remove(&placed);
            return Err("cancelado".into());
        }
        let made = (|| {
            let bytes = std::fs::read(&file).map_err(|e| fault(&file, e))?;
            let key: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
            let kept = cache.join(format!("{key}.br"));
            let small = match std::fs::read(&kept) {
                Ok(small) => small,
                Err(_) => {
                    let small = brotli(&bytes)?;
                    // Sem o guardado, a próxima publicação só demora mais.
                    let _ = std::fs::create_dir_all(cache).and_then(|()| std::fs::File::create(&kept)?.write_all(&small));
                    small
                }
            };
            // O que quase não diminui vai como está.
            if small.len() >= bytes.len() / 10 * 9 {
                return Ok(());
            }
            let to = beside(&file);
            placed.push(to.clone());
            std::fs::write(&to, &small).map_err(|e| fault(&to, e))?;
            (before, after) = (before + bytes.len() as u64, after + small.len() as u64);
            Ok(())
        })();
        if let Err(e) = made {
            remove(&placed);
            return Err(e);
        }
    }
    if !placed.is_empty() {
        sink(Event::Line(format!("Brotli: {} arquivo(s), de {} KB para {} KB", placed.len(), before / 1024, after / 1024), LineKind::Tool));
    }
    Ok(placed)
}

fn remove(files: &[PathBuf]) {
    for f in files {
        let _ = std::fs::remove_file(f);
    }
}

/// Onde ficam os compactados de um projeto, entre uma publicação e outra.
fn cache(project: &Project) -> PathBuf {
    project.dir().join(".aylis").join("brotli")
}

/// Compacta uma pasta publicada (o site pronto para um servidor de arquivos).
pub(crate) fn folder(project: &Project, dir: &Path, control: &Control, sink: Sink) -> Result<(), String> {
    sink(Event::Step("Compactando os arquivos (Brotli)…".into()));
    compress(missing(dir), &cache(project), control, sink).map(|_| ())
}

/// Os `.br` postos nos assets só durante a compilação: vão dentro do executável, e o projeto volta a
/// ficar como estava.
pub(crate) struct Placed {
    files: Vec<PathBuf>,
    list: PathBuf,
}

impl Drop for Placed {
    fn drop(&mut self) {
        remove(&self.files);
        let _ = std::fs::remove_file(&self.list);
    }
}

/// Os sites da API que vão no executável (`ApiFiles` com `source: project`), se ela responde em
/// Brotli.
fn sites(project: &Project) -> Vec<PathBuf> {
    use aylis_api::model::{self, ApiCompression, ApiFilesSource};
    let layouts = aylis_project::apigen::layouts(project);
    if !layouts.iter().filter_map(|(_, l)| model::server_in(l)).any(|s| s.compression == ApiCompression::Brotli) {
        return Vec::new();
    }
    let mut out: Vec<PathBuf> = layouts
        .iter()
        .flat_map(|(_, l)| model::sites_in(l))
        .filter(|s| s.enabled && s.source == ApiFilesSource::Project)
        .filter_map(|s| Some(project.dir().join(s.project_folder().ok()?)))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Compacta os sites que vão no executável, antes de compilar.
pub(crate) fn assets(project: &Project, control: &Control, sink: Sink) -> Result<Placed, String> {
    let (list, root) = (cache(project).join("placed.json"), project.dir().join("assets"));
    // Uma publicação que caiu no meio deixou os dela. A lista é um arquivo do projeto: só vale o que
    // ela diz dentro dos assets.
    let left: Vec<String> = std::fs::read(&list).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default();
    for name in left.iter().filter(|n| n.ends_with(".br") && !n.split(['/', '\\']).any(|p| p.is_empty() || p.starts_with("..") || p.contains(':'))) {
        let _ = std::fs::remove_file(root.join(name));
    }
    let _ = std::fs::remove_file(&list);
    let mut placed = Placed { files: Vec::new(), list };
    let sites = sites(project);
    if sites.is_empty() {
        return Ok(placed);
    }
    sink(Event::Step("Compactando o site da API (Brotli)…".into()));
    let mut files: Vec<PathBuf> = sites.iter().flat_map(|dir| missing(dir)).collect();
    // Um site dentro da pasta de outro.
    files.sort();
    files.dedup();
    // A lista antes dos arquivos: uma queda no meio não deixa nenhum esquecido.
    let names: Vec<String> = files.iter().filter_map(|f| Some(beside(f).strip_prefix(&root).ok()?.to_string_lossy().into_owned())).collect();
    std::fs::create_dir_all(cache(project)).and_then(|()| std::fs::write(&placed.list, serde_json::to_vec(&names).unwrap_or_default())).map_err(|e| format!("{}: {e}", placed.list.display()))?;
    placed.files = compress(files, &cache(project), control, sink)?;
    Ok(placed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_site_goes_compressed_and_the_project_stays_as_it_was() {
        let dir = std::env::temp_dir().join(format!("aylis_precompress_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let project = aylis_project::create_kind(&dir, "Loja", aylis_project::ProjectKind::Service).unwrap();
        let form_path = project.file(&project.forms[0].file);
        let form = |compression: &str| {
            let text = serde_json::json!({ "aylis": 1, "root": { "class": "DataModule", "name": "dmPrincipal", "children": [
                { "class": "ApiServer", "name": "apiServidor", "compression": compression },
                { "class": "ApiFiles", "name": "apiSite", "source": "project", "folder": "assets/site" },
            ] } });
            std::fs::write(&form_path, text.to_string()).unwrap();
        };
        let site = project.dir().join("assets/site");
        std::fs::create_dir_all(site.join("js")).unwrap();
        let text = "function soma(a, b) { return a + b; }\n".repeat(200);
        std::fs::write(site.join("js/app.js"), &text).unwrap();
        std::fs::write(site.join("pequeno.txt"), "oi").unwrap();
        std::fs::write(site.join("foto.png"), [7u8; 5000]).unwrap();
        std::fs::write(site.join("meu.css"), &text).unwrap();
        std::fs::write(site.join("meu.css.br"), "do autor").unwrap();
        let control = Control::new();
        let mut lines = Vec::new();
        let mut sink = |e: Event| if let Event::Line(t, _) = e { lines.push(t) };

        form("gzip");
        assert!(assets(&project, &control, &mut sink).unwrap().files.is_empty(), "só com o Brotli");
        form("brotli");
        let placed = assets(&project, &control, &mut sink).unwrap();
        let ready = site.join("js/app.js.br");
        assert_eq!(placed.files, [ready.clone()]);
        let mut open = Vec::new();
        brotli::BrotliDecompress(&mut &std::fs::read(&ready).unwrap()[..], &mut open).unwrap();
        assert_eq!(open, text.as_bytes());
        // Caiu no meio: a próxima tira o que ficou, e refaz.
        std::mem::forget(placed);
        std::fs::write(site.join("js/app.js"), text.replace("soma", "suma")).unwrap();
        let placed = assets(&project, &control, &mut sink).unwrap();
        assert_eq!(placed.files, [ready.clone()]);
        drop(placed);
        assert!(!ready.exists() && !cache(&project).join("placed.json").exists());
        assert_eq!(std::fs::read(site.join("meu.css.br")).unwrap(), b"do autor");
        assert_eq!(lines.len(), 2, "{lines:?}");

        // As features do código gerado.
        assert!(aylis_project::codegen::aylis_features(&project).contains(&"api-brotli"));
        form("gzip");
        assert!(!aylis_project::codegen::aylis_features(&project).contains(&"api-brotli"));

        // Uma pasta publicada fica com eles.
        folder(&project, &site, &control, &mut |_| {}).unwrap();
        assert!(ready.exists() && !site.join("foto.png.br").exists() && !site.join("pequeno.txt.br").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
