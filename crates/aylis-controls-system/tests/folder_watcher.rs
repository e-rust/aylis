//! O `FolderWatcher`: as mudanças de uma rajada chegam juntas num `on_change` só, na thread da
//! tela; desligado, nada chega; sem a feature `folder-watcher`, ele existe e não liga.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use aylis_controls_system::{FolderChangeEvent, FolderWatcher};
use aylis_core::{EventValue, Ui};

/// Uma pasta temporária com nome único, apagada no fim (mesmo se o teste falhar).
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("aylis-folder-watcher-{tag}-{}-{stamp}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Um `Ui` com um `FolderWatcher` na pasta e o que chega no `on_change`.
fn watcher(dir: &TempDir, enabled: bool) -> (Ui, aylis_core::ComponentId, Rc<RefCell<Vec<FolderChangeEvent>>>) {
    let mut ui = Ui::new();
    let id = ui.add_root(FolderWatcher::default());
    let got = Rc::new(RefCell::new(Vec::new()));
    let log = got.clone();
    ui.on(id, "on_change", move |_, _, args| log.borrow_mut().push(FolderChangeEvent::from_args(args).expect("o registro do on_change")));
    ui.set_prop(id, "enabled", enabled).unwrap();
    ui.set_prop(id, "path", dir.0.to_string_lossy().into_owned()).unwrap();
    (ui, id, got)
}

/// Roda o que outras threads mandaram para a tela até `done` ou o prazo (nunca sem limite).
fn pump(ui: &mut Ui, limit: Duration, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while start.elapsed() < limit && !done() {
        ui.process_posted();
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn active(ui: &Ui, id: aylis_core::ComponentId) -> bool {
    ui.get::<FolderWatcher>(id).unwrap().active()
}

#[cfg(feature = "folder-watcher")]
#[test]
fn a_burst_of_changes_arrives_once_and_gathered() {
    use aylis_controls_system::FolderChangeKind;

    let dir = TempDir::new("burst");
    let (mut ui, id, got) = watcher(&dir, true);
    assert!(active(&ui, id), "ligado numa pasta que existe, observa");
    assert_eq!(ui.get_prop(id, "active").ok(), Some(aylis_core::PropValue::Bool(true)));

    // Uma rajada: dois arquivos criados e um deles alterado logo depois.
    std::fs::write(dir.0.join("config.json"), "{}").unwrap();
    std::fs::write(dir.0.join("outro.txt"), "a").unwrap();
    std::fs::write(dir.0.join("config.json"), "{\"a\": 1}").unwrap();

    pump(&mut ui, Duration::from_secs(5), || !got.borrow().is_empty());
    // Mais um tempo, para ver que não vem um segundo aviso da mesma rajada.
    pump(&mut ui, Duration::from_millis(700), || false);

    let events = got.borrow();
    assert_eq!(events.len(), 1, "um aviso só pela rajada: {events:?}");
    let changes = &events[0].changes;
    let names: Vec<&str> = changes.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["config.json", "outro.txt"], "um item por arquivo, na ordem: {changes:?}");
    assert!(changes.iter().all(|c| c.kind == FolderChangeKind::Created), "criado e alterado na rajada é criado: {changes:?}");
    assert!(changes[0].path.ends_with("config.json"));
    drop(events);

    // Depois, uma alteração sozinha: outro aviso, `modified`.
    got.borrow_mut().clear();
    std::fs::write(dir.0.join("config.json"), "{\"a\": 2}").unwrap();
    pump(&mut ui, Duration::from_secs(5), || !got.borrow().is_empty());
    let events = got.borrow();
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].changes.iter().map(|c| (c.name.as_str(), c.kind)).collect::<Vec<_>>(), [("config.json", FolderChangeKind::Modified)]);
    drop(events);

    // Liberado, para: nada mais chega.
    got.borrow_mut().clear();
    ui.free(id);
    std::fs::write(dir.0.join("config.json"), "{\"a\": 3}").unwrap();
    pump(&mut ui, Duration::from_millis(700), || false);
    assert!(got.borrow().is_empty());
}

#[cfg(feature = "folder-watcher")]
#[test]
fn disabled_nothing_arrives_and_enabling_starts() {
    let dir = TempDir::new("disabled");
    let (mut ui, id, got) = watcher(&dir, false);
    assert!(!active(&ui, id));
    std::fs::write(dir.0.join("a.txt"), "a").unwrap();
    pump(&mut ui, Duration::from_millis(700), || false);
    assert!(got.borrow().is_empty(), "desligado, nada chega");

    // Ligar refaz a observação; desligar de novo para.
    ui.set_prop(id, "enabled", true).unwrap();
    assert!(active(&ui, id));
    ui.set_prop(id, "enabled", false).unwrap();
    assert!(!active(&ui, id));
    std::fs::write(dir.0.join("b.txt"), "b").unwrap();
    pump(&mut ui, Duration::from_millis(700), || false);
    assert!(got.borrow().is_empty());
}

