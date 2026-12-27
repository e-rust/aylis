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

    fn state_dir(&self) -> Option<std::path::PathBuf> {
        app_state_dir()
    }

    fn content_dir(&self) -> Option<std::path::PathBuf> {
        app_content_dir()
    }

    fn known_folder(&self, folder: aylis_core::KnownFolder) -> Option<std::path::PathBuf> {
        known_folder(folder)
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

/// A pasta do estado do app, já criada (logs, histórico, buffers): o `XDG_STATE_HOME` no Linux
/// (`~/.local/state/<app>`); nas outras plataformas, a de dados. `None` no navegador.
pub fn app_state_dir() -> Option<std::path::PathBuf> {
    #[cfg(web)]
    return None;
    #[cfg(all(target_os = "linux", not(web)))]
    return created(xdg_app_dir("XDG_STATE_HOME", ".local/state")?);
    #[cfg(not(any(web, target_os = "linux")))]
    app_data_dir()
}

/// A pasta dos arquivos grandes do app, já criada (modelos, bibliotecas baixadas): o
/// `XDG_DATA_HOME` no Linux (`~/.local/share/<app>`; a de dados é o `~/.config`); nas outras
/// plataformas, a de dados. `None` no navegador.
pub fn app_content_dir() -> Option<std::path::PathBuf> {
    #[cfg(web)]
    return None;
    #[cfg(all(target_os = "linux", not(web)))]
    return created(xdg_app_dir("XDG_DATA_HOME", ".local/share")?);
    #[cfg(not(any(web, target_os = "linux")))]
    app_data_dir()
}

/// `$<var>/<app>`, ou `~/<fallback>/<app>` (a pasta do app pelo mesmo nome da de dados).
#[cfg(all(target_os = "linux", not(web)))]
fn xdg_app_dir(var: &str, fallback: &str) -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    let app = data_dir()?.file_name()?.to_owned();
    let base = std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(fallback)))?;
    Some(base.join(app))
}

/// Uma pasta conhecida do usuário, onde ele a pôs: o `SHGetKnownFolderPath` no Windows, o
/// `user-dirs.dirs` do XDG no Linux (`~/Vídeos` num sistema em português) e as do `HOME` no
/// macOS. `None` no navegador e no celular (exceto `Documents` no iOS, a do app).
pub fn known_folder(folder: aylis_core::KnownFolder) -> Option<std::path::PathBuf> {
    known_folder_impl(folder)
}

#[cfg(windows)]
fn known_folder_impl(folder: aylis_core::KnownFolder) -> Option<std::path::PathBuf> {
    use aylis_core::KnownFolder as K;
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Profile, FOLDERID_Videos, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    let id = match folder {
        K::Home => FOLDERID_Profile,
        K::Desktop => FOLDERID_Desktop,
        K::Documents => FOLDERID_Documents,
        K::Downloads => FOLDERID_Downloads,
        K::Music => FOLDERID_Music,
        K::Pictures => FOLDERID_Pictures,
        K::Videos => FOLDERID_Videos,
    };
    // SAFETY: o GUID é uma constante; o texto devolvido é do sistema e é liberado pelo
    // `CoTaskMemFree` logo depois de copiado.
    unsafe {
        let path = SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None).ok()?;
        let text = path.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(path.0 as *const _));
        text.map(std::path::PathBuf::from)
    }
}

#[cfg(all(target_os = "linux", not(web)))]
fn known_folder_impl(folder: aylis_core::KnownFolder) -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let key = match folder {
        aylis_core::KnownFolder::Home => return Some(home),
        aylis_core::KnownFolder::Desktop => "XDG_DESKTOP_DIR",
        aylis_core::KnownFolder::Documents => "XDG_DOCUMENTS_DIR",
        aylis_core::KnownFolder::Downloads => "XDG_DOWNLOAD_DIR",
        aylis_core::KnownFolder::Music => "XDG_MUSIC_DIR",
        aylis_core::KnownFolder::Pictures => "XDG_PICTURES_DIR",
        aylis_core::KnownFolder::Videos => "XDG_VIDEOS_DIR",
    };
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".config"));
    let text = std::fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
    user_dir(&text, key, &home).or_else(|| Some(home.join(default_user_dir(folder))))
}

