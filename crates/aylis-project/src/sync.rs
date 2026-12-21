//! O código em dia com o visual: a cada geração, um handler renomeado no form (o mesmo componente e
//! evento, outro nome) é renomeado no código, com o corpo; os novos entram vazios
//! ([`crate::codegen::generate`]); os que saíram do form ficam no código e aparecem como "sem uso".
//!
//! O estado (as ligações da última geração e os handlers que o código tinha) fica em
//! `code-sync.json`, na pasta do projeto: vai junto para o controle de versão, e a renomeação vale
//! em qualquer máquina.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Project;
use crate::codegen::{form_handlers, is_event_key};

/// O arquivo do estado, na pasta do projeto.
pub const FILE: &str = "code-sync.json";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SyncState {
    /// `frmCalculadora/btn7.on_click` → `tecla_click`, como estava na última geração.
    #[serde(default)]
    pub bindings: BTreeMap<String, String>,
    /// Os handlers (`frmCalculadora.tecla_click`) que tinham função no código na última geração.
    #[serde(default)]
    pub handlers: BTreeSet<String>,
}

pub fn load(project: &Project) -> SyncState {
    std::fs::read_to_string(project.dir().join(FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save(project: &Project, state: &SyncState) -> Result<(), String> {
    let text = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    let path = project.dir().join(FILE);
    if std::fs::read_to_string(&path).is_ok_and(|t| t.trim_end() == text) {
        return Ok(());
    }
    std::fs::write(&path, text + "\n").map_err(|e| format!("não consegui gravar {}: {e}", path.display()))
}

/// Um form do projeto como o código o vê.
struct FormInfo {
    /// O nome (`frmCalculadora`).
    form: String,
    handlers: Vec<String>,
    /// `componente.evento` → handler (o form inteiro é `frmX.on_show`).
    bindings: Vec<(String, String)>,
}

/// Os forms do projeto, ou só `only` (o F12 de um form não relê os outros: no ERP de 1009 forms,
/// ler todos custava meio segundo por passo).
fn forms_in(project: &Project, only: Option<&[String]>) -> Result<Vec<FormInfo>, String> {
    let mut out = Vec::new();
    let mut files = crate::FormFiles::default();
    for entry in project.forms.iter().filter(|e| only.is_none_or(|o| o.iter().any(|n| e.name.eq_ignore_ascii_case(n)))) {
        let mut info = FormInfo { form: entry.name.clone(), handlers: Vec::new(), bindings: Vec::new() };
        for (_, layout) in project.read_entry_variants(entry, &mut files)? {
            let (form, handlers) = form_handlers(&layout)?;
            info.form = form;
            for h in handlers {
                if !info.handlers.contains(&h) {
                    info.handlers.push(h);
                }
            }
            let doc: Value = serde_json::from_str(layout.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
            walk(doc.get("root").unwrap_or(&doc), &mut info.bindings, &mut Vec::new());
        }
        out.push(info);
    }
    Ok(out)
}

pub(crate) fn walk(node: &Value, bindings: &mut Vec<(String, String)>, components: &mut Vec<String>) {
    let Some(obj) = node.as_object() else { return };
    let name = obj.get("name").and_then(Value::as_str).unwrap_or_default();
    if !name.is_empty() && !components.iter().any(|c| c == name) {
        components.push(name.to_string());
    }
    for (key, value) in obj {
        if let (true, Some(handler)) = (is_event_key(key), value.as_str()) {
            if !handler.is_empty() && !name.is_empty() {
                let k = format!("{name}.{key}");
                if !bindings.iter().any(|(b, _)| *b == k) {
                    bindings.push((k, handler.to_string()));
                }
            }
        }
    }
    if let Some(children) = obj.get("children").and_then(Value::as_array) {
        for child in children {
            walk(child, bindings, components);
        }
    }
}

/// Os handlers do form `form` que a geração não deve recriar: os que já estavam no código na
/// última geração (o usuário apagou a função) e cujas ligações no form são as mesmas de então. Um
/// evento ligado agora (uma ligação nova) ganha a função vazia; um handler citado e apagado é erro
/// da verificação, que leva ao lugar (decidido pelo autor em 08/11: avisar, não recriar).
pub fn removed_handlers(state: &SyncState, form: &str, bindings: &[(String, String)]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (_, handler) in bindings {
        if out.contains(handler) || !state.handlers.contains(&key(form, handler)) {
            continue;
        }
        let linked_before = bindings.iter().filter(|(_, h)| h == handler).all(|(b, h)| state.bindings.get(&format!("{form}/{b}")) == Some(h));
        if linked_before {
            out.push(handler.clone());
        }
    }
    out
}

/// O arquivo de eventos de um form.
fn source(project: &Project, form: &str) -> Option<PathBuf> {
    crate::codegen::form_source(project, form)
}

/// O último registro: a marca ([`crate::FileStamp`]) do arquivo de código de cada form, como
/// estava ao registrar.
fn record_marker(project: &Project) -> PathBuf {
    project.code_dir().join("generated/components/recorded")
}

/// As marcas de agora dos arquivos de código de todos os forms.
fn source_stamps(project: &Project) -> BTreeMap<String, crate::FileStamp> {
    let mut files = crate::FormFiles::default();
    let mut out = BTreeMap::new();
    for entry in &project.forms {
        if let Some(stamp) = files.stamp(&crate::codegen::entry_source(project, entry)) {
            out.insert(entry.name.clone(), stamp);
        }
    }
    out
}

/// Os forms cujo código mudou depois do último registro: o registro só precisa relê-los (e aos
/// forms que mudaram). `None`: sem registro ainda, todos. "Mudou" é a marca ser outra que a
/// registrada (gravado no mesmo milissegundo do registro também conta).
pub fn changed_since_record(project: &Project) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(record_marker(project)).ok()?;
    let recorded: BTreeMap<String, crate::FileStamp> = serde_json::from_str(&text).ok()?;
    let now = source_stamps(project);
    Some(project.forms.iter().filter(|e| now.get(&e.name) != recorded.get(&e.name)).map(|e| e.name.clone()).collect())
}

/// O texto que marca a definição de um handler no arquivo.
fn marker(handler: &str) -> String {
    format!("fn {handler}(")
}

/// Onde está a definição de um handler (`marker`, como `fn salvar_click(`) no texto do arquivo: só
/// a de verdade, fora de comentários e strings, e não no meio de outro nome (G22 do Tabernáculo).
pub fn find_marker(text: &str, marker: &str) -> Option<usize> {
    let marker = marker.trim_end_matches(" {").trim_end();
    if marker.is_empty() {
        return None;
    }
    crate::codegen::find_in_code(text, marker, 0)
}

/// O corpo de um handler no texto do arquivo (sem a linha da definição), até a chave que fecha (as
/// de dentro de strings, caracteres e comentários não contam), ou `None` se ele não está lá.
pub fn body(text: &str, marker: &str) -> Option<String> {
    let rest = &text[find_marker(text, marker)?..];
    let open = crate::codegen::find_in_code(rest, "{", 0)?;
    Some(match crate::codegen::matching_brace(rest, open) {
        Some(close) => rest[open + 1..close].to_string(),
        None => rest[open + 1..].to_string(),
    })
}

fn key(form: &str, handler: &str) -> String {
    format!("{form}.{handler}")
}

/// Troca as ocorrências do identificador `old` por `new` (palavra inteira).
fn rename_identifier(text: &str, old: &str, new: &str) -> String {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(old) {
        let before = rest[..i].chars().next_back();
        let after = rest[i + old.len()..].chars().next();
        out.push_str(&rest[..i]);
        if before.is_some_and(ident) || after.is_some_and(ident) {
            out.push_str(old);
        } else {
            out.push_str(new);
        }
        rest = &rest[i + old.len()..];
    }
    out.push_str(rest);
    out
}

/// Antes de gerar: os handlers renomeados no form (o mesmo componente e evento com outro nome) são
/// renomeados no código, com o corpo.
pub fn apply_renames(project: &Project) -> Result<(), String> {
    apply_renames_in(project, None)
}

/// O [`apply_renames`] só dos forms `only` (`None`: todos): os que mudaram desde a última
/// geração (renomear muda o form).
pub fn apply_renames_in(project: &Project, only: Option<&[String]>) -> Result<(), String> {
    let mut state = load(project);
    if state.bindings.is_empty() {
        return Ok(());
    }
    let mut changed = false;
    for info in forms_in(project, only)? {
        let Some(path) = source(project, &info.form) else { continue };
        let Ok(mut text) = std::fs::read_to_string(&path) else { continue };
        let original = text.clone();
        for (binding, new) in &info.bindings {
            let Some(old) = state.bindings.get(&format!("{}/{binding}", info.form)).cloned() else { continue };
            // Outro componente ainda usa o nome antigo: não é renomeação.
            if old == *new || info.handlers.contains(&old) {
                continue;
            }
            let (has_old, has_new) = (find_marker(&text, &marker(&old)).is_some(), find_marker(&text, &marker(new)).is_some());
            match (has_old, has_new) {
                (true, false) => text = rename_identifier(&text, &old, new),
                // Já renomeada à mão no fonte (e depois no form): o texto fica.
                (false, true) => {}
                _ => continue,
            }
            if state.handlers.remove(&key(&info.form, &old)) {
                state.handlers.insert(key(&info.form, new));
            }
            changed = true;
        }
        if text != original {
            std::fs::write(&path, text).map_err(|e| format!("não consegui gravar {}: {e}", path.display()))?;
        }
    }
    if changed {
        save(project, &state)?;
    }
    Ok(())
}

/// Depois de gerar: anota as ligações de cada form e os handlers que o código tem.
pub fn record(project: &Project) -> Result<(), String> {
    record_in(project, None)
}

/// O [`record`] só dos forms `only` (`None`: todos): as ligações dos outros forms ficam como
/// estão.
pub fn record_in(project: &Project, only: Option<&[String]>) -> Result<(), String> {
    let mut state = load(project);
    let forms = forms_in(project, only)?;
    if only.is_none() {
        state.bindings.clear();
    }
    for info in &forms {
        // As ligações e os handlers deste form são refeitos.
        let (bindings_prefix, handlers_prefix) = (format!("{}/", info.form), format!("{}.", info.form));
        state.bindings.retain(|k, _| !k.starts_with(&bindings_prefix));
        for (b, h) in &info.bindings {
            state.bindings.insert(format!("{}/{b}", info.form), h.clone());
        }
        let text = source(project, &info.form).and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        // O que saiu do form e também do código (a função apagada à mão): nada mais a acompanhar.
        // A que saiu do form e continua no código fica (aparece "sem uso").
        state.handlers.retain(|k| k.strip_prefix(&handlers_prefix).is_none_or(|h| body(&text, &marker(h)).is_some()));
        for handler in &info.handlers {
            if body(&text, &marker(handler)).is_some() {
                state.handlers.insert(key(&info.form, handler));
            }
        }
    }
    if only.is_none() {
        let names: BTreeSet<&str> = forms.iter().map(|f| f.form.as_str()).collect();
        state.handlers.retain(|k| k.split_once('.').is_some_and(|(form, _)| names.contains(form)));
    }
    save(project, &state)?;
    let marker = record_marker(project);
    if let Some(dir) = marker.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    // As marcas depois do registro (o que a geração escreveu já está nelas). Só alguns forms
    // (o F12): só as deles mudam; um arquivo de outro form mexido continua aparecendo.
    let now = source_stamps(project);
    let stamps = match only {
        None => now,
        Some(names) => {
            let mut kept: BTreeMap<String, crate::FileStamp> =
                std::fs::read_to_string(&marker).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            for name in names {
                match now.get(name) {
                    Some(stamp) => kept.insert(name.clone(), *stamp),
                    None => kept.remove(name),
                };
            }
            kept
        }
    };
    let stamps = serde_json::to_string_pretty(&stamps).map_err(|e| e.to_string())?;
    // Igual ao que está gravado: não regrava (cada geração mudava o arquivo; G17).
    if std::fs::read_to_string(&marker).is_ok_and(|t| t == stamps) {
        return Ok(());
    }
    std::fs::write(&marker, stamps).map_err(|e| format!("não consegui gravar {}: {e}", marker.display()))
}

/// Onde está a função de um handler: o arquivo e a linha (1 se a função ainda não existe no
/// arquivo).
pub fn handler_location(project: &Project, form: &str, handler: &str) -> Option<(PathBuf, usize)> {
    project.form(form)?;
    let file = source(project, form)?;
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    // A função de verdade, e não uma cópia comentada acima dela.
    let at = find_marker(&text, &marker(handler));
    let line = at.map_or(1, |i| text[..i].matches('\n').count() + 1);
    Some((file, line))
}

/// O [`handler_location`] de vários handlers do mesmo form, lendo o arquivo uma vez: o arquivo
/// e a linha de cada um (`None`: não está no código).
pub fn handler_lines(project: &Project, form: &str, handlers: &[String]) -> Option<(PathBuf, Vec<Option<usize>>)> {
    project.form(form)?;
    let file = source(project, form)?;
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let lines = handlers.iter().map(|handler| find_marker(&text, &marker(handler)).map(|i| text[..i].matches('\n').count() + 1)).collect();
    Some((file, lines))
}

/// O handler está no código `text` (o arquivo de eventos do form): quem confere vários lê o
/// arquivo uma vez.
pub fn handler_in(handler: &str, text: &str) -> bool {
    body(text, &marker(handler)).is_some()
}

/// O handler tem função no código do form? `None` se o arquivo do form não existe.
pub fn handler_defined(project: &Project, form: &str, handler: &str) -> Option<bool> {
    let text = std::fs::read_to_string(source(project, form)?).ok()?;
    Some(handler_in(handler, &text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bodies_and_renames() {
        let rust = "pub fn a(ui: &mut Ui) {\n    if x { y(); }\n}\n\npub fn b() {\n}\n";
        assert_eq!(body(rust, "fn a(").unwrap().trim(), "if x { y(); }");
        assert_eq!(body(rust, "fn b(").unwrap().trim(), "");
        assert_eq!(body("// fn c() { }\n", "fn c("), None, "o comentado não conta");
        assert_eq!(rename_identifier("salvar_click(); salvar_click_x(); a.salvar_click", "salvar_click", "gravar_click"), "gravar_click(); salvar_click_x(); a.gravar_click");
    }
}
