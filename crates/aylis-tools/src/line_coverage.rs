//! "Executar com cobertura" (item 38, 4c): roda o app do projeto pela ferramenta de cobertura
//! da linguagem e grava as linhas que rodaram em `.aylis/line-coverage.json`, que a IDE mostra
//! na margem do editor. Vale para uma sessão de uso manual (executar, clicar no app, fechar) e
//! para os roteiros de teste (`aylis-tool script --coverage`).
//!
//! ```text
//! aylis-tool run Vendas/Vendas.aylisproj --coverage
//! aylis-tool script Vendas/Vendas.aylisproj roteiro.json --coverage
//! ```
//!
//! Só o que a linguagem já traz, sem baixar nada:
//!
//! - **Rust:** `-C instrument-coverage` do `rustc`, com o `llvm-profdata` e o `llvm-cov` do
//!   componente `llvm-tools` (o do rustup; o pacote `rust` do Aylis ainda não traz). Compila
//!   numa pasta à parte (`<target>/aylis-coverage`), para não refazer a compilação de sempre
//!   (a limpeza tira dela o que nenhum projeto usou em 7 dias: [`crate::cleanup::COVERAGE_DAYS`]);
//! - **Python:** um executor com a biblioteca padrão (`sys.monitoring` do 3.12, ou
//!   `sys.settrace`), sem o `coverage.py`;
//! - **TypeScript:** o `NODE_V8_COVERAGE` do Node (o Bun não tem cobertura fora do `bun test`);
//! - **Go:** o `go build -cover` e o `go tool covdata` (Go 1.20+);
//! - **C#:** o `dotnet-coverage`, quando instalado (o SDK do .NET não traz coletor para um app);
//! - **C++:** o clang (`-fprofile-instr-generate`) com o `llvm-profdata` e o `llvm-cov` ao lado
//!   dele; o Visual C++ e o g++ não;
//! - **Java e Free Pascal:** sem ferramenta (o JaCoCo é um download à parte; o Free Pascal não
//!   tem cobertura por linha).
//!
//! A cobertura é gravada quando o programa termina sozinho (fechar a janela do app): o Parar
//! encerra o processo antes de ele gravar.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use aylis_project::{Language, Project};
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

/// Os clientes do protocolo copiados para o projeto: não são código do app.
const CLIENT_FILES: [&str; 7] = ["aylis_client.py", "aylis.ts", "aylis.go", "Aylis.cs", "aylis.hpp", "aylis.pas", "Aylis.java"];

/// Onde a cobertura do projeto fica gravada.
pub fn report_path(project: &Project) -> PathBuf {
    project.dir().join(".aylis").join(FILE)
}

/// A pasta de trabalho (os dados brutos de cada ferramenta), refeita a cada execução.
fn work_dir(project: &Project) -> PathBuf {
    project.dir().join(".aylis").join("coverage")
}

/// O que cada linguagem usa, ou por que não há (o "Executar com cobertura" avisa antes de
/// compilar).
pub fn unsupported(language: Language) -> Option<&'static str> {
    match language {
        Language::Java => Some("a cobertura em Java precisa do JaCoCo, que o JDK não traz (o Aylis ainda não tem pacote dele)"),
        Language::Pascal => Some("o Free Pascal não tem ferramenta de cobertura por linha"),
        _ => None,
    }
}

