//! "Executar com cobertura" (item 38, 4c): roda o app do projeto com a cobertura do Rust e grava
//! as linhas que rodaram em `.aylis/line-coverage.json`, que a IDE mostra na margem do editor.
//! Vale para uma sessão de uso manual (executar, clicar no app, fechar) e para os roteiros de
//! teste (`aylis-tool script --coverage`).
//!
//! ```text
//! aylis-tool run Vendas/Vendas.aylisproj --coverage
//! aylis-tool script Vendas/Vendas.aylisproj roteiro.json --coverage
//! ```
//!
//! É o `-C instrument-coverage` do `rustc`, com o `llvm-profdata` e o `llvm-cov` do componente
//! `llvm-tools` (o do rustup; o pacote `rust` do Aylis ainda não traz). Compila numa pasta à parte
//! (`<target>/aylis-coverage`), para não refazer a compilação de sempre (a limpeza tira dela o
//! que nenhum projeto usou em 7 dias: [`crate::cleanup::COVERAGE_DAYS`]).
//!
//! O programa grava a cobertura ao terminar. O Parar vale como fechar a janela do app: no Windows, a
//! janela recebe o pedido de fechar; no Linux e no macOS, as contagens vão direto para o arquivo (o
//! modo contínuo do LLVM, que não existe no Windows), e o que rodou até ali já está nele.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use aylis_project::Project;
use serde_json::{Value, json};

use crate::Target;
use crate::env::exe;
use crate::process::{Control, Event, LineKind, Sink, run_tool};
use crate::run::Options;

/// As linhas de cada arquivo: a linha (a partir de 1) e quantas vezes rodou (0: tem código e
/// não rodou).
pub type Report = BTreeMap<PathBuf, BTreeMap<u32, u64>>;

/// O arquivo da última cobertura, em `.aylis/` do projeto.
pub const FILE: &str = "line-coverage.json";

/// Onde a cobertura do projeto fica gravada.
pub fn report_path(project: &Project) -> PathBuf {
    project.dir().join(".aylis").join(FILE)
}

/// A pasta de trabalho (os dados brutos de cada ferramenta), refeita a cada execução.
fn work_dir(project: &Project) -> PathBuf {
    project.dir().join(".aylis").join("coverage")
}

/// Compila e executa com cobertura (o [`crate::run::run`] com `coverage`), grava o relatório
/// e devolve a mensagem final do programa.
pub fn run(project: &Project, options: &Options, control: &Control, sink: Sink) -> Result<String, String> {
    if options.target != Target::Desktop {
        return Err(format!("a cobertura por linha roda só no desktop (não em {})", options.target.name()));
    }
    let work = work_dir(project);
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    let _ = std::fs::remove_file(report_path(project));
    // O programa pode terminar com erro (ou pelo Parar): o que ele gravou ainda vale.
    let (ran, report) = rust(project, options, &work, control, sink)?;
    let report = only_app(&project.code_dir(), report);
    if report.is_empty() {
        sink(Event::Line("O app não gravou a cobertura: ele foi encerrado sem fechar (feche-o pela janela)".into(), LineKind::Tool));
    } else {
        save(project, &report)?;
        let (hit, total) = summary(&report);
        let percent = if total == 0 { 100.0 } else { hit as f64 * 100.0 / total as f64 };
        sink(Event::Line(format!("Cobertura: {hit} de {total} linhas rodaram ({percent:.0}%), em {} arquivo(s)", report.len()), LineKind::Tool));
    }
    ran
}

/// Os arquivos de contagem do programa e a instrumentação: o `%c` é o modo contínuo.
#[cfg(windows)]
const RAW_FILE: &str = "%p-%m.profraw";
#[cfg(not(windows))]
const RAW_FILE: &str = "%c%p.profraw";
#[cfg(not(target_os = "linux"))]
const FLAGS: &str = "-C instrument-coverage";
/// No Linux, o modo contínuo pede as contagens num endereço que o LLVM possa mudar.
#[cfg(target_os = "linux")]
const FLAGS: &str = "-C instrument-coverage -C llvm-args=-runtime-counter-relocation";

/// O que a execução devolve: o fim do programa e as linhas.
type Ran = (Result<String, String>, Report);

