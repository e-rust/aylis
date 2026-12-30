//! Pesquisar no projeto (Ctrl+Shift+F), como no VS Code: o texto (ou a expressão regular) em
//! todos os fontes do projeto, com as opções do localizar, os arquivos a incluir e a excluir
//! (`src/**/*.rs`, `*.json`) e, à parte, nos forms (o nome dos componentes, os textos, os
//! handlers e os valores das propriedades). Os resultados vêm numa árvore por arquivo; o clique
//! abre o código na linha ou o form no designer com o componente escolhido e a propriedade em
//! destaque. Substituir troca só os marcados (☑, o espaço alterna); nos arquivos abertos vai pelo
//! desfazer do editor ou do designer, nos fechados o "Desfazer a substituição" volta o conteúdo.
//!
//! A procura roda numa thread (não trava a IDE); `target`, `node_modules`, `dist`, `.git` e o
//! que o `.gitignore` do projeto lista ficam de fora.

use std::cell::RefCell;
use std::path::PathBuf;

use aylis_controls::search::SearchOptions;
use aylis_controls::{Button, CheckBox, Edit, Form, Label, Layout, TreeNode, TreeView};
use aylis_core::{Align, ComponentId, EventArgs, Key, Ui};
use serde_json::Value;

pub use aylis_designer::search::{FormHit, Results, SKIP, TextHit, files, search, search_with};

use crate::app::Ids;
use crate::state::Shared;
use crate::widgets::muted;

/// Os forms abertos e alterados, pelo arquivo: o texto da memória (vale no lugar do disco).
pub fn open_forms(state: &Shared) -> std::collections::HashMap<PathBuf, String> {
    let st = state.borrow();
    std::iter::once(&st.doc)
        .chain(st.tabs.iter().flatten())
        .filter(|d| d.modified)
        .filter_map(|d| Some((d.path.clone()?, d.to_json().ok()?)))
        .collect()
}

/// A janela da pesquisa (uma só; Ctrl+Shift+F de novo traz ela para a frente).
struct Window {
    form: ComponentId,
    query: ComponentId,
    replace: ComponentId,
    case: ComponentId,
    whole: ComponentId,
    regex: ComponentId,
    keep_case: ComponentId,
    include: ComponentId,
    exclude: ComponentId,
    status: ComponentId,
    tree: ComponentId,
}

#[derive(Default)]
struct Session {
    window: Option<Window>,
    results: Results,
    options: SearchOptions,
    /// Os resultados desmarcados (☐): `t3` (fonte) e `f2` (form).
    unchecked: std::collections::BTreeSet<String>,
    /// A procura mais nova: uma que termina depois de outra começar é descartada.
    generation: u64,
    /// O conteúdo dos arquivos fechados antes da última substituição (o "Desfazer").
    backup: Vec<(PathBuf, String)>,
}

thread_local! {
    static SESSION: RefCell<Session> = RefCell::new(Session::default());
}

fn checked(ui: &Ui, id: ComponentId) -> bool {
    ui.get_prop(id, "checked").ok().and_then(|v| v.to_bool().ok()).unwrap_or(false)
}

fn text_of(ui: &Ui, id: ComponentId) -> String {
    ui.get::<Edit>(id).map(|e| e.text.clone()).unwrap_or_default()
}

