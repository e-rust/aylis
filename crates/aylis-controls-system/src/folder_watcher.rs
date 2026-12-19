//! O `FolderWatcher`: avisa quando os arquivos de uma pasta mudam (o arquivo de configuração
//! editado por fora, a pasta de entrada que recebe arquivos).
//!
//! A observação é do sistema, pela biblioteca `notify` (a feature `folder-watcher`, só no
//! Windows, no Linux e no macOS). Sem a feature, no celular e no navegador, o componente existe,
//! carrega do form e não liga: o `active` diz se está observando.
//!
//! Parado não gasta: a thread do `notify` dorme no sistema, e a que junta as mudanças dorme no
//! canal. O prazo de ~200 ms só conta enquanto há mudança a juntar; o `on_change`
//! vem na thread da tela, pelo `post` do núcleo.

use aylis_core::{Component, EventArgs, EventCtx, PropEnum, properties};

/// O que aconteceu com um arquivo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FolderChangeKind {
    /// Apareceu (criado, ou movido para dentro da pasta).
    Created,
    /// O conteúdo ou os atributos mudaram (ou foi apagado e criado de novo na mesma rajada).
    #[default]
    Modified,
    /// Sumiu (apagado, ou movido para fora da pasta).
    Removed,
    /// Renomeado dentro da pasta: o `old_path` tem o nome de antes.
    Renamed,
}

impl PropEnum for FolderChangeKind {
    const NAMES: &'static [&'static str] = &["created", "modified", "removed", "renamed"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Created, Self::Modified, Self::Removed, Self::Renamed].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Uma mudança na pasta.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct FolderChange {
    /// O que aconteceu.
    pub kind: FolderChangeKind,
    /// O caminho completo do arquivo (ou da pasta).
    pub path: String,
    /// O caminho a partir da pasta observada, com `/` (`entrada/pedido.json`).
    pub name: String,
    /// No `renamed`, o caminho completo de antes; vazio nos outros.
    pub old_path: String,
}

/// O registro do [`FolderChange`].
pub const FOLDER_CHANGE: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "FolderChange",
    fields: &[
        ("kind", aylis_core::PropKind::Enum(<FolderChangeKind as PropEnum>::NAMES)),
        ("path", aylis_core::PropKind::String),
        ("name", aylis_core::PropKind::String),
        ("old_path", aylis_core::PropKind::String),
    ],
};

/// O argumento do `on_change`: a pasta observada e as mudanças juntadas desde o último aviso, na
/// ordem em que vieram (uma por arquivo).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct FolderChangeEvent {
    /// A pasta observada (o `path` do componente, completo).
    pub folder: String,
    pub changes: Vec<FolderChange>,
}

/// O registro do [`FolderChangeEvent`] no acesso tipado.
pub const FOLDER_CHANGE_EVENT: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "FolderChangeEvent",
    fields: &[("folder", aylis_core::PropKind::String), ("changes", aylis_core::PropKind::RecordList(&FOLDER_CHANGE))],
};

impl aylis_core::EventValue for FolderChangeEvent {
    const ARG: aylis_core::EventArg = aylis_core::EventArg::Value(aylis_core::PropKind::Record(&FOLDER_CHANGE_EVENT));
    fn from_args(args: &EventArgs) -> Option<Self> {
        match args {
            EventArgs::Text(t) | EventArgs::Value(aylis_core::PropValue::String(t)) => serde_json::from_str(t).ok(),
            _ => None,
        }
    }
}

