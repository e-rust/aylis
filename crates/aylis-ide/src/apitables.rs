//! As tabelas (o `ApiTable`), as tarefas agendadas (o `ApiTask`) e a importação de um OpenAPI na tela
//! das rotas.

use std::sync::Arc;

use aylis_api::ApiTableActions;
use aylis_api::model::{Table, Task};

use super::*;

/// As ações, na ordem do [`ApiTableActions`].
const ACTIONS: [(&str, ApiTableActions); 4] = [("Ler", ApiTableActions::READ), ("Incluir", ApiTableActions::INSERT), ("Alterar", ApiTableActions::UPDATE), ("Excluir registros", ApiTableActions::DELETE)];

impl Routes {
    /// A tabela do lugar e, num detalhe, a do mestre.
    pub fn table(&self, place: &Place) -> Option<(&Table, Option<&Table>)> {
        let name = place.route.as_ref()?;
        model::tables_of(&self.module(place)?.routes).into_iter().map(|t| &**t).find_map(|t| {
            if t.name == *name { Some((t, None)) } else { t.details.iter().find(|d| d.name == *name).map(|d| (d, Some(t))) }
        })
    }

    pub(super) fn task(&self, place: &Place) -> Option<&Task> {
        self.tasks.iter().find(|t| place.route.is_none() && t.form == place.form && t.name == place.module)
    }
}

impl Place {
    pub(super) fn of_task(task: &Task) -> Place {
        Place { form: task.form.clone(), module: task.name.clone(), route: None }
    }
}

/// O que a linha de uma tabela diz dela.
pub(super) fn table_text(ui: &Ui, t: &Table) -> String {
    let does: Vec<String> = ACTIONS.iter().filter(|(_, a)| t.actions.contains(*a)).map(|(name, _)| ui.tr(name).to_lowercase()).collect();
    let off = if t.enabled { String::new() } else { format!("   ·   {}", ui.tr("desligado")) };
    format!("{}   ·   {}{off}", t.table, does.join(", "))
}

pub(super) fn task_text(ui: &Ui, t: &Task) -> String {
    let off = if t.enabled { String::new() } else { format!("   ·   {}", ui.tr("desligado")) };
    let handler = if t.handler.is_empty() { ui.tr("sem handler") } else { t.handler.clone() };
    format!("{}   ·   {handler}{off}", aylis_tools::apiroutes::task_time(t))
}

// ===========================================================================
// As mudanças
// ===========================================================================

/// Cria (`place.route` vazio) ou muda uma tabela; a nova entra no módulo ou, com `master`, dentro dessa
/// tabela.
pub fn save_table(state: &Shared, place: &Place, master: &str, table: &Table) -> Result<Place, String> {
    let mut name = String::new();
    change(state, &place.form, |doc| {
        let id = if let Some(existing) = &place.route {
            let id = find(doc, existing)?;
            doc.begin_change();
            id
        } else {
            let parent = find(doc, if master.is_empty() { &place.module } else { master })?;
            doc.select(Some(parent));
            let id = doc.add("ApiTable", None)?;
            if let Some(n) = component_name(doc, "tab", table.short_name()) {
                doc.ui.set_name(id, &n).map_err(|e| e.to_string())?;
            }
            id
        };
        name = doc.ui.name(id).unwrap_or_default().to_string();
        let values = [
            ("table", json!(table.table)),
            ("path", json!(table.path)),
            ("data_set", json!(table.data_set)),
            ("key_fields", json!(table.key_fields)),
            ("fields", json!(table.fields)),
            ("read_only_fields", json!(table.read_only_fields)),
            ("filter_fields", json!(table.filter_fields)),
            ("order_by", json!(table.order_by)),
            ("scope", json!(table.scope)),
            ("master_fields", json!(table.master_fields)),
            ("actions", json!(table.actions.names())),
            ("page_size", json!(table.page_size)),
            ("access", json!(table.access.name())),
            ("permission", json!(table.permission)),
            ("write_permission", json!(table.write_permission)),
            ("handler", json!(table.handler)),
            ("enabled", json!(table.enabled)),
        ];
        set_all(doc, id, &values)?;
        doc.select(Some(id));
        Ok(())
    })?;
    Ok(Place { route: Some(name), ..place.clone() })
}

