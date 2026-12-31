//! As bibliotecas do ML Kit do Google no app do iPhone, sem o CocoaPods: que bibliotecas cada classe
//! do Aylis pede ([`roots`]), as versões fixadas com o SHA-256 ([`Lock`],
//! `resources/ios-libs.lock.json`), o download pelas origens dos pacotes e o que vai para o app
//! ([`prepare`]): os argumentos do ligador e as pastas `.bundle` com os modelos.
//!
//! As do ML Kit vêm prontas (`.framework` estático). As que ele usa vêm em código (o GTMSessionFetcher,
//! o nanopb...) e são compiladas uma vez por versão, com o clang do Xcode, na pasta de compilação.
//!
//! O ML Kit não tem a versão do simulador para o processador da Apple: lá, o app sai sem ele.
//!
//! Mudar de versão: troque em [`PODS`] e rode `aylis-tool ios-libs`, que lê as especificações do
//! CocoaPods, confere se as versões combinam e regrava o arquivo.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

use crate::android_libs::in_parallel;
use crate::process::Control;
use crate::toolpacks::{FileSpec, Paths, Progress, Sources};

const LOCK: &str = include_str!("../../../resources/ios-libs.lock.json");
const SPECS: &str = "https://raw.githubusercontent.com/CocoaPods/Specs/master/Specs/";

/// O iOS mínimo do app com o ML Kit (o dos outros é o [`crate::ios_device::MINIMUM_IOS`]).
pub const MINIMUM_IOS: &str = "15.5";

/// As bibliotecas do sistema que as do ML Kit usam.
const SYSTEM_LIBRARIES: [&str; 4] = ["c++", "z", "sqlite3", "iconv"];
const SYSTEM_FRAMEWORKS: [&str; 24] = [
    "AVFoundation",
    "Accelerate",
    "CoreFoundation",
    "CoreGraphics",
    "CoreImage",
    "CoreLocation",
    "CoreMedia",
    "CoreTelephony",
    "CoreVideo",
    "Foundation",
    "GLKit",
    "ImageIO",
    "LocalAuthentication",
    "Metal",
    "MetalKit",
    "Network",
    "OSLog",
    "OpenGLES",
    "QuartzCore",
    "Security",
    "SystemConfiguration",
    "UIKit",
    "CoreText",
    "MobileCoreServices",
];

/// O que cada classe do Aylis pede.
const ROOTS: &[(&str, &[&str])] = &[
    ("BarcodeScanner", &["MLKitBarcodeScanning"]),
    ("FaceDetector", &["MLKitFaceDetection"]),
    ("MlKitOcr", &["MLKitTextRecognition", "MLKitTextRecognitionChinese", "MLKitTextRecognitionDevanagari", "MLKitTextRecognitionJapanese", "MLKitTextRecognitionKorean"]),
    ("ImageLabeler", &["MLKitImageLabeling", "MLKitImageLabelingCustom"]),
    ("ObjectDetector", &["MLKitObjectDetection", "MLKitObjectDetectionCustom"]),
    ("PoseDetector", &["MLKitPoseDetection", "MLKitPoseDetectionAccurate"]),
    ("SelfieSegmenter", &["MLKitSegmentationSelfie"]),
    ("InkRecognizer", &["MLKitDigitalInkRecognition"]),
    ("LanguageIdentifier", &["MLKitLanguageID"]),
    ("Translator", &["MLKitTranslate", "MLKitLanguageID"]),
    ("SmartReply", &["MLKitSmartReply"]),
    ("EntityExtractor", &["MLKitEntityExtraction"]),
];