/// O nome em inglês, quando o `user-dirs.dirs` não diz (o padrão do `xdg-user-dirs`).
#[cfg(any(all(target_os = "linux", not(web)), target_os = "macos", test))]
fn default_user_dir(folder: aylis_core::KnownFolder) -> &'static str {
    use aylis_core::KnownFolder as K;
    match folder {
        K::Home => "",
        K::Desktop => "Desktop",
        K::Documents => "Documents",
        K::Downloads => "Downloads",
        K::Music => "Music",
        K::Pictures => "Pictures",
        K::Videos => if cfg!(target_os = "macos") { "Movies" } else { "Videos" },
    }
}

/// A pasta de `key` no texto do `user-dirs.dirs` (`XDG_VIDEOS_DIR="$HOME/Vídeos"`). A pasta
/// igual ao `HOME` quer dizer "desligada" (o `xdg-user-dirs` grava assim): `None`.
#[cfg(any(all(target_os = "linux", not(web)), test))]
fn user_dir(text: &str, key: &str, home: &std::path::Path) -> Option<std::path::PathBuf> {
    let line = text.lines().map(str::trim).filter(|l| !l.starts_with('#')).find_map(|l| l.strip_prefix(key)?.trim_start().strip_prefix('='))?;
    let value = line.trim().trim_matches('"');
    let path = match value.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None if value.starts_with('/') => std::path::PathBuf::from(value),
        None => return None,
    };
    (path != home).then_some(path)
}

#[cfg(target_os = "macos")]
fn known_folder_impl(folder: aylis_core::KnownFolder) -> Option<std::path::PathBuf> {
    let home = std::path::PathBuf::from(std::env::var_os("HOME")?);
    Some(home.join(default_user_dir(folder)))
}

#[cfg(target_os = "ios")]
fn known_folder_impl(folder: aylis_core::KnownFolder) -> Option<std::path::PathBuf> {
    if folder != aylis_core::KnownFolder::Documents {
        return None;
    }
    Some(std::path::PathBuf::from(std::env::var_os("HOME")?).join("Documents"))
}

#[cfg(any(web, target_os = "android"))]
fn known_folder_impl(_folder: aylis_core::KnownFolder) -> Option<std::path::PathBuf> {
    None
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
        // Um teste do início com o sistema troca a pasta de configuração, de onde sai a do app.
        #[cfg(all(target_os = "linux", not(mobile)))]
        let _serial = crate::login::tests::SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let data = app_data_dir().expect("a pasta de dados");
        let cache = app_cache_dir().expect("a pasta do que pode ser refeito");
        assert!(data.is_dir() && cache.is_dir());
        assert_ne!(data, cache);
        assert!(app_state_dir().is_some_and(|d| d.is_dir()));
        assert!(app_content_dir().is_some_and(|d| d.is_dir()));
        assert!(known_folder(aylis_core::KnownFolder::Home).is_some());
        let videos = known_folder(aylis_core::KnownFolder::Videos).expect("a pasta Vídeos");
        assert!(videos.is_absolute(), "{videos:?}");
    }

    /// Pedido de um app de gravação: a pasta Vídeos na língua do usuário, pelo `user-dirs.dirs`.
    #[test]
    fn the_user_dirs_file_says_where_each_folder_is() {
        let home = std::path::Path::new("/home/ana");
        let text = "# gerado pelo xdg-user-dirs-update\nXDG_DESKTOP_DIR=\"$HOME/Área de Trabalho\"\nXDG_VIDEOS_DIR=\"$HOME/Vídeos\"\nXDG_MUSIC_DIR=\"/mnt/musica\"\nXDG_TEMPLATES_DIR=\"$HOME/\"\n";
        assert_eq!(user_dir(text, "XDG_VIDEOS_DIR", home), Some(home.join("Vídeos")));
        assert_eq!(user_dir(text, "XDG_DESKTOP_DIR", home), Some(home.join("Área de Trabalho")));
        assert_eq!(user_dir(text, "XDG_MUSIC_DIR", home), Some("/mnt/musica".into()));
        // Igual ao HOME: desligada.
        assert_eq!(user_dir(text, "XDG_TEMPLATES_DIR", home), None);
        assert_eq!(user_dir(text, "XDG_PICTURES_DIR", home), None);
        assert_eq!(default_user_dir(aylis_core::KnownFolder::Pictures), "Pictures");
    }
}