/// Compila e executa com cobertura (o [`crate::run::run`] com `coverage`), grava o relatório
/// e devolve a mensagem final do programa.
pub fn run(project: &Project, options: &Options, control: &Control, sink: Sink) -> Result<String, String> {
    if options.target != Target::Desktop {
        return Err(format!("a cobertura por linha roda só no desktop (não em {})", options.target.name()));
    }
    if let Some(why) = unsupported(project.language) {
        return Err(why.to_string());
    }
    let work = work_dir(project);
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    let _ = std::fs::remove_file(report_path(project));
    // O programa pode terminar com erro (ou pelo Parar): o que ele gravou ainda vale.
    let (ran, report) = match project.language {
        Language::Rust => rust(project, options, &work, control, sink)?,
        Language::Python => python(project, options, &work, control, sink)?,
        Language::TypeScript => typescript(project, options, &work, control, sink)?,
        Language::Go => go(project, options, &work, control, sink)?,
        Language::CSharp => csharp(project, options, &work, control, sink)?,
        Language::Cpp => cpp(project, options, &work, control, sink)?,
        Language::Java | Language::Pascal => unreachable!("recusadas acima"),
    };
    let report = only_app(&project.code_dir(), report);
    if report.is_empty() {
        sink(Event::Line("O app não gravou a cobertura: feche o app pela janela (o Parar encerra sem gravar)".into(), LineKind::Tool));
    } else {
        save(project, &report)?;
        let (hit, total) = summary(&report);
        let percent = if total == 0 { 100.0 } else { hit as f64 * 100.0 / total as f64 };
        sink(Event::Line(format!("Cobertura: {hit} de {total} linhas rodaram ({percent:.0}%), em {} arquivo(s)", report.len()), LineKind::Tool));
    }
    ran
}

// ---------------------------------------------------------------------------
// As linguagens

/// O que cada linguagem devolve: o fim do programa e as linhas.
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
    let flags = Path::new("-C instrument-coverage");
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
    command.current_dir(project.dir()).env("RUST_BACKTRACE", "1").env("LLVM_PROFILE_FILE", raw.join("%p-%m.profraw")).args(crate::run::dev_port_args(options));
    crate::run::frame_env(&mut command, options);
    let input = crate::run::start_line(None, options);
    sink(Event::Step(format!("Executando {} com cobertura (feche o app para ver as linhas)…", project.name)));
    let ran = crate::run::watch_with(&mut command, input.as_deref(), control, sink);
    let report = llvm_report(&profdata, &cov, &raw, &program, work, control, sink)?;
    Ok((ran, report))
}

/// O executor do Python (só a biblioteca padrão): grava as linhas que rodaram e as que têm
/// código, dos `.py` debaixo da pasta do código (fora `generated`), quando o programa termina.
const PYTHON_RUNNER: &str = r#""""A cobertura por linha do "Executar com cobertura" do Aylis (só a biblioteca padrão)."""
import atexit
import dis
import json
import os
import runpy
import sys
import threading

out, root, script = sys.argv[1], os.path.normcase(os.path.abspath(sys.argv[2])), sys.argv[3]
sys.argv = [script] + sys.argv[4:]
hits = {}


def mine(filename):
    return os.path.normcase(os.path.abspath(filename)).startswith(root)


if hasattr(sys, "monitoring"):
    mon = sys.monitoring
    tool = mon.COVERAGE_ID
    mon.use_tool_id(tool, "aylis")

    def on_line(code, line):
        if mine(code.co_filename):
            hits.setdefault(code.co_filename, set()).add(line)
        return mon.DISABLE

    mon.register_callback(tool, mon.events.LINE, on_line)
    mon.set_events(tool, mon.events.LINE)
else:
    def tracer(frame, event, arg):
        if not mine(frame.f_code.co_filename):
            return None
        if event == "line":
            hits.setdefault(frame.f_code.co_filename, set()).add(frame.f_lineno)
        return tracer

    sys.settrace(tracer)
    threading.settrace(tracer)


def code_lines(code):
    lines = set(line for _, line in dis.findlinestarts(code) if line)
    for const in code.co_consts:
        if hasattr(const, "co_code"):
            lines |= code_lines(const)
    return lines


def save():
    ran = {}
    for name, lines in list(hits.items()):
        ran.setdefault(os.path.normcase(os.path.abspath(name)), set()).update(lines)
    files = {}
    for folder, dirs, names in os.walk(root):
        dirs[:] = [d for d in dirs if d not in ("__pycache__", "generated", ".venv", "venv")]
        for name in names:
            if not name.endswith(".py"):
                continue
            path = os.path.normcase(os.path.join(folder, name))
            try:
                with open(path, encoding="utf-8") as f:
                    files[path] = code_lines(compile(f.read(), path, "exec"))
            except Exception:
                files[path] = set()
    result = {}
    for path in set(files) | set(ran):
        hit = ran.get(path, set())
        result[path] = {"lines": sorted(files.get(path, set()) | hit), "hit": sorted(hit)}
    with open(out, "w", encoding="utf-8") as f:
        json.dump({"files": result}, f)


