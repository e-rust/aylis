//! Os fontes do projeto (a lista das units, Ctrl+F12) e as declarações de um fonte aberto (em
//! que função o cursor está): as linhas com as palavras de declaração do Rust (`fn`, `struct`,
//! `enum`, `trait`...). Procurar um nome no projeto (ir para a
//! declaração, referências, renomear) é do servidor de linguagem, que é obrigatório.

use std::path::{Path, PathBuf};

use crate::Project;

/// Um nome declarado num fonte.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declaration {
    pub name: String,
    /// `procedure`, `function`, `class`, `type`, `fn`...
    pub kind: &'static str,
    /// Linha a partir de 1.
    pub line: usize,
}

/// As pastas que não são fonte (compilação, dependências).
const SKIP: [&str; 12] = ["target", "node_modules", "bin", "obj", "build", "dist", "out", ".aylis", "__pycache__", ".git", ".vs", ".idea"];

/// A extensão dos fontes.
pub const EXTENSION: &str = "rs";

/// Os fontes do projeto (a pasta do código, sem as de compilação), em ordem.
pub fn sources(project: &Project) -> Vec<PathBuf> {
    let mut out = Vec::new();
    collect(&project.code_dir(), &mut out);
    out.sort();
    out
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            if !SKIP.contains(&name.as_str()) && !name.starts_with('.') {
                collect(&path, out);
            }
        } else if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION)) {
            out.push(path);
        }
    }
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// O identificador no começo de `s` (sem os espaços antes) e o resto.
fn ident(s: &str) -> Option<(&str, &str)> {
    let s = s.trim_start();
    let end = s.char_indices().find(|&(_, c)| !is_ident(c)).map_or(s.len(), |(i, _)| i);
    (end > 0 && !s.starts_with(|c: char| c.is_ascii_digit())).then(|| (&s[..end], &s[end..]))
}

/// Tira as palavras do começo que estão em `words` (modificadores: `pub`, `export`...).
fn skip_words<'a>(mut s: &'a str, words: &[&str], ignore_case: bool) -> &'a str {
    loop {
        let Some((w, rest)) = ident(s) else { return s.trim_start() };
        let hit = words.iter().any(|x| if ignore_case { x.eq_ignore_ascii_case(w) } else { *x == w });
        if !hit {
            return s.trim_start();
        }
        // `pub(crate)`
        let rest = rest.strip_prefix(|c| c == '(').map_or(rest, |r| r.split_once(')').map_or(r, |(_, after)| after));
        s = rest;
    }
}

/// As declarações de um fonte.
pub fn declarations(text: &str) -> Vec<Declaration> {
    let mut out = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = i + 1;
        let trimmed = raw.trim_start();
        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with('#') {
            continue;
        }
        let mut push = |name: &str, kind: &'static str| out.push(Declaration { name: name.to_string(), kind, line });
        {
            let s = skip_words(trimmed, &["pub", "async", "unsafe", "extern", "default"], false);
            let s = s.strip_prefix("\"C\"").map_or(s, str::trim_start);
            let s = s.strip_prefix("const fn").map(|r| format!("fn{r}"));
            let s = s.as_deref().unwrap_or(skip_words(trimmed, &["pub", "async", "unsafe", "extern", "default"], false));
            if let Some(rest) = s.strip_prefix("macro_rules!") {
                if let Some((n, _)) = ident(rest) {
                    push(n, "macro");
                }
            } else if let Some((kw, rest)) = ident(s) {
                if let Some(kind) = ["fn", "struct", "enum", "trait", "type", "mod", "const", "static", "union"].iter().find(|k| **k == kw) {
                    if let Some((n, _)) = ident(rest) {
                        push(n, kind);
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_declarations_of_a_source() {
        let names: Vec<(String, usize)> = declarations("pub fn apertar(ui: &mut Ui) {\n    let x = 1;\n}\npub(crate) struct Estado;\n").into_iter().map(|d| (d.name, d.line)).collect();
        assert_eq!(names, [("apertar".into(), 1), ("Estado".into(), 4)]);
    }
}
