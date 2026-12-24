//! A pasta de saída da publicação: o app é montado numa subpasta de trabalho e só depois de
//! tudo pronto os arquivos trocam de lugar. O que a publicação não gerou (a configuração, os
//! certificados e os dados que o usuário pôs ao lado do executável) fica como está, e uma
//! publicação que falha não mexe em nada.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

/// A subpasta de trabalho, dentro da saída: o mesmo disco (trocar de lugar é um `rename`) e a
/// mesma permissão.
const WORK_DIR: &str = ".aylis-publish";

/// O que a última publicação gravou em cada pasta de saída (`<projeto>/.aylis/published.json`):
/// é o que a próxima pode apagar.
const RECORD: &str = "published.json";

/// A saída de uma publicação em andamento.
pub(crate) struct Output {
    out: PathBuf,
    work: PathBuf,
    record: PathBuf,
}

impl Output {
    /// Prepara a pasta de trabalho dentro de `out`, vazia.
    pub fn begin(project_dir: &Path, out: &Path) -> Result<Output, String> {
        std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
        let work = out.join(WORK_DIR);
        remove(&work)?;
        std::fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
        Ok(Output { out: out.to_path_buf(), work, record: project_dir.join(".aylis").join(RECORD) })
    }

    /// Onde montar a publicação.
    pub fn work(&self) -> &Path {
        &self.work
    }

    /// O caminho final de um arquivo montado em [`Output::work`].
    pub fn placed(&self, path: &Path) -> PathBuf {
        path.strip_prefix(&self.work).map_or_else(|_| path.to_path_buf(), |rest| if rest.as_os_str().is_empty() { self.out.clone() } else { self.out.join(rest) })
    }

    /// Uma mensagem com os caminhos finais no lugar dos de trabalho.
    pub fn placed_text(&self, text: &str) -> String {
        text.replace(&*self.work.to_string_lossy(), &self.out.to_string_lossy())
    }

    /// Troca os arquivos da publicação de antes pelos novos. Devolve quantos itens de fora da
    /// publicação ficaram na pasta (os da raiz dela).
    pub fn finish(self) -> Result<usize, String> {
        let mut new = Vec::new();
        files(&self.work, &self.work, &mut new)?;
        // Antes de mexer em qualquer coisa: um executável aberto deixaria a pasta pela metade.
        for file in &new {
            replaceable(&self.out.join(file))?;
        }
        let key = self.out.canonicalize().unwrap_or_else(|_| self.out.clone()).to_string_lossy().into_owned();
        let mut record: BTreeMap<String, Vec<String>> = std::fs::read(&self.record).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default();
        let before = record.get(&key).cloned().unwrap_or_default();
        // O registro é um arquivo do projeto: só vale o que fica dentro da saída.
        let stale: Vec<&String> = before.iter().filter(|f| !new.contains(f) && inside(f)).collect();
        for file in stale {
            let path = self.out.join(file);
            // Sem ter sumido, o arquivo de antes fica: não impede a publicação nova.
            let _ = remove(&path);
            for dir in path.ancestors().skip(1).take_while(|d| *d != self.out) {
                if std::fs::remove_dir(dir).is_err() {
                    break;
                }
            }
        }
        for file in &new {
            let (from, to) = (self.work.join(file), self.out.join(file));
            remove_older_hashes(&to);
            if let Some(dir) = to.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            // Um pacote do macOS/iOS troca inteiro: um arquivo a mais dentro dele invalida a
            // assinatura.
            if from.is_dir() {
                remove(&to)?;
            }
            std::fs::rename(&from, &to).map_err(|e| format!("não consegui gravar {}: {e}", to.display()))?;
        }
        remove(&self.work)?;
        let names: Vec<&str> = new.iter().filter_map(|f| f.split('/').next()).collect();
        let kept = std::fs::read_dir(&self.out).map(|d| d.flatten().filter(|e| !names.contains(&&*e.file_name().to_string_lossy())).count()).unwrap_or(0);
        record.insert(key, new);
        if let Some(dir) = self.record.parent() {
            aylis_project::local_dir_ignored(dir);
        }
        let text = serde_json::to_string_pretty(&record).map_err(|e| e.to_string())?;
        std::fs::write(&self.record, text).map_err(|e| format!("{}: {e}", self.record.display()))?;
        Ok(kept)
    }
}

