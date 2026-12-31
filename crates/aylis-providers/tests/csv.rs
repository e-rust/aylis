//! O CSV nos dois sentidos: o `CsvProvider` exportando (números com o separador dentro, a
//! tabulação digitada como `\t`, as fórmulas escapadas, NaN e infinito) e o `CalamineSheets`
//! lendo (o BOM, a coluna "PK", o separador entre aspas, o Windows-1252).

use aylis_controls::Form;
use aylis_core::*;
use aylis_data::{ClientDataSet, DataSource, Field, FieldType, Value, data_set};
use aylis_providers::docs::calamine_sheets::{parse_csv, read_workbook};
use aylis_providers::*;

fn export_setup(rows: Vec<Vec<Value>>) -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_data::register(&mut ui);
    aylis_providers::register(&mut ui);
    let form = ui.add_root(Form::new("x", 800.0, 600.0));
    let cds = ui.add(ClientDataSet::new(), form);
    ui.add(Field::new("nome", FieldType::String).label("Nome"), cds);
    ui.add(Field::new("preco", FieldType::Float).label("Preço"), cds);
    data_set(&mut ui, cds).load_rows(rows).unwrap();
    let ds = ui.add(DataSource::new(cds), form);
    let export = ui.add(Export { data_source: Some(ds), ..Default::default() }, form);
    (ui, form, export)
}

fn csv_text(ui: &mut Ui, form: ComponentId, export: ComponentId, csv: CsvProvider) -> String {
    let csv = ui.add(csv, form);
    ui.set_prop(export, "provider", PropValue::Component(Some(csv))).unwrap();
    String::from_utf8(Export::bytes(ui, export).unwrap()).unwrap()
}

#[test]
fn csv_number_with_the_separator_inside_is_quoted() {
    let (mut ui, form, export) = export_setup(vec![vec!["a".into(), 1.5.into()]]);
    let text = csv_text(&mut ui, form, export, CsvProvider { separator: ",".into(), ..Default::default() });
    let row = text.lines().nth(1).unwrap();
    assert_eq!(row, "a,\"1,5\"");
    assert_eq!(parse_csv(row)[0], ["a", "1,5"]);
}

#[test]
fn csv_tab_typed_as_backslash_t_is_the_tab() {
    let (mut ui, form, export) = export_setup(vec![vec!["a".into(), 2.0.into()]]);
    let csv = ui.add(CsvProvider::default(), form);
    ui.set_prop(csv, "separator", "\\t").unwrap();
    ui.set_prop(export, "provider", PropValue::Component(Some(csv))).unwrap();
    let text = String::from_utf8(Export::bytes(&ui, export).unwrap()).unwrap();
    assert!(text.contains("Nome\tPreço\r\na\t2\r\n"), "{text:?}");
}

#[test]
fn csv_escapes_formulas_and_leaves_nan_and_infinity_empty() {
    let rows = vec![
        vec!["=HYPERLINK(\"http://x\")".into(), f64::NAN.into()],
        vec!["+1".into(), f64::INFINITY.into()],
        vec!["-2".into(), f64::NEG_INFINITY.into()],
        vec!["@SUM(A1)".into(), 3.0.into()],
        vec!["a=b".into(), 4.0.into()],
    ];
    let (mut ui, form, export) = export_setup(rows.clone());
    let text = csv_text(&mut ui, form, export, CsvProvider::default());
    let lines: Vec<&str> = text.lines().skip(1).collect();
    assert_eq!(lines, ["\"'=HYPERLINK(\"\"http://x\"\")\";", "'+1;", "'-2;", "'@SUM(A1);3", "a=b;4"]);
    // Desligado, o texto sai como está.
    let (mut ui, form, export) = export_setup(rows);
    let text = csv_text(&mut ui, form, export, CsvProvider { escape_formulas: false, ..Default::default() });
    assert!(text.contains("\r\n+1;\r\n"), "{text:?}");
}

#[test]
fn sheets_read_the_csv_with_bom() {
    let book = read_workbook("\u{feff}nome;preço\nJoão;1,5\n".as_bytes(), "csv", 1 << 20).unwrap();
    assert_eq!(book.sheets[0].text(0, 0), "nome");
}

#[test]
fn sheets_read_a_csv_starting_with_pk() {
    let book = read_workbook(b"PK;nome\n1;Ana\n", "csv", 1 << 20).unwrap();
    assert_eq!(book.sheets[0].text(1, 1), "Ana");
}

#[test]
fn sheets_guess_the_separator_outside_quotes() {
    let rows = parse_csv("\"Silva, João\";idade\n\"Souza, Ana\";30\n");
    assert_eq!(rows[1], ["Souza, Ana", "30"]);
    // No empate, o `;` (o do Excel em português).
    assert_eq!(parse_csv("a;b,c\n")[0], ["a", "b,c"]);
}

#[test]
fn sheets_read_a_windows_1252_csv() {
    let book = read_workbook(b"nome;cidade\nJos\xe9;S\xe3o Paulo\n", "csv", 1 << 20).unwrap();
    assert_eq!(book.sheets[0].text(1, 0), "José");
    assert_eq!(book.sheets[0].text(1, 1), "São Paulo");
}

/// Uma planilha, um PDF ou uma imagem com o nome `.csv` abria como texto embaralhado.
#[test]
fn a_binary_file_named_csv_is_refused() {
    use aylis_core::providers::DocumentFailure;
    for bytes in [&b"PK\x03\x04\x14\x00\x06\x00"[..], b"\xD0\xCF\x11\xE0\xA1\xB1", b"%PDF-1.7\n", b"\x89PNG\r\n", b"a;b\n\0\0;1"] {
        let error = read_workbook(bytes, "csv", 1 << 20).err().expect("recusado");
        assert_eq!(error.kind, DocumentFailure::Corrupt, "{bytes:?}");
    }
    let first = |bytes: &[u8]| read_workbook(bytes, "csv", 1 << 20).unwrap().sheets[0].text(0, 0).to_string();
    assert_eq!(first(b"PK;Nome\n1;Ana"), "PK", "a coluna da chave primária");
    assert_eq!(first(b"Descri\xE7\xE3o;1"), "Descrição", "o Latin-1 do Excel");
    // O "Texto Unicode" do Excel (UTF-16 com o BOM e tabulação) é texto.
    let utf16: Vec<u8> = "\u{FEFF}Ação\t1".encode_utf16().flat_map(u16::to_le_bytes).collect();
    assert_eq!(first(&utf16), "Ação");
}