/// Abre a pesquisa (ou traz para a frente); `initial` vai para o campo (a seleção do editor).
pub fn open(ui: &mut Ui, state: &Shared, ids: &Ids, initial: &str) {
    let existing = SESSION.with(|s| s.borrow().window.as_ref().map(|w| (w.form, w.query)));
    if let Some((form, query)) = existing.filter(|(f, _)| ui.is_open(*f)) {
        if !initial.is_empty() {
            let _ = ui.set_prop(query, "text", initial);
        }
        let _ = ui.show(form);
        ui.set_focus(query);
        return;
    }
    let form = ui.add_root(Form::new("Pesquisar no projeto", 760.0, 600.0));
    ui.control_mut(form).unwrap().set_padding(12.0);
    let row = |ui: &mut Ui| {
        let r = ui.add(Layout::default(), form);
        ui.control_mut(r).unwrap().set_align(Align::Top).set_height(34.0).set_margins([0.0, 0.0, 0.0, 6.0]);
        r
    };
    let check = |ui: &mut Ui, parent: ComponentId, text: &str, width: f32, hint: &str| {
        let c = ui.add(CheckBox::new(text), parent);
        ui.control_mut(c).unwrap().set_align(Align::Right).set_width(width);
        let _ = ui.set_prop(c, "hint", hint);
        c
    };
    let edit = |ui: &mut Ui, parent: ComponentId, placeholder: &str| {
        let e = ui.add(Edit::new(""), parent);
        ui.control_mut(e).unwrap().set_align(Align::Client);
        let _ = ui.set_prop(e, "placeholder", placeholder);
        e
    };
    let r1 = row(ui);
    let regex = check(ui, r1, ".*", 52.0, "Expressão regular");
    let whole = check(ui, r1, "Palavra inteira", 130.0, "");
    let case = check(ui, r1, "Aa", 56.0, "Diferenciar maiúsculas");
    let query = edit(ui, r1, "Pesquisar (Enter)");
    let r2 = row(ui);
    let undo = ui.add(Button::new("Desfazer a substituição"), r2);
    ui.control_mut(undo).unwrap().set_align(Align::Right).set_width(180.0).set_style("flat").set_margins([6.0, 0.0, 0.0, 0.0]);
    let apply = ui.add(Button::new("Substituir marcados"), r2);
    ui.control_mut(apply).unwrap().set_align(Align::Right).set_width(160.0).set_margins([6.0, 0.0, 0.0, 0.0]);
    let keep_case = check(ui, r2, "AB", 56.0, "Preservar maiúsculas");
    let replace = edit(ui, r2, "Substituir por (com .*: $1 é o primeiro grupo)");
    let r3 = row(ui);
    let include = edit(ui, r3, "Incluir: *.rs, src/**");
    let exclude = ui.add(Edit::new(""), r3);
    ui.control_mut(exclude).unwrap().set_align(Align::Right).set_width(340.0).set_margins([6.0, 0.0, 0.0, 0.0]);
    let _ = ui.set_prop(exclude, "placeholder", "Excluir: testes/**, *.lock");
    let r4 = row(ui);
    let toggle_all = ui.add(Button::new("Marcar todos"), r4);
    ui.control_mut(toggle_all).unwrap().set_align(Align::Right).set_width(130.0).set_style("flat");
    let status = ui.add(Label::new("Digite e pressione Enter. Espaço marca ou desmarca um resultado."), r4);
    ui.control_mut(status).unwrap().set_align(Align::Client);
    muted(ui, status);
    let tree = ui.add(TreeView::default(), form);
    ui.control_mut(tree).unwrap().set_align(Align::Client);

    SESSION.with(|s| {
        let mut s = s.borrow_mut();
        s.window = Some(Window { form, query, replace, case, whole, regex, keep_case, include, exclude, status, tree });
        s.results = Results::default();
        s.unchecked.clear();
    });

    let ids = *ids;
    for e in [query, include, exclude] {
        let (state, ids) = (state.clone(), ids);
        ui.on(e, "on_key_down", move |ui, _, args| {
            if let EventArgs::Key(k) = args
                && k.key == Key::Enter
            {
                run(ui, &state, &ids);
            }
        });
    }
    for c in [case, whole, regex] {
        let (state, ids) = (state.clone(), ids);
        ui.on(c, "on_change", move |ui, _, _| run(ui, &state, &ids));
    }
    {
        let (state, ids) = (state.clone(), ids);
        ui.on(tree, "on_change", move |ui, _, _| go_to_selected(ui, &state, &ids));
    }
    // O clique (também num resultado já escolhido) leva ao lugar; o duplo clique, também, e
    // traz a IDE para a frente, por cima desta janela.
    {
        let (state, ids) = (state.clone(), ids);
        ui.on(tree, "on_click", move |ui, _, _| go_to_selected(ui, &state, &ids));
    }
    {
        let (state, ids) = (state.clone(), ids);
        ui.on(tree, "on_dbl_click", move |ui, _, _| {
            go_to_selected(ui, &state, &ids);
            ui.window_command(ids.form, aylis_core::WindowCommand::Show);
        });
    }
    ui.on(tree, "on_key_down", move |ui, _, args| {
        if let EventArgs::Key(k) = args
            && k.key == Key::Space
        {
            toggle_selected(ui);
        }
    });
    ui.on_click(toggle_all, |ui, _| {
        SESSION.with(|s| {
            let mut s = s.borrow_mut();
            if s.unchecked.is_empty() {
                let all: Vec<String> = (0..s.results.text.len()).map(|i| format!("t{i}")).chain((0..s.results.forms.len()).map(|i| format!("f{i}"))).collect();
                s.unchecked.extend(all);
            } else {
                s.unchecked.clear();
            }
        });
        show(ui);
    });
    {
        let (state, ids) = (state.clone(), ids);
        ui.on_click(apply, move |ui, _| replace_checked(ui, &state, &ids));
    }
    {
        let (state, ids) = (state.clone(), ids);
        ui.on_click(undo, move |ui, _| undo_replace(ui, &state, &ids));
    }
    crate::lang::translate(ui);
    let _ = ui.show(form);
    if !initial.is_empty() {
        let _ = ui.set_prop(query, "text", initial);
        run(ui, state, &ids);
    }
    ui.set_focus(query);
}

