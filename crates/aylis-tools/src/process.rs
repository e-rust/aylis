//! Processos externos (cargo, adb, o programa do usuário) com a saída linha a linha,
//! cancelamento e as mensagens do compilador estruturadas.

use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::Location;

/// De onde vem uma linha.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    /// Progresso de uma ferramenta (cargo, aapt2...).
    Tool,
    /// Saída normal do programa do usuário.
    Program,
    /// Saída de erro do programa do usuário (`eprintln!`, o pânico).
    ProgramError,
}

/// Gravidade de uma mensagem do compilador.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Error,
    Warning,
    Note,
}

/// Uma mensagem do compilador com o local (a lista de erros clicável).
#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    pub level: Level,
    /// A mensagem curta (`cannot find value `x` in this scope`).
    pub message: String,
    /// Código do erro (`E0425`), se houver.
    pub code: Option<String>,
    pub location: Option<Location>,
    /// O texto completo como o compilador mostra (com o trecho do código).
    pub rendered: String,
}

/// Andamento de um trabalho.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Uma etapa começou ("Compilando...", "Instalando no aparelho...").
    Step(String),
    /// Uma linha de saída.
    Line(String, LineKind),
    Diagnostic(Diagnostic),
    /// Quantas unidades da compilação terminaram e quantas são ao todo (o contador do cargo:
    /// a barra de progresso da IDE sobe com o que compilou, não com o tempo).
    Progress { done: usize, total: usize },
}

/// Recebe o andamento (a IDE manda para a thread da interface).
pub type Sink<'a> = &'a mut dyn FnMut(Event);

/// Interrompe um trabalho: mata o processo em andamento e as etapas seguintes não começam.
#[derive(Default)]
pub struct Control {
    cancelled: AtomicBool,
    /// Interromper pede ao programa que feche, antes de encerrá-lo ([`Control::set_gentle`]).
    gentle: AtomicBool,
    child: Mutex<Option<Child>>,
}

