//! As listas de textos com `;` passadas a array no projeto inteiro (sai em 30/12/2026, com a
//! conversão ao ler).

use aylis_project::{Project, check, create, lists, variant_file};

const FORM: &str = r#"{"aylis":1,"root":{"class":"Form","name":"NAME","width":300,"height":200,"children":[
{"class":"Layout","name":"lay","children":[{"class":"ComboBox","name":"cbxPeriodo","items":"1 h;24 h;7 dias"}]},
{"class":"Label","name":"lblTexto","text":"a;b"},
{"class":"ListBox","name":"lstNova","items":["x;y","z"]}]}}"#;

fn project(name: &str) -> (std::path::PathBuf, Project) {
    let base = std::env::temp_dir().join(format!("aylis_old_lists_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let project = create(&base, "Listas").unwrap();
    let entry = project.forms[0].clone();
    let text = FORM.replace("NAME", &entry.name);
    std::fs::write(project.file(&entry.file), &text).unwrap();
    std::fs::write(project.file(&variant_file(&entry.file, "android")), &text).unwrap();
    std::fs::create_dir_all(project.file("locales")).unwrap();
    let key = format!("@{}.cbxPeriodo.items", entry.name);
    std::fs::write(project.file("locales/en.json"), format!("{{\n  \"{key}\": \"1 h;24 h;7 days\",\n  \"a;b\": \"c;d\"\n}}\n")).unwrap();
    (base, project)
}

#[test]
fn every_form_variant_and_translation_is_converted() {
    let (base, project) = project("convert");
    let entry = project.forms[0].clone();
    let old = |p: &Project| check::project(p, None, false).iter().filter(|i| i.message.contains("formato antigo")).count();
    assert_eq!(old(&project), 2, "um aviso no form e um na variante");

    let found = lists::convert_project(&project).unwrap();
    assert_eq!(found.len(), 3, "{found:?}");
    for file in [entry.file.clone(), variant_file(&entry.file, "android")] {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(project.file(&file)).unwrap()).unwrap();
        let children = &v["root"]["children"];
        assert_eq!(children[0]["children"][0]["items"], serde_json::json!(["1 h", "24 h", "7 dias"]));
        assert_eq!(children[1]["text"], "a;b", "só as listas mudam");
        assert_eq!(children[2]["items"], serde_json::json!(["x;y", "z"]));
    }
    let locale: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(project.file("locales/en.json")).unwrap()).unwrap();
    let own = locale[format!("@{}.cbxPeriodo.items", entry.name)].as_str().unwrap();
    assert_eq!(serde_json::from_str::<Vec<String>>(own).unwrap(), ["1 h", "24 h", "7 days"]);
    assert_eq!(locale["a;b"], "c;d");

    assert_eq!(old(&project), 0);
    assert!(lists::convert_project(&project).unwrap().is_empty(), "a segunda vez não acha nada");
    let _ = std::fs::remove_dir_all(base);
}
