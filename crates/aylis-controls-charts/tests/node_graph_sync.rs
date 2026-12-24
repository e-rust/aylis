//! O `sync` do NodeGraph: a lista nova inteira sem perder a posição, o arrasto, o nível e a vista.

use aylis_controls_charts::{GraphCable, GraphNode, GraphSelection, NodeGraph};
use aylis_core::*;

fn graph() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    let g = ui.add_root(NodeGraph::default());
    ui.control_mut(g).unwrap().set_rect(0.0, 0.0, 1000.0, 600.0);
    ui.layout();
    get(&mut ui, g).sync(vec![GraphNode::new("mic", "Microfone", 0.0, 0.0).source(), GraphNode::new("fone", "Fone", 480.0, 0.0).sink()], vec![GraphCable::new("c1", "mic", "fone")]);
    (ui, g)
}

fn get(ui: &mut Ui, g: ComponentId) -> &mut NodeGraph {
    ui.get_mut::<NodeGraph>(g).unwrap()
}

fn ids(g: &NodeGraph) -> Vec<&str> {
    g.nodes().iter().map(|n| n.id.as_str()).collect()
}

/// O ponto do mundo (dos nós) na tela.
fn at(ui: &mut Ui, g: ComponentId, x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: get(ui, g).to_view(PointF::new(x, y)), ..Default::default() }
}

#[test]
fn what_stays_keeps_its_place_and_level_and_takes_the_new_look() {
    let (mut ui, g) = graph();
    let graph = get(&mut ui, g);
    graph.node_mut("mic").unwrap().position = PointF::new(72.0, 96.0);
    graph.set_level("mic", 0.7);
    graph.select(GraphSelection::Node("mic".into()));
    graph.sync(
        vec![GraphNode::new("mesa", "Mesa", 240.0, 240.0), GraphNode::new("mic", "Microfone USB", 0.0, 0.0).source(), GraphNode::new("fone", "Fone", 0.0, 0.0).sink().level(0.3)],
        vec![GraphCable::new("c2", "mic", "mesa").label("0 dB")],
    );
    let mic = graph.node("mic").unwrap();
    assert_eq!((mic.position, mic.level, mic.title.as_str()), (PointF::new(72.0, 96.0), Some(0.7), "Microfone USB"));
    assert_eq!(graph.node("fone").unwrap().level, Some(0.3), "o nível que veio vale");
    assert_eq!(graph.node("mesa").unwrap().position, PointF::new(240.0, 240.0));
    assert_eq!(ids(graph), ["mic", "fone", "mesa"], "a ordem de agora, e os novos por cima");
    assert_eq!(graph.cables().iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["c2"]);
    assert_eq!(*graph.selection(), GraphSelection::Node("mic".into()));
    // Saiu da lista: sai com a seleção.
    graph.sync(vec![GraphNode::new("fone", "Fone", 0.0, 0.0)], Vec::new());
    assert_eq!((ids(graph), graph.cables().len(), graph.selection()), (vec!["fone"], 0, &GraphSelection::None));
    // Id repetido: um nó só, com o último.
    graph.sync(vec![GraphNode::new("a", "um", 0.0, 0.0), GraphNode::new("a", "dois", 0.0, 0.0)], Vec::new());
    assert_eq!((graph.nodes().len(), graph.node("a").unwrap().title.as_str()), (1, "dois"));
}

#[test]
fn the_drag_goes_on_through_a_sync_and_the_view_stays() {
    let (mut ui, g) = graph();
    let zoom = WheelEvent { position: PointF::new(500.0, 300.0), delta: PointF::new(0.0, 40.0), ..Default::default() };
    ui.wheel(g, zoom);
    let view = (get(&mut ui, g).zoom(), get(&mut ui, g).to_view(PointF::ZERO));
    let news = || vec![GraphNode::new("mic", "Microfone", 0.0, 0.0), GraphNode::new("fone", "Fone", 480.0, 0.0), GraphNode::new("novo", "Novo", 0.0, 480.0)];
    let e = at(&mut ui, g, 100.0, 30.0);
    ui.pointer_down(g, e);
    for step in 1..=4 {
        let e = at(&mut ui, g, 100.0 + 24.0 * step as f32, 30.0 + 24.0 * step as f32);
        ui.pointer_move(g, e);
        // O sistema informa os aparelhos no meio do arrasto.
        get(&mut ui, g).sync(news(), vec![GraphCable::new("c1", "mic", "fone")]);
        assert_eq!(get(&mut ui, g).node("mic").unwrap().position, PointF::new(24.0 * step as f32, 24.0 * step as f32));
    }
    let moved = std::rc::Rc::new(std::cell::Cell::new(false));
    let m = moved.clone();
    ui.on(g, "on_node_moved", move |_, _, args| {
        assert_eq!(*args, EventArgs::Text("mic".into()));
        m.set(true);
    });
    let e = at(&mut ui, g, 196.0, 126.0);
    ui.pointer_up(g, e);
    assert!(moved.get());
    assert_eq!((get(&mut ui, g).zoom(), get(&mut ui, g).to_view(PointF::ZERO)), view);

    // O nó arrastado sumiu da lista: o arrasto termina, sem evento e sem pânico.
    moved.set(false);
    let e = at(&mut ui, g, 200.0, 130.0);
    ui.pointer_down(g, e);
    get(&mut ui, g).sync(vec![GraphNode::new("fone", "Fone", 0.0, 0.0)], Vec::new());
    let e = at(&mut ui, g, 300.0, 230.0);
    ui.pointer_move(g, e);
    ui.pointer_up(g, e);
    assert!(!moved.get());
    assert_eq!(get(&mut ui, g).node("fone").unwrap().position, PointF::new(480.0, 0.0));
}

#[test]
fn by_name_a_bad_json_is_refused_and_changes_nothing() {
    let (mut ui, g) = graph();
    get(&mut ui, g).node_mut("mic").unwrap().position = PointF::new(48.0, 48.0);
    let nodes = r#"[{"id":"mic","title":"Mic","source":true},{"id":"novo","title":"Novo","x":24,"y":24}]"#;
    ui.invoke(g, "sync", &[nodes.into(), "".into()]).unwrap();
    assert_eq!(ids(get(&mut ui, g)), ["mic", "novo"]);
    assert_eq!(get(&mut ui, g).node("mic").unwrap().position, PointF::new(48.0, 48.0));
    assert!(ui.invoke(g, "sync", &["[{".into(), "".into()]).is_err());
    assert!(ui.invoke(g, "sync", &[nodes.into(), "oi".into()]).is_err());
    assert_eq!(ids(get(&mut ui, g)), ["mic", "novo"]);
}

/// Mil nós a cada aviso do sistema: a conta é uma passada na lista, não uma busca por nó.
#[test]
fn a_big_sync_is_one_pass() {
    let (mut ui, g) = graph();
    let nodes: Vec<_> = (0..20_000).map(|i| GraphNode::new(format!("n{i}"), "x", 0.0, 0.0)).collect();
    let start = std::time::Instant::now();
    for _ in 0..3 {
        get(&mut ui, g).sync(nodes.clone(), Vec::new());
    }
    assert_eq!(get(&mut ui, g).nodes().len(), 20_000);
    assert!(start.elapsed().as_secs_f32() < 3.0, "{:?}", start.elapsed());
}