/// Cria (`task.name` vazio) ou muda uma tarefa no DataModule `task.form`.
pub fn save_task(state: &Shared, task: &Task) -> Result<Place, String> {
    let mut saved = String::new();
    change(state, &task.form, |doc| {
        let id = if task.name.is_empty() {
            let id = doc.add("ApiTask", None)?;
            if let Some(n) = component_name(doc, "tsk", &task.handler) {
                doc.ui.set_name(id, &n).map_err(|e| e.to_string())?;
            }
            id
        } else {
            let id = find(doc, &task.name)?;
            doc.begin_change();
            id
        };
        saved = doc.ui.name(id).unwrap_or_default().to_string();
        set_all(doc, id, &[("every", json!(task.every)), ("at", json!(task.at)), ("handler", json!(task.handler)), ("enabled", json!(task.enabled))])?;
        doc.select(Some(id));
        Ok(())
    })?;
    Ok(Place { form: task.form.clone(), module: saved, route: None })
}

/// Cadastra as rotas de um OpenAPI no projeto, já gravado. Devolve o que dizer.
pub fn import(state: &Shared, file: &std::path::Path) -> Result<aylis_project::apiimport::Imported, String> {
    let mut st = state.borrow_mut();
    let project = st.project.as_mut().ok_or("abra um projeto antes")?;
    aylis_project::apiimport::import(project, file)
}

/// Confere a tabela no lugar dela, com as outras rotas do módulo: o que a API confere ao ligar.
fn validate_table(routes: &Routes, place: &Place, master: &str, mut table: Table) -> Result<(), String> {
    if table.name.is_empty() {
        table.name = "\u{0}".into();
    }
    let name = table.name.clone();
    let mut modules = routes.modules.clone();
    let at = modules.iter().position(|m| m.form == place.form && m.name == place.module).ok_or("escolha o módulo")?;
    let mut module = modules.remove(at);
    let whole = if master.is_empty() {
        table
    } else {
        let mut whole = model::tables_of(&module.routes).into_iter().find(|t| t.name == master).map(|t| (**t).clone()).ok_or("escolha o módulo")?;
        match whole.details.iter_mut().find(|d| d.name == name) {
            Some(d) => *d = table,
            None => whole.details.push(table),
        }
        whole
    };
    module.routes.retain(|r| r.name != whole.name);
    module.routes.extend(Arc::new(whole).routes());
    modules.push(module);
    model::check(&modules).into_iter().find(|p| !p.pending && p.form == place.form && p.component == name).map_or(Ok(()), |p| Err(p.message))
}

// ===========================================================================
// Os cadastros
// ===========================================================================

/// Um segundo campo na mesma linha, na metade da direita.
fn beside(ui: &mut Ui, line: ComponentId, text: &str) -> ComponentId {
    let half = ui.add(Layout::default(), line);
    ui.control_mut(half).unwrap().set_align(Align::Right).set_width(300.0).set_margins([14.0, 0.0, 0.0, 0.0]);
    let l = label(ui, half, text, Align::Left, 120.0);
    muted(ui, l);
    half
}

