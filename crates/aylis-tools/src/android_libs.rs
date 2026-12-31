//! As bibliotecas do Maven no app do Android (o ML Kit do Google), sem o Gradle: que bibliotecas
//! cada classe do Aylis pede ([`needs`]), as dependências delas já resolvidas e fixadas, com o
//! SHA-256 ([`Lock`], `resources/android-libs.lock.json`), o download pelas origens dos pacotes
//! ([`Lock::obtain`]) e o conteúdo dos `.aar` (classes, recursos, assets, manifesto e as
//! bibliotecas nativas) pronto para o `publish` ([`unpack`], [`merge_manifests`], [`r_sources`]).
//!
//! Cada biblioteca tem uma versão só, a maior que alguém pede (a regra do Gradle), e o app leva
//! só as dependências do que os forms usam. Mudar de versão: `aylis-tool android-libs` lê os POMs
//! do Maven do Google e do Maven Central a partir de [`ROOTS`] e regrava o arquivo.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::process::Control;
use crate::toolpacks::{FileSpec, Paths, Progress, Sources};

const LOCK: &str = include_str!("../../../resources/android-libs.lock.json");
const REPOSITORIES: [&str; 2] = ["https://dl.google.com/dl/android/maven2/", "https://repo1.maven.org/maven2/"];

/// Uma classe do Aylis que usa bibliotecas do Android.
pub struct Need {
    pub class: &'static str,
    /// O código Java do Aylis que fala com a biblioteca (o nome em `android/ml/`).
    pub java: &'static str,
    /// As bibliotecas com o modelo dentro do app.
    pub bundled: &'static [&'static str],
    /// As que pegam o modelo do Google Play Services (vazio: só há a de cima).
    pub play: &'static [&'static str],
}

impl Need {
    pub fn roots(&self, play: bool) -> &'static [&'static str] {
        if play && !self.play.is_empty() { self.play } else { self.bundled }
    }
}

/// O texto em chinês, japonês... tem uma biblioteca (e um modelo) por escrita: só vão as que algum
/// `MlKitOcr` dos forms usa (`scripts`); a latina, sempre.
pub fn script_used(root: &str, scripts: &[String]) -> bool {
    match root.split(':').nth(1).and_then(|a| a.split_once("text-recognition-")) {
        Some((_, script)) => scripts.iter().any(|s| s == script),
        None => true,
    }
}

const fn need(class: &'static str, java: &'static str, bundled: &'static [&'static str], play: &'static [&'static str]) -> Need {
    Need { class, java, bundled, play }
}

