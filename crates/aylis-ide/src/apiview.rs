//! Projeto → Rotas da API…: todas as rotas do projeto numa tela, agrupadas por módulo
//! (`ApiModule`), com criar, editar, excluir, ir ao código do handler e testar. As rotas
//! continuam sendo componentes dos DataModules: a tela muda o form aberto na IDE (com desfazer),
//! e o Salvar grava. A lista e o teste são os do `aylis-tool routes` ([`aylis_tools::apiroutes`]).

use std::cell::RefCell;
use std::rc::Rc;

use aylis_api::model::{self, ApiPage, Module, Problem, Provider, Route, ServerInfo, Site};
use aylis_api::{API_PARAM_RECORD, API_REPLY_RECORD, ApiAccess, ApiBusy, ApiCacheBy, ApiCompressionChoice, ApiDocs, ApiFilesSource, ApiMethod, ApiParam, ApiRateBy, ApiRepeat, ApiRouteKind, ParamPlace};
use aylis_controls::{Button, CheckBox, ComboBox, Edit, Label, Layout, Memo, MenuItem, PopupMenu, ScrollBox};
use aylis_core::{Align, ComponentId, ModalResult, PropEnum, PropValue, Ui};
use serde_json::{Value, json};

use crate::app::{Ids, refresh};
use crate::dialogs::{Dialog, combo, edit, field, new_dialog, run, text_of};
use crate::document::Document;
use crate::state::Shared;
#[path = "apitables.rs"]
mod more;
pub use more::{import, save_table, save_task};
#[path = "apistats.rs"]
mod stats;
pub use stats::save_stats;

use crate::widgets::{bar, clear, framed_list, label, muted, row, section, set_row_selected, tool};

/// Uma linha da tela: o DataModule, o módulo e a rota (`None`: o módulo, ou um site no lugar dele).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub form: String,
    pub module: String,
    pub route: Option<String>,
}

impl Place {
    fn of(module: &Module) -> Place {
        Place { form: module.form.clone(), module: module.name.clone(), route: None }
    }

    fn of_site(site: &Site) -> Place {
        Place { form: site.form.clone(), module: site.name.clone(), route: None }
    }
}

/// As rotas do projeto como estão na IDE: a aba alterada vale no lugar do disco.
#[derive(Clone, Debug, Default)]
pub struct Routes {
    pub modules: Vec<Module>,
    pub server: Option<ServerInfo>,
    pub providers: Vec<Provider>,
    pub sites: Vec<Site>,
    pub tasks: Vec<model::Task>,
    pub problems: Vec<Problem>,
}

impl Routes {
    pub fn load(state: &Shared) -> Routes {
        let Some(project) = state.borrow().project.clone() else { return Routes::default() };
        let open = crate::projectsearch::open_forms(state);
        let disk = aylis_project::apigen::layouts(&project);
        let mut out = Routes::default();
        for entry in &project.forms {
            let memory = open.get(&project.file(&entry.file)).map(|text| aylis_project::apigen::api_layout(text));
            let layout = match &memory {
                Some(layout) => layout.as_ref(),
                None => disk.iter().find(|(e, _)| e.name == entry.name).map(|(_, v)| v.as_ref()),
            };
            let Some(layout) = layout else { continue };
            out.modules.extend(model::modules_in(layout));
            out.providers.extend(model::providers_in(layout));
            out.sites.extend(model::sites_in(layout));
            out.tasks.extend(model::tasks_in(layout));
            if out.server.is_none() {
                out.server = model::server_in(layout);
            }
        }
        out.problems = model::check(&model::with_server(out.server.as_ref(), out.modules.clone()));
        out.problems.extend(model::check_providers(&out.providers));
        out.problems.extend(model::check_sites(&out.sites));
        out.problems.extend(model::check_tasks(&out.tasks));
        out.problems.extend(out.server.iter().flat_map(model::check_server));
        out
    }

    fn base(&self) -> &str {
        self.server.as_ref().map_or("", |s| s.base_path.as_str())
    }

    fn module(&self, place: &Place) -> Option<&Module> {
        self.modules.iter().find(|m| m.form == place.form && m.name == place.module)
    }

    fn site(&self, place: &Place) -> Option<&Site> {
        self.sites.iter().find(|s| place.route.is_none() && s.form == place.form && s.name == place.module)
    }

    fn route(&self, place: &Place) -> Option<(&Module, &Route)> {
        let module = self.module(place)?;
        let name = place.route.as_ref()?;
        module.routes.iter().find(|r| r.name == *name).map(|r| (module, r))
    }

    fn problems_of(&self, form: &str, component: &str) -> Vec<&Problem> {
        self.problems.iter().filter(|p| p.form == form && p.component == component).collect()
    }
}

// ===========================================================================
// As mudanças (no form aberto na IDE)
// ===========================================================================

/// Muda o DataModule `form` num passo só do desfazer. Com erro, ele volta a como estava.
fn change(state: &Shared, form: &str, f: impl FnOnce(&mut Document) -> Result<(), String>) -> Result<(), String> {
    crate::actions::open_project_form(state, form);
    let mut st = state.borrow_mut();
    if st.no_form || !st.doc.form_name().eq_ignore_ascii_case(form) {
        return Err(format!("não consegui abrir {form}"));
    }
    let before = st.doc.to_json()?;
    let result = f(&mut st.doc);
    if result.is_err() && st.doc.to_json().is_ok_and(|now| now != before) {
        st.doc.undo();
    }
    result
}

