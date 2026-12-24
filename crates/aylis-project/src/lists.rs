//! As listas de textos no formato antigo (`"items": "A;B"`), passadas a array nos arquivos do
//! projeto. Abrir e salvar pela IDE só regrava o form que mudou: sem isto, os outros ficavam com
//! o `;`. Sai junto com a conversão do `aylis_core::list_from_text` (docs/ajustes-pendentes.md).

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use crate::{Error, FormFiles, Project};

/// Uma lista ainda em texto.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OldList {
    /// O arquivo, relativo à pasta do projeto.
    pub file: String,
    pub component: String,
    pub property: String,
}

/// As propriedades que são lista de textos, por classe (do catálogo).
pub struct ListProperties(HashMap<String, HashSet<String>>);

impl ListProperties {
    /// As do catálogo do Aylis, lidas uma vez por processo.
    pub fn shared() -> &'static Self {
        static LISTS: std::sync::OnceLock<ListProperties> = std::sync::OnceLock::new();
        LISTS.get_or_init(Self::load)
    }

    fn load() -> Self {
        let path = crate::codegen::resources_dir().join("components.json");
        let catalog: serde_json::Map<String, Value> = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let of = |props: &Value| -> HashSet<String> {
            props.as_object().into_iter().flatten().filter(|(k, v)| !k.contains('(') && v.as_str() == Some("list")).map(|(k, _)| k.clone()).collect()
        };
        Self(catalog.iter().filter(|(class, _)| !class.starts_with('$')).map(|(class, props)| (class.clone(), of(props))).filter(|(_, props)| !props.is_empty()).collect())
    }

    /// Troca por array as listas em texto do layout e diz quais eram: (componente, propriedade).
    pub fn convert(&self, layout: &mut Value) -> Vec<(String, String)> {
        let mut found = Vec::new();
        let root = if layout.get("root").is_some() { &mut layout["root"] } else { layout };
        self.convert_node(root, &mut found);
        found
    }

    fn convert_node(&self, node: &mut Value, found: &mut Vec<(String, String)>) {
        let Some(obj) = node.as_object_mut() else { return };
        let text = |key: &str| obj.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
        let name = text("name");
        if let Some(props) = self.0.get(&text("class")) {
            for (key, value) in obj.iter_mut().filter(|(k, _)| props.contains(*k)) {
                if let Value::String(old) = value {
                    *value = Value::from(aylis_core::list_from_text(old));
                    found.push((name.clone(), key.clone()));
                }
            }
        }
        for child in obj.get_mut("children").and_then(Value::as_array_mut).into_iter().flatten() {
            self.convert_node(child, found);
        }
    }

    fn is_list(&self, class: &str, property: &str) -> bool {
        self.0.get(class).is_some_and(|p| p.contains(property))
    }
}

/// Os arquivos de form do projeto: o padrão e as variantes de cada um.
fn form_files(project: &Project) -> Vec<String> {
    let mut files = FormFiles::default();
    project
        .forms
        .iter()
        .flat_map(|f| {
            let variants = project.entry_variants(f, &mut files);
            std::iter::once(f.file.clone()).chain(variants.into_iter().map(|v| crate::variant_file(&f.file, &v)))
        })
        .collect()
}

/// Regrava os forms (com as variantes) e as traduções que têm lista em texto, e diz quais eram.
/// Só mexe nesses arquivos.
pub fn convert_project(project: &Project) -> Result<Vec<OldList>, Error> {
    let lists = ListProperties::shared();
    let mut out = Vec::new();
    // `@form.componente.propriedade` das listas, para as traduções de um componente só.
    let mut keys = HashSet::new();
    for file in form_files(project) {
        let path = project.file(&file);
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let Ok(mut layout) = serde_json::from_str::<Value>(&text) else { continue };
        list_keys(lists, &layout, &mut keys);
        let found = lists.convert(&mut layout);
        if found.is_empty() {
            continue;
        }
        std::fs::write(&path, aylis_json::to_form_text(&layout)).map_err(|e| format!("não consegui gravar {}: {e}", path.display()))?;
        out.extend(found.into_iter().map(|(component, property)| OldList { file: file.clone(), component, property }));
    }
    for language in crate::i18n::languages(project) {
        let file = crate::i18n::locale_file(&language);
        let Ok(text) = std::fs::read_to_string(project.file(&file)) else { continue };
        let mut map = crate::i18n::read_locale(&text);
        let mut changed = false;
        for (key, entry) in map.iter_mut().filter(|(k, _)| keys.contains(*k)) {
            let old = entry.text.trim();
            if old.is_empty() || old.starts_with('[') {
                continue;
            }
            entry.text = aylis_core::list_to_text(&aylis_core::list_from_text(&entry.text));
            changed = true;
            let (component, property) = key.rsplit_once('.').unwrap_or((key, ""));
            out.push(OldList { file: file.clone(), component: component.to_string(), property: property.to_string() });
        }
        if changed {
            crate::i18n::save_locale(project, &language, &map)?;
        }
    }
    Ok(out)
}

fn list_keys(lists: &ListProperties, layout: &Value, keys: &mut HashSet<String>) {
    let root = layout.get("root").unwrap_or(layout);
    let text = |n: &Value, key: &str| n.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    let form = text(root, "name");
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        let (class, name) = (text(node, "class"), text(node, "name"));
        for property in aylis_core::i18n::TRANSLATABLE.into_iter().filter(|p| !name.is_empty() && lists.is_list(&class, p)) {
            keys.insert(format!("@{form}.{name}.{property}"));
        }
        stack.extend(node.get("children").and_then(Value::as_array).into_iter().flatten());
    }
}