/// O que cada classe pede, com as versões (`grupo:artefato:versão`).
pub const ROOTS: &[Need] = &[
    need("BarcodeScanner", "Barcodes", &["com.google.mlkit:barcode-scanning:17.3.0"], &["com.google.android.gms:play-services-mlkit-barcode-scanning:18.3.1"]),
    need("FaceDetector", "Faces", &["com.google.mlkit:face-detection:16.1.7"], &["com.google.android.gms:play-services-mlkit-face-detection:17.1.0"]),
    need("FaceMeshDetector", "FaceMesh", &["com.google.mlkit:face-mesh-detection:16.0.0-beta3"], &[]),
    need(
        "MlKitOcr",
        "Text",
        &[
            "com.google.mlkit:text-recognition:16.0.1",
            "com.google.mlkit:text-recognition-chinese:16.0.1",
            "com.google.mlkit:text-recognition-devanagari:16.0.1",
            "com.google.mlkit:text-recognition-japanese:16.0.1",
            "com.google.mlkit:text-recognition-korean:16.0.1",
        ],
        &[
            "com.google.android.gms:play-services-mlkit-text-recognition:19.0.2",
            "com.google.android.gms:play-services-mlkit-text-recognition-chinese:16.0.2",
            "com.google.android.gms:play-services-mlkit-text-recognition-devanagari:16.0.2",
            "com.google.android.gms:play-services-mlkit-text-recognition-japanese:16.0.2",
            "com.google.android.gms:play-services-mlkit-text-recognition-korean:16.0.2",
        ],
    ),
    need(
        "ImageLabeler",
        "Labels",
        &["com.google.mlkit:image-labeling:17.0.9", "com.google.mlkit:image-labeling-custom:17.0.3"],
        &["com.google.android.gms:play-services-mlkit-image-labeling:16.0.8", "com.google.android.gms:play-services-mlkit-image-labeling-custom:16.0.0-beta5"],
    ),
    need("ObjectDetector", "Objects", &["com.google.mlkit:object-detection:17.0.2", "com.google.mlkit:object-detection-custom:17.0.2"], &[]),
    need("PoseDetector", "Poses", &["com.google.mlkit:pose-detection:18.0.0-beta5", "com.google.mlkit:pose-detection-accurate:18.0.0-beta5"], &[]),
    need("SelfieSegmenter", "Selfie", &["com.google.mlkit:segmentation-selfie:16.0.0-beta6"], &[]),
    need("SubjectSegmenter", "Subjects", &["com.google.android.gms:play-services-mlkit-subject-segmentation:16.0.0-beta1"], &[]),
    need("InkRecognizer", "Ink", &["com.google.mlkit:digital-ink-recognition:19.0.0"], &[]),
    need("LanguageIdentifier", "Language", &["com.google.mlkit:language-id:17.0.6"], &["com.google.android.gms:play-services-mlkit-language-id:17.0.0"]),
    need(
        "Translator",
        "Translate",
        &["com.google.mlkit:translate:17.0.3", "com.google.mlkit:language-id:17.0.6"],
        &["com.google.mlkit:translate:17.0.3", "com.google.android.gms:play-services-mlkit-language-id:17.0.0"],
    ),
    need("SmartReply", "Replies", &["com.google.mlkit:smart-reply:17.0.4"], &["com.google.android.gms:play-services-mlkit-smart-reply:16.0.0-beta1"]),
    need("EntityExtractor", "Entities", &["com.google.mlkit:entity-extraction:16.0.0-beta6"], &[]),
    need("DocumentScanner", "DocScanner", &["com.google.android.gms:play-services-mlkit-document-scanner:16.0.0"], &[]),
    need("CodeScanner", "CodeScan", &["com.google.android.gms:play-services-code-scanner:16.1.0"], &[]),
    need("LanguageModel", "Prompt", &["com.google.mlkit:genai-prompt:1.0.0"], &[]),
    need("LanguageAgent", "Agent", &["com.google.mlkit:genai-prompt:1.0.0"], &[]),
    need("DecisionModel", "Decide", &["com.google.mlkit:genai-decision:1.0.0-alpha1"], &[]),
    need("ImageDescriber", "Describe", &["com.google.mlkit:genai-image-description:1.0.0-beta2"], &[]),
    need("TextSummarizer", "Summarize", &["com.google.mlkit:genai-summarization:1.0.0-beta1"], &[]),
    need("TextProofreader", "Proofread", &["com.google.mlkit:genai-proofreading:1.0.0-beta1"], &[]),
    need("TextRewriter", "Rewrite", &["com.google.mlkit:genai-rewriting:1.0.0-beta1"], &[]),
    need("SpeechRecognizer", "SpeechToText", &["com.google.mlkit:genai-speech-recognition:1.0.0-beta1"], &[]),
    need("SpeechTranslator", "SpeechTranslate", &["com.google.mlkit:genai-speech-translation:1.0.0-alpha1"], &[]),
    need("SpeechSynthesizer", "TextToSpeech", &["com.google.mlkit:genai-text-to-speech:1.0.0-alpha2"], &[]),
    need("TextEmbedder", "Embed", &["com.google.mlkit:genai-embedding:1.0.0-alpha2"], &[]),
];

/// O `kotlin-stdlib` traz, desde a 1.8, as classes do `-jdk7` e do `-jdk8`: com os dois, o `d8`
/// acusa classe repetida.
fn absorb(id: &mut String) {
    if id == "org.jetbrains.kotlin:kotlin-stdlib-jdk7" || id == "org.jetbrains.kotlin:kotlin-stdlib-jdk8" {
        *id = "org.jetbrains.kotlin:kotlin-stdlib".into();
    }
}

/// As classes dos forms (`used`) que pedem bibliotecas. O `TextRecognizer` usa o ML Kit no
/// Android sem provedor ligado.
pub fn needs(used: &[String]) -> Vec<&'static Need> {
    ROOTS.iter().filter(|n| used.iter().any(|u| u == n.class || (u == "TextRecognizer" && n.class == "MlKitOcr"))).collect()
}

// ---------------------------------------------------------------------------
// O arquivo de versões

/// Uma biblioteca fixada.
#[derive(Clone, Debug, PartialEq)]
pub struct Library {
    /// `grupo:artefato`.
    pub id: String,
    pub version: String,
    /// `aar` ou `jar`.
    pub kind: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    pub depends: Vec<String>,
}

impl Library {
    /// O nome no cache e nas pastas de pacotes (o do Maven se repete entre grupos).
    pub fn file_name(&self) -> String {
        format!("{}-{}.{}", self.id.replace(':', "."), self.version, self.kind)
    }

    fn spec(&self) -> FileSpec {
        FileSpec {
            name: self.file_name(),
            size: self.size,
            sha256: self.sha256.clone(),
            url: Some(self.url.clone()),
            strip: 0,
            prefix: None,
            into: String::new(),
            extract: false,
            save_as: None,
            built: None,
        }
    }
}