/// As bibliotecas, as versões (as do GoogleMLKit 9.0.0) e a pasta delas no CocoaPods (os três primeiros
/// caracteres do MD5 do nome).
const PODS: &[(&str, &str, &str)] = &[
    ("GTMSessionFetcher", "3.5.0", "c/e/3"),
    ("GoogleDataTransport", "10.1.1", "0/6/a"),
    ("GoogleToolboxForMac", "4.2.1", "7/4/b"),
    ("GoogleUtilities", "8.1.5", "0/8/4"),
    ("MLImage", "1.0.0-beta8", "0/a/c"),
    ("MLKitBarcodeScanning", "8.0.0", "b/5/4"),
    ("MLKitCommon", "14.0.0", "c/c/6"),
    ("MLKitDigitalInkRecognition", "8.0.0", "0/f/6"),
    ("MLKitEntityExtraction", "1.0.0-beta15", "5/f/f"),
    ("MLKitFaceDetection", "8.0.0", "a/f/4"),
    ("MLKitImageLabeling", "8.0.0", "8/1/2"),
    ("MLKitImageLabelingCommon", "10.0.0", "2/a/5"),
    ("MLKitImageLabelingCustom", "8.0.0", "8/1/c"),
    ("MLKitLanguageID", "9.0.0", "f/8/1"),
    ("MLKitMDD", "10.0.0", "3/3/f"),
    ("MLKitNaturalLanguage", "10.0.0", "0/d/7"),
    ("MLKitObjectDetection", "8.0.0", "7/4/f"),
    ("MLKitObjectDetectionCommon", "10.0.0", "4/b/d"),
    ("MLKitObjectDetectionCustom", "8.0.0", "1/2/e"),
    ("MLKitPoseDetection", "1.0.0-beta16", "3/c/a"),
    ("MLKitPoseDetectionAccurate", "1.0.0-beta16", "2/8/e"),
    ("MLKitPoseDetectionCommon", "1.0.0-beta16", "d/4/7"),
    ("MLKitSegmentationCommon", "1.0.0-beta14", "c/5/3"),
    ("MLKitSegmentationSelfie", "1.0.0-beta14", "f/8/5"),
    ("MLKitSmartReply", "8.0.0", "8/a/6"),
    ("MLKitTextRecognition", "7.0.0", "e/2/0"),
    ("MLKitTextRecognitionChinese", "6.0.0", "6/6/3"),
    ("MLKitTextRecognitionCommon", "6.0.0", "7/c/c"),
    ("MLKitTextRecognitionDevanagari", "6.0.0", "d/5/7"),
    ("MLKitTextRecognitionJapanese", "6.0.0", "1/2/e"),
    ("MLKitTextRecognitionKorean", "6.0.0", "d/2/7"),
    ("MLKitTranslate", "8.0.0", "b/8/1"),
    ("MLKitVision", "10.0.0", "8/1/e"),
    ("MLKitVisionKit", "11.0.0", "a/e/f"),
    ("MLKitXenoCommon", "1.0.0-beta16", "d/1/d"),
    ("PromisesObjC", "2.4.1", "0/b/5"),
    ("SSZipArchive", "2.6.0", "2/1/2"),
    ("nanopb", "3.30910.0", "6/1/e"),
];

/// Como compilar uma biblioteca que vem em código.
struct Recipe {
    pod: &'static str,
    /// As pastas (com as de dentro) e os arquivos `.m` e `.c`.
    sources: &'static [&'static str],
    /// O Objective-C sem a contagem automática de referências (ARC).
    manual: &'static [&'static str],
    includes: &'static [&'static str],
    defines: &'static [&'static str],
    /// Os cabeçalhos de outra: a biblioteca, a pasta deles e o nome com que o código os inclui.
    headers: &'static [(&'static str, &'static str, &'static str)],
}

const NANOPB: [&str; 3] = ["PB_FIELD_32BIT=1", "PB_NO_PACKED_STRUCTS=1", "PB_ENABLE_MALLOC=1"];

const RECIPES: &[Recipe] = &[
    Recipe { pod: "GTMSessionFetcher", sources: &["Sources/Core"], manual: &[], includes: &["Sources/Core/Public", "Sources/Core"], defines: &[], headers: &[] },
    Recipe {
        pod: "GoogleToolboxForMac",
        sources: &["Foundation/GTMNSData+zlib.m", "Foundation/GTMLogger.m", "Foundation/GTMStringEncoding.m"],
        manual: &["GTMLogger.m", "GTMStringEncoding.m"],
        includes: &["", "Foundation"],
        defines: &[],
        headers: &[],
    },
    Recipe {
        pod: "GoogleUtilities",
        sources: &["GoogleUtilities/Environment", "GoogleUtilities/Logger", "GoogleUtilities/UserDefaults", "third_party/IsAppEncrypted"],
        manual: &[],
        includes: &[""],
        defines: &[],
        headers: &[],
    },
    Recipe { pod: "PromisesObjC", sources: &["Sources/FBLPromises"], manual: &[], includes: &["Sources/FBLPromises/include"], defines: &[], headers: &[] },
    Recipe { pod: "nanopb", sources: &["pb_common.c", "pb_encode.c", "pb_decode.c"], manual: &[], includes: &[""], defines: &NANOPB, headers: &[] },
    Recipe {
        pod: "SSZipArchive",
        sources: &["SSZipArchive"],
        manual: &[],
        includes: &["SSZipArchive", "SSZipArchive/include", "SSZipArchive/minizip"],
        defines: &["HAVE_ARC4RANDOM_BUF", "HAVE_INTTYPES_H", "HAVE_PKCRYPT", "HAVE_STDINT_H", "HAVE_WZAES", "HAVE_ZLIB", "ZLIB_COMPAT"],
        headers: &[],
    },
    Recipe {
        pod: "GoogleDataTransport",
        sources: &["GoogleDataTransport/GDTCORLibrary", "GoogleDataTransport/GDTCCTLibrary"],
        manual: &[],
        includes: &["", "GoogleDataTransport/GDTCORLibrary/Public", "GoogleDataTransport/GDTCCTLibrary/Protogen/nanopb"],
        defines: &["PB_FIELD_32BIT=1", "PB_NO_PACKED_STRUCTS=1", "PB_ENABLE_MALLOC=1", "GDTCOR_VERSION=10.1.1"],
        headers: &[("nanopb", "", "nanopb"), ("PromisesObjC", "Sources/FBLPromises/include", "FBLPromises")],
    },
];