/// Mostra um resultado já pronto para substituir (o renomear do item 19): a busca `options`
/// e o substituto `with` nos campos, as ocorrências marcadas e o aviso `status`. O
/// "Substituir" aplica as marcadas; desmarcar tira uma da troca (a prévia).
pub fn show_replace(ui: &mut Ui, state: &Shared, ids: &Ids, options: SearchOptions, with: &str, results: Results, status: &str) {
    open(ui, state, ids, "");
    let Some(w) = SESSION.with(|s| s.borrow().window.as_ref().map(|w| (w.query, w.replace, w.case, w.whole, w.regex, w.keep_case, w.status))) else { return };
    let (query, replace, case, whole, regex, keep_case, label) = w;
    let _ = ui.set_prop(query, "text", options.query.clone());
    let _ = ui.set_prop(replace, "text", with);
    let _ = ui.set_prop(case, "checked", options.case);
    let _ = ui.set_prop(whole, "checked", options.whole);
    let _ = ui.set_prop(regex, "checked", options.regex);
    let _ = ui.set_prop(keep_case, "checked", options.preserve_case);
    SESSION.with(|s| {
        let mut s = s.borrow_mut();
        s.generation += 1;
        s.options = options;
        s.results = results;
        s.unchecked.clear();
    });
    show(ui);
    let _ = ui.set_prop(label, "text", status);
}

