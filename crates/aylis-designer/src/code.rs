//! Os fontes do projeto pelas ferramentas do MCP (`read_code`, `edit_code`): achar o arquivo, mostrar
//! um trecho e trocar um texto sem mexer nas quebras de linha dele. Na IDE o texto é o do editor; no
//! `aylis-tool mcp`, o do disco.

use std::path::{Path, PathBuf};

use aylis_project::Project;
use serde_json::{Value, json};

/// Um fonte: o caminho inteiro, ou relativo à pasta do código do projeto. Nunca relativo à pasta do
/// programa: o `Cargo.toml` pedido por um agente abria o de onde o `aylis-tool` foi chamado.
pub fn source_file(project: Option<&Project>, path: &str) -> Result<PathBuf, String> {
    // As barras de qualquer lado (`rust\\src\\x.rs` e `rust/src/x.rs`; M26 do Tabernáculo).
    let path = path.replace('\\', "/");
    let direct = PathBuf::from(&path);
    if direct.is_absolute() && direct.is_file() {
        return Ok(direct);
    }
    let p = project.ok_or("abra um projeto antes (open_project)")?;
    // Relativo à pasta do código (`src/x.rs`) ou à do projeto (`rust/src/x.rs`; M24).
    let bases = [p.code_dir(), p.dir()];
    if let Some(found) = bases.iter().map(|b| b.join(&path)).find(|f| f.is_file()) {
        return Ok(found);
    }
    let tried = bases.iter().map(|b| b.display().to_string().replace('\\', "/")).collect::<Vec<_>>().join(" e ");
    Err(format!("não achei o fonte {path} (procurado em {tried})"))
}

/// Um form não se edita como texto (o arquivo é regravado ao salvar no designer).
pub fn refuse_form_file(file: &Path) -> Result<(), String> {
    if file.extension().is_some_and(|e| e == "json") && file.components().any(|c| c.as_os_str() == "forms") {
        return Err("os forms mudam pelo designer: set_property, add_component, set_layout (o arquivo é regravado ao salvar)".into());
    }
    Ok(())
}

/// O fonte é do gerador (somente leitura).
pub fn is_generated(file: &Path) -> bool {
    file.components().any(|c| c.as_os_str() == "generated")
}

/// A recusa de editar um fonte gerado.
pub fn generated_refusal(file: &Path) -> String {
    format!("{} é somente leitura (código gerado pela IDE: mude o form, e o Gerar código refaz)", file.display())
}

/// A resposta do `read_code` para o `text` do fonte `file`: inteiro ou de `start_line` a `end_line`.
pub fn read_reply(file: &Path, text: String, unsaved: bool, args: &Value) -> Value {
    // Sempre com `\n` (o arquivo inteiro e o trecho), e a quebra do arquivo no `eol`: o
    // `edit_code` acha o trecho com `\n` e grava com a quebra do arquivo.
    let eol = line_ending(&text);
    let text = if text.contains('\r') { text.replace("\r\n", "\n") } else { text };
    let total = text.lines().count();
    let from = args.get("start_line").and_then(Value::as_u64).unwrap_or(1).max(1) as usize;
    let to = args.get("end_line").and_then(Value::as_u64).map_or(total, |n| n as usize).min(total);
    let part = if from == 1 && to == total { text } else { text.lines().skip(from - 1).take(to.saturating_sub(from - 1)).collect::<Vec<_>>().join("\n") };
    json!({ "file": file.display().to_string(), "lines": total, "start_line": from, "end_line": to, "unsaved": unsaved, "read_only": is_generated(file), "eol": eol, "text": part })
}

/// As trocas de `old` por `new` em `text` (bytes de começo e fim e o texto novo, com a quebra de linha
/// do lugar) e a linha da primeira. `old` tem de ser único, a não ser com `all`.
pub fn plan_edit(text: &str, old: &str, new: &str, all: bool) -> Result<(Vec<(usize, usize, String)>, usize), String> {
    if old.is_empty() {
        return Err("`old` vazio: diga o trecho a trocar (com linhas em volta, para ser único)".into());
    }
    let found = find_ignoring_cr(text, old);
    match (found.len(), all) {
        (0, _) => return Err("`old` não aparece no arquivo (o texto do editor, com o que ainda não foi salvo; leia com read_code)".into()),
        (n, false) if n > 1 => return Err(format!("`old` aparece {n} vezes: ponha mais linhas em volta para ser único, ou use `all`")),
        _ => {}
    }
    let line = text[..found[0].0].matches('\n').count() + 1;
    // O `new` entra com a quebra da linha trocada: num fonte CRLF, as linhas novas também.
    Ok((found.iter().map(|&(a, b)| (a, b, with_line_ending(new, crlf_at(text, a)))).collect(), line))
}