/// As bibliotecas fixadas, por `grupo:artefato`.
#[derive(Clone, Debug, Default)]
pub struct Lock {
    pub libraries: BTreeMap<String, Library>,
}

impl Lock {
    pub fn embedded() -> &'static Lock {
        static CELL: std::sync::OnceLock<Lock> = std::sync::OnceLock::new();
        CELL.get_or_init(|| Lock::parse(LOCK).expect("resources/android-libs.lock.json válido"))
    }

    pub fn parse(text: &str) -> Result<Lock, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let mut libraries = BTreeMap::new();
        for (id, l) in v["libraries"].as_object().ok_or("sem \"libraries\"")? {
            let text = |k: &str| l[k].as_str().unwrap_or_default().to_string();
            let library = Library {
                id: id.clone(),
                version: text("version"),
                kind: text("kind"),
                url: text("url"),
                sha256: text("sha256"),
                size: l["size"].as_u64().unwrap_or(0),
                depends: l["depends"].as_array().map(|a| a.iter().filter_map(|d| d.as_str().map(str::to_string)).collect()).unwrap_or_default(),
            };
            if !library.url.starts_with("https://") || !crate::toolpacks::is_sha256(&library.sha256) || !crate::toolpacks::plain_name(&library.file_name()) {
                return Err(format!("{id}: a URL, o SHA-256 ou o nome não vale"));
            }
            libraries.insert(id.clone(), library);
        }
        Ok(Lock { libraries })
    }

    /// As bibliotecas de `roots` (`grupo:artefato:versão`) com as dependências, em ordem. A
    /// versão é a do arquivo: a do `roots` só diz de quem se parte.
    pub fn closure(&self, roots: &[&str]) -> Result<Vec<&Library>, String> {
        let mut seen = BTreeSet::new();
        let mut queue: VecDeque<String> = roots.iter().map(|r| library_id(r)).collect();
        while let Some(id) = queue.pop_front() {
            if seen.contains(&id) {
                continue;
            }
            let l = self.libraries.get(&id).ok_or_else(|| format!("{id} não está no android-libs.lock.json (aylis-tool android-libs)"))?;
            queue.extend(l.depends.iter().cloned());
            seen.insert(id);
        }
        Ok(seen.iter().map(|id| &self.libraries[id]).collect())
    }

    /// Os arquivos no cache, conferidos: do cache, das pastas, dos espelhos ou do Maven.
    pub fn obtain(libraries: &[&Library], control: &Control, say: &mut dyn FnMut(String)) -> Result<Vec<PathBuf>, String> {
        let cache = Paths::user().ok_or("sem a pasta do usuário (USERPROFILE/HOME)")?.cache;
        let sources = Sources::configured();
        let missing: Vec<&&Library> = libraries.iter().filter(|l| !cache.join(l.file_name()).is_file()).collect();
        if !missing.is_empty() {
            let size: u64 = missing.iter().map(|l| l.size).sum();
            say(format!("Baixando {} bibliotecas do Android ({} MB, uma vez só)…", missing.len(), size.div_ceil(1024 * 1024)));
        }
        in_parallel(libraries, 6, |l| crate::toolpacks::fetch::obtain(&l.spec(), &sources, &cache, control, &mut |_: Progress| {}))
    }
}

fn library_id(coordinates: &str) -> String {
    coordinates.splitn(3, ':').take(2).collect::<Vec<_>>().join(":")
}

/// `work` de cada item em até `threads` threads, com os resultados na ordem; o primeiro erro para.
pub(crate) fn in_parallel<T: Sync, R: Send>(items: &[T], threads: usize, work: impl Fn(&T) -> Result<R, String> + Sync) -> Result<Vec<R>, String> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let failed = std::sync::atomic::AtomicBool::new(false);
    let results: Vec<std::sync::Mutex<Option<Result<R, String>>>> = items.iter().map(|_| std::sync::Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..threads.min(items.len()) {
            scope.spawn(|| {
                while !failed.load(std::sync::atomic::Ordering::Relaxed) {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(item) = items.get(i) else { return };
                    let result = work(item);
                    failed.fetch_or(result.is_err(), std::sync::atomic::Ordering::Relaxed);
                    if let Ok(mut slot) = results[i].lock() {
                        *slot = Some(result);
                    }
                }
            });
        }
    });
    let results: Vec<Option<Result<R, String>>> = results.into_iter().map(|r| r.into_inner().unwrap_or(None)).collect();
    // O erro primeiro: os que ficaram sem rodar são consequência dele.
    if results.iter().any(|r| matches!(r, Some(Err(_)))) {
        return Err(results.into_iter().find_map(|r| r.and_then(Result::err)).unwrap_or_default());
    }
    results.into_iter().map(|r| r.unwrap_or_else(|| Err("interrompido".into()))).collect()
}