/// As bibliotecas que as classes dos forms (`used`) pedem, com as escritas dos `MlKitOcr`
/// (`scripts`; a latina vai sempre). O `TextRecognizer` usa o ML Kit no iPhone sem provedor ligado.
pub fn roots(used: &[String], scripts: &[String]) -> Vec<&'static str> {
    let wanted = |class: &str| used.iter().any(|u| u == class || (u == "TextRecognizer" && class == "MlKitOcr"));
    let written = |pod: &str| pod.strip_prefix("MLKitTextRecognition").is_none_or(|script| script.is_empty() || scripts.iter().any(|s| s.eq_ignore_ascii_case(script)));
    let mut out: Vec<&'static str> = ROOTS.iter().filter(|(class, _)| wanted(class)).flat_map(|(_, pods)| pods.iter().copied()).filter(|p| written(p)).collect();
    out.sort_unstable();
    out.dedup();
    out
}

// ---------------------------------------------------------------------------
// O arquivo de versões

/// Uma biblioteca fixada.
#[derive(Clone, Debug, PartialEq)]
pub struct Library {
    pub name: String,
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    pub depends: Vec<String>,
    /// As pastas `.bundle` do app: o nome e de onde sai o conteúdo (uma pasta ou um arquivo).
    pub bundles: Vec<(String, String)>,
}

impl Library {
    pub fn file_name(&self) -> String {
        format!("{}-{}.tar.gz", self.name, self.version)
    }

    fn recipe(&self) -> Option<&'static Recipe> {
        RECIPES.iter().find(|r| r.pod == self.name)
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

/// As bibliotecas fixadas, pelo nome.
#[derive(Clone, Debug, Default)]
pub struct Lock {
    pub libraries: BTreeMap<String, Library>,
}

impl Lock {
    pub fn embedded() -> &'static Lock {
        static CELL: std::sync::OnceLock<Lock> = std::sync::OnceLock::new();
        CELL.get_or_init(|| Lock::parse(LOCK).expect("resources/ios-libs.lock.json válido"))
    }

    pub fn parse(text: &str) -> Result<Lock, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let mut libraries = BTreeMap::new();
        for (name, l) in v["libraries"].as_object().ok_or("sem \"libraries\"")? {
            let text = |k: &str| l[k].as_str().unwrap_or_default().to_string();
            let library = Library {
                name: name.clone(),
                version: text("version"),
                url: text("url"),
                sha256: text("sha256"),
                size: l["size"].as_u64().unwrap_or(0),
                depends: l["depends"].as_array().map(|a| a.iter().filter_map(|d| d.as_str().map(str::to_string)).collect()).unwrap_or_default(),
                bundles: l["bundles"].as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string())).collect()).unwrap_or_default(),
            };
            let inside = |p: &str| !p.is_empty() && !p.starts_with('/') && !p.split(['/', '\\']).any(|x| x == "..") && !p.contains(':');
            let bundles = library.bundles.iter().all(|(n, p)| crate::toolpacks::plain_name(n) && inside(p));
            if !library.url.starts_with("https://") || !crate::toolpacks::is_sha256(&library.sha256) || !crate::toolpacks::plain_name(&library.file_name()) || !bundles {
                return Err(format!("{name}: a URL, o SHA-256, o nome ou uma pasta não vale"));
            }
            libraries.insert(name.clone(), library);
        }
        Ok(Lock { libraries })
    }

    /// As bibliotecas de `roots` com as dependências, em ordem.
    pub fn closure(&self, roots: &[&str]) -> Result<Vec<&Library>, String> {
        let mut seen = BTreeSet::new();
        let mut queue: VecDeque<String> = roots.iter().map(|r| r.to_string()).collect();
        while let Some(name) = queue.pop_front() {
            if seen.contains(&name) {
                continue;
            }
            let l = self.libraries.get(&name).ok_or_else(|| format!("{name} não está no ios-libs.lock.json (aylis-tool ios-libs)"))?;
            queue.extend(l.depends.iter().cloned());
            seen.insert(name);
        }
        Ok(seen.iter().map(|n| &self.libraries[n]).collect())
    }

    fn obtain(libraries: &[&Library], control: &Control, say: &mut dyn FnMut(String)) -> Result<Vec<PathBuf>, String> {
        let cache = Paths::user().ok_or("sem a pasta do usuário (HOME)")?.cache;
        let sources = Sources::configured();
        let missing: Vec<&&Library> = libraries.iter().filter(|l| !cache.join(l.file_name()).is_file()).collect();
        if !missing.is_empty() {
            let size: u64 = missing.iter().map(|l| l.size).sum();
            say(format!("Baixando {} bibliotecas do iPhone ({} MB, uma vez só)…", missing.len(), size.div_ceil(1024 * 1024)));
        }
        in_parallel(libraries, 6, |l| crate::toolpacks::fetch::obtain(&l.spec(), &sources, &cache, control, &mut |_: Progress| {}))
    }
}

