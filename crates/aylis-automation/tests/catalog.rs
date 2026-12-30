//! `crates/aylis/components.json`, o catálogo das classes que a geração de código usa para o
//! acesso tipado (`frmX.pnlLateral.Visible`), em dia com o registro. Depois
//! de mudar uma classe: `aylis-tool update-catalog`.

use aylis_core::Ui;

#[test]
fn the_components_catalog_matches_the_registry() {
    let mut ui = Ui::new();
    aylis_automation::register_all(&mut ui);
    // O 3D e os documentos: classes que o `register_all` não registra, mas os forms usam.
    aylis_3d::register(&mut ui);
    aylis_docview::register(&mut ui);
    let text = aylis_json::catalog(&ui, aylis_build::CLASSES);
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../aylis/components.json");
    let saved = std::fs::read_to_string(path).unwrap_or_default().replace("\r\n", "\n");
    assert!(saved == text, "crates/aylis/components.json desatualizado: rode aylis-tool update-catalog");
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["Panel"]["visible"], "bool");
    assert_eq!(value["Label"]["text"], "string");
    // Os enums com o tipo Rust e os valores.
    assert_eq!(value["Form"]["window_state"], "enum(WindowState:normal|maximized|minimized|full_screen)");
    let enums = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../aylis/tests/catalog_enums.rs")).unwrap_or_default().replace("\r\n", "\n");
    assert!(enums == aylis_json::catalog_enums_test(&ui), "crates/aylis/tests/catalog_enums.rs desatualizado: rode aylis-tool update-catalog");
}

/// Os eventos que levam o evento inteiro de propósito: o `after_intercept`, como o
/// `on_intercept`, recebe o evento interceptado (o form, quem disparou, o nome e os argumentos
/// dele), que não tem um tipo só.
const WHOLE_EVENT: &[&str] = &["after_intercept"];

/// Todo evento entra no catálogo com o tipo do que leva, senão o handler gerado recebe o evento
/// inteiro em vez do valor já convertido: o evento declarado sem o tipo (`on_event` em vez de
/// `on_event: String`) ficava assim sem aviso. Os que perguntam (`question`) e os que se juntam
/// (`coalesce`) entram por outro caminho.
#[test]
fn every_event_is_in_the_catalog() {
    let mut ui = Ui::new();
    aylis_automation::register_all(&mut ui);
    aylis_3d::register(&mut ui);
    aylis_docview::register(&mut ui);
    let mut missing = Vec::new();
    for class in ui.registry().iter() {
        let instance = (class.create)();
        for info in aylis_core::prop_infos_of(instance.as_ref()) {
            let typed = info.event_arg != aylis_core::EventArg::Unknown;
            let other_path = aylis_core::question::question_fields(info.name).is_some() || aylis_core::question::COALESCED_EVENTS.contains(&info.name);
            if info.kind == aylis_core::PropKind::Event && !typed && !other_path && !WHOLE_EVENT.contains(&info.name) {
                missing.push(format!("{}.{}", class.name, info.name));
            }
        }
    }
    missing.sort();
    missing.dedup();
    assert!(missing.is_empty(), "eventos sem o tipo do que levam (o handler gerado recebe o evento inteiro; declare `evento: Tipo` ou `evento: ()`): {missing:?}");
}
