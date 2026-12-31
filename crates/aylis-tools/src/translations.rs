//! Os idiomas da IDE e das mensagens do núcleo: acha os textos da tela que faltam nos catálogos
//! (`crates/aylis-ide/resources/locales/<código>.json`), os `messages::t("…")` do workspace que
//! faltam nos do `aylis-core` (`crates/aylis-core/resources/messages/<código>.json`) e
//! acrescenta traduções.
//!
//! ```text
//! aylis-tool translations                # os textos sem tradução (um por linha): os da IDE e,
//!                                        # depois de um `#`, as mensagens do núcleo
//! aylis-tool translations --messages     # só as mensagens do núcleo
//! aylis-tool translations --apply t.tsv  # acrescenta as traduções da tabela (cada linha vai
//!                                        # para o catálogo do seu texto)
//! aylis-tool translations --unused       # as chaves da IDE sem literal nos fontes dela
//! ```
//!
//! A tabela tem uma linha por texto: o português (a chave) e as traduções separadas por
//! tabulação, na ordem de [`LANGUAGES`]. Os catálogos JSON são a fonte (o antigo
//! `scripts/ide_idiomas.py` saiu): uma linha nova na tabela vira uma chave em cada um.
//!
//! Os literais que parecem texto de tela mas não são (dados de exemplo, nomes próprios e de
//! fonte, o que vai para o agente do MCP, textos de teste) ficam em
//! `resources/locales/untranslated.txt`, um por linha, e saem da lista (decidido em 14/11:
//! assim a lista vazia quer dizer que nada falta, e o teste confere).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Os idiomas dos catálogos, na ordem das colunas da tabela.
pub const LANGUAGES: [&str; 11] = ["en", "es", "fr", "de", "ru", "zh", "ja", "hi", "ar", "bn", "id"];

/// As strings literais de um arquivo Rust (sem as de comentários; com os escapes lidos).
pub fn literals(source: &str) -> Vec<String> {
    let chars: Vec<char> = source.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        // Comentários.
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i += 2;
            continue;
        }
        // Caractere: '"' não abre string.
        if c == '\'' {
            if chars.get(i + 1) == Some(&'\\') && chars.get(i + 3) == Some(&'\'') {
                i += 4;
                continue;
            }
            if chars.get(i + 2) == Some(&'\'') {
                i += 3;
                continue;
            }
            i += 1;
            continue;
        }
        if let Some((s, next)) = string_at(&chars, i) {
            out.push(s);
            i = next;
            continue;
        }
        i += 1;
    }
    out
}

/// A string literal que começa em `i` (`"..."`, `r"..."` ou `r#"..."#`), com os escapes lidos,
/// e a posição logo depois dela. `None` se ali não começa uma string.
fn string_at(chars: &[char], i: usize) -> Option<(String, usize)> {
    let c = *chars.get(i)?;
    // Strings cruas: r"..." e r#"..."#.
    if c == 'r' && matches!(chars.get(i + 1), Some('"') | Some('#')) && (i == 0 || !chars[i - 1].is_alphanumeric()) {
        let mut j = i + 1;
        let mut hashes = 0;
        while chars.get(j) == Some(&'#') {
            hashes += 1;
            j += 1;
        }
        if chars.get(j) == Some(&'"') {
            j += 1;
            let start = j;
            loop {
                if j >= chars.len() {
                    break;
                }
                if chars[j] == '"' && (0..hashes).all(|k| chars.get(j + 1 + k) == Some(&'#')) {
                    break;
                }
                j += 1;
            }
            let s = chars[start..j.min(chars.len())].iter().collect();
            return Some((s, j + 1 + hashes));
        }
        return None;
    }
    if c != '"' {
        return None;
    }
    let mut s = String::new();
    let mut i = i + 1;
    while i < chars.len() && chars[i] != '"' {
        if chars[i] == '\\' {
            i += 1;
            match chars.get(i) {
                Some('n') => s.push('\n'),
                Some('t') => s.push('\t'),
                Some('\n') => {
                    // Continuação de linha: pula os espaços do começo da próxima.
                    while chars.get(i + 1).is_some_and(|c| c.is_whitespace()) {
                        i += 1;
                    }
                }
                Some(other) => s.push(*other),
                None => {}
            }
        } else {
            s.push(chars[i]);
        }
        i += 1;
    }
    Some((s, i + 1))
}

