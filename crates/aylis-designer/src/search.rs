//! A procura nos fontes e nos forms de um projeto (o Pesquisar no projeto da IDE, os usos e o
//! renomear), sem janela.

use std::path::{Path, PathBuf};

use aylis_controls::search::SearchOptions;
use serde_json::Value;

/// Pastas que nunca entram (compilação, dependências, ferramentas).
pub const SKIP: [&str; 12] = ["target", "node_modules", "bin", "obj", "build", "dist", "out", ".aylis", "__pycache__", ".git", ".vs", ".idea"];

/// Maior arquivo lido (os maiores são dados, não código).
const MAX_FILE: u64 = 2 * 1024 * 1024;

/// Uma ocorrência num fonte.
#[derive(Clone, Debug, PartialEq)]
pub struct TextHit {
    pub file: PathBuf,
    /// Linha (a partir de 0) e o texto dela.
    pub line: usize,
    pub text: String,
    /// Onde, em bytes do arquivo (para substituir).
    pub byte_start: usize,
    pub byte_end: usize,
    /// A troca já decidida (a do servidor de linguagem, no renomear): o "Substituir" põe este
    /// texto no trecho, sem procurar de novo. `None`: a troca da busca.
    pub replace_with: Option<String>,
}

/// Uma ocorrência num form: o componente, a propriedade e o valor.
#[derive(Clone, Debug, PartialEq)]
pub struct FormHit {
    pub form: String,
    pub file: PathBuf,
    pub component: String,
    /// `name` (o próprio nome), uma propriedade ou um evento (`on_click`).
    pub property: String,
    pub value: String,
}

/// O que a procura achou.
#[derive(Clone, Debug, Default)]
pub struct Results {
    pub text: Vec<TextHit>,
    pub forms: Vec<FormHit>,
    pub files: usize,
}

/// Um padrão de arquivos (`*.rs`, `src/**/*.ts`, `forms/`) como expressão: sem `/` vale para o
/// nome ou qualquer pasta do caminho.
fn glob_matches(pattern: &str, rel: &str) -> bool {
    let pattern = pattern.trim().trim_start_matches("./").trim_end_matches('/');
    if pattern.is_empty() {
        return false;
    }
    let mut re = String::from("^");
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' if chars.peek() == Some(&'*') => {
                chars.next();
                if chars.peek() == Some(&'/') {
                    chars.next();
                    re.push_str("(?:.*/)?");
                } else {
                    re.push_str(".*");
                }
            }
            '*' => re.push_str("[^/]*"),
            '?' => re.push_str("[^/]"),
            c => re.push_str(&regex_escape(c)),
        }
    }
    re.push('$');
    let Ok(re) = regex_lite(&re) else { return false };
    if pattern.contains('/') {
        // Também vale para o que está dentro (`src` pega `src/main.rs`).
        re.is_match(rel) || rel.split('/').scan(String::new(), |acc, part| {
            if !acc.is_empty() {
                acc.push('/');
            }
            acc.push_str(part);
            Some(acc.clone())
        }).any(|prefix| re.is_match(&prefix))
    } else {
        rel.split('/').any(|part| re.is_match(part))
    }
}

fn regex_escape(c: char) -> String {
    let mut s = String::new();
    if "\\.+()[]{}^$|".contains(c) {
        s.push('\\');
    }
    s.push(c);
    s
}

fn regex_lite(pattern: &str) -> Result<RegexMatcher, String> {
    // O mesmo regex do localizar (sem diferenciar maiúsculas: Windows e macOS não diferenciam
    // nomes de arquivo).
    let o = SearchOptions { query: pattern.to_string(), regex: true, ..Default::default() };
    o.find_all("").map(|_| RegexMatcher(o))
}

struct RegexMatcher(SearchOptions);

impl RegexMatcher {
    fn is_match(&self, text: &str) -> bool {
        // Ancorado nas duas pontas (^...$): achou = casou tudo.
        self.0.find_all(text).is_ok_and(|f| f.iter().any(|m| m.byte_start == 0 && m.byte_end == text.len()))
    }
}

/// Os padrões de uma lista separada por vírgulas.
fn patterns(text: &str) -> Vec<String> {
    text.split(',').map(str::trim).filter(|p| !p.is_empty()).map(str::to_string).collect()
}

