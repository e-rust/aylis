//! O gerenciador de senhas do sistema nos campos (o `content_type` do `Edit`).

use std::cell::RefCell;
use std::rc::Rc;

use aylis_core::autofill::{AutofillService, AutofillState, ContentType};
use aylis_core::{ComponentId, PropValue, Ui};

#[derive(Default)]
struct Seen {
    updates: Vec<AutofillState>,
    finished: Vec<(bool, Vec<String>)>,
}

struct Fake(Rc<RefCell<Seen>>);

impl AutofillService for Fake {
    fn update(&mut self, state: &AutofillState) {
        self.0.borrow_mut().updates.push(state.clone());
    }

    fn finish(&mut self, save: bool) {
        let mut seen = self.0.borrow_mut();
        let values = seen.updates.last().map(|s| s.fields.iter().map(|f| f.text.clone()).collect()).unwrap_or_default();
        seen.finished.push((save, values));
    }
}

fn login() -> (Ui, ComponentId, Rc<RefCell<Seen>>) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = serde_json::json!({ "aylis": 1, "root": { "class": "Form", "name": "frmLogin", "width": 400, "height": 700, "children": [
        { "class": "Edit", "name": "edtBusca", "left": 10, "top": 10, "width": 200, "height": 30 },
        { "class": "Layout", "name": "pnl", "left": 0, "top": 100, "width": 400, "height": 300, "children": [
            { "class": "Edit", "name": "edtUsuario", "left": 10, "top": 10, "width": 200, "height": 30, "content_type": "username", "char_case": "lower" },
            { "class": "Edit", "name": "edtSenha", "left": 10, "top": 60, "width": 200, "height": 30, "content_type": "password", "password": true },
            { "class": "Edit", "name": "edtCodigo", "left": 10, "top": 110, "width": 200, "height": 30, "content_type": "one_time_code", "visible": false },
            { "class": "Edit", "name": "edtPin", "left": 10, "top": 160, "width": 200, "height": 30, "password": true }
        ] }
    ] } });
    let root = aylis_json::load_value(&mut ui, &form, None).unwrap();
    let seen = Rc::new(RefCell::new(Seen::default()));
    ui.services_mut().autofill = Some(Box::new(Fake(seen.clone())));
    ui.layout();
    (ui, root, seen)
}

/// O sistema recebe os campos marcados quando o foco entra num deles, e só então; o campo de senha
/// sem `content_type` não aparece.
#[test]
fn the_marked_fields_reach_the_system_with_the_focus() {
    let (mut ui, form, seen) = login();
    let id = |ui: &Ui, name: &str| ui.find(name).unwrap();
    let search = id(&ui, "edtBusca");
    ui.set_focus(search);
    ui.sync_autofill(form);
    assert!(seen.borrow().updates.is_empty(), "o campo comum não oferece nada");

    let user = id(&ui, "edtUsuario");
    ui.set_focus(user);
    ui.sync_autofill(form);
    ui.sync_autofill(form);
    assert_eq!(seen.borrow().updates.len(), 1, "sem mudança, sem aviso");
    let state = seen.borrow().updates[0].clone();
    assert_eq!(state.fields.iter().map(|f| f.content).collect::<Vec<_>>(), [ContentType::Username, ContentType::Password]);
    assert_eq!(state.focused, Some(state.fields[0].number));
    assert!(!state.fields[0].secret && state.fields[1].secret);
    assert_eq!((state.fields[1].rect.x, state.fields[1].rect.y), (10.0, 160.0), "nas coordenadas do form");

    // O digitado chega, com o mesmo número do campo; a senha com o foco também.
    ui.text_input(form, "ana");
    ui.sync_autofill(form);
    ui.set_focus(id(&ui, "edtSenha"));
    ui.sync_autofill(form);
    let last = seen.borrow().updates.last().unwrap().clone();
    assert_eq!((last.fields[0].text.as_str(), last.fields[0].number), ("ana", state.fields[0].number));
    assert_eq!(last.focused, Some(state.fields[1].number));

    // O campo escondido depois sai da lista.
    let password = id(&ui, "edtSenha");
    ui.set_prop(password, "visible", false).unwrap();
    ui.sync_autofill(form);
    assert_eq!(seen.borrow().updates.last().unwrap().fields.len(), 1);
}

/// O preenchido entra como o digitado: o texto todo, com o `on_change` e as regras do campo.
#[test]
fn the_system_fills_like_the_keyboard() {
    let (mut ui, form, seen) = login();
    let (user, password) = (ui.find("edtUsuario").unwrap(), ui.find("edtSenha").unwrap());
    ui.set_prop(user, "text", "velho").unwrap();
    let changes = Rc::new(RefCell::new(Vec::new()));
    let log = changes.clone();
    ui.on(user, "on_change", move |ui, id, _| log.borrow_mut().push(ui.get_prop(id, "text").unwrap()));
    ui.set_focus(password);
    ui.sync_autofill(form);
    let numbers: Vec<i32> = seen.borrow().updates[0].fields.iter().map(|f| f.number).collect();
    assert!(ui.autofill(numbers[0], "Ana@Empresa.com") && ui.autofill(numbers[1], "S3nha!"));
    assert_eq!(*changes.borrow(), [PropValue::from("ana@empresa.com")], "uma mudança, com o char_case");
    assert_eq!(ui.get_prop(password, "text").unwrap(), PropValue::from("S3nha!"));
    assert_eq!(ui.focused(form), Some(password), "o foco não muda");
    // Só leitura, ou um campo que não existe mais: recusa.
    ui.set_prop(user, "read_only", true).unwrap();
    assert!(!ui.autofill(numbers[0], "x") && !ui.autofill(99, "x"));
}

/// O fim do login leva o valor de agora, e o campo que continua com o foco não oferece de novo.
#[test]
fn the_end_of_the_login_is_told_once() {
    let (mut ui, form, seen) = login();
    // Antes de qualquer campo com foco, não há o que guardar.
    ui.finish_autofill(form, true);
    assert!(seen.borrow().finished.is_empty());
    let password = ui.find("edtSenha").unwrap();
    ui.set_focus(password);
    ui.sync_autofill(form);
    ui.text_input(form, "abc");
    // Pelo nome, como os forms e o MCP chamam.
    ui.invoke(form, "finish_autofill", &[PropValue::Bool(true)]).unwrap();
    assert_eq!(seen.borrow().finished, [(true, vec![String::new(), "abc".into()])]);
    let updates = seen.borrow().updates.len();
    ui.set_prop(password, "text", "").unwrap();
    ui.sync_autofill(form);
    assert_eq!(seen.borrow().updates.len(), updates, "limpar o campo não volta a oferecer");
    // Outro foco: começa de novo.
    let user = ui.find("edtUsuario").unwrap();
    ui.set_focus(user);
    ui.sync_autofill(form);
    assert_eq!(seen.borrow().updates.len(), updates + 1);
    ui.finish_autofill(password, false);
    assert!(!seen.borrow().finished[1].0);
    // De dentro de um evento do próprio campo (o Enter da senha), que está em uso nessa hora.
    ui.text_input(form, "ana");
    ui.sync_autofill(form);
    ui.on(user, "on_change", |ui, sender, _| ui.finish_autofill(sender, true));
    ui.set_focus(password);
    ui.sync_autofill(form);
    ui.set_focus(user);
    ui.sync_autofill(form);
    ui.text_input(form, "b");
    let last = seen.borrow().finished.last().cloned().unwrap();
    assert!(last.0 && last.1.len() == 2, "{last:?}");
}