// ---------------------------------------------------------------------------
// `aylis-tool android-libs`: resolve as versões e regrava o arquivo.

/// O que um POM diz: o tipo do arquivo e as dependências (`grupo:artefato`, versão).
struct Pom {
    kind: String,
    depends: Vec<(String, String)>,
}

pub(crate) fn download(url: &str) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    crate::toolpacks::fetch::get(url)?.take(256 << 20).read_to_end(&mut bytes).map_err(|e| format!("{url}: {e}"))?;
    Ok(bytes)
}

fn maven_path(id: &str, version: &str, ext: &str) -> String {
    let (group, artifact) = id.split_once(':').unwrap_or((id, ""));
    format!("{}/{artifact}/{version}/{artifact}-{version}.{ext}", group.replace('.', "/"))
}

/// O arquivo do primeiro repositório que o tem.
fn from_repositories(path: &str) -> Result<(String, Vec<u8>), String> {
    let mut errors = Vec::new();
    for repository in REPOSITORIES {
        let url = format!("{repository}{path}");
        match download(&url) {
            Ok(bytes) => return Ok((url, bytes)),
            Err(e) => errors.push(e),
        }
    }
    Err(format!("{path}: {}", errors.join("; ")))
}

fn child<'a>(node: roxmltree::Node<'a, 'a>, name: &str) -> Option<roxmltree::Node<'a, 'a>> {
    node.children().find(|c| c.tag_name().name() == name)
}

fn child_text(node: roxmltree::Node<'_, '_>, name: &str) -> String {
    node.children().find(|c| c.tag_name().name() == name).and_then(|c| c.text()).unwrap_or_default().trim().to_string()
}

fn parse_pom(text: &str, version: &str) -> Result<Pom, String> {
    let doc = roxmltree::Document::parse(text).map_err(|e| e.to_string())?;
    let root = doc.root_element();
    let properties: BTreeMap<String, String> =
        child(root, "properties").map(|p| p.children().filter(|c| c.is_element()).map(|c| (c.tag_name().name().to_string(), c.text().unwrap_or_default().trim().to_string())).collect()).unwrap_or_default();
    let expand = |value: String| -> String {
        let Some(name) = value.strip_prefix("${").and_then(|v| v.strip_suffix('}')) else { return value };
        if name == "project.version" { version.to_string() } else { properties.get(name).cloned().unwrap_or_default() }
    };
    let managed: BTreeMap<String, String> = child(root, "dependencyManagement")
        .and_then(|m| child(m, "dependencies"))
        .map(|d| d.children().filter(|c| c.is_element()).map(|c| (format!("{}:{}", child_text(c, "groupId"), child_text(c, "artifactId")), expand(child_text(c, "version")))).collect())
        .unwrap_or_default();
    let mut depends = Vec::new();
    for d in child(root, "dependencies").into_iter().flat_map(|d| d.children().filter(|c| c.is_element()).collect::<Vec<_>>()) {
        let scope = child_text(d, "scope");
        if !["", "compile", "runtime"].contains(&scope.as_str()) || child_text(d, "optional") == "true" {
            continue;
        }
        let id = format!("{}:{}", child_text(d, "groupId"), child_text(d, "artifactId"));
        let mut wanted = expand(child_text(d, "version"));
        if wanted.is_empty() {
            wanted = managed.get(&id).cloned().unwrap_or_default();
        }
        // `[1.2.3]` (exata) e `[1.2,2.0)`: a de baixo.
        let wanted = wanted.trim_matches(|c| "[]()".contains(c)).split(',').next().unwrap_or_default().trim().to_string();
        if !wanted.is_empty() {
            depends.push((id, wanted));
        }
    }
    let kind = match child_text(root, "packaging").as_str() {
        "" | "bundle" => "jar".to_string(),
        other => other.to_string(),
    };
    Ok(Pom { kind, depends })
}

/// A ordem das versões do Maven no que aparece aqui: os números primeiro, e `1.0` depois de
/// `1.0-beta1`.
fn version_key(version: &str) -> Vec<(u8, u64, String)> {
    let mut parts = Vec::new();
    for part in version.split(['.', '-']) {
        let digits = part.trim_start_matches(|c: char| c.is_ascii_alphabetic());
        let word = &part[..part.len() - digits.len()];
        if word.is_empty() {
            parts.push((2, digits.parse().unwrap_or(0), String::new()));
        } else {
            // `alpha` < `beta` < `rc` < nada; `android` e `jre` (o Guava) valem como nada.
            let rank = if ["alpha", "beta", "rc", "dev", "snapshot"].contains(&word.to_lowercase().as_str()) { 0 } else { 1 };
            parts.push((rank, digits.parse().unwrap_or(0), word.to_lowercase()));
        }
    }
    parts.push((1, 0, String::new()));
    parts
}

