//! O que do código em Rust vai para o navegador: a conferência do alvo web pula o que um
//! `#[cfg(...)]` deixa de fora (`#[cfg(not(target_arch = "wasm32"))]`, `#[cfg(windows)]`). É uma
//! leitura do texto, sem compilar: na dúvida (uma `feature`, um `cfg` do usuário), o trecho conta.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Os arquivos `.rs` que chamam `thread::spawn(` em código que vai para o navegador.
pub(crate) fn files_that_spawn(code: &[(PathBuf, String)]) -> Vec<&Path> {
    let sources: Vec<(&Path, String)> = code.iter().filter(|(p, _)| p.extension().is_some_and(|e| e == "rs")).map(|(p, t)| (p.as_path(), blank_text(t))).collect();
    if !sources.iter().any(|(_, t)| t.contains("thread::spawn(")) {
        return Vec::new();
    }
    let mut left_out: HashSet<PathBuf> = HashSet::new();
    let sources: Vec<(&Path, String)> = sources.into_iter().map(|(p, t)| (p, web_part(p, &t, &mut left_out))).collect();
    let out = |path: &Path| path.ancestors().any(|a| left_out.contains(a) || left_out.contains(&a.with_extension("")));
    sources.into_iter().filter(|(p, t)| t.contains("thread::spawn(") && !out(p)).map(|(p, _)| p).collect()
}