/// Observa a pasta `path` (com as de dentro, se `recursive`) enquanto `enabled`, e avisa no
/// `on_change` ([`FolderChangeEvent`]) as mudanças juntadas: um aviso ~200 ms depois da última
/// mudança de uma rajada, com todas, uma por arquivo (criado e alterado na mesma rajada é
/// `created`; criado e apagado não aparece; apagado e criado de novo é `modified`).
///
/// Mudar `path`, `recursive` ou `enabled` refaz a observação; liberar o componente a encerra.
/// `active` diz se está observando: falso desligado, sem pasta, com a pasta inexistente, no
/// designer, sem a feature `folder-watcher` e no celular e no navegador (onde o componente
/// existe e não liga).
pub struct FolderWatcher {
    /// A pasta observada (relativa à pasta atual do app, ou completa).
    pub path: String,
    /// Observa também as pastas de dentro.
    pub recursive: bool,
    /// Observando; desligado, não gasta nada.
    pub enabled: bool,
    /// A configuração já aplicada (`enabled`, `path`, `recursive`), mesmo a que não ligou: não
    /// tenta de novo até ela mudar.
    applied: Option<(bool, String, bool)>,
    /// Criado no designer: nunca observa.
    designing: bool,
    watch: Option<imp::Watch>,
}

impl Default for FolderWatcher {
    fn default() -> Self {
        Self { path: String::new(), recursive: false, enabled: true, applied: None, designing: false, watch: None }
    }
}

impl FolderWatcher {
    /// Um observador da pasta `path` (liga quando entra no `Ui`).
    pub fn new(path: impl Into<String>) -> Self {
        Self { path: path.into(), ..Self::default() }
    }

    /// Está observando de verdade.
    pub fn active(&self) -> bool {
        self.watch.is_some()
    }

    // Só leitura: o Object Inspector mostra, gravar não muda nada.
    fn set_active(&mut self, _: bool) {}

    fn wanted(&self) -> (bool, String, bool) {
        (self.enabled, self.path.trim().to_string(), self.recursive)
    }

    /// Falta aplicar a configuração (ligar, desligar ou refazer).
    fn pending(&self) -> bool {
        !self.designing && self.applied.as_ref() != Some(&self.wanted())
    }

    /// Liga, desliga ou refaz a observação conforme as propriedades.
    fn sync(&mut self, ctx: &mut EventCtx<'_>) {
        if ctx.ui.design_mode() {
            self.designing = true;
            self.watch = None;
            return;
        }
        if !self.pending() {
            return;
        }
        let wanted = self.wanted();
        // A anterior para antes de a nova começar (e o que ela ainda juntava é descartado).
        self.watch = None;
        if wanted.0 && !wanted.1.is_empty() {
            self.watch = imp::Watch::start(&wanted.1, wanted.2, ctx.id, ctx.ui.poster());
        }
        self.applied = Some(wanted);
    }
}

impl Component for FolderWatcher {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "FolderWatcher"
    }

    properties! {
        path: String => "Behavior",
        recursive: bool => "Behavior",
        enabled: bool => "Behavior";
        events: on_change: FolderChangeEvent;
        computed: active: bool => active / set_active
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if matches!(name, "path" | "recursive" | "enabled") {
            self.sync(ctx);
        }
    }
}

/// O timer só existe para o componente criado pelo Rust com as propriedades já postas (sem
/// passar pelo `set_prop`): uma volta, para ligar, e some. Parado, sem timer.
impl aylis_core::Timed for FolderWatcher {
    fn timer_interval(&self) -> Option<f64> {
        self.pending().then_some(0.01)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        self.sync(ctx);
    }
}

// ---------------------------------------------------------------------------
// A observação de verdade (o `notify`)