fn rust(project: &Project, options: &Options, work: &Path, control: &Control, sink: Sink) -> Result<Ran, String> {
    let (profdata, cov) = llvm_tools(None).ok_or(
        "a cobertura do Rust precisa do llvm-profdata e do llvm-cov (rustup component add llvm-tools); o pacote rust do Aylis ainda não traz",
    )?;
    let dev = crate::run::prepare_dev(project, sink);
    let bin = project.bin_name();
    let mut args = vec!["build", "--bin", bin.as_str()];
    if options.release {
        args.push("--release");
    }
    if dev {
        args.extend(["--features", "dev"]);
    }
    // Pasta à parte: o `RUSTFLAGS` diferente refaria a compilação de sempre a cada troca.
    let target = crate::cleanup::coverage_dir(&crate::shared_target_dir());
    // Os scripts de build também gravam (são instrumentados): fora da pasta do código.
    let build_raw = work.join("build").join("%p-%m.profraw");
    let flags = Path::new(FLAGS);
    sink(Event::Step(format!("Compilando {} com cobertura…", project.name)));
    let built = crate::process::cargo("cargo", &args, &project.code_dir(), &[("CARGO_TARGET_DIR", target.as_path()), ("RUSTFLAGS", flags), ("LLVM_PROFILE_FILE", build_raw.as_path())], control, sink)?;
    let program = built
        .artifacts
        .iter()
        .filter(|a| a.kinds.iter().any(|k| k == "bin"))
        .find_map(|a| a.executable.clone())
        .ok_or_else(|| "o cargo não informou o executável".to_string())?;
    let raw = work.join("run");
    let mut command = Command::new(&program);
    command.current_dir(project.dir()).env("RUST_BACKTRACE", "1").env("LLVM_PROFILE_FILE", raw.join(RAW_FILE)).args(crate::run::dev_port_args(options));
    crate::run::frame_env(&mut command, options);
    let input = crate::run::start_line(None, options);
    sink(Event::Step(format!("Executando {} com cobertura (feche o app para ver as linhas)…", project.name)));
    control.set_gentle(true);
    let ran = crate::run::watch_with(&mut command, input.as_deref(), control, sink);
    control.set_gentle(false);
    // Outro controle: o do programa está interrompido depois do Parar, e o relatório sai assim mesmo.
    let report = llvm_report(&profdata, &cov, &raw, &program, work, &Control::new(), sink)?;
    Ok((ran, report))
}