#[cfg(feature = "folder-watcher")]
#[test]
fn recursive_sees_the_subfolders() {
    let dir = TempDir::new("recursive");
    std::fs::create_dir_all(dir.0.join("entrada")).unwrap();
    let (mut ui, id, got) = watcher(&dir, true);
    ui.set_prop(id, "recursive", true).unwrap();
    assert!(active(&ui, id));
    std::fs::write(dir.0.join("entrada").join("pedido.json"), "{}").unwrap();
    pump(&mut ui, Duration::from_secs(5), || got.borrow().iter().flat_map(|e| &e.changes).any(|c| c.name == "entrada/pedido.json"));
    assert!(got.borrow().iter().flat_map(|e| &e.changes).any(|c| c.name == "entrada/pedido.json"), "{:?}", got.borrow());
}

#[cfg(feature = "folder-watcher")]
#[test]
fn a_missing_folder_does_not_watch() {
    let dir = TempDir::new("missing");
    let mut ui = Ui::new();
    let id = ui.add_root(FolderWatcher::default());
    ui.set_prop(id, "path", dir.0.join("nao-existe").to_string_lossy().into_owned()).unwrap();
    assert!(!active(&ui, id));
}

/// Criado pelo Rust com a pasta já posta (sem `set_prop`): liga na primeira volta dos timers, e
/// depois o timer some (parado não gasta).
#[cfg(feature = "folder-watcher")]
#[test]
fn created_by_code_starts_on_the_first_timer_and_the_timer_goes_away() {
    let dir = TempDir::new("code");
    let mut ui = Ui::new();
    let id = ui.add_root(FolderWatcher::new(dir.0.to_string_lossy()));
    assert!(!active(&ui, id));
    assert!(ui.next_timer_due().is_some(), "o timer de ligar");
    ui.set_time(1.0);
    ui.run_timers();
    assert!(active(&ui, id));
    assert_eq!(ui.next_timer_due(), None, "ligado, sem timer");
}

#[cfg(not(feature = "folder-watcher"))]
#[test]
fn without_the_feature_it_exists_and_does_not_watch() {
    let dir = TempDir::new("nofeature");
    let (mut ui, id, got) = watcher(&dir, true);
    assert!(!active(&ui, id));
    assert_eq!(ui.get_prop(id, "active").ok(), Some(aylis_core::PropValue::Bool(false)));
    std::fs::write(dir.0.join("a.txt"), "a").unwrap();
    pump(&mut ui, Duration::from_millis(500), || false);
    assert!(got.borrow().is_empty());
    // Sem timer de ligar repetindo: a configuração ficou aplicada (sem observar); o que o
    // `set_prop` agendou antes de aplicar some na volta seguinte.
    ui.set_time(1.0);
    ui.run_timers();
    assert_eq!(ui.next_timer_due(), None);
}

#[cfg(feature = "folder-watcher")]
#[test]
fn a_rename_comes_with_the_old_path_and_a_removal_alone() {
    use aylis_controls_system::FolderChangeKind;

    let dir = TempDir::new("rename");
    std::fs::write(dir.0.join("antes.txt"), "a").unwrap();
    std::fs::write(dir.0.join("apagar.txt"), "b").unwrap();
    let (mut ui, _id, got) = watcher(&dir, true);
    std::fs::rename(dir.0.join("antes.txt"), dir.0.join("depois.txt")).unwrap();
    std::fs::remove_file(dir.0.join("apagar.txt")).unwrap();
    pump(&mut ui, Duration::from_secs(5), || !got.borrow().is_empty());
    pump(&mut ui, Duration::from_millis(500), || false);
    let events = got.borrow();
    assert_eq!(events.len(), 1, "{events:?}");
    let changes = &events[0].changes;
    let renamed = changes.iter().find(|c| c.name == "depois.txt").unwrap_or_else(|| panic!("{changes:?}"));
    assert_eq!(renamed.kind, FolderChangeKind::Renamed);
    assert!(renamed.old_path.ends_with("antes.txt"), "{renamed:?}");
    assert!(changes.iter().all(|c| c.name != "antes.txt"), "o nome de antes não aparece sozinho: {changes:?}");
    assert!(changes.iter().any(|c| c.name == "apagar.txt" && c.kind == FolderChangeKind::Removed), "{changes:?}");
}
