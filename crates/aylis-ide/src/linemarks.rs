//! As marcas da execução no editor (item 38, 3d e 4c): na calha, as linhas que rodaram ou não
//! no último "Executar com cobertura"; no fim da linha de cada handler, quantas vezes rodou e
//! quanto levou (o Profiler) ou só quantas vezes (a gravação de uso aberta por último). Ficam
//! guardadas por arquivo: o fonte aberto depois também mostra ([`apply`], ao abrir a aba). No
//! editor, andam com as linhas inseridas e apagadas e saem da linha editada, e o guardado aqui
//! acompanha ([`attach`]).

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use aylis_controls::{LineMark, Memo};
use aylis_core::{ComponentId, Ui};

use crate::state::Shared;

#[derive(Default)]
struct Marks {
    /// Por arquivo (o caminho do `debugger::norm`, o mesmo das abas do editor).
    coverage: HashMap<PathBuf, Vec<(usize, LineMark)>>,
    notes: HashMap<PathBuf, Vec<(usize, String)>>,
}

thread_local! {
    static MARKS: RefCell<Marks> = RefCell::new(Marks::default());
}

/// O que se sabe de um handler (`Form.handler`): quantas vezes rodou e, do Profiler, o tempo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HandlerStat {
    pub count: u64,
    pub mean_ms: Option<f64>,
    pub max_ms: Option<f64>,
}

/// O texto ao lado do handler: `3× · 1,25 ms (máx. 4,10 ms)`, ou só `3×` (da gravação).
pub fn note_text(ui: &Ui, stat: &HandlerStat) -> String {
    match (stat.mean_ms, stat.max_ms) {
        (Some(mean), Some(max)) => ui
            .tr("{0}× · {1} ms (máx. {2} ms)")
            .replace("{0}", &stat.count.to_string())
            .replace("{1}", &ms_text(mean))
            .replace("{2}", &ms_text(max)),
        (Some(mean), None) => format!("{}× · {} ms", stat.count, ms_text(mean)),
        _ => format!("{}×", stat.count),
    }
}

/// Milissegundos com as casas que importam (0,05 · 2,3 · 140).
pub fn ms_text(ms: f64) -> String {
    if ms >= 100.0 {
        format!("{ms:.0}")
    } else if ms >= 10.0 {
        format!("{ms:.1}")
    } else {
        format!("{ms:.2}")
    }
}

/// Os handlers de uma gravação de uso (`.aylisrec`): quantas vezes cada um rodou, pelo form do
/// componente que disparou (`frmX.btnOk` → `frmX`).
pub fn handler_counts(entries: &[serde_json::Value]) -> BTreeMap<String, HandlerStat> {
    let mut out: BTreeMap<String, HandlerStat> = BTreeMap::new();
    for e in entries.iter().filter(|e| e["type"] == "event") {
        let Some(handler) = e["handler"].as_str().filter(|h| !h.is_empty()) else { continue };
        let Some(form) = event_form(e) else { continue };
        out.entry(format!("{form}.{handler}")).or_default().count += 1;
    }
    out
}

/// O form do componente de um acontecimento da gravação (o começo do caminho dele).
pub fn event_form(entry: &serde_json::Value) -> Option<String> {
    let path = entry["component"].as_str()?;
    path.split(['.', '/']).next().filter(|f| !f.is_empty() && !f.contains('[')).map(str::to_string)
}

/// Põe ao lado de cada handler do projeto o que se sabe dele (`Form.handler` → números), no
/// lugar das notas de antes. Com `keep_if_none`, uma lista que não acha nenhum handler no
/// código (a gravação de outro app) não apaga as de antes. Devolve quantos achou.
pub fn set_handler_stats(ui: &mut Ui, state: &Shared, stats: &BTreeMap<String, HandlerStat>, keep_if_none: bool) -> usize {
    let Some(project) = state.borrow().project.clone() else { return 0 };
    let mut by_form: BTreeMap<&str, Vec<(&str, &HandlerStat)>> = BTreeMap::new();
    for (name, stat) in stats {
        if let Some((form, handler)) = name.split_once('.') {
            by_form.entry(form).or_default().push((handler, stat));
        }
    }
    let mut notes: HashMap<PathBuf, Vec<(usize, String)>> = HashMap::new();
    let mut found = 0;
    // Um arquivo lido por form (`handler_lines`), só dos forms que aparecem.
    for (form, list) in by_form {
        let handlers: Vec<String> = list.iter().map(|(h, _)| h.to_string()).collect();
        let Some((file, lines)) = aylis_project::sync::handler_lines(&project, project.language, form, &handlers) else { continue };
        let file = crate::debugger::norm(&file);
        for ((_, stat), line) in list.iter().zip(lines) {
            if let Some(line) = line {
                notes.entry(file.clone()).or_default().push((line, note_text(ui, stat)));
                found += 1;
            }
        }
    }
    if found == 0 && keep_if_none {
        return 0;
    }
    let old: Vec<PathBuf> = MARKS.with(|m| std::mem::replace(&mut m.borrow_mut().notes, notes.clone()).into_keys().collect());
    for file in old.iter().filter(|f| !notes.contains_key(*f)) {
        crate::codewindow::update(ui, file, |m| m.set_line_notes(Vec::new()));
    }
    for (file, list) in notes {
        crate::codewindow::update(ui, &file, |m| m.set_line_notes(list));
    }
    found
}

