//! Uma compilação que fica sem espaço no meio limpa o que não está em uso e continua, com um cargo
//! de verdade. Num binário só dele: troca a pasta do usuário do processo, onde ficam as Opções.

use std::path::Path;

use aylis_tools::{Control, Event};

#[test]
fn a_build_that_runs_out_of_space_cleans_and_goes_on() {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join("build_room");
    let _ = std::fs::remove_dir_all(&base);
    let (home, target, app) = (base.join("home"), base.join("target"), base.join("app"));
    std::fs::create_dir_all(home.join(".aylis")).unwrap();
    std::fs::create_dir_all(app.join("src")).unwrap();
    // O mínimo livre maior que qualquer disco: para a limpeza, falta espaço o tempo todo.
    let settings = serde_json::json!({ "target_dir": target, "cleanup_min_free_gb": "1000000000" });
    std::fs::write(home.join(".aylis").join("tools.json"), settings.to_string()).unwrap();
    std::fs::write(app.join("Cargo.toml"), "[package]\nname = \"room\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n").unwrap();
    std::fs::write(app.join("src").join("main.rs"), "fn main() {}\n").unwrap();
    // A primeira rodada "enche o disco": cria uma pasta de compilação sem uso há 3 horas e falha.
    // As seguintes falham enquanto ela existir.
    std::fs::write(
        app.join("build.rs"),
        r#"
use std::{fs, path::Path, time::{Duration, SystemTime}};
fn main() {
    let old = Path::new("../target-old/debug");
    let runs = fs::read_to_string("runs").unwrap_or_default() + "x";
    fs::write("runs", &runs).unwrap();
    if runs == "x" {
        fs::create_dir_all(old.join(".fingerprint")).unwrap();
        fs::create_dir_all(old.join("deps")).unwrap();
        let file = old.join("deps/libold-0123456789abcdef.rlib");
        fs::write(&file, vec![0u8; 100]).unwrap();
        let before = SystemTime::now() - Duration::from_secs(3 * 3600);
        fs::File::options().write(true).open(&file).unwrap().set_modified(before).unwrap();
    }
    if old.exists() {
        panic!("no space left on device");
    }
}
"#,
    )
    .unwrap();

    let user = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap();
    // SAFETY: o único teste deste binário, antes de abrir qualquer thread.
    unsafe {
        for (key, folder) in [("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")] {
            if std::env::var_os(key).is_none() {
                std::env::set_var(key, Path::new(&user).join(folder));
            }
        }
        std::env::set_var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }, &home);
    }
    let mut lines = Vec::new();
    let mut errors = Vec::new();
    let built = aylis_tools::process::cargo("cargo", &["build"], &app, &[], &Control::new(), &mut |e| match e {
        Event::Line(l, _) => lines.push(l),
        Event::Diagnostic(d) => errors.push(d.message),
        _ => {}
    });
    assert!(built.is_ok(), "{built:?}\n{}", lines.join("\n"));
    assert_eq!(std::fs::read_to_string(app.join("runs")).unwrap(), "xx", "a segunda rodada passou");
    assert!(!base.join("target-old").exists());
    assert!(lines.iter().any(|l| l.contains("a compilação continua")), "{}", lines.join("\n"));
    assert!(errors.is_empty(), "o erro da rodada que ficou sem espaço não é do código: {errors:?}");
}