impl Control {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Ok(mut child) = self.child.lock() {
            if let Some(c) = child.as_mut() {
                // Quem não fechar no prazo é encerrado por quem espera por ele (`run_lines`).
                if self.gentle.load(Ordering::SeqCst) && ask_to_close(c.id()) {
                    return;
                }
                let _ = c.kill();
            }
        }
    }

    /// Com `true`, interromper fecha a janela do programa como o usuário faria, e só o encerra se
    /// ele não sair em [`CLOSE_LIMIT`]: o que o programa grava ao terminar (a cobertura) não se
    /// perde. Só no Windows; nos outros sistemas, encerra na hora.
    pub(crate) fn set_gentle(&self, gentle: bool) {
        self.gentle.store(gentle, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// Erro de "interrompido" se o trabalho foi cancelado.
    pub fn check(&self) -> Result<(), String> {
        if self.is_cancelled() { Err(CANCELLED.into()) } else { Ok(()) }
    }
}

/// Quanto um programa tem para fechar sozinho depois do pedido.
const CLOSE_LIMIT: Duration = Duration::from_secs(5);

/// Pede às janelas do processo que fechem (o `WM_CLOSE`, pelo `taskkill` sem o `/F`). `false`: não
/// havia a quem pedir.
fn ask_to_close(pid: u32) -> bool {
    cfg!(windows) && quiet(Command::new("taskkill").args(["/PID", &pid.to_string()])).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// Mensagem de erro de um trabalho interrompido.
pub const CANCELLED: &str = "interrompido";

/// Sem janela de console para cada ferramenta (a IDE é um programa de janela).
pub fn quiet(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// As variáveis que o cargo põe no ambiente do programa que ele roda (`cargo run`, `cargo
/// test`, e o `test-all` imita) e que descrevem o pacote dele, não a máquina.
const PACKAGE_ENV: &[&str] = &[
    "CARGO_MANIFEST_DIR",
    "CARGO_MANIFEST_PATH",
    "CARGO_MANIFEST_LINKS",
    "CARGO_CRATE_NAME",
    "CARGO_BIN_NAME",
    "CARGO_PRIMARY_PACKAGE",
    "CARGO_TARGET_TMPDIR",
    "OUT_DIR",
];

/// Se `name` é uma variável de pacote ([`PACKAGE_ENV`] ou `CARGO_PKG_*`).
pub fn is_package_env(name: &str) -> bool {
    name.starts_with("CARGO_PKG_") || PACKAGE_ENV.contains(&name)
}

/// Tira do `command` (um cargo) as variáveis de pacote herdadas. O build script do `ring` (e
/// outros) declara `rerun-if-env-changed` para `CARGO_MANIFEST_DIR`, `CARGO_PKG_NAME`,
/// `OUT_DIR`..., e o cargo compara com o ambiente dele: um cargo aberto de dentro de um teste
/// (ou de um `aylis-tool` rodado pelo `cargo run`) via outros valores, rodava o build script de
/// novo e relinkava tudo o que depende do `ring` (o `rcgen`, o `rustls`, ...); a rodada
/// seguinte do `test-all`, sem eles, relinkava de volta (~130 alvos e ~60 s a mais, 22/11).
///
/// `AYLIS_KEEP_PACKAGE_ENV=1` deixa como era, só para medir o antes (`medicoes/`).
pub fn without_package_env(command: &mut Command) -> &mut Command {
    if std::env::var_os("AYLIS_KEEP_PACKAGE_ENV").is_some_and(|v| v == "1") {
        return command;
    }
    for (name, _) in std::env::vars_os() {
        if name.to_str().is_some_and(is_package_env) {
            command.env_remove(&name);
        }
    }
    command
}

/// A saída deste programa não passa para o que ele abre sem querer: o servidor do `adb` (e o que
/// mais ficar rodando) a segurava, e quem lia por um cano (a CI, um `| more`) esperava para sempre
/// pelo fim dela. O `Command` com a saída herdada continua valendo: ele dá uma cópia ao filho.
#[cfg(windows)]
pub fn keep_output_private() {
    unsafe extern "system" {
        fn GetStdHandle(which: u32) -> isize;
        fn SetHandleInformation(handle: isize, mask: u32, flags: u32) -> i32;
    }
    const HANDLE_FLAG_INHERIT: u32 = 1;
    // A entrada, a saída e a saída de erro.
    for which in [-10i32, -11, -12] {
        // SAFETY: as duas só recebem valores; com um identificador nulo ou inválido, devolvem erro.
        unsafe {
            let handle = GetStdHandle(which as u32);
            if handle != 0 && handle != -1 {
                SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0);
            }
        }
    }
}

#[cfg(not(windows))]
pub fn keep_output_private() {}

/// Quanto a saída pode ficar calada depois que o programa acabou, antes de deixar de esperar por ela.
const QUIET_AFTER_END: Duration = Duration::from_secs(2);

/// Roda o comando até o fim, mandando cada linha (stdout e stderr) para `on_line`.
/// Devolve o código de saída (`None` se o processo foi morto).
pub fn run_lines(command: &mut Command, control: &Control, on_line: impl FnMut(String, bool)) -> Result<Option<i32>, String> {
    run_lines_with_input(command, control, None, on_line)
}

/// Como [`run_lines`], escrevendo `input` (uma linha) no stdin do processo logo ao iniciar.
pub fn run_lines_with_input(
    command: &mut Command,
    control: &Control,
    input: Option<&str>,
    on_line: impl FnMut(String, bool),
) -> Result<Option<i32>, String> {
    run_lines_announced(command, control, input, |_| {}, on_line)
}

/// Como [`run_lines_with_input`], avisando o número do processo (`on_spawn`) assim que ele
/// sobe (o depurador da IDE se anexa a ele).
pub fn run_lines_announced(
    command: &mut Command,
    control: &Control,
    input: Option<&str>,
    on_spawn: impl FnOnce(u32),
    mut on_line: impl FnMut(String, bool),
) -> Result<Option<i32>, String> {
    control.check()?;
    let program = command.get_program().to_string_lossy().to_string();
    quiet(command).stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|e| format!("não consegui iniciar {program}: {e}"))?;
    on_spawn(child.id());
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        use std::io::Write;
        let _ = writeln!(stdin, "{text}");
    }
    let (tx, rx) = mpsc::channel::<(String, bool)>();
    let readers: Vec<(Box<dyn Read + Send>, bool)> = [
        child.stdout.take().map(|s| (Box::new(s) as Box<dyn Read + Send>, false)),
        child.stderr.take().map(|s| (Box::new(s) as Box<dyn Read + Send>, true)),
    ]
    .into_iter()
    .flatten()
    .collect();
    for (reader, is_err) in readers {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(reader);
            let mut buf = Vec::new();
            // Linha a linha, aceitando texto que não é UTF-8 (ferramentas do Windows).
            while reader.read_until(b'\n', &mut buf).is_ok_and(|n| n > 0) {
                let line = String::from_utf8_lossy(&buf).trim_end_matches(['\r', '\n']).to_string();
                buf.clear();
                if tx.send((line, is_err)).is_err() {
                    break;
                }
            }
        });
    }
    drop(tx);
    *control.child.lock().map_err(|_| "controle")? = Some(child);
    if control.is_cancelled() {
        control.cancel();
    }
    let mut asked: Option<Instant> = None;
    let mut ended: Option<Instant> = None;
    loop {
        match rx.recv_timeout(Duration::from_millis(250)) {
            Ok((line, is_err)) => {
                ended = None;
                on_line(line, is_err);
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            // O programa acabou, e algo que ele deixou rodando (o servidor do `adb`) segura a saída.
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let over = control.child.lock().map_err(|_| "controle")?.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(Some(_))));
                if over && ended.get_or_insert_with(Instant::now).elapsed() >= QUIET_AFTER_END {
                    break;
                }
            }
        }
        // Pediram para o programa fechar, e ele não fechou.
        if control.is_cancelled() && asked.get_or_insert_with(Instant::now).elapsed() >= CLOSE_LIMIT {
            if let Some(c) = control.child.lock().map_err(|_| "controle")?.as_mut() {
                let _ = c.kill();
            }
        }
    }
    let child = control.child.lock().map_err(|_| "controle")?.take();
    let status = child.map(|mut c| c.wait()).transpose().map_err(|e| e.to_string())?;
    control.check()?;
    Ok(status.and_then(|s| s.code()))
}

