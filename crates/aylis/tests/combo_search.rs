//! A pesquisa do `ComboBox` como o usuário usa: um form carregado no `Headless`, o foco, as
//! letras digitadas, o Enter, e a pintura por parte com a lista aberta, filtrando e rolando.

use aylis::core::{Key, PointF, PropValue, Ui, WheelEvent};
use aylis::headless::Headless;
use aylis::prelude::ComboBox;

/// 31 nomes inventados, "código-APELIDO — NOME"; só o último tem "Oliveira".
fn people() -> Vec<String> {
    const NAMES: [&str; 30] = [
        "ANA PAULA SOUZA", "BRUNO ALVES", "CARLA DIAS", "DANIEL ROCHA", "ELISA MARTINS", "FABIO NUNES", "GABRIELA LIMA",
        "HEITOR CAMPOS", "IRENE FARIAS", "JOAO PEDRO REIS", "KAREN MOTA", "LUCAS BRAGA", "MARINA COSTA", "NELSON PRADO",
        "OTAVIO SALES", "PATRICIA GOMES", "RAFAEL MOURA", "SABRINA VIANA", "TIAGO BARROS", "URSULA PINTO", "VALTER CRUZ",
        "WANDA FREITAS", "XAVIER LOPES", "YARA MENDES", "ZECA RIBEIRO", "ALICE TEIXEIRA", "BEATRIZ CARDOSO",
        "CAIO ANDRADE", "DENISE MACHADO", "EDSON FERREIRA",
    ];
    let mut list: Vec<String> = NAMES
        .iter()
        .enumerate()
        .map(|(i, n)| format!("{}-{} — {n}", 10001 + i, n.split(' ').next().unwrap()))
        .collect();
    list.push("10031-MARCOS — MARCOS DE OLIVEIRA".into());
    list
}

fn form(items: &[String]) -> String {
    let values: Vec<String> = (0..items.len()).map(|i| (10001 + i).to_string()).collect();
    format!(
        r#"{{"aylis": 1, "root": {{"class": "Form", "name": "frmPesquisa", "width": 420, "height": 480, "children": [
            {{"class": "ComboBox", "name": "cbxPessoa", "left": 16, "top": 16, "width": 380, "height": 32, "items": {}, "values": {}}},
            {{"class": "Edit", "name": "edtOutro", "left": 16, "top": 430, "width": 200, "height": 28}}
        ]}}}}"#,
        serde_json::json!(items),
        serde_json::json!(values)
    )
}

fn combo(h: &Headless) -> &ComboBox {
    h.ui.get::<ComboBox>(h.find("cbxPessoa").unwrap()).unwrap()
}

#[test]
fn typing_with_31_options_searches_and_enter_picks() {
    let mut h = Headless::new();
    h.load_form(&form(&people())).unwrap();
    h.focus("cbxPessoa").unwrap();
    h.type_text("Oliv");
    let c = combo(&h);
    assert!(c.is_open(), "a letra abre a lista já pesquisando");
    assert_eq!(c.search_text(), "Oliv");
    assert_eq!(c.matches(c.search_text()), [30], "uma linha só");
    h.press(Key::Enter);
    let c = combo(&h);
    assert_eq!(c.item_index, 30);
    assert!(!c.is_open(), "fechou");
    let id = h.find("cbxPessoa").unwrap();
    assert_eq!(h.ui.get_prop(id, "value").unwrap(), PropValue::String("10031".into()));
    assert_eq!(combo(&h).text(), "10031-MARCOS — MARCOS DE OLIVEIRA");
}

#[test]
fn typing_with_3_options_does_not_open_the_search() {
    let mut h = Headless::new();
    h.load_form(&form(&people()[..3])).unwrap();
    h.focus("cbxPessoa").unwrap();
    h.type_text("bru");
    let c = combo(&h);
    assert!(!c.is_open(), "abaixo do search_threshold, o combo é como era");
    assert_eq!(c.search_text(), "");
}

/// Abrir, filtrar e rolar a lista com a pesquisa: pintar só a área marcada dá a mesma imagem
/// que pintar tudo, e nada muda sem aviso.
#[test]
fn the_search_list_passes_the_partial_paint_check() {
    let enter = |ui: &mut Ui, id| {
        let root = ui.root_of(id);
        ui.key_down(root, aylis::core::KeyEvent { key: Key::Enter, ..Default::default() });
    };
    let mut h = Headless::new();
    h.load_form(&form(&people())).unwrap();
    h.focus("cbxPessoa").unwrap();
    h.check_partial_paint("cbxPessoa", enter).expect("abrindo");

    let mut h = Headless::new();
    h.load_form(&form(&people())).unwrap();
    h.focus("cbxPessoa").unwrap();
    h.press(Key::Enter);
    h.check_partial_paint("cbxPessoa", |ui: &mut Ui, id| {
        let root = ui.root_of(id);
        ui.text_input(root, "a");
        ui.text_input(root, "n");
    })
    .expect("filtrando");

    let roll = |ui: &mut Ui, id| {
        let root = ui.root_of(id);
        for _ in 0..3 {
            ui.wheel(root, WheelEvent { position: PointF::new(200.0, 200.0), delta: PointF::new(0.0, -40.0), lines: true, ..Default::default() });
        }
    };
    let mut h = Headless::new();
    h.load_form(&form(&people())).unwrap();
    h.focus("cbxPessoa").unwrap();
    h.press(Key::Enter);
    h.check_partial_paint("cbxPessoa", roll).expect("rolando");
    // A roda chegou na lista: rolar de novo muda o desenho.
    let before = h.render_rgba().unwrap().0;
    let id = h.find("cbxPessoa").unwrap();
    roll(&mut h.ui, id);
    h.settle();
    assert_ne!(h.render_rgba().unwrap().0, before, "a lista rolou");
}