atexit.register(save)
sys.path[0] = os.path.dirname(os.path.abspath(script))
runpy.run_path(script, run_name="__main__")
"#;

fn python(project: &Project, options: &Options, work: &Path, control: &Control, sink: Sink) -> Result<Ran, String> {
    let (python, _) = crate::env::python().ok_or("Python não encontrado (Ferramentas → Verificar ambiente)")?;
    let runner = work.join("aylis_coverage.py");
    std::fs::write(&runner, PYTHON_RUNNER).map_err(|e| format!("{}: {e}", runner.display()))?;
    let out = work.join("python.json");
    let code = project.code_dir();
    let backend = vec![python, "-u".into(), runner.display().to_string(), out.display().to_string(), code.display().to_string(), "src/main.py".into()];
    sink(Event::Step(format!("Executando {} (Python) com cobertura (feche o app para ver as linhas)…", project.name)));
    let ran = host_run(project, options, &backend, &[], control, sink);
    let report = std::fs::read_to_string(&out).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).map(|v| parse_python(&v)).unwrap_or_default();
    Ok((ran, report))
}

fn typescript(project: &Project, options: &Options, work: &Path, control: &Control, sink: Sink) -> Result<Ran, String> {
    // O Node, mesmo com o Bun instalado: só ele grava a cobertura de um programa.
    let (node, _) = crate::hostlang::node()?;
    let data = work.join("v8");
    std::fs::create_dir_all(&data).map_err(|e| e.to_string())?;
    let backend = vec![node.display().to_string(), "--experimental-strip-types".into(), "--no-warnings".into(), "src/main.ts".into()];
    sink(Event::Step(format!("Executando {} (TypeScript) com cobertura (feche o app para ver as linhas)…", project.name)));
    let ran = host_run(project, options, &backend, &[("NODE_V8_COVERAGE", data.clone())], control, sink);
    let code = project.code_dir();
    let mut report = Report::new();
    for file in files_with(&data, "json") {
        let Some(value) = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
        merge(&mut report, parse_v8(&value, &|p: &Path| keep(&code, p), &|p: &Path| std::fs::read_to_string(p).ok()));
    }
    Ok((ran, report))
}

fn go(project: &Project, options: &Options, work: &Path, control: &Control, sink: Sink) -> Result<Ran, String> {
    let tc = crate::hostlang::find(Language::Go)?;
    let code = project.code_dir();
    let out = project.dir().join(".aylis").join(crate::run::backend_build_dir()).join("go-coverage");
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let program = out.join(exe("app"));
    sink(Event::Step(format!("Compilando {} (Go) com cobertura…", project.name)));
    run_tool(Command::new(&tc.program).current_dir(&code).args(["build", "-cover", "-coverpkg=./...", "-o"]).arg(&program).arg("."), control, sink, LineKind::Tool)?;
    let data = work.join("go");
    std::fs::create_dir_all(&data).map_err(|e| e.to_string())?;
    sink(Event::Step(format!("Executando {} (Go) com cobertura (feche o app para ver as linhas)…", project.name)));
    let ran = host_run(project, options, &[program.display().to_string()], &[("GOCOVERDIR", data.clone())], control, sink);
    if files_with(&data, "").is_empty() {
        return Ok((ran, Report::new()));
    }
    let profile = work.join("go.txt");
    run_tool(
        Command::new(&tc.program).current_dir(&code).args(["tool", "covdata", "textfmt"]).arg(format!("-i={}", data.display())).arg(format!("-o={}", profile.display())),
        control,
        sink,
        LineKind::Tool,
    )?;
    let module = std::fs::read_to_string(code.join("go.mod")).ok().and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("module ").map(|m| m.trim().trim_matches('"').to_string()))).unwrap_or_default();
    let text = std::fs::read_to_string(&profile).unwrap_or_default();
    Ok((ran, parse_go_profile(&text, &module, &code)))
}