/// Roda uma ferramenta: cada linha vira [`Event::Line`] do tipo `kind`. Erro se o código
/// de saída não for 0.
pub fn run_tool(command: &mut Command, control: &Control, sink: Sink, kind: LineKind) -> Result<(), String> {
    let program = Path::new(command.get_program()).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    match run_lines(command, control, |line, _| sink(Event::Line(line, kind)))? {
        Some(0) => Ok(()),
        Some(code) => Err(format!("{program} terminou com erro (código {code})")),
        None => Err(format!("{program} foi interrompido")),
    }
}

/// O que o cargo produziu.
#[derive(Clone, Debug, Default)]
pub struct Artifact {
    /// `bin`, `lib`, `cdylib`...
    pub kinds: Vec<String>,
    pub name: String,
    pub executable: Option<PathBuf>,
    pub filenames: Vec<PathBuf>,
}

/// Resultado de uma compilação.
#[derive(Clone, Debug, Default)]
pub struct CargoOutput {
    pub artifacts: Vec<Artifact>,
    pub errors: usize,
    pub warnings: usize,
}

/// Roda o cargo com `--message-format=json` em `dir`: as mensagens do compilador viram
/// [`Event::Diagnostic`] (só as do projeto: as dos crates do aylis não interessam aqui), o
/// resto vira [`Event::Line`]. `args` é o subcomando e as opções (`["build", "--release"]`).
///
/// Se o disco acabar no meio da compilação, limpa o que não está em uso e continua
/// ([`crate::cleanup::make_room`]).
pub fn cargo(
    program: &str,
    args: &[&str],
    dir: &Path,
    envs: &[(&str, &Path)],
    control: &Control,
    sink: Sink,
) -> Result<CargoOutput, String> {
    // `envs` pode trocar a pasta (os testes usam uma só deles).
    let own_dir = envs.iter().find(|(k, _)| *k == "CARGO_TARGET_DIR").map(|(_, v)| v.to_path_buf());
    let main = own_dir.clone().unwrap_or_else(crate::shared_target_dir);
    // Com a pasta única ocupada por outra compilação, uma ao lado, com o Aylis já pronto.
    let lane = if own_dir.is_none() { crate::build_lanes::choose(&main, args, dir, &|| control.check().is_err()) } else { None };
    if let Some(lane) = &lane {
        let name = lane.dir.file_name().unwrap_or_default().to_string_lossy().to_string();
        sink(Event::Line(format!("outra compilação está usando a pasta de compilação: esta usa a {name}"), LineKind::Tool));
    }
    let target = lane.as_ref().map_or_else(|| main.clone(), |l| l.dir.clone());
    let mut attempt = 0;
    loop {
        attempt += 1;
        // Os erros com o disco cheio esperam: se a compilação continuar depois da limpeza, eles
        // não eram do código.
        let mut held = Vec::new();
        let mut compiled = false;
        let result = cargo_once(program, args, dir, envs, (&main, lane.as_ref()), control, &mut compiled, &mut |e| match e {
            Event::Diagnostic(d) if d.level == Level::Error && crate::cleanup::short_of_space(&target) => held.push(d),
            e => sink(e),
        });
        let again = result.is_err()
            && !compiled
            && attempt < crate::cleanup::ROOM_ATTEMPTS
            && control.check().is_ok()
            && crate::cleanup::make_room(&target, &|| control.check().is_err(), &mut |m| sink(Event::Line(format!("⚠ {m}"), LineKind::Tool)));
        if !again {
            held.into_iter().for_each(|d| sink(Event::Diagnostic(d)));
            return result;
        }
    }
}

