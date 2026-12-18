//! O TOML aberto no editor embutido, à vista (o "Design" de um `.toml`, como o de um `.md`): cada
//! tabela vira um título e uma tabela de chave, valor e nota (os comentários do arquivo), na
//! ordem do arquivo. A visão é Markdown, mostrado pelo mesmo componente da visão formatada do
//! [`crate::mdview`], que cuida de mostrar e esconder; aqui só se monta o texto.

use std::path::Path;

use toml_edit::{Decor, DocumentMut, Item, Table, Value};

/// É um arquivo TOML (pela extensão).
pub fn is_toml(file: &Path) -> bool {
    file.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("toml"))
}

/// O TOML em Markdown: uma seção por tabela, na ordem do arquivo. Com erro de sintaxe, o
/// aviso e a mensagem do leitor (com a linha). `tr` traduz os textos da tela.
pub fn to_markdown(text: &str, tr: &dyn Fn(&str) -> String) -> String {
    let doc = match text.parse::<DocumentMut>() {
        Ok(doc) => doc,
        Err(e) => {
            let message = e.to_string().replace("```", "'''");
            return format!("**⚠ {}**\n\n```text\n{}\n```\n", escape(&tr("O TOML tem um erro (o Código mostra o texto)")), message.trim_end());
        }
    };
    let mut sections = Vec::new();
    collect(doc.as_table(), &mut Vec::new(), &mut sections);
    // Na ordem em que aparecem no arquivo (uma tabela pode ser declarada longe da mãe).
    sections.sort_by_key(|s| s.position);
    let mut out = String::new();
    for s in &sections {
        // A raiz (as chaves antes do primeiro cabeçalho) sem título e só se tiver chaves.
        if s.title.is_none() && s.rows.is_empty() && s.note.is_empty() {
            continue;
        }
        if let Some(title) = &s.title {
            out.push_str(&format!("## {}\n\n", escape(title)));
        }
        if !s.note.is_empty() {
            out.push_str(&format!("*{}*\n\n", escape(&s.note)));
        }
        if s.rows.is_empty() {
            out.push_str(&format!("*{}*\n\n", escape(&tr("Sem valores"))));
            continue;
        }
        let notes = s.rows.iter().any(|r| !r.note.is_empty());
        let (key, value, note) = (escape(&tr("Chave")), escape(&tr("Valor")), escape(&tr("Nota")));
        if notes {
            out.push_str(&format!("| {key} | {value} | {note} |\n|---|---|---|\n"));
        } else {
            out.push_str(&format!("| {key} | {value} |\n|---|---|\n"));
        }
        for r in &s.rows {
            let value = if r.value.is_empty() { "—".to_string() } else { escape(&r.value) };
            out.push_str(&format!("| **{}** | {value} |", escape(&r.key)));
            if notes {
                out.push_str(&format!(" {} |", escape(&r.note)));
            }
            out.push('\n');
        }
        out.push('\n');
    }
    if out.is_empty() {
        out = format!("*{}*\n", escape(&tr("Arquivo vazio")));
    }
    out
}

/// Uma tabela do arquivo: o caminho (`target.'cfg(windows)'.dependencies` vira
/// `target.cfg(windows).dependencies`), o comentário antes do cabeçalho e as chaves.
struct Section {
    position: isize,
    title: Option<String>,
    note: String,
    rows: Vec<Row>,
}

struct Row {
    key: String,
    value: String,
    note: String,
}

/// Junta as seções de `table` e das tabelas dentro dela. As implícitas (só caminho, como o
/// `target` de `[target.x.dependencies]`) não viram seção; as `[[bin]]` viram uma por item.
fn collect(table: &Table, path: &mut Vec<String>, out: &mut Vec<Section>) {
    let mut rows = Vec::new();
    let mut children = Vec::new();
    for (key, item) in table.iter() {
        let note = table.key(key).map(|k| comments(k.leaf_decor())).unwrap_or_default();
        match item {
            Item::Value(v) => rows.push(Row { key: key.to_string(), value: value_text(v, true), note: join(note, comments_after(v.decor())) }),
            // `a.b = 1` dentro da tabela: chaves pontuadas, na mesma seção.
            Item::Table(t) if t.is_dotted() => dotted(t, key, &mut rows),
            Item::Table(t) => children.push((key.to_string(), t, None)),
            Item::ArrayOfTables(a) => {
                for (i, t) in a.iter().enumerate() {
                    children.push((key.to_string(), t, Some(i + 1)));
                }
            }
            Item::None => {}
        }
    }
    let root = path.is_empty();
    if root || !table.is_implicit() {
        let title = (!root).then(|| path.join("."));
        let position = if root { isize::MIN } else { table.position().unwrap_or(isize::MAX) };
        out.push(Section { position, title, note: comments(table.decor()), rows });
    }
    for (key, child, index) in children {
        path.push(match index {
            Some(i) => format!("{key} [{i}]"),
            None => key,
        });
        collect(child, path, out);
        path.pop();
    }
}

/// As chaves pontuadas (`a.b.c = 1`) com o caminho inteiro na coluna da chave.
fn dotted(table: &Table, prefix: &str, rows: &mut Vec<Row>) {
    for (key, item) in table.iter() {
        let full = format!("{prefix}.{key}");
        match item {
            Item::Value(v) => rows.push(Row { key: full, value: value_text(v, true), note: comments_after(v.decor()) }),
            Item::Table(t) => dotted(t, &full, rows),
            _ => {}
        }
    }
}

