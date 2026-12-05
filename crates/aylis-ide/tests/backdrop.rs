//! O fundo do designer atrás de um form transparente (o xadrez, o branco ou o preto das Opções),
//! e os ícones do projeto depois de desfazer e de recarregar.

#![cfg(feature = "desktop")]

use aylis_ide::document::Document;
use aylis_ide::state::shared;
use aylis_ide::surface::Backdrop;
use aylis_ide::{actions, app, assetdialogs};
use serde_json::json;

/// As cores que aparecem dentro do form (longe da borda e das alças), com o fundo `backdrop`.
fn colors_inside(fill: &str, backdrop: Backdrop) -> std::collections::BTreeSet<[u8; 3]> {
    let layout = json!({ "aylis": 1, "root": { "class": "Form", "name": "fraTeste", "width": 300, "height": 200, "fill": fill } });
    let state = shared(Document::new());
    let mut ide = app::build(state.clone());
    // Com um projeto: sem ele, a tela inicial cobre o designer.
    let project = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/Calculadora/Calculadora.aylisproj");
    actions::open_recent(&mut ide.ui, &state, &ide.ids, &project);
    state.borrow_mut().doc.replace_json(&layout.to_string()).unwrap();
    state.borrow_mut().doc.select(None);
    state.borrow_mut().backdrop = backdrop;
    app::refresh(&mut ide.ui, &state, &ide.ids);
    let renderer = aylis_skia::SkiaRenderer::new();
    ide.ui.services_mut().text = Some(Box::new(renderer.text_service()));
    ide.ui.layout();
    let form = ide.form;
    let size = ide.ui.control(form).map(|cb| (cb.width() as u32, cb.height() as u32)).unwrap();
    let png = renderer.render_png(size.0, size.1, 1.0, ide.ui.theme().color("background"), |c| ide.ui.paint(form, c)).unwrap();
    let (rgba, width, _) = aylis_skia::decode_rgba(&png).unwrap();
    let origin = ide.ui.absolute_rect(ide.ids.surface).unwrap().origin() + ide.ui.get::<aylis_ide::surface::DesignSurface>(ide.ids.surface).unwrap().origin();
    let mut colors = std::collections::BTreeSet::new();
    for y in 40..100 {
        for x in 40..100 {
            let i = (((origin.y as u32 + y) * width + origin.x as u32 + x) * 4) as usize;
            colors.insert([rgba[i], rgba[i + 1], rgba[i + 2]]);
        }
    }
    colors
}

#[test]
fn a_transparent_form_shows_the_chosen_backdrop() {
    let (white, gray, black) = ([255; 3], [0xDD; 3], [0; 3]);
    // Só as duas cores: os quadradinhos caem no pixel, sem borda borrada.
    assert_eq!(colors_inside("transparent", Backdrop::Checker), [white, gray].into());
    assert_eq!(colors_inside("transparent", Backdrop::White), [white].into());
    assert_eq!(colors_inside("transparent", Backdrop::Black), [black].into());
    // O form opaco cobre o fundo.
    assert_eq!(colors_inside("#102030", Backdrop::Checker), [[0x10, 0x20, 0x30]].into());
}

#[test]
fn the_backdrop_has_a_name_in_the_configuration() {
    assert_eq!(Backdrop::default(), Backdrop::Checker);
    for b in Backdrop::ALL {
        assert_eq!(Backdrop::from_name(b.name()), Some(b));
    }
    assert_eq!(Backdrop::from_name("outro"), None);
}

/// O `Ui` do form é refeito ao desfazer e ao recarregar do disco: os botões ficavam sem ícone.
#[test]
fn the_pack_icons_survive_undo_and_reload() {
    let layout = |icon: &str| json!({ "aylis": 1, "root": { "class": "Form", "name": "fraTeste", "children": [{ "class": "Button", "name": "btnSalvar", "icon": icon }] } }).to_string();
    let first = layout("fluent:checkmark");
    let mut doc = Document::from_json(&first).unwrap();
    assetdialogs::register_icons_in(&mut doc.ui, &first);
    doc.ui.set_font_names(vec![("Titulo".into(), "Inter".into())]);
    assert!(doc.ui.icon("fluent:checkmark").is_some());
    let button = doc.ui.find_in(doc.root, "btnSalvar").unwrap();
    doc.set_prop(button, "text", &json!("Salvar")).unwrap();
    assert!(doc.undo());
    assert!(doc.ui.icon("fluent:checkmark").is_some(), "o ícone sumiu ao desfazer");
    assert_eq!(doc.ui.font_names().len(), 1, "o nome da fonte sumiu ao desfazer");
    // O layout novo cita outro ícone.
    doc.replace_json(&layout("fluent:delete")).unwrap();
    assert!(doc.ui.icon("fluent:delete").is_some(), "o ícone novo não veio com o layout");
}
