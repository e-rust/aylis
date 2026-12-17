//! Projeto → APIs usadas…: as APIs que o projeto chama. Cada uma vira um cliente no código gerado,
//! com uma função tipada por rota ([`aylis_project::apiclient`]); o `aylis-tool api-client` faz o
//! mesmo no terminal.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use aylis_controls::Memo;
use aylis_core::{Align, ComponentId, Ui};
use aylis_project::apiclient::{self, Client};

use crate::app::{Ids, refresh};
use crate::dialogs::{new_dialog, run};
use crate::state::Shared;
use crate::widgets::{bar, clear, framed_list, label, muted, row, set_row_selected, tool};

/// Uma API na lista: o nome, de onde ela vem e o que a documentação guardada tem.
type Item = (String, String, Result<Client, String>);

#[derive(Default)]
struct View {
    items: Vec<Item>,
    rows: Vec<(ComponentId, String)>,
    selected: Option<String>,
}

fn load(state: &Shared) -> Vec<Item> {
    let st = state.borrow();
    let Some(project) = &st.project else { return Vec::new() };
    project.api_clients.iter().map(|c| (c.name.clone(), c.source.clone(), apiclient::load(project, c))).collect()
}

/// Muda a lista do projeto, grava e gera o código.
fn change(state: &Shared, f: impl FnOnce(&mut aylis_project::Project) -> Result<(), String>) -> Result<(), String> {
    let project = {
        let mut st = state.borrow_mut();
        let project = st.project.as_mut().ok_or("abra um projeto antes")?;
        f(project)?;
        project.save()?;
        project.clone()
    };
    aylis_project::codegen::generate(&project).map(|_| ())
}

/// Passa a usar a API de `source` (o `.aylisproj` dela ou um OpenAPI em JSON). Devolve o nome.
pub fn add(state: &Shared, source: &Path) -> Result<String, String> {
    let mut name = String::new();
    change(state, |p| {
        name = apiclient::add(p, "", source)?;
        Ok(())
    })?;
    Ok(name)
}

pub fn remove(state: &Shared, name: &str) -> Result<(), String> {
    change(state, |p| apiclient::remove(p, name))
}

type Redraw = Rc<dyn Fn(&mut Ui)>;