/// "Onde é usado" (item 20): procura os usos de `target` numa thread e mostra na janela da
/// pesquisa, com o nome no campo de busca (palavra inteira, para o Substituir valer).
pub fn show_usages(ui: &mut Ui, state: &Shared, ids: &Ids, target: crate::usages::Target) {
    let Some(project) = state.borrow().project.clone() else {
        state.borrow_mut().status = "Abra um projeto para ver onde o componente é usado.".into();
        return;
    };
    open(ui, state, ids, "");
    let Some((query, whole, case, status)) = SESSION.with(|s| s.borrow().window.as_ref().map(|w| (w.query, w.whole, w.case, w.status))) else { return };
    let name = match &target {
        crate::usages::Target::Component { name, .. } | crate::usages::Target::Handler { name } => name.clone(),
        crate::usages::Target::Field { field, .. } => field.clone(),
    };
    let _ = ui.set_prop(query, "text", name);
    let _ = ui.set_prop(whole, "checked", true);
    let _ = ui.set_prop(case, "checked", !matches!(target, crate::usages::Target::Field { .. }));
    let _ = ui.set_prop(status, "text", format!("Procurando os usos de {}…", target.label()));
    let generation = SESSION.with(|s| {
        let mut s = s.borrow_mut();
        s.generation += 1;
        s.generation
    });
    let open = open_forms(state);
    let poster = ui.poster();
    std::thread::spawn(move || {
        let result = crate::usages::find(&project, &target, &open);
        poster.post(move |ui| {
            if SESSION.with(|s| s.borrow().generation != generation) {
                return;
            }
            match result {
                Ok(results) => {
                    SESSION.with(|s| {
                        let mut s = s.borrow_mut();
                        s.results = results;
                        s.unchecked.clear();
                    });
                    show(ui);
                }
                Err(e) => {
                    let _ = ui.set_prop(status, "text", format!("⚠ {e}"));
                }
            }
        });
    });
}

/// Começa a procura numa thread; o resultado volta pela fila da interface.
fn run(ui: &mut Ui, state: &Shared, _ids: &Ids) {
    let Some((options, include, exclude, status)) = SESSION.with(|s| {
        let s = s.borrow();
        let w = s.window.as_ref()?;
        let options = SearchOptions { query: text_of(ui, w.query), case: checked(ui, w.case), whole: checked(ui, w.whole), regex: checked(ui, w.regex), preserve_case: checked(ui, w.keep_case) };
        Some((options, text_of(ui, w.include), text_of(ui, w.exclude), w.status))
    }) else { return };
    let Some(project) = state.borrow().project.clone() else {
        let _ = ui.set_prop(status, "text", "Abra um projeto para pesquisar nele.");
        return;
    };
    if options.query.is_empty() {
        return;
    }
    if let Err(e) = options.find_all("") {
        let _ = ui.set_prop(status, "text", format!("⚠ {e}"));
        return;
    }
    let root = project.dir().to_path_buf();
    let forms: Vec<(String, PathBuf)> = project.forms.iter().map(|f| (f.name.clone(), project.file(&f.file))).collect();
    let open = open_forms(state);
    let generation = SESSION.with(|s| {
        let mut s = s.borrow_mut();
        s.generation += 1;
        s.options = options.clone();
        s.generation
    });
    let _ = ui.set_prop(status, "text", "Pesquisando…");
    let poster = ui.poster();
    std::thread::spawn(move || {
        let form_files: Vec<PathBuf> = forms.iter().map(|(_, f)| f.clone()).collect();
        let list = files(&root, &include, &exclude, &form_files);
        let result = search_with(&options, &list, &forms, &open);
        poster.post(move |ui| {
            let current = SESSION.with(|s| s.borrow().generation == generation);
            if !current {
                return;
            }
            match result {
                Ok(results) => {
                    SESSION.with(|s| {
                        let mut s = s.borrow_mut();
                        s.results = results;
                        s.unchecked.clear();
                    });
                    show(ui);
                }
                Err(e) => {
                    let _ = ui.set_prop(status, "text", format!("⚠ {e}"));
                }
            }
        });
    });
}

