//! As telas da IDE comparadas com imagens de referência (item 11.3: "é quase impossível
//! testar tudo visualmente"). Cada tela é desenhada sem janela (Skia na CPU) e comparada com
//! `tests/visual/<tela>-<sistema>.png`, com tolerância: conta como diferente o pixel que muda
//! mais de [`TONES`] tons, e a tela falha se mais de [`SHARE`] dos pixels mudarem.
//!
//! Sem a referência (tela nova, outro sistema), o teste grava a imagem e passa: confira a
//! imagem e faça o commit dela. Uma mudança visual de propósito: rode com
//! `AYLIS_UPDATE_VISUAL=1` para regravar, e confira as imagens no diff. Uma falha grava a
//! imagem nova em `visual/` dentro do `CARGO_TARGET_TMPDIR` (a pasta de compilação) para comparar.

#![cfg(feature = "desktop")]

use std::path::PathBuf;

use aylis_core::{ComponentId, Ui};
use aylis_ide::document::Document;
use aylis_ide::state::shared;
use aylis_ide::{actions, app, gallery};

const TONES: u8 = 48;
const SHARE: f64 = 0.005;

fn reference(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/visual").join(format!("{name}-{}.png", std::env::consts::OS))
}

/// Desenha o form `form` em RGBA, no tamanho dele.
fn render(ui: &mut Ui, form: ComponentId) -> (Vec<u8>, u32, u32) {
    let renderer = aylis_skia::SkiaRenderer::new();
    ui.services_mut().text = Some(Box::new(renderer.text_service()));
    ui.layout();
    let (w, h) = ui.control(form).map_or((1440.0, 900.0), |cb| (cb.width(), cb.height()));
    let (w, h) = (w as u32, h as u32);
    let background = ui.theme().color("background");
    let png = renderer.render_png(w, h, 1.0, background, |c| ui.paint(form, c)).expect("PNG");
    let (rgba, w, h) = aylis_skia::decode_rgba(&png).expect("PNG lido");
    (rgba, w, h)
}

/// Compara com a referência (ou grava, se não houver ou se pedirem).
fn check(name: &str, (rgba, w, h): (Vec<u8>, u32, u32)) {
    let path = reference(name);
    let png = aylis_skia::encode_png(&rgba, w, h).expect("PNG");
    if std::env::var_os("AYLIS_UPDATE_VISUAL").is_some() || !path.exists() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &png).unwrap();
        eprintln!("{name}: referência gravada em {} (confira e faça o commit)", path.display());
        return;
    }
    let (expected, ew, eh) = aylis_skia::decode_rgba(&std::fs::read(&path).unwrap()).expect("referência");
    // Na pasta de compilação (a única da máquina, `%LOCALAPPDATA%ylis	arget`), nunca no
    // `target/` do repositório.
    let failed = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("visual");
    let save = || {
        std::fs::create_dir_all(&failed).unwrap();
        std::fs::write(failed.join(format!("{name}.png")), &png).unwrap();
    };
    if (ew, eh) != (w, h) {
        save();
        panic!("{name}: tamanho {w}x{h}, a referência tem {ew}x{eh} (a nova está em {})", failed.display());
    }
    let changed = rgba.chunks_exact(4).zip(expected.chunks_exact(4)).filter(|(a, b)| a.iter().zip(b.iter()).take(3).any(|(x, y)| x.abs_diff(*y) > TONES)).count();
    let share = changed as f64 / (w * h) as f64;
    if share > SHARE {
        save();
        panic!("{name}: {:.2}% dos pixels mudaram (limite {:.1}%); a nova está em {}", share * 100.0, SHARE * 100.0, failed.join(format!("{name}.png")).display());
    }
}

#[test]
fn the_ide_screens_look_like_the_references() {
    // A IDE sem a configuração do usuário (o layout salvo dos painéis mudaria a imagem).
    let state = shared(Document::new());
    let mut ide = app::build(state.clone());
    app::refresh(&mut ide.ui, &state, &ide.ids);
    let main = ide.form;
    check("principal", render(&mut ide.ui, main));
    let form = gallery::open(&mut ide.ui, &ide.state, &ide.ids);
    check("galeria", render(&mut ide.ui, form));
}