pub fn open(ui: &mut Ui, state: &Shared, ids: &Ids) {
    let Some(language) = state.borrow().project.as_ref().map(|p| p.language) else {
        state.borrow_mut().status = "Abra um projeto primeiro".into();
        return;
    };
    let d = new_dialog(ui, "APIs usadas", 820.0, 620.0);
    crate::apiview::only_close(ui, &d);

    let about = label(ui, d.body, "Cada API vira um cliente no código do projeto, com uma função por rota. Ele acompanha a API: uma rota que mudou vira erro de compilação.", Align::Top, 40.0);
    let _ = ui.set_prop(about, "wrap", true);
    muted(ui, about);
    let tools = bar(ui, d.body, Align::Top, 34.0);
    ui.control_mut(tools).unwrap().set_margins([0.0, 4.0, 0.0, 0.0]);
    let add_it = tool(ui, tools, "+ API…", 100.0, "");
    let update = tool(ui, tools, "Atualizar", 110.0, "flat");
    let remove_it = tool(ui, tools, "Excluir", 90.0, "flat");
    let copy = tool(ui, tools, "Copiar o exemplo", 150.0, "flat");
    ui.control_mut(add_it).unwrap().set_visible(crate::lite::can(crate::lite::Capability::Disk));
    let sample = ui.add(Memo::new(""), d.body);
    ui.control_mut(sample).unwrap().set_align(Align::Bottom).set_height(190.0).set_margins([0.0, 8.0, 0.0, 0.0]);
    let _ = ui.set_prop(sample, "read_only", true);
    let _ = ui.set_prop(sample, "font_family", "monospace");
    let list = framed_list(ui, d.body);
    let error = d.error;
    let say = move |ui: &mut Ui, result: Result<(), String>| {
        let text = result.err().map_or_else(String::new, |e| format!("⚠ {}", ui.tr(&e)));
        let _ = ui.set_prop(error, "text", text);
    };

    let view = Rc::new(RefCell::new(View::default()));
    let show: Redraw = {
        let view = view.clone();
        Rc::new(move |ui: &mut Ui| {
            let text = {
                let v = view.borrow();
                match v.items.iter().find(|(n, ..)| Some(n) == v.selected.as_ref()) {
                    Some((_, _, Ok(client))) => apiclient::sample(client, language),
                    Some((_, _, Err(e))) => format!("⚠ {e}"),
                    None => String::new(),
                }
            };
            let _ = ui.set_prop(sample, "text", text);
        })
    };
    let draw: Redraw = {
        let (view, show, state, ids) = (view.clone(), show.clone(), state.clone(), *ids);
        Rc::new(move |ui: &mut Ui| {
            {
                let mut v = view.borrow_mut();
                v.items = load(&state);
                if !v.items.iter().any(|(n, ..)| Some(n) == v.selected.as_ref()) {
                    v.selected = v.items.first().map(|(n, ..)| n.clone());
                }
            }
            let rows = draw_list(ui, list, &view.borrow());
            for (id, name) in &rows {
                let (view, show, name) = (view.clone(), show.clone(), name.clone());
                ui.on_click(*id, move |ui, _| {
                    let rows = {
                        let mut v = view.borrow_mut();
                        v.selected = Some(name.clone());
                        v.rows.clone()
                    };
                    for (id, n) in rows {
                        set_row_selected(ui, id, n == name);
                    }
                    show(ui);
                });
            }
            view.borrow_mut().rows = rows;
            show(ui);
            crate::lang::translate(ui);
            refresh(ui, &state, &ids);
        })
    };
    draw(ui);
    {
        let (view, state, draw) = (view.clone(), state.clone(), draw.clone());
        ui.on_click(add_it, move |ui, _| {
            let Some(dir) = state.borrow().project.as_ref().map(|p| p.dir()) else { return };
            let dialog = crate::files::FileDialog::new().add_filter(ui.tr("O projeto da API ou a documentação dela (OpenAPI)"), &["aylisproj", "json"]);
            let Some(file) = dialog.set_directory(dir).pick_file() else { return };
            let result = add(&state, &file).map(|name| view.borrow_mut().selected = Some(name));
            draw(ui);
            say(ui, result);
        });
    }
    {
        let (state, draw) = (state.clone(), draw.clone());
        ui.on_click(update, move |ui, _| {
            let result = change(&state, |_| Ok(()));
            draw(ui);
            say(ui, result);
        });
    }
    {
        let (view, state, draw, ids) = (view.clone(), state.clone(), draw.clone(), *ids);
        ui.on_click(remove_it, move |ui, _| {
            let Some(name) = view.borrow().selected.clone() else { return };
            let question = ui.tr("Deixar de usar a API {0}? O código que a chama para de compilar.").replace("{0}", &name);
            let (state, draw, inner) = (state.clone(), draw.clone(), state.clone());
            crate::actions::confirm(ui, &inner, &ids, &question, move |ui| {
                let result = remove(&state, &name);
                draw(ui);
                say(ui, result);
            });
        });
    }
    ui.on_click(copy, move |ui, _| {
        if let Some(text) = ui.get_prop(sample, "text").ok().and_then(|v| v.to_str().ok().map(str::to_string)).filter(|t| !t.is_empty()) {
            aylis_core::clipboard::set_text(ui, &text);
        }
    });
    crate::lang::translate(ui);
    run(ui, d, |_| Ok(()), |_| {});
}

/// As APIs, com as rotas de cada uma embaixo.
fn draw_list(ui: &mut Ui, list: ComponentId, view: &View) -> Vec<(ComponentId, String)> {
    clear(ui, list);
    if view.items.is_empty() {
        let l = label(ui, list, "Nenhuma API ainda. Use + API… e escolha o projeto dela (.aylisproj) ou a documentação OpenAPI (.json).", Align::Top, 48.0);
        let _ = ui.set_prop(l, "wrap", true);
        muted(ui, l);
        return Vec::new();
    }
    let mut rows = Vec::new();
    for (name, source, client) in &view.items {
        let title = row(ui, list, name, 0.0, view.selected.as_ref() == Some(name), 32.0);
        ui.control_mut(title).unwrap().set_margins([0.0, 6.0, 0.0, 1.0]);
        for l in ui.children(title).to_vec() {
            let _ = ui.set_prop(l, "bold", true);
        }
        let from = label(ui, title, if client.is_err() { "sem a documentação" } else { source }, Align::Right, 420.0);
        let _ = ui.set_prop(from, "h_align", "trailing");
        ui.control_mut(from).unwrap().set_margins([0.0, 0.0, 10.0, 0.0]);
        muted(ui, from);
        rows.push((title, name.clone()));
        for g in client.iter().flat_map(|c| &c.groups) {
            for call in &g.calls {
                let line = label(ui, list, &format!("{}.{}", g.name, call.name), Align::Top, 24.0);
                ui.control_mut(line).unwrap().set_margins([18.0, 0.0, 0.0, 0.0]);
                let what = label(ui, line, &call.label(), Align::Right, 420.0);
                muted(ui, what);
            }
        }
    }
    rows
}
