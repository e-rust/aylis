//! Os apps de demonstração (`examples/<App>`): a Calculadora, o Paint e o Reprodutor
//! Multimídia do Windows e o painel com os dados abertos do IBGE, cada um com o código em Rust, Python, TypeScript, C#, Java, Go, C++
//! e Free Pascal (uma pasta por linguagem) e um visual só. O mesmo roteiro
//! (`examples/scripts/<app>.json`, tocado sem janela) tem de dar o mesmo estado em todas.
//!
//! Demora (compila cada linguagem) e precisa das ferramentas de cada uma:
//! `cargo test -p aylis-tools --test apps -- --ignored --nocapture`. Uma linguagem sem
//! compilador na máquina é pulada com aviso (as que estão fora do PATH vão na aba da linguagem
//! nas Opções da IDE, `aylis_tools::settings`).

use std::path::{Path, PathBuf};
use std::process::Command;

use aylis_project::{Language, Project};
use aylis_tools::process::Control;

const APPS: [(&str, &str); 4] = [("Calculadora", "calculadora"), ("Paint", "paint"), ("Player", "player"), ("IBGE", "ibge")];

fn root() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).canonicalize().map(|p| PathBuf::from(p.display().to_string().trim_start_matches(r"\\?\"))).unwrap()
}

/// A pasta onde o cargo compilou estes testes (o `target/tmp` fica dentro dela): o `target/`
/// do repositório ou a pasta única do `config.toml` global.
fn target_dir() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).parent().unwrap().to_path_buf()
}

/// Compila o `aylis-host` desta versão do código. Sem as variáveis de pacote que o cargo (ou o
/// `test-all`) pôs neste teste: o build script do `ring` as rastreia, e o cargo daqui relinkava
/// metade do workspace a cada rodada (`process::without_package_env`).
fn build_host() -> std::process::ExitStatus {
    let mut cargo = Command::new("cargo");
    aylis_tools::process::without_package_env(&mut cargo);
    cargo.current_dir(root()).args(["build", "-q", "-p", "aylis-host"]).status().unwrap()
}

fn project(app: &str) -> Project {
    Project::open(root().join("examples").join(app).join(format!("{app}.aylisproj"))).unwrap()
}

#[test]
fn every_app_has_all_languages_and_nothing_to_port() {
    for (app, _) in APPS {
        let project = project(app);
        assert_eq!(project.code_languages(), Language::ALL.to_vec(), "{app}: uma pasta por linguagem");
        for language in Language::ALL {
            let pending = aylis_project::sync::pending(&project, language).unwrap();
            let lines: Vec<String> = pending.iter().map(|p| p.describe()).collect();
            assert!(pending.is_empty(), "{app} em {}: {}", language.name(), lines.join("\n"));
        }
    }
}