/// Junta os `.profraw` de `raw` e exporta as linhas (lcov) do executável.
fn llvm_report(profdata: &Path, cov: &Path, raw: &Path, program: &Path, work: &Path, control: &Control, sink: Sink) -> Result<Report, String> {
    let raws = files_with(raw, "profraw");
    if raws.is_empty() {
        return Ok(Report::new());
    }
    let merged = work.join("app.profdata");
    run_tool(Command::new(profdata).arg("merge").arg("-sparse").args(&raws).arg("-o").arg(&merged), control, sink, LineKind::Tool)?;
    let mut command = Command::new(cov);
    command.arg("export").arg("-format=lcov").arg(format!("-instr-profile={}", merged.display())).arg(program);
    let out = crate::env::output_within(crate::process::quiet(&mut command), Duration::from_secs(300)).map_err(|e| format!("llvm-cov: {e}"))?;
    if !out.status.success() {
        return Err(format!("llvm-cov: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(parse_lcov(&String::from_utf8_lossy(&out.stdout)))
}

/// O `llvm-profdata` e o `llvm-cov`: ao lado de `near` (o clang++), no `llvm-tools` do Rust
/// (`<sysroot>/lib/rustlib/<host>/bin`) ou no PATH.
pub fn llvm_tools(near: Option<&Path>) -> Option<(PathBuf, PathBuf)> {
    let pair = |dir: &Path| {
        let (a, b) = (dir.join(exe("llvm-profdata")), dir.join(exe("llvm-cov")));
        (a.is_file() && b.is_file()).then_some((a, b))
    };
    if let Some(found) = near.and_then(Path::parent).and_then(pair) {
        return Some(found);
    }
    if near.is_none() {
        let rustc = |args: &[&str]| -> Option<String> {
            let out = crate::env::output_within(crate::process::quiet(Command::new("rustc").args(args)), crate::env::PROCESS_LIMIT).ok()?;
            out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
        };
        let sysroot = rustc(&["--print", "sysroot"]).map(|s| PathBuf::from(s.trim()));
        let host = rustc(&["-vV"]).and_then(|v| v.lines().find_map(|l| l.strip_prefix("host:").map(|h| h.trim().to_string())));
        if let (Some(sysroot), Some(host)) = (sysroot, host) {
            if let Some(found) = pair(&sysroot.join("lib").join("rustlib").join(host).join("bin")) {
                return Some(found);
            }
        }
    }
    Some((crate::which("llvm-profdata")?, crate::which("llvm-cov")?))
}

/// Os arquivos de `dir` com a extensão (vazia: todos), sem descer nas subpastas.
fn files_with(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_file() && (ext.is_empty() || p.extension().is_some_and(|x| x == ext))).collect();
    out.sort();
    out
}

// ---------------------------------------------------------------------------
// Os formatos de cada ferramenta

/// O `lcov` (`SF:` o arquivo, `DA:linha,vezes`), do `llvm-cov export -format=lcov`.
pub fn parse_lcov(text: &str) -> Report {
    let mut out = Report::new();
    let mut file: Option<PathBuf> = None;
    for line in text.lines().map(str::trim) {
        if let Some(path) = line.strip_prefix("SF:") {
            file = Some(PathBuf::from(path));
        } else if line == "end_of_record" {
            file = None;
        } else if let (Some(da), Some(file)) = (line.strip_prefix("DA:"), &file) {
            let mut parts = da.split(',');
            let number = parts.next().and_then(|n| n.trim().parse::<u32>().ok());
            let count = parts.next().and_then(|c| c.trim().parse::<f64>().ok());
            if let (Some(number), Some(count)) = (number, count) {
                note(&mut out, file, number, count.max(0.0) as u64);
            }
        }
    }
    out
}

/// Guarda a linha (fica o maior número de vezes: o mesmo trecho visto por mais de uma fonte).
fn note(out: &mut Report, file: &Path, number: u32, count: u64) {
    if number == 0 {
        return;
    }
    let entry = out.entry(file.to_path_buf()).or_default().entry(number).or_insert(0);
    *entry = (*entry).max(count);
}

/// Junta duas coberturas (a maior contagem de cada linha).
pub fn merge(into: &mut Report, from: Report) {
    for (file, lines) in from {
        for (number, count) in lines {
            note(into, &file, number, count);
        }
    }
}

/// O caminho para comparar: `/`, sem o `\\?\` e, no Windows, sem diferença de maiúsculas.
fn compare_key(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let text = text.trim_start_matches("//?/").trim_end_matches('/').to_string();
    if cfg!(windows) { text.to_lowercase() } else { text }
}

/// O arquivo é código do app: debaixo da pasta do código, fora do `generated/` (a IDE refaz),
/// e das pastas de compilação.
pub fn keep(code_dir: &Path, file: &Path) -> bool {
    let (dir, file) = (compare_key(code_dir), compare_key(file));
    let Some(relative) = file.strip_prefix(&format!("{dir}/")) else { return false };
    !relative.split('/').any(|part| matches!(part, "generated" | "target"))
}

/// Só os arquivos do app (os relativos valem a partir da pasta do código).
pub fn only_app(code_dir: &Path, report: Report) -> Report {
    let mut out = Report::new();
    for (file, lines) in report {
        let file = if file.is_absolute() { file } else { code_dir.join(file) };
        if keep(code_dir, &file) {
            for (number, count) in lines {
                note(&mut out, &file, number, count);
            }
        }
    }
    out
}

/// Quantas linhas rodaram e quantas têm código.
pub fn summary(report: &Report) -> (usize, usize) {
    let total = report.values().map(BTreeMap::len).sum();
    let hit = report.values().flat_map(|l| l.values()).filter(|&&c| c > 0).count();
    (hit, total)
}

/// `coverage`: os handlers dos forms que nenhum uso ou teste do app disparou e, havendo, a cobertura por
/// linha do último "Executar com cobertura".
pub fn tool(project: &Project, args: &serde_json::Value) -> Result<serde_json::Value, String> {
    if args.get("clear").and_then(Value::as_bool).unwrap_or(false) {
        aylis_project::coverage::clear(project)?;
    }
    let report = aylis_project::coverage::project_report(project);
    let mut out = aylis_project::coverage::report_json(project, &report);
    if report.since_ms == 0 && report.total() > 0 {
        out["note"] = serde_json::json!("nada rodou ainda: execute o app pela IDE (run_without_debug) e use-o, ou comande pelo app_command; cada handler que disparar sai da lista");
    }
    // A cobertura por linha do último "Executar com cobertura" (item 38, 4c), se houver.
    let lines = load(&report_path(project));
    if !lines.is_empty() {
        out["lines"] = report_json(&project.code_dir(), &lines);
    }
    Ok(out)
}

/// A cobertura por linha, por arquivo (relativo à pasta do código): quantas rodaram, quantas
/// têm código e os trechos que não rodaram (`12-15, 20`).
pub fn report_json(code_dir: &std::path::Path, report: &Report) -> serde_json::Value {
    let (hit, total) = summary(report);
    let files: Vec<serde_json::Value> = report
        .iter()
        .map(|(file, lines)| {
            let shown = file.strip_prefix(code_dir).map(|p| p.display().to_string().replace('\\', "/")).unwrap_or_else(|_| file.display().to_string());
            let covered = lines.values().filter(|&&c| c > 0).count();
            serde_json::json!({ "file": shown, "hit": covered, "lines": lines.len(), "missed": missed_ranges(lines) })
        })
        .collect();
    serde_json::json!({ "hit": hit, "lines": total, "files": files })
}

/// As linhas que não rodaram, em trechos (`12-15, 20`), para o resumo de quem não vê a tela.
pub fn missed_ranges(lines: &BTreeMap<u32, u64>) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut run: Option<(u32, u32)> = None;
    for (&number, &count) in lines {
        if count > 0 {
            continue;
        }
        run = match run {
            Some((a, b)) if number == b + 1 => Some((a, number)),
            Some((a, b)) => {
                parts.push(if a == b { a.to_string() } else { format!("{a}-{b}") });
                Some((number, number))
            }
            None => Some((number, number)),
        };
    }
    if let Some((a, b)) = run {
        parts.push(if a == b { a.to_string() } else { format!("{a}-{b}") });
    }
    parts.join(", ")
}

/// Grava a cobertura do projeto (`.aylis/line-coverage.json`).
pub fn save(project: &Project, report: &Report) -> Result<(), String> {
    let path = report_path(project);
    let files: serde_json::Map<String, Value> =
        report.iter().map(|(file, lines)| (file.display().to_string(), Value::Array(lines.iter().map(|(n, c)| json!([n, c])).collect()))).collect();
    let value = json!({ "aylis": 1, "files": files });
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(&path, serde_json::to_string(&value).unwrap_or_default()).map_err(|e| format!("{}: {e}", path.display()))
}

/// Lê a cobertura gravada (vazia se não há).
pub fn load(path: &Path) -> Report {
    let Some(value) = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return Report::new() };
    let mut out = Report::new();
    for (file, lines) in value["files"].as_object().into_iter().flatten() {
        let file = PathBuf::from(file);
        for pair in lines.as_array().into_iter().flatten() {
            if let (Some(number), Some(count)) = (pair[0].as_u64(), pair[1].as_u64()) {
                note(&mut out, &file, number as u32, count);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lcov_keeps_the_lines_of_each_file() {
        let text = "SF:/app/src/lib.rs\nDA:3,2\nDA:4,0\nDA:3,1\nend_of_record\nSF:/app/src/main.rs\nDA:1,1\nend_of_record\n";
        let r = parse_lcov(text);
        assert_eq!(r[Path::new("/app/src/lib.rs")], BTreeMap::from([(3, 2), (4, 0)]));
        assert_eq!(summary(&r), (2, 3));
    }

    #[test]
    fn only_the_app_code_counts() {
        let code = Path::new("/p/rust");
        assert!(keep(code, Path::new("/p/rust/src/forms/calc.rs")));
        assert!(!keep(code, Path::new("/p/rust/target/debug/build/x/out/a.rs")), "o que o cargo gera");
        assert!(!keep(code, Path::new("/p/rust/generated/forms.rs")), "o que a IDE gera");
        assert!(!keep(code, Path::new("/p/outra/x.rs")));
        let relative = only_app(code, Report::from([(PathBuf::from("src/main.rs"), BTreeMap::from([(1, 1)]))]));
        assert!(relative.contains_key(&code.join("src/main.rs")));
    }

    #[test]
    fn the_missed_lines_in_ranges() {
        let lines = BTreeMap::from([(1, 1), (2, 0), (3, 0), (4, 0), (6, 0), (7, 2), (9, 0)]);
        assert_eq!(missed_ranges(&lines), "2-4, 6, 9");
    }

}