/// Uma rodada do [`cargo`]; `compiled` diz se a compilação terminou (o que falhou depois dela
/// foi o programa ou os testes).
#[allow(clippy::too_many_arguments)]
fn cargo_once(
    program: &str,
    args: &[&str],
    dir: &Path,
    envs: &[(&str, &Path)],
    (main, lane): (&Path, Option<&crate::build_lanes::Lane>),
    control: &Control,
    compiled: &mut bool,
    sink: Sink,
) -> Result<CargoOutput, String> {
    // `main` é a pasta do projeto (vai para o `config.toml` dele e é a da limpeza); a desta
    // compilação pode ser uma ao lado.
    let main = main.to_path_buf();
    let target = lane.map_or_else(|| main.clone(), |l| l.dir.clone());
    // No máximo uma vez por hora, o que nenhum projeto usa mais sai da pasta de compilação:
    // depois da compilação, em segundo plano (abaixo). Com o disco abaixo do mínimo das Opções,
    // antes, até voltar a ele (sem espaço, a compilação nem cabe).
    let urgent = crate::cleanup::short_of_space(&main);
    if urgent {
        if let Some(r) = crate::cleanup::automatic(&main).filter(|r| r.bytes > 0 || r.low_space) {
            match crate::cleanup::low_space_notice(&main, &r) {
                Some(notice) => sink(Event::Line(format!("⚠ {notice}"), LineKind::Tool)),
                None => sink(Event::Line(format!("limpeza do target: {} unidades sem uso, {} MB", r.units, r.bytes / (1024 * 1024)), LineKind::Tool)),
            }
        }
    }
    let again = crate::sdk_change::prepare(&target, &main, dir);
    if again > 0 {
        sink(Event::Line(format!("o projeto passou para outra cópia do Aylis: {again} unidades dela compilam de novo"), LineKind::Tool));
    }
    let mut command = Command::new(program);
    without_package_env(&mut command);
    // O que vem depois do `--` (os argumentos do compilador, no `cargo rustc`) tem de ir no fim.
    let (args, last) = args.split_at(args.iter().position(|a| *a == "--").unwrap_or(args.len()));
    command.args(args).args(["--message-format=json", "--color", "never"]).current_dir(dir);
    // Dependências sem informação de depuração (os .pdb delas passam de gigabytes); o
    // código do projeto continua depurável.
    command.args(["--config", &format!("profile.dev.package.\"*\".{DEPENDENCY_DEBUG}")]);
    command.env("CARGO_TARGET_DIR", &target);
    // O contador do cargo (`Building [==> ] 59/69: ...`) mesmo sem terminal: vira
    // `Event::Progress`, e a linha não vai para as mensagens.
    command.env("CARGO_TERM_PROGRESS_WHEN", "always").env("CARGO_TERM_PROGRESS_WIDTH", "200");
    for (k, v) in envs {
        command.env(k, v);
    }
    // O runtime do Visual C++ dentro do `.exe` (`publish.windows.static_crt`): no
    // `.cargo/config.toml` do projeto, para o cargo de fora compilar igual; onde o Aylis não
    // grava o arquivo (o repositório do Aylis, um arquivo do autor), na linha de comando.
    let static_crt = project_static_crt(dir);
    if !write_cargo_config(dir, &main, static_crt) && static_crt {
        command.args(["--config", &format!("target.'{STATIC_CRT_TARGET}'.{STATIC_CRT_FLAGS}")]);
    }
    // O Skia pronto com esse runtime, se o pacote dele está instalado.
    if let Some(url) = static_crt.then(|| crate::skia_static::binaries_url(args)).flatten() {
        command.env("SKIA_BINARIES_URL", url);
    }
    command.args(last);
    let mut out = CargoOutput::default();
    let mut success = None;
    // O que esta compilação usou, para o índice da limpeza (mesmo se falhar: o que compilou
    // está no disco).
    let mut used = crate::build_index::Collector::default();
    let code = run_lines(&mut command, control, |line, _| {
        let Some(json) = line.starts_with('{').then(|| serde_json::from_str::<Value>(&line).ok()).flatten() else {
            // O contador vem entre `\r`, colado nas linhas do cargo.
            for part in line.split('\r') {
                match cargo_progress(part) {
                    Some((done, total)) => sink(Event::Progress { done, total }),
                    None if part.trim().is_empty() => {}
                    None => sink(Event::Line(part.trim_end().to_string(), LineKind::Tool)),
                }
            }
            return;
        };
        used.message(&json, &target, dir);
        match json["reason"].as_str() {
            Some("compiler-message") => {
                let manifest = json["manifest_path"].as_str().map(PathBuf::from);
                let own = manifest.as_deref().and_then(Path::parent).is_some_and(|m| same_dir(m, dir));
                if let Some(d) = diagnostic(&json["message"], dir) {
                    match d.level {
                        Level::Error => out.errors += 1,
                        Level::Warning => out.warnings += 1,
                        Level::Note => {}
                    }
                    if own || d.level == Level::Error {
                        sink(Event::Diagnostic(d));
                    }
                }
            }
            Some("compiler-artifact") => {
                let strings = |v: &Value| -> Vec<String> {
                    v.as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default()
                };
                out.artifacts.push(Artifact {
                    kinds: strings(&json["target"]["kind"]),
                    name: json["target"]["name"].as_str().unwrap_or_default().to_string(),
                    executable: json["executable"].as_str().map(PathBuf::from),
                    filenames: strings(&json["filenames"]).into_iter().map(PathBuf::from).collect(),
                });
            }
            Some("build-finished") => success = json["success"].as_bool(),
            _ => {}
        }
    });
    if let Some(lane) = lane {
        crate::build_lanes::give_back(&main, lane, args, dir, &used);
    }
    used.finish(&target, dir);
    // A limpeza da hora depois do índice gravado (o que esta compilação usou fica) e fora do
    // caminho: depois de uma atualização do Aylis, quase tudo da versão anterior sai de uma vez,
    // e o app esperava por ela para rodar (24 GB, 30 s antes de compilar). Interrompida pelo fim
    // do processo, só deixa de apagar parte do que ninguém usa, e a próxima termina.
    if !urgent {
        let _ = std::thread::Builder::new().name("aylis-cleanup".into()).spawn(move || {
            if let Some(r) = crate::cleanup::automatic(&main).filter(|r| r.bytes > 0) {
                eprintln!("limpeza do target: {} unidades sem uso, {} MB", r.units, r.bytes / (1024 * 1024));
            }
        });
    }
    let code = code?;
    *compiled = success == Some(true);
    if code == Some(0) && success != Some(false) {
        Ok(out)
    } else if out.errors > 0 {
        Err(format!("a compilação falhou: {} erro(s)", out.errors))
    } else {
        Err(format!("{program} falhou (código {})", code.map_or("?".into(), |c| c.to_string())))
    }
}

