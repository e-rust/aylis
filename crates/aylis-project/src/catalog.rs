//! O Aylis do projeto e o destas ferramentas. A IDE e o `aylis-tool` têm versão própria, e o projeto pode
//! estar noutra versão do Aylis (fixada, ou uma pasta). Cada versão leva o catálogo dela no crate `aylis`
//! (`components.json`: as classes, as propriedades e as features), e é por ele que o código é gerado, o
//! projeto é verificado e o designer sabe o que oferecer.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::{Map, Value};

use crate::{FileStamp, Project, SDK_CRATES_IO, is_sdk_version};

/// A versão do Aylis que estas ferramentas têm dentro (a dos crates, não a da IDE nem a do `aylis-tool`).
pub const AYLIS_VERSION: &str = env!("CARGO_PKG_VERSION");

const FILE: &str = "components.json";

type Classes = Map<String, Value>;

fn read(path: &Path) -> Option<Classes> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// O catálogo do Aylis destas ferramentas.
pub fn own_file() -> PathBuf {
    PathBuf::from(crate::codegen::aylis_root()).join("crates/aylis").join(FILE)
}

/// As classes do Aylis destas ferramentas, lidas uma vez por processo (vazio sem o arquivo: no navegador).
pub(crate) fn own() -> Arc<Classes> {
    static OWN: OnceLock<Arc<Classes>> = OnceLock::new();
    OWN.get_or_init(|| Arc::new(read(&own_file()).unwrap_or_default())).clone()
}

/// O catálogo de um Aylis que não é o destas ferramentas.
pub struct OtherAylis {
    /// A versão, ou a pasta: para as mensagens.
    pub label: String,
    pub(crate) classes: Arc<Classes>,
    own: Arc<Classes>,
    features: HashMap<String, &'static str>,
}

fn props<'a>(classes: &'a Classes, class: &str) -> Option<&'a Classes> {
    let class = class.split('.').next().unwrap_or(class);
    classes.get(class).filter(|_| !class.starts_with('$'))?.as_object()
}

/// A propriedade de `margins.left` é `margins`.
fn kind<'a>(classes: &'a Classes, class: &str, property: &str) -> Option<&'a str> {
    props(classes, class)?.get(property.split('.').next().unwrap_or(property))?.as_str()
}

/// Os valores de `enum(Tipo:a|b)`.
fn enum_values(kind: &str) -> Option<Vec<&str>> {
    let inner = kind.trim_end_matches(":ro").strip_prefix("enum(")?.strip_suffix(')')?;
    Some(inner.split_once(':').map_or(inner, |(_, v)| v).split('|').collect())
}

impl OtherAylis {
    fn new(label: String, classes: Classes, own: Arc<Classes>) -> Self {
        // Vive até o fim do processo: um punhado de nomes curtos por versão lida.
        let features = classes
            .get("$features")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(class, f)| Some((class.clone(), &*Box::leak(f.as_str()?.to_string().into_boxed_str()))))
            .collect();
        Self { label, classes: Arc::new(classes), own, features }
    }

    /// Estas ferramentas têm a classe, e o Aylis do projeto não.
    pub fn lacks_class(&self, class: &str) -> bool {
        props(&self.own, class).is_some() && props(&self.classes, class).is_none()
    }

    /// O Aylis do projeto tem a classe, e estas ferramentas não.
    pub fn newer_class(&self, class: &str) -> bool {
        props(&self.own, class).is_none() && props(&self.classes, class).is_some()
    }

    /// Como [`lacks_class`](Self::lacks_class), para uma propriedade ou um evento de uma classe.
    pub fn lacks_prop(&self, class: &str, property: &str) -> bool {
        self.lacks_class(class) || (props(&self.classes, class).is_some() && kind(&self.own, class, property).is_some() && kind(&self.classes, class, property).is_none())
    }

    /// Como [`newer_class`](Self::newer_class), para uma propriedade ou um evento de uma classe.
    pub fn newer_prop(&self, class: &str, property: &str) -> bool {
        kind(&self.own, class, property).is_none() && kind(&self.classes, class, property).is_some()
    }

    /// Um valor de enum que só estas ferramentas (`lacks`) ou só o Aylis do projeto (`!lacks`) têm.
    pub(crate) fn value_differs(&self, class: &str, property: &str, value: &Value, lacks: bool) -> bool {
        let has = |classes: &Classes| kind(classes, class, property).and_then(enum_values).zip(value.as_str()).is_some_and(|(values, v)| values.contains(&v));
        let both = [&self.own, &self.classes].iter().all(|c| kind(c, class, property).and_then(enum_values).is_some());
        both && if lacks { has(&self.own) && !has(&self.classes) } else { !has(&self.own) && has(&self.classes) }
    }

    /// Um valor de enum que estas ferramentas têm e o Aylis do projeto não.
    pub fn lacks_value(&self, class: &str, property: &str, value: &Value) -> bool {
        self.value_differs(class, property, value, true)
    }

    /// O que a classe tem no Aylis do projeto, como está no catálogo (nome → tipo).
    pub fn class(&self, class: &str) -> Option<&Map<String, Value>> {
        props(&self.classes, class)
    }

    /// As classes que só o Aylis do projeto tem.
    pub fn newer_classes(&self) -> Vec<&str> {
        self.classes.keys().map(String::as_str).filter(|c| self.newer_class(c)).collect()
    }
}