/// Compara `alpha2`, `beta1`: a palavra antes do número.
fn newer(a: &str, b: &str) -> bool {
    let order = |v: &str| version_key(v).into_iter().map(|(rank, n, word)| (rank, word, n)).collect::<Vec<_>>();
    order(a) > order(b)
}

/// Resolve as dependências de [`ROOTS`] e regrava o arquivo de versões em `path`.
pub fn update_lock(path: &Path, say: &mut dyn FnMut(String)) -> Result<(), String> {
    let mut poms: BTreeMap<(String, String), Pom> = BTreeMap::new();
    let mut versions: BTreeMap<String, String> = BTreeMap::new();
    let mut wave: Vec<(String, String)> = ROOTS
        .iter()
        .flat_map(|n| n.bundled.iter().chain(n.play))
        .map(|r| (library_id(r), r.rsplit(':').next().unwrap_or_default().to_string()))
        .collect();
    while !wave.is_empty() {
        let mut fresh = Vec::new();
        for (id, version) in wave.drain(..) {
            if versions.get(&id).is_none_or(|old| newer(&version, old)) {
                versions.insert(id.clone(), version.clone());
                fresh.push((id, version));
            }
        }
        fresh.retain(|(id, version)| versions.get(id) == Some(version) && !poms.contains_key(&(id.clone(), version.clone())));
        fresh.sort();
        fresh.dedup();
        say(format!("{} bibliotecas, lendo {} POMs…", versions.len(), fresh.len()));
        let read = in_parallel(&fresh, 8, |(id, version)| {
            let (_, bytes) = from_repositories(&maven_path(id, version, "pom"))?;
            let mut pom = parse_pom(&String::from_utf8_lossy(&bytes), version).map_err(|e| format!("{id}:{version}: {e}"))?;
            pom.depends.iter_mut().for_each(|(id, _)| absorb(id));
            Ok(pom)
        })?;
        for (key, pom) in fresh.into_iter().zip(read) {
            wave.extend(pom.depends.iter().cloned());
            poms.insert(key, pom);
        }
    }
    // Só o que as versões finais alcançam: a dependência de uma versão trocada pode ter saído.
    let mut reached = BTreeSet::new();
    let mut queue: Vec<String> = ROOTS.iter().flat_map(|n| n.bundled.iter().chain(n.play)).map(|r| library_id(r)).collect();
    while let Some(id) = queue.pop() {
        if reached.insert(id.clone()) {
            queue.extend(poms[&(id.clone(), versions[&id].clone())].depends.iter().map(|(d, _)| d.clone()));
        }
    }
    let list: Vec<(String, String)> = reached.into_iter().map(|id| { let v = versions[&id].clone(); (id, v) }).collect();
    say(format!("{} bibliotecas; conferindo os arquivos…", list.len()));
    let cache = Paths::user().ok_or("sem a pasta do usuário")?.cache;
    std::fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    let entries = in_parallel(&list, 6, |(id, version)| {
        let pom = &poms[&(id.clone(), version.clone())];
        if pom.kind == "pom" {
            return Ok((id.clone(), None));
        }
        let (url, bytes) = from_repositories(&maven_path(id, version, &pom.kind))?;
        let mut depends: Vec<String> = pom.depends.iter().map(|(d, _)| d.clone()).collect();
        depends.sort();
        depends.dedup();
        let sha256 = {
            use sha2::Digest;
            crate::toolpacks::hex(&sha2::Sha256::digest(&bytes))
        };
        let library = Library { id: id.clone(), version: version.clone(), kind: pom.kind.clone(), url, sha256, size: bytes.len() as u64, depends };
        std::fs::write(cache.join(library.file_name()), &bytes).map_err(|e| e.to_string())?;
        Ok((id.clone(), Some(library)))
    })?;
    // Um POM sem arquivo (só lista outras): as dependências dele passam a quem o pedia.
    let bare: BTreeMap<String, Vec<String>> =
        entries.iter().filter(|(_, l)| l.is_none()).map(|(id, _)| (id.clone(), poms[&(id.clone(), versions[id].clone())].depends.iter().map(|(d, _)| d.clone()).collect())).collect();
    let mut libraries = serde_json::Map::new();
    let mut total = 0;
    for l in entries.into_iter().filter_map(|(_, l)| l) {
        let depends: BTreeSet<String> = l.depends.iter().flat_map(|d| bare.get(d).cloned().unwrap_or_else(|| vec![d.clone()])).collect();
        total += l.size;
        libraries.insert(l.id.clone(), json!({ "version": l.version, "kind": l.kind, "size": l.size, "sha256": l.sha256, "url": l.url, "depends": depends }));
    }
    let count = libraries.len();
    let text = serde_json::to_string_pretty(&json!({ "aylis": 1, "libraries": libraries })).map_err(|e| e.to_string())? + "\n";
    Lock::parse(&text)?;
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    say(format!("{count} bibliotecas ({} MB) em {} (recompile o aylis-tool e a IDE)", total / (1024 * 1024), path.display()));
    Ok(())
}

