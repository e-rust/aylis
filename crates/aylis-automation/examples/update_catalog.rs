//! Regrava `crates/aylis/components.json` (o catálogo das classes para o acesso tipado nas
//! linguagens) a partir do registro. Rode por `aylis-tool update-catalog`.

use aylis_core::Ui;

fn main() {
    let mut ui = Ui::new();
    aylis_automation::register_all(&mut ui);
    // O 3D e os documentos: classes que o `register_all` não registra, mas os forms usam.
    aylis_3d::register(&mut ui);
    aylis_docview::register(&mut ui);
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../aylis/components.json");
    std::fs::write(path, aylis_json::catalog(&ui, aylis_build::CLASSES)).expect("crates/aylis/components.json");
    // O teste que confere os enums do catálogo no `aylis::prelude`.
    let test = concat!(env!("CARGO_MANIFEST_DIR"), "/../aylis/tests/catalog_enums.rs");
    std::fs::write(test, aylis_json::catalog_enums_test(&ui)).expect("crates/aylis/tests/catalog_enums.rs");
    println!("crates/aylis/components.json atualizado");
}
