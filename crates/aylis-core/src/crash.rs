//! O relatório de travamento: quando o app quebra (um pânico que derruba o processo), o
//! relatório vai para o disco, numa pasta do app (a mensagem, onde, a pilha, a versão, o sistema
//! e a thread), e no próximo início o `on_crash_report` do `ApplicationEvents` o entrega ao app,
//! que decide o que fazer (mostrar, mandar ao suporte, ignorar). Nada vai para a rede. É só o
//! texto; o despejo de memória (o minidump do Windows, na queda nativa) é uma opção do app,
//! desligada por padrão, porque pode levar dados da memória.
//!
//! Quebrar é o pânico que sai do laço (o [`guard`] em volta do laço grava) ou qualquer pânico
//! com `panic = "abort"` (o gancho grava na hora, já que o processo acaba ali). O pânico de um
//! handler não quebra: o núcleo o pega e o `on_exception` avisa. O pânico de uma thread do app
//! também não: só a thread acaba.
//!
//! A queda nativa (num driver, numa DLL) quem vê é a plataforma, que grava pelo [`save_native`].

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::{EventArgs, Ui};

/// O nome da pasta dos relatórios, dentro da pasta de estado do app.
pub const CRASH_DIR: &str = "crashes";

/// Quantos relatórios ficam guardados no máximo (os mais antigos saem).
const KEEP: usize = 10;

/// Quantos minidumps ficam guardados no máximo (dezenas de MB cada um num app grande).
pub const KEEP_DUMPS: usize = 3;

/// O app quer o minidump da queda nativa (o `ApplicationEvents.crash_minidump`).
static MINIDUMP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Liga ou desliga o minidump da queda nativa (nasce desligado).
pub fn set_minidump(on: bool) {
    MINIDUMP.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// O app quer o minidump.
pub fn minidump() -> bool {
    MINIDUMP.load(std::sync::atomic::Ordering::Relaxed)
}

/// Um relatório de travamento, como o `on_crash_report` recebe.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CrashReport {
    /// O arquivo do relatório no disco.
    pub file: String,
    /// Quando quebrou (o horário local, `yyyy-mm-ddThh:nn:ss`).
    pub time: String,
    /// A versão do app.
    pub version: String,
    /// O sistema e a arquitetura (`windows x86_64`).
    pub system: String,
    /// A thread que quebrou (o nome, ou `sem nome`).
    pub thread: String,
    /// A mensagem do pânico.
    pub message: String,
    /// Onde (`arquivo.rs:linha:coluna`).
    pub location: String,
    /// A pilha de chamadas.
    pub backtrace: String,
    /// O minidump da queda nativa (vazio: não há). Continua no disco depois de o evento chegar;
    /// ficam os [`KEEP_DUMPS`] mais novos.
    pub minidump: String,
}

impl CrashReport {
    /// O relatório em JSON (o arquivo e o argumento do evento).
    pub fn to_json(&self) -> String {
        serde_json::json!({
            "file": self.file,
            "time": self.time,
            "version": self.version,
            "system": self.system,
            "thread": self.thread,
            "message": self.message,
            "location": self.location,
            "backtrace": self.backtrace,
            "minidump": self.minidump,
        })
        .to_string()
    }

    /// Lê o JSON do [`CrashReport::to_json`] (campo que falta fica vazio).
    pub fn from_json(text: &str) -> Option<CrashReport> {
        let value: serde_json::Value = serde_json::from_str(text).ok()?;
        let field = |name: &str| value.get(name).and_then(|v| v.as_str()).unwrap_or_default().to_string();
        Some(CrashReport {
            file: field("file"),
            time: field("time"),
            version: field("version"),
            system: field("system"),
            thread: field("thread"),
            message: field("message"),
            location: field("location"),
            backtrace: field("backtrace"),
            minidump: field("minidump"),
        })
    }
}

/// A pasta e a versão do [`install`].
struct Setup {
    dir: PathBuf,
    version: String,
}

static SETUP: OnceLock<Setup> = OnceLock::new();

thread_local! {
    /// O último pânico desta thread: o [`guard`] grava se ele sair do laço.
    static LAST: RefCell<Option<CrashReport>> = const { RefCell::new(None) };
}

/// Liga o relatório: guarda a pasta (`<estado do app>/crashes`) e a versão e põe o gancho de
/// pânico, que chama o anterior depois (a mensagem no stderr continua). Uma vez por processo.
pub fn install(dir: PathBuf, version: &str) {
    if SETUP.set(Setup { dir, version: version.to_string() }).is_err() {
        return;
    }
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let report = report_from(info);
        if cfg!(panic = "abort") {
            write(&report);
        } else {
            LAST.with(|l| *l.borrow_mut() = Some(report));
        }
        previous(info);
    }));
}