/// As linhas do `.gitignore` do projeto que dá para seguir (sem `!` e sem comentários).
fn gitignore(root: &Path) -> Vec<String> {
    std::fs::read_to_string(root.join(".gitignore"))
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('!'))
        .map(|l| l.trim_start_matches('/').to_string())
        .collect()
}

/// Os fontes do projeto a procurar: os arquivos de texto, fora as pastas puladas, o
/// `.gitignore`, os forms (que entram à parte) e o que `exclude` pede; só o que `include` pede,
/// se pede algo.
pub fn files(root: &Path, include: &str, exclude: &str, forms: &[PathBuf]) -> Vec<PathBuf> {
    let (include, mut exclude) = (patterns(include), patterns(exclude));
    exclude.extend(gitignore(root));
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let path = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            let rel = path.strip_prefix(root).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
            if exclude.iter().any(|p| glob_matches(p, &rel)) {
                continue;
            }
            if path.is_dir() {
                if !SKIP.contains(&name.as_str()) {
                    stack.push(path);
                }
                continue;
            }
            // O `code-sync.json` é da própria IDE (os handlers ligados nos forms): um nome
            // de componente nele não é um uso (aparecia na pesquisa depois de um renomear).
            if forms.contains(&path) || name == aylis_project::sync::FILE || e.metadata().is_ok_and(|m| m.len() > MAX_FILE) {
                continue;
            }
            if !include.is_empty() && !include.iter().any(|p| glob_matches(p, &rel)) {
                continue;
            }
            out.push(path);
        }
    }
    out.sort();
    out
}

/// Procura nos fontes e nos forms. Erro: a expressão não é válida.
pub fn search(options: &SearchOptions, files: &[PathBuf], forms: &[(String, PathBuf)]) -> Result<Results, String> {
    search_with(options, files, forms, &std::collections::HashMap::new())
}

/// Como [`search`], com o texto dos forms abertos na IDE (`open`, pelo arquivo): o que está na
/// memória vale, não o disco (depois de um renomear, o form não salvo ainda tinha o nome antigo
/// no disco, e a pesquisa mostrava achados que não existiam; conferência de 08/11).
pub fn search_with(options: &SearchOptions, files: &[PathBuf], forms: &[(String, PathBuf)], open: &std::collections::HashMap<PathBuf, String>) -> Result<Results, String> {
    options.find_all("")?; // a expressão vale?
    let mut results = Results { files: files.len(), ..Default::default() };
    for file in files {
        let Ok(bytes) = std::fs::read(file) else { continue };
        // Binário (um NUL no começo): não é fonte.
        if bytes.iter().take(8000).any(|&b| b == 0) {
            continue;
        }
        let Ok(text) = String::from_utf8(bytes) else { continue };
        let found = options.find_all(&text)?;
        if found.is_empty() {
            continue;
        }
        // A linha de cada ocorrência, andando junto.
        let mut line = 0;
        let mut at = 0;
        for f in found {
            line += text[at..f.byte_start].matches('\n').count();
            at = f.byte_start;
            let start = text[..f.byte_start].rfind('\n').map_or(0, |i| i + 1);
            let end = text[f.byte_start..].find('\n').map_or(text.len(), |i| f.byte_start + i);
            results.text.push(TextHit { file: file.clone(), line, text: text[start..end].trim_end_matches('\r').to_string(), byte_start: f.byte_start, byte_end: f.byte_end, replace_with: None });
        }
    }
    for (form, file) in forms {
        let Some(text) = open.get(file).cloned().or_else(|| std::fs::read_to_string(file).ok()) else { continue };
        let Ok(json) = serde_json::from_str::<Value>(&text) else { continue };
        walk_form(&json["root"], form, file, options, &mut results.forms);
    }
    Ok(results)
}