// ---------------------------------------------------------------------------
// Preparar para o app

/// Para que sistema compilar: o alvo do clang e o SDK.
#[derive(Clone, Debug)]
pub struct Sdk {
    pub target: String,
    pub path: PathBuf,
    /// Opções a mais do clang (o Mac Catalyst, nos testes).
    pub extra: Vec<String>,
}

impl Sdk {
    /// O do Xcode para o `triple` do Rust; `None`: o simulador do processador da Apple, sem ML Kit.
    pub fn of(triple: &str) -> Result<Option<Sdk>, String> {
        let (name, target) = match triple {
            "aarch64-apple-ios" => ("iphoneos", format!("arm64-apple-ios{MINIMUM_IOS}")),
            "x86_64-apple-ios" => ("iphonesimulator", format!("x86_64-apple-ios{MINIMUM_IOS}-simulator")),
            _ => return Ok(None),
        };
        let out = Command::new("xcrun").args(["--sdk", name, "--show-sdk-path"]).output().map_err(|e| format!("xcrun: {e}"))?;
        if !out.status.success() {
            return Err(format!("o SDK {name} do Xcode não foi achado: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        Ok(Some(Sdk { target, path: PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()), extra: Vec::new() }))
    }
}

/// As bibliotecas prontas para o app.
#[derive(Clone, Debug, Default)]
pub struct Prepared {
    /// Os argumentos do ligador.
    pub link: Vec<String>,
    /// As pastas `.bundle`: o nome, o conteúdo e a versão da biblioteca.
    pub bundles: Vec<(String, PathBuf, String)>,
}

/// Baixa, abre em `root` e compila o que `roots` pede.
pub fn prepare(roots: &[&str], sdk: &Sdk, root: &Path, control: &Control, say: &mut dyn FnMut(String)) -> Result<Prepared, String> {
    let libraries = Lock::embedded().closure(roots)?;
    let files = Lock::obtain(&libraries, control, say)?;
    say("Preparando as bibliotecas do iPhone…".into());
    std::fs::create_dir_all(root).map_err(|e| format!("{}: {e}", root.display()))?;
    let pairs: Vec<_> = libraries.iter().zip(&files).collect();
    let dirs: BTreeMap<&str, PathBuf> =
        libraries.iter().map(|l| l.name.as_str()).zip(in_parallel(&pairs, 6, |(l, file)| unpack(l, file, root, control))?).collect();
    let mut out = Prepared { link: vec!["-ObjC".into()], bundles: Vec::new() };
    for l in &libraries {
        let dir = &dirs[l.name.as_str()];
        match l.recipe() {
            Some(recipe) => out.link.push(compile(l, recipe, &dirs, sdk, control)?.to_string_lossy().into_owned()),
            None => {
                let frameworks = dir.join("Frameworks");
                out.link.extend(["-F".into(), frameworks.to_string_lossy().into_owned()]);
                let mut names: Vec<String> = std::fs::read_dir(&frameworks)
                    .map_err(|e| format!("{}: {e}", frameworks.display()))?
                    .flatten()
                    .filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".framework").map(str::to_string))
                    .collect();
                names.sort();
                out.link.extend(names.into_iter().flat_map(|n| ["-framework".to_string(), n]));
            }
        }
        out.bundles.extend(l.bundles.iter().map(|(name, from)| (name.clone(), dir.join(from), l.version.clone())));
    }
    out.link.extend(SYSTEM_LIBRARIES.iter().map(|l| format!("-l{l}")));
    out.link.extend(SYSTEM_FRAMEWORKS.iter().flat_map(|f| ["-framework".to_string(), f.to_string()]));
    Ok(out)
}

/// Abre a biblioteca em `root/<nome>-<versão>`, uma vez: a pasta só ganha o nome final inteira.
fn unpack(library: &Library, file: &Path, root: &Path, control: &Control) -> Result<PathBuf, String> {
    let name = format!("{}-{}", library.name, library.version);
    let dir = root.join(&name);
    if dir.is_dir() {
        return Ok(dir);
    }
    let part = root.join(format!("{name}.part-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&part);
    // O código do GitHub vem dentro de uma pasta com o nome da versão.
    let strip = usize::from(library.recipe().is_some());
    crate::toolpacks::extract(file, &part, strip, None, control)?;
    settle(&part, &dir)?;
    Ok(dir)
}

/// Dá o nome final a uma pasta (ou arquivo) pronta; se outra compilação fez a mesma antes, vale a dela.
fn settle(part: &Path, to: &Path) -> Result<(), String> {
    match std::fs::rename(part, to) {
        Err(e) if !to.exists() => Err(format!("{}: {e}", to.display())),
        Err(_) => {
            let _ = std::fs::remove_dir_all(part);
            Ok(())
        }
        Ok(()) => Ok(()),
    }
}

/// Compila uma biblioteca em código, uma vez por alvo, e devolve o `.a`.
fn compile(library: &Library, recipe: &Recipe, dirs: &BTreeMap<&str, PathBuf>, sdk: &Sdk, control: &Control) -> Result<PathBuf, String> {
    let dir = &dirs[library.name.as_str()];
    let build = dir.join(format!("build-{}", sdk.target));
    let archive = build.join(format!("lib{}.a", library.name));
    if archive.is_file() {
        return Ok(archive);
    }
    let part = dir.join(format!("build-{}.part-{}", sdk.target, std::process::id()));
    let _ = std::fs::remove_dir_all(&part);
    std::fs::create_dir_all(&part).map_err(|e| format!("{}: {e}", part.display()))?;
    let headers = part.join("include");
    for (pod, from, name) in recipe.headers {
        let from = dirs.get(pod).ok_or_else(|| format!("{}: falta a {pod}", library.name))?.join(from);
        let to = headers.join(name);
        std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
        for h in std::fs::read_dir(&from).map_err(|e| format!("{}: {e}", from.display()))?.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "h")) {
            std::fs::copy(h.path(), to.join(h.file_name())).map_err(|e| e.to_string())?;
        }
    }
    let mut sources = Vec::new();
    recipe.sources.iter().for_each(|s| sources_in(&dir.join(s), &mut sources));
    let numbered: Vec<(usize, &PathBuf)> = sources.iter().enumerate().collect();
    let objects = in_parallel(&numbered, 6, |(i, source)| {
        control.check()?;
        let object = part.join(format!("{i}.o"));
        let name = source.file_name().unwrap_or_default().to_string_lossy();
        let mut clang = Command::new("xcrun");
        clang.args(["clang", "-target", &sdk.target, "-isysroot"]).arg(&sdk.path).args(&sdk.extra).args(["-O2", "-w", "-c"]);
        if name.ends_with(".m") && !recipe.manual.contains(&name.as_ref()) {
            clang.arg("-fobjc-arc");
        }
        clang.args(recipe.defines.iter().map(|d| format!("-D{d}")));
        for i in recipe.includes {
            clang.arg("-I").arg(dir.join(i));
        }
        for (_, _, name) in recipe.headers {
            clang.arg("-I").arg(headers.join(name));
        }
        clang.arg("-I").arg(&headers).arg(source).arg("-o").arg(&object);
        let out = clang.output().map_err(|e| format!("clang: {e}"))?;
        if !out.status.success() {
            return Err(format!("{} ({name}): {}", library.name, String::from_utf8_lossy(&out.stderr)));
        }
        Ok(object)
    })?;
    let out = Command::new("xcrun")
        .args(["libtool", "-static", "-no_warning_for_no_symbols", "-o"])
        .arg(part.join(format!("lib{}.a", library.name)))
        .args(&objects)
        .output()
        .map_err(|e| format!("libtool: {e}"))?;
    if !out.status.success() {
        return Err(format!("{}: {}", library.name, String::from_utf8_lossy(&out.stderr)));
    }
    objects.iter().for_each(|o| drop(std::fs::remove_file(o)));
    settle(&part, &build)?;
    Ok(archive)
}

/// Os `.m` e `.c` de um caminho (arquivo ou pasta), em ordem.
fn sources_in(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_dir() {
        let mut list: Vec<PathBuf> = std::fs::read_dir(path).into_iter().flatten().flatten().map(|e| e.path()).collect();
        list.sort();
        list.iter().for_each(|p| sources_in(p, out));
    } else if path.extension().is_some_and(|x| x == "m" || x == "c") {
        out.push(path.to_path_buf());
    }
}

/// Põe as pastas `.bundle` no app, cada uma com o `Info.plist` que a App Store exige.
pub fn add_bundles(app: &Path, prepared: &Prepared) -> Result<(), String> {
    for (name, from, version) in &prepared.bundles {
        let to = app.join(format!("{name}.bundle"));
        if from.is_dir() {
            crate::copy_dir(from, &to)?;
        } else {
            std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
            // O sistema só lê o manifesto de privacidade com este nome (o do SSZipArchive vem com outro).
            let file = from.file_name().unwrap_or_default().to_string_lossy().to_string();
            let file = if file.eq_ignore_ascii_case(crate::app_store::PRIVACY_FILE) { crate::app_store::PRIVACY_FILE.to_string() } else { file };
            std::fs::copy(from, to.join(file)).map_err(|e| format!("{}: {e}", from.display()))?;
        }
        let plist = to.join("Info.plist");
        if !plist.exists() {
            std::fs::write(&plist, bundle_plist(name, version)).map_err(|e| format!("{}: {e}", plist.display()))?;
        }
    }
    Ok(())
}

fn bundle_plist(name: &str, version: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>org.cocoapods.{id}</string>
  <key>CFBundleName</key><string>{name}</string>
  <key>CFBundlePackageType</key><string>BNDL</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleShortVersionString</key><string>{version}</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>MinimumOSVersion</key><string>{MINIMUM_IOS}</string>
</dict>
</plist>
"#,
        id = name.replace('_', "-"),
        version = aylis_build::version_core(version),
    )
}