/// Grava as propriedades sem abrir um passo do desfazer (quem chama já abriu).
fn set_all(doc: &mut Document, id: ComponentId, values: &[(&str, Value)]) -> Result<(), String> {
    for (name, value) in values {
        // Uma lista escrita numa linha do diálogo (`id; @user`) vai como lista.
        let value = match (value.as_str(), doc.ui.get_prop(id, name)) {
            (Some(line), Ok(PropValue::List(_))) => PropValue::List(aylis_core::list_from_line(line)),
            _ => aylis_json::prop_from_json(&doc.ui, id, name, value)?,
        };
        doc.ui.set_prop(id, name, value).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// `listar_pedidos` → `ListarPedidos` (só letras sem acento e dígitos).
fn words(text: &str) -> String {
    text.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w[..1].to_ascii_uppercase() + &w[1..]).collect()
}

/// O nome do componente novo (`rot` + `ListarPedidos`), sem repetir no form.
fn component_name(doc: &Document, prefix: &str, text: &str) -> Option<String> {
    let words = words(text);
    if words.is_empty() {
        return None;
    }
    let name = format!("{prefix}{words}");
    std::iter::once(name.clone()).chain((2..).map(|n| format!("{name}{n}"))).find(|n| doc.ui.find_in(doc.root, n).is_none())
}

fn find(doc: &Document, name: &str) -> Result<ComponentId, String> {
    doc.ui.find_in(doc.root, name).ok_or_else(|| format!("não achei {name}"))
}

/// Cria (`place.route` vazio) ou muda uma rota. Devolve onde ela ficou.
pub fn save_route(state: &Shared, place: &Place, route: &Route) -> Result<Place, String> {
    let mut name = String::new();
    change(state, &place.form, |doc| {
        let id = if let Some(existing) = &place.route {
            let id = find(doc, existing)?;
            doc.begin_change();
            id
        } else {
            let module = find(doc, &place.module)?;
            doc.select(Some(module));
            let id = doc.add("ApiRoute", None)?;
            if let Some(n) = component_name(doc, "rot", &route.handler) {
                doc.ui.set_name(id, &n).map_err(|e| e.to_string())?;
            }
            id
        };
        name = doc.ui.name(id).unwrap_or_default().to_string();
        let list = |items: Value| if items.as_array().is_some_and(Vec::is_empty) { Value::from("") } else { items };
        let values = [
            ("kind", json!(route.kind.name())),
            ("methods", json!(if route.kind.is_live() { vec!["get".to_string()] } else { route.methods.names() })),
            ("path", json!(route.path)),
            ("access", json!(route.access.name())),
            ("permission", json!(route.permission)),
            ("handler", json!(route.handler)),
            ("summary", json!(route.summary)),
            ("description", json!(route.description)),
            ("replies", list(short_json(&json!(route.replies)))),
            ("deprecated", json!(route.deprecated)),
            ("params", list(short_json(&json!(route.params)))),
            ("rules", list(short_json(&json!(route.rules)))),
            ("stream_body", json!(route.stream_body)),
            ("max_body", json!(route.max_body)),
            ("max_concurrent", json!(route.max_concurrent)),
            ("lock_by", json!(route.lock_by)),
            ("lock_name", json!(route.lock_name)),
            ("when_busy", json!(route.when_busy.name())),
            ("rate_limit", json!(route.rate_limit)),
            ("rate_by", json!(route.rate_by.name())),
            ("repeat", json!(route.repeat.name())),
            ("repeat_window", json!(route.repeat_window)),
            ("cache_time", json!(route.cache_time)),
            ("cache_by", json!(route.cache_by.name())),
            ("cache_names", json!(route.cache_names)),
            ("cache_browser", json!(route.cache_browser)),
            ("cache_clear", json!(route.cache_clear)),
            ("compression", json!(route.compression.name())),
            ("enabled", json!(route.enabled)),
        ];
        set_all(doc, id, &values)?;
        doc.select(Some(id));
        Ok(())
    })?;
    Ok(Place { route: Some(name), ..place.clone() })
}

/// Os registros só com o que foi preenchido (o form fica curto).
fn short_json(items: &Value) -> Value {
    let items = items.as_array().into_iter().flatten().map(|item| {
        let mut v = item.clone();
        if let Some(o) = v.as_object_mut() {
            o.retain(|_, v| v.as_str() != Some("") && *v != Value::Bool(false));
        }
        v
    });
    Value::Array(items.collect())
}

/// Cria (`name` vazio) ou muda um módulo do DataModule `form`.
pub fn save_module(state: &Shared, form: &str, name: &str, module: &Module) -> Result<Place, String> {
    let mut saved = String::new();
    change(state, form, |doc| {
        let id = if name.is_empty() {
            let id = doc.add("ApiModule", None)?;
            if let Some(n) = component_name(doc, "mod", &module.title) {
                doc.ui.set_name(id, &n).map_err(|e| e.to_string())?;
            }
            id
        } else {
            let id = find(doc, name)?;
            doc.begin_change();
            id
        };
        saved = doc.ui.name(id).unwrap_or_default().to_string();
        set_all(doc, id, &[("title", json!(module.title)), ("path", json!(module.path)), ("description", json!(module.description)), ("enabled", json!(module.enabled))])?;
        doc.select(Some(id));
        Ok(())
    })?;
    Ok(Place { form: form.to_string(), module: saved, route: None })
}

/// Cria (`site.name` vazio) ou muda os arquivos de um site no DataModule `site.form`.
pub fn save_site(state: &Shared, site: &Site) -> Result<Place, String> {
    let mut saved = String::new();
    change(state, &site.form, |doc| {
        let id = if site.name.is_empty() {
            let id = doc.add("ApiFiles", None)?;
            if let Some(n) = component_name(doc, "site", &site.path).or_else(|| component_name(doc, "site", "app")) {
                doc.ui.set_name(id, &n).map_err(|e| e.to_string())?;
            }
            id
        } else {
            let id = find(doc, &site.name)?;
            doc.begin_change();
            id
        };
        saved = doc.ui.name(id).unwrap_or_default().to_string();
        let values = [
            ("path", json!(site.path)),
            ("source", json!(site.source.name())),
            ("folder", json!(site.folder)),
            ("index_page", json!(site.index)),
            ("single_page", json!(site.single_page)),
            ("cache_browser", json!(site.cache_browser)),
            ("enabled", json!(site.enabled)),
        ];
        set_all(doc, id, &values)?;
        doc.select(Some(id));
        Ok(())
    })?;
    Ok(Place { form: site.form.clone(), module: saved, route: None })
}

/// Grava a apresentação da API e quem vê a página da documentação.
pub fn save_docs(state: &Shared, server: &ServerInfo) -> Result<(), String> {
    change(state, &server.form, |doc| {
        let id = find(doc, &server.name)?;
        doc.begin_change();
        let values = [
            ("title", json!(server.title)),
            ("version", json!(server.version)),
            ("description", json!(server.description)),
            ("docs", json!(server.docs.name())),
            ("docs_path", json!(server.docs_path)),
            ("docs_page", json!(server.docs_page)),
        ];
        set_all(doc, id, &values)?;
        doc.select(Some(id));
        Ok(())
    })
}

/// Grava os sites que podem chamar a API pelo navegador.
pub fn save_cors(state: &Shared, server: &ServerInfo, origins: &[String], headers: &str) -> Result<(), String> {
    change(state, &server.form, |doc| {
        let id = find(doc, &server.name)?;
        doc.begin_change();
        set_all(doc, id, &[("cors_origins", json!(origins)), ("cors_headers", json!(aylis_core::list_from_line(headers)))])?;
        doc.select(Some(id));
        Ok(())
    })
}

/// Exclui a rota, o site ou o módulo com as rotas dele. A função já escrita fica no fonte.
pub fn delete(state: &Shared, place: &Place) -> Result<(), String> {
    change(state, &place.form, |doc| {
        let name = place.route.as_ref().unwrap_or(&place.module);
        let id = find(doc, name)?;
        doc.select(Some(id));
        if doc.delete_selected() { Ok(()) } else { Err(format!("não consegui excluir {name}")) }
    })
}

/// Confere a rota no lugar dela, com as outras do projeto: o mesmo que a API confere ao ligar.
pub fn validate(modules: &[Module], place: &Place, mut route: Route) -> Result<(), String> {
    // A nova ainda não tem nome: um que nenhum componente tem, para achar os problemas dela.
    if route.name.is_empty() {
        route.name = "\u{0}".into();
    }
    let name = route.name.clone();
    let mut modules = modules.to_vec();
    let at = modules.iter().position(|m| m.form == place.form && m.name == place.module).ok_or("escolha o módulo")?;
    // O módulo e a rota no fim: o problema de uma repetição sai na última das duas.
    let mut module = modules.remove(at);
    module.routes.retain(|r| r.name != name);
    module.routes.push(route);
    modules.push(module);
    model::check(&modules).into_iter().find(|p| !p.pending && p.form == place.form && p.component == name).map_or(Ok(()), |p| Err(p.message))
}

// ===========================================================================
// A tela
// ===========================================================================

/// O que a tela guarda enquanto está aberta.
#[derive(Default)]
struct View {
    routes: Routes,
    selected: Option<Place>,
    /// As linhas na tela, para marcar a escolhida sem refazer a lista (refazer no primeiro clique
    /// perderia o duplo).
    rows: Vec<(ComponentId, Place)>,
}

type Redraw = Rc<dyn Fn(&mut Ui)>;
type Reload = Rc<dyn Fn(&mut Ui, Option<Place>)>;
/// Abre o fonte de um DataModule (`form`) na função `handler` e sai da tela das rotas.
type GoTo = Rc<dyn Fn(&mut Ui, &str, &str)>;

/// O "→" ao lado do handler, como no inspetor de objetos: grava o cadastro (com OK) e abre o
/// fonte na função dele. O botão vai antes da caixa do handler, que ocupa o resto da linha.
fn handler_button(ui: &mut Ui, line: ComponentId) -> ComponentId {
    let b = ui.add(Button::new("→"), line);
    ui.control_mut(b).unwrap().set_align(Align::Right).set_width(32.0).set_margins([4.0, 0.0, 0.0, 0.0]).set_padding(0.0).set_style("flat");
    let _ = ui.set_prop(b, "hint", "Gravar e abrir o fonte nesta função");
    b
}

/// Liga o "→" de um cadastro: marca a ida ao fonte e fecha com OK. A marca volta a falso se o
/// OK for recusado (o erro aparece no rodapé e o diálogo fica aberto).
fn go_on_ok(ui: &mut Ui, button: ComponentId, form: ComponentId) -> Rc<std::cell::Cell<bool>> {
    let go = Rc::new(std::cell::Cell::new(false));
    let flag = go.clone();
    ui.on_click(button, move |ui, _| {
        flag.set(true);
        ui.set_modal_result(form, ModalResult::Ok);
    });
    go
}

/// O conferir de um cadastro com o "→": um erro desfaz a ida ao fonte.
fn checked_go(go: &Rc<std::cell::Cell<bool>>, result: Result<(), String>) -> Result<(), String> {
    if result.is_err() {
        go.set(false);
    }
    result
}

/// Um diálogo só com o Fechar (sem OK e Cancelar).
pub(crate) fn only_close(ui: &mut Ui, d: &Dialog) {
    for child in ui.children(d.footer).to_vec() {
        if ui.class_name(child) == Some("Button") {
            ui.free(child);
        }
    }
    let close = ui.add(Button::new("Fechar"), d.footer);
    ui.control_mut(close).unwrap().set_align(Align::Right).set_width(110.0);
    let _ = ui.set_prop(close, "modal_result", "cancel");
}

/// Projeto → Rotas da API…: no projeto de API, a aba fixa; nos outros (um console ainda sem o
/// `ApiServer`), a janela.
pub fn open_screen(ui: &mut Ui, state: &Shared, ids: &Ids) {
    if is_api_project(state) {
        state.borrow_mut().routes_view = true;
        show_tab(ui, state, ids);
        refresh(ui, state, ids);
    } else {
        open(ui, state, ids);
    }
}

/// A tela das rotas numa janela.
pub fn open(ui: &mut Ui, state: &Shared, ids: &Ids) {
    if state.borrow().project.is_none() {
        state.borrow_mut().status = "Abra um projeto primeiro".into();
        return;
    }
    let d = new_dialog(ui, "Rotas da API", 1070.0, 680.0);
    only_close(ui, &d);
    let form = d.form;
    let screen = mount(ui, state, ids, &d, Rc::new(move |ui: &mut Ui| ui.set_modal_result(form, ModalResult::Cancel)));
    crate::dialogs::close_on_escape(ui, form);
    let _ = ui.show_modal(form, move |ui, _| {
        // A ação de editar aponta para a lista, e a lista para ela: quebra o ciclo.
        screen.edit_action.borrow_mut().take();
        ui.free(form);
    });
}

/// O que fica da tela montada: para reler as rotas e para soltar o ciclo da ação de editar.
struct Screen {
    view: Rc<RefCell<View>>,
    reload: Reload,
    edit_action: Rc<RefCell<Option<Redraw>>>,
}

thread_local! {
    /// A tela da aba fixa (o lugar dela e o que ela deixou), montada na primeira vez que aparece.
    static TAB: RefCell<Option<(ComponentId, std::path::PathBuf, Screen)>> = const { RefCell::new(None) };
    /// O projeto aberto tem um `ApiServer` gravado (pela pasta dele): a leitura dos forms só se
    /// repete quando o projeto muda ou a tela das rotas relê.
    static SERVER_ON_DISK: RefCell<Option<(std::path::PathBuf, bool)>> = const { RefCell::new(None) };
}

/// O projeto aberto é uma API: um console ou um serviço com um `ApiServer` (gravado ou num
/// DataModule aberto). Ele ganha a aba fixa "Rotas da API"; os outros não veem nada da API.
pub fn is_api_project(state: &Shared) -> bool {
    let st = state.borrow();
    let Some(project) = st.project.as_ref().filter(|p| p.kind.serves_api()) else { return false };
    let open = (0..st.tab_count()).filter_map(|i| st.tab(i)).any(|d| d.ui.components().any(|c| d.ui.class_name(c) == Some("ApiServer")));
    if open {
        return true;
    }
    let dir = project.dir().to_path_buf();
    if let Some(known) = SERVER_ON_DISK.with(|s| s.borrow().as_ref().filter(|(d, _)| *d == dir).map(|(_, v)| *v)) {
        return known;
    }
    let found = aylis_tools::apiroutes::server(project).is_some();
    SERVER_ON_DISK.with(|s| *s.borrow_mut() = Some((dir, found)));
    found
}

/// Mostra a aba fixa: monta a tela na primeira vez (ou num projeto novo) e relê as rotas, que
/// podem ter mudado no designer, no desfazer ou pelo MCP.
pub fn show_tab(ui: &mut Ui, state: &Shared, ids: &Ids) {
    let Some(dir) = state.borrow().project.as_ref().map(|p| p.dir().to_path_buf()) else { return };
    let host = ids.routes_host;
    let current = TAB.with(|t| t.borrow().as_ref().filter(|(h, d, _)| *h == host && *d == dir && !ui.children(host).is_empty()).map(|(_, _, s)| (s.reload.clone(), s.view.borrow().selected.clone())));
    if let Some((reload, selected)) = current {
        reload(ui, selected);
        return;
    }
    if let Some((_, _, old)) = TAB.with(|t| t.borrow_mut().take()) {
        old.edit_action.borrow_mut().take();
    }
    clear(ui, host);
    let page = ui.add(Layout::default(), host);
    ui.control_mut(page).unwrap().set_align(Align::Client);
    let mut screen = None;
    crate::dialogs::embed(page, || {
        let d = new_dialog(ui, "Rotas da API", 1070.0, 680.0);
        // "Código" leva ao editor: o centro sai da aba das rotas.
        let leave: Redraw = {
            let state = state.clone();
            Rc::new(move |_: &mut Ui| state.borrow_mut().routes_view = false)
        };
        screen = Some(mount(ui, state, ids, &d, leave));
    });
    if let Some(screen) = screen {
        TAB.with(|t| *t.borrow_mut() = Some((host, dir, screen)));
    }
}

/// Monta a tela das rotas no diálogo `d` (a janela ou a aba fixa). `leave` sai dela (o
/// "Código", que abre o editor).
fn mount(ui: &mut Ui, state: &Shared, ids: &Ids, d: &Dialog, leave: Redraw) -> Screen {
    let head = label(ui, d.body, "", Align::Top, 24.0);
    muted(ui, head);
    // Duas linhas (criar e a configuração da API; mudar o escolhido e o filtro), para caber também
    // na aba fixa, mais estreita que a janela.
    let tools = bar(ui, d.body, Align::Top, 34.0);
    ui.control_mut(tools).unwrap().set_margins([0.0, 4.0, 0.0, 0.0]);
    // Um botão só para criar, com o que cria no menu dele (pedido do autor em 18/12).
    let new = tool(ui, tools, "+ Novo ▾", 104.0, "");
    let _ = ui.set_prop(new, "hint", "Criar uma rota, um módulo, uma tabela, uma tarefa ou um site");
    let menu = ui.add(PopupMenu::default(), d.body);
    let item = |ui: &mut Ui, text: &str, hint: &str| {
        let i = ui.add(MenuItem::new(text), menu);
        let _ = ui.set_prop(i, "hint", hint);
        i
    };
    let new_route = item(ui, "Rota", "Uma rota no módulo escolhido");
    let new_module = item(ui, "Módulo", "Agrupa as rotas de um assunto, com o mesmo começo de caminho");
    let new_table = item(ui, "Tabela", "Uma tabela do banco na API, sem código");
    let new_task = item(ui, "Tarefa", "Uma tarefa agendada");
    let new_site = item(ui, "Site", "Os arquivos que a API entrega (o frontend)");
    ui.on_click(new, move |ui, sender| {
        if let Some(r) = ui.absolute_rect(sender) {
            PopupMenu::popup_beside(ui, menu, r, sender);
        }
    });
    let import_it = tool(ui, tools, "Importar OpenAPI…", 150.0, "flat");
    let docs = tool(ui, tools, "Documentação…", 130.0, "flat");
    let stats = tool(ui, tools, "Estatísticas…", 110.0, "flat");
    let cors = tool(ui, tools, "CORS…", 70.0, "flat");
    let tools = bar(ui, d.body, Align::Top, 34.0);
    ui.control_mut(tools).unwrap().set_margins([0.0, 4.0, 0.0, 0.0]);
    let change_it = tool(ui, tools, "Editar…", 84.0, "flat");
    let remove = tool(ui, tools, "Excluir", 84.0, "flat");
    let code = tool(ui, tools, "Código", 84.0, "flat");
    let test = tool(ui, tools, "Testar…", 84.0, "flat");
    let here = crate::lite::can(crate::lite::Capability::Build);
    ui.control_mut(code).unwrap().set_visible(here);
    ui.control_mut(test).unwrap().set_visible(here);
    ui.control_mut(import_it).unwrap().set_visible(here);
    let filter = ui.add(Edit::new(""), tools);
    ui.control_mut(filter).unwrap().set_align(Align::Right).set_width(200.0);
    let _ = ui.set_prop(filter, "placeholder", "Filtrar por rota ou handler");
    let detail = label(ui, d.body, "", Align::Bottom, 40.0);
    let _ = ui.set_prop(detail, "wrap", true);
    let list = framed_list(ui, d.body);

    let view = Rc::new(RefCell::new(View::default()));
    let error = d.error;
    let fail = move |ui: &mut Ui, e: &str| {
        let text = if e.is_empty() { String::new() } else { format!("⚠ {}", ui.tr(e)) };
        let _ = ui.set_prop(error, "text", text);
    };

    let show_detail: Redraw = {
        let view = view.clone();
        Rc::new(move |ui: &mut Ui| {
            let (text, bad) = detail_text(ui, &view.borrow());
            let color = ui.theme().color(if bad { "warning" } else { "text_muted" });
            let _ = ui.set_prop(detail, "text", text);
            let _ = ui.set_prop(detail, "color", color);
        })
    };
    // O duplo clique edita, como o botão (as linhas nascem antes da ação).
    let edit_action: Rc<RefCell<Option<Redraw>>> = Rc::default();
    let draw: Redraw = {
        let (view, show_detail, edit_action) = (view.clone(), show_detail.clone(), edit_action.clone());
        Rc::new(move |ui: &mut Ui| {
            let wanted = text_of(ui, filter).to_lowercase();
            let text = head_text(ui, &view.borrow().routes);
            let _ = ui.set_prop(head, "text", text);
            let rows = draw_list(ui, list, &view.borrow(), &wanted);
            for (id, place) in &rows {
                let (view, show_detail, place, edit_action) = (view.clone(), show_detail.clone(), place.clone(), edit_action.clone());
                ui.on_click(*id, move |ui, _| {
                    let rows = {
                        let mut v = view.borrow_mut();
                        v.selected = Some(place.clone());
                        v.rows.clone()
                    };
                    for (id, p) in rows {
                        set_row_selected(ui, id, p == place);
                    }
                    show_detail(ui);
                });
                ui.on(*id, "on_dbl_click", move |ui, _, _| {
                    let action = edit_action.borrow().clone();
                    if let Some(f) = action {
                        f(ui);
                    }
                });
            }
            view.borrow_mut().rows = rows;
            show_detail(ui);
            crate::lang::translate(ui);
        })
    };
    // Relê as rotas depois de uma mudança e escolhe `place`.
    let reload: Reload = {
        let (view, state, ids, draw) = (view.clone(), state.clone(), *ids, draw.clone());
        Rc::new(move |ui: &mut Ui, place: Option<Place>| {
            SERVER_ON_DISK.with(|s| s.borrow_mut().take());
            {
                let mut v = view.borrow_mut();
                v.routes = Routes::load(&state);
                v.selected = place;
            }
            draw(ui);
            refresh(ui, &state, &ids);
        })
    };
    view.borrow_mut().routes = Routes::load(state);
    draw(ui);
    // O "Código" e o "→" dos cadastros: grava o form, gera o esqueleto que faltar e abre na função.
    let go_to: GoTo = {
        let (state, ids) = (state.clone(), *ids);
        Rc::new(move |ui: &mut Ui, data_module: &str, handler: &str| {
            crate::actions::open_project_form(&state, data_module);
            crate::actions::open_code(ui, &state, Some(handler));
            leave(ui);
            refresh(ui, &state, &ids);
        })
    };
    {
        let draw = draw.clone();
        ui.on(filter, "on_change", move |ui, _, _| draw(ui));
    }
    {
        let (view, state, reload, go_to) = (view.clone(), state.clone(), reload.clone(), go_to.clone());
        ui.on_click(new_route, move |ui, _| {
            fail(ui, "");
            let (routes, place) = {
                let v = view.borrow();
                // No módulo escolhido; sem escolha, no primeiro.
                (v.routes.clone(), v.selected.clone().filter(|p| v.routes.module(p).is_some()).or_else(|| v.routes.modules.first().map(Place::of)))
            };
            match place {
                Some(place) => route_dialog(ui, &state, routes, &Place { route: None, ..place }, reload.clone(), go_to.clone()),
                None => fail(ui, "crie um módulo antes: ele agrupa as rotas e dá o começo do caminho"),
            }
        });
    }
    {
        let (state, reload) = (state.clone(), reload.clone());
        ui.on_click(new_module, move |ui, _| {
            fail(ui, "");
            module_dialog(ui, &state, None, reload.clone());
        });
    }
    {
        let (view, state, reload, go_to) = (view.clone(), state.clone(), reload.clone(), go_to.clone());
        ui.on_click(new_table, move |ui, _| {
            fail(ui, "");
            let (routes, place) = {
                let v = view.borrow();
                (v.routes.clone(), v.selected.clone().filter(|p| v.routes.module(p).is_some()).or_else(|| v.routes.modules.first().map(Place::of)))
            };
            match place {
                Some(place) => more::table_dialog(ui, &state, &routes, &Place { route: None, ..place }, reload.clone(), go_to.clone()),
                None => fail(ui, "crie um módulo antes: ele agrupa as rotas e dá o começo do caminho"),
            }
        });
    }
    {
        let (view, state, reload, go_to) = (view.clone(), state.clone(), reload.clone(), go_to.clone());
        ui.on_click(new_task, move |ui, _| {
            fail(ui, "");
            let server = view.borrow().routes.server.clone();
            match server {
                Some(server) => more::task_dialog(ui, &state, model::Task { form: server.form, enabled: true, ..Default::default() }, reload.clone(), go_to.clone()),
                None => fail(ui, "o projeto não tem um ApiServer: ponha um no DataModule principal"),
            }
        });
    }
    {
        let (state, reload) = (state.clone(), reload.clone());
        ui.on_click(import_it, move |ui, _| {
            fail(ui, "");
            let Some(dir) = state.borrow().project.as_ref().map(|p| p.dir()) else { return };
            let Some(file) = crate::files::FileDialog::new().add_filter("OpenAPI (Swagger)", &["json"]).set_directory(dir).pick_file() else { return };
            match import(&state, &file) {
                Ok(done) => {
                    reload(ui, None);
                    more::imported_dialog(ui, &done);
                }
                Err(e) => fail(ui, &e),
            }
        });
    }
    {
        let (view, state, reload) = (view.clone(), state.clone(), reload.clone());
        ui.on_click(new_site, move |ui, _| {
            fail(ui, "");
            let routes = view.borrow().routes.clone();
            match &routes.server {
                Some(server) => {
                    let site = Site { form: server.form.clone(), source: ApiFilesSource::Project, folder: "assets/site".into(), ..Default::default() };
                    site_dialog(ui, &state, &routes, site, reload.clone());
                }
                None => fail(ui, "o projeto não tem um ApiServer: ponha um no DataModule principal"),
            }
        });
    }
    {
        let (view, state, reload, go_to) = (view.clone(), state.clone(), reload.clone(), go_to.clone());
        let action: Redraw = Rc::new(move |ui: &mut Ui| {
            fail(ui, "");
            let (routes, place) = {
                let v = view.borrow();
                (v.routes.clone(), v.selected.clone())
            };
            match place {
                Some(p) if routes.table(&p).is_some() => more::table_dialog(ui, &state, &routes, &p, reload.clone(), go_to.clone()),
                Some(p) if p.route.is_some() => route_dialog(ui, &state, routes, &p, reload.clone(), go_to.clone()),
                Some(p) if routes.site(&p).is_some() => {
                    let site = routes.site(&p).cloned().unwrap_or_default();
                    site_dialog(ui, &state, &routes, site, reload.clone());
                }
                Some(p) if routes.task(&p).is_some() => {
                    let task = routes.task(&p).cloned().unwrap_or_default();
                    more::task_dialog(ui, &state, task, reload.clone(), go_to.clone());
                }
                Some(p) => module_dialog(ui, &state, routes.module(&p).cloned(), reload.clone()),
                None => fail(ui, "escolha uma rota ou um módulo"),
            }
        });
        *edit_action.borrow_mut() = Some(action.clone());
        ui.on_click(change_it, move |ui, _| action(ui));
    }
    {
        let (view, state, reload, ids) = (view.clone(), state.clone(), reload.clone(), *ids);
        ui.on_click(remove, move |ui, _| {
            fail(ui, "");
            let Some(place) = view.borrow().selected.clone() else { return fail(ui, "escolha uma rota ou um módulo") };
            // Só o módulo com rotas pergunta: uma rota volta com o desfazer.
            let count = if place.route.is_none() { view.borrow().routes.module(&place).map_or(0, |m| m.routes.len()) } else { 0 };
            let delete_it = {
                let (state, reload) = (state.clone(), reload.clone());
                move |ui: &mut Ui| match delete(&state, &place) {
                    Ok(()) => {
                        let back = place.route.is_some().then(|| Place { route: None, ..place.clone() });
                        reload(ui, back);
                    }
                    Err(e) => fail(ui, &e),
                }
            };
            if count > 0 {
                let question = ui.tr("Excluir o módulo com as {0} rotas dele?").replace("{0}", &count.to_string());
                crate::actions::confirm(ui, &state, &ids, &question, delete_it);
            } else {
                delete_it(ui);
            }
        });
    }
    {
        let (view, go_to) = (view.clone(), go_to.clone());
        ui.on_click(code, move |ui, _| {
            fail(ui, "");
            let found = {
                let v = view.borrow();
                v.selected.as_ref().and_then(|p| {
                    let own = v.routes.table(p).map(|(t, _)| (p.form.clone(), t.handler.clone())).or_else(|| v.routes.task(p).map(|t| (p.form.clone(), t.handler.clone())));
                    own.or_else(|| v.routes.route(p).map(|(m, r)| (m.form.clone(), r.handler.clone())))
                })
            };
            match found {
                Some((_, handler)) if handler.trim().is_empty() => fail(ui, "sem handler: diga a função no cadastro"),
                Some((data_module, handler)) => go_to(ui, &data_module, &handler),
                None => fail(ui, "escolha uma rota"),
            }
        });
    }
    {
        let (view, state, reload) = (view.clone(), state.clone(), reload.clone());
        ui.on_click(docs, move |ui, _| {
            fail(ui, "");
            let (server, selected) = {
                let v = view.borrow();
                (v.routes.server.clone(), v.selected.clone())
            };
            match server {
                Some(server) => docs_dialog(ui, &state, server, Rc::new({
                    let reload = reload.clone();
                    move |ui: &mut Ui| reload(ui, selected.clone())
                })),
                None => fail(ui, "o projeto não tem um ApiServer: ponha um no DataModule principal"),
            }
        });
    }
    {
        let (view, state, reload) = (view.clone(), state.clone(), reload.clone());
        ui.on_click(cors, move |ui, _| {
            fail(ui, "");
            let (server, selected) = {
                let v = view.borrow();
                (v.routes.server.clone(), v.selected.clone())
            };
            match server {
                Some(server) => cors_dialog(ui, &state, server, Rc::new({
                    let reload = reload.clone();
                    move |ui: &mut Ui| reload(ui, selected.clone())
                })),
                None => fail(ui, "o projeto não tem um ApiServer: ponha um no DataModule principal"),
            }
        });
    }
    {
        let (view, state, reload) = (view.clone(), state.clone(), reload.clone());
        ui.on_click(stats, move |ui, _| {
            fail(ui, "");
            let (server, selected) = {
                let v = view.borrow();
                (v.routes.server.clone(), v.selected.clone())
            };
            match server {
                Some(server) => stats::stats_dialog(ui, &state, server, Rc::new({
                    let reload = reload.clone();
                    move |ui: &mut Ui| reload(ui, selected.clone())
                })),
                None => fail(ui, "o projeto não tem um ApiServer: ponha um no DataModule principal"),
            }
        });
    }
    {
        let view = view.clone();
        ui.on_click(test, move |ui, _| {
            fail(ui, "");
            let found = {
                let v = view.borrow();
                v.selected.as_ref().and_then(|p| v.routes.route(p)).map(|(m, r)| (v.routes.server.clone(), m.clone(), r.clone()))
            };
            match found {
                // Uma conexão que fica aberta e as rotas de uma tabela se testam na página da documentação,
                // com o programa ligado.
                Some((Some(server), module, route)) if route.kind.is_live() || route.table.is_some() => {
                    let opened = aylis_tools::apiroutes::docs_url(&server, &module, &route).and_then(|url| if crate::actions::running_tests() { Err(url) } else { aylis_tools::shell::open(&url) });
                    if let Err(e) = opened {
                        fail(ui, &e);
                    }
                }
                Some((Some(server), module, route)) => test_dialog(ui, server, module, route),
                Some((None, ..)) => fail(ui, "o projeto não tem um ApiServer: ponha um no DataModule principal"),
                None => fail(ui, "escolha uma rota"),
            }
        });
    }
    crate::lang::translate(ui);
    Screen { view, reload, edit_action }
}

/// Onde a API atende e quantas rotas ela tem.
fn head_text(ui: &Ui, routes: &Routes) -> String {
    let count: usize = routes.modules.iter().map(|m| m.routes.len()).sum();
    let counts = ui.tr("Rotas: {0}   ·   Módulos: {1}").replace("{0}", &count.to_string()).replace("{1}", &routes.modules.len().to_string());
    match &routes.server {
        Some(s) => format!("{}{}   ·   {}.{}   ·   {counts}", s.origin(), model::join_path(&[&s.base_path]).trim_end_matches('/'), s.form, s.name),
        None => format!("{}   ·   {counts}", ui.tr("O projeto não tem um ApiServer")),
    }
}

/// O rodapé da lista: os problemas do escolhido ou o resumo dele.
fn detail_text(ui: &Ui, view: &View) -> (String, bool) {
    let Some(place) = &view.selected else {
        let n = view.routes.problems.len();
        return if n == 0 { (String::new(), false) } else { (format!("⚠ {}", ui.tr("Rotas com aviso: {0}").replace("{0}", &n.to_string())), true) };
    };
    let component = place.route.as_ref().unwrap_or(&place.module);
    let problems = view.routes.problems_of(&place.form, component);
    if !problems.is_empty() {
        return (problems.iter().map(|p| format!("⚠ {}", p.message)).collect::<Vec<_>>().join("\n"), true);
    }
    let own = view.routes.site(place).map(|s| site_text(ui, s)).or_else(|| view.routes.task(place).map(|t| more::task_text(ui, t))).or_else(|| view.routes.table(place).map(|(t, _)| more::table_text(ui, t)));
    let summary = own.or_else(|| view.routes.route(place).map(|(_, r)| r.summary.clone())).unwrap_or_default();
    (if summary.is_empty() { format!("{}.{component}", place.form) } else { format!("{}.{component}   ·   {summary}", place.form) }, false)
}

/// A cor de cada método, dos tokens do tema.
fn method_color(route: &Route) -> &'static str {
    match route.method {
        _ if route.kind.is_live() => "info",
        ApiMethod::Get => "success",
        ApiMethod::Post => "primary",
        ApiMethod::Put | ApiMethod::Patch => "warning",
        ApiMethod::Delete => "danger",
    }
}

