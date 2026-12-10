//! Os textos dos controles de dados no idioma do app (o idioma vale para o processo: um teste
//! só).

use aylis_controls::{Form, Label};
use aylis_core::messages;
use aylis_core::pages::{Op, RecordingCanvas};
use aylis_core::platform::LocaleInfo;
use aylis_core::*;
use aylis_data::*;
use aylis_dbcontrols::*;

fn texts(ui: &mut Ui, form: ComponentId) -> Vec<String> {
    let mut c = RecordingCanvas::new(None);
    ui.paint(form, &mut c);
    c.ops.iter().filter_map(|o| if let Op::Text { text, .. } = o { Some(text.clone()) } else { None }).collect()
}

#[test]
fn the_data_controls_speak_the_app_language() {
    let mut ui = Ui::new();
    ui.services_mut().locale = Some(Box::new(LocaleInfo::en_us()));
    aylis_controls::register(&mut ui);
    aylis_data::register(&mut ui);
    aylis_dbcontrols::register(&mut ui);
    let form = ui.add_root(Form::new("r", 800.0, 600.0));
    let cds = ui.add(ClientDataSet::new(), form);
    ui.add(Field::new("item", FieldType::String), cds);
    let ds = ui.add(DataSource::new(cds), form);
    data_set(&mut ui, cds).load_rows(vec![vec!["Item 1".into()]]).unwrap();
    let rep = ui.add(Report::new(ds), form);
    let band = ui.add(ReportBand::new(BandKind::Detail, 30.0), rep);
    let label = ui.add(Label::new("[item]"), band);
    ui.control_mut(label).unwrap().set_rect(0.0, 0.0, 400.0, 30.0);
    let preview = ui.add(ReportPreview::new(rep), form);
    ui.control_mut(preview).unwrap().set_rect(0.0, 0.0, 700.0, 520.0);
    let nav = ui.add(DataNavigator::new(ds), form);
    ui.layout();
    ReportPreview::refresh(&mut ui, preview);

    messages::set_language("en");
    let shown = texts(&mut ui, form);
    assert!(shown.iter().any(|t| t == "1 of 1"), "a barra da visualização em português: {shown:?}");
    assert!(shown.iter().any(|t| t == "Fit") && shown.iter().any(|t| t == "Print…"), "{shown:?}");
    assert!(!shown.iter().any(|t| t == "Ajustar" || t == "Imprimir…"), "{shown:?}");
    let names: Vec<String> = ui.get::<DataNavigator>(nav).unwrap().accessible_items().unwrap().access_items(&ui, nav).into_iter().map(|i| i.name).collect();
    assert_eq!(names[0], "First");
    assert_eq!(names[5], "Delete");
    let error = aylis_providers::Barcode::new("code39", "ç").encode(None).unwrap_err();
    assert_eq!(error, "Code 39 has no character 'Ç'");

    messages::set_language("pt");
    let shown = texts(&mut ui, form);
    assert!(shown.iter().any(|t| t == "1 de 1"), "{shown:?}");
}