/// Monta a árvore com os resultados (por arquivo; os forms por form) e o resumo.
fn show(ui: &mut Ui) {
    let Some((tree, status)) = SESSION.with(|s| s.borrow().window.as_ref().map(|w| (w.tree, w.status))) else { return };
    let (nodes, summary) = SESSION.with(|s| {
        let s = s.borrow();
        let mark = |key: &str| if s.unchecked.contains(key) { "☐ " } else { "☑ " };
        let mut nodes: Vec<TreeNode> = Vec::new();
        let mut current: Option<(PathBuf, Vec<TreeNode>)> = None;
        let flush = |current: &mut Option<(PathBuf, Vec<TreeNode>)>, nodes: &mut Vec<TreeNode>| {
            if let Some((file, children)) = current.take() {
                let name = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let mut node = TreeNode::new(format!("{name}  ({})", children.len())).with_children(children);
                node.expanded = true;
                node.data = format!("file:{}", file.display());
                nodes.push(node);
            }
        };
        for (i, hit) in s.results.text.iter().enumerate() {
            if current.as_ref().is_none_or(|(f, _)| *f != hit.file) {
                flush(&mut current, &mut nodes);
                current = Some((hit.file.clone(), Vec::new()));
            }
            let key = format!("t{i}");
            let mut node = TreeNode::new(format!("{}{}:  {}", mark(&key), hit.line + 1, hit.text.trim()));
            node.data = key;
            current.as_mut().unwrap().1.push(node);
        }
        flush(&mut current, &mut nodes);
        if !s.results.forms.is_empty() {
            let mut children = Vec::new();
            for (i, hit) in s.results.forms.iter().enumerate() {
                let key = format!("f{i}");
                let mut node = TreeNode::new(format!("{}{} › {}.{} = {}", mark(&key), hit.form, hit.component, hit.property, hit.value));
                node.data = key;
                children.push(node);
            }
            let mut forms = TreeNode::new(format!("Forms  ({})", children.len())).with_children(children);
            forms.expanded = true;
            nodes.push(forms);
        }
        let files: std::collections::BTreeSet<&PathBuf> = s.results.text.iter().map(|h| &h.file).collect();
        let summary = if s.results.text.is_empty() && s.results.forms.is_empty() {
            format!("Nada encontrado em {} arquivos e nos forms.", s.results.files)
        } else {
            format!("{} no código ({} arquivos) e {} nos forms. Espaço marca ou desmarca.", s.results.text.len(), files.len(), s.results.forms.len())
        };
        (nodes, summary)
    });
    if let Some(t) = ui.get_mut::<TreeView>(tree) {
        t.set_nodes(nodes);
    }
    let _ = ui.set_prop(status, "text", summary);
    ui.request_repaint();
}

/// O resultado escolhido na árvore: abre o código na linha ou o form com o componente.
fn go_to_selected(ui: &mut Ui, state: &Shared, ids: &Ids) {
    let Some(tree) = SESSION.with(|s| s.borrow().window.as_ref().map(|w| w.tree)) else { return };
    let Some(data) = ui.get::<TreeView>(tree).and_then(|t| t.selected().map(|n| n.data.clone())) else { return };
    let hit = SESSION.with(|s| {
        let s = s.borrow();
        let index = |prefix: char| data.strip_prefix(prefix).and_then(|i| i.parse::<usize>().ok());
        (index('t').and_then(|i| s.results.text.get(i).cloned()), index('f').and_then(|i| s.results.forms.get(i).cloned()))
    });
    match hit {
        (Some(t), _) => {
            let _ = crate::codewindow::open(ui, &t.file, t.line + 1);
        }
        (_, Some(f)) => {
            crate::actions::open_project_form(state, &f.form);
            {
                let mut st = state.borrow_mut();
                let root = st.doc.root;
                let id = st.doc.ui.find_in(root, &f.component);
                st.doc.select(id.or(Some(root)));
                // A propriedade em destaque no inspector (e a aba certa, se for evento).
                st.events_tab = f.property.starts_with("on_");
                st.inspector_filter = if f.property == "name" { String::new() } else { f.property.clone() };
            }
            crate::app::refresh(ui, state, ids);
        }
        _ => {}
    }
}

/// O espaço na árvore: marca ou desmarca o resultado escolhido (ou todos os do arquivo).
fn toggle_selected(ui: &mut Ui) {
    let Some(tree) = SESSION.with(|s| s.borrow().window.as_ref().map(|w| w.tree)) else { return };
    let Some(node) = ui.get::<TreeView>(tree).and_then(|t| t.selected().cloned()) else { return };
    let keys: Vec<String> = if node.children.is_empty() { vec![node.data.clone()] } else { node.children.iter().map(|c| c.data.clone()).collect() };
    SESSION.with(|s| {
        let mut s = s.borrow_mut();
        let all_checked = keys.iter().all(|k| !s.unchecked.contains(k));
        for k in keys {
            if all_checked {
                s.unchecked.insert(k);
            } else {
                s.unchecked.remove(&k);
            }
        }
    });
    show(ui);
}