/// O contador do cargo numa linha (`    Building [=====>   ] 59/69: serde, syn`): (prontas, total).
pub fn cargo_progress(line: &str) -> Option<(usize, usize)> {
    let rest = line.trim_start().strip_prefix("Building [")?;
    let (_, counts) = rest.split_once(']')?;
    let counts = counts.trim_start();
    let counts = counts.split(':').next()?.trim();
    let (done, total) = counts.split_once('/')?;
    let (done, total) = (done.trim().parse().ok()?, total.trim().parse().ok()?);
    (total > 0 && done <= total).then_some((done, total))
}

#[cfg(test)]
mod progress_tests {
    use super::cargo_progress;

    #[test]
    fn the_cargo_counter_is_read() {
        assert_eq!(cargo_progress("    Building [=====>      ] 59/69: memchr, serde_core"), Some((59, 69)));
        assert_eq!(cargo_progress("    Building [            ] 0/412"), Some((0, 412)));
        assert_eq!(cargo_progress("   Compiling aylis v0.16.1"), None);
        assert_eq!(cargo_progress("    Building [==] x/69"), None);
        assert_eq!(cargo_progress(""), None);
    }

    /// O cargo aberto pelo Aylis não herda as variáveis do pacote que o rodou (o `cargo test`
    /// e o `test-all` põem `CARGO_MANIFEST_DIR` e `CARGO_PKG_NAME` neste teste); as da máquina
    /// (`CARGO_HOME`, `CARGO_TARGET_DIR`) ficam.
    #[test]
    fn the_cargo_does_not_inherit_the_package_variables() {
        use super::{is_package_env, without_package_env};
        if std::env::var_os("AYLIS_KEEP_PACKAGE_ENV").is_some() {
            return; // a medição do antes
        }
        assert!(is_package_env("CARGO_MANIFEST_DIR") && is_package_env("CARGO_PKG_NAME") && is_package_env("CARGO_PKG_VERSION_MAJOR") && is_package_env("OUT_DIR"));
        assert!(!is_package_env("CARGO_HOME") && !is_package_env("CARGO_TARGET_DIR") && !is_package_env("CARGO") && !is_package_env("PATH"));
        let mut command = std::process::Command::new("cargo");
        without_package_env(&mut command);
        let removed: Vec<String> = command.get_envs().filter(|(_, v)| v.is_none()).map(|(k, _)| k.to_string_lossy().to_string()).collect();
        for name in ["CARGO_MANIFEST_DIR", "CARGO_PKG_NAME"] {
            if std::env::var_os(name).is_some() {
                assert!(removed.iter().any(|r| r == name), "{name} ficou: {removed:?}");
            }
        }
        assert!(removed.iter().all(|r| is_package_env(r)), "{removed:?}");
    }
}