/// Os arquivos de `dir`, relativos a `root` e com `/`. Um `.app` conta como um arquivo só.
fn files(root: &Path, dir: &Path, list: &mut Vec<String>) -> Result<(), String> {
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        // O `file_type` não segue os links.
        let folder = entry.file_type().map_err(|e| e.to_string())?.is_dir();
        if folder && path.extension().is_none_or(|x| x != "app") {
            files(root, &path, list)?;
        } else if let Ok(rest) = path.strip_prefix(root) {
            list.push(rest.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}

/// Um caminho relativo e sem `..`.
fn inside(file: &str) -> bool {
    !file.is_empty() && Path::new(file).components().all(|c| matches!(c, Component::Normal(_)))
}

/// `path` pode ser trocado: não existe, ou não está em uso. Um somente leitura (copiado assim
/// do projeto) deixa de ser.
fn replaceable(path: &Path) -> Result<(), String> {
    let Ok(meta) = std::fs::symlink_metadata(path) else { return Ok(()) };
    if !meta.is_file() {
        return Ok(());
    }
    // No Unix, trocar um arquivo não depende dele, e sim da pasta (um executável aberto recusa
    // a escrita, mas não a troca).
    #[cfg(windows)]
    {
        let mut permissions = meta.permissions();
        if permissions.readonly() {
            #[allow(clippy::permissions_set_readonly_false)]
            permissions.set_readonly(false);
            let _ = std::fs::set_permissions(path, permissions);
        }
        std::fs::OpenOptions::new().write(true).open(path).map_err(|e| format!("não consigo trocar {} (feche o app, se estiver aberto): {e}", path.display()))?;
    }
    Ok(())
}

fn remove(path: &Path) -> Result<(), String> {
    let Ok(meta) = std::fs::symlink_metadata(path) else { return Ok(()) };
    let done = if meta.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) };
    done.map_err(|e| format!("não consegui apagar {}: {e}", path.display()))
}