// ---------------------------------------------------------------------------
// O conteúdo das bibliotecas

/// Uma biblioteca aberta no disco.
#[derive(Clone, Debug)]
pub struct Unpacked {
    pub dir: PathBuf,
    /// O pacote do manifesto (`com.google.mlkit.vision.barcode`), dono da classe `R` dela.
    pub package: String,
    pub jars: Vec<PathBuf>,
}

impl Unpacked {
    /// A pasta ou o arquivo `name` da biblioteca, se ela tem.
    pub fn part(&self, name: &str) -> Option<PathBuf> {
        Some(self.dir.join(name)).filter(|p| p.exists())
    }
}

/// Abre a biblioteca de `file` em `root/<nome>`, uma vez: a pasta só ganha o nome final inteira.
pub fn unpack(library: &Library, file: &Path, root: &Path) -> Result<Unpacked, String> {
    let dir = root.join(library.file_name());
    if !dir.is_dir() {
        let part = root.join(format!("{}.part-{}", library.file_name(), std::process::id()));
        let _ = std::fs::remove_dir_all(&part);
        std::fs::create_dir_all(&part).map_err(|e| format!("{}: {e}", part.display()))?;
        if library.kind == "aar" {
            extract(file, &part)?;
        } else {
            std::fs::copy(file, part.join("classes.jar")).map_err(|e| format!("{}: {e}", file.display()))?;
        }
        if let Err(e) = std::fs::rename(&part, &dir) {
            // Outra compilação abriu a mesma ao mesmo tempo: vale a dela.
            let _ = std::fs::remove_dir_all(&part);
            if !dir.is_dir() {
                return Err(format!("{}: {e}", dir.display()));
            }
        }
    }
    let mut jars: Vec<PathBuf> = std::fs::read_dir(dir.join("libs")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "jar")).collect();
    jars.sort();
    jars.insert(0, dir.join("classes.jar"));
    jars.retain(|j| j.is_file());
    let package = std::fs::read_to_string(dir.join("AndroidManifest.xml"))
        .ok()
        .and_then(|t| roxmltree::Document::parse(&t).ok().and_then(|d| d.root_element().attribute("package").map(str::to_string)))
        .unwrap_or_default();
    Ok(Unpacked { dir, package, jars })
}

fn extract(file: &Path, into: &Path) -> Result<(), String> {
    let error = |e: &dyn std::fmt::Display| format!("{}: {e}", file.display());
    let mut zip = zip::ZipArchive::new(std::fs::File::open(file).map_err(|e| error(&e))?).map_err(|e| error(&e))?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| error(&e))?;
        // Só os caminhos que ficam na pasta: o arquivo vem de fora.
        let Some(name) = entry.enclosed_name() else { continue };
        let dest = into.join(name);
        if entry.is_dir() {
            std::fs::create_dir_all(&dest).map_err(|e| error(&e))?;
            continue;
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| error(&e))?;
        }
        let mut out = std::fs::File::create(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        std::io::copy(&mut entry, &mut out).map_err(|e| error(&e))?;
    }
    Ok(())
}

/// Os arquivos dos `.jar` que não são classes e o código lê em execução (o `META-INF/services`
/// das corrotinas do Kotlin), com o caminho no APK.
pub fn java_resources(jars: &[PathBuf]) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut out: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for jar in jars {
        let error = |e: &dyn std::fmt::Display| format!("{}: {e}", jar.display());
        let mut zip = zip::ZipArchive::new(std::fs::File::open(jar).map_err(|e| error(&e))?).map_err(|e| error(&e))?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| error(&e))?;
            let Some(name) = entry.enclosed_name().map(|n| n.to_string_lossy().replace('\\', "/")) else { continue };
            if !name.starts_with("META-INF/services/") || entry.is_dir() {
                continue;
            }
            let content = out.entry(name).or_default();
            // O mesmo serviço em dois `.jar`: as duas listas.
            if !content.is_empty() && !content.ends_with(b"\n") {
                content.push(b'\n');
            }
            entry.read_to_end(content).map_err(|e| error(&e))?;
        }
    }
    Ok(out)
}