#[cfg(test)]
mod left_running_tests {
    use super::*;

    /// O programa acaba e deixa outro com a saída dele aberta (o servidor do `adb`): não se espera por ele.
    #[test]
    fn a_program_left_running_does_not_hold_the_output() {
        let mut command = if cfg!(windows) {
            let mut c = Command::new("cmd");
            c.args(["/C", "echo pronto& start /b ping -n 25 127.0.0.1 >nul"]);
            c
        } else {
            let mut c = Command::new("sh");
            c.args(["-c", "echo pronto; sleep 25 &"]);
            c
        };
        let (started, mut lines) = (Instant::now(), Vec::new());
        let code = run_lines(&mut command, &Control::new(), |line, _| lines.push(line)).unwrap();
        assert_eq!((code, lines), (Some(0), vec!["pronto".to_string()]));
        assert!(started.elapsed() < Duration::from_secs(15), "esperou {:?}", started.elapsed());
    }
}

/// O Parar da cobertura: a janela recebe o pedido de fechar, e só quem não atende é encerrado.
#[cfg(all(test, windows))]
mod gentle_tests {
    use super::*;

    /// Um programa com uma janela fora da tela, que escreve ao fechar; interrompido assim que ela
    /// aparece. Devolve as linhas e quanto demorou depois do pedido.
    fn stop(gentle: bool, on_closing: &str) -> (Vec<String>, Duration) {
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object Windows.Forms.Form; $f.StartPosition = 'Manual'; $f.Left = -9000; $f.Top = -9000; \
             $f.add_Shown({{ [Console]::WriteLine('aberta') }}); $f.add_FormClosing({{ param($s, $e) {on_closing} }}); [void]$f.ShowDialog(); [Console]::WriteLine('gravou')"
        );
        let control = Control::new();
        control.set_gentle(gentle);
        let (mut lines, mut asked) = (Vec::new(), None);
        let ended = run_lines(Command::new("powershell").args(["-NoProfile", "-Command", &script]), &control.clone(), |line, _| {
            if line == "aberta" {
                asked = Some(Instant::now());
                control.cancel();
            }
            lines.push(line);
        });
        assert_eq!(ended.unwrap_err(), CANCELLED);
        (lines, asked.expect("a janela abriu").elapsed())
    }

    #[test]
    fn stopping_closes_the_window_before_ending_the_program() {
        assert_eq!(stop(true, "").0, ["aberta", "gravou"], "o que ele grava ao fechar não se perde");
        assert_eq!(stop(false, "").0, ["aberta"], "sem o pedido, encerra na hora, como sempre");
        let (lines, waited) = stop(true, "$e.Cancel = $true");
        assert_eq!(lines, ["aberta"], "a janela que não fecha é encerrada");
        assert!(waited >= CLOSE_LIMIT && waited < CLOSE_LIMIT * 3, "{waited:?}");
    }
}

/// A primeira linha do `.cargo/config.toml` que o aylis grava (o que não começa com ela é do
/// autor e fica como está).
const CARGO_CONFIG_MARK: &str = "# Gravado pelo aylis";

/// A depuração das dependências nas compilações do Aylis, no `--config` e nos `config.toml`
/// (o do projeto e o global, `crate::cargo_config`): sem ela, o `target/` cai à metade.
pub const DEPENDENCY_DEBUG: &str = "debug = false";

