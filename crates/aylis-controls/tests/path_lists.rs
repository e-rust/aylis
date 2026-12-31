//! Os caminhos de vários arquivos escolhidos no `OpenDialog` chegam como lista no `on_select`
//! (um `;` no nome não parte o caminho).

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::platform::{FileDialogOptions, FileDialogService};
use aylis_core::*;

struct Picks(Vec<String>);

impl FileDialogService for Picks {
    fn show(&mut self, _options: FileDialogOptions, done: Box<dyn FnOnce(Vec<String>) + Send>) {
        done(self.0.clone());
    }
}

#[test]
fn the_open_dialog_sends_the_chosen_paths_as_a_list() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let paths = vec![r"C:\fotos\praia;verão.jpg".to_string(), r"C:\fotos\b.png".to_string()];
    ui.services_mut().file_dialogs = Some(Box::new(Picks(paths.clone())));
    let form = ui.add_root(Form::new("frmFotos", 400.0, 300.0));
    let dialog = ui.add(OpenDialog::default(), form);
    ui.set_prop(dialog, "multiple", true).unwrap();
    let got = Rc::new(RefCell::new(None));
    let seen = got.clone();
    ui.on(dialog, "on_select", move |_, _, args| *seen.borrow_mut() = Some(args.clone()));
    OpenDialog::execute(&mut ui, dialog);
    ui.process_posted();
    ui.process_events();
    let args = got.borrow().clone().expect("on_select");
    assert_eq!(args, EventArgs::List(paths.clone()), "a lista, sem juntar com `;`");
    let typed: Vec<String> = EventValue::from_args(&args).unwrap();
    assert_eq!(typed, paths);
    assert_eq!(ui.get_prop(dialog, "file_name").unwrap(), PropValue::String(paths[0].clone()), "o primeiro no `file_name`");
}

/// A `FileDropZone` avisa os arquivos que passam por cima e os recusados pelo filtro como
/// lista (um `;` no nome não parte o caminho).
#[test]
fn the_drop_zone_sends_the_hovering_and_the_rejected_paths_as_lists() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("frmSoltar", 400.0, 300.0));
    let zone = ui.add(FileDropZone::default(), form);
    ui.control_mut(zone).unwrap().set_rect(0.0, 0.0, 200.0, 200.0);
    ui.set_prop(zone, "filter", "Imagens|*.png").unwrap();
    let got = Rc::new(RefCell::new(Vec::new()));
    for event in ["on_file_enter", "on_reject"] {
        let g = got.clone();
        ui.on(zone, event, move |_, _, args| g.borrow_mut().push((event, args.clone())));
    }
    ui.show(form).unwrap();
    ui.layout();
    let paths = vec!["/f/a;b.png".to_string(), "/f/c.pdf".to_string()];
    ui.files_hover(form, PointF::new(50.0, 50.0), Some(paths.clone()));
    ui.drop_files(form, PointF::new(50.0, 50.0), paths);
    ui.process_events();
    let got = got.borrow();
    assert!(got.contains(&("on_file_enter", EventArgs::List(vec!["/f/a;b.png".into()]))), "{got:?}");
    assert!(got.contains(&("on_reject", EventArgs::List(vec!["/f/c.pdf".into()]))), "{got:?}");
}

/// O diálogo que responde sempre o mesmo caminho e anota o nome sugerido de cada abertura.
struct Saves(&'static str, String, std::sync::Arc<std::sync::Mutex<Vec<String>>>);

impl FileDialogService for Saves {
    fn show(&mut self, options: FileDialogOptions, done: Box<dyn FnOnce(Vec<String>) + Send>) {
        self.2.lock().unwrap().push(options.file_name);
        done(vec![format!("{}/{}", self.1, self.0)]);
    }
}

fn settle(ui: &mut Ui) {
    for _ in 0..4 {
        ui.process_posted();
        ui.process_events();
    }
}

/// `default_ext`: o nome digitado sem extensão ganha uma; se esse arquivo já existe, o Aylis
/// pergunta (o sistema só viu o nome sem ela), e o Não volta ao diálogo.
#[test]
fn the_save_dialog_adds_the_extension_and_asks_before_replacing() {
    let dir = std::env::temp_dir().join(format!("aylis_save_ext_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let opened = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    ui.services_mut().file_dialogs = Some(Box::new(Saves("relatorio", dir.display().to_string(), opened.clone())));
    let form = ui.add_root(Form::new("frm", 600.0, 400.0));
    let dialog = ui.add(SaveDialog::default(), form);
    ui.set_prop(dialog, "file_name", "vendas").unwrap();
    ui.set_prop(dialog, "default_ext", ".pdf").unwrap();
    let got = Rc::new(RefCell::new(Vec::new()));
    let seen = got.clone();
    ui.on(dialog, "on_select", move |_, _, args| seen.borrow_mut().push(args.clone()));
    let full = format!("{}/relatorio.pdf", dir.display());

    // Pelo nome, como no JSON, no MCP e nos roteiros.
    ui.invoke(dialog, "execute", &[]).unwrap();
    settle(&mut ui);
    assert_eq!(*got.borrow(), [EventArgs::List(vec![full.clone()])]);
    assert_eq!(*opened.lock().unwrap(), ["vendas.pdf"], "a extensão já vai no nome sugerido");

    std::fs::write(&full, "x").unwrap();
    let answer = |ui: &mut Ui, result| {
        let asked = ui.open_forms().into_iter().find(|f| *f != form).expect("a pergunta");
        ui.set_modal_result(asked, result);
        settle(ui);
    };
    SaveDialog::execute(&mut ui, dialog);
    settle(&mut ui);
    assert_eq!(got.borrow().len(), 1, "espera a resposta");
    answer(&mut ui, ModalResult::No);
    assert_eq!((got.borrow().len(), opened.lock().unwrap().len()), (1, 3), "o Não abre o diálogo de novo");
    answer(&mut ui, ModalResult::Yes);
    assert_eq!(got.borrow().len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// O `MessageDialog` abre pelo nome.
#[test]
fn the_message_dialog_opens_by_name() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("frm", 600.0, 400.0));
    let dialog = ui.add(MessageDialog::new("Pronto", DlgKind::Information, &[ModalResult::Ok]), form);
    let before = ui.open_forms().len();
    ui.invoke(dialog, "execute", &[]).unwrap();
    settle(&mut ui);
    assert_eq!(ui.open_forms().len(), before + 1);
    assert!(ui.invoke(dialog, "nada", &[]).is_err());
}
