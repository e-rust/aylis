//! A documentação da Landing nos outros idiomas, por trechos (como o gettext): o `aylis-tool
//! docs` divide cada página (e os títulos do `indice.json`) em títulos, parágrafos, itens de
//! lista, citações e células de tabela; o código fica como está. Cada trecho é a chave de um
//! catálogo por idioma (`docs/i18n/<idioma>.json`, `{"trecho": "tradução"}`), e as páginas
//! traduzidas saem num arquivo por idioma (`assets/docs-i18n/<idioma>.json`, com o índice e as
//! páginas), que a Landing baixa quando o idioma é escolhido (`publish.web_on_demand`).
//!
//! Ao refazer, o catálogo ganha os trechos novos (vazios, para traduzir) e perde os que nenhuma
//! página usa mais; um trecho sem tradução sai em português. [`missing`] diz quantos faltam.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Value, json};

/// Os idiomas da documentação além do português (os da IDE).
pub const LANGUAGES: [&str; 11] = ["en", "es", "fr", "de", "ru", "zh", "ja", "hi", "ar", "bn", "id"];

/// O que um idioma tem: quantos trechos e quantos sem tradução.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub language: String,
    pub segments: usize,
    pub missing: usize,
}

/// Uma linha da página: o que fica como está ou um trecho com o que vem antes e depois dele.
enum Piece {
    Verbatim(String),
    /// (prefixo, trecho, sufixo): `## ` + `Propriedades`, `- ` + `o item`.
    Text(String, String, String),
    /// Uma linha de tabela: cada célula é um trecho (`None`: fica como está).
    Row(Vec<Option<String>>, Vec<String>),
}

/// Tem o que traduzir: uma letra fora do código (`` `x` ``) e não é só uma imagem.
fn translatable(text: &str) -> bool {
    let t = text.trim();
    if t.starts_with("![") && t.ends_with(')') && !t[2..].contains("![") && t.matches('(').count() == 1 {
        return false;
    }
    let mut code = false;
    for c in t.chars() {
        if c == '`' {
            code = !code;
        } else if !code && c.is_alphabetic() {
            return true;
        }
    }
    false
}

/// As células de uma linha de tabela (`| a | b |`), sem dividir dentro de `` `x|y` ``.
fn cells(line: &str) -> Vec<String> {
    let inner = line.trim().trim_start_matches('|');
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let mut out = vec![String::new()];
    let (mut code, mut escaped) = (false, false);
    for c in inner.chars() {
        match c {
            '\\' if !escaped => {
                escaped = true;
                out.last_mut().unwrap().push(c);
                continue;
            }
            '`' => code = !code,
            '|' if !code && !escaped => {
                out.push(String::new());
                continue;
            }
            _ => {}
        }
        escaped = false;
        out.last_mut().unwrap().push(c);
    }
    out.into_iter().map(|c| c.trim().to_string()).collect()
}

/// O marcador de um item de lista (`- `, `* `, `12. `), com o recuo, se a linha for um.
fn list_marker(line: &str) -> Option<usize> {
    let indent = line.len() - line.trim_start().len();
    let rest = &line[indent..];
    let marker = if rest.starts_with("- ") || rest.starts_with("* ") || rest.starts_with("+ ") {
        2
    } else {
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 && rest[digits..].starts_with(". ") { digits + 2 } else { return None }
    };
    Some(indent + marker)
}

/// A página em pedaços. Um parágrafo (ou um item com as linhas de continuação) vira um trecho
/// só, com as linhas juntadas por espaço (o Markdown mostra igual).
fn pieces(md: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let lines: Vec<&str> = md.lines().collect();
    let mut i = 0;
    let mut fence: Option<String> = None;
    // A linha que começa um bloco próprio (não continua o parágrafo de cima). Como no
    // Markdown, tabela e HTML não interrompem um parágrafo: a linha quebrada que começa com
    // `|` ou `<` (`|ui, nome| ...)`, `<app_id>`) continua o texto de cima.
    let starts_block = |l: &str| {
        let t = l.trim_start();
        t.is_empty() || t.starts_with('#') || t.starts_with('>') || t.starts_with("```") || t.starts_with("~~~") || list_marker(l).is_some()
    };
    while i < lines.len() {
        let line = lines[i];
        let t = line.trim_start();
        if let Some(f) = &fence {
            if t.starts_with(f.as_str()) {
                fence = None;
            }
            out.push(Piece::Verbatim(line.to_string()));
            i += 1;
            continue;
        }
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = Some(t[..3].to_string());
            out.push(Piece::Verbatim(line.to_string()));
            i += 1;
            continue;
        }
        if t.is_empty() || t.starts_with('<') || (t.starts_with('|') && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))) {
            out.push(Piece::Verbatim(line.to_string()));
            i += 1;
            continue;
        }
        if t.starts_with('|') {
            let cells = cells(line);
            out.push(Piece::Row(cells.iter().map(|c| translatable(c).then(|| c.clone())).collect(), cells));
            i += 1;
            continue;
        }
        if t.starts_with('#') {
            let hashes = t.chars().take_while(|c| *c == '#').count();
            let text = t[hashes..].trim();
            let prefix = format!("{}{} ", &line[..line.len() - t.len()], &t[..hashes]);
            out.push(if translatable(text) { Piece::Text(prefix, text.to_string(), String::new()) } else { Piece::Verbatim(line.to_string()) });
            i += 1;
            continue;
        }
        // Um item, uma citação ou um parágrafo, com as linhas que continuam.
        let (prefix, first) = match (list_marker(line), t.strip_prefix('>')) {
            (Some(n), _) => (line[..n].to_string(), line[n..].trim().to_string()),
            (None, Some(rest)) => (format!("{}> ", &line[..line.len() - t.len()]), rest.trim().to_string()),
            (None, None) => (line[..line.len() - t.len()].to_string(), t.trim_end().to_string()),
        };
        let quote = prefix.trim_end().ends_with('>');
        let mut text = first;
        i += 1;
        while i < lines.len() {
            let next = lines[i];
            let nt = next.trim_start();
            let continues = if quote { nt.starts_with('>') && !nt[1..].trim().is_empty() } else { !starts_block(next) };
            if !continues {
                break;
            }
            let piece = if quote { nt[1..].trim() } else { nt.trim_end() };
            text.push(' ');
            text.push_str(piece);
            i += 1;
        }
        // A quebra de linha forçada do fim (dois espaços) some ao juntar: fica o texto.
        out.push(if translatable(&text) { Piece::Text(prefix, text, String::new()) } else { Piece::Verbatim(format!("{prefix}{text}")) });
    }
    out
}