/// O valor como texto para pessoas: o texto sem aspas, a lista separada por vírgulas (sem os
/// colchetes no primeiro nível) e a tabela em linha como `chave = valor`.
fn value_text(value: &Value, top: bool) -> String {
    match value {
        Value::String(s) => {
            let s = s.value().replace("\r\n", "\n");
            if top { s.replace('\n', " ↵ ") } else { format!("\"{}\"", s.replace('\n', " ↵ ")) }
        }
        Value::Integer(i) => i.value().to_string(),
        Value::Float(f) => f.value().to_string(),
        Value::Boolean(b) => b.value().to_string(),
        Value::Datetime(d) => d.value().to_string(),
        Value::Array(a) => {
            let items: Vec<String> = a.iter().map(|v| value_text(v, false)).collect();
            if top && !items.is_empty() { items.join(", ") } else { format!("[{}]", items.join(", ")) }
        }
        Value::InlineTable(t) => {
            let items: Vec<String> = t.iter().map(|(k, v)| format!("{k} = {}", value_text(v, false))).collect();
            if top { items.join(", ") } else { format!("{{ {} }}", items.join(", ")) }
        }
    }
}

/// Os comentários antes de uma chave ou de um cabeçalho, numa linha só.
fn comments(decor: &Decor) -> String {
    decor.prefix().and_then(|p| p.as_str()).map(comment_lines).unwrap_or_default()
}

/// O comentário no fim da linha do valor (`x = 1 # nota`).
fn comments_after(decor: &Decor) -> String {
    decor.suffix().and_then(|p| p.as_str()).map(comment_lines).unwrap_or_default()
}

fn comment_lines(raw: &str) -> String {
    let lines: Vec<&str> = raw.lines().filter_map(|l| l.trim().strip_prefix('#')).map(str::trim).filter(|l| !l.is_empty()).collect();
    lines.join(" ")
}

fn join(a: String, b: String) -> String {
    match (a.is_empty(), b.is_empty()) {
        (_, true) => a,
        (true, false) => b,
        (false, false) => format!("{a} {b}"),
    }
}

/// O texto sem marcação: toda pontuação ASCII escapada (o `|` não quebra a tabela, e o `*`, o
/// `_` e os colchetes saem como são).
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn md(text: &str) -> String {
        to_markdown(text, &|s| s.to_string())
    }

    #[test]
    fn toml_files_are_recognized_by_extension() {
        assert!(is_toml(Path::new("Cargo.toml")));
        assert!(is_toml(Path::new("cfg/X.TOML")));
        assert!(!is_toml(Path::new("Cargo.lock")));
    }

    #[test]
    fn tables_become_sections_in_file_order_with_comments_as_notes() {
        let text = "[package]\nname = \"noobs\" # o nome\nedition = \"2021\"\n\n[dependencies]\n# UI nativa\naylis = { path = \"../aylis\", default-features = false, features = [] }\nwindows = { version = \"0.61\", features = [\"A\", \"B\"] }\n\n[[bin]]\nname = \"um\"\n\n[[bin]]\nname = \"dois\"\n\n[target.'cfg(windows)'.dependencies]\nx = 1\n";
        let out = md(text);
        let order: Vec<usize> = ["## package", "## dependencies", "## bin \\[1\\]", "## bin \\[2\\]", "## target\\.cfg\\(windows\\)\\.dependencies"]
            .iter()
            .map(|h| out.find(h).unwrap_or_else(|| panic!("falta {h} em:\n{out}")))
            .collect();
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{out}");
        // A implícita (`target`) não vira seção.
        assert!(!out.contains("## target\n"), "{out}");
        assert!(out.contains("| **name** | noobs | o nome |"), "{out}");
        let aylis = escape("path = \"../aylis\", default-features = false, features = []");
        assert!(out.contains(&format!("| **aylis** | {aylis} | UI nativa |")), "{out}");
        // Sem comentário na seção, sem a coluna da nota.
        assert!(out.contains("| **name** | um |\n"), "{out}");
        // O Markdown lê uma tabela por seção.
        let blocks = aylis_markdown::parse(&out);
        assert_eq!(blocks.iter().filter(|b| matches!(b, aylis_markdown::Block::Table { .. })).count(), 5);
    }

    #[test]
    fn markup_in_values_is_shown_as_text() {
        let out = md("a = \"x | *y* [z](w)\"\n");
        let blocks = aylis_markdown::parse(&out);
        let Some(aylis_markdown::Block::Table { rows, .. }) = blocks.first() else { panic!("{out}") };
        assert_eq!(rows[1].len(), 2, "o | do valor não abre coluna: {out}");
    }

    #[test]
    fn syntax_errors_and_empty_files_are_explained() {
        let out = md("[package\nname = 1\n");
        assert!(out.starts_with("**⚠"), "{out}");
        assert!(out.contains("```text\n"), "{out}");
        assert!(md("").contains("Arquivo vazio"));
        assert!(md("[vazia]\n").contains("Sem valores"));
    }
}