/// `app-0123456789.js` → (`app`, `.js`): os arquivos da página web com o hash no nome.
fn hashed(name: &str) -> Option<(&str, &str)> {
    let (stem, ext) = name.rsplit_once('.')?;
    let (base, hash) = stem.rsplit_once('-')?;
    (matches!(ext, "js" | "wasm") && hash.len() == 10 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then_some((base, ext))
}

/// Apaga os irmãos de `path` que só diferem no hash: os de uma publicação sem registro (de uma
/// versão anterior, ou de outra máquina).
fn remove_older_hashes(path: &Path) {
    let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else { return };
    let (Some(key), Some(dir)) = (hashed(&name), path.parent()) else { return };
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let other = entry.file_name().to_string_lossy().into_owned();
        if other != name && hashed(&other) == Some(key) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let dir = std::env::temp_dir().join(format!("aylis_publish_out_{name}_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Folder(dir)
        }

        fn publish(&self, files: &[(&str, &str)]) -> Result<usize, String> {
            let o = Output::begin(&self.0.join("project"), &self.0.join("out")).unwrap();
            for (name, text) in files {
                put(&o.work().join(name), text);
            }
            o.finish()
        }

        fn read(&self, name: &str) -> Option<String> {
            std::fs::read_to_string(self.0.join("out").join(name)).ok()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn put(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn only_what_the_publication_made_is_replaced() {
        let f = Folder::new("replace");
        put(&f.0.join("out/config.json"), "da máquina");
        put(&f.0.join("out/data/base.db"), "dados");
        assert_eq!(f.publish(&[("App.exe", "1"), ("data/model.bin", "1"), ("old/lib.dll", "1")]), Ok(1));
        assert_eq!(f.publish(&[("app.exe", "2"), ("data/model.bin", "2")]), Ok(1));
        assert_eq!(f.read("app.exe").as_deref(), Some("2"));
        assert_eq!(f.read("data/model.bin").as_deref(), Some("2"));
        assert_eq!(f.read("config.json").as_deref(), Some("da máquina"));
        assert_eq!(f.read("data/base.db").as_deref(), Some("dados"));
        assert!(!f.0.join("out/old").exists(), "o que saiu da publicação sai, com a pasta vazia");
        assert!(!f.0.join("out").join(WORK_DIR).exists());
    }

    #[test]
    fn a_publication_that_stops_changes_nothing() {
        let f = Folder::new("stops");
        f.publish(&[("App.exe", "1")]).unwrap();
        let o = Output::begin(&f.0.join("project"), &f.0.join("out")).unwrap();
        put(&o.work().join("App.exe"), "2");
        drop(o);
        assert_eq!(f.read("App.exe").as_deref(), Some("1"));
        // A de depois recomeça do zero.
        f.publish(&[("App.exe", "3")]).unwrap();
        assert_eq!(f.read("App.exe").as_deref(), Some("3"));
    }

    #[test]
    fn the_record_never_deletes_outside_the_folder() {
        let f = Folder::new("record");
        f.publish(&[("App.exe", "1")]).unwrap();
        put(&f.0.join("mine.txt"), "x");
        let record = f.0.join("project/.aylis").join(RECORD);
        let mut json: BTreeMap<String, Vec<String>> = serde_json::from_slice(&std::fs::read(&record).unwrap()).unwrap();
        let absolute = f.0.join("mine.txt").to_string_lossy().into_owned();
        json.values_mut().for_each(|v| v.extend(["../mine.txt".to_string(), absolute.clone(), String::new()]));
        std::fs::write(&record, serde_json::to_string(&json).unwrap()).unwrap();
        f.publish(&[("App.exe", "2")]).unwrap();
        assert!(f.0.join("mine.txt").is_file());
    }

    #[test]
    fn the_web_files_of_an_unrecorded_publication_leave() {
        let f = Folder::new("web");
        put(&f.0.join("out/pkg/app-0123456789.js"), "velho");
        put(&f.0.join("out/pkg/app_bg-0123456789.wasm"), "velho");
        put(&f.0.join("out/pkg/other-0123456789.js"), "de outro");
        f.publish(&[("pkg/app-abcdef0123.js", "novo"), ("pkg/app_bg-abcdef0123.wasm", "novo")]).unwrap();
        assert!(f.read("pkg/app-0123456789.js").is_none() && f.read("pkg/app_bg-0123456789.wasm").is_none());
        assert!(f.read("pkg/app-abcdef0123.js").is_some() && f.read("pkg/other-0123456789.js").is_some());
    }

    #[test]
    #[cfg(windows)]
    fn a_file_in_use_stops_before_changing_anything() {
        use std::os::windows::fs::OpenOptionsExt;
        let f = Folder::new("in_use");
        f.publish(&[("App.exe", "1"), ("a.dll", "1")]).unwrap();
        let open = std::fs::OpenOptions::new().read(true).share_mode(1).open(f.0.join("out/App.exe")).unwrap();
        let error = f.publish(&[("App.exe", "2"), ("a.dll", "2")]).unwrap_err();
        assert!(error.contains("feche o app"), "{error}");
        assert_eq!(f.read("a.dll").as_deref(), Some("1"));
        drop(open);
    }

    #[test]
    fn the_messages_show_the_final_paths() {
        let f = Folder::new("paths");
        let o = Output::begin(&f.0.join("project"), &f.0.join("out")).unwrap();
        let exe = o.work().join("App.exe");
        assert_eq!(o.placed(&exe), f.0.join("out").join("App.exe"));
        assert_eq!(o.placed(o.work()), f.0.join("out"));
        assert_eq!(o.placed_text(&format!("{} (3 MB)", exe.display())), format!("{} (3 MB)", f.0.join("out").join("App.exe").display()));
    }
}