/// Mostra a cobertura por linha (a do `aylis_tools::line_coverage`) na calha dos fontes, no
/// lugar da de antes.
pub fn set_coverage(ui: &mut Ui, report: &aylis_tools::line_coverage::Report) {
    let marks: HashMap<PathBuf, Vec<(usize, LineMark)>> = report
        .iter()
        .map(|(file, lines)| {
            let marks = lines.iter().map(|(&n, &count)| (n as usize, if count > 0 { LineMark::Hit } else { LineMark::Missed })).collect();
            (crate::debugger::norm(file), marks)
        })
        .collect();
    let old: Vec<PathBuf> = MARKS.with(|m| std::mem::replace(&mut m.borrow_mut().coverage, marks.clone()).into_keys().collect());
    for file in old.iter().filter(|f| !marks.contains_key(*f)) {
        crate::codewindow::update(ui, file, |m| m.set_line_marks(Vec::new()));
    }
    for (file, list) in marks {
        crate::codewindow::update(ui, &file, |m| m.set_line_marks(list));
    }
}

/// Tira as marcas (a cobertura e as notas dos handlers) de todos os fontes.
pub fn clear(ui: &mut Ui) {
    let (coverage, notes) = MARKS.with(|m| {
        let mut m = m.borrow_mut();
        (std::mem::take(&mut m.coverage), std::mem::take(&mut m.notes))
    });
    for file in coverage.keys() {
        crate::codewindow::update(ui, file, |m| m.set_line_marks(Vec::new()));
    }
    for file in notes.keys() {
        crate::codewindow::update(ui, file, |m| m.set_line_notes(Vec::new()));
    }
}

/// As marcas guardadas do arquivo no editor que acabou de abrir (`file` já normalizado, como
/// nas abas).
pub fn apply(file: &Path, memo: &mut Memo) {
    MARKS.with(|m| {
        let m = m.borrow();
        if let Some(marks) = m.coverage.get(file) {
            memo.set_line_marks(marks.iter().copied());
        }
        if let Some(notes) = m.notes.get(file) {
            memo.set_line_notes(notes.clone());
        }
    });
}

/// Liga o editor que acabou de abrir (`file` normalizado, como nas abas): quando a cobertura e
/// as notas andam com as linhas inseridas e apagadas, ou saem da linha editada, o `Memo` avisa
/// (`on_line_marks_change`) e o que fica guardado aqui passa a ser o dele (o fonte reaberto
/// mostra as marcas onde as linhas estão agora). Decidido em 08/12.
pub fn attach(ui: &mut Ui, memo: ComponentId, file: &Path) {
    let file = file.to_path_buf();
    ui.on(memo, "on_line_marks_change", move |ui, _, _| store_from(ui, memo, &file));
}

/// Depois de uma edição pelo código, que não passa pelo evento (o `edit_code` do MCP, o
/// Substituir da pesquisa, o salvar): guarda as marcas do editor se elas andaram.
pub fn sync(ui: &mut Ui, memo: ComponentId, file: &Path) {
    if ui.get_mut::<Memo>(memo).is_some_and(|m| m.take_line_marks_moved()) {
        store_from(ui, memo, &crate::debugger::norm(file));
    }
}

/// O que o editor `memo` tem de cobertura e notas passa a ser o guardado de `file`.
fn store_from(ui: &Ui, memo: ComponentId, file: &Path) {
    let Some(m) = ui.get::<Memo>(memo) else { return };
    let (coverage, notes) = (m.line_marks(), m.line_notes().to_vec());
    MARKS.with(|all| {
        let mut all = all.borrow_mut();
        if coverage.is_empty() {
            all.coverage.remove(file);
        } else {
            all.coverage.insert(file.to_path_buf(), coverage);
        }
        if notes.is_empty() {
            all.notes.remove(file);
        } else {
            all.notes.insert(file.to_path_buf(), notes);
        }
    });
}

/// O que há de marca no arquivo (os testes e o MCP).
pub fn marks_of(file: &Path) -> (Vec<(usize, LineMark)>, Vec<(usize, String)>) {
    let file = crate::debugger::norm(file);
    MARKS.with(|m| {
        let m = m.borrow();
        (m.coverage.get(&file).cloned().unwrap_or_default(), m.notes.get(&file).cloned().unwrap_or_default())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_recording_counts_each_handler_by_the_form_of_the_component() {
        let entries = vec![
            json!({ "type": "event", "event": "on_click", "component": "frmCalc.btnIgual", "handler": "btnIgualClick" }),
            json!({ "type": "event", "event": "on_click", "component": "frmCalc.btnIgual", "handler": "btnIgualClick" }),
            json!({ "type": "event", "event": "on_change", "component": "frmCalc/Panel[0]", "handler": "edtChange" }),
            json!({ "type": "event", "event": "on_click", "component": "frmCalc.btnSem" }),
            json!({ "type": "pointer_down", "target": "frmCalc.btnIgual" }),
        ];
        let counts = handler_counts(&entries);
        assert_eq!(counts["frmCalc.btnIgualClick"].count, 2);
        assert_eq!(counts["frmCalc.edtChange"].count, 1);
        assert_eq!(counts.len(), 2, "{counts:?}");
    }

    #[test]
    fn the_note_has_the_count_and_the_time() {
        let ui = Ui::new();
        assert_eq!(note_text(&ui, &HandlerStat { count: 3, mean_ms: None, max_ms: None }), "3×");
        assert_eq!(note_text(&ui, &HandlerStat { count: 3, mean_ms: Some(1.25), max_ms: Some(140.4) }), "3× · 1.25 ms (máx. 140 ms)");
        assert_eq!(ms_text(12.34), "12.3");
    }
}