/// Os componentes do form e o que cada um tem que casa (o nome, os textos e os eventos).
fn walk_form(node: &Value, form: &str, file: &Path, options: &SearchOptions, out: &mut Vec<FormHit>) {
    let Some(map) = node.as_object() else { return };
    let component = map.get("name").and_then(Value::as_str).unwrap_or(form).to_string();
    for (key, value) in map {
        if key == "children" || key == "class" {
            continue;
        }
        let shown = match value {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            Value::Bool(b) => b.to_string(),
            _ => continue,
        };
        if options.find_all(&shown).is_ok_and(|f| !f.is_empty()) {
            out.push(FormHit { form: form.to_string(), file: file.to_path_buf(), component: component.clone(), property: key.clone(), value: shown });
        }
    }
    if let Some(children) = map.get("children").and_then(Value::as_array) {
        for child in children {
            walk_form(child, form, file, options, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O form aberto vale pela memória (o disco ainda tem o nome antigo antes de salvar), e o
    /// `code-sync.json` da IDE não entra na pesquisa.
    #[test]
    fn open_forms_are_searched_in_memory_and_the_sync_file_is_skipped() {
        let dir = std::env::temp_dir().join(format!("aylis-pesquisa-memoria-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("forms")).unwrap();
        let form = dir.join("forms/principal.json");
        std::fs::write(&form, r#"{ "aylis": 1, "root": { "class": "Form", "name": "frmPrincipal", "children": [ { "class": "ClientDataSet", "name": "cdsPedidos" } ] } }"#).unwrap();
        std::fs::write(dir.join("code-sync.json"), r#"{ "components": ["cdsPedidos"] }"#).unwrap();
        let options = SearchOptions { query: "cdsPedidos".into(), case: true, whole: true, regex: false, preserve_case: false };
        let forms = vec![("frmPrincipal".to_string(), form.clone())];
        let list = files(&dir, "", "", &[form.clone()]);
        assert!(list.iter().all(|f| !f.ends_with("code-sync.json")), "{list:?}");
        assert_eq!(search(&options, &list, &forms).unwrap().forms.len(), 1, "do disco");
        let open = std::collections::HashMap::from([(form.clone(), r#"{ "aylis": 1, "root": { "class": "Form", "name": "frmPrincipal", "children": [ { "class": "ClientDataSet", "name": "cdsVendas" } ] } }"#.to_string())]);
        assert!(search_with(&options, &list, &forms, &open).unwrap().forms.is_empty(), "da memória: já renomeado");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn glob_patterns() {
        assert!(glob_matches("*.rs", "src/main.rs"));
        assert!(!glob_matches("*.rs", "src/main.ts"));
        assert!(glob_matches("src/**", "src/forms/a.rs"));
        assert!(glob_matches("src/**/*.rs", "src/forms/a.rs"));
        assert!(glob_matches("src/**/*.rs", "src/a.rs"));
        assert!(glob_matches("target", "rust/target/debug/x"));
        assert!(glob_matches("testes/", "testes/a.rs"));
        assert!(!glob_matches("src/**/*.rs", "lib/a.rs"));
    }

    /// No código (fora `target` e o `.gitignore`) e nos forms: o nome, o texto e o handler.
    #[test]
    fn searches_sources_and_forms() {
        let dir = std::env::temp_dir().join(format!("aylis-pesquisa-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::create_dir_all(dir.join("target")).unwrap();
        std::fs::create_dir_all(dir.join("forms")).unwrap();
        std::fs::create_dir_all(dir.join("gerado")).unwrap();
        std::fs::write(dir.join("src").join("main.rs"), "fn salvar() {}\n// Salvar tudo\nfn outro() {}\n").unwrap();
        std::fs::write(dir.join("target").join("x.rs"), "salvar").unwrap();
        std::fs::write(dir.join("gerado").join("y.rs"), "salvar").unwrap();
        std::fs::write(dir.join(".gitignore"), "gerado/\n").unwrap();
        let form = dir.join("forms").join("principal.json");
        std::fs::write(&form, r#"{"root":{"class":"Form","name":"frmPrincipal","children":[{"class":"Button","name":"btnSalvar","text":"Salvar","on_click":"salvar_click"}]}}"#).unwrap();
        let list = files(&dir, "", "", std::slice::from_ref(&form));
        // O `.gitignore` também é texto do projeto (como no VS Code); `target` e `gerado/`, não.
        assert_eq!(list, vec![dir.join(".gitignore"), dir.join("src").join("main.rs")]);
        let r = search(&SearchOptions::new("salvar"), &list, &[("frmPrincipal".into(), form.clone())]).unwrap();
        assert_eq!(r.text.iter().map(|h| h.line).collect::<Vec<_>>(), vec![0, 1]);
        let mut props: Vec<&str> = r.forms.iter().map(|h| h.property.as_str()).collect();
        props.sort_unstable();
        assert_eq!(props, vec!["name", "on_click", "text"]);
        assert!(files(&dir, "*.ts", "", &[]).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