#[test]
#[ignore]
fn the_same_script_gives_the_same_state_in_every_language() {
    // O aylis-host do teste tem de ser o desta versão do código.
    let status = build_host();
    assert!(status.success(), "não compilou o aylis-host");
    let host = target_dir().join("debug").join(aylis_tools::env::exe("aylis-host"));
    let output = std::env::temp_dir().join(format!("aylis_apps_{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    let mut failures = Vec::new();
    for (app, script) in APPS {
        let script = root().join(format!("examples/scripts/{script}.json"));
        let mut reference: Option<String> = None;
        for language in Language::ALL {
            let project = project(app).with_language(language);
            if language != Language::Rust && language != Language::Python && aylis_tools::hostlang::find(language).is_err() {
                eprintln!("{app} em {}: sem as ferramentas da linguagem, pulado", language.name());
                continue;
            }
            let file = output.join(format!("{app}-{}.json", language.folder()));
            let state = aylis_tools::run::script(&project, &script, &file, Some(host.clone()), &Control::new(), &mut |_| {});
            let name = language.name();
            match (state, &reference) {
                (Err(e), _) => failures.push(format!("{app} em {name}: {e}")),
                (Ok(e), None) => {
                    eprintln!("{app} em {name}: referência");
                    reference = Some(e);
                }
                (Ok(e), Some(r)) if &e == r => eprintln!("{app} em {name}: igual"),
                (Ok(e), Some(r)) => failures.push(format!("{app} em {name}: estado diferente\n--- referência\n{r}\n--- {name}\n{e}")),
            }
        }
    }
    let _ = std::fs::remove_dir_all(&output);
    let _ = remove_saved();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// O ProcessamentoAssincrono (só em Free Pascal): o trabalho numa TThread com o modal de progresso. O
/// Send da thread mostra o andamento, o Post fecha o modal no fim e o Cancelar roda enquanto a
/// thread trabalha.
#[test]
fn processamento_assincrono_runs_the_work_in_a_thread() {
    if aylis_tools::hostlang::find(Language::Pascal).is_err() {
        return eprintln!("ProcessamentoAssincrono: sem o Free Pascal, pulado");
    }
    let status = build_host();
    assert!(status.success(), "não compilou o aylis-host");
    let host = target_dir().join("debug").join(aylis_tools::env::exe("aylis-host"));
    let output = std::env::temp_dir().join(format!("aylis_processamento_{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    let project = project("ProcessamentoAssincrono");
    let state = |script: &str| {
        let script = root().join(format!("examples/scripts/{script}.json"));
        aylis_tools::run::script(&project, &script, &output.join("estado.json"), Some(host.clone()), &Control::new(), &mut |_| {}).unwrap()
    };
    let done = state("processamentoassincrono");
    assert!(done.contains("Mês fechado: 100 notas"), "{done}");
    let cancelled = state("processamentoassincrono-cancel");
    assert!(cancelled.contains("Cancelado na nota"), "{cancelled}");
    // O X no meio: o on_close_query recusa e cancela (o Cancelar fica desabilitado por ele).
    let closed = state("processamentoassincrono-close");
    assert!(closed.contains("Cancelado na nota") && closed.contains("false"), "{closed}");
    let _ = std::fs::remove_dir_all(&output);
}

/// O roteiro do Paint grava `script-paint.png` (na pasta de onde a linguagem roda).
fn remove_saved() -> std::io::Result<()> {
    let paint = Path::new(&root()).join("examples/Paint");
    let _ = std::fs::remove_file(paint.join("script-paint.png"));
    for language in Language::ALL {
        let _ = std::fs::remove_file(paint.join(language.folder()).join("script-paint.png"));
    }
    Ok(())
}

/// O tempo do backend em todas as linguagens (item 38, 3b): o roteiro da Calculadora com
/// `"profile"` grava os tempos dos handlers ao lado do estado (`estado.handlers.json`). Nas
/// linguagens do `aylis-host`, a tela mede cada evento do envio até o `done` do cliente. Os
/// mesmos handlers, o mesmo número de vezes, em todas.
#[test]
#[ignore]
fn the_profile_measures_the_handlers_in_every_language() {
    let status = build_host();
    assert!(status.success(), "não compilou o aylis-host");
    let host = target_dir().join("debug").join(aylis_tools::env::exe("aylis-host"));
    let output = std::env::temp_dir().join(format!("aylis_apps_profile_{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    // O roteiro da Calculadora com o rastro, sem mexer no arquivo do exemplo.
    let text = std::fs::read_to_string(root().join("examples/scripts/calculadora.json")).unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
    value["profile"] = serde_json::Value::Bool(true);
    let script = output.join("calculadora-profile.json");
    std::fs::write(&script, value.to_string()).unwrap();
    let mut reference: Option<(String, Vec<(String, u64)>)> = None;
    let mut failures = Vec::new();
    for language in Language::ALL {
        let project = project("Calculadora").with_language(language);
        if language != Language::Rust && language != Language::Python && aylis_tools::hostlang::find(language).is_err() {
            eprintln!("Calculadora em {}: sem as ferramentas da linguagem, pulado", language.name());
            continue;
        }
        let file = output.join(format!("calculadora-{}.json", language.folder()));
        if let Err(e) = aylis_tools::run::script(&project, &script, &file, Some(host.clone()), &Control::new(), &mut |_| {}) {
            failures.push(format!("{}: {e}", language.name()));
            continue;
        }
        let times: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file.with_extension("handlers.json")).unwrap_or_default()).unwrap_or_default();
        let counts: Vec<(String, u64)> = times["handlers"].as_object().map(|h| h.iter().map(|(name, t)| (name.clone(), t["count"].as_u64().unwrap_or(0))).collect()).unwrap_or_default();
        if counts.is_empty() {
            failures.push(format!("{}: nenhum handler medido ({times})", language.name()));
            continue;
        }
        match &reference {
            None => reference = Some((language.name().to_string(), counts)),
            Some((name, r)) if *r != counts => failures.push(format!("{}: handlers diferentes de {name}\n{r:?}\n{counts:?}", language.name())),
            Some(_) => eprintln!("Calculadora em {}: os mesmos handlers", language.name()),
        }
    }
    let _ = std::fs::remove_dir_all(&output);
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// "Executar com cobertura" (item 38, 4c) pelo roteiro da Calculadora: em cada linguagem com
/// ferramenta de cobertura na máquina, as linhas que rodaram vão para
/// `.aylis/line-coverage.json`, com algum fonte do app e linhas que rodaram. Java e Free Pascal
/// não têm ferramenta; Rust precisa do `llvm-tools`; C#, do `dotnet-coverage`; C++, do clang.
#[test]
#[ignore]
fn the_coverage_marks_the_lines_that_ran() {
    use aylis_tools::line_coverage;
    let _one_at_a_time = COVERAGE.lock().unwrap_or_else(|e| e.into_inner());
    let host = coverage_host();
    let output = std::env::temp_dir().join(format!("aylis_apps_coverage_{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    let script = root().join("examples/scripts/calculadora.json");
    let mut failures = Vec::new();
    for language in Language::ALL {
        if line_coverage::unsupported(language).is_some() {
            continue;
        }
        let project = project("Calculadora").with_language(language);
        let file = output.join(format!("calculadora-{}.json", language.folder()));
        match aylis_tools::run::script_with(&project, &script, &file, Some(host.clone()), true, &Control::new(), &mut |_| {}) {
            // Sem a ferramenta da linguagem nesta máquina: a mensagem diz o que falta.
            Err(e) if e.contains("precisa") || e.contains("não encontrado") || e.contains("não traz") => {
                eprintln!("Calculadora em {}: pulado ({e})", language.name());
                continue;
            }
            Err(e) => {
                failures.push(format!("{}: {e}", language.name()));
                continue;
            }
            Ok(_) => {}
        }
        let report = line_coverage::load(&line_coverage::report_path(&project));
        let (hit, total) = line_coverage::summary(&report);
        let code = project.code_dir();
        if hit == 0 || !report.keys().all(|f| line_coverage::keep(&code, f)) {
            failures.push(format!("{}: {hit} de {total} linhas, arquivos {:?}", language.name(), report.keys().collect::<Vec<_>>()));
        } else {
            eprintln!("Calculadora em {}: {hit} de {total} linhas rodaram", language.name());
        }
    }
    let _ = std::fs::remove_dir_all(&output);
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// Uma cobertura por vez: todas gravam em `examples/Calculadora/.aylis` (a pasta de trabalho
/// `coverage` e o `line-coverage.json`), e os testes de um arquivo rodam em paralelo.
static COVERAGE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// O `aylis-host` desta versão do código, compilado uma vez para os testes de cobertura.
fn coverage_host() -> PathBuf {
    static BUILT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    assert!(*BUILT.get_or_init(|| build_host().success()), "não compilou o aylis-host");
    target_dir().join("debug").join(aylis_tools::env::exe("aylis-host"))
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

/// "Executar com cobertura" de uma linguagem (decidido em 08/12, ponta 4): o roteiro da
/// Calculadora com cobertura, e a linha do handler que os botões clicados chamam
/// (`tecla_click`, do `source`) rodou. Devolve o estado final do roteiro; `None` quando a
/// ferramenta da linguagem não está na máquina (pulado, com aviso).
fn coverage_of_the_clicked_handler(language: Language, source: &str, definition: &str, body: &str) -> Option<String> {
    use aylis_tools::line_coverage;
    let _one_at_a_time = COVERAGE.lock().unwrap_or_else(|e| e.into_inner());
    let host = coverage_host();
    let project = project("Calculadora").with_language(language);
    let output = std::env::temp_dir().join(format!("aylis_coverage_{}_{}", language.folder(), std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    let script = root().join("examples/scripts/calculadora.json");
    let name = language.name();
    let state = match aylis_tools::run::script_with(&project, &script, &output.join("estado.json"), Some(host), true, &Control::new(), &mut |_| {}) {
        // Sem a ferramenta de cobertura da linguagem: a mensagem diz o que falta.
        Err(e) if e.contains("precisa") || e.contains("não encontrado") || e.contains("não traz") => {
            eprintln!("Calculadora em {name} com cobertura: pulado ({e})");
            let _ = std::fs::remove_dir_all(&output);
            return None;
        }
        Err(e) => panic!("Calculadora em {name} com cobertura: {e}"),
        Ok(state) => state,
    };
    let _ = std::fs::remove_dir_all(&output);
    let report = line_coverage::load(&line_coverage::report_path(&project));
    let file = project.code_dir().join(source);
    let line = handler_line(&file, definition, body);
    // O nome do arquivo sem caixa: o executor do Python grava o caminho em minúsculas no Windows.
    let wanted = file.file_name().unwrap().to_string_lossy().to_lowercase();
    let Some((_, lines)) = report.iter().find(|(f, _)| f.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase() == wanted)) else {
        panic!("{name}: {source} fora da cobertura (arquivos: {:?})", report.keys().collect::<Vec<_>>());
    };
    let hit: Vec<String> = lines.iter().filter(|(_, n)| **n > 0).map(|(l, _)| l.to_string()).collect();
    assert!(lines.get(&line).is_some_and(|n| *n > 0), "{name}: a linha {line} de {source} ({body}) não rodou; rodaram: {}", hit.join(", "));
    eprintln!("Calculadora em {name} com cobertura: a linha {line} de {source} rodou {} vezes", lines[&line]);
    Some(state)
}

#[test]
fn the_coverage_in_python_marks_the_clicked_handler() {
    if aylis_tools::env::python().is_none() {
        return eprintln!("Calculadora em Python com cobertura: sem o Python, pulado");
    }
    coverage_of_the_clicked_handler(Language::Python, "src/forms/calculadora.py", "def tecla_click", "apertar(aylis");
}

#[test]
fn the_coverage_in_typescript_marks_the_clicked_handler() {
    // O Node: só ele grava a cobertura de um programa (o Bun não).
    if aylis_tools::hostlang::node().is_err() {
        return eprintln!("Calculadora em TypeScript com cobertura: sem o Node, pulado");
    }
    coverage_of_the_clicked_handler(Language::TypeScript, "src/forms/calculadora.ts", "function tecla_click", "apertar(aylis");
}

/// No C#, o app roda debaixo do `dotnet-coverage collect`, e o `aylis-host` conversa com ele
/// pelo stdio: o estado do roteiro com cobertura tem de ser o mesmo de sem cobertura (o coletor
/// repassa a entrada e a saída do app).
#[test]
fn the_coverage_in_csharp_marks_the_clicked_handler_and_the_app_answers_over_stdio() {
    if aylis_tools::hostlang::find(Language::CSharp).is_err() {
        return eprintln!("Calculadora em C# com cobertura: sem o .NET, pulado");
    }
    let Some(with_coverage) = coverage_of_the_clicked_handler(Language::CSharp, "src/forms/FrmCalculadora.cs", "void tecla_click", "Apertar(aylis") else { return };
    let _one_at_a_time = COVERAGE.lock().unwrap_or_else(|e| e.into_inner());
    let project = project("Calculadora").with_language(Language::CSharp);
    let output = std::env::temp_dir().join(format!("aylis_coverage_csharp_plain_{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    let script = root().join("examples/scripts/calculadora.json");
    let plain = aylis_tools::run::script(&project, &script, &output.join("estado.json"), Some(coverage_host()), &Control::new(), &mut |_| {});
    let _ = std::fs::remove_dir_all(&output);
    let plain = plain.unwrap_or_else(|e| panic!("C# sem cobertura: {e}"));
    assert!(!with_coverage.trim().is_empty(), "o roteiro com cobertura não gravou o estado");
    assert_eq!(with_coverage, plain, "com o dotnet-coverage no meio, o app respondeu diferente pelo stdio");
}
