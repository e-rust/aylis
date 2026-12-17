//! O armazenamento local do app ([`aylis_core::platform::StorageService`], o componente
//! `LocalStorage`): o `localStorage` no navegador e, nas outras plataformas, um
//! `storage.json` na pasta de dados do app.

use aylis_core::platform::StorageService;

/// O `storage.json` do app, lido ao abrir e regravado inteiro a cada mudança (os valores são
/// poucos e pequenos; gravar já garante que nada se perde se o app fechar logo depois).
#[cfg(not(web))]
pub(crate) struct FileStorage {
    path: Option<std::path::PathBuf>,
    values: std::collections::BTreeMap<String, String>,
}

#[cfg(not(web))]
impl FileStorage {
    pub(crate) fn at(path: Option<std::path::PathBuf>) -> Self {
        let values = path
            .as_deref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|text| serde_json::from_str::<std::collections::BTreeMap<String, String>>(&text).ok())
            .unwrap_or_default();
        Self { path, values }
    }

    /// O do app: na pasta de dados do usuário (desktop) ou na pasta interna (celular).
    pub(crate) fn load() -> Self {
        Self::at(data_dir().map(|d| d.join("storage.json")))
    }

    fn save(&self) -> Result<(), String> {
        let Some(path) = &self.path else { return Err(aylis_core::messages::t("Este aparelho não tem onde guardar os dados do app.")) };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(&self.values).map_err(|e| e.to_string())?;
        // Num arquivo ao lado e depois o nome certo: um app fechado no meio não deixa o
        // arquivo pela metade.
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }
}

#[cfg(not(web))]
impl StorageService for FileStorage {
    fn get(&self, key: &str) -> Option<String> {
        self.values.get(key).cloned()
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        if self.values.get(key).map(String::as_str) == Some(value) {
            return Ok(());
        }
        self.values.insert(key.to_string(), value.to_string());
        self.save()
    }

    fn remove(&mut self, key: &str) -> Result<(), String> {
        if self.values.remove(key).is_none() {
            return Ok(());
        }
        self.save()
    }

    fn keys(&self) -> Vec<String> {
        self.values.keys().cloned().collect()
    }

    fn data_dir(&self) -> Option<std::path::PathBuf> {
        app_data_dir()
    }

    fn cache_dir(&self) -> Option<std::path::PathBuf> {
        app_cache_dir()
    }
}

/// A pasta dos arquivos do app, já criada: o `%LOCALAPPDATA%` no Windows, o `~/.config` no
/// Linux, o `Library/Application Support` no macOS e no iOS (com o nome do executável, fora do
/// iOS) e a pasta interna no Android (o `internal_data_path`, conhecida desde o
/// `android::prepare`). `None` no navegador, que não tem disco.
pub fn app_data_dir() -> Option<std::path::PathBuf> {
    #[cfg(web)]
    return None;
    #[cfg(not(web))]
    created(data_dir()?)
}

/// A pasta do que o app pode refazer, já criada (o sistema pode apagá-la quando falta espaço):
/// `cache` ao lado dos arquivos do app no Windows e no Android, o `~/.cache` no Linux e o
/// `Library/Caches` no macOS e no iOS. `None` no navegador.
pub fn app_cache_dir() -> Option<std::path::PathBuf> {
    #[cfg(web)]
    return None;
    #[cfg(not(web))]
    created(cache_dir()?)
}

#[cfg(not(web))]
fn created(dir: std::path::PathBuf) -> Option<std::path::PathBuf> {
    std::fs::create_dir_all(&dir).ok().map(|()| dir)
}

#[cfg(target_os = "android")]
fn cache_dir() -> Option<std::path::PathBuf> {
    data_dir()?.parent().map(|d| d.join("cache"))
}

#[cfg(target_os = "ios")]
fn cache_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join("Library/Caches"))
}