/// Os textos de uma linha.
fn labels_of(ui: &Ui, line: ComponentId) -> Vec<ComponentId> {
    ui.children(line).iter().copied().filter(|&c| ui.get::<Label>(c).is_some()).collect()
}

fn draw_list(ui: &mut Ui, list: ComponentId, view: &View, filter: &str) -> Vec<(ComponentId, Place)> {
    clear(ui, list);
    let mut rows = Vec::new();
    let routes = &view.routes;
    if routes.modules.is_empty() && routes.sites.is_empty() && routes.tasks.is_empty() {
        let l = label(ui, list, "Nenhuma rota ainda. Comece por um módulo (+ Novo → Módulo): ele agrupa as rotas de um assunto, com o mesmo começo de caminho.", Align::Top, 48.0);
        let _ = ui.set_prop(l, "wrap", true);
        muted(ui, l);
        return rows;
    }
    for m in &routes.modules {
        let matches = |r: &&Route| {
            let text = format!("{} {} {} {} {}", m.label(), r.verbs(), m.full_path(routes.base(), r), r.handler, r.summary).to_lowercase();
            filter.split_whitespace().all(|w| text.contains(w))
        };
        // Uma linha por componente: a rota com vários métodos aparece uma vez, com todos eles.
        let shown: Vec<&Route> = m.routes.iter().filter(|r| r.table.is_none() && r.is_first_method()).filter(matches).collect();
        let tables: Vec<_> = model::tables_of(&m.routes).into_iter().filter(|t| m.routes.iter().filter(|r| r.table.as_ref().is_some_and(|o| std::sync::Arc::ptr_eq(&o.table, t))).any(|r| matches(&r))).collect();
        if shown.is_empty() && tables.is_empty() && !filter.is_empty() {
            continue;
        }
        let place = Place::of(m);
        let title = row(ui, list, m.label(), 0.0, view.selected.as_ref() == Some(&place), 32.0);
        ui.control_mut(title).unwrap().set_margins([0.0, 6.0, 0.0, 1.0]);
        for l in labels_of(ui, title) {
            let _ = ui.set_prop(l, "bold", true);
        }
        let off = if m.enabled { String::new() } else { format!("   ·   {}", ui.tr("desligado")) };
        let info = label(ui, title, &format!("{}   ·   {}{off}", model::join_path(&[routes.base(), &m.path]), m.form), Align::Right, 420.0);
        let _ = ui.set_prop(info, "h_align", "trailing");
        ui.control_mut(info).unwrap().set_margins([0.0, 0.0, 10.0, 0.0]);
        muted(ui, info);
        rows.push((title, place));
        for r in shown {
            let place = Place { route: Some(r.name.clone()), ..Place::of(m) };
            let line = row(ui, list, &m.full_path(routes.base(), r), 0.0, view.selected.as_ref() == Some(&place), 28.0);
            let problem = !routes.problems_of(&m.form, &r.name).is_empty();
            let handler = if r.handler.is_empty() { ui.tr("sem handler") } else { r.handler.clone() };
            let h = label(ui, line, &format!("{}{handler}", if problem { "⚠ " } else { "" }), Align::Right, 210.0);
            let a = label(ui, line, &access(ui, r), Align::Right, 210.0);
            let verbs = r.verbs();
            let method = label(ui, line, &verbs, Align::Left, if verbs.len() > 6 { 120.0 } else { 74.0 });
            ui.control_mut(method).unwrap().set_margins([18.0, 0.0, 0.0, 0.0]);
            let _ = ui.set_prop(method, "bold", true);
            muted(ui, a);
            if m.enabled && r.enabled {
                let color = ui.theme().color(method_color(r));
                let _ = ui.set_prop(method, "color", color);
            } else {
                for l in labels_of(ui, line) {
                    muted(ui, l);
                }
            }
            if problem {
                let color = ui.theme().color("warning");
                let _ = ui.set_prop(h, "color", color);
            }
            rows.push((line, place));
        }
        for t in tables {
            let first = m.routes.iter().find(|r| r.name == t.name);
            for (d, master) in std::iter::once((&**t, None)).chain(t.details.iter().map(|d| (d, Some(t)))) {
                let place = Place { route: Some(d.name.clone()), ..Place::of(m) };
                let part = if d.path.is_empty() && master.is_some() { d.short_name() } else { &d.path };
                let path = match master {
                    Some(t) => format!("    {}", model::join_path(&[&t.path, "…", part])),
                    None => model::join_path(&[routes.base(), &m.path, part]),
                };
                let line = row(ui, list, &path, 0.0, view.selected.as_ref() == Some(&place), 28.0);
                let problem = !routes.problems_of(&m.form, &d.name).is_empty();
                let h = label(ui, line, &format!("{}{}", if problem { "⚠ " } else { "" }, more::table_text(ui, d)), Align::Right, 340.0);
                if master.is_none() {
                    let text = first.map(|r| access(ui, r)).unwrap_or_default();
                    let a = label(ui, line, &text, Align::Right, 130.0);
                    muted(ui, a);
                }
                let kind = label(ui, line, "TABELA", Align::Left, 74.0);
                ui.control_mut(kind).unwrap().set_margins([18.0, 0.0, 0.0, 0.0]);
                let _ = ui.set_prop(kind, "bold", true);
                let color = ui.theme().color("primary");
                let _ = ui.set_prop(kind, "color", color);
                if problem {
                    let color = ui.theme().color("warning");
                    let _ = ui.set_prop(h, "color", color);
                } else if !m.enabled || !t.enabled || !d.enabled {
                    for l in labels_of(ui, line) {
                        muted(ui, l);
                    }
                }
                rows.push((line, place));
            }
        }
    }
    let shown: Vec<&model::Task> = routes.tasks.iter().filter(|t| {
        let text = format!("tarefa {} {}", t.name, t.handler).to_lowercase();
        filter.split_whitespace().all(|w| text.contains(w))
    }).collect();
    if !shown.is_empty() {
        let title = label(ui, list, "Tarefas agendadas", Align::Top, 32.0);
        ui.control_mut(title).unwrap().set_margins([10.0, 6.0, 0.0, 1.0]);
        let _ = ui.set_prop(title, "bold", true);
    }
    for t in shown {
        let place = Place::of_task(t);
        let line = row(ui, list, &format!("{}.{}", t.form, t.name), 0.0, view.selected.as_ref() == Some(&place), 28.0);
        let problem = !routes.problems_of(&t.form, &t.name).is_empty();
        let info = label(ui, line, &format!("{}{}", if problem { "⚠ " } else { "" }, more::task_text(ui, t)), Align::Right, 420.0);
        let kind = label(ui, line, "TAREFA", Align::Left, 74.0);
        ui.control_mut(kind).unwrap().set_margins([18.0, 0.0, 0.0, 0.0]);
        let _ = ui.set_prop(kind, "bold", true);
        muted(ui, info);
        if problem {
            let color = ui.theme().color("warning");
            let _ = ui.set_prop(info, "color", color);
        }
        rows.push((line, place));
    }
    let shown: Vec<&Site> = routes.sites.iter().filter(|s| {
        let text = format!("site {} {} {}", s.name, s.full_path(), s.folder).to_lowercase();
        filter.split_whitespace().all(|w| text.contains(w))
    }).collect();
    if !shown.is_empty() {
        let title = label(ui, list, "Sites (os arquivos que a API entrega)", Align::Top, 32.0);
        ui.control_mut(title).unwrap().set_margins([10.0, 6.0, 0.0, 1.0]);
        let _ = ui.set_prop(title, "bold", true);
    }
    for s in shown {
        let place = Place::of_site(s);
        let line = row(ui, list, &s.full_path(), 0.0, view.selected.as_ref() == Some(&place), 28.0);
        let problem = !routes.problems_of(&s.form, &s.name).is_empty();
        let info = label(ui, line, &format!("{}{}", if problem { "⚠ " } else { "" }, site_text(ui, s)), Align::Right, 420.0);
        let kind = label(ui, line, "SITE", Align::Left, 74.0);
        ui.control_mut(kind).unwrap().set_margins([18.0, 0.0, 0.0, 0.0]);
        let _ = ui.set_prop(kind, "bold", true);
        muted(ui, info);
        if problem {
            let color = ui.theme().color("warning");
            let _ = ui.set_prop(info, "color", color);
        }
        if !s.enabled {
            for l in labels_of(ui, line) {
                muted(ui, l);
            }
        }
        rows.push((line, place));
    }
    rows
}