/// O relatório de um pânico (a versão vem do [`install`]).
fn report_from(info: &std::panic::PanicHookInfo<'_>) -> CrashReport {
    let payload = info.payload();
    let message = payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_default();
    CrashReport {
        thread: std::thread::current().name().unwrap_or("sem nome").to_string(),
        message,
        location: info.location().map(|l| l.to_string()).unwrap_or_default(),
        backtrace: std::backtrace::Backtrace::force_capture().to_string(),
        ..blank_report()
    }
}

/// O relatório de agora, só com o horário, a versão e o sistema.
fn blank_report() -> CrashReport {
    let secs = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or_default();
    CrashReport {
        time: crate::date::DateTime::from_unix_local(secs, 0).map(|t| t.to_string()).unwrap_or_default(),
        version: SETUP.get().map(|s| s.version.clone()).unwrap_or_default(),
        system: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        ..Default::default()
    }
}

/// Grava o relatório de uma queda nativa na pasta do [`install`]; quem chama é a plataforma, com o
/// processo já caindo. Devolve o arquivo (o minidump vai ao lado, com o mesmo nome e `.dmp`).
pub fn save_native(message: String, location: String, backtrace: String, thread: String) -> Option<PathBuf> {
    let setup = SETUP.get()?;
    write_in(&setup.dir, &CrashReport { message, location, backtrace, thread, ..blank_report() }).ok()
}

/// Roda `f` (o laço do app); se um pânico sair dele, grava o relatório do pânico e deixa o
/// pânico seguir (o processo acaba como acabaria).
pub fn guard<R>(f: impl FnOnce() -> R) -> R {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(value) => value,
        Err(payload) => {
            if let Some(report) = LAST.with(|l| l.borrow_mut().take()) {
                write(&report);
            }
            std::panic::resume_unwind(payload)
        }
    }
}

/// Grava o relatório na pasta do [`install`] (`<horário>.json`) e tira os mais antigos.
fn write(report: &CrashReport) {
    let Some(setup) = SETUP.get() else { return };
    let _ = write_in(&setup.dir, report);
}

/// Grava o relatório em `dir` e deixa só os [`KEEP`] mais novos. Devolve o arquivo.
pub fn write_in(dir: &Path, report: &CrashReport) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let stamp: String = report.time.chars().map(|c| if c.is_ascii_digit() { c } else { '-' }).collect();
    let mut file = dir.join(format!("{stamp}.json"));
    let mut n = 1;
    while file.exists() {
        n += 1;
        file = dir.join(format!("{stamp}-{n}.json"));
    }
    std::fs::write(&file, report.to_json())?;
    // Os minidumps: o de agora ainda vem, e entra na conta.
    for (extension, keep) in [("json", KEEP), ("dmp", KEEP_DUMPS - 1)] {
        let mut all = files(dir, extension);
        while all.len() > keep {
            let _ = std::fs::remove_file(all.remove(0));
        }
    }
    Ok(file)
}

/// Os arquivos de `dir` com a extensão, do mais antigo ao mais novo.
fn files(dir: &Path, extension: &str) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|entries| entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == extension)).collect())
        .unwrap_or_default();
    all.sort();
    all
}

/// Os relatórios guardados em `dir`, do mais antigo ao mais novo, com o arquivo de cada um.
pub fn pending(dir: &Path) -> Vec<CrashReport> {
    files(dir, "json")
        .into_iter()
        .filter_map(|path| {
            let mut report = CrashReport::from_json(&std::fs::read_to_string(&path).ok()?)?;
            report.file = path.display().to_string();
            let dump = path.with_extension("dmp");
            report.minidump = if dump.is_file() { dump.display().to_string() } else { String::new() };
            Some(report)
        })
        .collect()
}

impl Ui {
    /// Entrega os relatórios de travamento guardados em `dir`: o `on_crash_report` de cada
    /// `ApplicationEvents`, um relatório por vez, do mais antigo ao mais novo. O relatório
    /// entregue sai do disco (o app recebe o texto todo e guarda, se quiser); sem nenhum
    /// `ApplicationEvents` com o handler, fica para o próximo início. Devolve quantos entregou.
    pub fn deliver_crash_reports(&mut self, dir: &Path) -> usize {
        let apps: Vec<_> = self.application_events().into_iter().filter(|&app| self.has_handler(app, "on_crash_report")).collect();
        if apps.is_empty() {
            return 0;
        }
        let reports = pending(dir);
        for report in &reports {
            let args = EventArgs::Text(report.to_json());
            for &app in &apps {
                self.fire(app, "on_crash_report", &args);
            }
            let _ = std::fs::remove_file(&report.file);
        }
        self.process_events();
        reports.len()
    }
}