/// Parece um texto da tela (e não um nome de propriedade, um caminho, um formato...).
pub fn is_screen_text(s: &str) -> bool {
    let t = s.trim();
    if t.is_empty() || t != s || t.chars().count() < 3 {
        return false;
    }
    // Uma palavra com 3 letras seguidas, ao menos.
    let mut run = 0;
    let mut has_word = false;
    for c in t.chars() {
        run = if c.is_alphabetic() { run + 1 } else { 0 };
        has_word |= run >= 3;
    }
    if !has_word {
        return false;
    }
    let bad = ['{', '}', '\\', '/', '<', '>', '=', '|', '$', '#', '@', '`'];
    if t.chars().any(|c| bad.contains(&c)) || t.contains("::") || t.contains("http") || t.contains('_') && !t.contains(' ') {
        return false;
    }
    let first = t.chars().next().unwrap_or(' ');
    let single = !t.contains(' ');
    if single {
        // Uma palavra só: começando com maiúscula (um rótulo, um botão), sem pontos no meio
        // (nomes de arquivo) nem maiúsculas no meio (nomes de classe).
        let inner_upper = t.chars().skip(1).any(char::is_uppercase);
        return first.is_uppercase() && !t.contains('.') && !inner_upper && t.chars().all(|c| c.is_alphabetic() || matches!(c, '…' | ':' | '-' | '?' | '!'));
    }
    // Uma frase: começa com letra (ou "…", "(") e tem letras de verdade.
    first.is_alphabetic() || matches!(first, '(' | '…' | '¿')
}

/// Um modelo de mensagem com valores (`"Form {} criado"`): texto da tela com `{}` no meio.
pub fn is_template(s: &str) -> bool {
    s.contains("{}") && is_screen_text(&s.replace("{}", "X").replace("{:?}", "X"))
}

/// As chaves de um catálogo.
fn catalog_keys(path: &Path) -> BTreeSet<String> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&t).ok())
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default()
}

fn ide(root: &Path) -> PathBuf {
    root.join("crates/aylis-ide")
}

/// Os textos da IDE que faltam no catálogo inglês (o de referência), em ordem, menos os da
/// lista de não traduzir.
pub fn missing(root: &Path) -> Vec<String> {
    let skip = untranslated(root);
    scan(root, is_screen_text).into_iter().filter(|s| !skip.contains(s)).collect()
}

/// Os literais que não são texto de tela (`resources/locales/untranslated.txt`).
pub fn untranslated(root: &Path) -> BTreeSet<String> {
    std::fs::read_to_string(ide(root).join("resources/locales/untranslated.txt"))
        // Um texto com quebra de linha vai com `\n` escrito.
        .map(|t| t.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).map(|l| l.replace("\\n", "\n")).collect())
        .unwrap_or_default()
}

/// Os modelos de mensagem com valores (`"Form {} criado"`) que faltam no catálogo inglês.
pub fn missing_templates(root: &Path) -> Vec<String> {
    scan(root, is_template)
}

fn scan(root: &Path, wanted: fn(&str) -> bool) -> Vec<String> {
    let keys = catalog_keys(&ide(root).join("resources/locales/en.json"));
    let mut found = BTreeSet::new();
    let Ok(dir) = std::fs::read_dir(ide(root).join("src")) else { return Vec::new() };
    for entry in dir.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "rs") {
            if let Ok(text) = std::fs::read_to_string(&path) {
                for s in literals(&text) {
                    if wanted(&s) && !keys.contains(&s) {
                        found.insert(s);
                    }
                }
            }
        }
    }
    found.into_iter().collect()
}

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// O arquivo importa o `t` ou o `tf` das mensagens do núcleo (`use crate::messages::{t, tf};`,
/// `use aylis_core::messages::t;`, `use aylis_core::{messages::tf, Ui};`).
fn imports_message_fns(source: &str) -> bool {
    source.match_indices("use ").any(|(at, _)| {
        if source[..at].chars().next_back().is_some_and(is_ident_char) {
            return false;
        }
        let statement = &source[at..at + source[at..].find(';').unwrap_or(source.len() - at)];
        statement.match_indices("messages::").any(|(m, prefix)| {
            let after = statement[m + prefix.len()..].trim_start();
            match after.strip_prefix('{') {
                Some(group) => group[..group.find('}').unwrap_or(group.len())].split(',').any(|n| matches!(n.trim(), "t" | "tf")),
                None => matches!(after.chars().take_while(|c| is_ident_char(*c)).collect::<String>().as_str(), "t" | "tf"),
            }
        })
    })
}