const ANDROID: &str = "http://schemas.android.com/apk/res/android";
const TOOLS: &str = "http://schemas.android.com/tools";

/// Um elemento de manifesto, com os atributos `android:` e os filhos.
#[derive(Clone, Debug, PartialEq)]
struct Element {
    tag: String,
    attributes: Vec<(String, String)>,
    children: Vec<Element>,
}

impl Element {
    fn read(node: roxmltree::Node<'_, '_>, package: &str, app: &str) -> Option<Element> {
        if !node.is_element() || node.attribute((TOOLS, "node")) == Some("remove") {
            return None;
        }
        let tag = node.tag_name().name().to_string();
        let attributes = node
            .attributes()
            .filter(|a| a.namespace() != Some(TOOLS))
            .map(|a| {
                let mut value = a.value().replace("${applicationId}", app);
                // `.Activity`: a classe no pacote da biblioteca.
                if a.name() == "name" && value.starts_with('.') && ["activity", "service", "receiver", "provider"].contains(&tag.as_str()) {
                    value = format!("{package}{value}");
                }
                (if a.namespace() == Some(ANDROID) { format!("android:{}", a.name()) } else { a.name().to_string() }, value)
            })
            .collect();
        Some(Element { children: node.children().filter_map(|c| Element::read(c, package, app)).collect(), tag, attributes })
    }

    fn key(&self) -> Option<(&str, &str)> {
        self.attributes.iter().find(|(n, _)| n == "android:name").map(|(_, v)| (self.tag.as_str(), v.as_str()))
    }

    /// Junta em `list`: o do mesmo nome recebe os filhos (os `meta-data` com que cada
    /// biblioteca do ML Kit se inscreve no mesmo serviço).
    fn join(self, list: &mut Vec<Element>) {
        let same = match self.key() {
            Some(key) => list.iter_mut().find(|e| e.key() == Some(key)),
            None if self.children.is_empty() => list.iter_mut().find(|e| **e == self),
            None => None,
        };
        match same {
            Some(e) => self.children.into_iter().for_each(|c| c.join(&mut e.children)),
            None => list.push(self),
        }
    }

    fn write(&self, indent: usize, out: &mut String) {
        let pad = " ".repeat(indent);
        out.push_str(&format!("{pad}<{}", self.tag));
        for (name, value) in &self.attributes {
            let value = value.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
            out.push_str(&format!(" {name}=\"{value}\""));
        }
        if self.children.is_empty() {
            out.push_str(" />\n");
            return;
        }
        out.push_str(">\n");
        self.children.iter().for_each(|c| c.write(indent + 4, out));
        out.push_str(&format!("{pad}</{}>\n", self.tag));
    }
}

/// Os manifestos das bibliotecas (`pacote`, texto) num só, para o `merge_manifest_extra` do
/// `publish`, sem o que `base` (o manifesto do app) já declara. `app`: o identificador do app.
pub fn merge_manifests(manifests: &[(String, String)], base: &str, app: &str) -> Result<String, String> {
    let (mut top, mut application): (Vec<Element>, Vec<Element>) = (Vec::new(), Vec::new());
    for (package, text) in manifests {
        let doc = roxmltree::Document::parse(text).map_err(|e| format!("manifesto de {package}: {e}"))?;
        for node in doc.root_element().children().filter(|n| n.is_element()) {
            match node.tag_name().name() {
                "application" => node.children().filter_map(|c| Element::read(c, package, app)).for_each(|e| e.join(&mut application)),
                "uses-permission" | "permission" | "uses-feature" | "queries" | "uses-permission-sdk-23" => {
                    if let Some(e) = Element::read(node, package, app) {
                        e.join(&mut top);
                    }
                }
                _ => {}
            }
        }
    }
    let base = roxmltree::Document::parse(base).map_err(|e| e.to_string())?;
    let declared: Vec<(String, String)> =
        base.descendants().filter(|n| n.is_element()).filter_map(|n| n.attribute((ANDROID, "name")).map(|v| (n.tag_name().name().to_string(), v.to_string()))).collect();
    let is_new = |e: &Element| e.key().is_none_or(|(tag, name)| !declared.iter().any(|(t, n)| t == tag && n == name));
    let mut out = format!("<manifest xmlns:android=\"{ANDROID}\">\n");
    top.iter().filter(|e| is_new(e)).for_each(|e| e.write(4, &mut out));
    out.push_str("    <application>\n");
    application.iter().filter(|e| is_new(e)).for_each(|e| e.write(8, &mut out));
    out.push_str("    </application>\n</manifest>\n");
    Ok(out)
}

