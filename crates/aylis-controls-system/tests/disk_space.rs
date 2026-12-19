//! O `ApplicationEvents.disk_space`: o espaço do disco de um caminho, pelo nome do método (o
//! que o JSON, o protocolo e os clientes usam) e pela função Rust.

use aylis_controls_system::{ApplicationEvents, disk_space};
use aylis_core::{PropValue, Ui};

#[test]
fn the_disk_space_of_a_folder_comes_by_name_and_in_rust() {
    let folder = std::env::temp_dir();
    let space = disk_space(&folder).expect("o espaço da pasta temporária");
    assert!(space.total > 0, "o disco tem tamanho: {space:?}");
    assert!(space.available <= space.free && space.free <= space.total, "o usável cabe no livre, e o livre no total: {space:?}");

    let mut ui = Ui::new();
    let app = ui.add_root(ApplicationEvents::default());
    let PropValue::String(json) = ui.invoke(app, "disk_space", &[PropValue::String(folder.display().to_string())]).unwrap() else {
        panic!("o disk_space devolve o registro em JSON");
    };
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["total"].as_u64(), Some(space.total), "{json}");
    assert!(value["available"].as_u64().is_some() && value["free"].as_u64().is_some(), "{json}");

    // Um caminho que não existe: o erro, com o caminho.
    let missing = folder.join("aylis-nao-existe-7f3a").join("nem-esta");
    let err = ui.invoke(app, "disk_space", &[PropValue::String(missing.display().to_string())]).unwrap_err();
    assert!(err.contains("aylis-nao-existe-7f3a"), "{err}");
}