// ---------------------------------------------------------------------------
// `aylis-tool ios-libs`: confere as versões e regrava o arquivo.

/// A URL do código ou da biblioteca pronta de uma especificação.
fn source_url(spec: &Value) -> Result<String, String> {
    if let Some(url) = spec["source"]["http"].as_str() {
        return Ok(url.to_string());
    }
    let (git, tag) = (spec["source"]["git"].as_str().ok_or("sem a origem")?, spec["source"]["tag"].as_str().ok_or("sem a versão da origem")?);
    Ok(format!("{}/archive/refs/tags/{tag}.tar.gz", git.trim_end_matches(".git")))
}

/// Os números de uma versão; a parte de teste (`-beta8`) vale menos que nenhuma.
fn version_key(version: &str) -> (Vec<u64>, bool, Vec<u64>) {
    let (core, pre) = version.trim().split_once('-').map_or((version.trim(), None), |(c, p)| (c, Some(p)));
    let numbers = |s: &str| s.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect::<Vec<u64>>();
    let mut core = numbers(core);
    while core.last() == Some(&0) {
        core.pop();
    }
    (core, pre.is_none(), numbers(pre.unwrap_or_default()))
}

/// `version` atende a `requirement` do CocoaPods (`~> 14.0`, `>= 3.3.2`, `< 4.0`, `6.0.0`)?
fn satisfies(version: &str, requirement: &str) -> bool {
    let requirement = requirement.trim();
    let at = requirement.find(|c: char| c.is_ascii_digit()).unwrap_or(requirement.len());
    let (operator, wanted) = (requirement[..at].trim(), &requirement[at..]);
    let (v, w) = (version_key(version), version_key(wanted));
    match operator {
        "~>" => {
            let parts: Vec<&str> = wanted.split('-').next().unwrap_or_default().split('.').collect();
            let fixed = parts.len().saturating_sub(1).max(1);
            v >= w && version.split(['.', '-']).take(fixed).eq(parts.iter().take(fixed).copied())
        }
        ">=" => v >= w,
        "<=" => v <= w,
        ">" => v > w,
        "<" => v < w,
        _ => v == w,
    }
}

