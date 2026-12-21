//! Os apps de demonstração (`examples/<App>`): a Calculadora, o Paint e o Reprodutor
//! Multimídia do Windows e o painel com os dados abertos do IBGE, cada um com o seu roteiro
//! (`examples/scripts/<app>.json`, tocado sem janela).
//!
//! Demora (compila cada app): `cargo test -p aylis-tools --test apps -- --ignored --nocapture`.

use std::path::{Path, PathBuf};

use aylis_project::Project;
use aylis_tools::process::Control;

const APPS: [(&str, &str); 4] = [("Calculadora", "calculadora"), ("Paint", "paint"), ("Player", "player"), ("IBGE", "ibge")];

fn root() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).canonicalize().map(|p| PathBuf::from(p.display().to_string().trim_start_matches(r"\\?\"))).unwrap()
}

fn project(app: &str) -> Project {
    Project::open(root().join("examples").join(app).join(format!("{app}.aylisproj"))).unwrap()
}

#[test]
fn every_app_has_its_code() {
    for (app, script) in APPS {
        let project = project(app);
        let code = project.code_dir();
        assert!(code.join("src").is_dir(), "{app}: sem {}", code.join("src").display());
        assert!(root().join(format!("examples/scripts/{script}.json")).is_file(), "{app}: sem o roteiro");
    }
}

#[test]
#[ignore]
fn the_script_of_every_app_runs_to_the_end() {
    let output = std::env::temp_dir().join(format!("aylis_apps_{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    let mut failures = Vec::new();
    for (app, script) in APPS {
        let script = root().join(format!("examples/scripts/{script}.json"));
        let file = output.join(format!("{app}.json"));
        match aylis_tools::run::script(&project(app), &script, &file, &Control::new(), &mut |_| {}) {
            Ok(state) if state.trim().is_empty() => failures.push(format!("{app}: o roteiro não gravou o estado")),
            Ok(_) => eprintln!("{app}: o roteiro rodou"),
            Err(e) => failures.push(format!("{app}: {e}")),
        }
    }
    let _ = std::fs::remove_dir_all(&output);
    let _ = remove_saved();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// O roteiro do Paint grava `script-paint.png` (na pasta de onde o app roda).
fn remove_saved() -> std::io::Result<()> {
    let paint = Path::new(&root()).join("examples/Paint");
    let _ = std::fs::remove_file(paint.join("script-paint.png"));
    let _ = std::fs::remove_file(paint.join(aylis_project::CODE_FOLDER).join("script-paint.png"));
    Ok(())
}

/// O tempo dos handlers (item 38, 3b): o roteiro da Calculadora com `"profile"` grava os tempos
/// dos handlers ao lado do estado (`estado.handlers.json`).
#[test]
#[ignore]
fn the_profile_measures_the_handlers() {
    let output = std::env::temp_dir().join(format!("aylis_apps_profile_{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    // O roteiro da Calculadora com o rastro, sem mexer no arquivo do exemplo.
    let text = std::fs::read_to_string(root().join("examples/scripts/calculadora.json")).unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
    value["profile"] = serde_json::Value::Bool(true);
    let script = output.join("calculadora-profile.json");
    std::fs::write(&script, value.to_string()).unwrap();
    let file = output.join("calculadora.json");
    let result = aylis_tools::run::script(&project("Calculadora"), &script, &file, &Control::new(), &mut |_| {});
    let times: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file.with_extension("handlers.json")).unwrap_or_default()).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&output);
    result.unwrap();
    let counts: Vec<(String, u64)> = times["handlers"].as_object().map(|h| h.iter().map(|(name, t)| (name.clone(), t["count"].as_u64().unwrap_or(0))).collect()).unwrap_or_default();
    assert!(!counts.is_empty(), "nenhum handler medido ({times})");
    assert!(counts.iter().all(|(_, n)| *n > 0), "{counts:?}");
}

/// A linha (a partir de 1) do corpo de um handler: a primeira, a partir da que tem `definition`,
/// que tem `body`. Procurada no fonte, para o teste não depender do número da linha.
fn handler_line(file: &Path, definition: &str, body: &str) -> u32 {
    let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().position(|l| l.contains(definition)).unwrap_or_else(|| panic!("{definition} não está em {}", file.display()));
    let at = lines[start..].iter().position(|l| l.contains(body)).unwrap_or_else(|| panic!("{body} não está depois de {definition}")) + start;
    at as u32 + 1
}

/// "Executar com cobertura" (item 38, 4c; decidido em 08/12, ponta 4) pelo roteiro da
/// Calculadora: as linhas que rodaram vão para `.aylis/line-coverage.json`, só com os fontes do
/// app, e a linha do handler que os botões clicados chamam (`tecla_click`) rodou. Precisa do
/// `llvm-tools` (pulado, com aviso, sem ele).
#[test]
#[ignore]
fn the_coverage_marks_the_clicked_handler() {
    use aylis_tools::line_coverage;
    let project = project("Calculadora");
    let output = std::env::temp_dir().join(format!("aylis_apps_coverage_{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    let script = root().join("examples/scripts/calculadora.json");
    let result = aylis_tools::run::script_with(&project, &script, &output.join("estado.json"), true, &Control::new(), &mut |_| {});
    let _ = std::fs::remove_dir_all(&output);
    match result {
        // Sem a ferramenta de cobertura nesta máquina: a mensagem diz o que falta.
        Err(e) if e.contains("precisa") || e.contains("não encontrado") || e.contains("não traz") => {
            return eprintln!("[aylis-skip] Calculadora com cobertura: pulado ({e})");
        }
        Err(e) => panic!("Calculadora com cobertura: {e}"),
        Ok(_) => {}
    }
    let report = line_coverage::load(&line_coverage::report_path(&project));
    let (hit, total) = line_coverage::summary(&report);
    let code = project.code_dir();
    assert!(hit > 0 && report.keys().all(|f| line_coverage::keep(&code, f)), "{hit} de {total} linhas, arquivos {:?}", report.keys().collect::<Vec<_>>());
    let source = "src/forms/calculadora.rs";
    let file = code.join(source);
    let line = handler_line(&file, "fn tecla_click", "self.apertar(ui");
    let wanted = file.file_name().unwrap().to_string_lossy().to_lowercase();
    let Some((_, lines)) = report.iter().find(|(f, _)| f.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase() == wanted)) else {
        panic!("{source} fora da cobertura (arquivos: {:?})", report.keys().collect::<Vec<_>>());
    };
    let ran: Vec<String> = lines.iter().filter(|(_, n)| **n > 0).map(|(l, _)| l.to_string()).collect();
    assert!(lines.get(&line).is_some_and(|n| *n > 0), "a linha {line} de {source} não rodou; rodaram: {}", ran.join(", "));
}