/// De onde vêm os arquivos de um site.
fn site_text(ui: &Ui, site: &Site) -> String {
    let source = ui.tr(SOURCES[site.source.index()]);
    let off = if site.enabled { String::new() } else { format!("   ·   {}", ui.tr("desligado")) };
    if site.source == ApiFilesSource::Memory || site.folder.is_empty() { format!("{source}{off}") } else { format!("{}   ·   {source}{off}", site.folder) }
}

/// O acesso na lista (as permissões vão como estão; o resto, traduzido).
fn access(ui: &Ui, route: &Route) -> String {
    let text = aylis_tools::apiroutes::access_text(route);
    if route.permissions().is_empty() { ui.tr(&text) } else { text }
}

// ===========================================================================
// Os cadastros
// ===========================================================================

/// Os métodos, na ordem do [`ApiMethod`], e depois os tipos que ficam abertos (sempre GET).
const METHODS: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "WebSocket (conexão aberta, nos dois sentidos)", "Eventos (conexão aberta, só do servidor)"];

/// Os métodos da rota: o do combo e os marcados em "Também atende" (a que fica aberta, só GET).
fn methods_of(ui: &Ui, also: &[ComponentId], kind: ApiRouteKind, first: ApiMethod) -> aylis_api::ApiMethods {
    if kind.is_live() {
        return aylis_api::ApiMethods::GET;
    }
    also.iter().enumerate().filter(|(_, c)| checked(ui, **c)).filter_map(|(i, _)| ApiMethod::from_index(i)).fold(first.into(), |all, m| all | m.into())
}

