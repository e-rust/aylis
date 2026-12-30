//! Os testes de um projeto do Aylis com o resultado por teste: o `test` do MCP da IDE (o
//! relatório do Tabernáculo, M19: rodar os testes era só proposta, em
//! `docs/proposta-llm-ci.md`). É o `cargo test --no-fail-fast` na pasta do código (a pasta de
//! compilação compartilhada).

use aylis_project::Project;
use serde_json::{Value, json};

use crate::process::{self, Level};
use crate::{Control, Event, Sink};

/// Como um teste terminou.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Passed,
    Failed,
    Ignored,
}

impl Outcome {
    pub fn name(self) -> &'static str {
        match self {
            Outcome::Passed => "passed",
            Outcome::Failed => "failed",
            Outcome::Ignored => "ignored",
        }
    }
}

/// Um teste e como terminou.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestCase {
    pub name: String,
    pub outcome: Outcome,
}

/// O resultado de uma rodada.
#[derive(Clone, Debug, Default)]
pub struct TestReport {
    /// A linha de comando que rodou.
    pub command: String,
    /// Passou: compilou e nenhum teste falhou (a ferramenta saiu com 0).
    pub success: bool,
    pub cases: Vec<TestCase>,
    /// O que cada teste que falhou mostrou (o `assert`, o pânico), pelo nome.
    pub failures: Vec<(String, String)>,
    /// Os erros de compilação (Rust): com eles, nenhum teste rodou.
    pub compile_errors: Vec<String>,
    /// As últimas linhas da saída.
    pub last_lines: Vec<String>,
}

impl TestReport {
    pub fn count(&self, outcome: Outcome) -> usize {
        self.cases.iter().filter(|c| c.outcome == outcome).count()
    }
}

/// Roda os testes do projeto. As linhas vão também para `sink` (as
/// mensagens da IDE). `Err` só quando nem deu para começar (a ferramenta não existe).
pub fn run(project: &Project, control: &Control, sink: Sink) -> Result<TestReport, String> {
    let dir = project.code_dir();
    if !dir.is_dir() {
        return Err(format!("a pasta do código não existe: {} (gere o código antes)", dir.display()));
    }
    let mut lines = Vec::new();
    let mut report = TestReport { command: "cargo test --no-fail-fast".into(), ..TestReport::default() };
    let mut errors = Vec::new();
    let result = process::cargo("cargo", &["test", "--no-fail-fast"], &dir, &[], control, &mut |e| {
        match &e {
            Event::Line(line, _) => lines.push(line.clone()),
            Event::Diagnostic(d) if d.level == Level::Error => {
                let at = d.location.as_ref().map(|l| format!("{}:{}: ", l.file.display(), l.line)).unwrap_or_default();
                errors.push(format!("{at}{}", d.message));
            }
            _ => {}
        }
        sink(e);
    });
    report.compile_errors = errors;
    report.success = result.is_ok();
    if let Err(e) = result {
        if control.is_cancelled() {
            return Err(e);
        }
    }
    let (cases, failures) = parse(&lines);
    report.cases = cases;
    report.failures = failures;
    report.last_lines = lines.iter().rev().take(20).rev().cloned().collect();
    Ok(report)
}

/// O resultado em JSON para o agente: os números, cada teste, o que os que falharam mostraram,
/// os erros de compilação e as últimas linhas.
pub fn report_json(report: &TestReport) -> Value {
    let cut = |text: &str| if text.chars().count() > 4000 { format!("{}…", text.chars().take(4000).collect::<String>()) } else { text.to_string() };
    json!({
        "success": report.success,
        "command": report.command,
        "passed": report.count(Outcome::Passed),
        "failed": report.count(Outcome::Failed),
        "ignored": report.count(Outcome::Ignored),
        "tests": report.cases.iter().take(500).map(|c| json!({ "name": c.name, "outcome": c.outcome.name() })).collect::<Vec<_>>(),
        "failures": report.failures.iter().take(40).map(|(name, text)| json!({ "name": name, "output": cut(text) })).collect::<Vec<_>>(),
        "compile_errors": report.compile_errors.iter().take(40).collect::<Vec<_>>(),
        "last_lines": report.last_lines,
    })
}

/// Os testes e as falhas na saída do `cargo test`: as linhas
/// `test mod::nome ... ok|FAILED|ignored` e os blocos `---- mod::nome stdout ----`.
pub fn parse(lines: &[String]) -> (Vec<TestCase>, Vec<(String, String)>) {
    let mut cases = Vec::new();
    for line in lines {
        let Some(rest) = line.strip_prefix("test ") else { continue };
        let Some((name, result)) = rest.rsplit_once(" ... ") else { continue };
        let outcome = match result.trim() {
            "ok" => Outcome::Passed,
            "FAILED" => Outcome::Failed,
            r if r.starts_with("ignored") => Outcome::Ignored,
            _ => continue,
        };
        cases.push(TestCase { name: name.trim().to_string(), outcome });
    }
    let mut failures = Vec::new();
    let mut current: Option<(String, Vec<&str>)> = None;
    for line in lines {
        let header = line.strip_prefix("---- ").and_then(|r| r.strip_suffix(" ----")).and_then(|r| r.rsplit_once(' ')).map(|(name, _)| name.to_string());
        if header.is_some() || line.trim() == "failures:" || line.starts_with("test result:") {
            if let Some((name, text)) = current.take() {
                failures.push((name, text.join("\n").trim().to_string()));
            }
            current = header.map(|h| (h, Vec::new()));
            continue;
        }
        if let Some((_, text)) = current.as_mut() {
            text.push(line);
        }
    }
    if let Some((name, text)) = current {
        failures.push((name, text.join("\n").trim().to_string()));
    }
    (cases, failures)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_string).collect()
    }

    #[test]
    fn rust_output_gives_each_test_and_the_failure_text() {
        let out = lines(
            "running 3 tests\ntest calc::soma ... ok\ntest calc::divide ... FAILED\ntest calc::lento ... ignored, demora\n\nfailures:\n\n---- calc::divide stdout ----\nthread 'calc::divide' panicked at src/calc.rs:9:5:\nassertion `left == right` failed\n\nfailures:\n    calc::divide\n\ntest result: FAILED. 1 passed; 1 failed; 1 ignored",
        );
        let (cases, failures) = parse(&out);
        assert_eq!(cases.len(), 3);
        assert_eq!(cases[1], TestCase { name: "calc::divide".into(), outcome: Outcome::Failed });
        assert_eq!(cases[2].outcome, Outcome::Ignored);
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].0, "calc::divide");
        assert!(failures[0].1.contains("src/calc.rs:9:5"), "{:?}", failures[0]);
    }
}