/// O cadastro de uma tabela (nova sem `place.route`).
pub(super) fn table_dialog(ui: &mut Ui, state: &Shared, routes: &Routes, place: &Place, reload: Reload, go_to: GoTo) {
    let found = routes.table(place).map(|(t, m)| (t.clone(), m.map(|m| m.name.clone()).unwrap_or_default()));
    let editing = found.is_some();
    let (table, current) = found.unwrap_or_else(|| (Table { key_fields: "id".into(), fields: "*".into(), page_size: 100, access: ApiAccess::Authenticated, enabled: true, ..Default::default() }, String::new()));
    let d = new_dialog(ui, if editing { "Editar tabela" } else { "Nova tabela" }, 760.0, 700.0);
    // Onde ela fica: um módulo, ou dentro de outra tabela (os itens de um pedido).
    let homes: Vec<(Place, String, String)> = routes
        .modules
        .iter()
        .flat_map(|m| {
            let own = (Place::of(m), String::new(), format!("{} ({})", m.label(), m.form));
            let inside = model::tables_of(&m.routes).into_iter().map(|t| (Place::of(m), t.name.clone(), format!("{} → {}", m.label(), t.table)));
            std::iter::once(own).chain(inside.collect::<Vec<_>>())
        })
        .filter(|(p, master, _)| !editing || (p.form == place.form && p.module == place.module && *master == current))
        .collect();
    let names: Vec<String> = homes.iter().map(|(_, _, n)| n.replace(';', ",")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let line = field(ui, d.body, "Dentro de");
    let home = combo(ui, line, &names, "");
    let chosen = homes.iter().position(|(p, master, _)| p.form == place.form && p.module == place.module && *master == current).unwrap_or(0);
    let _ = ui.set_prop(home, "item_index", chosen as i64);
    ui.control_mut(home).unwrap().set_enabled(!editing);
    let line = field(ui, d.body, "Tabela");
    let half = beside(ui, line, "Chave");
    let key = edit(ui, half, &table.key_fields);
    let name = edit(ui, line, &table.table);
    let _ = ui.set_prop(name, "placeholder", "a tabela do banco (ex.: pedidos)");
    let line = field(ui, d.body, "Caminho");
    let path = edit(ui, line, &table.path);
    let _ = ui.set_prop(path, "placeholder", "dentro do módulo; vazio: o dele (num detalhe, o nome da tabela)");
    let line = field(ui, d.body, "Colunas");
    let fields = edit(ui, line, &table.fields);
    let _ = ui.set_prop(fields, "placeholder", "as que a API entrega, separadas por ; (* para todas)");
    let line = field(ui, d.body, "Só leitura");
    let read_only = edit(ui, line, &table.read_only_fields);
    let _ = ui.set_prop(read_only, "placeholder", "as que saem e a tela não grava (opcional)");
    let line = field(ui, d.body, "Filtros");
    let half = beside(ui, line, "Ordem");
    let order = edit(ui, half, &table.order_by);
    let _ = ui.set_prop(order, "placeholder", "nome;total desc");
    let filters = edit(ui, line, &table.filter_fields);
    let _ = ui.set_prop(filters, "placeholder", "as colunas que filtram a lista");
    let line = field(ui, d.body, "Pode");
    let actions: Vec<ComponentId> = ACTIONS
        .iter()
        .map(|(text, action)| {
            let c = ui.add(CheckBox::new(*text), line);
            ui.control_mut(c).unwrap().set_align(Align::Left).set_width(140.0);
            let _ = ui.set_prop(c, "checked", table.actions.contains(*action));
            c
        })
        .collect();
    let line = field(ui, d.body, "Acesso");
    let half = beside(ui, line, "Por resposta");
    let page = edit(ui, half, &table.page_size.to_string());
    let access = combo(ui, line, &ACCESS, "");
    let _ = ui.set_prop(access, "item_index", table.access.index() as i64);
    let line = field(ui, d.body, "Permissão");
    let half = beside(ui, line, "Para gravar");
    let write_permission = edit(ui, half, &table.write_permission);
    let _ = ui.set_prop(write_permission, "placeholder", "pedidos.gravar");
    let permission = edit(ui, line, &table.permission);
    let _ = ui.set_prop(permission, "placeholder", "pedidos.ler");
    let line = field(ui, d.body, "Só de quem chama");
    let scope = edit(ui, line, &table.scope);
    let _ = ui.set_prop(scope, "placeholder", "empresa_id=@user.empresa: cada um só alcança os registros dele");
    let line = field(ui, d.body, "Ligação");
    let half = beside(ui, line, "ClientDataSet");
    let data_set = edit(ui, half, &table.data_set);
    let _ = ui.set_prop(data_set, "placeholder", "cdsItens");
    let link = edit(ui, line, &table.master_fields);
    let _ = ui.set_prop(link, "placeholder", "num detalhe: pedido_id=id");
    let line = field(ui, d.body, "Antes de gravar");
    let go_button = handler_button(ui, line);
    let go = go_on_ok(ui, go_button, d.form);
    let handler = edit(ui, line, &table.handler);
    let _ = ui.set_prop(handler, "placeholder", "a função do fonte que confere ou completa cada registro (opcional)");
    let enabled = check_box(ui, d.body, "Ligada", table.enabled);
    // O que só vale no mestre ou só num detalhe.
    let masters: Vec<bool> = homes.iter().map(|(_, master, _)| master.is_empty()).collect();
    let show: Redraw = Rc::new(move |ui: &mut Ui| {
        let top = masters.get(index_of(ui, home)).copied().unwrap_or(true);
        let public = index_of(ui, access) == ApiAccess::Public.index();
        for (id, on) in [(access, top), (permission, top && !public), (write_permission, top && !public), (link, !top), (data_set, !top)] {
            ui.control_mut(id).unwrap().set_enabled(on);
        }
    });
    show(ui);
    for id in [home, access] {
        let show = show.clone();
        ui.on(id, "on_change", move |ui, _, _| show(ui));
    }
    let read = Rc::new(move |ui: &Ui| -> Result<(Place, String, Table), String> {
        let (place, master, _) = homes.get(index_of(ui, home)).cloned().ok_or("escolha o módulo")?;
        let access = ApiAccess::from_index(index_of(ui, access)).unwrap_or_default();
        let top = master.is_empty();
        let only = |keep: bool, id: ComponentId| if keep { text_of(ui, id) } else { String::new() };
        let guarded = top && access != ApiAccess::Public;
        let table = Table {
            table: text_of(ui, name),
            path: text_of(ui, path),
            key_fields: text_of(ui, key),
            fields: text_of(ui, fields),
            read_only_fields: text_of(ui, read_only),
            filter_fields: text_of(ui, filters),
            order_by: text_of(ui, order),
            scope: text_of(ui, scope),
            master_fields: only(!top, link),
            data_set: only(!top, data_set),
            actions: ACTIONS.iter().zip(&actions).filter(|(_, id)| checked(ui, **id)).fold(ApiTableActions::NONE, |all, ((_, a), _)| all | *a),
            page_size: text_of(ui, page).parse().ok().filter(|n| (1..=10_000).contains(n)).ok_or_else(|| ui.tr("por resposta: um número de 1 a 10000"))?,
            access,
            permission: only(guarded, permission),
            write_permission: only(guarded, write_permission),
            handler: text_of(ui, handler),
            enabled: checked(ui, enabled),
            ..table.clone()
        };
        Ok((place, master, table))
    });
    let (check, all, go2) = (read.clone(), routes.clone(), go.clone());
    let (state, existing) = (state.clone(), place.route.clone().filter(|_| editing));
    run(
        ui,
        d,
        move |ui| {
            let result = check(ui).and_then(|(place, master, table)| {
                if go2.get() && table.handler.trim().is_empty() {
                    return Err(ui.tr("informe o handler"));
                }
                validate_table(&all, &place, &master, table)
            });
            checked_go(&go2, result)
        },
        move |ui| {
            let found = read(ui);
            match found.clone().and_then(|(place, master, table)| save_table(&state, &Place { route: existing, ..place }, &master, &table)) {
                Ok(saved) => {
                    reload(ui, Some(saved));
                    if let (true, Ok((place, _, table))) = (go.get(), found) {
                        go_to(ui, &place.form, &table.handler);
                    }
                }
                Err(e) => state.borrow_mut().status = format!("⚠ {e}"),
            }
        },
    );
    ui.set_focus(name);
}

/// O cadastro de uma tarefa (nova sem `task.name`).
pub(super) fn task_dialog(ui: &mut Ui, state: &Shared, task: Task, reload: Reload, go_to: GoTo) {
    let editing = !task.name.is_empty();
    let d = new_dialog(ui, if editing { "Editar tarefa" } else { "Nova tarefa" }, 640.0, 380.0);
    let existing: Vec<String> = state.borrow().project.as_ref().map(|p| p.forms.iter().filter(|f| f.data_module).map(|f| f.name.clone()).collect()).unwrap_or_default();
    let names: Vec<&str> = existing.iter().map(String::as_str).collect();
    let line = field(ui, d.body, "DataModule");
    let owner = combo(ui, line, &names, &task.form);
    ui.control_mut(owner).unwrap().set_enabled(!editing);
    let line = field(ui, d.body, "A cada");
    let every = edit(ui, line, &if task.every == 0 { String::new() } else { (f64::from(task.every) / 60_000.0).to_string() });
    let _ = ui.set_prop(every, "placeholder", "minutos (ex.: 5); vazio: só nos horários");
    let line = field(ui, d.body, "Nos horários");
    let at = edit(ui, line, &task.at);
    let _ = ui.set_prop(at, "placeholder", "todo dia, separados por ; (ex.: 03:00;15:30)");
    let line = field(ui, d.body, "Handler");
    let go_button = handler_button(ui, line);
    let go = go_on_ok(ui, go_button, d.form);
    let handler = edit(ui, line, &task.handler);
    let _ = ui.set_prop(handler, "placeholder", "a função do fonte do DataModule; a que não existe é criada");
    let enabled = check_box(ui, d.body, "Ligada", task.enabled);
    let hint = label(ui, d.body, "Com várias cópias da API, ligue o multi_instance do ApiServer: cada vez roda numa cópia só.", Align::Top, 40.0);
    let _ = ui.set_prop(hint, "wrap", true);
    muted(ui, hint);
    let read = Rc::new(move |ui: &Ui| {
        let minutes = text_of(ui, every);
        let minutes = if minutes.is_empty() { Some(0.0) } else { minutes.replace(',', ".").parse::<f64>().ok().filter(|n| (0.0..=71_000.0).contains(n)) };
        let new = Task {
            form: existing.get(index_of(ui, owner)).cloned().ok_or("escolha o DataModule")?,
            every: minutes.map(|n| (n * 60_000.0).round() as u32).ok_or_else(|| ui.tr("o intervalo é um número de minutos (ou vazio)"))?,
            at: text_of(ui, at),
            handler: text_of(ui, handler),
            enabled: checked(ui, enabled),
            ..task.clone()
        };
        match model::check_tasks(std::slice::from_ref(&new)).into_iter().find(|p| !p.pending) {
            Some(p) => Err(p.message),
            None if new.handler.is_empty() => Err(ui.tr("informe o handler")),
            None => Ok(new),
        }
    });
    let (check, state, go2) = (read.clone(), state.clone(), go.clone());
    run(
        ui,
        d,
        move |ui| checked_go(&go2, check(ui).map(|_| ())),
        move |ui| {
            let found = read(ui);
            match found.clone().and_then(|task| save_task(&state, &task)) {
                Ok(place) => {
                    reload(ui, Some(place));
                    if let (true, Ok(task)) = (go.get(), found) {
                        go_to(ui, &task.form, &task.handler);
                    }
                }
                Err(e) => state.borrow_mut().status = format!("⚠ {e}"),
            }
        },
    );
    ui.set_focus(handler);
}

/// O que a importação fez e o que ficou para conferir.
pub(super) fn imported_dialog(ui: &mut Ui, done: &aylis_project::apiimport::Imported) {
    let d = new_dialog(ui, "Rotas importadas", 720.0, 460.0);
    only_close(ui, &d);
    let text = ui.tr("Rotas: {0}   ·   Módulos: {1}").replace("{0}", &done.routes.to_string()).replace("{1}", &done.forms.len().to_string());
    label(ui, d.body, &text, Align::Top, 30.0);
    if !done.notes.is_empty() {
        let l = label(ui, d.body, "Para conferir:", Align::Top, 26.0);
        muted(ui, l);
        let list = ui.add(Memo::new(done.notes.join("\n")), d.body);
        ui.control_mut(list).unwrap().set_align(Align::Client);
        let _ = ui.set_prop(list, "read_only", true);
    }
    let form = d.form;
    crate::lang::translate(ui);
    crate::dialogs::close_on_escape(ui, form);
    let _ = ui.show_modal(form, move |ui, _| {
        ui.free(form);
    });
}