/// O tipo e o método escolhidos no combo dos [`METHODS`].
fn kind_and_method(ui: &Ui, combo: ComponentId) -> (ApiRouteKind, ApiMethod) {
    match index_of(ui, combo) {
        5 => (ApiRouteKind::WebSocket, ApiMethod::Get),
        6 => (ApiRouteKind::Events, ApiMethod::Get),
        n => (ApiRouteKind::Request, ApiMethod::from_index(n).unwrap_or_default()),
    }
}
/// Na ordem do [`ApiAccess`].
const ACCESS: [&str; 2] = ["Autenticada", "Pública"];

fn index_of(ui: &Ui, id: ComponentId) -> usize {
    ui.get::<ComboBox>(id).map_or(0, |c| c.item_index.max(0) as usize)
}

/// O texto de um combo que aceita escrever.
fn free_text_of(ui: &Ui, id: ComponentId) -> String {
    ui.get::<ComboBox>(id).map(|c| c.text().trim().to_string()).unwrap_or_default()
}

fn checked(ui: &Ui, id: ComponentId) -> bool {
    ui.get::<CheckBox>(id).is_some_and(|c| c.checked)
}

fn check_box(ui: &mut Ui, body: ComponentId, text: &str, on: bool) -> ComponentId {
    let line = field(ui, body, "");
    let c = ui.add(CheckBox::new(text), line);
    ui.control_mut(c).unwrap().set_align(Align::Client);
    let _ = ui.set_prop(c, "checked", on);
    c
}

/// Um combo em que também dá para escrever.
fn free_combo(ui: &mut Ui, parent: ComponentId, items: &[&str], value: &str, placeholder: &str) -> ComponentId {
    let c = combo(ui, parent, items, "");
    let _ = ui.set_prop(c, "free_text", true);
    let _ = ui.set_prop(c, "placeholder", placeholder);
    let _ = ui.set_prop(c, "value", value);
    c
}

/// Os parâmetros com os do caminho que ninguém descreveu.
fn with_path_params(params: &[ApiParam], full_path: &str) -> Vec<ApiParam> {
    let mut out = params.to_vec();
    for name in model::path_params(full_path).unwrap_or_default() {
        if !out.iter().any(|p| p.name == name) {
            out.push(ApiParam { name, place: ParamPlace::Path.name().into(), ..Default::default() });
        }
    }
    out
}

