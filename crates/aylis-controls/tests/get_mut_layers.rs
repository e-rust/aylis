//! O controle mudado pelo `get_mut` (a `TreeView` com `set_nodes` e `set_selected_path`) com a
//! pintura guardada numa camada, dentro de um contêiner também com camada: o quadro seguinte sai
//! igual a uma pintura do zero. Relatado por um app em 18/12 (a árvore mudava por dentro e a tela
//! não); o renderizador é o Skia de verdade, com as camadas vivas entre os quadros. O caso do
//! relato também: a árvore num frame carregado de JSON, no Skia e no Direct2D (item 8).

use aylis_controls::*;
use aylis_core::*;

fn scene(expanded: bool, selected: bool) -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("menu", 300.0, 300.0));
    ui.show(form).unwrap();
    let frame = ui.add(Panel::new(300.0, 300.0), form);
    ui.control_mut(frame).unwrap().set_align(Align::Client).set_cache_layer(true);
    let tree = ui.add(TreeView::default(), frame);
    ui.control_mut(tree).unwrap().set_align(Align::Client).set_cache_layer(true);
    set(&mut ui, tree, expanded, selected);
    ui.update_layout();
    (ui, form, tree)
}

fn nodes(expanded: bool) -> Vec<TreeNode> {
    let mut cadastros = TreeNode::new("Cadastros").with_children(vec![TreeNode::new("Clientes"), TreeNode::new("Produtos")]);
    cadastros.expanded = expanded;
    vec![cadastros, TreeNode::new("Relatórios")]
}

fn set(ui: &mut Ui, tree: ComponentId, expanded: bool, selected: bool) {
    if let Some(t) = ui.get_mut::<TreeView>(tree) {
        t.set_nodes(nodes(expanded));
        t.set_selected_path(selected.then(|| vec![0, 1]));
    }
}

#[test]
fn a_control_changed_by_get_mut_repaints_its_cached_layer() {
    let renderer = aylis_skia::SkiaRenderer::new();
    let text = || Box::new(aylis_skia::SkiaRenderer::new().text_service());
    let (mut ui, form, tree) = scene(false, false);
    ui.services_mut().text = Some(text());
    // Como a janela: o que mudou sai do `take_frame` (que vence as camadas) antes da pintura.
    let frame = |ui: &mut Ui| {
        let _ = ui.take_frame(form);
        renderer.render_rgba(300, 300, 1.0, Color::WHITE, |c| ui.paint(form, c)).expect("pixels")
    };
    let closed = frame(&mut ui);
    let _ = frame(&mut ui);
    // Como o app: dentro de um evento da própria árvore (o clique no menu).
    ui.on(tree, "on_test", move |ui, tree, _| set(ui, tree, true, true));
    ui.fire(tree, "on_test", &EventArgs::None);
    ui.process_events();
    ui.update_layout();
    let changed = frame(&mut ui);
    assert_ne!(changed, closed, "a árvore mudou na tela");

    let (mut fresh, fresh_form, _) = scene(true, true);
    fresh.services_mut().text = Some(text());
    let expected = aylis_skia::SkiaRenderer::new().render_rgba(300, 300, 1.0, Color::WHITE, |c| fresh.paint(fresh_form, c)).unwrap();
    assert!(changed == expected, "o quadro depois do get_mut é igual à pintura do zero");
}

/// O frame do relato, como o app o grava: um painel com camada e a árvore com camada dentro.
const MENU_FRAME: &str = r#"{"aylis": 1, "root": {"class": "Panel", "name": "fraMenu", "width": 300, "height": 300, "cache_layer": true, "children": [
  {"class": "TreeView", "name": "tvMenu", "align": "client", "cache_layer": true}
]}}"#;

/// O form com o frame de JSON posto nele; devolve a árvore achada pelo nome.
fn json_scene(expanded: bool, selected: bool) -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("menu", 300.0, 300.0));
    ui.show(form).unwrap();
    let frame = aylis_json::load(&mut ui, MENU_FRAME, Some(form)).expect("frame");
    ui.control_mut(frame).unwrap().set_align(Align::Client);
    let tree = ui.find_in(frame, "tvMenu").expect("a árvore do frame");
    set(&mut ui, tree, expanded, selected);
    ui.update_layout();
    (ui, form, tree)
}

/// O relato num renderizador: `paint` pinta um quadro com o renderizador que vive entre os
/// quadros (as camadas guardadas nele, como na janela) e `fresh`, com um novo (a pintura do zero).
fn json_frame_case(
    what: &str,
    text: &dyn Fn() -> Box<dyn aylis_core::TextService>,
    paint: &mut dyn FnMut(&mut Ui, ComponentId) -> Vec<u8>,
    fresh: &dyn Fn(&mut Ui, ComponentId) -> Vec<u8>,
) {
    let (mut ui, form, tree) = json_scene(false, false);
    ui.services_mut().text = Some(text());
    // Como a janela: o que mudou sai do `take_frame` (que vence as camadas) antes da pintura.
    let mut frame = |ui: &mut Ui| {
        let _ = ui.take_frame(form);
        paint(ui, form)
    };
    let closed = frame(&mut ui);
    let _ = frame(&mut ui);
    // Como o app: dentro de um evento da própria árvore (o clique no menu).
    ui.on(tree, "on_test", move |ui, tree, _| set(ui, tree, true, true));
    ui.fire(tree, "on_test", &EventArgs::None);
    ui.process_events();
    ui.update_layout();
    let changed = frame(&mut ui);
    assert_ne!(changed, closed, "{what}: a árvore mudou na tela");

    let (mut again, again_form, _) = json_scene(true, true);
    again.services_mut().text = Some(text());
    let expected = fresh(&mut again, again_form);
    assert!(changed == expected, "{what}: o quadro depois do get_mut é igual à pintura do zero");
}

#[test]
fn a_tree_in_a_json_frame_changed_by_get_mut_repaints_on_skia() {
    let renderer = aylis_skia::SkiaRenderer::new();
    json_frame_case(
        "Skia",
        &|| Box::new(aylis_skia::SkiaRenderer::new().text_service()) as Box<dyn aylis_core::TextService>,
        &mut |ui, form| renderer.render_rgba(300, 300, 1.0, Color::WHITE, |c| ui.paint(form, c)).expect("pixels"),
        &|ui, form| aylis_skia::SkiaRenderer::new().render_rgba(300, 300, 1.0, Color::WHITE, |c| ui.paint(form, c)).expect("pixels"),
    );
}

/// O mesmo no Direct2D na placa (o caminho da janela). Sem placa, pula.
#[cfg(windows)]
#[test]
fn a_tree_in_a_json_frame_changed_by_get_mut_repaints_on_direct2d() {
    let renderer = aylis_d2d::D2dRenderer::new().expect("Direct2D");
    if renderer.render_rgba_on_gpu(1, 1, 1.0, Color::WHITE, |_| {}).is_none() {
        println!("sem placa: pulou");
        return;
    }
    let renderer = &renderer;
    json_frame_case(
        "Direct2D",
        &|| Box::new(renderer.text_service()) as Box<dyn aylis_core::TextService>,
        &mut |ui, form| renderer.render_rgba_on_gpu(300, 300, 1.0, Color::WHITE, |c| ui.paint(form, c)).expect("pixels"),
        &|ui, form| {
            aylis_d2d::D2dRenderer::new().expect("Direct2D").render_rgba_on_gpu(300, 300, 1.0, Color::WHITE, |c| ui.paint(form, c)).expect("pixels")
        },
    );
}