/// Os trechos de uma página, na ordem, sem repetir.
pub fn segments(md: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    let mut add = |s: &str| {
        if seen.insert(s.to_string()) {
            out.push(s.to_string());
        }
    };
    for piece in pieces(md) {
        match piece {
            Piece::Text(_, text, _) => add(&text),
            Piece::Row(cells, _) => cells.iter().flatten().for_each(|c| add(c)),
            Piece::Verbatim(_) => {}
        }
    }
    out
}

/// A página com os trechos traduzidos pelo `catalog` (sem tradução, o original).
pub fn translate(md: &str, catalog: &BTreeMap<String, String>) -> String {
    let tr = |s: &str| catalog.get(s).filter(|t| !t.trim().is_empty()).cloned().unwrap_or_else(|| s.to_string());
    let mut out = String::with_capacity(md.len());
    for piece in pieces(md) {
        match piece {
            Piece::Verbatim(line) => out.push_str(&line),
            Piece::Text(prefix, text, suffix) => {
                out.push_str(&prefix);
                out.push_str(&tr(&text));
                out.push_str(&suffix);
            }
            Piece::Row(cells, originals) => {
                let shown: Vec<String> = cells.iter().zip(&originals).map(|(c, o)| c.as_deref().map(tr).unwrap_or_else(|| o.clone())).collect();
                out.push_str("| ");
                out.push_str(&shown.join(" | "));
                out.push_str(" |");
            }
        }
        out.push('\n');
    }
    out
}

/// As páginas de `docs_out` (`guias/x.md`, `componentes/y.md`) e o índice.
fn pages(docs_out: &Path) -> Result<(BTreeMap<String, String>, Value), String> {
    let mut pages = BTreeMap::new();
    for sub in ["guias", "componentes"] {
        let dir = docs_out.join(sub);
        let entries = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.ends_with(".md") {
                let text = std::fs::read_to_string(e.path()).map_err(|err| format!("{}: {err}", e.path().display()))?;
                pages.insert(format!("{sub}/{name}"), text);
            }
        }
    }
    let index = std::fs::read_to_string(docs_out.join("indice.json")).map_err(|e| format!("indice.json: {e}"))?;
    let index: Value = serde_json::from_str(&index).map_err(|e| format!("indice.json: {e}"))?;
    Ok((pages, index))
}

/// Os textos do índice (as seções e os títulos das páginas).
fn index_texts(index: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for section in index["secoes"].as_array().into_iter().flatten() {
        out.extend(section["secao"].as_str().map(str::to_string));
        for page in section["paginas"].as_array().into_iter().flatten() {
            out.extend(page["titulo"].as_str().map(str::to_string));
        }
    }
    out
}

fn translate_index(index: &Value, catalog: &BTreeMap<String, String>) -> Value {
    let tr = |s: &str| catalog.get(s).filter(|t| !t.trim().is_empty()).cloned().unwrap_or_else(|| s.to_string());
    let mut index = index.clone();
    for section in index["secoes"].as_array_mut().into_iter().flatten() {
        if let Some(s) = section["secao"].as_str().map(tr) {
            section["secao"] = json!(s);
        }
        for page in section["paginas"].as_array_mut().into_iter().flatten() {
            if let Some(t) = page["titulo"].as_str().map(tr) {
                page["titulo"] = json!(t);
            }
        }
    }
    index
}

