//! O grupo de dados da auditoria: copiar e colar na grade, os botões do navegador, trocar a
//! imagem de um campo, o formato nas expressões do relatório, o código de barras ligado a um
//! campo e o erro do `post` nos controles ligados.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::{Edit, Form, Label};
use aylis_core::platform::{ClipboardService, FileDialogOptions, FileDialogService, LocaleInfo};
use aylis_core::*;
use aylis_data::*;
use aylis_dbcontrols::*;
use aylis_providers::Barcode;

struct FakeClipboard(Rc<RefCell<String>>);

impl ClipboardService for FakeClipboard {
    fn get_text(&mut self) -> Option<String> {
        Some(self.0.borrow().clone())
    }
    fn set_text(&mut self, text: &str) {
        *self.0.borrow_mut() = text.to_string();
    }
}

struct App {
    ui: Ui,
    form: ComponentId,
    cds: ComponentId,
    ds: ComponentId,
    copied: Rc<RefCell<String>>,
}

fn app() -> App {
    let mut ui = Ui::new();
    ui.services_mut().locale = Some(Box::new(LocaleInfo::pt_br()));
    aylis_controls::register(&mut ui);
    aylis_data::register(&mut ui);
    aylis_dbcontrols::register(&mut ui);
    let copied = Rc::new(RefCell::new(String::new()));
    ui.services_mut().clipboard = Some(Box::new(FakeClipboard(copied.clone())));
    let form = ui.add_root(Form::new("dados", 800.0, 600.0));
    let cds = ui.add(ClientDataSet::new().with_key("id"), form);
    ui.add(Field::new("id", FieldType::Integer).width(60.0), cds);
    ui.add(Field::new("nome", FieldType::String).size(10).required().width(150.0), cds);
    ui.add(Field::new("valor", FieldType::Currency).format("#,##0.00").width(100.0), cds);
    ui.add(Field::new("foto", FieldType::Blob), cds);
    let ds = ui.add(DataSource::new(cds), form);
    let row = |i: i64, n: &str, v: &str| vec![i.into(), n.into(), Decimal::parse(v).unwrap().into(), Value::Null];
    data_set(&mut ui, cds).load_rows(vec![row(1, "Ana", "10.5"), row(2, "Bia \"B\"", "1200"), row(3, "Caio", "3")]).unwrap();
    App { ui, form, cds, ds, copied }
}

