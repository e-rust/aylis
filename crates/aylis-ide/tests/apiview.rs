//! A tela Rotas da API: as rotas de todos os DataModules por módulo, criar, mudar e excluir pela
//! tela (com o desfazer do designer), os avisos e o caminho até o código.

#![cfg(feature = "desktop")]

use std::path::PathBuf;

use aylis_api::model::{Module, Route};
use aylis_api::{ApiAccess, ApiMethod, ApiParam};
use aylis_controls::{Button, ComboBox, Edit, Label};
use aylis_core::{ComponentId, ModalResult, Ui};
use aylis_ide::apiview::{self, Place, Routes};
use aylis_ide::document::Document;
use aylis_ide::state::{Shared, shared};
use aylis_ide::{actions, app};
use aylis_project::new_project::{API_TEMPLATE, NewProjectOptions, create_with};
use aylis_project::{Project, ProjectKind};

fn project(name: &str) -> (PathBuf, Project) {
    let dir = std::env::temp_dir().join(format!("aylis_ide_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let options = NewProjectOptions { kind: ProjectKind::Console, template: API_TEMPLATE.into(), ..Default::default() };
    let project = create_with(&dir, "Loja", &options).unwrap();
    (dir, project)
}

fn ide(project: &Project) -> (app::Ide, Shared) {
    let state = shared(Document::new());
    let mut ide = app::build(state.clone());
    actions::open_project(&mut ide.ui, &state, &ide.ids, &project.path);
    (ide, state)
}

fn all(ui: &Ui, id: ComponentId) -> Vec<ComponentId> {
    let mut out = vec![id];
    let mut i = 0;
    while i < out.len() {
        out.extend(ui.children(out[i]).iter().copied());
        i += 1;
    }
    out
}

fn dialog(ui: &Ui) -> ComponentId {
    *ui.open_forms().last().unwrap()
}

/// O botão com esse texto; "+ Rota", "+ Módulo"... são os itens do menu do "+ Novo".
fn button(ui: &Ui, text: &str) -> ComponentId {
    if let Some(item) = text.strip_prefix("+ ") {
        return all(ui, dialog(ui)).into_iter().find(|&id| ui.get::<aylis_controls::MenuItem>(id).is_some_and(|m| m.text == item)).unwrap_or_else(|| panic!("sem o item {item}"));
    }
    all(ui, dialog(ui)).into_iter().find(|&id| ui.get::<Button>(id).is_some_and(|b| b.text == text)).unwrap_or_else(|| panic!("sem o botão {text}"))
}

/// O editor (ou combo) do campo com esse rótulo.
fn editor(ui: &Ui, caption: &str) -> ComponentId {
    let line = all(ui, dialog(ui))
        .into_iter()
        .find(|&id| ui.get::<Label>(id).is_some_and(|l| l.text == caption))
        .and_then(|l| ui.parent(l))
        .unwrap_or_else(|| panic!("sem o campo {caption}"));
    ui.children(line).iter().copied().find(|&c| ui.get::<Edit>(c).is_some() || ui.get::<ComboBox>(c).is_some()).unwrap()
}

/// Muda o editor como a pessoa faria: o valor e o evento.
fn fill(ui: &mut Ui, caption: &str, value: &str) {
    let id = editor(ui, caption);
    if ui.get::<ComboBox>(id).is_some() {
        ui.set_prop(id, "value", value).unwrap();
    } else {
        ui.set_prop(id, "text", value).unwrap();
    }
    ui.fire(id, "on_change", &aylis_core::EventArgs::Text(value.into()));
}

fn accept(ui: &mut Ui) {
    let form = dialog(ui);
    ui.set_modal_result(form, ModalResult::Ok);
}

fn texts(ui: &Ui) -> Vec<String> {
    all(ui, dialog(ui)).into_iter().filter_map(|id| ui.get::<Label>(id).map(|l| l.text.clone())).collect()
}

#[test]
fn the_screen_groups_creates_and_changes_the_routes() {
    let (dir, project) = project("rotas");
    let (mut ide, state) = ide(&project);
    let ids = ide.ids;
    let ui = &mut ide.ui;
    apiview::open(ui, &state, &ids);
    let shown = texts(ui);
    assert!(shown.iter().any(|t| t == "Status") && shown.iter().any(|t| t == "/api/status") && shown.iter().any(|t| t == "pública"), "{shown:?}");

    // Um módulo novo, com o DataModule sugerido pelo título.
    let b = button(ui, "+ Módulo");
    ui.click(b);
    fill(ui, "Título", "Clientes");
    assert_eq!(ui.get::<ComboBox>(editor(ui, "DataModule")).unwrap().text(), "dmClientes");
    fill(ui, "Caminho", "/clientes");
    accept(ui);
    assert!(state.borrow().project.as_ref().unwrap().is_data_module("dmClientes"));

    // Uma rota nele: o handler sugerido acompanha o método e o caminho.
    let b = button(ui, "+ Rota");
    ui.click(b);
    assert_eq!(ui.get::<ComboBox>(editor(ui, "Handler")).unwrap().text(), "listar");
    fill(ui, "Caminho", "/{id}");
    assert_eq!(ui.get::<ComboBox>(editor(ui, "Handler")).unwrap().text(), "obter");
    assert!(texts(ui).iter().any(|t| t == "GET /api/clientes/{id}"), "{:?}", texts(ui));
    fill(ui, "Permissão", "clientes.ler");
    accept(ui);
    let routes = Routes::load(&state);
    let module = routes.modules.iter().find(|m| m.form == "dmClientes").unwrap();
    assert_eq!((module.title.as_str(), module.path.as_str()), ("Clientes", "/clientes"));
    let route = &module.routes[0];
    assert_eq!((route.name.as_str(), route.path.as_str(), route.handler.as_str(), route.permission.as_str()), ("rotObter", "/{id}", "obter", "clientes.ler"));
    assert_eq!(route.access, ApiAccess::Authenticated);
    assert!(routes.problems.is_empty(), "{:?}", routes.problems);
    assert!(texts(ui).iter().any(|t| t == "clientes.ler"));

    // A mesma rota de novo: o diálogo não fecha e diz por quê.
    let b = button(ui, "+ Rota");
    ui.click(b);
    let editing = dialog(ui);
    fill(ui, "Caminho", "/{codigo}");
    accept(ui);
    assert_eq!(dialog(ui), editing);
    assert!(texts(ui).iter().any(|t| t.contains("rota repetida")), "{:?}", texts(ui));
    ui.set_modal_result(editing, ModalResult::Cancel);

    // O código: grava, gera o esqueleto e abre na função.
    let b = button(ui, "Código");
    ui.click(b);
    let source = std::fs::read_to_string(project.dir().join("rust/src/forms/clientes.rs")).unwrap();
    assert!(source.contains("pub fn obter(req: crate::generated::api::"), "{source}");
    let status = state.borrow().status.clone();
    assert!(status.starts_with("Código:") && !status.ends_with(".rs"), "na linha da função: {status}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// O "→" ao lado do handler, como no inspetor: grava a rota e abre o fonte na função; recusado
/// (sem handler), fica no cadastro e o OK seguinte não sai para o código.
#[test]
fn the_arrow_beside_the_handler_opens_its_source() {
    let (dir, project) = project("seta_handler");
    let (mut ide, state) = ide(&project);
    let ids = ide.ids;
    let ui = &mut ide.ui;
    apiview::open(ui, &state, &ids);
    let routes_window = dialog(ui);
    let b = button(ui, "+ Módulo");
    ui.click(b);
    fill(ui, "Título", "Clientes");
    fill(ui, "Caminho", "/clientes");
    accept(ui);

    // Sem handler, o "→" é recusado e o diálogo fica.
    let b = button(ui, "+ Rota");
    ui.click(b);
    let editing = dialog(ui);
    fill(ui, "Handler", "");
    let arrow = button(ui, "→");
    ui.click(arrow);
    assert_eq!(dialog(ui), editing);
    assert!(texts(ui).iter().any(|t| t.contains("informe o handler")), "{:?}", texts(ui));
    // O OK seguinte só grava: a tela das rotas continua aberta.
    fill(ui, "Handler", "listar");
    accept(ui);
    assert_eq!(dialog(ui), routes_window);
    assert!(Routes::load(&state).modules.iter().any(|m| m.routes.iter().any(|r| r.handler == "listar")));

    // Na rota nova, o "→" grava, gera o esqueleto e abre na função, saindo das rotas.
    let b = button(ui, "+ Rota");
    ui.click(b);
    fill(ui, "Caminho", "/{id}");
    let arrow = button(ui, "→");
    ui.click(arrow);
    assert!(!ui.open_forms().contains(&routes_window), "a tela das rotas fecha");
    let module = Routes::load(&state).modules.into_iter().find(|m| m.form == "dmClientes").unwrap();
    assert!(module.routes.iter().any(|r| r.handler == "obter" && r.path == "/{id}"), "{:?}", module.routes);
    let source = std::fs::read_to_string(project.dir().join("rust/src/forms/clientes.rs")).unwrap();
    assert!(source.contains("pub fn obter(req: crate::generated::api::"), "{source}");
    let status = state.borrow().status.clone();
    assert!(status.starts_with("Código:") && !status.ends_with(".rs"), "na linha da função: {status}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Um handler chamado `api` tem o pedido `ApiRequest`, o mesmo nome do tipo do Aylis: o módulo
/// gerado não importa os tipos do Aylis, para os dois não colidirem (relatado por um app).
#[test]
fn a_handler_named_api_does_not_collide_with_the_aylis_types() {
    let (dir, project) = project("handler_api");
    let (mut ide, state) = ide(&project);
    let ids = ide.ids;
    let ui = &mut ide.ui;
    apiview::open(ui, &state, &ids);
    let b = button(ui, "+ Módulo");
    ui.click(b);
    fill(ui, "Título", "Rotas");
    fill(ui, "Caminho", "/rotas");
    accept(ui);
    let b = button(ui, "+ Rota");
    ui.click(b);
    fill(ui, "Handler", "api");
    accept(ui);
    actions::generate_code(ui, &state).unwrap();
    let generated = std::fs::read_to_string(project.dir().join("rust/generated/api.rs")).unwrap();
    assert!(generated.contains("pub struct ApiRequest {"), "{generated}");
    assert!(!generated.contains("use aylis::api::"), "nada importado que colida: {generated}");
    assert!(generated.contains("from_request(request: &aylis::api::ApiRequest) -> Result<Self, aylis::api::ApiError>"), "{generated}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// O cache pela tela: o diálogo confere, grava no form e o resumo acompanha.
#[test]
fn the_cache_of_a_route() {
    let (dir, project) = project("rotas_cache");
    let (mut ide, state) = ide(&project);
    let ids = ide.ids;
    let ui = &mut ide.ui;
    let open_cache = |ui: &mut Ui| {
        let line = ui.parent(all(ui, dialog(ui)).into_iter().find(|&id| ui.get::<Label>(id).is_some_and(|l| l.text == "Cache")).unwrap()).unwrap();
        let b = ui.children(line).iter().copied().find(|&c| ui.get::<Button>(c).is_some()).unwrap();
        ui.click(b);
    };
    apiview::open(ui, &state, &ids);
    let b = button(ui, "+ Rota");
    ui.click(b);
    fill(ui, "Caminho", "/{id}");
    assert!(texts(ui).iter().any(|t| t == "não guarda"));
    open_cache(ui);
    let editing = dialog(ui);
    fill(ui, "Guardar por (segundos)", "dez");
    accept(ui);
    assert_eq!(dialog(ui), editing, "não é um número");
    fill(ui, "Guardar por (segundos)", "1,5");
    fill(ui, "A resposta guardada", "Uma para todos");
    fill(ui, "Nomes para limpar", "status;status {codigo}");
    accept(ui);
    assert!(texts(ui).iter().any(|t| t == "guarda por 1.5 s · uma para todos"), "{:?}", texts(ui));
    // O nome com um parâmetro que a rota não tem: ela não grava.
    let editing = dialog(ui);
    accept(ui);
    assert_eq!(dialog(ui), editing);
    assert!(texts(ui).iter().any(|t| t.contains("a rota não tem o parâmetro 'codigo'")), "{:?}", texts(ui));
    open_cache(ui);
    fill(ui, "Nomes para limpar", "status;status {id}");
    accept(ui);
    accept(ui);
    let routes = Routes::load(&state);
    let route = routes.modules[0].routes.iter().find(|r| r.path == "/{id}").unwrap();
    assert_eq!((route.cache_time, route.cache_by, route.cache_names.as_str()), (1500, aylis_api::ApiCacheBy::Everyone, "status;status {id}"));
    assert!(routes.problems.is_empty(), "{:?}", routes.problems);
    let _ = std::fs::remove_dir_all(&dir);
}

/// O CORS: um site por linha, e o que o navegador nunca mandaria é recusado na hora.
#[test]
fn the_sites_that_may_call_the_api() {
    let (dir, project) = project("rotas_cors");
    let (mut ide, state) = ide(&project);
    let ids = ide.ids;
    let ui = &mut ide.ui;
    apiview::open(ui, &state, &ids);
    let b = button(ui, "CORS…");
    ui.click(b);
    let editing = dialog(ui);
    let m = memo(ui, "Sites");
    ui.set_prop(m, "text", "https://app.exemplo.com/loja").unwrap();
    accept(ui);
    assert_eq!(dialog(ui), editing, "o caminho não faz parte da origem");
    assert!(texts(ui).iter().any(|t| t.contains("cors_origins")), "{:?}", texts(ui));
    ui.set_prop(m, "text", "https://app.exemplo.com/\nhttp://localhost:5173").unwrap();
    fill(ui, "Outros cabeçalhos", "X Empresa");
    accept(ui);
    assert_eq!(dialog(ui), editing, "um nome de cabeçalho não tem espaço");
    fill(ui, "Outros cabeçalhos", "X-Empresa; X-Versao");
    accept(ui);
    let server = Routes::load(&state).server.unwrap();
    assert_eq!((server.cors_origins.as_str(), server.cors_headers.as_str()), ("https://app.exemplo.com;http://localhost:5173", "X-Empresa;X-Versao"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// O site que a API entrega: criar com a página de partida, a pasta errada e o caminho repetido.
#[test]
fn the_files_of_a_site() {
    let (dir, project) = project("api_site");
    let (mut ide, state) = ide(&project);
    let ids = ide.ids;
    let ui = &mut ide.ui;
    apiview::open(ui, &state, &ids);
    let click = |ui: &mut Ui, text: &str| {
        let b = button(ui, text);
        ui.click(b);
    };
    click(ui, "+ Site");
    fill(ui, "Pasta", "forms");
    accept(ui);
    assert!(texts(ui).iter().any(|t| t.contains("assets/site")), "fora dos assets não vale: {:?}", texts(ui));
    fill(ui, "Pasta", "assets/site");
    fill(ui, "No navegador", "60");
    accept(ui);
    assert!(texts(ui).iter().any(|t| t == "SITE"), "{:?}", texts(ui));
    let sites = Routes::load(&state).sites;
    assert_eq!((sites.len(), sites[0].path.as_str(), sites[0].folder.as_str(), sites[0].cache_browser), (1, "/", "assets/site", 60_000));
    // A pasta nasce com uma página: o programa liga na hora.
    assert!(project.dir().join("assets/site/index.html").is_file());

    // Dois no mesmo caminho, não; noutro, sim.
    click(ui, "+ Site");
    accept(ui);
    assert!(texts(ui).iter().any(|t| t.contains("já é do")), "{:?}", texts(ui));
    fill(ui, "Caminho", "admin");
    fill(ui, "Arquivos", "Memória (o código põe os arquivos)");
    accept(ui);
    assert_eq!(Routes::load(&state).sites[1].path, "/admin");
    click(ui, "Excluir");
    assert_eq!(Routes::load(&state).sites.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Uma tabela com o detalhe, uma tarefa e as rotas de uma documentação, pela tela.
#[test]
fn tables_tasks_and_an_imported_document() {
    let (dir, project) = project("api_tables");
    let (mut ide, state) = ide(&project);
    let ids = ide.ids;
    let ui = &mut ide.ui;
    apiview::open(ui, &state, &ids);
    let click = |ui: &mut Ui, text: &str| {
        let b = button(ui, text);
        ui.click(b);
    };
    click(ui, "+ Tabela");
    let editing = dialog(ui);
    accept(ui);
    assert_eq!(dialog(ui), editing, "sem a tabela, não grava");
    fill(ui, "Tabela", "pedidos");
    fill(ui, "Colunas", "cliente;total");
    fill(ui, "Só de quem chama", "empresa_id=@user.empresa");
    fill(ui, "Antes de gravar", "conferir_pedido");
    accept(ui);
    assert!(texts(ui).iter().any(|t| t.contains("rota repetida")), "o módulo já tem um GET nele: {:?}", texts(ui));
    fill(ui, "Caminho", "/pedidos");
    accept(ui);
    assert!(texts(ui).iter().any(|t| t == "TABELA"), "{:?}", texts(ui));
    // Os itens dentro dela: o combo já traz o lugar, e a ligação é obrigatória.
    click(ui, "+ Tabela");
    fill(ui, "Dentro de", "Status → pedidos");
    fill(ui, "Tabela", "itens");
    accept(ui);
    assert!(texts(ui).iter().any(|t| t.contains("master_fields")), "{:?}", texts(ui));
    fill(ui, "Ligação", "pedido_id=id");
    accept(ui);
    let routes = Routes::load(&state);
    let table = aylis_api::model::tables_of(&routes.modules[0].routes)[0].clone();
    assert_eq!((table.name.as_str(), table.details[0].name.as_str(), table.details[0].master_fields.as_str()), ("tabPedidos", "tabItens", "pedido_id=id"));
    assert!(routes.problems.is_empty(), "{:?}", routes.problems);
    // Editar abre o cadastro da tabela, com o que ela tem.
    click(ui, "Editar…");
    assert_eq!(aylis_ide::dialogs::text_of(ui, editor(ui, "Tabela")), "itens");
    accept(ui);

    click(ui, "+ Tarefa");
    fill(ui, "Handler", "limpar");
    accept(ui);
    assert!(texts(ui).iter().any(|t| t.contains("⚠")), "sem quando: {:?}", texts(ui));
    fill(ui, "A cada", "5");
    fill(ui, "Nos horários", "03:00");
    accept(ui);
    let task = Routes::load(&state).tasks[0].clone();
    assert_eq!((task.name.as_str(), task.every, task.at.as_str()), ("tskLimpar", 300_000, "03:00"));
    assert!(texts(ui).iter().any(|t| t.contains("5 min; 03:00")), "{:?}", texts(ui));

    // O código: o esqueleto da tarefa e o do que roda antes de gravar.
    click(ui, "Código");
    let form = |name: &str| project.form(name).unwrap().file.replace(".json", ".rs");
    let main = std::fs::read_to_string(project.dir().join("rust/src").join(form(&project.main_form))).unwrap();
    assert!(main.contains("pub fn limpar(ctx: &ApiContext) -> Result<(), ApiError>"), "{main}");
    apiview::open(ui, &state, &ids);
    let row = all(ui, dialog(ui)).into_iter().find(|&id| ui.get::<Label>(id).is_some_and(|l| l.text == "TABELA")).unwrap();
    let row = ui.parent(row).unwrap();
    ui.click(row);
    click(ui, "Código");
    let source = std::fs::read_to_string(project.dir().join("rust/src").join(form("dmStatus"))).unwrap();
    assert!(source.contains("pub fn conferir_pedido(change: &mut ApiChange, db: &Db, ctx: &ApiContext)"), "{source}");

    let file = dir.join("pets.json");
    std::fs::write(&file, r#"{"openapi":"3.0.0","info":{"title":"Pets","version":"1"},"paths":{"/pets":{"get":{"tags":["Pets"],"operationId":"listPets","responses":{}}}}}"#).unwrap();
    let done = apiview::import(&state, &file).unwrap();
    assert_eq!((done.routes, done.forms.as_slice()), (1, ["dmPets".to_string()].as_slice()));
    assert!(Routes::load(&state).modules.iter().any(|m| m.form == "dmPets" && m.routes[0].handler == "list_pets"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Uma rota que fica aberta: o tipo sai na lista, o código nasce com as três funções, e o teste é na
/// página da documentação.
#[test]
fn a_route_that_stays_open() {
    let (dir, project) = project("aberta");
    let (mut ide, state) = ide(&project);
    let ids = ide.ids;
    let ui = &mut ide.ui;
    apiview::open(ui, &state, &ids);
    let b = button(ui, "+ Rota");
    ui.click(b);
    let method = editor(ui, "Método");
    ui.set_prop(method, "item_index", 5i64).unwrap();
    fill(ui, "Caminho", "/ao-vivo");
    assert_eq!(ui.get::<ComboBox>(editor(ui, "Handler")).unwrap().text(), "conversar_ao_vivo");
    assert!(texts(ui).iter().any(|t| t == "WS /api/status/ao-vivo"), "{:?}", texts(ui));
    accept(ui);
    let routes = Routes::load(&state);
    let route = routes.modules[0].routes.iter().find(|r| r.handler == "conversar_ao_vivo").unwrap();
    assert_eq!(route.kind, aylis_api::ApiRouteKind::WebSocket);
    assert!(routes.problems.is_empty(), "{:?}", routes.problems);
    assert!(texts(ui).iter().any(|t| t == "WS"));
    let b = button(ui, "Testar…");
    ui.click(b);
    assert!(texts(ui).iter().any(|t| t.contains("/docs#dmStatus_rotConversarAoVivo")), "{:?}", texts(ui));
    // Editar mostra o que está gravado.
    let b = button(ui, "Editar…");
    ui.click(b);
    assert_eq!(ui.get::<ComboBox>(editor(ui, "Método")).unwrap().item_index, 5);
    let editing = dialog(ui);
    ui.set_modal_result(editing, ModalResult::Cancel);
    let b = button(ui, "Código");
    ui.click(b);
    let source = std::fs::read_to_string(project.dir().join("rust/src/forms/status.rs")).unwrap();
    assert_eq!(source.matches("pub fn conversar_ao_vivo").count(), 3, "{source}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn each_change_is_one_undo_step() {
    let (dir, project) = project("rotas_desfazer");
    let (_ide, state) = ide(&project);
    let place = Place { form: "dmStatus".into(), module: "modStatus".into(), route: None };
    let count = |state: &Shared| Routes::load(state).modules.iter().map(|m| m.routes.len()).sum::<usize>();
    let mut route = Route { method: ApiMethod::Post, handler: "criar".into(), params: vec![ApiParam { name: "nome".into(), place: "body".into(), required: true, ..Default::default() }], enabled: true, ..Default::default() };
    let saved = apiview::save_route(&state, &place, &route).unwrap();
    assert_eq!(saved.route.as_deref(), Some("rotCriar"));
    let found = Routes::load(&state).modules[0].routes[1].clone();
    assert_eq!(found.params, route.params);
    assert_eq!((found.stream_body, found.max_body), (false, 0));
    assert!(state.borrow_mut().doc.undo());
    assert_eq!(count(&state), 1);
    assert!(state.borrow_mut().doc.redo());
    route.path = "/novo".into();
    apiview::save_route(&state, &saved, &route).unwrap();
    assert!(state.borrow_mut().doc.undo());
    assert_eq!(Routes::load(&state).modules[0].routes[1].path, "");
    apiview::delete(&state, &saved).unwrap();
    assert_eq!(count(&state), 1);
    apiview::save_module(&state, "dmStatus", "modStatus", &Module { title: "Saúde".into(), path: "/saude".into(), enabled: true, ..Default::default() }).unwrap();
    assert_eq!(Routes::load(&state).modules[0].label(), "Saúde");
    apiview::delete(&state, &place).unwrap();
    assert!(Routes::load(&state).modules.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Duas rotas do mesmo caminho, uma desligada: a conferência só recusa quando as duas valem.
#[test]
fn a_repeated_route_is_refused_only_when_both_are_on() {
    let route = |name: &str, on: bool| Route { name: name.into(), handler: format!("h{name}"), enabled: on, ..Default::default() };
    let modules = vec![Module { form: "dmA".into(), name: "modA".into(), path: "/a".into(), enabled: true, routes: vec![route("um", true)], ..Default::default() }];
    let place = Place { form: "dmA".into(), module: "modA".into(), route: None };
    assert!(apiview::validate(&modules, &place, route("", true)).is_err());
    assert!(apiview::validate(&modules, &place, route("", false)).is_ok());
    assert!(apiview::validate(&modules, &place, route("um", true)).is_ok(), "a própria rota não conta");
}

/// O modelo API escolhido no Novo projeto com a IDE em outro idioma: a lista aparece traduzida.
#[test]
fn the_wizard_creates_an_api_in_any_ide_language() {
    let dir = std::env::temp_dir().join(format!("aylis_ide_api_es_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state = shared(Document::new());
    state.borrow_mut().language = "es".into();
    let mut ide = app::build(state.clone());
    let form = ide.form;
    let ui = &mut ide.ui;
    ui.show(form).unwrap();
    actions::new_project(ui, &state, &ide.ids);
    let d = dialog(ui);
    // Na ordem da tela: o tipo e o modelo.
    let combos: Vec<ComponentId> = all(ui, d).into_iter().filter(|&id| ui.get::<ComboBox>(id).is_some()).collect();
    let of = |ui: &Ui, n: usize| combos.iter().copied().find(|&id| ui.get::<ComboBox>(id).unwrap().items.len() == n);
    let kind = of(ui, ProjectKind::ALL.len()).expect("o combo do tipo");
    let index = ProjectKind::ALL.iter().position(|k| *k == ProjectKind::Service).unwrap();
    ui.get_mut::<ComboBox>(kind).unwrap().item_index = index as i64;
    ui.fire(kind, "on_change", &aylis_core::EventArgs::None);
    let template = combos.iter().copied().find(|&id| ui.get::<ComboBox>(id).unwrap().items.last().is_some_and(|i| i == "API")).expect("o combo do modelo");
    ui.get_mut::<ComboBox>(template).unwrap().item_index = 1;
    ui.fire(template, "on_change", &aylis_core::EventArgs::None);
    // O nome e a pasta são os dois primeiros campos, na ordem da tela.
    let (mut stack, mut edits) = (vec![d], Vec::new());
    while let Some(id) = stack.pop() {
        if ui.get::<Edit>(id).is_some() {
            edits.push(id);
        }
        stack.extend(ui.children(id).iter().rev().copied());
    }
    for (id, text) in edits.iter().zip(["Loja".to_string(), dir.display().to_string()]) {
        ui.get_mut::<Edit>(*id).unwrap().text = text;
    }
    ui.set_modal_result(d, ModalResult::Ok);
    let project = state.borrow().project.clone();
    let project = project.unwrap_or_else(|| panic!("não criou: {} {:?}", state.borrow().status, texts(ui)));
    assert!(project.dir().join("forms/status.json").exists(), "a rota de exemplo");
    aylis_tools::trust::forget_dir(&project.dir());
    let _ = std::fs::remove_dir_all(&dir);
}

/// O Testar: monta o pedido com os campos, manda pela rede e mostra a resposta. O token só vai no
/// cabeçalho, num campo de senha.
#[test]
fn the_test_dialog_sends_the_request_and_shows_the_reply() {
    use std::io::{Read, Write};
    let (dir, project) = project("rotas_testar");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let principal = project.dir().join("forms/principal.json");
    let mut form: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&principal).unwrap()).unwrap();
    let server = form["root"]["children"].as_array_mut().unwrap().iter_mut().find(|c| c["class"] == "ApiServer").unwrap();
    server["port"] = port.into();
    std::fs::write(&principal, form.to_string()).unwrap();
    let served = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        let mut request = Vec::new();
        let mut part = [0u8; 4096];
        while !request.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = stream.read(&mut part).unwrap();
            assert!(n > 0, "o pedido acabou antes dos cabeçalhos");
            request.extend_from_slice(&part[..n]);
        }
        stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 8\r\nconnection: close\r\n\r\n{\"id\":7}").unwrap();
        String::from_utf8_lossy(&request).into_owned()
    });

    let (mut ide, state) = ide(&project);
    let ids = ide.ids;
    let ui = &mut ide.ui;
    let place = Place { form: "dmStatus".into(), module: "modStatus".into(), route: None };
    let route = Route { path: "/{id}".into(), handler: "obter".into(), params: vec![ApiParam { name: "id".into(), ..Default::default() }], enabled: true, ..Default::default() };
    apiview::save_route(&state, &place, &route).unwrap();
    apiview::open(ui, &state, &ids);
    // A linha da rota, escolhida como no clique.
    let line = all(ui, dialog(ui)).into_iter().find(|&id| ui.get::<Label>(id).is_some_and(|l| l.text == "/api/status/{id}")).unwrap();
    let row = ui.parent(line).unwrap();
    ui.click(row);
    let b = button(ui, "Testar…");
    ui.click(b);
    fill(ui, "id *", "7");
    fill(ui, "Token", "segredo.do.teste");
    assert!(ui.get::<Edit>(editor(ui, "Token")).unwrap().password);
    let b = button(ui, "Enviar");
    ui.click(b);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !texts(ui).iter().any(|t| t.starts_with("200 · ")) {
        assert!(std::time::Instant::now() < until, "sem resposta: {:?}", texts(ui));
        ui.process_posted();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let request = served.join().unwrap();
    assert!(request.starts_with("GET /api/status/7 HTTP/1.1\r\n"), "{request}");
    assert!(request.to_lowercase().contains("authorization: bearer segredo.do.teste\r\n"), "{request}");
    let shown = all(ui, dialog(ui)).into_iter().find_map(|id| ui.get::<aylis_controls::Memo>(id).map(|m| m.text.clone())).unwrap();
    assert!(shown.contains("\"id\""), "{shown}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// O texto de várias linhas do campo com esse rótulo.
fn memo(ui: &Ui, caption: &str) -> ComponentId {
    let label = all(ui, dialog(ui)).into_iter().find(|&id| ui.get::<Label>(id).is_some_and(|l| l.text == caption)).unwrap();
    let line = ui.parent(label).unwrap();
    ui.children(line).iter().copied().find(|&c| ui.get::<aylis_controls::Memo>(c).is_some()).unwrap()
}

#[test]
fn documenting_the_api() {
    let (dir, project) = project("rotas_documentacao");
    let (mut ide, state) = ide(&project);
    let ids = ide.ids;
    let ui = &mut ide.ui;
    apiview::open(ui, &state, &ids);
    let b = button(ui, "Documentação…");
    ui.click(b);
    fill(ui, "Título", "API da loja");
    let m = memo(ui, "Descrição");
    ui.set_prop(m, "text", "Pedidos e clientes.").unwrap();
    fill(ui, "Quem vê a página", "Quem alcança a API");
    // Ver, sem gravar no form: a página já sai com o que está na tela.
    let b = button(ui, "Ver");
    ui.click(b);
    let html = std::fs::read_to_string(project.dir().join(".aylis/api-docs.html")).unwrap();
    assert!(html.contains("<title>API da loja</title>") && html.contains("Pedidos e clientes.") && html.contains("/api/status"));
    // Um caminho com parâmetro não é um endereço.
    let editing = dialog(ui);
    fill(ui, "Caminho", "/docs/{x}");
    accept(ui);
    assert_eq!(dialog(ui), editing);
    fill(ui, "Caminho", "/ajuda");
    accept(ui);
    let server = Routes::load(&state).server.unwrap();
    assert_eq!((server.title.as_str(), server.description.as_str(), server.docs, server.docs_path.as_str()), ("API da loja", "Pedidos e clientes.", aylis_api::ApiDocs::Public, "/ajuda"));

    // A rota: o texto, em desuso e as respostas que já tinha, que ninguém tirou.
    let place = Place { form: "dmStatus".into(), module: "modStatus".into(), route: Some("rotStatus".into()) };
    let found = Routes::load(&state).modules[0].routes[0].clone();
    let place = Place { route: Some(found.name.clone()), ..place };
    let reply = aylis_api::ApiReply { status: 200, description: "No ar".into(), example: String::new() };
    apiview::save_route(&state, &place, &Route { replies: vec![reply.clone()], ..found }).unwrap();
    ui.set_modal_result(dialog(ui), ModalResult::Cancel);
    apiview::open(ui, &state, &ids);
    let line = all(ui, dialog(ui)).into_iter().find(|&id| ui.get::<Label>(id).is_some_and(|l| l.text == "/api/status")).unwrap();
    let mut row = line;
    while !ui.has_handler(row, "on_dbl_click") {
        row = ui.parent(row).unwrap();
    }
    ui.fire(row, "on_click", &aylis_core::EventArgs::None);
    let b = button(ui, "Editar…");
    ui.click(b);
    assert!(texts(ui).iter().any(|t| t == "respostas: 200"), "{:?}", texts(ui));
    let line = ui.parent(all(ui, dialog(ui)).into_iter().find(|&id| ui.get::<Label>(id).is_some_and(|l| l.text == "Documentação")).unwrap()).unwrap();
    let b = ui.children(line).iter().copied().find(|&c| ui.get::<Button>(c).is_some()).unwrap();
    ui.click(b);
    let m = memo(ui, "Descrição");
    ui.set_prop(m, "text", "Para o balanceador.").unwrap();
    accept(ui);
    accept(ui);
    let route = Routes::load(&state).modules[0].routes[0].clone();
    assert_eq!((route.description.as_str(), route.replies, route.deprecated), ("Para o balanceador.", vec![reply], false));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Projeto → APIs usadas…: acrescentar a API de outro projeto gera o cliente dela e mostra como usar.
#[test]
fn another_project_uses_the_api() {
    let (api_dir, api) = project("client_api");
    let app_dir = api_dir.join("app");
    let app = create_with(&app_dir, "Balcao", &NewProjectOptions::default()).unwrap();
    let (mut ide, state) = ide(&app);
    let ui = &mut ide.ui;
    aylis_ide::clientview::open(ui, &state, &ide.ids);
    assert!(texts(ui).iter().any(|t| t.starts_with("Nenhuma API ainda")));
    let form = dialog(ui);
    ui.set_modal_result(form, ModalResult::Cancel);

    assert_eq!(aylis_ide::clientview::add(&state, &api.path).unwrap(), "loja");
    assert!(aylis_ide::clientview::add(&state, &app.path).is_err(), "não é uma API");
    let code = std::fs::read_to_string(app.code_dir().join("generated/clients/loja.rs")).unwrap();
    assert!(code.contains("pub fn consultar(self"), "{code}");
    assert_eq!(Project::open(&app.path).unwrap().api_clients.len(), 1, "gravado");

    aylis_ide::clientview::open(ui, &state, &ide.ids);
    let shown = texts(ui);
    assert!(shown.iter().any(|t| t == "status.consultar") && shown.iter().any(|t| t == "GET /api/status"), "{shown:?}");
    let sample = all(ui, dialog(ui)).into_iter().find(|&id| ui.get::<aylis_controls::Memo>(id).is_some()).unwrap();
    let sample = ui.get_prop(sample, "text").unwrap();
    assert!(sample.to_str().unwrap().contains("clients::Loja::new(self.httpApi.id)"), "{sample:?}");

    aylis_ide::clientview::remove(&state, "loja").unwrap();
    assert!(!app.code_dir().join("generated/clients/loja.rs").exists());
    let _ = std::fs::remove_dir_all(&api_dir);
}

/// As estatísticas e a página personalizada: gravadas no `ApiServer`, e o projeto da página dentro do
/// projeto da API.
#[test]
fn the_statistics_and_the_custom_pages() {
    let (dir, project) = project("rotas_estatisticas");
    let (mut ide, state) = ide(&project);
    let ids = ide.ids;
    let ui = &mut ide.ui;
    apiview::open(ui, &state, &ids);
    let b = button(ui, "Estatísticas…");
    ui.click(b);
    let editing = dialog(ui);
    let on = all(ui, editing).into_iter().find(|&id| ui.get::<aylis_controls::CheckBox>(id).is_some()).unwrap();
    ui.set_prop(on, "checked", true).unwrap();
    ui.fire(on, "on_change", &aylis_core::EventArgs::None);
    assert!(texts(ui).iter().any(|t| t.ends_with("/stats")), "{:?}", texts(ui));
    // Um número que não é, e o mesmo caminho da documentação.
    for (caption, wrong, right) in [("Guardar por (dias)", "muitos", "7"), ("Caminho", "/docs", "/numeros"), ("Caminho", "/n/{x}", "/numeros")] {
        fill(ui, caption, wrong);
        accept(ui);
        assert_eq!(dialog(ui), editing, "{caption}: {wrong}");
        fill(ui, caption, right);
    }
    fill(ui, "Chamadas por rota", "");
    let token = editor(ui, "Variável do token");
    assert!(ui.control(token).unwrap().enabled());
    fill(ui, "Quem vê a página", "Público na rede, sem token");
    assert!(!ui.control(token).unwrap().enabled(), "público não tem token");
    // A personalizada: só ela se abre e se publica.
    let open = button(ui, "Abrir o projeto");
    assert!(!ui.control(open).unwrap().enabled());
    fill(ui, "Página", "Personalizada");
    assert!(ui.control(open).unwrap().enabled());
    ui.click(open);
    let custom = Project::open(&project.dir().join("pages/ApiStats/ApiStats.aylisproj")).unwrap();
    assert!(custom.form("frmStats").is_some() && custom.dir().join("rust/src/forms/stats.rs").is_file());
    accept(ui);
    let server = Routes::load(&state).server.unwrap();
    assert!(server.metrics && server.stats == aylis_api::ApiStats::Public);
    assert_eq!((server.stats_path.as_str(), server.stats_page.as_str(), server.stats_days, server.stats_calls), ("/numeros", "assets/stats", 7, 10_000));

    // Desligar a página guarda o resto; a pronta volta a valer.
    let b = button(ui, "Estatísticas…");
    ui.click(b);
    fill(ui, "Página", "A pronta do Aylis");
    let on = all(ui, dialog(ui)).into_iter().find(|&id| ui.get::<aylis_controls::CheckBox>(id).is_some()).unwrap();
    ui.set_prop(on, "checked", false).unwrap();
    accept(ui);
    let server = Routes::load(&state).server.unwrap();
    assert_eq!((server.metrics, server.stats_path.as_str(), server.stats_page.as_str(), server.stats_days), (true, "", "", 7));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Os textos dos `Label` dentro de `id`, na ordem da árvore.
fn labels(ui: &Ui, id: ComponentId) -> Vec<String> {
    all(ui, id).into_iter().filter_map(|c| ui.get::<Label>(c).map(|l| l.text.clone())).collect()
}

/// A faixa das abas do centro.
fn strip(ui: &Ui, ids: &app::Ids) -> ComponentId {
    all(ui, ids.tabs).into_iter().find(|&c| ui.get::<aylis_controls::TabStrip>(c).is_some()).unwrap()
}

/// O item do menu principal da IDE com esse texto está à vista.
fn menu_shown(ui: &Ui, form: ComponentId, text: &str) -> bool {
    let item = all(ui, form).into_iter().find(|&c| ui.get::<aylis_controls::MenuItem>(c).is_some_and(|m| m.text == text)).unwrap_or_else(|| panic!("sem o item {text}"));
    ui.get_prop(item, "visible").unwrap() == aylis_core::PropValue::Bool(true)
}

/// O projeto de API abre na aba fixa das rotas, a primeira, que não fecha; a paleta só tem os
/// não visuais, com a API e o banco à frente, e o que desenha tela some dos menus.
#[test]
fn the_api_project_lives_in_the_pinned_routes_tab() {
    let (dir, project) = project("aba_fixa");
    let (mut ide, state) = ide(&project);
    let (ids, form) = (ide.ids, ide.form);
    let ui = &mut ide.ui;
    app::refresh(ui, &state, &ids);
    assert!(state.borrow().routes_view, "abre nas rotas");
    assert!(ui.control(ids.routes_host).unwrap().visible() && !ui.control(ids.surface).unwrap().visible());
    let strip = strip(ui, &ids);
    let first = ui.get::<aylis_controls::TabStrip>(strip).unwrap().tabs()[0].clone();
    assert!(first.pinned && first.title == "Rotas da API", "{first:?}");
    assert!(labels(ui, ids.routes_host).iter().any(|t| t == "/api/status"));
    // Um botão só para criar: o "+ Novo" abre o menu com o que cria.
    let buttons: Vec<String> = all(ui, ids.routes_host).into_iter().filter_map(|c| ui.get::<Button>(c).map(|b| b.text.clone())).collect();
    assert!(!buttons.iter().any(|b| b.starts_with("+ ") && b != "+ Novo ▾"), "{buttons:?}");
    let new = all(ui, ids.routes_host).into_iter().find(|&c| ui.get::<Button>(c).is_some_and(|b| b.text == "+ Novo ▾")).unwrap();
    ui.layout();
    ui.click(new);
    assert!(ui.children(form).iter().any(|&c| ui.class_name(c) == Some("MenuOverlay")), "o menu abriu");
    let items: Vec<String> = all(ui, ids.routes_host).into_iter().filter_map(|c| ui.get::<aylis_controls::MenuItem>(c).map(|m| m.text.clone())).collect();
    assert_eq!(items, ["Rota", "Módulo", "Tabela", "Tarefa", "Site"]);

    let palette = labels(ui, ids.palette);
    let at = |name: &str| palette.iter().position(|t| t == name);
    assert!(at("ApiServer").is_some() && at("Database").is_some(), "{palette:?}");
    assert!(at("Button").is_none() && at("Label").is_none() && at("TrayIcon").is_none(), "nada de tela: {palette:?}");
    assert!(at("ApiServer") < at("Timer"), "a API à frente: {palette:?}");
    assert!(!ui.control(ids.palette_tabs).unwrap().visible(), "sem as abas de plataforma");
    assert!(menu_shown(ui, form, "Rotas da API…"));
    assert!(!menu_shown(ui, form, "Novo form…") && !menu_shown(ui, form, "Ícones…"));

    // O DataModule na outra aba, e de volta às rotas.
    ui.fire(strip, "on_change", &aylis_core::EventArgs::Value(1_i64.into()));
    assert!(!state.borrow().routes_view);
    assert!(ui.control(ids.surface).unwrap().visible() && !ui.control(ids.routes_host).unwrap().visible());
    ui.fire(strip, "on_change", &aylis_core::EventArgs::Value(0_i64.into()));
    assert!(state.borrow().routes_view && ui.control(ids.routes_host).unwrap().visible());
    // A fixa não fecha.
    ui.invoke(strip, "close_tabs", &[aylis_core::PropValue::Int(0), aylis_core::PropValue::String("this".into())]).unwrap();
    app::refresh(ui, &state, &ids);
    assert_eq!(ui.get::<aylis_controls::TabStrip>(strip).unwrap().tabs()[0].title, "Rotas da API");
    // Projeto → Rotas da API… vai para a aba, sem janela.
    let forms = ui.open_forms().len();
    ui.fire(strip, "on_change", &aylis_core::EventArgs::Value(1_i64.into()));
    apiview::open_screen(ui, &state, &ids);
    assert!(state.borrow().routes_view);
    assert_eq!(ui.open_forms().len(), forms);
    let _ = std::fs::remove_dir_all(&dir);
}

/// O app (com janela) não vê nada da API: sem a aba das rotas, sem o item do menu e sem as
/// classes da API e do banco na paleta.
#[test]
fn an_app_project_shows_nothing_of_the_api() {
    let dir = std::env::temp_dir().join(format!("aylis_ide_app_sem_api_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let project = create_with(&dir, "Tela", &NewProjectOptions::default()).unwrap();
    let (mut ide, state) = ide(&project);
    let (ids, form) = (ide.ids, ide.form);
    let ui = &mut ide.ui;
    app::refresh(ui, &state, &ids);
    assert!(!state.borrow().routes_view && !apiview::is_api_project(&state));
    let strip = strip(ui, &ids);
    assert!(ui.get::<aylis_controls::TabStrip>(strip).unwrap().tabs().iter().all(|t| !t.pinned && t.title != "Rotas da API"));
    assert!(!menu_shown(ui, form, "Rotas da API…") && menu_shown(ui, form, "Novo form…"));
    let palette = labels(ui, ids.palette);
    assert!(palette.iter().any(|t| t == "Timer"), "{palette:?}");
    for server in ["ApiServer", "ApiRoute", "Database", "PostgresDriver"] {
        assert!(!palette.iter().any(|t| t == server), "{server} na paleta do app");
    }
    assert!(ui.control(ids.palette_tabs).unwrap().visible());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Uma rota que atende mais de um método, pela linha "Também atende" (relatado por um app).
#[test]
fn a_route_with_more_than_one_method() {
    let (dir, project) = project("rotas_metodos");
    let (mut ide, state) = ide(&project);
    let ids = ide.ids;
    let ui = &mut ide.ui;
    apiview::open(ui, &state, &ids);
    let b = button(ui, "+ Rota");
    ui.click(b);
    fill(ui, "Caminho", "/salvar");
    fill(ui, "Handler", "salvar");
    let post = all(ui, dialog(ui)).into_iter().find(|&id| ui.get::<aylis_controls::CheckBox>(id).is_some_and(|c| c.text == "POST")).expect("a caixa do POST");
    ui.click(post);
    accept(ui);
    let routes = Routes::load(&state);
    let saved: Vec<_> = routes.modules[0].routes.iter().filter(|r| r.path == "/salvar").collect();
    assert_eq!(saved.len(), 2, "uma por método: {saved:?}");
    assert_eq!(saved[0].methods, aylis_api::ApiMethods::GET | aylis_api::ApiMethods::POST);
    // Na lista, uma linha só, com os dois.
    assert!(texts(ui).iter().any(|t| t == "GET POST"), "{:?}", texts(ui));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Fechar a aba do último form (o DataModule) e voltar às rotas: a lista continua lá, e não o
/// "Nenhum form aberto" do designer (pedido de um app).
#[test]
fn the_routes_tab_survives_closing_the_last_form() {
    let (dir, project) = project("aba_fixa_sem_form");
    let (mut ide, state) = ide(&project);
    let ids = ide.ids;
    let ui = &mut ide.ui;
    app::refresh(ui, &state, &ids);
    let strip = strip(ui, &ids);
    ui.fire(strip, "on_change", &aylis_core::EventArgs::Value(1_i64.into()));
    app::refresh(ui, &state, &ids);
    ui.invoke(strip, "close_tabs", &[aylis_core::PropValue::Int(1), aylis_core::PropValue::String("this".into())]).unwrap();
    app::refresh(ui, &state, &ids);
    assert!(state.borrow().no_form, "o último form fechou");
    // A faixa já marca a das rotas (a única): clicar nela não troca de aba nem avisa.
    assert_eq!(ui.get::<aylis_controls::TabStrip>(strip).unwrap().tab_index, 0);
    assert!(state.borrow().routes_view, "nas rotas");
    assert!(ui.control(ids.routes_host).unwrap().visible() && !ui.control(ids.surface).unwrap().visible(), "a aba das rotas à vista");
    assert!(labels(ui, ids.routes_host).iter().any(|t| t == "/api/status"), "{:?}", labels(ui, ids.routes_host));
    let _ = std::fs::remove_dir_all(&dir);
}