#[cfg(all(feature = "folder-watcher", any(windows, target_os = "linux", target_os = "macos")))]
mod imp {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, mpsc};
    use std::time::{Duration, Instant};

    use aylis_core::{ComponentId, EventArgs, Poster};
    use notify::event::{EventKind, ModifyKind, RenameMode};
    use notify::{RecursiveMode, Watcher};

    use super::{FolderChange, FolderChangeEvent, FolderChangeKind};

    /// Quanto esperar depois da última mudança antes de avisar (um editor grava em três passos:
    /// cria o temporário, escreve, renomeia; o app recebe um aviso só, com tudo).
    const GATHER_DELAY_MS: u64 = 200;

    /// Numa rajada que não para (um arquivo sendo copiado por minutos), avisa ao menos a cada
    /// tanto, em vez de esperar o fim.
    const GATHER_MAX_MS: u64 = 2000;

    /// Uma observação ligada. Ao cair, o `notify` para, o canal fecha e a thread que junta as
    /// mudanças termina; o que ela já tinha mandado para a tela é descartado (`alive`).
    pub struct Watch {
        _watcher: notify::RecommendedWatcher,
        alive: Arc<AtomicBool>,
    }

    impl Drop for Watch {
        fn drop(&mut self) {
            self.alive.store(false, Ordering::SeqCst);
        }
    }

    impl Watch {
        /// Começa a observar; `None` se a pasta não existe ou o sistema recusou.
        pub fn start(path: &str, recursive: bool, id: ComponentId, poster: Poster) -> Option<Watch> {
            let root = std::path::absolute(path).ok()?;
            if !root.is_dir() {
                return None;
            }
            let (tx, rx) = mpsc::channel::<notify::Event>();
            let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                if let Ok(event) = event {
                    let _ = tx.send(event);
                }
            })
            .ok()?;
            let mode = if recursive { RecursiveMode::Recursive } else { RecursiveMode::NonRecursive };
            watcher.watch(&root, mode).ok()?;
            let alive = Arc::new(AtomicBool::new(true));
            let thread_alive = alive.clone();
            std::thread::Builder::new()
                .name("aylis-folder-watcher".into())
                .spawn(move || gather(rx, root, id, poster, thread_alive))
                .ok()?;
            Some(Watch { _watcher: watcher, alive })
        }
    }

    /// Junta as rajadas e manda cada uma para a tela. Sem mudança, dorme no canal.
    fn gather(rx: mpsc::Receiver<notify::Event>, root: PathBuf, id: ComponentId, poster: Poster, alive: Arc<AtomicBool>) {
        let delay = Duration::from_millis(GATHER_DELAY_MS);
        let max = Duration::from_millis(GATHER_MAX_MS);
        loop {
            // Parado: espera sem prazo a primeira mudança (o canal fecha com a observação).
            let Ok(first) = rx.recv() else { return };
            let started = Instant::now();
            let mut batch = Batch::default();
            batch.add(first);
            loop {
                if started.elapsed() >= max {
                    break;
                }
                match rx.recv_timeout(delay) {
                    Ok(event) => batch.add(event),
                    Err(mpsc::RecvTimeoutError::Timeout) => break,
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
            }
            let changes = batch.finish(&root);
            if changes.is_empty() {
                continue;
            }
            if !alive.load(Ordering::SeqCst) {
                return;
            }
            let event = FolderChangeEvent { folder: root.to_string_lossy().into_owned(), changes };
            let Ok(json) = serde_json::to_string(&event) else { continue };
            let alive = alive.clone();
            poster.post_to(id, move |ui| {
                // Uma observação refeita (ou desligada) enquanto o aviso vinha: não vale mais.
                if alive.load(Ordering::SeqCst) {
                    ui.fire(id, "on_change", &EventArgs::Text(json));
                }
            });
        }
    }

    /// As mudanças de uma rajada, uma por arquivo, na ordem da primeira vez que cada um apareceu.
    #[derive(Default)]
    struct Batch {
        items: Vec<Option<(PathBuf, FolderChangeKind, Option<PathBuf>)>>,
        index: HashMap<PathBuf, usize>,
        /// A metade "de onde" de um renomear que o sistema manda em dois avisos (o Windows).
        rename_from: Option<PathBuf>,
    }

    impl Batch {
        fn add(&mut self, event: notify::Event) {
            let mut paths = event.paths.into_iter();
            match event.kind {
                EventKind::Access(_) => {}
                EventKind::Create(_) => paths.for_each(|p| self.put(p, FolderChangeKind::Created)),
                EventKind::Remove(_) => paths.for_each(|p| self.put(p, FolderChangeKind::Removed)),
                EventKind::Modify(ModifyKind::Name(mode)) => match mode {
                    RenameMode::From => {
                        if let Some(lone) = self.rename_from.replace(paths.next().unwrap_or_default()) {
                            self.put(lone, FolderChangeKind::Removed);
                        }
                    }
                    RenameMode::To => {
                        let to = paths.next().unwrap_or_default();
                        match self.rename_from.take() {
                            Some(from) => self.rename(from, to),
                            None => self.put(to, FolderChangeKind::Created),
                        }
                    }
                    RenameMode::Both => {
                        if let (Some(from), Some(to)) = (paths.next(), paths.next()) {
                            self.rename(from, to);
                        }
                    }
                    // Sem saber de onde para onde: o caminho dado existe ou não.
                    _ => paths.for_each(|p| {
                        let kind = if p.exists() { FolderChangeKind::Created } else { FolderChangeKind::Removed };
                        self.put(p, kind);
                    }),
                },
                EventKind::Modify(_) | EventKind::Any | EventKind::Other => paths.for_each(|p| self.put(p, FolderChangeKind::Modified)),
            }
        }

        /// Junta `kind` ao que o arquivo já teve nesta rajada.
        fn put(&mut self, path: PathBuf, kind: FolderChangeKind) {
            use FolderChangeKind::*;
            if path.as_os_str().is_empty() {
                return;
            }
            let Some(&at) = self.index.get(&path) else {
                self.index.insert(path.clone(), self.items.len());
                self.items.push(Some((path, kind, None)));
                return;
            };
            let Some(item) = &mut self.items[at] else {
                // Criado e apagado antes, nesta rajada: volta como se fosse novo.
                self.items[at] = Some((path, kind, None));
                return;
            };
            let merged = match (item.1, kind) {
                // Criado e apagado na mesma rajada (o temporário de um editor): não aparece.
                (Created, Removed) => None,
                (Created, _) => Some(Created),
                (Removed, Created | Modified) => Some(Modified),
                (Renamed, Modified) => Some(Renamed),
                (_, new) => Some(new),
            };
            match merged {
                Some(k) => {
                    if k != Renamed {
                        item.2 = None;
                    }
                    item.1 = k;
                }
                None => self.items[at] = None,
            }
        }

        fn rename(&mut self, from: PathBuf, to: PathBuf) {
            // O de antes sai da lista (já não existe com aquele nome).
            if let Some(&at) = self.index.get(&from) {
                self.items[at] = None;
            }
            self.put(to.clone(), FolderChangeKind::Renamed);
            if let Some(&at) = self.index.get(&to)
                && let Some(item) = &mut self.items[at]
            {
                item.1 = FolderChangeKind::Renamed;
                item.2 = Some(from);
            }
        }

        fn finish(mut self, root: &Path) -> Vec<FolderChange> {
            if let Some(lone) = self.rename_from.take() {
                self.put(lone, FolderChangeKind::Removed);
            }
            self.items
                .into_iter()
                .flatten()
                .map(|(path, kind, old)| FolderChange {
                    kind,
                    name: path.strip_prefix(root).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default(),
                    path: path.to_string_lossy().into_owned(),
                    old_path: old.map(|o| o.to_string_lossy().into_owned()).unwrap_or_default(),
                })
                .collect()
        }
    }
}

/// Sem a feature `folder-watcher`, no celular e no navegador: o componente existe e não liga.
#[cfg(not(all(feature = "folder-watcher", any(windows, target_os = "linux", target_os = "macos"))))]
mod imp {
    use aylis_core::{ComponentId, Poster};

    pub struct Watch;

    impl Watch {
        pub fn start(_path: &str, _recursive: bool, _id: ComponentId, _poster: Poster) -> Option<Watch> {
            None
        }
    }
}