/// O cadastro de uma rota (nova sem `place.route`).
fn route_dialog(ui: &mut Ui, state: &Shared, routes: Routes, place: &Place, reload: Reload, go_to: GoTo) {
    if routes.module(place).is_none() {
        return;
    }
    let editing = place.route.is_some();
    let route = routes.route(place).map_or_else(|| Route { enabled: true, ..Default::default() }, |(_, r)| r.clone());
    let d = new_dialog(ui, if editing { "Editar rota" } else { "Nova rota" }, 660.0, 800.0);
    // A rota nova escolhe o módulo; a que existe fica onde está (o handler é do fonte dele).
    let home = Place { route: None, ..place.clone() };
    let places: Vec<Place> = if editing { vec![home.clone()] } else { routes.modules.iter().map(Place::of).collect() };
    let names: Vec<String> = places.iter().filter_map(|p| routes.module(p)).map(|m| format!("{} ({})", m.label(), m.form).replace(';', ",")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let line = field(ui, d.body, "Módulo");
    let module_box = combo(ui, line, &names, "");
    let _ = ui.set_prop(module_box, "item_index", places.iter().position(|p| *p == home).unwrap_or(0) as i64);
    ui.control_mut(module_box).unwrap().set_enabled(!editing);
    let line = field(ui, d.body, "Método");
    let method = combo(ui, line, &METHODS, "");
    let chosen = match route.kind {
        ApiRouteKind::Request => route.method.index(),
        ApiRouteKind::WebSocket => 5,
        ApiRouteKind::Events => 6,
    };
    let _ = ui.set_prop(method, "item_index", chosen as i64);
    // Uma rota antiga que responde igual a outros métodos, com o mesmo handler.
    let line = field(ui, d.body, "Também atende");
    let also: Vec<ComponentId> = ApiMethod::NAMES
        .iter()
        .enumerate()
        .map(|(i, _)| {
            let verb = ApiMethod::from_index(i).unwrap_or_default();
            let c = ui.add(CheckBox::new(verb.verb()), line);
            ui.control_mut(c).unwrap().set_align(Align::Left).set_width(84.0);
            let _ = ui.set_prop(c, "checked", route.methods.has(verb));
            c
        })
        .collect();
    let also = Rc::new(also);
    let line = field(ui, d.body, "Caminho");
    let path = edit(ui, line, &route.path);
    let _ = ui.set_prop(path, "placeholder", "dentro do módulo: vazio, /{id}, /{id}/pedidos");
    let line = field(ui, d.body, "Endereço");
    let full = label(ui, line, "", Align::Client, 0.0);
    muted(ui, full);
    let line = field(ui, d.body, "Acesso");
    let access = combo(ui, line, &ACCESS, "");
    let _ = ui.set_prop(access, "item_index", route.access.index() as i64);
    let line = field(ui, d.body, "Permissão");
    let permission = edit(ui, line, &route.permission);
    let _ = ui.set_prop(permission, "placeholder", "vazio: basta estar autenticado (ex.: clientes.ler)");
    let line = field(ui, d.body, "Handler");
    let go_button = handler_button(ui, line);
    let go = go_on_ok(ui, go_button, d.form);
    let handler = free_combo(ui, line, &[], &route.handler, "a função do fonte do DataModule; a que não existe é criada");
    let line = field(ui, d.body, "Parâmetros");
    let params_button = ui.add(Button::new(""), line);
    ui.control_mut(params_button).unwrap().set_align(Align::Left).set_width(120.0).set_margins([0.0, 0.0, 10.0, 0.0]);
    let params_text = label(ui, line, "", Align::Client, 0.0);
    muted(ui, params_text);
    // O que tem um diálogo próprio fica aqui até a rota ser gravada.
    let limits = Rc::new(RefCell::new(route.clone()));
    more_line(ui, d.body, "Regras", &limits, rules_summary, rules_dialog);
    more_line(ui, d.body, "Limites", &limits, limits_summary, limits_dialog);
    more_line(ui, d.body, "Cache", &limits, cache_summary, cache_dialog);
    let line = field(ui, d.body, "Resumo");
    let summary = edit(ui, line, &route.summary);
    let _ = ui.set_prop(summary, "placeholder", "o que a rota faz (opcional)");
    more_line(ui, d.body, "Documentação", &limits, docs_summary, route_docs_dialog);
    let line = field(ui, d.body, "Maior corpo (bytes)");
    let max_body = edit(ui, line, &if route.max_body > 0 { route.max_body.to_string() } else { String::new() });
    let _ = ui.set_prop(max_body, "placeholder", "vazio: o limite do servidor");
    let stream_body = check_box(ui, d.body, "Recebe um arquivo: o corpo chega aos pedaços, sem encher a memória", route.stream_body);
    let enabled = check_box(ui, d.body, "Ligada", route.enabled);

    let params = Rc::new(RefCell::new(route.params.clone()));
    let project = state.borrow().project.clone();
    let routes = Rc::new(routes);
    // O handler sugerido acompanha o método e o caminho até a pessoa escrever outro.
    let suggested = RefCell::new(String::new());
    let update: Redraw = {
        let (params, routes, places, also) = (params.clone(), routes.clone(), places.clone(), also.clone());
        Rc::new(move |ui: &mut Ui| {
            let Some(m) = places.get(index_of(ui, module_box)).and_then(|p| routes.module(p)) else { return };
            let (kind, verb) = kind_and_method(ui, method);
            let now = Route { kind, method: verb, methods: methods_of(ui, &also, kind, verb), path: text_of(ui, path), ..Default::default() };
            let _ = ui.set_prop(full, "text", format!("{} {}", now.verbs(), m.full_path(routes.base(), &now)));
            // O método do combo está sempre ligado; uma rota que fica aberta é só GET.
            for (i, c) in also.iter().enumerate() {
                let own = ApiMethod::from_index(i) == Some(verb);
                if own {
                    let _ = ui.set_prop(*c, "checked", true);
                }
                ui.control_mut(*c).unwrap().set_enabled(!own && !kind.is_live());
            }
            // Uma rota que fica aberta não recebe corpo: só mensagens.
            ui.control_mut(stream_body).unwrap().set_enabled(!kind.is_live());
            // Rota pública não confere permissão.
            let public = index_of(ui, access) == ApiAccess::Public.index();
            ui.control_mut(permission).unwrap().set_enabled(!public);
            let mut known = project.as_ref().map(|p| aylis_project::apigen::functions(p, &m.form)).unwrap_or_default();
            for r in m.routes.iter().filter(|r| !r.handler.is_empty()) {
                if !known.contains(&r.handler) {
                    known.push(r.handler.clone());
                }
            }
            let current = free_text_of(ui, handler);
            let text = if !editing && current == *suggested.borrow() {
                let name = aylis_project::apigen::suggested_handler(now.kind, now.method, &now.path, &known);
                suggested.replace(name.clone());
                name
            } else {
                current
            };
            let _ = ui.set_prop(handler, "items", aylis_core::texts(known.iter().map(|s| s.to_string())));
            let _ = ui.set_prop(handler, "value", text);
            let list = with_path_params(&params.borrow(), &m.full_path("", &now));
            let caption = ui.tr("Editar… ({})").replace("{}", &list.len().to_string());
            let _ = ui.set_prop(params_button, "text", caption);
            let text = list.iter().map(|p| p.name.clone()).collect::<Vec<_>>().join(", ");
            let _ = ui.set_prop(params_text, "text", text);
        })
    };
    update(ui);
    for id in [module_box, method, path, access].into_iter().chain(also.iter().copied()) {
        let update = update.clone();
        ui.on(id, "on_change", move |ui, _, _| update(ui));
    }
    {
        let (params, routes, places, update) = (params.clone(), routes.clone(), places.clone(), update.clone());
        ui.on_click(params_button, move |ui, _| {
            let Some(m) = places.get(index_of(ui, module_box)).and_then(|p| routes.module(p)) else { return };
            let now = Route { path: text_of(ui, path), ..Default::default() };
            let list = short_json(&json!(with_path_params(&params.borrow(), &m.full_path("", &now))));
            let (params, update) = (params.clone(), update.clone());
            crate::records_editor::records_editor(ui, "Parâmetros da rota", &API_PARAM_RECORD, &list.to_string(), false, move |ui, value| {
                *params.borrow_mut() = model::params_from_text(&value.to_string());
                update(ui);
            });
        });
    }
    let read = {
        let name = place.route.clone().unwrap_or_default();
        let also2 = also.clone();
        Rc::new(move |ui: &Ui| {
            let access = ApiAccess::from_index(index_of(ui, access)).unwrap_or_default();
            let (kind, method) = kind_and_method(ui, method);
            Route {
                name: name.clone(),
                kind,
                method,
                methods: methods_of(ui, &also2, kind, method),
                path: text_of(ui, path),
                access,
                permission: if access == ApiAccess::Public { String::new() } else { text_of(ui, permission) },
                handler: free_text_of(ui, handler),
                summary: text_of(ui, summary),
                params: params.borrow().clone(),
                stream_body: checked(ui, stream_body) && !kind.is_live(),
                max_body: text_of(ui, max_body).trim().parse().unwrap_or(0),
                enabled: checked(ui, enabled),
                ..limits.borrow().clone()
            }
        })
    };
    let state = state.clone();
    let existing = place.route.clone();
    let (read2, places2, go2) = (read.clone(), places.clone(), go.clone());
    run(
        ui,
        d,
        move |ui| {
            let result = (|| {
                let place = places2.get(index_of(ui, module_box)).ok_or("escolha o módulo")?;
                let limit = text_of(ui, max_body);
                if !limit.trim().is_empty() && !limit.trim().parse::<i64>().is_ok_and(|n| n > 0) {
                    return Err("o maior corpo é um número de bytes (ou vazio)".into());
                }
                let route = read2(ui);
                if go2.get() && route.handler.trim().is_empty() {
                    return Err(ui.tr("informe o handler"));
                }
                validate(&routes.modules, place, route)
            })();
            checked_go(&go2, result)
        },
        move |ui| {
            let Some(target) = places.get(index_of(ui, module_box)) else { return };
            let route = read(ui);
            match save_route(&state, &Place { route: existing, ..target.clone() }, &route) {
                Ok(saved) => {
                    reload(ui, Some(saved));
                    if go.get() {
                        go_to(ui, &target.form, &route.handler);
                    }
                }
                Err(e) => state.borrow_mut().status = format!("⚠ {e}"),
            }
        },
    );
    ui.set_focus(path);
}

/// O que fazer com a rota mudada num diálogo.
type Done = Box<dyn Fn(&mut Ui, Route)>;

/// Uma linha com o botão que abre um diálogo da rota e o resumo do que ele tem.
fn more_line(ui: &mut Ui, body: ComponentId, caption: &str, route: &Rc<RefCell<Route>>, summary: fn(&Ui, &Route) -> String, dialog: fn(&mut Ui, Route, Done)) {
    let line = field(ui, body, caption);
    let button = ui.add(Button::new("Editar…"), line);
    ui.control_mut(button).unwrap().set_align(Align::Left).set_width(120.0).set_margins([0.0, 0.0, 10.0, 0.0]);
    let text = label(ui, line, "", Align::Client, 0.0);
    muted(ui, text);
    let now = summary(ui, &route.borrow());
    let _ = ui.set_prop(text, "text", now);
    let route = route.clone();
    ui.on_click(button, move |ui, _| {
        let (now, route) = (route.borrow().clone(), route.clone());
        dialog(
            ui,
            now,
            Box::new(move |ui, changed| {
                let now = summary(ui, &changed);
                let _ = ui.set_prop(text, "text", now);
                route.replace(changed);
            }),
        );
    });
}

/// As regras entre os parâmetros numa linha (`um de: cpf, cnpj`).
fn rules_summary(ui: &Ui, r: &Route) -> String {
    if r.rules.is_empty() {
        return ui.tr("nenhuma");
    }
    r.rules.iter().map(|rule| format!("{}: {}", rule.kind, rule.params.replace(';', ", "))).collect::<Vec<_>>().join("   ·   ")
}

/// As regras no editor de registros: o tipo, os parâmetros (`a;b+c`) e a mensagem.
fn rules_dialog(ui: &mut Ui, route: Route, done: Done) {
    let list = short_json(&json!(route.rules));
    crate::records_editor::records_editor(ui, "Regras entre os parâmetros", &aylis_api::API_RULE_RECORD, &list.to_string(), false, move |ui, value| {
        done(ui, Route { rules: model::rules_from_text(&value.to_string()), ..route });
    });
}

/// Os limites da rota numa linha.
fn limits_summary(ui: &Ui, r: &Route) -> String {
    let mut parts = Vec::new();
    if r.max_concurrent > 0 {
        parts.push(ui.tr("{} por vez").replace("{}", &r.max_concurrent.to_string()));
    }
    if !r.lock_by.trim().is_empty() {
        parts.push(ui.tr("um por vez para o mesmo {}").replace("{}", r.lock_by.trim()));
    }
    if r.rate_limit > 0 {
        parts.push(ui.tr("{} por minuto").replace("{}", &r.rate_limit.to_string()));
    }
    if r.repeat != ApiRepeat::Off {
        parts.push(ui.tr("sem repetidos"));
    }
    if parts.is_empty() { ui.tr("nenhum") } else { parts.join(" · ") }
}

/// Quanto a rota aceita: ao mesmo tempo, por minuto e os pedidos repetidos.
fn limits_dialog(ui: &mut Ui, route: Route, done: Done) {
    const BUSY: [&str; 2] = ["Recusar", "Esperar a vez"];
    const RATE: [&str; 3] = ["Quem chama", "O endereço de rede", "Todos juntos"];
    const REPEAT: [&str; 4] = ["Aceitar", "Reconhecer pela chave do pedido", "Exigir a chave do pedido", "Reconhecer pelo conteúdo"];
    let number = |n: u32| if n > 0 { n.to_string() } else { String::new() };
    let d = new_dialog(ui, "Limites da rota", 620.0, 450.0);
    let line = field(ui, d.body, "Pedidos ao mesmo tempo");
    let most = edit(ui, line, &number(route.max_concurrent));
    let _ = ui.set_prop(most, "placeholder", "vazio: sem limite; 1: um de cada vez");
    let line = field(ui, d.body, "Um por vez para");
    let lock = edit(ui, line, &route.lock_by);
    let _ = ui.set_prop(lock, "placeholder", "o campo chave (ex.: id, @user); vários com ;");
    let line = field(ui, d.body, "Trava dividida");
    let name = edit(ui, line, &route.lock_name);
    let _ = ui.set_prop(name, "placeholder", "o mesmo nome noutra rota divide a trava com ela");
    let line = field(ui, d.body, "Ocupada");
    let busy = combo(ui, line, &BUSY, BUSY[route.when_busy.index()]);
    let line = field(ui, d.body, "Pedidos por minuto");
    let rate = edit(ui, line, &number(route.rate_limit));
    let _ = ui.set_prop(rate, "placeholder", "vazio: sem limite");
    let line = field(ui, d.body, "Por minuto, contar por");
    let by = combo(ui, line, &RATE, RATE[route.rate_by.index()]);
    let line = field(ui, d.body, "Pedido repetido");
    let repeat = combo(ui, line, &REPEAT, REPEAT[route.repeat.index()]);
    let line = field(ui, d.body, "Repetido por (segundos)");
    let window = edit(ui, line, &number(route.repeat_window / 1000));
    let _ = ui.set_prop(window, "placeholder", "vazio: um dia pela chave, 10 segundos pelo conteúdo");
    let read = move |ui: &Ui| -> Result<Route, String> {
        let number = |id| {
            let text = text_of(ui, id);
            if text.trim().is_empty() { Ok(0) } else { text.trim().parse::<u32>().map_err(|_| ui.tr("os limites são números (ou vazio)")) }
        };
        Ok(Route {
            max_concurrent: number(most)?,
            lock_by: text_of(ui, lock),
            lock_name: text_of(ui, name),
            when_busy: ApiBusy::from_index(index_of(ui, busy)).unwrap_or_default(),
            rate_limit: number(rate)?,
            rate_by: ApiRateBy::from_index(index_of(ui, by)).unwrap_or_default(),
            repeat: ApiRepeat::from_index(index_of(ui, repeat)).unwrap_or_default(),
            repeat_window: number(window)?.saturating_mul(1000),
            ..route.clone()
        })
    };
    let check = read.clone();
    run(
        ui,
        d,
        move |ui| check(ui).map(|_| ()),
        move |ui| {
            if let Ok(changed) = read(ui) {
                done(ui, changed);
            }
        },
    );
    ui.set_focus(most);
}

/// O que a rota guarda e o que ela limpa, numa linha.
fn cache_summary(ui: &Ui, r: &Route) -> String {
    let mut parts = Vec::new();
    if r.cache_time > 0 {
        parts.push(ui.tr("guarda por {} s").replace("{}", &(f64::from(r.cache_time) / 1000.0).to_string()));
        if r.cache_by == ApiCacheBy::Everyone {
            parts.push(ui.tr("uma para todos"));
        }
    }
    if !r.cache_clear.trim().is_empty() {
        parts.push(ui.tr("limpa {}").replace("{}", r.cache_clear.trim()));
    }
    match r.compression {
        ApiCompressionChoice::Inherit => {}
        ApiCompressionChoice::Gzip => parts.push("gzip".into()),
        ApiCompressionChoice::Brotli => parts.push("Brotli".into()),
        ApiCompressionChoice::None => parts.push(ui.tr("sem compactar")),
    }
    if parts.is_empty() { ui.tr("não guarda") } else { parts.join(" · ") }
}

/// As respostas guardadas: por quanto tempo, de quem são e o que as limpa.
fn cache_dialog(ui: &mut Ui, route: Route, done: Done) {
    const BY: [&str; 2] = ["Cada usuário tem a sua", "Uma para todos"];
    // Em segundos, com a fração que houver no form.
    let seconds = |ms: u32| if ms > 0 { (f64::from(ms) / 1000.0).to_string() } else { String::new() };
    const PACK: [&str; 4] = ["Como o módulo", "gzip", "Brotli", "Sem compactar"];
    let d = new_dialog(ui, "Cache da rota", 620.0, 370.0);
    let line = field(ui, d.body, "Guardar por (segundos)");
    let time = edit(ui, line, &seconds(route.cache_time));
    let _ = ui.set_prop(time, "placeholder", "vazio: não guarda; só nas rotas GET");
    let line = field(ui, d.body, "A resposta guardada");
    let by = combo(ui, line, &BY, BY[route.cache_by.index()]);
    let line = field(ui, d.body, "Nomes para limpar");
    let names = edit(ui, line, &route.cache_names);
    let _ = ui.set_prop(names, "placeholder", "ex.: clientes;cliente {id}");
    let line = field(ui, d.body, "No navegador (segundos)");
    let browser = edit(ui, line, &seconds(route.cache_browser));
    let _ = ui.set_prop(browser, "placeholder", "vazio: ele pergunta sempre se mudou");
    let line = field(ui, d.body, "Ao dar certo, limpa");
    let clear = edit(ui, line, &route.cache_clear);
    let _ = ui.set_prop(clear, "placeholder", "os nomes das rotas de leitura; * limpa tudo");
    let line = field(ui, d.body, "Compactação");
    let pack = combo(ui, line, &PACK, PACK[route.compression.index()]);
    let read = move |ui: &Ui| -> Result<Route, String> {
        let ms = |id| {
            let text = text_of(ui, id).replace(',', ".");
            if text.trim().is_empty() {
                return Ok(0);
            }
            text.trim().parse::<f64>().ok().filter(|n| (0.0..=4_000_000.0).contains(n)).map(|n| (n * 1000.0).round() as u32).ok_or_else(|| ui.tr("o tempo é um número de segundos (ou vazio)"))
        };
        Ok(Route {
            cache_time: ms(time)?,
            cache_by: ApiCacheBy::from_index(index_of(ui, by)).unwrap_or_default(),
            cache_names: text_of(ui, names),
            cache_browser: ms(browser)?,
            cache_clear: text_of(ui, clear),
            compression: ApiCompressionChoice::from_index(index_of(ui, pack)).unwrap_or_default(),
            ..route.clone()
        })
    };
    let check = read.clone();
    run(
        ui,
        d,
        move |ui| check(ui).map(|_| ()),
        move |ui| {
            if let Ok(changed) = read(ui) {
                done(ui, changed);
            }
        },
    );
    ui.set_focus(time);
}

/// Uma linha do diálogo com um texto de várias linhas.
fn memo(ui: &mut Ui, body: ComponentId, caption: &str, text: &str, height: f32) -> ComponentId {
    let line = field(ui, body, caption);
    ui.control_mut(line).unwrap().set_height(height);
    let m = ui.add(Memo::new(text), line);
    ui.control_mut(m).unwrap().set_align(Align::Client);
    let _ = ui.set_prop(m, "wrap", true);
    m
}

fn memo_text(ui: &Ui, id: ComponentId) -> String {
    crate::dialogs::prop_text(ui, id, "text").trim().to_string()
}

/// O que a documentação da rota já tem, numa linha.
fn docs_summary(ui: &Ui, r: &Route) -> String {
    let mut parts = Vec::new();
    if r.deprecated {
        parts.push(ui.tr("em desuso"));
    }
    if !r.description.trim().is_empty() {
        parts.push(ui.tr("com descrição"));
    }
    if !r.replies.is_empty() {
        let codes = r.replies.iter().map(|p| p.status.to_string()).collect::<Vec<_>>().join(", ");
        parts.push(ui.tr("respostas: {}").replace("{}", &codes));
    }
    if parts.is_empty() { ui.tr("só o resumo e os parâmetros") } else { parts.join(" · ") }
}

/// O que a página da documentação diz da rota, além do resumo e dos parâmetros.
fn route_docs_dialog(ui: &mut Ui, route: Route, done: Done) {
    let d = new_dialog(ui, "Documentação da rota", 620.0, 360.0);
    let description = memo(ui, d.body, "Descrição", &route.description, 130.0);
    let line = field(ui, d.body, "Respostas");
    let button = ui.add(Button::new("Editar…"), line);
    ui.control_mut(button).unwrap().set_align(Align::Left).set_width(120.0).set_margins([0.0, 0.0, 10.0, 0.0]);
    let text = label(ui, line, "", Align::Client, 0.0);
    muted(ui, text);
    let codes = |list: &[aylis_api::ApiReply]| list.iter().map(|r| r.status.to_string()).collect::<Vec<_>>().join(", ");
    let _ = ui.set_prop(text, "text", codes(&route.replies));
    let replies = Rc::new(RefCell::new(route.replies.clone()));
    {
        let replies = replies.clone();
        ui.on_click(button, move |ui, _| {
            let (now, replies) = (short_json(&json!(*replies.borrow())), replies.clone());
            crate::records_editor::records_editor(ui, "Respostas da rota", &API_REPLY_RECORD, &now.to_string(), false, move |ui, value| {
                let list = model::replies_from_text(&value.to_string());
                let _ = ui.set_prop(text, "text", codes(&list));
                replies.replace(list);
            });
        });
    }
    let hint = label(ui, d.body, "As recusas do servidor (400, 401, 403, 409, 429) entram sozinhas.", Align::Top, 24.0);
    muted(ui, hint);
    let deprecated = check_box(ui, d.body, "Em desuso: continua atendendo, e a documentação avisa", route.deprecated);
    run(
        ui,
        d,
        |_| Ok(()),
        move |ui| {
            let changed = Route { description: memo_text(ui, description), replies: replies.borrow().clone(), deprecated: checked(ui, deprecated), ..route.clone() };
            done(ui, changed);
        },
    );
    ui.set_focus(description);
}

/// A apresentação da API, quem vê a página no ar, e ver ou exportar a documentação.
fn docs_dialog(ui: &mut Ui, state: &Shared, server: ServerInfo, saved: Redraw) {
    const WHO: [&str; 3] = ["Só este computador", "Quem alcança a API", "Ninguém"];
    let d = new_dialog(ui, "Documentação da API", 640.0, 522.0);
    let error = d.error;
    let line = field(ui, d.body, "Título");
    let title = edit(ui, line, &server.title);
    let _ = ui.set_prop(title, "placeholder", server.name.as_str());
    let line = field(ui, d.body, "Versão");
    let version = edit(ui, line, &server.version);
    let _ = ui.set_prop(version, "placeholder", "1.0.0");
    let description = memo(ui, d.body, "Descrição", &server.description, 110.0);
    let line = field(ui, d.body, "Quem vê a página");
    let who = combo(ui, line, &WHO, WHO[server.docs.index()]);
    let line = field(ui, d.body, "Caminho");
    let path = edit(ui, line, &server.docs_path);
    let _ = ui.set_prop(path, "placeholder", "/docs");
    let page = stats::page_line(ui, d.body, state, &server, ApiPage::Docs, d.error);
    let hint = label(ui, d.body, "", Align::Top, 24.0);
    muted(ui, hint);
    let show: Redraw = {
        let origin = server.origin();
        Rc::new(move |ui: &mut Ui| {
            let text = text_of(ui, path);
            let text = if index_of(ui, who) == ApiDocs::Off.index() || text.is_empty() {
                ui.tr("O programa não mostra a documentação")
            } else {
                ui.tr("Com o programa no ar: {}").replace("{}", &format!("{origin}{}", model::join_path(&[&text])))
            };
            let _ = ui.set_prop(hint, "text", text);
        })
    };
    show(ui);
    for id in [who, path] {
        let show = show.clone();
        ui.on(id, "on_change", move |ui, _, _| show(ui));
    }
    let read = Rc::new(move |ui: &Ui| ServerInfo {
        title: text_of(ui, title),
        version: text_of(ui, version),
        description: memo_text(ui, description),
        docs: ApiDocs::from_index(index_of(ui, who)).unwrap_or_default(),
        docs_path: text_of(ui, path),
        docs_page: stats::page_chosen(ui, page, &server, ApiPage::Docs),
        ..server.clone()
    });
    let tools = bar(ui, d.body, Align::Top, 34.0);
    ui.control_mut(tools).unwrap().set_margins([130.0, 6.0, 0.0, 0.0]);
    let see = tool(ui, tools, "Ver", 110.0, "");
    let export = tool(ui, tools, "Exportar…", 110.0, "");
    ui.control_mut(tools).unwrap().set_visible(crate::lite::can(crate::lite::Capability::Disk));
    // O que está na tela, mesmo sem gravar: dá para ver antes de aceitar.
    let document = {
        let (read, state) = (read.clone(), state.clone());
        Rc::new(move |ui: &Ui| {
            let routes = Routes::load(&state);
            aylis_tools::apiroutes::document(&read(ui), &routes.modules, &routes.providers)
        })
    };
    let say = move |ui: &mut Ui, result: Result<String, String>| {
        let (text, color) = match result {
            Ok(text) => (text, "text_muted"),
            Err(e) => (format!("⚠ {e}"), "danger"),
        };
        let color = ui.theme().color(color);
        let _ = ui.set_prop(error, "text", text);
        let _ = ui.set_prop(error, "color", color);
    };
    {
        let (state, document) = (state.clone(), document.clone());
        ui.on_click(see, move |ui, _| {
            let Some(dir) = state.borrow().project.as_ref().map(|p| p.dir().join(".aylis")) else { return };
            aylis_project::local_dir_ignored(&dir);
            let file = dir.join("api-docs.html");
            let result = aylis_tools::apiroutes::save_document(&document(ui), &file).and_then(|_| if crate::actions::running_tests() { Ok(()) } else { aylis_tools::shell::open(&file.display().to_string()) });
            say(ui, result.map(|_| String::new()));
        });
    }
    {
        let state = state.clone();
        ui.on_click(export, move |ui, _| {
            let Some((dir, name)) = state.borrow().project.as_ref().map(|p| (p.dir(), p.package_name())) else { return };
            let dialog = crate::files::FileDialog::new().add_filter(ui.tr("Página (HTML)"), &["html"]).add_filter("OpenAPI (Swagger)", &["json"]).add_filter(ui.tr("Cliente em TypeScript"), &["ts"]);
            let Some(file) = dialog.set_directory(dir).set_file_name(format!("{name}-api.html")).save_file() else { return };
            let done = ui.tr("Gravado em {0}").replace("{0}", &file.display().to_string());
            let document = document(ui);
            let client = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("ts"));
            let saved = if client { aylis_tools::apiroutes::save_client(&document, &name, &file) } else { aylis_tools::apiroutes::save_document(&document, &file) };
            say(ui, saved.map(|_| done));
        });
    }
    let state = state.clone();
    run(
        ui,
        d,
        move |ui| {
            if model::path_params(&model::join_path(&[&text_of(ui, path)]))?.is_empty() { Ok(()) } else { Err(ui.tr("o caminho da documentação não tem parâmetros")) }
        },
        move |ui| match save_docs(&state, &read(ui)) {
            Ok(()) => saved(ui),
            Err(e) => state.borrow_mut().status = format!("⚠ {e}"),
        },
    );
    ui.set_focus(title);
}