/// Os textos passados direto às mensagens do núcleo (`aylis_core::messages::t`/`tf`) num
/// arquivo Rust: `messages::t("…")` (com qualquer caminho antes) ou `t("…")`/`tf("…", …)` quando o
/// arquivo importa a função. O texto montado (`t(&nome)`) não entra: não há o que conferir. Sem
/// os de comentários e de dentro de strings.
pub fn message_calls(source: &str) -> Vec<String> {
    let chars: Vec<char> = source.chars().collect();
    let imported = imports_message_fns(source);
    let skip_spaces = |mut k: usize| {
        while chars.get(k).is_some_and(|c| c.is_whitespace()) {
            k += 1;
        }
        k
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        // Comentários e caracteres, como em `literals`.
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i += 2;
            continue;
        }
        if c == '\'' {
            i += if chars.get(i + 1) == Some(&'\\') && chars.get(i + 3) == Some(&'\'') {
                4
            } else if chars.get(i + 2) == Some(&'\'') {
                3
            } else {
                1
            };
            continue;
        }
        if let Some((_, next)) = string_at(&chars, i) {
            i = next;
            continue;
        }
        if !is_ident_start(c) {
            i += 1;
            continue;
        }
        // Um caminho (`aylis_core::messages::t`) e, se for o `t`/`tf` das mensagens chamado
        // com uma string, a string.
        let start = i;
        let mut path = String::new();
        loop {
            let from = i;
            while i < chars.len() && is_ident_char(chars[i]) {
                i += 1;
            }
            path.extend(&chars[from..i]);
            if chars.get(i) == Some(&':') && chars.get(i + 1) == Some(&':') && chars.get(i + 2).is_some_and(|c| is_ident_start(*c)) {
                path.push_str("::");
                i += 2;
            } else {
                break;
            }
        }
        let method = start > 0 && chars[start - 1] == '.';
        let wanted = path.ends_with("messages::t") || path.ends_with("messages::tf") || (imported && (path == "t" || path == "tf"));
        if wanted && !method {
            let open = skip_spaces(i);
            if chars.get(open) == Some(&'(') {
                if let Some((s, next)) = string_at(&chars, skip_spaces(open + 1)) {
                    out.push(s);
                    i = next;
                }
            }
        }
    }
    out
}

/// Os arquivos `.rs` de uma pasta, recursiva, em ordem (sem o que uma compilação grava).
fn rust_files(dir: &Path) -> Vec<PathBuf> {
    files_with(dir, &["rs"])
}

fn files_with(dir: &Path, extensions: &[&str]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let name = e.file_name();
            if name == "target" || name == ".git" || name == "node_modules" {
                continue;
            }
            match e.file_type() {
                Ok(t) if t.is_dir() => stack.push(e.path()),
                Ok(_) if e.path().extension().and_then(|x| x.to_str()).is_some_and(|x| extensions.contains(&x)) => found.push(e.path()),
                _ => {}
            }
        }
    }
    found.sort();
    found
}

/// O catálogo de referência das mensagens do núcleo (o inglês).
fn messages_dir(root: &Path) -> PathBuf {
    root.join("crates/aylis-core/resources/messages")
}