#[cfg(not(any(web, mobile)))]
fn cache_dir() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    let data = data_dir()?;
    if cfg!(windows) {
        return Some(data.join("cache"));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let base = if cfg!(target_os = "macos") {
        home.map(|h| h.join("Library/Caches"))
    } else {
        std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).or_else(|| home.map(|h| h.join(".cache")))
    }?;
    Some(base.join(data.file_name()?))
}

/// A pasta interna do Android (o `internal_data_path`), guardada ao preparar o processo.
#[cfg(target_os = "android")]
pub(crate) static ANDROID_FILES: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

#[cfg(target_os = "android")]
fn data_dir() -> Option<std::path::PathBuf> {
    ANDROID_FILES.get().cloned()
}

/// O `Library/Application Support` do app (dentro da caixa de areia; fica no backup do
/// aparelho e não aparece no app Arquivos).
#[cfg(target_os = "ios")]
fn data_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join("Library/Application Support"))
}

#[cfg(not(any(web, mobile)))]
fn data_dir() -> Option<std::path::PathBuf> {
    crate::placements::app_dir()
}

/// O `localStorage` da página. As chaves do app levam o prefixo `aylis.app:`, para não se
/// misturar com o que o próprio Aylis guarda ali na mesma origem.
#[cfg(web)]
pub(crate) struct WebStorage;

#[cfg(web)]
const WEB_PREFIX: &str = "aylis.app:";

#[cfg(web)]
fn local_storage() -> Option<wasm_bindgen::JsValue> {
    let s = crate::web_device::get(&crate::web_device::window(), "localStorage");
    (!s.is_undefined() && !s.is_null()).then_some(s)
}

#[cfg(web)]
impl StorageService for WebStorage {
    fn get(&self, key: &str) -> Option<String> {
        let s = local_storage()?;
        crate::web_device::call(&s, "getItem", &[format!("{WEB_PREFIX}{key}").into()]).ok()?.as_string()
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        let s = local_storage().ok_or_else(|| aylis_core::messages::t("O navegador não deixa guardar dados desta página."))?;
        crate::web_device::call(&s, "setItem", &[format!("{WEB_PREFIX}{key}").into(), value.into()])
            .map(|_| ())
            // A cota cheia (QuotaExceededError) ou o modo privado que recusa.
            .map_err(|e| e.as_string().or_else(|| crate::web_device::get(&e, "message").as_string()).unwrap_or_default())
    }

    fn remove(&mut self, key: &str) -> Result<(), String> {
        if let Some(s) = local_storage() {
            let _ = crate::web_device::call(&s, "removeItem", &[format!("{WEB_PREFIX}{key}").into()]);
        }
        Ok(())
    }

    fn keys(&self) -> Vec<String> {
        let Some(s) = local_storage() else { return Vec::new() };
        let n = crate::web_device::get(&s, "length").as_f64().unwrap_or(0.0) as u32;
        let mut keys: Vec<String> = (0..n)
            .filter_map(|i| crate::web_device::call(&s, "key", &[i.into()]).ok()?.as_string())
            .filter_map(|k| k.strip_prefix(WEB_PREFIX).map(str::to_string))
            .collect();
        keys.sort();
        keys
    }
}

#[cfg(all(test, not(web)))]
mod tests {
    use super::*;

    #[test]
    fn the_file_keeps_the_values_for_the_next_run() {
        let dir = std::env::temp_dir().join(format!("aylis-storage-{}", std::process::id()));
        let path = dir.join("storage.json");
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = FileStorage::at(Some(path.clone()));
        s.set("idioma", "en").unwrap();
        s.set("aba", "2").unwrap();
        s.remove("aba").unwrap();
        let again = FileStorage::at(Some(path));
        assert_eq!(again.get("idioma").as_deref(), Some("en"));
        assert_eq!(again.keys(), vec!["idioma".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_app_folders_exist_and_are_not_the_same() {
        let data = app_data_dir().expect("a pasta de dados");
        let cache = app_cache_dir().expect("a pasta do que pode ser refeito");
        assert!(data.is_dir() && cache.is_dir());
        assert_ne!(data, cache);
    }
}