fn csharp(project: &Project, options: &Options, work: &Path, control: &Control, sink: Sink) -> Result<Ran, String> {
    let collector = dotnet_coverage().ok_or("a cobertura em C# usa o dotnet-coverage, que o SDK do .NET não traz (dotnet tool install -g dotnet-coverage)")?;
    let tc = crate::hostlang::find(Language::CSharp)?;
    let out = project.dir().join(".aylis").join(crate::run::backend_build_dir()).join(project.language.folder());
    let app = crate::hostlang::build(project, &tc, &out, false, control, sink)?;
    let file = work.join("csharp.cobertura.xml");
    let mut backend = vec![collector.display().to_string(), "collect".into(), "-f".into(), "cobertura".into(), "-o".into(), file.display().to_string()];
    backend.extend(app);
    sink(Event::Step(format!("Executando {} (C#) com cobertura (feche o app para ver as linhas)…", project.name)));
    let ran = host_run(project, options, &backend, &[], control, sink);
    let report = std::fs::read_to_string(&file).map(|t| parse_cobertura(&t, &project.code_dir())).unwrap_or_default();
    Ok((ran, report))
}

fn cpp(project: &Project, options: &Options, work: &Path, control: &Control, sink: Sink) -> Result<Ran, String> {
    let tc = crate::hostlang::find(Language::Cpp)?;
    let clang = tc.program.file_stem().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with("clang"));
    if !clang {
        return Err(format!("a cobertura em C++ precisa do clang++ (com o llvm-profdata e o llvm-cov); o compilador achado é {}", tc.describe));
    }
    let (profdata, cov) = llvm_tools(Some(&tc.program)).ok_or("a cobertura em C++ precisa do llvm-profdata e do llvm-cov ao lado do clang++")?;
    let code = project.code_dir();
    let out = project.dir().join(".aylis").join(crate::run::backend_build_dir()).join("cpp-coverage");
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let program = out.join(exe("app"));
    let mut sources = vec![code.join("src/main.cpp")];
    crate::hostlang::files(&code.join("src/forms"), "cpp", &mut sources);
    sink(Event::Step(format!("Compilando {} (C++) com cobertura…", project.name)));
    run_tool(
        Command::new(&tc.program).current_dir(&code).args(["-std=c++17", "-g", "-O0", "-fprofile-instr-generate", "-fcoverage-mapping"]).args(&sources).arg("-o").arg(&program),
        control,
        sink,
        LineKind::Tool,
    )?;
    let raw = work.join("run");
    sink(Event::Step(format!("Executando {} (C++) com cobertura (feche o app para ver as linhas)…", project.name)));
    let ran = host_run(project, options, &[program.display().to_string()], &[("LLVM_PROFILE_FILE", raw.join("%p-%m.profraw"))], control, sink);
    let report = llvm_report(&profdata, &cov, &raw, &program, work, control, sink)?;
    Ok((ran, report))
}

/// Executa o backend pelo `aylis-host`, como o Executar de sempre (o canal da IDE, o roteiro de
/// teste, o aparelho do designer), com as variáveis da ferramenta de cobertura.
fn host_run(project: &Project, options: &Options, backend: &[String], envs: &[(&str, PathBuf)], control: &Control, sink: Sink) -> Result<String, String> {
    let host = options.aylis_host.clone().filter(|h| h.is_file()).ok_or("aylis-host não encontrado ao lado da IDE (cargo build -p aylis-host)")?;
    let mut command = Command::new(host);
    let line = crate::run::start_line(crate::run::dev_target(project, sink), options);
    if line.is_some() {
        command.arg("--dev");
    }
    command.args(crate::run::dev_port_args(options)).arg("--project").arg(&project.path).arg("--").args(backend).current_dir(project.code_dir());
    for (key, value) in envs {
        command.env(key, value);
    }
    crate::run::frame_env(&mut command, options);
    crate::run::watch_with(&mut command, line.as_deref(), control, sink)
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
    Some((crate::hostlang::which("llvm-profdata")?, crate::hostlang::which("llvm-cov")?))
}