/// Os textos das chamadas às mensagens do núcleo em todo o código do workspace (`crates/`),
/// cada um com o primeiro arquivo em que aparece (relativo à raiz).
pub fn message_texts(root: &Path) -> std::collections::BTreeMap<String, PathBuf> {
    let mut found = std::collections::BTreeMap::new();
    for path in rust_files(&root.join("crates")) {
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        for s in message_calls(&text) {
            found.entry(s).or_insert_with(|| path.strip_prefix(root).unwrap_or(&path).to_path_buf());
        }
    }
    // O Java do ML Kit: a mensagem do erro vem em português, e o Rust a traduz (`ml::wire::message`).
    for entry in std::fs::read_dir(root.join("crates/aylis-tools/android/ml")).into_iter().flatten().flatten() {
        let path = entry.path();
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        for s in java_messages(&text) {
            found.entry(s).or_insert_with(|| path.strip_prefix(root).unwrap_or(&path).to_path_buf());
        }
    }
    found
}

/// Os textos em português dos `throw new …Exception(…)` de um `.java`, sem o valor (depois do `\u0001`).
fn java_messages(text: &str) -> Vec<String> {
    let lines = text.lines().filter(|l| l.contains("Exception("));
    lines.flat_map(|l| l.split('"').skip(1).step_by(2)).map(|s| s.split("\\u0001").next().unwrap_or(s)).filter(|s| s.contains(' ')).map(str::to_string).collect()
}

/// As mensagens do núcleo (`messages::t("…")` do workspace) que faltam no catálogo inglês
/// (`crates/aylis-core/resources/messages/en.json`), com o arquivo de cada uma. O teste do
/// `aylis-core` confere que os 11 catálogos têm as mesmas chaves.
pub fn missing_messages(root: &Path) -> Vec<(String, PathBuf)> {
    let keys = catalog_keys(&messages_dir(root).join("en.json"));
    message_texts(root).into_iter().filter(|(s, _)| !keys.contains(s)).collect()
}