/// Grava em `<projeto>/.cargo/config.toml` a pasta de compilação compartilhada: o cargo de
/// fora do aylis (no terminal, o servidor de linguagem do editor) usa a mesma pasta, em vez de
/// compilar o aylis inteiro de novo num `target/` do projeto. Fica de fora o que está dentro do
/// repositório do aylis (os exemplos de lá cuidam disso no próprio repositório). Com
/// `static_crt`, as flags do runtime do Visual C++ dentro do `.exe`: só neste arquivo, do
/// projeto (o `config.toml` global vale para todos os projetos da máquina), que então vai para o
/// git e não leva nada desta máquina (a pasta de compilação fica por conta do global). Fora do
/// git, o clone, outra cópia de trabalho e o servidor compilavam sem elas, e o `.exe` pedia o
/// `VCRUNTIME140.dll`. Devolve se o arquivo é do Aylis e ficou gravado; senão, quem chama passa
/// as flags na linha de comando.
pub fn write_cargo_config(dir: &Path, target: &Path, static_crt: bool) -> bool {
    if !dir.join("Cargo.toml").is_file() {
        return false;
    }
    let canon = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    if canon(dir).starts_with(canon(&crate::aylis_root())) {
        return false;
    }
    let file = dir.join(".cargo").join("config.toml");
    let current = std::fs::read_to_string(&file).ok();
    if current.as_deref().is_some_and(|c| !c.starts_with(CARGO_CONFIG_MARK)) {
        return false;
    }
    // Uma vez no git, o arquivo continua sem o caminho desta máquina, também com a opção desligada.
    let versioned = static_crt || current.as_deref().is_some_and(|c| !c.contains("target-dir"));
    let crt = if static_crt { format!("\n# O runtime do Visual C++ dentro do .exe (Projeto → Windows).\n[target.'{STATIC_CRT_TARGET}']\n{STATIC_CRT_FLAGS}\n") } else { String::new() };
    // Uma string literal do TOML (entre aspas simples): as barras invertidas valem como estão.
    // O perfil é o mesmo do `cargo` acima: com outro, o cargo de fora compilaria as
    // dependências de novo e a pasta guardaria as duas cópias.
    let text = if versioned {
        format!("{CARGO_CONFIG_MARK}: o cargo fora do aylis (terminal, outra máquina, servidor) compila do mesmo jeito\n# que a IDE. Vai para o git com o projeto.\n[profile.dev.package.\"*\"]\n{DEPENDENCY_DEBUG}\n{crt}")
    } else { format!(
        "{CARGO_CONFIG_MARK}: o cargo fora do aylis (terminal, editor) compila na mesma pasta\n# e do mesmo jeito que a IDE (Opções → Rust). Pode apagar: o aylis grava de novo.\n[build]\ntarget-dir = '{}'\n\n[profile.dev.package.\"*\"]\n{DEPENDENCY_DEBUG}\n",
        target.display()
    ) };
    let written = current.as_deref() == Some(text.as_str()) || std::fs::create_dir_all(file.parent().unwrap()).and_then(|_| std::fs::write(&file, &text)).is_ok();
    // A pasta de compilação é desta máquina (o caminho tem o nome do usuário): o arquivo não vai
    // para o git do projeto. O `.gitignore` ao lado dele vale em qualquer repositório.
    let ignore = dir.join(".cargo").join(".gitignore");
    if versioned {
        // O que o Aylis gravou antes escondia o arquivo do git; um do autor fica.
        if std::fs::read_to_string(&ignore).is_ok_and(|t| t.starts_with(CARGO_CONFIG_MARK)) {
            let _ = std::fs::remove_file(&ignore);
        }
    } else if !ignore.exists() {
        let _ = std::fs::write(&ignore, format!("{CARGO_CONFIG_MARK}: o config.toml é desta máquina.\nconfig.toml\n.gitignore\n"));
    }
    written
}

/// Os alvos do `+crt-static` (`publish.windows.static_crt`): o Windows com o MSVC, em qualquer
/// arquitetura.
pub const STATIC_CRT_TARGET: &str = "cfg(all(windows, target_env = \"msvc\"))";

/// As flags do runtime do Visual C++ dentro do `.exe`.
pub const STATIC_CRT_FLAGS: &str = "rustflags = [\"-C\", \"target-feature=+crt-static\"]";