/// O cadastro de um módulo (novo sem `module`).
fn module_dialog(ui: &mut Ui, state: &Shared, module: Option<Module>, reload: Reload) {
    let editing = module.is_some();
    let m = module.unwrap_or_else(|| Module { enabled: true, ..Default::default() });
    let d = new_dialog(ui, if editing { "Editar módulo" } else { "Novo módulo" }, 560.0, 380.0);
    let line = field(ui, d.body, "Título");
    let title = edit(ui, line, &m.title);
    let _ = ui.set_prop(title, "placeholder", "o assunto (ex.: Clientes)");
    let line = field(ui, d.body, "Caminho");
    let path = edit(ui, line, &m.path);
    let _ = ui.set_prop(path, "placeholder", "o começo das rotas dele (ex.: /clientes)");
    let description = memo(ui, d.body, "Descrição", &m.description, 80.0);
    let existing: Vec<String> = state.borrow().project.as_ref().map(|p| p.forms.iter().filter(|f| f.data_module).map(|f| f.name.clone()).collect()).unwrap_or_default();
    let names: Vec<&str> = existing.iter().map(String::as_str).collect();
    let line = field(ui, d.body, "DataModule");
    let owner = free_combo(ui, line, &names, &m.form, "onde ficam os handlers; o que não existe é criado");
    ui.control_mut(owner).unwrap().set_enabled(!editing);
    let enabled = check_box(ui, d.body, "Ligado", m.enabled);
    if !editing {
        // O DataModule sugerido acompanha o título até a pessoa escolher outro.
        let suggested = RefCell::new(String::new());
        ui.on(title, "on_change", move |ui, _, _| {
            if free_text_of(ui, owner) == *suggested.borrow() {
                let words = words(&text_of(ui, title));
                let name = if words.is_empty() { String::new() } else { format!("dm{words}") };
                let _ = ui.set_prop(owner, "value", name.as_str());
                suggested.replace(name);
            }
        });
    }
    let (state, state2, existing2) = (state.clone(), state.clone(), existing.clone());
    run(
        ui,
        d,
        move |ui| {
            if text_of(ui, title).is_empty() {
                return Err(ui.tr("informe o título"));
            }
            model::path_params(&model::join_path(&[&text_of(ui, path)]))?;
            let owner = free_text_of(ui, owner);
            if !aylis_project::is_identifier(&owner) {
                return Err(ui.tr("informe o DataModule: letras, números e _ (começando com letra)"));
            }
            let taken = state2.borrow().project.as_ref().is_some_and(|p| p.form(&owner).is_some());
            if taken && !editing && !existing2.contains(&owner) {
                return Err(ui.tr("já existe um form com esse nome"));
            }
            Ok(())
        },
        move |ui| {
            let owner = free_text_of(ui, owner);
            let new = Module { title: text_of(ui, title), path: text_of(ui, path), description: memo_text(ui, description), enabled: checked(ui, enabled), ..Default::default() };
            let created = if editing || existing.contains(&owner) { Ok(String::new()) } else { crate::actions::create_form(&state, &owner, true, "") };
            match created.and_then(|_| save_module(&state, &owner, &m.name, &new)) {
                Ok(place) => reload(ui, Some(place)),
                Err(e) => state.borrow_mut().status = format!("⚠ {e}"),
            }
        },
    );
    ui.set_focus(title);
}

/// Os sites que podem chamar a API pelo navegador.
fn cors_dialog(ui: &mut Ui, state: &Shared, server: ServerInfo, saved: Redraw) {
    let d = new_dialog(ui, "Sites que podem chamar a API (CORS)", 640.0, 400.0);
    let text = server.cors_origins.split(';').map(str::trim).filter(|o| !o.is_empty()).collect::<Vec<_>>().join("\n");
    let origins = memo(ui, d.body, "Sites", &text, 130.0);
    let _ = ui.set_prop(origins, "wrap", false);
    let _ = ui.set_prop(origins, "placeholder", "https://app.exemplo.com\nhttp://localhost:5173");
    let hint = label(ui, d.body, "Um por linha: o protocolo, o domínio e a porta, sem caminho. Vazio: nenhum outro site. Só um *: qualquer site. O site que a própria API entrega não precisa estar aqui.", Align::Top, 60.0);
    let _ = ui.set_prop(hint, "wrap", true);
    muted(ui, hint);
    let line = field(ui, d.body, "Outros cabeçalhos");
    let headers = edit(ui, line, &server.cors_headers);
    let _ = ui.set_prop(headers, "placeholder", "X-Empresa; X-Versao, ou * para os que o navegador pedir");
    let state = state.clone();
    run(
        ui,
        d,
        move |ui| model::cors_list(&memo_text(ui, origins)).and_then(|_| model::cors_header_list(&text_of(ui, headers))).map(|_| ()),
        move |ui| match model::cors_list(&memo_text(ui, origins)).and_then(|list| save_cors(&state, &server, &list, &text_of(ui, headers))) {
            Ok(()) => saved(ui),
            Err(e) => state.borrow_mut().status = format!("⚠ {e}"),
        },
    );
    ui.set_focus(origins);
}