/// O texto com as trocas do [`plan_edit`].
pub fn apply_edits(text: &str, edits: &[(usize, usize, String)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (start, end, new) in edits {
        out.push_str(&text[at..*start]);
        out.push_str(new);
        at = *end;
    }
    out.push_str(&text[at..]);
    out
}

/// A quebra de linha de um texto, como o `read_code` informa: `"crlf"`, `"lf"` (também sem
/// quebra nenhuma) ou `"mixed"`.
pub fn line_ending(text: &str) -> &'static str {
    let crlf = text.matches("\r\n").count();
    let lf = text.matches('\n').count() - crlf;
    match (crlf, lf) {
        (0, _) => "lf",
        (_, 0) => "crlf",
        _ => "mixed",
    }
}

/// Onde `old` aparece em `text` (bytes de começo e fim), com `\r\n` e `\n` valendo o mesmo: o
/// agente lê o texto com `\n` (`read_code`), e o editor guarda o fonte CRLF como veio do disco.
/// O fim de um trecho que acaba antes de uma quebra fica antes do `\r`, que continua no arquivo.
fn find_ignoring_cr(text: &str, old: &str) -> Vec<(usize, usize)> {
    if !text.contains('\r') && !old.contains('\r') {
        return text.match_indices(old).map(|(i, s)| (i, i + s.len())).collect();
    }
    // As posições (no texto sem eles) dos `\r` tirados; a posição p no texto sem eles é
    // p + (quantos foram tirados antes de p) no original.
    let mut removed = Vec::new();
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("\r\n") {
        plain.push_str(&rest[..i]);
        removed.push(plain.len());
        rest = &rest[i + 1..];
    }
    plain.push_str(rest);
    let original = |p: usize| p + removed.partition_point(|&q| q < p);
    let old = old.replace("\r\n", "\n");
    plain.match_indices(&old).map(|(i, s)| (original(i), original(i + s.len()))).collect()
}

/// A linha de `text` que contém o byte `at` termina com CRLF. A última linha, sem quebra, segue a
/// maioria do arquivo.
fn crlf_at(text: &str, at: usize) -> bool {
    match text[at..].find('\n') {
        Some(i) => text[..at + i].ends_with('\r'),
        None => text.matches("\r\n").count() * 2 > text.matches('\n').count(),
    }
}

/// `text` com as quebras do arquivo: `\r\n` com `crlf`, `\n` sem.
fn with_line_ending(text: &str, crlf: bool) -> String {
    let lf = text.replace("\r\n", "\n");
    if crlf { lf.replace('\n', "\r\n") } else { lf }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O `Cargo.toml` pedido por um agente era o da pasta do programa (aqui, a deste crate).
    #[test]
    fn a_relative_path_is_the_one_of_the_project() {
        let dir = std::env::temp_dir().join(format!("aylis_code_file_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let project = aylis_project::create(&dir, "Loja").unwrap();
        std::fs::create_dir_all(project.code_dir().join("src")).unwrap();
        let own = project.code_dir().join("Cargo.toml");
        std::fs::write(&own, "# o do projeto").unwrap();
        assert!(Path::new("Cargo.toml").is_file(), "há um na pasta do programa");
        assert_eq!(source_file(Some(&project), "Cargo.toml").unwrap(), own);
        assert_eq!(source_file(Some(&project), r"rust\Cargo.toml").unwrap(), project.dir().join("rust/Cargo.toml"));
        assert_eq!(source_file(Some(&project), &own.display().to_string()).unwrap().canonicalize().unwrap(), own.canonicalize().unwrap());
        assert!(source_file(Some(&project), "src/code.rs").is_err() && source_file(None, "Cargo.toml").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_edit_keeps_the_line_ending_of_the_file() {
        let text = "a\r\nb\r\nc\r\n";
        let (edits, line) = plan_edit(text, "b\nc", "x\ny\nz", false).unwrap();
        assert_eq!(line, 2);
        assert_eq!(apply_edits(text, &edits), "a\r\nx\r\ny\r\nz\r\n");
        assert!(plan_edit("a a", "a", "b", false).is_err(), "dois lugares sem `all`");
        let (edits, _) = plan_edit("a a", "a", "b", true).unwrap();
        assert_eq!(apply_edits("a a", &edits), "b b");
    }
}