#[test]
fn the_designer_with_a_project_looks_like_the_reference() {
    let state = shared(Document::new());
    let mut ide = app::build(state.clone());
    let project = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/Calculadora/Calculadora.aylisproj");
    actions::open_recent(&mut ide.ui, &state, &ide.ids, &project);
    app::refresh(&mut ide.ui, &state, &ide.ids);
    let main = ide.form;
    check("designer", render(&mut ide.ui, main));
}

/// Opções do projeto → iPhone (GitHub), com a Calculadora (no repositório do Aylis, ligado ao
/// GitHub, sem o workflow criado).
#[test]
fn the_iphone_github_section_looks_like_the_reference() {
    let state = shared(Document::new());
    let mut ide = app::build(state.clone());
    let project = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/Calculadora/Calculadora.aylisproj");
    actions::open_recent(&mut ide.ui, &state, &ide.ids, &project);
    app::refresh(&mut ide.ui, &state, &ide.ids);
    let index = aylis_ide::projectsettings::section_titles().iter().position(|t| *t == "iPhone (GitHub)").expect("a seção");
    let before = ide.ui.roots().len();
    aylis_ide::projectsettings::open_at(&mut ide.ui, &state, &ide.ids, index);
    assert_eq!(ide.ui.roots().len(), before + 1, "as Opções do projeto abriram");
    let dialog = *ide.ui.roots().last().unwrap();
    check("opcoes-iphone", render(&mut ide.ui, dialog));
    // Assinado: os segredos no lugar do Sideloadly (o único combo da seção).
    let mut stack = vec![dialog];
    let mut combo = None;
    while let Some(id) = stack.pop() {
        if ide.ui.class_name(id) == Some("ComboBox") {
            combo = Some(id);
        }
        stack.extend(ide.ui.children(id).iter().copied());
    }
    let combo = combo.expect("o combo da assinatura");
    let _ = ide.ui.set_prop(combo, "item_index", 1i64);
    ide.ui.fire(combo, "on_change", &aylis_core::EventArgs::None);
    check("opcoes-iphone-assinado", render(&mut ide.ui, dialog));
}

/// Os forms principais dos exemplos (só o layout, com as classes que a IDE registra): o que um
/// controle mudar de aparência aparece aqui.
#[test]
fn the_example_forms_look_like_the_references() {
    let examples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    for app in ["Calculadora", "Paint", "IBGE", "Player"] {
        // Todas as classes (os dados, a mídia...), como no aplicativo.
        let mut ui = Ui::new();
        aylis_remote::register_all(&mut ui);
        let project = aylis_project::Project::open(examples.join(app).join(format!("{app}.aylisproj"))).unwrap();
        let entry = project.forms.iter().find(|f| f.name == project.main_form).unwrap();
        let text = std::fs::read_to_string(project.dir().join(&entry.file)).unwrap();
        let form = aylis_json::load(&mut ui, &text, None).unwrap_or_else(|e| panic!("{app}: {e}"));
        check(&format!("exemplo-{}", app.to_lowercase()), render(&mut ui, form));
    }
}

/// O visualizador de uma gravação de uso (`aylis-ide --recording`), com uma gravação de exemplo
/// (sem dados de ninguém).
#[test]
fn the_recording_viewer_looks_like_the_reference() {
    let state = shared(Document::new());
    let mut ide = app::build(state.clone());
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/visual/exemplo.aylisrec");
    let viewer = aylis_ide::recordings::show(&mut ide.ui, &file).expect("gravação de exemplo");
    check("gravacao", render(&mut ide.ui, viewer));
}