/// O que uma biblioteca leva da especificação: as dependências (com o que cada uma pede) e as
/// pastas `.bundle`.
struct Spec {
    depends: Vec<(String, Vec<String>)>,
    bundles: Vec<(String, String)>,
}

/// As partes das bibliotecas em código que o ML Kit usa (as outras não vão).
const SUBSPECS: &[&str] = &["Core", "Defines", "Logger", "StringEncoding", "NSData+zlib", "Privacy", "Environment", "UserDefaults", "encode", "decode"];

fn read_spec(spec: &Value) -> Spec {
    let texts = |v: &Value| match v {
        Value::String(s) => vec![s.clone()],
        v => v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect(),
    };
    let name = spec["name"].as_str().unwrap_or_default();
    let parts = spec["subspecs"].as_array().into_iter().flatten().filter(|s| SUBSPECS.contains(&s["name"].as_str().unwrap_or_default()));
    let mut out = Spec { depends: Vec::new(), bundles: Vec::new() };
    for part in std::iter::once(spec).chain(parts) {
        for (d, requirement) in part["dependencies"].as_object().into_iter().flatten() {
            let pod = d.split('/').next().unwrap_or_default();
            if pod != name {
                out.depends.push((pod.to_string(), texts(requirement)));
            }
        }
        for (bundle, from) in part["resource_bundles"].as_object().into_iter().flatten() {
            if let Some(from) = texts(from).first() {
                out.bundles.push((bundle.clone(), from.trim_end_matches("/**").to_string()));
            }
        }
    }
    out
}