/// A pasta do cargo com os crates baixados.
fn cargo_home() -> Option<PathBuf> {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    set("CARGO_HOME").or_else(|| Some(set("USERPROFILE").or_else(|| set("HOME"))?.join(".cargo")))
}

/// Onde o cargo pôs o crate `aylis` da versão (`None`: ainda não baixou).
fn downloaded(home: &Path, version: &str) -> Option<PathBuf> {
    let name = format!("aylis-{version}");
    std::fs::read_dir(home.join("registry/src")).ok()?.flatten().map(|r| r.path().join(&name)).find(|d| d.is_dir())
}

/// A versão fixada no projeto, quando não é a destas ferramentas.
fn other_version(project: &Project) -> Option<&str> {
    Some(project.sdk.trim()).filter(|v| is_sdk_version(v) && *v != AYLIS_VERSION)
}

/// O arquivo do catálogo do Aylis do projeto, quando não é o destas ferramentas, e como chamá-lo.
fn other_file(project: &Project) -> Option<(PathBuf, String)> {
    if let Some(version) = other_version(project) {
        return Some((downloaded(&cargo_home()?, version)?.join(FILE), version.to_string()));
    }
    let dir = project.sdk.trim();
    if matches!(dir, "" | "local" | SDK_CRATES_IO) || is_sdk_version(dir) {
        return None;
    }
    let file = project.dir().join(dir).join("crates/aylis").join(FILE);
    let same = file.canonicalize().ok().is_some_and(|f| own_file().canonicalize().ok() == Some(f));
    (!same).then(|| (file, format!("da pasta {dir}")))
}

/// O catálogo do Aylis do projeto. `None`: é o destas ferramentas, ou não se sabe (a versão que o cargo
/// ainda não baixou, e as de antes de o catálogo ir no crate): vale o destas.
pub fn other(project: &Project) -> Option<Arc<OtherAylis>> {
    type Cache = HashMap<PathBuf, (FileStamp, Arc<OtherAylis>)>;
    static CACHE: Mutex<Option<Cache>> = Mutex::new(None);
    if cfg!(target_arch = "wasm32") {
        return None;
    }
    let (file, label) = other_file(project)?;
    let stamp = FileStamp::read(&file)?;
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let cache = cache.get_or_insert_with(Cache::new);
    if let Some((_, found)) = cache.get(&file).filter(|(s, _)| *s == stamp) {
        return Some(found.clone());
    }
    let found = Arc::new(OtherAylis::new(label, read(&file)?, own()));
    cache.insert(file, (stamp, found.clone()));
    Some(found)
}

/// O projeto está fixado noutra versão, que o cargo ainda não baixou: com ela baixada, o catálogo aparece.
pub fn needs_download(project: &Project) -> bool {
    other_version(project).is_some_and(|v| cargo_home().is_some_and(|home| downloaded(&home, v).is_none()))
}

/// A feature do crate `aylis` que a classe pede no Aylis do projeto (`None`: a classe não é do Aylis).
pub fn feature_of(project: &Project, class: &str) -> Option<&'static str> {
    match other(project) {
        Some(other) if !other.features.is_empty() => other.features.get(class).copied(),
        _ => aylis_build::feature_of(class),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classes(json: Value) -> Classes {
        json.as_object().unwrap().clone()
    }

    #[test]
    fn the_two_catalogs_are_compared_by_class_property_and_value() {
        let own = classes(serde_json::json!({ "Button": { "text": "string", "glow": "bool", "margins": "bounds", "kind": "enum(Kind:a|b)" }, "New": {} }));
        let theirs = classes(serde_json::json!({ "$features": { "Button": "ui", "Holo": "holo" }, "Button": { "text": "string", "beam": "bool", "margins": "bounds", "kind": "enum(Kind:a|c)" }, "Holo": { "depth": "int" } }));
        let o = OtherAylis::new("9.9.9".into(), theirs, Arc::new(own));
        assert!(o.lacks_class("New") && !o.lacks_class("Button") && !o.lacks_class("DoApp"));
        assert_eq!(o.newer_classes(), ["Holo"]);
        assert!(o.lacks_prop("Button.flat", "glow") && !o.lacks_prop("Button", "beam") && !o.lacks_prop("Button", "margins.left") && !o.lacks_prop("Button", "nada"));
        assert!(o.newer_prop("Button", "beam") && o.newer_prop("Holo", "depth") && !o.newer_prop("Button", "nada"));
        let differs = |v: &str, lacks| o.value_differs("Button", "kind", &Value::from(v), lacks);
        assert!(differs("b", true) && differs("c", false) && !differs("a", true) && !differs("a", false) && !differs("z", true));
        assert_eq!(o.features["Holo"], "holo");
    }

    #[test]
    fn the_downloaded_crate_is_found_in_any_registry() {
        let home = std::env::temp_dir().join(format!("aylis_cargo_home_{}", std::process::id()));
        let krate = home.join("registry/src/index.crates.io-abc/aylis-9.9.9");
        std::fs::create_dir_all(&krate).unwrap();
        assert_eq!(downloaded(&home, "9.9.9"), Some(krate));
        assert_eq!(downloaded(&home, "9.9.8"), None);
        std::fs::remove_dir_all(&home).unwrap();
    }
}