/// Substitui os marcados: nos fontes abertos pelo editor (Ctrl+Z desfaz lá), nos fechados no
/// arquivo (com cópia para o "Desfazer a substituição") e nos forms pelo designer.
fn replace_checked(ui: &mut Ui, state: &Shared, ids: &Ids) {
    let Some(replace) = SESSION.with(|s| s.borrow().window.as_ref().map(|w| w.replace)) else { return };
    let template = text_of(ui, replace);
    let (results, unchecked, options) = SESSION.with(|s| {
        let s = s.borrow();
        (s.results.clone(), s.unchecked.clone(), s.options.clone())
    });
    let (count, backup) = apply(ui, state, &options, &template, &results, &unchecked);
    SESSION.with(|s| s.borrow_mut().backup = backup);
    crate::app::refresh(ui, state, ids);
    if let Some(status) = SESSION.with(|s| s.borrow().window.as_ref().map(|w| w.status)) {
        let _ = ui.set_prop(status, "text", format!("{count} substituições. Os arquivos abertos e os forms desfazem com Ctrl+Z; os fechados, com \"Desfazer a substituição\"."));
    }
    run(ui, state, ids);
}

/// Troca os achados (menos os de `unchecked`): nos fontes abertos pelo editor (o Ctrl+Z desfaz
/// lá), nos fechados no arquivo, e nos forms pelo designer. Devolve quantas trocou e o texto de
/// antes dos arquivos fechados (para o "Desfazer a substituição"). O renomear chama direto
/// (sem a janela da pesquisa) quando o servidor de linguagem achou os usos.
pub fn apply(ui: &mut Ui, state: &Shared, options: &SearchOptions, template: &str, results: &Results, unchecked: &std::collections::BTreeSet<String>) -> (usize, Vec<(PathBuf, String)>) {
    // Os fontes, um arquivo de cada vez (as ocorrências de trás para a frente).
    let mut by_file: std::collections::BTreeMap<PathBuf, Vec<&TextHit>> = Default::default();
    for (i, hit) in results.text.iter().enumerate() {
        if !unchecked.contains(&format!("t{i}")) {
            by_file.entry(hit.file.clone()).or_default().push(hit);
        }
    }
    let mut backup = Vec::new();
    let mut count = 0;
    for (file, hits) in by_file {
        let Ok(disk) = std::fs::read_to_string(&file) else { continue };
        // Aberto num editor, a troca parte do texto dele (com o que ainda não foi salvo): partindo
        // do disco, um arquivo alterado por um renomear anterior ficava sem a troca, em silêncio
        // (o segundo renomear deixou `self.cdsItens` no código; conferência de 08/11).
        let editor = crate::codewindow::text_of(ui, &file);
        let text = editor.clone().unwrap_or_else(|| disk.clone());
        let found = options.find_all(&text).unwrap_or_default();
        // Os achados por texto vêm do disco: no editor, a mesma ocorrência pela ordem.
        let on_disk = if text == disk { Vec::new() } else { options.find_all(&disk).unwrap_or_default() };
        let edits: Vec<(usize, usize, String)> = hits
            .iter()
            .filter_map(|h| match &h.replace_with {
                // A troca do servidor de linguagem: o trecho exato que ele deu (no texto do editor,
                // de onde ele leu).
                Some(with) => text.get(h.byte_start..h.byte_end).is_some().then(|| (h.byte_start, h.byte_end, with.clone())),
                None if on_disk.is_empty() => found.iter().find(|f| f.byte_start == h.byte_start && f.byte_end == h.byte_end).map(|f| (f.byte_start, f.byte_end, options.replacement(&text, f, template))),
                None => {
                    let k = on_disk.iter().position(|f| f.byte_start == h.byte_start && f.byte_end == h.byte_end)?;
                    found.get(k).map(|f| (f.byte_start, f.byte_end, options.replacement(&text, f, template)))
                }
            })
            .collect();
        count += edits.len();
        if editor.is_some() && crate::codewindow::apply_to_open_file(ui, &file, &text, &edits) {
            continue;
        }
        let text = disk;
        let mut out = text.clone();
        for (a, b, with) in edits.iter().rev() {
            out.replace_range(*a..*b, with);
        }
        if std::fs::write(&file, &out).is_ok() {
            backup.push((file, text));
        }
    }
    // Os forms: pelo designer (o Ctrl+Z dele desfaz).
    for (i, hit) in results.forms.iter().enumerate() {
        if unchecked.contains(&format!("f{i}")) {
            continue;
        }
        let (new_value, _) = options.replace_all(&hit.value, template).unwrap_or((hit.value.clone(), 0));
        crate::actions::open_project_form(state, &hit.form);
        let mut st = state.borrow_mut();
        let Some(id) = hit_target(&st.doc.ui, st.doc.root, &hit.component) else { continue };
        st.doc.begin_change();
        let value = match st.doc.ui.get_prop(id, &hit.property) {
            Ok(aylis_core::PropValue::Int(_)) => new_value.parse::<i64>().map(Value::from).unwrap_or(Value::from(new_value.clone())),
            Ok(aylis_core::PropValue::Float(_)) => new_value.parse::<f64>().map(Value::from).unwrap_or(Value::from(new_value.clone())),
            Ok(aylis_core::PropValue::Bool(_)) => new_value.parse::<bool>().map(Value::from).unwrap_or(Value::from(new_value.clone())),
            _ => Value::from(new_value.clone()),
        };
        let done = if hit.property == "name" { st.doc.rename_component(id, &new_value) } else { st.doc.set_prop(id, &hit.property, &value) };
        if done.is_ok() {
            count += 1;
        }
    }
    (count, backup)
}