/// Se o projeto de `dir` pede o runtime do Visual C++ dentro do `.exe`
/// (`publish.windows.static_crt`). `dir` é a pasta do código (`<projeto>/rust`), a do projeto
/// ou a do app casca (`<projeto>/.aylis/shell`).
pub fn project_static_crt(dir: &Path) -> bool {
    let Some(project) = dir.ancestors().take(3).find_map(aylis_build::find_project) else { return false };
    let Some(value) = std::fs::read_to_string(project).ok().and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok()) else { return false };
    value["publish"]["windows"]["static_crt"] == Value::Bool(true)
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Uma mensagem do compilador (o objeto `message` do JSON do cargo), com os caminhos
/// relativos a `dir`.
pub fn diagnostic(message: &Value, dir: &Path) -> Option<Diagnostic> {
    let level = match message["level"].as_str()? {
        "error" | "error: internal compiler error" => Level::Error,
        "warning" => Level::Warning,
        "note" | "help" => Level::Note,
        _ => return None,
    };
    let text = message["message"].as_str()?.to_string();
    // "aborting due to N previous errors" e "N warnings emitted": resumos, não mensagens.
    if message["spans"].as_array().is_some_and(Vec::is_empty) && (text.starts_with("aborting due to") || text.contains("warning emitted") || text.contains("warnings emitted")) {
        return None;
    }
    let location = message["spans"].as_array().and_then(|spans| {
        let span = spans.iter().find(|s| s["is_primary"].as_bool() == Some(true)).or(spans.first())?;
        let file = PathBuf::from(span["file_name"].as_str()?);
        let file = if file.is_absolute() { file } else { dir.join(file) };
        Some(Location {
            file,
            line: span["line_start"].as_u64().unwrap_or(1) as u32,
            column: span["column_start"].as_u64().unwrap_or(1) as u32,
        })
    });
    Some(Diagnostic {
        level,
        message: text,
        code: message["code"]["code"].as_str().map(str::to_string),
        location,
        rendered: message["rendered"].as_str().unwrap_or_default().trim_end().to_string(),
    })
}

/// Faz o processo `child` morrer junto com este (o da IDE): no Windows, ele entra num Job
/// Object com "matar ao fechar", que o sistema fecha quando este processo termina, de
/// qualquer jeito (fechou, caiu, foi morto). Para os servidores que a IDE inicia (de
/// linguagem, de depuração): um teste ou a IDE fechando no meio da partida deixava o
/// `rust-analyzer` órfão, gastando CPU e memória. Nos outros sistemas não faz nada (lá o
/// servidor sai sozinho quando a entrada dele fecha).
pub fn kill_with_parent(child: &Child) {
    #[cfg(windows)]
    win_job::assign(child);
    #[cfg(not(windows))]
    let _ = child;
}

/// Faz os processos que este inicia (o cargo de uma compilação) morrerem junto com ele: o
/// `aylis-tool build` que a IDE interrompe não deixa o cargo compilando sozinho. No Windows,
/// este processo entra num Job Object com "matar ao fechar" (os filhos herdam o Job); nos outros
/// sistemas não faz nada.
pub fn children_die_with_me() {
    #[cfg(windows)]
    win_job::assign_current();
}

#[cfg(windows)]
mod win_job {
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;
    use std::sync::OnceLock;

    type Handle = *mut core::ffi::c_void;

    #[repr(C)]
    #[derive(Default)]
    struct BasicLimits {
        per_process_user_time_limit: i64,
        per_job_user_time_limit: i64,
        limit_flags: u32,
        minimum_working_set_size: usize,
        maximum_working_set_size: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct ExtendedLimits {
        basic: BasicLimits,
        io: [u64; 6],
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory_used: usize,
        peak_job_memory_used: usize,
    }

    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x2000;
    const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: i32 = 9;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateJobObjectW(attributes: *mut core::ffi::c_void, name: *const u16) -> Handle;
        fn SetInformationJobObject(job: Handle, class: i32, info: *const core::ffi::c_void, length: u32) -> i32;
        fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
        fn GetCurrentProcess() -> isize;
    }

    /// O Job do processo (criado na primeira vez; nunca fechado: o sistema fecha ao sair).
    fn job() -> Option<usize> {
        static JOB: OnceLock<Option<usize>> = OnceLock::new();
        *JOB.get_or_init(|| unsafe {
            let job = CreateJobObjectW(std::ptr::null_mut(), std::ptr::null());
            if job.is_null() {
                return None;
            }
            let mut limits = ExtendedLimits::default();
            limits.basic.limit_flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = SetInformationJobObject(job, JOB_OBJECT_EXTENDED_LIMIT_INFORMATION, &limits as *const _ as *const _, std::mem::size_of::<ExtendedLimits>() as u32);
            (ok != 0).then_some(job as usize)
        })
    }

    /// Este processo no Job: quando ele termina (ou é morto), o sistema fecha o Job e mata os
    /// filhos que ficaram.
    pub fn assign_current() {
        if let Some(job) = job() {
            // SAFETY: `job` é um handle válido (criado acima e nunca fechado) e
            // `GetCurrentProcess` devolve o pseudo-handle deste processo, sempre válido.
            unsafe {
                AssignProcessToJobObject(job as Handle, GetCurrentProcess() as Handle);
            }
        }
    }

    pub fn assign(child: &Child) {
        if let Some(job) = job() {
            unsafe {
                AssignProcessToJobObject(job as Handle, child.as_raw_handle() as Handle);
            }
        }
    }
}