/// O `dotnet-coverage`: o das Opções, o do PATH ou o das ferramentas globais do .NET.
fn dotnet_coverage() -> Option<PathBuf> {
    crate::settings::tool("dotnet-coverage").or_else(|| crate::hostlang::which("dotnet-coverage")).or_else(|| {
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
        Some(PathBuf::from(home).join(".dotnet").join("tools").join(exe("dotnet-coverage"))).filter(|p| p.is_file())
    })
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

/// O perfil do Go (`go tool covdata textfmt`): `módulo/pasta/arquivo.go:12.5,14.2 2 1` (o
/// trecho, os comandos e as vezes). O caminho do pacote vira o arquivo na pasta do código.
pub fn parse_go_profile(text: &str, module: &str, code_dir: &Path) -> Report {
    let mut out = Report::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("mode:")) {
        let mut parts = line.rsplitn(3, ' ');
        let (Some(count), Some(_statements), Some(place)) = (parts.next(), parts.next(), parts.next()) else { continue };
        let Ok(count) = count.parse::<u64>() else { continue };
        let Some((file, range)) = place.rsplit_once(':') else { continue };
        let Some((start, end)) = range.split_once(',') else { continue };
        let line_of = |pos: &str| pos.split('.').next().and_then(|l| l.parse::<u32>().ok());
        let (Some(first), Some(last)) = (line_of(start), line_of(end)) else { continue };
        let relative = if module.is_empty() { Some(file) } else { file.strip_prefix(module).map(|r| r.trim_start_matches('/')) };
        let Some(relative) = relative else { continue };
        let path = code_dir.join(relative);
        for number in first..=last.max(first) {
            note(&mut out, &path, number, count);
        }
    }
    out
}

/// O que o executor do Python grava: `{"files": {caminho: {"lines": [...], "hit": [...]}}}`.
pub fn parse_python(value: &Value) -> Report {
    let mut out = Report::new();
    let Some(files) = value["files"].as_object() else { return out };
    for (path, entry) in files {
        let path = PathBuf::from(path);
        let numbers = |key: &str| entry[key].as_array().map(|a| a.iter().filter_map(|v| v.as_u64()).map(|v| v as u32).collect::<Vec<_>>()).unwrap_or_default();
        for number in numbers("lines") {
            note(&mut out, &path, number, 0);
        }
        for number in numbers("hit") {
            note(&mut out, &path, number, 1);
        }
    }
    out
}

/// O Cobertura (XML) do `dotnet-coverage`: `<class filename="...">` com `<line number hits>`.
/// O caminho relativo vale a partir do primeiro `<source>` (ou da pasta do código).
pub fn parse_cobertura(text: &str, code_dir: &Path) -> Report {
    let mut out = Report::new();
    let source = text.split("<source>").nth(1).and_then(|s| s.split("</source>").next()).map(|s| PathBuf::from(s.trim())).unwrap_or_else(|| code_dir.to_path_buf());
    let mut file: Option<PathBuf> = None;
    for tag in text.split('<').skip(1) {
        if tag.starts_with("class ") {
            file = attribute(tag, "filename").map(|f| {
                let f = PathBuf::from(xml_unescape(&f));
                if f.is_absolute() { f } else { source.join(f) }
            });
        } else if tag.starts_with("line ") {
            let number = attribute(tag, "number").and_then(|n| n.parse::<u32>().ok());
            let hits = attribute(tag, "hits").and_then(|h| h.parse::<u64>().ok());
            if let (Some(file), Some(number), Some(hits)) = (&file, number, hits) {
                note(&mut out, file, number, hits);
            }
        }
    }
    out
}

/// O valor de `name="..."` numa marca XML.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let start = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    let len = tag[start..].find('"')?;
    Some(tag[start..start + len].to_string())
}