fn add_grid(a: &mut App) -> ComponentId {
    let grid = a.ui.add(DataGrid::new(a.ds), a.form);
    a.ui.control_mut(grid).unwrap().set_rect(0.0, 0.0, 500.0, 300.0);
    a.ui.set_prop(grid, "columns", r#"[{"field":"id"},{"field":"nome"},{"field":"valor"}]"#).unwrap();
    a.ui.layout();
    a.ui.render_png(a.form, 10.0, 10.0, 1.0);
    a.ui.set_focus(grid);
    grid
}

fn press(a: &mut App, k: Key, ctrl: bool, shift: bool) {
    a.ui.key_down(a.form, KeyEvent { key: k, modifiers: Modifiers { ctrl, shift, ..Default::default() }, ..Default::default() });
    a.ui.process_posted();
}

fn value(a: &App, field: &str) -> Value {
    view(&a.ui, a.cds).value(field).unwrap()
}

#[test]
fn ctrl_c_copies_the_selected_rows_for_a_spreadsheet() {
    let mut a = app();
    let grid = add_grid(&mut a);
    a.ui.set_prop(grid, "multi_select", true).unwrap();
    press(&mut a, Key::Char('a'), true, false);
    press(&mut a, Key::Char('c'), true, false);
    assert_eq!(*a.copied.borrow(), "1\tAna\t10,50\r\n2\t\"Bia \"\"B\"\"\"\t1.200,00\r\n3\tCaio\t3,00");
}

#[test]
fn shift_and_the_arrows_choose_cells_and_moving_undoes_it() {
    let mut a = app();
    let grid = add_grid(&mut a);
    let range = |a: &App| a.ui.get::<DataGrid>(grid).unwrap().cell_range(&a.ui);
    press(&mut a, Key::Down, false, true);
    press(&mut a, Key::Right, false, true);
    assert_eq!(range(&a), Some((0, 1, 0, 1)));
    press(&mut a, Key::Char('c'), true, false);
    assert_eq!(*a.copied.borrow(), "1\tAna\r\n2\t\"Bia \"\"B\"\"\"");
    // Voltando ao começo, é uma célula só; andar sem Shift desfaz.
    press(&mut a, Key::Down, false, true);
    assert_eq!(range(&a), Some((0, 2, 0, 1)));
    press(&mut a, Key::Up, false, false);
    assert_eq!(range(&a), None);
    press(&mut a, Key::Left, false, true);
    press(&mut a, Key::Escape, false, false);
    assert_eq!(range(&a), None);
}

#[test]
fn ctrl_v_writes_the_cell_with_the_rules_of_the_field() {
    let mut a = app();
    let grid = add_grid(&mut a);
    press(&mut a, Key::Right, false, false);
    *a.copied.borrow_mut() = "Davi\r\n".into();
    press(&mut a, Key::Char('v'), true, false);
    assert_eq!(value(&a, "nome"), Value::from("Davi"));
    assert!(a.ui.get::<DataGrid>(grid).unwrap().editor().is_none(), "gravada, o editor fecha");
    // O bloco de uma planilha: a primeira célula.
    *a.copied.borrow_mut() = "Eva\t99\r\nFabio\t1".into();
    press(&mut a, Key::Char('v'), true, false);
    assert_eq!(value(&a, "nome"), Value::from("Eva"));
    // Um valor que o campo recusa: o editor fica, com o erro, e o registro não muda.
    press(&mut a, Key::Right, false, false);
    *a.copied.borrow_mut() = "abc".into();
    press(&mut a, Key::Char('v'), true, false);
    assert!(a.ui.get::<DataGrid>(grid).unwrap().editor().is_some());
    assert_eq!(value(&a, "valor").as_f64(), Some(10.5));
    press(&mut a, Key::Escape, false, false);
    // Só leitura: nada muda.
    a.ui.set_prop(grid, "read_only", true).unwrap();
    press(&mut a, Key::Left, false, false);
    *a.copied.borrow_mut() = "Gil".into();
    press(&mut a, Key::Char('v'), true, false);
    assert_ne!(value(&a, "nome"), Value::from("Gil"));
}

#[test]
fn the_navigator_shows_the_chosen_buttons_with_hints_and_refresh() {
    let mut a = app();
    let nav = a.ui.add(DataNavigator::new(a.ds), a.form);
    a.ui.control_mut(nav).unwrap().set_rect(0.0, 0.0, 300.0, 32.0);
    a.ui.layout();
    let nav_of = |ui: &Ui| ui.get::<DataNavigator>(nav).unwrap().buttons();
    assert_eq!(nav_of(&a.ui).len(), 9, "sem escolha, os nove de sempre");
    a.ui.set_prop(nav, "visible_buttons", "first,next,refresh").unwrap();
    assert_eq!(nav_of(&a.ui), [NavButton::First, NavButton::Next, NavButton::Refresh]);
    // A dica do botão entra e sai com o mouse, e a do app volta.
    a.ui.set_prop(nav, "hint", "Clientes").unwrap();
    let at = |x: f32| PointerEvent { position: PointF::new(x, 16.0), ..Default::default() };
    a.ui.pointer_move(a.form, at(150.0));
    assert_eq!(a.ui.get_prop(nav, "hint").unwrap(), PropValue::from("Clientes"), "desligada, nada muda");
    a.ui.set_prop(nav, "hints", true).unwrap();
    a.ui.pointer_move(a.form, at(50.0));
    assert_eq!(a.ui.get_prop(nav, "hint").unwrap(), PropValue::from("Primeiro"));
    a.ui.pointer_move(a.form, at(500.0));
    assert_eq!(a.ui.get_prop(nav, "hint").unwrap(), PropValue::from("Clientes"));
    // O segundo botão é o próximo, e o terceiro avisa o app.
    let refreshes = Rc::new(RefCell::new(0));
    let count = refreshes.clone();
    a.ui.on(nav, "on_refresh", move |_, _, _| *count.borrow_mut() += 1);
    let click = |a: &mut App, x: f32| {
        a.ui.pointer_move(a.form, at(x));
        a.ui.pointer_down(a.form, at(x));
        a.ui.pointer_up(a.form, at(x));
        a.ui.process_posted();
    };
    click(&mut a, 150.0);
    assert_eq!(value(&a, "id"), Value::Int(2));
    click(&mut a, 250.0);
    assert_eq!(*refreshes.borrow(), 1);
    // Editando, atualizar perderia o que foi digitado.
    data_set(&mut a.ui, a.cds).edit().unwrap();
    click(&mut a, 250.0);
    assert_eq!(*refreshes.borrow(), 1);
}

/// Escolhe sempre o mesmo arquivo.
struct Pick(String);

impl FileDialogService for Pick {
    fn show(&mut self, _: FileDialogOptions, done: Box<dyn FnOnce(Vec<String>) + Send>) {
        done(vec![self.0.clone()]);
    }
}

#[test]
fn the_person_changes_the_image_of_a_blob_field() {
    let mut a = app();
    let image = a.ui.add(DBImage::new(a.ds, "foto"), a.form);
    a.ui.control_mut(image).unwrap().set_rect(0.0, 0.0, 100.0, 100.0);
    a.ui.layout();
    let folder = std::env::temp_dir().join(format!("aylis_dbimage_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let (good, bad) = (folder.join("foto.png"), folder.join("texto.png"));
    let png = aylis_controls::png::encode_png(2, 1, &[255; 8]).unwrap();
    std::fs::write(&good, &png).unwrap();
    std::fs::write(&bad, "não é imagem").unwrap();
    let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let events = Rc::new(RefCell::new(Vec::new()));
    for name in ["on_image_change", "on_error"] {
        let events = events.clone();
        a.ui.on(image, name, move |_, _, _| events.borrow_mut().push(name));
    }
    let drop = |a: &mut App, p: &std::path::Path| a.ui.drop_files(a.form, PointF::new(50.0, 50.0), vec![path(p)]);
    // Sem `editable`, só mostra.
    assert!(!drop(&mut a, &good));
    a.ui.set_prop(image, "editable", true).unwrap();
    assert!(drop(&mut a, &good));
    assert_eq!(value(&a, "foto"), Value::Blob(png.clone()));
    assert!(view(&a.ui, a.cds).state().is_editing());
    // O que não é imagem é recusado, e a de antes fica.
    drop(&mut a, &bad);
    assert_eq!(value(&a, "foto"), Value::Blob(png.clone()));
    assert_eq!(*events.borrow(), ["on_image_change", "on_error"]);
    a.ui.set_focus(image);
    press(&mut a, Key::Delete, false, false);
    assert!(value(&a, "foto").is_null());
    // Colar pixels (uma captura de tela) grava um PNG.
    aylis_core::clipboard::set(&mut a.ui, aylis_core::clipboard::ClipboardContent::image(Image::rgba(3, 1, vec![9; 12])));
    press(&mut a, Key::Char('v'), true, false);
    let Value::Blob(bytes) = value(&a, "foto") else { panic!("sem imagem") };
    assert_eq!(aylis_controls::png::image_size(&bytes), Some((3, 1)));
    // Escolher pelo diálogo.
    a.ui.services_mut().file_dialogs = Some(Box::new(Pick(path(&good))));
    a.ui.invoke(image, "choose_image", &[]).unwrap();
    a.ui.process_posted();
    assert_eq!(value(&a, "foto"), Value::Blob(png));
    std::fs::remove_file(good).unwrap();
    std::fs::remove_file(bad).unwrap();
    std::fs::remove_dir(folder).unwrap();
}

#[test]
fn a_refused_post_shows_the_error_in_the_bound_edit_until_it_is_fixed() {
    let mut a = app();
    let name = a.ui.add(Edit::new(""), a.form);
    let other = a.ui.add(Edit::new(""), a.form);
    a.ui.set_binding(name, "text", Some(a.ds), "nome");
    a.ui.set_binding(other, "text", Some(a.ds), "id");
    a.ui.set_prop(other, "error", "do app").unwrap();
    let error = |a: &App, id| a.ui.get_prop(id, "error").unwrap().to_str().unwrap().to_string();
    for fix in ["cancel", "value"] {
        data_set(&mut a.ui, a.cds).edit().unwrap();
        data_set(&mut a.ui, a.cds).set_value("nome", "").unwrap();
        assert!(data_set(&mut a.ui, a.cds).post().is_err());
        assert_eq!(error(&a, name), "nome é obrigatório");
        if fix == "cancel" {
            data_set(&mut a.ui, a.cds).cancel().unwrap();
        } else {
            data_set(&mut a.ui, a.cds).set_value("nome", "Zé").unwrap();
        }
        assert_eq!(error(&a, name), "", "{fix}");
        assert_eq!(error(&a, other), "do app", "o que o app escreveu fica");
    }
    data_set(&mut a.ui, a.cds).post().unwrap();
}

#[test]
fn a_value_back_to_the_original_leaves_nothing_to_save() {
    let mut a = app();
    let set = |a: &mut App, text: &str| {
        let mut d = data_set(&mut a.ui, a.cds);
        d.edit().unwrap();
        d.set_value("nome", text).unwrap();
        d.post().unwrap();
    };
    set(&mut a, "Outra");
    assert_eq!(view(&a.ui, a.cds).update_status(), Some(RowStatus::Modified));
    assert_eq!(view(&a.ui, a.cds).change_count(), 1);
    set(&mut a, "Ana");
    assert_eq!(view(&a.ui, a.cds).update_status(), Some(RowStatus::Unmodified));
    assert_eq!(view(&a.ui, a.cds).change_count(), 0);
}

/// O `size` do campo e o `max_length` do `Edit` contam igual (os caracteres do Unicode: o emoji
/// com tom de pele são dois).
#[test]
fn the_field_size_and_the_edit_limit_count_the_same() {
    let mut a = app();
    let name = a.ui.add(Edit::new(""), a.form);
    a.ui.set_binding(name, "text", Some(a.ds), "nome");
    a.ui.set_focus(name);
    a.ui.get_mut::<Edit>(name).unwrap().select_all();
    for _ in 0..8 {
        a.ui.text_input(a.form, "👍🏽");
    }
    let typed = a.ui.get_prop(name, "text").unwrap().to_str().unwrap().to_string();
    assert_eq!(typed.chars().count(), 10);
    data_set(&mut a.ui, a.cds).post().unwrap();
    assert_eq!(value(&a, "nome"), Value::from(typed), "o que coube no Edit cabe no campo");
}

#[test]
fn a_report_expression_takes_a_format() {
    let mut a = app();
    let rep = a.ui.add(Report::new(a.ds), a.form);
    let mut band = |kind, text: &str| {
        let b = a.ui.add(ReportBand::new(kind, 20.0), rep);
        let l = a.ui.add(Label::new(text), b);
        a.ui.control_mut(l).unwrap().set_rect(0.0, 0.0, 500.0, 20.0);
        b
    };
    let detail = band(BandKind::Detail, "[id]: [valor * 2 : #,##0.000] [valor:0] [LINE]");
    band(BandKind::Summary, "[SUM(valor) : #,##0.0] em [COUNT() : 000]");
    // O código de barras ligado ao campo sai com o valor de cada registro.
    let code = a.ui.add(Barcode::new("code128", "exemplo"), detail);
    a.ui.set_prop(code, "data_field", "id").unwrap();
    a.ui.layout();
    let pages = report::prepare(&mut a.ui, rep);
    let texts = pages.pages[0].texts();
    assert_eq!(texts, ["1: 21,000 11 1", "1", "2: 2.400,000 1200 2", "2", "3: 6,000 3 3", "3", "1.213,5 em 003"]);
    assert_eq!(a.ui.get::<Barcode>(code).unwrap().text, "exemplo", "o texto do form volta");
}

#[test]
fn a_bound_barcode_follows_the_record_and_trims_the_code() {
    let mut a = app();
    let code = a.ui.add(Barcode::new("code128", "exemplo"), a.form);
    a.ui.set_prop(code, "data_field", "nome").unwrap();
    a.ui.set_prop(code, "data_source", a.ds).unwrap();
    let text = |a: &App| a.ui.get::<Barcode>(code).unwrap().text.clone();
    assert_eq!(text(&a), "Ana");
    data_set(&mut a.ui, a.cds).last().unwrap();
    assert_eq!(text(&a), "Caio");
    let linear = |t: &str| Barcode::new("ean13", t).encode(None);
    assert_eq!(linear(" 789100031550 "), linear("789100031550"));
    assert!(linear("789100031550").is_ok());
    assert!(linear("7891 00031550").is_err(), "o espaço no meio continua recusado");
}