/// Regrava o arquivo de versões a partir de [`PODS`].
pub fn update_lock(path: &Path, say: &mut dyn FnMut(String)) -> Result<(), String> {
    use sha2::Digest;
    let cache = Paths::user().ok_or("sem a pasta do usuário")?.cache;
    std::fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    say(format!("{} bibliotecas; lendo as especificações e conferindo os arquivos…", PODS.len()));
    let read = in_parallel(PODS, 6, |(name, version, folder)| {
        let url = format!("{SPECS}{folder}/{name}/{version}/{name}.podspec.json");
        let spec: Value = serde_json::from_slice(&crate::android_libs::download(&url)?).map_err(|e| format!("{url}: {e}"))?;
        let url = source_url(&spec).map_err(|e| format!("{name}: {e}"))?;
        let bytes = crate::android_libs::download(&url)?;
        let spec = read_spec(&spec);
        let mut depends: Vec<String> = spec.depends.iter().map(|(d, _)| d.clone()).collect();
        depends.sort();
        depends.dedup();
        let sha256 = crate::toolpacks::hex(&sha2::Sha256::digest(&bytes));
        let library = Library { name: name.to_string(), version: version.to_string(), url, sha256, size: bytes.len() as u64, depends, bundles: spec.bundles };
        std::fs::write(cache.join(library.file_name()), &bytes).map_err(|e| e.to_string())?;
        Ok((library, spec.depends))
    })?;
    for (library, depends) in &read {
        for (pod, requirements) in depends {
            let version = PODS.iter().find(|p| p.0 == pod).ok_or_else(|| format!("{}: falta a {pod} na lista", library.name))?.1;
            if let Some(r) = requirements.iter().find(|r| !satisfies(version, r)) {
                return Err(format!("{} pede {pod} {r}, e a lista tem a {version}", library.name));
            }
        }
    }
    let total: u64 = read.iter().map(|(l, _)| l.size).sum();
    let libraries: serde_json::Map<String, Value> = read
        .iter()
        .map(|(l, _)| {
            let bundles: BTreeMap<&String, &String> = l.bundles.iter().map(|(n, p)| (n, p)).collect();
            (l.name.clone(), json!({ "version": l.version, "size": l.size, "sha256": l.sha256, "url": l.url, "depends": l.depends, "bundles": bundles }))
        })
        .collect();
    let text = serde_json::to_string_pretty(&json!({ "aylis": 1, "libraries": libraries })).map_err(|e| e.to_string())? + "\n";
    Lock::parse(&text)?;
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    say(format!("{} bibliotecas ({} MB) em {} (recompile o aylis-tool e a IDE)", read.len(), total / (1024 * 1024), path.display()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requirements_follow_cocoapods() {
        assert!(satisfies("14.0.0", "~> 14.0"));
        assert!(satisfies("14.2.0", "~> 14.0"));
        assert!(!satisfies("15.0.0", "~> 14.0"));
        assert!(satisfies("3.30910.0", "~> 3.30910.0"));
        assert!(satisfies("3.5.0", ">= 3.3.2") && satisfies("3.5.0", " < 4.0"));
        assert!(satisfies("1.0.0-beta16", "1.0.0-beta16") && !satisfies("1.0.0-beta14", "1.0.0-beta16"));
        assert!(!satisfies("1.0.0-beta16", ">= 1.0.0"));
    }

    #[test]
    fn every_item_has_its_libraries_in_the_lock() {
        let lock = Lock::embedded();
        let mut reached = BTreeSet::new();
        for (class, pods) in ROOTS {
            let found = lock.closure(pods).unwrap_or_else(|e| panic!("{class}: {e}"));
            assert!(found.iter().any(|l| l.name == "MLKitCommon"), "{class}");
            reached.extend(found.into_iter().map(|l| l.name.clone()));
        }
        // Nada a mais nem fora da versão da lista.
        for (name, version, _) in PODS {
            assert_eq!(lock.libraries[*name].version, *version, "{name}: rode aylis-tool ios-libs");
            assert!(reached.contains(*name), "{name} não é usada");
        }
        assert_eq!(lock.libraries.len(), PODS.len());
        // As que não são do ML Kit vêm em código, com a receita.
        for l in lock.libraries.values() {
            assert_eq!(l.recipe().is_some(), l.url.contains("github.com"), "{}", l.name);
        }
    }

    #[test]
    fn only_the_scripts_in_use_go_to_the_app() {
        let used = |c: &str| vec![c.to_string()];
        assert_eq!(roots(&used("TextRecognizer"), &[]), ["MLKitTextRecognition"]);
        assert_eq!(roots(&used("MlKitOcr"), &["japanese".into(), "latin".into()]), ["MLKitTextRecognition", "MLKitTextRecognitionJapanese"]);
        assert_eq!(roots(&used("Translator"), &[]), ["MLKitLanguageID", "MLKitTranslate"]);
        // O que só existe no Android e o que não é do ML Kit.
        assert!(roots(&["Button".into(), "FaceMeshDetector".into()], &[]).is_empty());
    }

    #[test]
    fn bundles_have_what_the_store_asks() {
        let dir = std::env::temp_dir().join(format!("aylis-ios-libs-{}", std::process::id()));
        let from = dir.join("from");
        std::fs::create_dir_all(from.join("model")).unwrap();
        std::fs::write(from.join("model/a.tflite"), "x").unwrap();
        std::fs::write(from.join("Privacyinfo.xcprivacy"), "p").unwrap();
        let prepared = Prepared {
            link: Vec::new(),
            bundles: vec![("Models_1".into(), from.join("model"), "1.0.0-beta16".into()), ("Zip".into(), from.join("Privacyinfo.xcprivacy"), "2.6.0".into())],
        };
        let app = dir.join("App.app");
        add_bundles(&app, &prepared).unwrap();
        assert!(app.join("Models_1.bundle/a.tflite").is_file());
        assert!(std::fs::read_dir(app.join("Zip.bundle")).unwrap().flatten().any(|e| e.file_name() == "PrivacyInfo.xcprivacy"));
        let plist = crate::ios_device::parse_plist(&std::fs::read_to_string(app.join("Models_1.bundle/Info.plist")).unwrap()).unwrap();
        assert_eq!(plist["CFBundleIdentifier"], "org.cocoapods.Models-1");
        assert_eq!(plist["CFBundleShortVersionString"], "1.0.0");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Num Mac (sem o Xcode, o SDK do Mac Catalyst): baixa tudo e compila as bibliotecas em código.
    #[test]
    #[ignore = "baixa 268 MB e precisa de um Mac"]
    fn the_sources_compile_on_a_mac() {
        let out = Command::new("xcrun").args(["--show-sdk-path"]).output().expect("xcrun");
        let path = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
        let support = path.join("System/iOSSupport");
        let extra = vec!["-isystem".into(), support.join("usr/include").display().to_string(), "-iframework".into(), support.join("System/Library/Frameworks").display().to_string()];
        let sdk = Sdk { target: format!("{}-apple-ios{MINIMUM_IOS}-macabi", std::env::consts::ARCH), path, extra };
        let all: Vec<&str> = ROOTS.iter().flat_map(|(_, p)| p.iter().copied()).collect();
        let prepared = prepare(&all, &sdk, &crate::shared_target_dir().join("ios-libs"), &Control::new(), &mut |m| println!("{m}")).unwrap();
        println!("LINK {}", prepared.link.join("\u{1}"));
        assert_eq!(prepared.link.iter().filter(|a| a.ends_with(".a")).count(), RECIPES.len());
        assert!(prepared.bundles.iter().all(|(name, from, _)| from.exists() || panic!("{name}: {}", from.display())));
    }
}