/// As classes `R` das bibliotecas (caminho, fonte Java): cada uma com os recursos que o `R.txt`
/// dela lista, com os números do app (`symbols`: o `R.txt` do `aapt2 link`).
pub fn r_sources(libraries: &[Unpacked], symbols: &str) -> Vec<(String, String)> {
    // `int attr nome 0x7f…` e `int[] styleable Nome { 0x…, … }`: (tipo, nome) → (declaração, valor).
    let parse = |line: &str| -> Option<((String, String), (String, String))> {
        let mut parts = line.splitn(4, ' ');
        let (kind, class, name, value) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
        Some(((class.to_string(), name.to_string()), (kind.to_string(), value.trim().to_string())))
    };
    let app: BTreeMap<_, _> = symbols.lines().filter_map(parse).collect();
    let mut packages: BTreeMap<&str, BTreeSet<(String, String)>> = BTreeMap::new();
    for l in libraries.iter().filter(|l| !l.package.is_empty()) {
        let own = std::fs::read_to_string(l.dir.join("R.txt")).unwrap_or_default();
        packages.entry(&l.package).or_default().extend(own.lines().filter_map(parse).map(|(key, _)| key));
    }
    packages
        .into_iter()
        .filter(|(_, names)| !names.is_empty())
        .map(|(package, names)| {
            let mut source = format!("package {package};\npublic final class R {{\n");
            let mut open = String::new();
            for key in names {
                let Some((kind, value)) = app.get(&key) else { continue };
                if key.0 != open {
                    if !open.is_empty() {
                        source.push_str("    }\n");
                    }
                    source.push_str(&format!("    public static final class {} {{\n", key.0));
                    open = key.0.clone();
                }
                // Sem `final`: o valor não é copiado para quem usa, e o arquivo fica menor.
                source.push_str(&format!("        public static {kind} {} = {value};\n", key.1.replace('.', "_")));
            }
            if !open.is_empty() {
                source.push_str("    }\n");
            }
            source.push_str("}\n");
            (format!("{}/R.java", package.replace('.', "/")), source)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_follow_the_order_of_maven() {
        for (new, old) in [("1.0.0", "1.0.0-beta02"), ("1.0.0-beta1", "1.0.0-alpha3"), ("1.10.2", "1.9.4"), ("16.0.0-beta6", "16.0.0-beta5"), ("32.1.3-android", "31.1-android"), ("1.0.0-rc01", "1.0.0-beta05"), ("2.0", "1.9.99")] {
            assert!(newer(new, old), "{new} > {old}");
            assert!(!newer(old, new), "{old} < {new}");
        }
    }

    #[test]
    fn every_item_has_its_libraries_in_the_lock() {
        let lock = Lock::embedded();
        for need in ROOTS {
            for roots in [need.bundled, need.play] {
                let all = lock.closure(roots).unwrap_or_else(|e| panic!("{}: {e}", need.class));
                for root in roots {
                    let (id, version) = root.rsplit_once(':').unwrap();
                    let found = all.iter().find(|l| l.id == id).unwrap();
                    assert_eq!(found.version, version, "{}: {id}", need.class);
                }
            }
        }
    }

    #[test]
    fn manifests_join_the_services_of_the_same_name() {
        let library = |package: &str, body: &str| (package.to_string(), format!("<manifest xmlns:android=\"{ANDROID}\" xmlns:tools=\"{TOOLS}\" package=\"{package}\">{body}</manifest>"));
        let service = |data: &str| format!("<application><service android:name=\"a.Discovery\" android:exported=\"false\" tools:node=\"merge\"><meta-data android:name=\"{data}\" android:value=\"x\" /></service></application>");
        let merged = merge_manifests(
            &[
                library("lib.one", &format!("<uses-sdk android:minSdkVersion=\"21\" /><uses-permission android:name=\"android.permission.INTERNET\" />{}", service("one"))),
                library("lib.two", &format!("<uses-permission android:name=\"android.permission.CAMERA\" />{}", service("two"))),
                library("lib.three", "<application><activity android:name=\".Scan\" /><provider android:name=\"p.P\" android:authorities=\"${applicationId}.p\" /><service android:name=\"x.Y\" tools:node=\"remove\" /></application>"),
            ],
            &format!("<manifest xmlns:android=\"{ANDROID}\"><uses-permission android:name=\"android.permission.CAMERA\" /></manifest>"),
            "com.app",
        )
        .unwrap();
        assert_eq!(merged.matches("a.Discovery").count(), 1, "{merged}");
        for expected in ["\"one\"", "\"two\"", "android.permission.INTERNET", "lib.three.Scan", "com.app.p"] {
            assert!(merged.contains(expected), "{expected}: {merged}");
        }
        for absent in ["CAMERA", "minSdk", "x.Y", "tools:"] {
            assert!(!merged.contains(absent), "{absent}: {merged}");
        }
    }
}