/// Troca os marcadores de um modelo (`{}`, `{0}`, `{nome}`, `{:?}`) por `{}`: o catálogo guarda
/// `"Projeto {} aberto"`, e o código pode escrever `format!("Projeto {nome} aberto")`.
fn normalized(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close) if after[..close].chars().all(|c| is_ident_char(c) || matches!(c, ':' | '?' | '.' | '#')) => {
                out.push_str("{}");
                rest = &after[close + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// As chaves dos catálogos da IDE que nenhum fonte dela usa (o resultado do
/// `aylis-tool translations --unused`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Unused {
    /// Sem literal igual em lugar nenhum: candidatas a sair dos catálogos.
    pub keys: Vec<String>,
    /// Sem literal na IDE, mas com literal em outro crate (um texto que a IDE mostra vindo do
    /// `aylis-tools`, por exemplo), com o arquivo: quase sempre em uso.
    pub elsewhere: Vec<(String, PathBuf)>,
}

/// As chaves de `crates/aylis-ide/resources/locales/en.json` sem literal igual nos fontes da IDE
/// (os `.rs` de `crates/aylis-ide/src`, comparando os modelos pelos marcadores, e os outros arquivos
/// de texto dela fora dos catálogos). Só lista, para a revisão antes da release (decidido em
/// 08/12): há falsos positivos (o texto montado em partes, o que vem de outro crate), então
/// nada é apagado e nenhum teste falha por ela.
pub fn unused(root: &Path) -> Unused {
    let keys = catalog_keys(&ide(root).join("resources/locales/en.json"));
    let collect = |files: Vec<PathBuf>| -> BTreeSet<String> {
        let mut set = BTreeSet::new();
        for path in files {
            if let Ok(text) = std::fs::read_to_string(&path) {
                for s in literals(&text) {
                    set.insert(normalized(&s));
                    set.insert(s);
                }
            }
        }
        set
    };
    let used = |set: &BTreeSet<String>, key: &str| set.contains(key) || set.contains(&normalized(key));
    // Só o `src`: um texto que só os testes da IDE citam não está em uso.
    let in_ide = collect(rust_files(&ide(root).join("src")));
    let mut left: Vec<String> = keys.into_iter().filter(|k| !used(&in_ide, k.as_str())).collect();
    // Os outros arquivos de texto da IDE (fora dos catálogos): por trecho.
    let locales = ide(root).join("resources/locales");
    let others: Vec<String> = files_with(&ide(root).join("resources"), &["json", "txt", "tsv", "toml", "md"])
        .into_iter()
        .filter(|p| !p.starts_with(&locales))
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .collect();
    left.retain(|k| !others.iter().any(|text| text.contains(k.as_str())));
    // O resto do workspace: em uso por outro crate, provavelmente.
    let mut out = Unused::default();
    let ide_dir = ide(root);
    let mut elsewhere: std::collections::BTreeMap<String, PathBuf> = std::collections::BTreeMap::new();
    if !left.is_empty() {
        for path in rust_files(&root.join("crates")).into_iter().filter(|p| !p.starts_with(&ide_dir)) {
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            for s in literals(&text) {
                for candidate in [normalized(&s), s] {
                    if left.contains(&candidate) {
                        elsewhere.entry(candidate).or_insert_with(|| path.strip_prefix(root).unwrap_or(&path).to_path_buf());
                    }
                }
            }
        }
    }
    for k in left {
        match elsewhere.remove(&k) {
            Some(file) => out.elsewhere.push((k, file)),
            None => out.keys.push(k),
        }
    }
    out
}

/// Escapa para dentro de aspas (JSON e Python aceitam o mesmo aqui).
fn quote(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

/// Quantas linhas da tabela entraram em cada catálogo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Applied {
    /// Nos catálogos da IDE (`crates/aylis-ide/resources/locales`).
    pub ide: usize,
    /// Nos das mensagens do núcleo (`crates/aylis-core/resources/messages`); as que já estavam
    /// lá ficam como estão.
    pub messages: usize,
}

/// Acrescenta as traduções da tabela (português e as 11 traduções por linha, separadas por
/// tabulação). A linha de um texto das mensagens do núcleo (um `messages::t("…")` do
/// workspace) vai para os `messages/*.json` do `aylis-core`; as outras, para os catálogos da
/// IDE (e um texto que é as duas coisas, para os dois).
pub fn apply(root: &Path, table: &str) -> Result<Applied, String> {
    let rows: Vec<Vec<&str>> = table.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).map(|l| l.trim_end_matches('\r').split('\t').collect()).collect();
    for (n, r) in rows.iter().enumerate() {
        if r.len() != LANGUAGES.len() + 1 {
            return Err(format!("linha {}: {} colunas (precisa de {})", n + 1, r.len(), LANGUAGES.len() + 1));
        }
    }
    let messages = message_texts(root);
    let (core, rest): (Vec<&Vec<&str>>, Vec<&Vec<&str>>) = rows.iter().partition(|r| messages.contains_key(r[0]));
    // Um texto das mensagens que a IDE também tem como literal vai para os dois.
    let mut ide_rows = rest;
    if !core.is_empty() {
        let mut in_ide = BTreeSet::new();
        for path in rust_files(&ide(root).join("src")) {
            if let Ok(text) = std::fs::read_to_string(&path) {
                in_ide.extend(literals(&text));
            }
        }
        ide_rows.extend(core.iter().copied().filter(|r| in_ide.contains(r[0])));
    }
    let mut applied = Applied::default();
    if !core.is_empty() {
        for (col, code) in LANGUAGES.iter().enumerate() {
            let entries: Vec<(&str, &str)> = core.iter().map(|r| (r[0], r[col + 1])).collect();
            let added = append_messages(&messages_dir(root).join(format!("{code}.json")), &entries)?;
            applied.messages = applied.messages.max(added);
        }
    }
    applied.ide = ide_rows.len();
    if ide_rows.is_empty() {
        return Ok(applied);
    }
    for (col, code) in LANGUAGES.iter().enumerate() {
        let path = ide(root).join(format!("resources/locales/{code}.json"));
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut map: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        for r in &ide_rows {
            map.insert(r[0].to_string(), serde_json::Value::String(r[col + 1].to_string()));
        }
        // Como o gerador grava (o `json.dump` com `indent=1` e `sort_keys`): chaves em ordem,
        // uma por linha com um espaço, sem escapar o Unicode.
        let mut out = String::from("{\n");
        let mut keys: Vec<&String> = map.keys().collect();
        keys.sort();
        for (i, k) in keys.iter().enumerate() {
            let v = map[k.as_str()].as_str().unwrap_or_default();
            out.push_str(&format!(" {}: {}{}\n", quote(k), quote(v), if i + 1 < keys.len() { "," } else { "" }));
        }
        out.push_str("}\n");
        std::fs::write(&path, out).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(applied)
}

/// Acrescenta as entradas que faltam no fim de um catálogo das mensagens do núcleo, mantendo o
/// arquivo como está (a ordem, o recuo e as quebras de linha: o `messages/*.json` não é ordenado
/// e o diff fica só com as linhas novas). As chaves que já existem ficam como estão. Devolve
/// quantas entraram.
pub fn append_messages(path: &Path, entries: &[(&str, &str)]) -> Result<usize, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let out = with_messages(&text, entries).map_err(|e| format!("{}: {e}", path.display()))?;
    let Some((out, added)) = out else { return Ok(0) };
    std::fs::write(path, out).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(added)
}