/// Na ordem do [`ApiFilesSource`].
const SOURCES: [&str; 3] = ["Pasta do computador", "Assets do projeto (dentro do programa)", "Memória (o código põe os arquivos)"];

/// Os arquivos de um site (novo sem `site.name`).
fn site_dialog(ui: &mut Ui, state: &Shared, routes: &Routes, site: Site, reload: Reload) {
    let editing = !site.name.is_empty();
    let d = new_dialog(ui, if editing { "Editar site" } else { "Novo site" }, 640.0, 440.0);
    let line = field(ui, d.body, "Caminho");
    let path = edit(ui, line, &site.path);
    let _ = ui.set_prop(path, "placeholder", "onde o site abre (ex.: / ou /admin)");
    let line = field(ui, d.body, "Arquivos");
    let source = combo(ui, line, &SOURCES, SOURCES[site.source.index()]);
    let line = field(ui, d.body, "Pasta");
    let folder = edit(ui, line, &site.folder);
    let line = field(ui, d.body, "Página inicial");
    let index = edit(ui, line, &site.index);
    let _ = ui.set_prop(index, "placeholder", model::DEFAULT_INDEX);
    let line = field(ui, d.body, "No navegador");
    let browser = edit(ui, line, &if site.cache_browser == 0 { String::new() } else { (f64::from(site.cache_browser) / 1000.0).to_string() });
    let _ = ui.set_prop(browser, "placeholder", "segundos sem perguntar se mudou; vazio: pergunta sempre");
    let single = check_box(ui, d.body, "Página única: os endereços sem arquivo abrem a inicial", site.single_page);
    let enabled = check_box(ui, d.body, "Ligado", site.enabled);
    let hint = label(ui, d.body, "", Align::Top, 40.0);
    let _ = ui.set_prop(hint, "wrap", true);
    muted(ui, hint);
    let show: Redraw = Rc::new(move |ui: &mut Ui| {
        let chosen = ApiFilesSource::from_index(index_of(ui, source)).unwrap_or_default();
        ui.control_mut(folder).unwrap().set_enabled(chosen != ApiFilesSource::Memory);
        let (example, text) = match chosen {
            ApiFilesSource::Folder => ("C:/sites/loja", "Lidos da pasta a cada pedido: trocar um arquivo já vale. Uma pasta relativa fica ao lado do executável."),
            ApiFilesSource::Project => ("assets/site", "Vão dentro do executável e atendem da memória: o servidor não precisa de pasta nenhuma."),
            ApiFilesSource::Memory => ("", "Começa vazio: o código põe cada arquivo com o put_text do componente."),
        };
        let _ = ui.set_prop(folder, "placeholder", example);
        let text = ui.tr(text);
        let _ = ui.set_prop(hint, "text", text);
    });
    show(ui);
    ui.on(source, "on_change", move |ui, _, _| show(ui));
    let others: Vec<Site> = routes.sites.iter().filter(|s| (&s.form, &s.name) != (&site.form, &site.name)).cloned().collect();
    let read = Rc::new(move |ui: &Ui| {
        let seconds = text_of(ui, browser);
        let seconds = if seconds.is_empty() { Some(0.0) } else { seconds.replace(',', ".").parse::<f64>().ok().filter(|n| (0.0..=4_000_000.0).contains(n)) };
        let index = text_of(ui, index);
        let new = Site {
            path: model::join_path(&[&text_of(ui, path)]),
            source: ApiFilesSource::from_index(index_of(ui, source)).unwrap_or_default(),
            folder: text_of(ui, folder),
            index: if index.is_empty() { model::DEFAULT_INDEX.into() } else { index },
            single_page: checked(ui, single),
            cache_browser: seconds.map(|n| (n * 1000.0).round() as u32).ok_or_else(|| ui.tr("o tempo é um número de segundos (ou vazio)"))?,
            enabled: checked(ui, enabled),
            ..site.clone()
        };
        // Ele por último: o caminho repetido é um problema dele, e o dos outros não impede.
        let all: Vec<Site> = others.iter().cloned().chain([new.clone()]).collect();
        match model::check_sites(&all).into_iter().find(|p| p.form == new.form && p.component == new.name) {
            Some(p) => Err(p.message),
            None => Ok(new),
        }
    });
    let check = read.clone();
    let state = state.clone();
    run(
        ui,
        d,
        move |ui| check(ui).map(|_| ()),
        move |ui| match read(ui).and_then(|site| start_site(&state, &site).and_then(|()| save_site(&state, &site))) {
            Ok(place) => reload(ui, Some(place)),
            Err(e) => state.borrow_mut().status = format!("⚠ {e}"),
        },
    );
    ui.set_focus(path);
}

/// Cria a pasta do projeto que falta, com uma página de partida: sem ela, o servidor não liga.
fn start_site(state: &Shared, site: &Site) -> Result<(), String> {
    if site.source != ApiFilesSource::Project || !crate::lite::can(crate::lite::Capability::Disk) {
        return Ok(());
    }
    let Some(root) = state.borrow().project.as_ref().map(|p| p.dir().to_path_buf()) else { return Ok(()) };
    let dir = root.join(site.project_folder()?);
    if dir.exists() {
        return Ok(());
    }
    let page = "<!DOCTYPE html>\n<html lang=\"pt-BR\">\n<head>\n  <meta charset=\"utf-8\">\n  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n  <title>Site</title>\n</head>\n<body>\n  <h1>No ar</h1>\n</body>\n</html>\n";
    std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(dir.join(&site.index), page)).map_err(|e| format!("{}: {e}", dir.display()))
}

// ===========================================================================
// O teste
// ===========================================================================

thread_local! {
    /// A credencial do último teste: só na memória, para não colar o token a cada rota.
    static CREDENTIAL: RefCell<String> = const { RefCell::new(String::new()) };
}

/// O que se digita para cada modo de identificação.
fn mode_caption(mode: aylis_api::ApiAuth) -> &'static str {
    match mode {
        aylis_api::ApiAuth::Jwt => "Token",
        aylis_api::ApiAuth::ApiKey => "Chave",
        aylis_api::ApiAuth::Basic => "Usuário:senha",
        aylis_api::ApiAuth::Custom => "Authorization",
    }
}

/// Manda um pedido à API em execução e mostra a resposta.
fn test_dialog(ui: &mut Ui, server: ServerInfo, module: Module, route: Route) {
    let path = module.full_path(&server.base_path, &route);
    // Com erro no cadastro, o Enviar diz qual é.
    let params = route.checked_params(&path).unwrap_or_default();
    let d = new_dialog(ui, "Testar rota", 720.0, 620.0);
    only_close(ui, &d);
    let head = label(ui, d.body, &format!("{} {}{path}", route.method.verb(), server.origin()), Align::Top, 26.0);
    let _ = ui.set_prop(head, "bold", true);
    let secret = route.access == ApiAccess::Authenticated;
    let fields = ui.add(ScrollBox::default(), d.body);
    // Com mais de um modo no servidor, quem testa escolhe qual.
    let modes = server.auth.modes();
    let choose = secret && modes.len() > 1;
    let lines = params.len() + usize::from(secret) + usize::from(choose);
    ui.control_mut(fields).unwrap().set_align(Align::Top).set_height((lines as f32 * 42.0).min(230.0));
    let mut inputs = Vec::new();
    for p in &params {
        let line = field(ui, fields, &format!("{}{}", p.name, if p.required { " *" } else { "" }));
        let e = edit(ui, line, "");
        let hint = format!("{} · {}", p.place.name(), p.kind.name());
        let _ = ui.set_prop(e, "placeholder", p.default.as_ref().map_or(hint.clone(), |v| format!("{hint} · {v}")));
        if p.kind.is_file() {
            let pick = ui.add(Button::new("…"), line);
            ui.control_mut(pick).unwrap().set_align(Align::Right).set_width(34.0).set_margins([6.0, 0.0, 0.0, 0.0]);
            let many = p.kind == aylis_api::ParamType::Files;
            ui.on(pick, "on_click", move |ui, _, _| {
                let Some(file) = crate::files::FileDialog::new().pick_file() else { return };
                let file = file.display().to_string();
                // Vários, um de cada vez.
                let before = if many { text_of(ui, e) } else { String::new() };
                let _ = ui.set_prop(e, "text", if before.is_empty() { file } else { format!("{before}; {file}") });
            });
        }
        inputs.push((p.name.clone(), e));
    }
    let mode_box = choose.then(|| {
        let names: Vec<&str> = modes.iter().map(|m| mode_caption(*m)).collect();
        let line = field(ui, fields, "Identificar com");
        combo(ui, line, &names, names[0])
    });
    let credential = secret.then(|| {
        let line = field(ui, fields, if choose { "Credencial" } else { mode_caption(server.default_mode()) });
        let e = edit(ui, line, &CREDENTIAL.with(|c| c.borrow().clone()));
        // Como senha: não aparece na tela nem entra na gravação de uso da IDE.
        let _ = ui.set_prop(e, "password", true);
        e
    });
    let actions = ui.add(Layout::default(), d.body);
    ui.control_mut(actions).unwrap().set_align(Align::Top).set_height(34.0).set_margins([0.0, 6.0, 0.0, 6.0]);
    let send = tool(ui, actions, "Enviar", 110.0, "");
    let result = label(ui, actions, "", Align::Client, 0.0);
    ui.control_mut(result).unwrap().set_margins([10.0, 0.0, 0.0, 0.0]);
    let _ = ui.set_prop(result, "bold", true);
    section(ui, d.body, "RESPOSTA");
    let answer = ui.add(Memo::new(""), d.body);
    ui.control_mut(answer).unwrap().set_align(Align::Client);
    let _ = ui.set_prop(answer, "read_only", true);

    let error = d.error;
    ui.on_click(send, move |ui, _| {
        let values: Vec<(String, String)> = inputs.iter().map(|(n, e)| (n.clone(), text_of(ui, *e))).collect();
        let secret = credential.map(|c| text_of(ui, c)).unwrap_or_default();
        if credential.is_some() {
            CREDENTIAL.with(|c| c.replace(secret.clone()));
        }
        let mode = mode_box.and_then(|b| modes.get(index_of(ui, b)).copied()).unwrap_or(server.default_mode());
        let call = match model::call(&server, &module, &route, &values, mode, &secret) {
            Ok(c) => c,
            Err(e) => {
                let _ = ui.set_prop(error, "text", format!("⚠ {e}"));
                return;
            }
        };
        let _ = ui.set_prop(error, "text", "");
        let text = ui.tr("Enviando…");
        let _ = ui.set_prop(result, "text", text);
        let _ = ui.set_prop(answer, "text", "");
        ui.control_mut(send).unwrap().set_enabled(false);
        let poster = ui.poster();
        // Na IDE do navegador, o Testar não aparece.
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::spawn(move || {
            let reply = aylis_tools::apiroutes::send(&call);
            poster.post(move |ui| show_reply(ui, [send, result, answer, error], reply));
        });
        #[cfg(target_arch = "wasm32")]
        let _ = (poster, call);
    });
    crate::lang::translate(ui);
    let form = d.form;
    crate::dialogs::close_on_escape(ui, form);
    let _ = ui.show_modal(form, move |ui, _| {
        ui.free(form);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn show_reply(ui: &mut Ui, [send, result, answer, error]: [ComponentId; 4], reply: Result<aylis_tools::apiroutes::Reply, String>) {
    // A janela pode ter fechado enquanto a API respondia.
    let Some(button) = ui.control_mut(send) else { return };
    button.set_enabled(true);
    let (text, color, body, failure) = match reply {
        Ok(r) => (format!("{} · {} ms", r.status, r.elapsed_ms), if r.status < 400 { "success" } else { "danger" }, r.body, String::new()),
        Err(e) => (String::new(), "danger", String::new(), format!("⚠ {e}")),
    };
    let color = ui.theme().color(color);
    let _ = ui.set_prop(result, "color", color);
    let _ = ui.set_prop(result, "text", text);
    let _ = ui.set_prop(answer, "text", body);
    let _ = ui.set_prop(error, "text", failure);
}