/// A tela Rotas da API, com dois módulos, um aviso e uma rota desligada.
#[test]
fn the_api_routes_look_like_the_reference() {
    use aylis_project::new_project::{API_TEMPLATE, NewProjectOptions, create_with};
    let dir = std::env::temp_dir().join(format!("aylis_visual_rotas_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let options = NewProjectOptions { kind: aylis_project::ProjectKind::Console, template: API_TEMPLATE.into(), ..Default::default() };
    let mut project = create_with(&dir, "Loja", aylis_project::Language::Rust, &options).unwrap();
    let entry = project.add_data_module("dmClientes").unwrap();
    let route = |name: &str, method: &str, path: &str, handler: &str, permission: &str| {
        serde_json::json!({ "class": "ApiRoute", "name": name, "methods": [method], "path": path, "handler": handler, "permission": permission })
    };
    let mut live = route("rotAvisos", "get", "/avisos", "acompanhar", "clientes.ler");
    live["kind"] = "events".into();
    let mut off = route("rotFoto", "patch", "/{id}/foto", "alterar_foto", "clientes.gravar");
    off["enabled"] = false.into();
    let layout = serde_json::json!({ "aylis": 1, "root": { "class": "DataModule", "name": "dmClientes", "children": [
        { "class": "ApiModule", "name": "modClientes", "title": "Clientes", "path": "/clientes", "children": [
            route("rotListar", "get", "", "listar", "clientes.ler"),
            route("rotObter", "get", "/{id}", "obter", "clientes.ler"),
            route("rotCriar", "post", "", "criar", "clientes.gravar"),
            route("rotAlterar", "put", "/{id}", "", "clientes.gravar"),
            off,
            route("rotExcluir", "delete", "/{id}", "excluir", ""),
            live] },
        { "class": "ApiFiles", "name": "siteApp", "source": "project", "folder": "assets/site" }] } });
    std::fs::write(project.file(&entry.file), layout.to_string()).unwrap();
    project.save().unwrap();
    let state = shared(Document::new());
    let mut ide = app::build(state.clone());
    actions::open_project(&mut ide.ui, &state, &ide.ids, &project.path);
    // A IDE com o projeto de API: a aba fixa das rotas e a paleta só com os não visuais.
    app::refresh(&mut ide.ui, &state, &ide.ids);
    let main = ide.form;
    let tab = render(&mut ide.ui, main);
    aylis_ide::apiview::open(&mut ide.ui, &state, &ide.ids);
    let form = *ide.ui.open_forms().last().unwrap();
    let image = render(&mut ide.ui, form);
    // O diálogo de cada botão, por cima da tela.
    let mut dialog = |caption: &str| {
        let ui = &mut ide.ui;
        let mut ids = vec![form];
        let mut i = 0;
        while i < ids.len() {
            ids.extend(ui.children(ids[i]).iter().copied());
            i += 1;
        }
        // "+ Rota" e "+ Site" são itens do menu do "+ Novo".
        let item = caption.strip_prefix("+ ");
        let button = ids
            .into_iter()
            .find(|&id| match item {
                Some(item) => ui.get::<aylis_controls::MenuItem>(id).is_some_and(|m| m.text == item),
                None => ui.get::<aylis_controls::Button>(id).is_some_and(|b| b.text == caption),
            })
            .unwrap();
        ui.click(button);
        let dialog = *ui.open_forms().last().unwrap();
        let image = render(ui, dialog);
        ui.set_modal_result(dialog, aylis_core::ModalResult::Cancel);
        image
    };
    let (docs, stats, new_route, new_site, cors) = (dialog("Documentação…"), dialog("Estatísticas…"), dialog("+ Rota"), dialog("+ Site"), dialog("CORS…"));
    let _ = std::fs::remove_dir_all(&dir);
    check("rotas-api", image);
    check("rotas-api-aba", tab);
    check("rotas-api-documentacao", docs);
    check("rotas-api-estatisticas", stats);
    check("rotas-api-rota", new_route);
    check("rotas-api-site", new_site);
    check("rotas-api-cors", cors);
}

/// Projeto → APIs usadas…: as rotas de uma API e o exemplo de uso.
#[test]
fn the_used_apis_look_like_the_reference() {
    use aylis_project::new_project::{API_TEMPLATE, NewProjectOptions, create_with};
    let dir = std::env::temp_dir().join(format!("aylis_visual_apis_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let options = NewProjectOptions { kind: aylis_project::ProjectKind::Console, template: API_TEMPLATE.into(), ..Default::default() };
    let api = create_with(&dir.join("api"), "Loja", aylis_project::Language::Rust, &options).unwrap();
    let project = create_with(&dir.join("app"), "Balcao", aylis_project::Language::Rust, &NewProjectOptions::default()).unwrap();
    let state = shared(Document::new());
    let mut ide = app::build(state.clone());
    actions::open_project(&mut ide.ui, &state, &ide.ids, &project.path);
    aylis_ide::clientview::add(&state, &api.path).unwrap();
    aylis_ide::clientview::open(&mut ide.ui, &state, &ide.ids);
    let form = *ide.ui.open_forms().last().unwrap();
    let image = render(&mut ide.ui, form);
    let _ = std::fs::remove_dir_all(&dir);
    check("apis-usadas", image);
}