/// O componente de um achado no form aberto: a raiz só quando o achado é dela (o nome dela).
/// Um componente que não está mais no form (o achado veio do disco, e o form na memória já
/// o renomeou) não troca nada: cair na raiz renomeava o form junto (conferência de 08/11).
fn hit_target(ui: &Ui, root: ComponentId, component: &str) -> Option<ComponentId> {
    if ui.name(root) == Some(component) {
        return Some(root);
    }
    ui.find_in(root, component)
}

/// Volta os arquivos fechados ao que eram antes da última substituição.
fn undo_replace(ui: &mut Ui, state: &Shared, ids: &Ids) {
    let backup = SESSION.with(|s| std::mem::take(&mut s.borrow_mut().backup));
    let n = backup.iter().filter(|(file, text)| std::fs::write(file, text).is_ok()).count();
    if let Some(status) = SESSION.with(|s| s.borrow().window.as_ref().map(|w| w.status)) {
        let _ = ui.set_prop(status, "text", format!("{n} arquivos voltaram ao que eram."));
    }
    run(ui, state, ids);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Renomear `cdsPedidos` → `cdsVendas` e substituir de novo: o achado do disco
    /// (`cdsPedidos`, que o form na memória já não tem) não pode cair na raiz.
    #[test]
    fn a_hit_of_a_component_that_is_gone_does_not_touch_the_form() {
        let mut ui = Ui::new();
        let root = ui.add_root(Layout::default());
        ui.set_name(root, "frmPrincipal").unwrap();
        let cds = ui.add(Layout::default(), root);
        ui.set_name(cds, "cdsVendas").unwrap();
        assert_eq!(hit_target(&ui, root, "frmPrincipal"), Some(root));
        assert_eq!(hit_target(&ui, root, "cdsVendas"), Some(cds));
        assert_eq!(hit_target(&ui, root, "cdsPedidos"), None, "o renomeado não cai na raiz");
    }
}
