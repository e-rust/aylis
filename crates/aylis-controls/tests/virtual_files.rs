//! O `VirtualFiles` com um sistema de mentira: a lista do disco, a origem do app e a recusa.

use std::io::{Cursor, Read};
use std::sync::{Arc, Mutex};

use aylis_controls::*;
use aylis_core::platform::DesktopService;
use aylis_core::virtual_files::*;
use aylis_core::*;

/// O que foi copiado, já lido como quem cola leria.
type Pasted = Arc<Mutex<Vec<(String, String)>>>;

struct FakeDesktop(Pasted);

fn read_all(source: &dyn VirtualFileSource) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (index, file) in checked_files(source).unwrap() {
        let mut text = String::new();
        if let Some(index) = index.filter(|_| !file.is_dir) {
            source.open(index, 0).unwrap().read_to_string(&mut text).unwrap();
        }
        out.push((file.path, text));
    }
    out
}

impl DesktopService for FakeDesktop {
    fn virtual_files_support(&self) -> VirtualFilesSupport {
        VirtualFilesSupport { clipboard: true, drag: false }
    }
    fn copy_virtual_files(&mut self, source: Arc<dyn VirtualFileSource>) -> Result<(), String> {
        *self.0.lock().unwrap() = read_all(&*source);
        Ok(())
    }
}

struct Report;

impl VirtualFileSource for Report {
    fn files(&self) -> std::io::Result<Vec<VirtualFile>> {
        Ok(vec![VirtualFile::file("relatório.txt", 5)])
    }
    fn open(&self, _index: usize, offset: u64) -> std::io::Result<Box<dyn Read + Send>> {
        Ok(Box::new(Cursor::new(b"total"[offset as usize..].to_vec())))
    }
}

#[test]
fn the_list_and_the_source_of_the_app_are_offered() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("f", 100.0, 100.0));
    let id = ui.add(VirtualFiles::default(), form);
    let errors: Arc<Mutex<usize>> = Arc::default();
    let count = errors.clone();
    ui.on(id, "on_error", move |_, _, _| *count.lock().unwrap() += 1);

    assert_eq!(ui.invoke(id, "can_copy", &[]), Ok(PropValue::Bool(false)), "sem o sistema");
    assert!(ui.invoke(id, "copy", &[]).is_err());
    assert_eq!(*errors.lock().unwrap(), 1);

    let pasted = Pasted::default();
    ui.services_mut().desktop = Some(Box::new(FakeDesktop(pasted.clone())));
    assert_eq!(ui.invoke(id, "can_copy", &[]), Ok(PropValue::Bool(true)));
    assert_eq!(ui.invoke(id, "can_drag", &[]), Ok(PropValue::Bool(false)));

    let from = std::env::temp_dir().join(format!("aylis-virtual-component-{}.txt", std::process::id()));
    std::fs::write(&from, "oi").unwrap();
    let source = from.to_string_lossy().replace('\\', "/");
    ui.set_prop(id, "files", format!(r#"[{{"path":"pasta/oi.txt","source":"{source}"}},{{"source":"{source}"}}]"#)).unwrap();
    let copied = ui.invoke(id, "copy", &[]);
    std::fs::remove_file(&from).unwrap();
    copied.unwrap();
    let name = from.file_name().unwrap().to_string_lossy().into_owned();
    let mut got = pasted.lock().unwrap().clone();
    got.sort();
    let mut expected = vec![("pasta".to_string(), String::new()), ("pasta/oi.txt".into(), "oi".into()), (name, "oi".into())];
    expected.sort();
    assert_eq!(got, expected);
    assert!(ui.invoke(id, "copy", &[]).is_err(), "o arquivo da lista sumiu do disco");

    ui.get_mut::<VirtualFiles>(id).unwrap().set_source(Some(Arc::new(Report)));
    ui.invoke(id, "copy", &[]).unwrap();
    assert_eq!(*pasted.lock().unwrap(), [("relatório.txt".to_string(), "total".to_string())]);
}