/// Lê um catálogo (`{"trecho": "tradução"}`); sem arquivo, vazio.
pub fn read_catalog(path: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Refaz os idiomas: junta nos catálogos de `catalogs` (`docs/i18n`) os trechos das páginas de
/// `docs_out` (`assets/docs`), tira os que não servem mais e grava em `out`
/// (`assets/docs-i18n`) um `<idioma>.json` com o índice e as páginas traduzidas.
pub fn build(docs_out: &Path, catalogs: &Path, out: &Path) -> Result<Vec<Report>, String> {
    let (pages, index) = pages(docs_out)?;
    let mut all: BTreeSet<String> = index_texts(&index).into_iter().filter(|t| translatable(t)).collect();
    for text in pages.values() {
        all.extend(segments(text));
    }
    std::fs::create_dir_all(catalogs).map_err(|e| format!("{}: {e}", catalogs.display()))?;
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut reports = Vec::new();
    for language in LANGUAGES {
        let path = catalogs.join(format!("{language}.json"));
        let old = read_catalog(&path);
        let catalog: BTreeMap<String, String> = all.iter().map(|s| (s.clone(), old.get(s).cloned().unwrap_or_default())).collect();
        if catalog != old {
            let text = serde_json::to_string_pretty(&catalog).map_err(|e| e.to_string())? + "\n";
            std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        let translated: BTreeMap<&String, String> = pages.iter().map(|(name, text)| (name, translate(text, &catalog))).collect();
        let file = json!({ "indice": translate_index(&index, &catalog), "paginas": translated });
        let text = serde_json::to_string(&file).map_err(|e| e.to_string())?;
        let target = out.join(format!("{language}.json"));
        if std::fs::read_to_string(&target).ok().as_deref() != Some(text.as_str()) {
            std::fs::write(&target, text).map_err(|e| format!("{}: {e}", target.display()))?;
        }
        let missing = catalog.values().filter(|t| t.trim().is_empty()).count();
        reports.push(Report { language: language.to_string(), segments: catalog.len(), missing });
    }
    Ok(reports)
}

/// Quantos trechos faltam em cada idioma (sem refazer nada).
pub fn missing(catalogs: &Path) -> Vec<Report> {
    LANGUAGES
        .iter()
        .map(|language| {
            let catalog = read_catalog(&catalogs.join(format!("{language}.json")));
            Report { language: language.to_string(), segments: catalog.len(), missing: catalog.values().filter(|t| t.trim().is_empty()).count() }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "# Button\n\n![Button](img/Button.png)\n\nUm botão que\ndispara o `on_click`.\n\n## Propriedades\n\n| Propriedade | Tipo | Para quê |\n|---|---|---|\n| `text` | texto | O texto `a|b` do botão |\n\n- primeiro item\n  que continua\n- `codigo`\n\n> Uma nota\n> em duas linhas\n\n```rust\nlet texto = \"não traduz\";\n```\n";

    #[test]
    fn a_page_is_split_into_segments_and_the_code_stays() {
        assert_eq!(
            segments(PAGE),
            ["Button", "Um botão que dispara o `on_click`.", "Propriedades", "Propriedade", "Tipo", "Para quê", "texto", "O texto `a|b` do botão", "primeiro item que continua", "Uma nota em duas linhas"]
        );
    }

    /// Uma linha quebrada no meio do código que começa com `|` ou `<` continua o parágrafo
    /// (não vira célula de tabela nem HTML), e o código entre crases fica inteiro no trecho.
    #[test]
    fn a_wrapped_line_starting_with_a_bar_continues_the_paragraph() {
        let md = "Com `prompt(ui, \"Nome:\",
|ui, nome| ...)` o texto; e `flatpak reset
<app_id>` apaga.

| A | B |
|---|---|
| um | dois |
";
        assert_eq!(segments(md), ["Com `prompt(ui, \"Nome:\", |ui, nome| ...)` o texto; e `flatpak reset <app_id>` apaga.", "A", "B", "um", "dois"]);
    }

    #[test]
    fn the_translated_page_keeps_the_markup() {
        let catalog: BTreeMap<String, String> = [
            ("Um botão que dispara o `on_click`.", "A button that fires `on_click`."),
            ("Propriedades", "Properties"),
            ("Para quê", "What for"),
            ("O texto `a|b` do botão", "The `a|b` text of the button"),
            ("primeiro item que continua", "first item that goes on"),
            ("Uma nota em duas linhas", ""),
        ]
        .into_iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
        let out = translate(PAGE, &catalog);
        assert!(out.contains("\nA button that fires `on_click`.\n"), "{out}");
        assert!(out.contains("## Properties\n"));
        assert!(out.contains("| Propriedade | Tipo | What for |\n|---|---|---|\n| `text` | texto | The `a|b` text of the button |\n"), "{out}");
        assert!(out.contains("- first item that goes on\n- `codigo`\n"), "{out}");
        assert!(out.contains("> Uma nota em duas linhas\n"), "sem tradução: o original");
        assert!(out.contains("let texto = \"não traduz\";"));
        assert!(out.contains("![Button](img/Button.png)"));
        // Sem catálogo, a mesma página (com as linhas juntadas).
        let same = translate(PAGE, &BTreeMap::new());
        assert_eq!(segments(&same), segments(PAGE));
    }
}
