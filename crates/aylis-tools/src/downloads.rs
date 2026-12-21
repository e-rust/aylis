//! A fachada antiga das ferramentas baixadas (o CodeLLDB, o bundletool): agora são pacotes do
//! [`crate::toolpacks`], no mesmo manifesto (`resources/packages.lock.json`, sucessor do
//! `tools.lock.json`), com a versão fixa e o SHA-256 de cada arquivo.
//!
//! [`fetch`] (o `aylis-tool fetch`) instala o pacote pelas origens dos pacotes (a pasta
//! `pacotes`, as pastas e os espelhos das Opções) e, por último, pela URL oficial do
//! manifesto, ligada por padrão (`package_official = off` desliga; decisão de 20/11 em
//! docs/pacotes.md).
//!
//! Mudar de versão: `aylis-tool update-tools` regrava estes pacotes no manifesto com os hashes
//! publicados (os do GitHub, ou o `.sha256` ao lado do arquivo); com `--latest`, passa antes
//! para a última versão de cada um.

use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::toolpacks::{Installer, Manifest, Progress};

/// O arquivo de uma ferramenta para esta plataforma.
#[derive(Clone, Debug)]
pub struct Archive {
    pub name: String,
    pub version: String,
    /// O nome do arquivo (`codelldb-win32-x64.vsix`).
    pub file: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

impl Archive {
    pub fn megabytes(&self) -> u64 {
        self.size.div_ceil(1024 * 1024)
    }
}

/// O arquivo do pacote `name` para esta plataforma (o primeiro, se tiver vários).
pub fn archive(name: &str) -> Option<Archive> {
    let p = Manifest::embedded().package(name)?;
    let f = p.files.first()?;
    Some(Archive { name: p.name.clone(), version: p.version.clone(), file: f.name.clone(), url: f.url.clone().unwrap_or_default(), sha256: f.sha256.clone(), size: p.size() })
}

/// Instala o pacote `name` pelas origens dos pacotes e devolve a pasta onde ficou.
pub fn fetch(name: &str, say: &mut dyn FnMut(String)) -> Result<PathBuf, String> {
    let installer = Installer::new()?;
    let control = crate::process::Control::default();
    installer.install(&[name], &control, &mut |p| {
        if let Progress::Step(s) = p {
            say(s)
        }
    })?;
    installer.installed_dir(name).ok_or_else(|| format!("{name}: não ficou instalado"))
}

// ---------------------------------------------------------------------------
// `aylis-tool update-tools`: regrava estes pacotes no manifesto.

/// De onde vem cada arquivo.
enum Source {
    /// Um release do GitHub (`dono/repo`); o hash vem do `digest` do arquivo no release.
    GitHub(&'static str),
}

struct Spec {
    name: &'static str,
    source: Source,
    /// Plataforma (`windows-x86_64`, `linux`, `any`...) e o nome do arquivo (`{tag}` = a tag
    /// do release, `{v}` = a versão sem o `v`).
    files: &'static [(&'static str, &'static str)],
    /// O `--latest` muda a versão (as com teto ficam).
    follow_latest: bool,
}

const SPECS: &[Spec] = &[
    Spec {
        name: "codelldb",
        source: Source::GitHub("vadimcn/codelldb"),
        files: &[
            ("windows-x86_64", "codelldb-win32-x64.vsix"),
            ("windows-aarch64", "codelldb-win32-arm64.vsix"),
            ("linux-x86_64", "codelldb-linux-x64.vsix"),
            ("linux-aarch64", "codelldb-linux-arm64.vsix"),
            ("macos-x86_64", "codelldb-darwin-x64.vsix"),
            ("macos-aarch64", "codelldb-darwin-arm64.vsix"),
        ],
        follow_latest: true,
    },
    Spec { name: "bundletool", source: Source::GitHub("google/bundletool"), files: &[("any", "bundletool-all-{tag}.jar")], follow_latest: true },
];

#[cfg(target_arch = "wasm32")]
fn get(url: &str) -> Result<Box<dyn Read>, String> {
    Err(format!("{url}: baixar não existe no navegador"))
}

#[cfg(not(target_arch = "wasm32"))]
fn get(url: &str) -> Result<Box<dyn Read>, String> {
    let response = ureq::get(url).header("User-Agent", "aylis-ide").call().map_err(|e| format!("{url}: {e}"))?;
    Ok(Box::new(response.into_body().into_reader()))
}

fn get_text(url: &str) -> Result<String, String> {
    let mut s = String::new();
    get(url)?.take(16 << 20).read_to_string(&mut s).map_err(|e| format!("{url}: {e}"))?;
    Ok(s)
}

fn get_json(url: &str) -> Result<Value, String> {
    serde_json::from_str(&get_text(url)?).map_err(|e| format!("{url}: {e}"))
}

/// Regrava, no `resources/packages.lock.json` de `root`, os pacotes de [`SPECS`] com os
/// hashes publicados de cada arquivo (o resto de cada pacote, como o título e o `PATH`, fica);
/// com `latest`, antes passa para a última versão.
pub fn update_lock(root: &Path, latest: bool, say: &mut dyn FnMut(String)) -> Result<(), String> {
    let path = root.join("resources/packages.lock.json");
    let mut lock: Value = serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?).map_err(|e| e.to_string())?;
    for spec in SPECS {
        let entry = &mut lock["packages"][spec.name];
        let mut version = entry["version"].as_str().unwrap_or_default().to_string();
        let release = match &spec.source {
            Source::GitHub(repo) => {
                let url = if latest && spec.follow_latest || version.is_empty() {
                    format!("https://api.github.com/repos/{repo}/releases/latest")
                } else {
                    format!("https://api.github.com/repos/{repo}/releases/tags/{version}")
                };
                let release = get_json(&url)?;
                let tag = release["tag_name"].as_str().ok_or_else(|| format!("{repo}: sem tag"))?.to_string();
                if tag != version {
                    say(format!("{}: {} → {tag}", spec.name, if version.is_empty() { "-" } else { &version }));
                }
                version = tag;
                release
            }
        };
        let bare = version.trim_start_matches('v');
        let old_platforms = entry["platforms"].as_object().cloned().unwrap_or_default();
        let mut platforms = Map::new();
        for (platform, template) in spec.files {
            let file = template.replace("{tag}", &version).replace("{v}", bare);
            let Some(asset) = release["assets"].as_array().and_then(|a| a.iter().find(|a| a["name"] == file.as_str())) else {
                say(format!("{}: {file} não está no release {version} (fica sem {platform})", spec.name));
                continue;
            };
            let digest = asset["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).ok_or_else(|| format!("{}: {file} sem o SHA-256 no GitHub", spec.name))?;
            let (url, sha256, size) = (asset["browser_download_url"].as_str().unwrap_or_default().to_string(), digest.to_string(), asset["size"].as_u64().unwrap_or(0));
            if !crate::toolpacks::is_sha256(&sha256) {
                return Err(format!("{}: SHA-256 inválido para {file}", spec.name));
            }
            // Os campos de instalação (`strip`, `save_as`...) do arquivo anterior ficam.
            let mut f = old_platforms[*platform]["files"][0].as_object().cloned().unwrap_or_default();
            f.insert("name".into(), json!(file));
            f.insert("size".into(), json!(size));
            f.insert("sha256".into(), json!(sha256));
            f.insert("url".into(), json!(url));
            platforms.insert(platform.to_string(), json!({ "files": [f] }));
        }
        entry["version"] = json!(version);
        entry["platforms"] = Value::Object(platforms);
    }
    let text = serde_json::to_string_pretty(&lock).map_err(|e| e.to_string())? + "\n";
    Manifest::parse(&text)?;
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    say(format!("{} atualizado (recompile o aylis-tool e a IDE)", path.display()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lock_has_a_file_and_a_hash_for_each_tool() {
        let m = Manifest::embedded();
        for spec in SPECS {
            let p = m.package_for(spec.name, "windows-x86_64").unwrap_or_else(|| panic!("{} no manifesto", spec.name));
            assert!(!p.platforms.is_empty(), "{}", spec.name);
            for plat in &p.platforms {
                for f in m.package_for(spec.name, plat).unwrap().files {
                    assert!(crate::toolpacks::is_sha256(&f.sha256), "{}: {}", spec.name, f.sha256);
                    assert!(f.url.unwrap().starts_with("https://"));
                }
            }
        }
    }

    #[test]
    fn the_old_archives_keep_their_files() {
        let a = archive("bundletool").expect("bundletool");
        assert!(a.file.ends_with(".jar") && a.size > 0);
        let p = Manifest::embedded().package("bundletool").unwrap();
        assert_eq!(p.files[0].save_as.as_deref(), Some("bundletool.jar"));
        assert!(!p.files[0].extract);
    }
}