/// O texto de um catálogo com as entradas que faltam no fim (`None`: nada a acrescentar).
fn with_messages(text: &str, entries: &[(&str, &str)]) -> Result<Option<(String, usize)>, String> {
    let map: serde_json::Map<String, serde_json::Value> = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut seen = BTreeSet::new();
    let new: Vec<&(&str, &str)> = entries.iter().filter(|(k, _)| !map.contains_key(*k) && seen.insert(*k)).collect();
    if new.is_empty() {
        return Ok(None);
    }
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    // O recuo da primeira chave (dois espaços, se o catálogo estiver vazio).
    let indent: String = text.lines().find(|l| l.trim_start().starts_with('"')).map(|l| l.chars().take_while(|c| *c == ' ' || *c == '\t').collect()).unwrap_or_else(|| "  ".into());
    let end = text.rfind('}').ok_or("sem o '}' do fim")?;
    let body = text[..end].trim_end();
    let mut out = body.to_string();
    if !body.ends_with('{') {
        out.push(',');
    }
    for (i, (k, v)) in new.iter().enumerate() {
        out.push_str(newline);
        out.push_str(&format!("{indent}{}: {}", quote(k), quote(v)));
        if i + 1 < new.len() {
            out.push(',');
        }
    }
    out.push_str(newline);
    out.push('}');
    out.push_str(newline);
    // Confere que continua um JSON válido com tudo dentro.
    let check: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&out).map_err(|e| format!("o texto gerado não é JSON: {e}"))?;
    if check.len() != map.len() + new.len() {
        return Err("o texto gerado perdeu entradas".into());
    }
    Ok(Some((out, new.len())))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nenhum texto de tela da IDE sem tradução (decidido em 14/11): um texto novo entra no
    /// catálogo (`aylis-tool translations --apply`) ou, se não é de tela, na lista de não traduzir.
    /// As mensagens do Java do Android entram na lista: o texto das exceções, sem o valor do fim.
    #[test]
    fn the_messages_of_the_java_code_are_found() {
        let java = "throw new CallException(\"sem internet para baixar\\u0001\" + name);\nLog.i(\"não é mensagem\", x);\nthrow new CallException(\"code\");";
        assert_eq!(java_messages(java), ["sem internet para baixar"]);
    }

    #[test]
    fn no_screen_text_of_the_ide_lacks_a_translation() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let missing = missing(&root);
        assert!(
            missing.is_empty(),
            "{} textos sem tradução (aylis-tool translations; os que não são de tela vão para resources/locales/untranslated.txt):\n{}",
            missing.len(),
            missing.join("\n")
        );
    }

    /// Nenhuma mensagem do núcleo (`messages::t("…")` de qualquer crate) sem tradução (decidido em
    /// 08/12): elas aparecem para o usuário final do app, em português se faltarem no catálogo.
    #[test]
    fn no_message_of_the_framework_lacks_a_translation() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let missing = missing_messages(&root);
        let lines: Vec<String> = missing.iter().map(|(s, file)| format!("{s}  ({})", file.display())).collect();
        assert!(
            missing.is_empty(),
            "{} mensagens do núcleo sem tradução (aylis-tool translations --messages; a tabela entra pelo --apply):\n{}",
            missing.len(),
            lines.join("\n")
        );
    }

    #[test]
    fn the_message_calls_are_found_with_and_without_the_path() {
        let imported = r##"
            use aylis_core::messages::{t, tf};
            // t("no comentário")
            fn a() -> String { t("Câmera desligada") }
            fn b(n: u32) -> String { tf("Faltam {0} itens", &[&n]) }
            fn c(nome: &str) -> String { t(nome) }
            fn d() { let s = "t(\"dentro de string\")"; x.t("método"); fmt("não é"); }
        "##;
        assert_eq!(message_calls(imported), ["Câmera desligada", "Faltam {0} itens"]);
        let qualified = r#"fn e() -> String { aylis_core::messages::t(
            "Com quebra de linha"
        ) + &crate::messages::tf(r"Cru {0}", &[]) }
        fn t(x: &str) {} fn f() { t("sem importar, não é a das mensagens") }"#;
        assert_eq!(message_calls(qualified), ["Com quebra de linha", "Cru {0}"]);
        assert!(imports_message_fns("use crate::{messages::t, Ui};"));
        assert!(imports_message_fns("use aylis_core::messages::{self, tf};"));
        assert!(!imports_message_fns("use aylis_core::messages::{self, set_language};"));
        assert!(!imports_message_fns("fn reuse() { messages::t(\"x\"); }"));
    }

    #[test]
    fn the_messages_are_appended_at_the_end_keeping_the_file() {
        let text = "{\r\n  \"Erro\": \"Error\",\r\n  \"Sim\": \"Yes\"\r\n}\r\n";
        let (out, added) = with_messages(text, &[("Sim", "Outro"), ("Copiado!", "Copied!"), ("Aspas \"x\"", "Quotes \"x\""), ("Copiado!", "repetido")]).unwrap().unwrap();
        assert_eq!(added, 2);
        assert!(out.starts_with("{\r\n  \"Erro\": \"Error\",\r\n  \"Sim\": \"Yes\",\r\n"), "o que já estava não muda: {out}");
        assert!(out.ends_with("  \"Copiado!\": \"Copied!\",\r\n  \"Aspas \\\"x\\\"\": \"Quotes \\\"x\\\"\"\r\n}\r\n"), "{out}");
        let map: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&out).unwrap();
        assert_eq!(map["Sim"], "Yes", "a chave que já existia fica como estava");
        assert_eq!(with_messages(text, &[("Sim", "Yes")]).unwrap(), None, "nada a acrescentar");
        let (empty, n) = with_messages("{}\n", &[("Não", "No")]).unwrap().unwrap();
        assert_eq!((empty.as_str(), n), ("{\n  \"Não\": \"No\"\n}\n", 1));
    }

    #[test]
    fn the_placeholders_are_normalized() {
        assert_eq!(normalized("Projeto {nome} aberto ({:?})"), "Projeto {} aberto ({})");
        assert_eq!(normalized("Abrir {0} no código"), "Abrir {} no código");
        assert_eq!(normalized("{\"json\": 1}"), "{\"json\": 1}");
    }

    /// Uma raiz de mentira com os catálogos da IDE e do núcleo e os fontes de cada um.
    fn fake_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("aylis-translations-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let messages = root.join("crates/aylis-core/resources/messages");
        let locales = root.join("crates/aylis-ide/resources/locales");
        std::fs::create_dir_all(&messages).unwrap();
        std::fs::create_dir_all(&locales).unwrap();
        std::fs::create_dir_all(root.join("crates/aylis-ide/src")).unwrap();
        std::fs::create_dir_all(root.join("crates/aylis-ide/tests")).unwrap();
        std::fs::create_dir_all(root.join("crates/aylis-media/src")).unwrap();
        for code in LANGUAGES {
            std::fs::write(messages.join(format!("{code}.json")), "{\n  \"Erro\": \"x\"\n}\n").unwrap();
            std::fs::write(locales.join(format!("{code}.json")), "{\n \"Abrir {} no código\": \"x\",\n \"Salvar\": \"x\",\n \"Só nos testes\": \"x\",\n \"Texto do aylis-tools\": \"x\",\n \"Velho\": \"x\"\n}\n").unwrap();
        }
        std::fs::write(root.join("crates/aylis-ide/src/main.rs"), "fn a() { label(\"Salvar\"); format!(\"Abrir {nome} no código\"); t2(\"Câmera e IDE\"); }").unwrap();
        std::fs::write(root.join("crates/aylis-ide/tests/ide.rs"), "fn t() { tr(\"Só nos testes\"); }").unwrap();
        std::fs::write(root.join("crates/aylis-media/src/lib.rs"), "use aylis_core::messages::t;\nfn a() { t(\"microfone desligado\"); t(\"Câmera e IDE\"); \"Texto do aylis-tools\"; }").unwrap();
        root
    }

    #[test]
    fn unused_lists_the_keys_without_a_literal_in_the_ide() {
        let root = fake_root("unused");
        let u = unused(&root);
        assert_eq!(u.keys, ["Só nos testes", "Velho"], "o modelo com marcador diferente e o literal da IDE contam como uso");
        assert_eq!(u.elsewhere, [("Texto do aylis-tools".to_string(), PathBuf::from("crates/aylis-media/src/lib.rs"))]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn apply_sends_each_row_to_its_catalog() {
        let root = fake_root("apply");
        let row = |pt: &str| format!("{pt}\t{}", LANGUAGES.map(|c| format!("{pt} [{c}]")).join("\t"));
        let table = format!("# comentário\n{}\n{}\n{}\n", row("microfone desligado"), row("Texto novo da IDE"), row("Câmera e IDE"));
        let missing: Vec<String> = missing_messages(&root).into_iter().map(|(s, _)| s).collect();
        assert_eq!(missing, ["Câmera e IDE", "microfone desligado"]);
        let applied = apply(&root, &table).unwrap();
        assert_eq!(applied, Applied { ide: 2, messages: 2 });
        let read = |p: PathBuf| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&std::fs::read_to_string(p).unwrap()).unwrap();
        let ja_core = read(root.join("crates/aylis-core/resources/messages/ja.json"));
        assert_eq!(ja_core["microfone desligado"], "microfone desligado [ja]");
        assert_eq!(ja_core["Câmera e IDE"], "Câmera e IDE [ja]");
        assert!(!ja_core.contains_key("Texto novo da IDE"), "texto da IDE não vai para o núcleo");
        let ja_ide = read(root.join("crates/aylis-ide/resources/locales/ja.json"));
        assert_eq!(ja_ide["Texto novo da IDE"], "Texto novo da IDE [ja]");
        assert_eq!(ja_ide["Câmera e IDE"], "Câmera e IDE [ja]", "mensagem que a IDE também cita vai para os dois");
        assert!(!ja_ide.contains_key("microfone desligado"));
        assert!(missing_messages(&root).is_empty());
        // De novo: o núcleo não duplica.
        assert_eq!(apply(&root, &table).unwrap().messages, 0);
        assert!(apply(&root, "só uma coluna\n").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn literals_and_screen_texts() {
        let src = r##"
            // "comentário"
            let a = "Salvar como…"; let b = 'a'; let c = '"';
            label(ui, "Placa de vídeo"); set("font_size"); x("src/main.rs");
            let raw = r#"{"json": 1}"#; let f = format!("Form {} criado", n);
        "##;
        let all = literals(src);
        assert!(all.contains(&"Salvar como…".to_string()));
        assert!(!all.iter().any(|s| s.contains("comentário")));
        let screen: Vec<&String> = all.iter().filter(|s| is_screen_text(s)).collect();
        assert_eq!(screen, ["Salvar como…", "Placa de vídeo"]);
    }
}
