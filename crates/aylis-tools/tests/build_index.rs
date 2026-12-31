//! O índice da pasta de compilação com o cargo de verdade: um projeto pequeno (lib, bin,
//! teste e build script) compilado pelo `process::cargo` numa pasta só do teste.

use std::path::Path;

use aylis_tools::build_index::Index;
use aylis_tools::process::{cargo, Control};

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn a_build_records_its_units_and_cleaning_the_project_removes_them() {
    check(false);
}

/// A pasta do cargo 1.100 (`build/<pacote>/<hash>`); nos anteriores, ela é uma opção instável.
#[test]
fn the_same_holds_in_the_folder_of_the_new_cargo() {
    check(true);
}

/// Os hashes das unidades do pacote `meu-app` no perfil, nos dois formatos.
fn hashes(profile: &Path) -> Vec<String> {
    let names = |dir: &Path| std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect::<Vec<_>>();
    let old = names(&profile.join(".fingerprint")).into_iter().filter_map(|n| n.strip_prefix("meu-app-").map(str::to_string));
    // O cargo novo deixa também pastas vazias, sem a impressão digital: não são unidades.
    let folder = profile.join("build").join("meu-app");
    let new = names(&folder).into_iter().filter(|h| folder.join(h).join("fingerprint").is_dir());
    old.chain(new).collect()
}

fn check(new_layout: bool) {
    let root = std::env::temp_dir().join(format!("aylis_build_index_{}_{new_layout}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (dir, target) = (root.join("app"), root.join("target"));
    write(&dir.join("Cargo.toml"), "[package]\nname = \"meu-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n");
    write(&dir.join("build.rs"), "fn main() { println!(\"cargo:rerun-if-changed=build.rs\"); }\n");
    write(&dir.join("src/lib.rs"), "pub fn soma(a: i32, b: i32) -> i32 { a + b }\n");
    write(&dir.join("src/main.rs"), "fn main() { println!(\"{}\", meu_app::soma(1, 2)); }\n");
    write(&dir.join("tests/soma.rs"), "#[test]\nfn soma() { assert_eq!(meu_app::soma(1, 2), 3); }\n");

    let mut envs = vec![("CARGO_TARGET_DIR", target.as_path())];
    if new_layout {
        envs.extend([("RUSTC_BOOTSTRAP", Path::new("1")), ("CARGO_UNSTABLE_BUILD_DIR_NEW_LAYOUT", Path::new("true"))]);
    }
    let mut sink = |_| {};
    cargo("cargo", &["build"], &dir, &envs, &Control::new(), &mut sink).unwrap();
    cargo("cargo", &["test", "--no-run"], &dir, &envs, &Control::new(), &mut sink).unwrap();

    let index = Index::load(&target);
    let project = index.projects.get(&aylis_tools::build_index::project_key(&dir)).expect("o projeto está no índice");
    let profile = target.join("debug");
    let on_disk = hashes(&profile);
    assert!(!new_layout || !profile.join(".fingerprint").exists(), "o cargo usou o formato novo");
    // Toda unidade anotada existe no disco, e é do projeto.
    for (hash, u) in &project.units {
        assert!(on_disk.contains(hash), "{hash} ({}) não está no disco: {on_disk:?}", u.target);
        assert!(u.own, "{} é do projeto", u.target);
    }
    let targets: Vec<&str> = project.units.values().map(|u| u.target.as_str()).collect();
    for wanted in ["debug/meu-app/lib/meu_app", "debug/meu-app/bin/meu-app", "debug/meu-app/test/soma", "debug/meu-app/custom-build/", "debug/meu-app/run-build-script"] {
        assert!(targets.iter().any(|t| t.starts_with(wanted)), "falta {wanted} em {targets:?}");
    }
    // Fora do repositório do aylis: o cargo de fora usa a mesma pasta.
    let config = std::fs::read_to_string(dir.join(".cargo").join("config.toml")).unwrap();
    assert!(config.contains(&format!("target-dir = '{}'", target.display())), "{config}");
    // E com o mesmo perfil das dependências: o cargo de fora não compila outra cópia delas.
    assert!(config.contains("[profile.dev.package.\"*\"]\ndebug = false"), "{config}");

    let r = aylis_tools::cleanup::clean_project(&target, &dir);
    assert_eq!(r.units, project.units.len());
    assert!(Index::load(&target).projects.is_empty());
    assert_eq!(hashes(&profile), [] as [&str; 0], "nada do projeto ficou: {:?}", project.units);
    let _ = std::fs::remove_dir_all(&root);
}

/// O `.aylis/sdk` do projeto passa a apontar para outra cópia do Aylis, da mesma versão e com
/// arquivos mais antigos que a compilação anterior: o cargo compara só as datas e dava os crates por
/// compilados, e o projeto não achava o que só a outra cópia tem.
#[test]
fn another_aylis_behind_the_same_link_is_compiled_again() {
    let root = std::env::temp_dir().join(format!("aylis_sdk_swap_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (project, target) = (root.join("meu projeto"), root.join("target"));
    let dir = project.join("rust");
    let link = project.join(".aylis").join("sdk");
    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(30 * 24 * 3600);
    for (copy, function) in [("a", "only_in_a"), ("b", "only_in_b")] {
        let krate = root.join(copy).join("crates").join("aylis");
        write(&krate.join("Cargo.toml"), "[package]\nname = \"aylis\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n");
        write(&krate.join("build.rs"), "fn main() { println!(\"cargo:rerun-if-changed=build.rs\"); }\n");
        write(&krate.join("src/lib.rs"), &format!("pub fn {function}() -> u8 {{ 1 }}\n"));
        for file in ["Cargo.toml", "build.rs", "src/lib.rs"] {
            std::fs::File::options().write(true).open(krate.join(file)).unwrap().set_modified(long_ago).unwrap();
        }
    }
    write(&dir.join("Cargo.toml"), "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\naylis = { path = \"../.aylis/sdk/crates/aylis\" }\n\n[workspace]\n");
    std::fs::create_dir_all(link.parent().unwrap()).unwrap();
    let mut lines = Vec::new();
    let mut build = |copy: &str, function: &str| {
        let _ = std::fs::remove_dir(&link).or_else(|_| std::fs::remove_file(&link));
        aylis_project::codegen::link_folder(&root.join(copy), &link).unwrap();
        write(&dir.join("src/main.rs"), &format!("fn main() {{ aylis::{function}(); }}\n"));
        lines.clear();
        let result = cargo("cargo", &["build"], &dir, &[("CARGO_TARGET_DIR", target.as_path())], &Control::new(), &mut |e| {
            lines.push(format!("{e:?}"));
        });
        result.unwrap_or_else(|e| panic!("com o Aylis {copy}: {e}\n{}", lines.join("\n")));
        lines.iter().any(|l| l.contains("Compiling aylis"))
    };
    assert!(build("a", "only_in_a"));
    assert!(build("b", "only_in_b"), "o outro Aylis compila");
    assert!(build("a", "only_in_a"), "e o primeiro, de volta");
    // A junção refeita para a mesma cópia pode compilar de novo; sem mexer nela, nada recompila.
    write(&dir.join("src/main.rs"), "fn main() { aylis::only_in_a(); }\n");
    let mut again = Vec::new();
    cargo("cargo", &["build"], &dir, &[("CARGO_TARGET_DIR", target.as_path())], &Control::new(), &mut |e| again.push(format!("{e:?}"))).unwrap();
    assert!(!again.iter().any(|l| l.contains("Compiling aylis")), "{again:?}");
    let _ = std::fs::remove_dir_all(&root);
}