fn xml_unescape(text: &str) -> String {
    text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// A cobertura do V8 (`NODE_V8_COVERAGE`): por script, os trechos de cada função com as vezes
/// (`startOffset`/`endOffset` em unidades UTF-16 do fonte). Cada linha com código vale o trecho
/// mais interno que contém o primeiro caractere dela. O TypeScript sem os tipos (o Node troca
/// os tipos por espaços) tem as mesmas posições do `.ts`. Só os arquivos que `keep` aceita.
pub fn parse_v8(value: &Value, keep: &dyn Fn(&Path) -> bool, source: &dyn Fn(&Path) -> Option<String>) -> Report {
    let mut out = Report::new();
    for script in value["result"].as_array().into_iter().flatten() {
        let Some(path) = script["url"].as_str().and_then(file_url_path) else { continue };
        if !keep(&path) {
            continue;
        }
        let Some(text) = source(&path) else { continue };
        let mut ranges: Vec<(u64, u64, u64)> = Vec::new();
        for function in script["functions"].as_array().into_iter().flatten() {
            for r in function["ranges"].as_array().into_iter().flatten() {
                if let (Some(a), Some(b), Some(c)) = (r["startOffset"].as_u64(), r["endOffset"].as_u64(), r["count"].as_u64()) {
                    ranges.push((a, b, c));
                }
            }
        }
        let mut offset: u64 = 0;
        for (index, line) in text.split('\n').enumerate() {
            let start = offset;
            offset += line.encode_utf16().count() as u64 + 1;
            let trimmed = line.trim();
            if !is_code_line(trimmed) {
                continue;
            }
            let indent: u64 = line.chars().take_while(|c| c.is_whitespace()).map(|c| c.len_utf16() as u64).sum();
            let at = start + indent;
            let inner = ranges.iter().filter(|(a, b, _)| *a <= at && at < *b).min_by_key(|(a, b, _)| b - a);
            if let Some(&(_, _, count)) = inner {
                note(&mut out, &path, index as u32 + 1, count);
            }
        }
    }
    out
}

/// A linha tem código (não é vazia, comentário nem só o fecho de um bloco).
fn is_code_line(trimmed: &str) -> bool {
    !trimmed.is_empty()
        && !trimmed.starts_with("//")
        && !trimmed.starts_with("/*")
        && !trimmed.starts_with('*')
        && !trimmed.chars().all(|c| matches!(c, '}' | ')' | ']' | ';' | ','))
}

/// `file:///C:/pasta/a%20b.ts` → `C:/pasta/a b.ts` (no Windows, sem a barra antes da letra).
fn file_url_path(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    let rest = if rest.len() > 2 && rest.as_bytes()[2] == b':' { &rest[1..] } else { rest };
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Some(b) = std::str::from_utf8(&bytes[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    Some(PathBuf::from(String::from_utf8_lossy(&out).into_owned()))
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
/// das pastas de compilação e dos clientes do protocolo.
pub fn keep(code_dir: &Path, file: &Path) -> bool {
    let (dir, file) = (compare_key(code_dir), compare_key(file));
    let Some(relative) = file.strip_prefix(&format!("{dir}/")) else { return false };
    let name = relative.rsplit('/').next().unwrap_or_default();
    !relative.split('/').any(|part| matches!(part, "generated" | "target" | "node_modules" | "bin" | "obj" | "__pycache__"))
        && !CLIENT_FILES.iter().any(|c| c.eq_ignore_ascii_case(name))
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
    let value = json!({ "aylis": 1, "language": project.language.name(), "files": files });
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
    fn the_go_profile_maps_the_package_to_the_code_folder() {
        let text = "mode: set\nexemplo/app/src/forms/calc.go:10.2,12.3 2 1\nexemplo/app/src/forms/calc.go:14.1,14.9 1 0\noutro/pacote/x.go:1.1,1.2 1 1\n";
        let r = parse_go_profile(text, "exemplo/app", Path::new("/proj/go"));
        let file = Path::new("/proj/go").join("src/forms/calc.go");
        assert_eq!(r[&file], BTreeMap::from([(10, 1), (11, 1), (12, 1), (14, 0)]));
        assert_eq!(r.len(), 1, "o que não é do módulo fica de fora");
    }

    #[test]
    fn the_python_runner_output_marks_hit_and_missed() {
        let v = json!({ "files": { "/p/src/main.py": { "lines": [1, 2, 5], "hit": [1, 5] } } });
        let r = parse_python(&v);
        assert_eq!(r[Path::new("/p/src/main.py")], BTreeMap::from([(1, 1), (2, 0), (5, 1)]));
    }

    #[test]
    fn cobertura_reads_the_classes_and_the_lines() {
        let xml = r#"<coverage><sources><source>/p/csharp</source></sources><packages><package><classes>
            <class name="Frm" filename="src/Forms/Frm.cs"><lines><line number="7" hits="3"/><line number="9" hits="0"/></lines></class>
            </classes></package></packages></coverage>"#;
        let r = parse_cobertura(xml, Path::new("/outra"));
        assert_eq!(r[&Path::new("/p/csharp").join("src/Forms/Frm.cs")], BTreeMap::from([(7, 3), (9, 0)]));
    }

    #[test]
    fn v8_takes_the_innermost_range_of_each_line() {
        // Linha 1: a função (rodou 1 vez); linha 2: o `if` que não rodou; linha 3: o fecho.
        let source = "function f(a: number) {\n  if (a) { g(); }\n}\nf(0);\n";
        let len = source.encode_utf16().count() as u64;
        let block_start = source.find("{ g").unwrap() as u64;
        let block_end = source.find("}\n}").unwrap() as u64 + 1;
        let v = json!({ "result": [{ "url": "file:///C:/p/src/main.ts", "functions": [
            { "functionName": "", "ranges": [{ "startOffset": 0, "endOffset": len, "count": 1 }] },
            { "functionName": "f", "ranges": [
                { "startOffset": 0, "endOffset": block_end + 2, "count": 1 },
                { "startOffset": block_start, "endOffset": block_end, "count": 0 }
            ] }
        ] }] });
        let r = parse_v8(&v, &|_: &Path| true, &|_: &Path| Some(source.to_string()));
        let lines = &r[Path::new("C:/p/src/main.ts")];
        assert_eq!(lines.get(&1), Some(&1));
        assert_eq!(lines.get(&2), Some(&1), "o começo da linha (o `if`) rodou; o bloco de dentro não");
        assert_eq!(lines.get(&3), None, "só o fecho");
        assert_eq!(lines.get(&4), Some(&1));
    }

    #[test]
    fn only_the_app_code_counts() {
        let code = Path::new("/p/python");
        assert!(keep(code, Path::new("/p/python/src/forms/calc.py")));
        assert!(!keep(code, Path::new("/p/python/src/aylis_client.py")), "o cliente do protocolo");
        assert!(!keep(code, Path::new("/p/python/generated/forms.py")), "o que a IDE gera");
        assert!(!keep(code, Path::new("/p/outra/x.py")));
        let relative = only_app(code, Report::from([(PathBuf::from("src/main.py"), BTreeMap::from([(1, 1)]))]));
        assert!(relative.contains_key(&code.join("src/main.py")));
    }

    #[test]
    fn the_missed_lines_in_ranges() {
        let lines = BTreeMap::from([(1, 1), (2, 0), (3, 0), (4, 0), (6, 0), (7, 2), (9, 0)]);
        assert_eq!(missed_ranges(&lines), "2-4, 6, 9");
    }

    #[test]
    fn file_urls_become_paths() {
        assert_eq!(file_url_path("file:///C:/a%20b/c.ts"), Some(PathBuf::from("C:/a b/c.ts")));
        assert_eq!(file_url_path("file:///home/x/c.ts"), Some(PathBuf::from("/home/x/c.ts")));
        assert_eq!(file_url_path("node:internal/x"), None);
    }
}