/// O texto com os comentários e o conteúdo das strings em branco (do mesmo tamanho): uma chave
/// dentro de uma string não conta. As aspas dos `cfg` ficam: `target_os = "windows"` é lido delas.
fn blank_text(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = b.to_vec();
    let mut i = 0;
    let blank = |out: &mut Vec<u8>, from: usize, to: usize| {
        for c in &mut out[from..to] {
            if *c != b'\n' {
                *c = b' ';
            }
        }
    };
    while i < b.len() {
        let start = i;
        if b[i..].starts_with(b"//") {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            blank(&mut out, start, i);
        } else if b[i..].starts_with(b"/*") {
            let mut depth = 0;
            while i < b.len() {
                if b[i..].starts_with(b"/*") {
                    depth += 1;
                    i += 2;
                } else if b[i..].starts_with(b"*/") {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            i = i.min(b.len());
            blank(&mut out, start, i);
        } else if b[i] == b'r' && (i == 0 || !is_word(b[i - 1]) || b[i - 1] == b'b') && raw_string(&b[i..]).is_some() {
            i += raw_string(&b[i..]).unwrap_or(1);
            blank(&mut out, start, i);
        } else if b[i] == b'"' {
            i += 1;
            while i < b.len() && b[i] != b'"' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            i = (i + 1).min(b.len());
            // Uma palavra (o valor de um `cfg`) não atrapalha; o resto sai.
            if !b[start + 1..i.max(start + 2) - 1].iter().all(|c| is_word(*c)) {
                blank(&mut out, start, i);
            }
        } else if b[i] == b'\'' {
            // `'{'` e `'\''` são letras; `'a` é um tempo de vida.
            let end = if b.get(i + 1) == Some(&b'\\') { b[i + 2..].iter().skip(1).position(|c| *c == b'\'').map(|p| i + 4 + p) } else { (b.get(i + 2) == Some(&b'\'')).then_some(i + 3) };
            i = end.unwrap_or(i + 1).min(b.len());
            if end.is_some() {
                blank(&mut out, start, i);
            }
        } else {
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'-'
}

/// O tamanho da string crua (`r"..."`, `r#"..."#`) no começo de `b`.
fn raw_string(b: &[u8]) -> Option<usize> {
    let hashes = b[1..].iter().take_while(|c| **c == b'#').count();
    if b.get(1 + hashes) != Some(&b'"') {
        return None;
    }
    let mut i = 2 + hashes;
    while i < b.len() {
        if b[i] == b'"' && b[i + 1..].iter().take(hashes).filter(|c| **c == b'#').count() == hashes {
            return Some(i + 1 + hashes);
        }
        i += 1;
    }
    Some(b.len())
}

/// O código (já sem comentários) sem os trechos que o `cfg` tira do navegador. Um `mod nome;`
/// tirado deixa o arquivo ou a pasta dele em `left_out`.
fn web_part(path: &Path, text: &str, left_out: &mut HashSet<PathBuf>) -> String {
    let mut out = text.to_string();
    let mut from = 0;
    while let Some(at) = text[from..].find("cfg(").map(|p| from + p) {
        from = at + 4;
        let head = text[..at].trim_end();
        let (outer, inner) = (head.ends_with("#["), head.ends_with("#!["));
        if !outer && !inner {
            continue;
        }
        let Some(close) = matching(text, at + 3) else { break };
        if on_the_web(&text[at + 4..close]) != Some(false) {
            continue;
        }
        if inner {
            // `#![cfg(...)]`: o arquivo inteiro (ou o módulo; na dúvida, só no começo do arquivo).
            if !text[..at].contains('{') {
                return String::new();
            }
            continue;
        }
        let Some(start) = text[close..].find(']').map(|p| close + p + 1) else { break };
        let end = item_end(text, start);
        let item = text[start..end].trim();
        if let Some(name) = item.strip_suffix(';').and_then(|i| i.split_whitespace().skip_while(|w| *w != "mod").nth(1)) {
            // `mod x;` em `lib.rs`, `main.rs` ou `mod.rs` é ao lado; em `a.rs`, na pasta `a`.
            let beside = path.file_stem().is_some_and(|s| s == "lib" || s == "main" || s == "mod");
            let dir = if beside { path.parent().map(Path::to_path_buf) } else { Some(path.with_extension("")) };
            left_out.extend(dir.map(|d| d.join(name)));
        }
        out.replace_range(start..end, &" ".repeat(end - start));
        from = end.max(from);
    }
    out
}

/// O fecho do parêntese (ou da chave) aberto em `open`.
fn matching(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (i, c) in text[open..].char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Onde acaba o item que começa em `start`: o `;`, o `,` ou o fecho da chave dele (ou o fim do
/// bloco em que está). Um `else` continua o mesmo item.
fn item_end(text: &str, start: usize) -> usize {
    // A vírgula acaba um campo, um argumento ou um braço de `match`; num `fn f<A, B>()`, não.
    const ITEMS: [&str; 16] = ["pub", "fn", "impl", "struct", "enum", "trait", "mod", "use", "async", "unsafe", "const", "static", "type", "extern", "let", "return"];
    let mut i = start;
    let mut first = None;
    while let Some(c) = text[i..].chars().next() {
        if first.is_none() && (c.is_alphanumeric() || c == '_') {
            first = Some(&text[i..i + text[i..].find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(text.len() - i)]);
        }
        match c {
            ';' => return i + 1,
            ',' if !first.is_some_and(|w| ITEMS.contains(&w)) => return i + 1,
            ')' | ']' | '}' => return i,
            '(' | '[' | '{' => {
                let Some(close) = matching(text, i) else { return text.len() };
                i = close + 1;
                if c == '{' {
                    let rest = text[i..].trim_start();
                    if !rest.starts_with("else") && !rest.starts_with('.') {
                        return i;
                    }
                }
            }
            _ => i += c.len_utf8(),
        }
    }
    text.len()
}

/// O `cfg` vale no navegador? `None`: não dá para saber.
fn on_the_web(predicate: &str) -> Option<bool> {
    let p = predicate.trim().trim_end_matches(',').trim();
    if let Some((name, args)) = p.split_once('(').map(|(n, a)| (n.trim(), a.strip_suffix(')').unwrap_or(a))) {
        let parts: Vec<Option<bool>> = split(args).into_iter().map(on_the_web).collect();
        return match name {
            "not" => parts.first().copied().flatten().map(|v| !v),
            "all" if parts.contains(&Some(false)) => Some(false),
            "all" => parts.iter().all(|v| *v == Some(true)).then_some(true),
            "any" if parts.contains(&Some(true)) => Some(true),
            "any" => parts.iter().all(|v| *v == Some(false)).then_some(false),
            _ => None,
        };
    }
    match p.split_once('=').map(|(k, v)| (k.trim(), v.trim().trim_matches('"'))) {
        Some(("target_arch", v)) => Some(v == "wasm32"),
        Some(("target_family", v)) => Some(v == "wasm"),
        Some(("target_os", v)) => Some(v == "unknown"),
        Some(_) => None,
        None if matches!(p, "windows" | "unix" | "test") => Some(false),
        None => None,
    }
}

/// Os argumentos separados pelas vírgulas de fora.
fn split(args: &str) -> Vec<&str> {
    let (mut out, mut depth, mut start) = (Vec::new(), 0, 0);
    for (i, c) in args.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(&args[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&args[start..]);
    out.retain(|a| !a.trim().is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spawns(files: &[(&str, &str)]) -> Vec<String> {
        let code: Vec<(PathBuf, String)> = files.iter().map(|(p, t)| (PathBuf::from(p), t.to_string())).collect();
        files_that_spawn(&code).into_iter().map(|p| p.to_string_lossy().replace('\\', "/")).collect()
    }

    fn one(text: &str) -> bool {
        !spawns(&[("src/a.rs", text)]).is_empty()
    }

    #[test]
    fn code_out_of_the_browser_does_not_count() {
        assert!(one("fn f() { std::thread::spawn(|| ()); }"));
        assert!(!one("#[cfg(not(target_arch = \"wasm32\"))]\nfn f() { std::thread::spawn(|| { let s = \"}\"; }); }"));
        assert!(!one("#[cfg(windows)]\nmod w { fn f() { thread::spawn(|| ()); } }"));
        assert!(!one("fn f() {\n #[cfg(any(windows, target_os = \"linux\"))]\n std::thread::spawn(|| ());\n}"));
        assert!(!one("#![cfg(not(target_family = \"wasm\"))]\nfn f() { std::thread::spawn(|| ()); }"));
        assert!(!one("// std::thread::spawn(\nfn f() {}\n/* thread::spawn( */ const A: &str = \"thread::spawn(\";"));
        assert!(!one("#[cfg(unix)]\nfn f<A, B>(a: A, b: B) where A: Send, B: Send { thread::spawn(|| ()); }"));
        assert!(!one("fn f() { match x { #[cfg(unix)] 1 => { thread::spawn(|| ()); } _ => {} } }"));
        assert!(!one("#[cfg(not(target_arch = \"wasm32\"))]\n#[inline]\npub fn f<'a>(c: char) -> bool { thread::spawn(|| ()); c == '}' }"));
    }

    #[test]
    fn code_that_reaches_the_browser_still_counts() {
        assert!(one("#[cfg(windows)]\nfn a() {}\nfn f() { std::thread::spawn(|| ()); }"), "só o item do cfg sai");
        assert!(one("#[cfg(target_arch = \"wasm32\")]\nfn f() { std::thread::spawn(|| ()); }"));
        assert!(one("#[cfg(feature = \"x\")]\nfn f() { std::thread::spawn(|| ()); }"), "na dúvida, conta");
        assert!(one("#[cfg(any(windows, feature = \"x\"))]\nfn f() { std::thread::spawn(|| ()); }"));
        assert!(one("fn f() { let x = 'a'; let y: &'static str = \"\"; std::thread::spawn(|| ()); }"));
    }

    #[test]
    fn a_module_left_out_takes_its_files() {
        let spawn = "fn f() { std::thread::spawn(|| ()); }";
        let lib = "#[cfg(not(target_arch = \"wasm32\"))]\npub mod worker;\nmod other;";
        assert_eq!(spawns(&[("src/lib.rs", lib), ("src/worker.rs", spawn), ("src/worker/deep.rs", spawn), ("src/other.rs", spawn)]), ["src/other.rs"]);
        assert_eq!(spawns(&[("src/net.rs", "#[cfg(unix)] mod x;"), ("src/net/x.rs", spawn), ("src/x.rs", spawn)]), ["src/x.rs"]);
    }
}
