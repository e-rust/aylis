//! As janelas de escolher arquivo e pasta. No desktop, as do sistema (o `rfd`); na IDE lite
//! do navegador não há disco para escolher: os mesmos métodos, sempre "nada escolhido" (o
//! projeto entra e sai em ZIP, veja `lite.rs`).

#[cfg(feature = "desktop")]
pub use rfd::{AsyncFileDialog, FileDialog};

#[cfg(not(feature = "desktop"))]
pub use lite::{AsyncFileDialog, FileDialog, FileHandle};

/// Escolhe uma pasta pelo `OpenDialog` do Aylis com `kind: folder` (21/11), como um app faria, em
/// vez do `rfd` direto: o mesmo caminho em toda plataforma (o serviço de diálogos de cada
/// sistema, a janela de `near` como dona). `then` roda com a pasta escolhida; cancelar não chama
/// nada. Na IDE lite (o navegador, sem pasta para escolher) volta como cancelado. O diálogo é um
/// componente temporário no form de `near`, liberado ao fechar.
pub fn pick_folder(ui: &mut aylis_core::Ui, near: aylis_core::ComponentId, then: impl FnOnce(&mut aylis_core::Ui, std::path::PathBuf) + 'static) {
    use aylis_controls::{DialogKind, OpenDialog};
    let root = ui.root_of(near);
    let dialog = ui.add(OpenDialog { kind: DialogKind::Folder, ..Default::default() }, root);
    let then = std::cell::RefCell::new(Some(then));
    ui.on(dialog, "on_select", move |ui, id, args| {
        let path = match args {
            aylis_core::EventArgs::List(paths) => paths.first().cloned(),
            _ => ui.get::<OpenDialog>(id).map(|d| d.file_name.clone()),
        };
        ui.free_later(id);
        if let (Some(then), Some(path)) = (then.borrow_mut().take(), path.filter(|p| !p.is_empty())) {
            then(ui, std::path::PathBuf::from(path));
        }
    });
    ui.on(dialog, "on_cancel", |ui, id, _| ui.free_later(id));
    OpenDialog::execute(ui, dialog);
}

#[cfg(not(feature = "desktop"))]
mod lite {
    use std::path::{Path, PathBuf};

    /// A escolha de arquivo síncrona (como a do `rfd`): nunca escolhe nada.
    #[derive(Default)]
    pub struct FileDialog;

    impl FileDialog {
        pub fn new() -> Self {
            Self
        }

        pub fn add_filter(self, _name: impl Into<String>, _extensions: &[impl ToString]) -> Self {
            self
        }

        pub fn set_directory<P: AsRef<Path>>(self, _dir: P) -> Self {
            self
        }

        pub fn set_file_name(self, _name: impl Into<String>) -> Self {
            self
        }

        pub fn pick_file(self) -> Option<PathBuf> {
            None
        }

        pub fn pick_folder(self) -> Option<PathBuf> {
            None
        }

        pub fn save_file(self) -> Option<PathBuf> {
            None
        }
    }

    /// O arquivo escolhido na versão assíncrona.
    pub struct FileHandle(PathBuf);

    impl FileHandle {
        pub fn path(&self) -> &Path {
            &self.0
        }
    }

    /// A escolha de arquivo assíncrona (como a do `rfd`): nunca escolhe nada.
    #[derive(Default)]
    pub struct AsyncFileDialog;

    impl AsyncFileDialog {
        pub fn new() -> Self {
            Self
        }

        pub fn add_filter(self, _name: impl Into<String>, _extensions: &[impl ToString]) -> Self {
            self
        }

        pub fn set_directory<P: AsRef<Path>>(self, _dir: P) -> Self {
            self
        }

        pub fn set_file_name(self, _name: impl Into<String>) -> Self {
            self
        }

        pub async fn pick_file(self) -> Option<FileHandle> {
            None
        }

        pub async fn pick_folder(self) -> Option<FileHandle> {
            None
        }

        pub async fn save_file(self) -> Option<FileHandle> {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use aylis_core::Ui;
    use aylis_core::platform::{FileDialogOptions, FileDialogService};

    /// O diálogo do sistema de mentira: guarda se pediram pasta e devolve `pick`.
    struct Fake {
        folder: std::sync::Arc<std::sync::atomic::AtomicBool>,
        pick: Vec<String>,
    }

    impl FileDialogService for Fake {
        fn show(&mut self, options: FileDialogOptions, done: Box<dyn FnOnce(Vec<String>) + Send>) {
            self.folder.store(options.folder, std::sync::atomic::Ordering::Relaxed);
            done(self.pick.clone());
        }
    }

    fn ui_with(pick: Vec<String>) -> (Ui, aylis_core::ComponentId, std::sync::Arc<std::sync::atomic::AtomicBool>) {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let folder = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        ui.services_mut().file_dialogs = Some(Box::new(Fake { folder: folder.clone(), pick }));
        let form = ui.add_root(aylis_controls::Form::new("frmPasta", 400.0, 300.0));
        let button = ui.add(aylis_controls::Button::new("Procurar…"), form);
        (ui, button, folder)
    }

    /// A pasta vem pelo `OpenDialog` com `kind: folder` (o serviço de diálogos recebe `folder`),
    /// e o `then` recebe o caminho escolhido.
    #[test]
    fn pick_folder_goes_through_the_open_dialog_in_folder_mode() {
        let (mut ui, button, folder) = ui_with(vec![r"C:\projetos\loja".to_string()]);
        let got = Rc::new(RefCell::new(None));
        let seen = got.clone();
        super::pick_folder(&mut ui, button, move |_, path| *seen.borrow_mut() = Some(path));
        ui.process_posted();
        ui.process_events();
        assert!(folder.load(std::sync::atomic::Ordering::Relaxed), "pediu pasta, não arquivo");
        assert_eq!(got.borrow().clone(), Some(std::path::PathBuf::from(r"C:\projetos\loja")));
    }

    /// Cancelado (ou na IDE lite, sem pasta para escolher), o `then` não roda.
    #[test]
    fn a_cancelled_folder_pick_calls_nothing() {
        let (mut ui, button, _) = ui_with(Vec::new());
        let called = Rc::new(RefCell::new(false));
        let seen = called.clone();
        super::pick_folder(&mut ui, button, move |_, _| *seen.borrow_mut() = true);
        ui.process_posted();
        ui.process_events();
        assert!(!*called.borrow());
    }
}
