//! O NodeGraph pelo registro, como o protocolo, a API C e as outras linguagens o usam: as
//! propriedades `nodes`, `cables` e `zones` (listas de registros em JSON) e os métodos do
//! `invoke` (`add_node`, `connect`, `set_level`...).

use aylis_controls_charts::{GRAPH_NODE, GraphCable, GraphNode, NodeGraph};
use aylis_core::*;
use serde_json::json;

/// Um canvas que não desenha (a pintura só posiciona as portas).
struct NullCanvas;

impl Canvas for NullCanvas {
    fn save(&mut self) {}
    fn restore(&mut self) {}
    fn translate(&mut self, _: f32, _: f32) {}
    fn scale(&mut self, _: f32, _: f32) {}
    fn rotate(&mut self, _: f32) {}
    fn clip_rect(&mut self, _: RectF) {}
    fn save_layer(&mut self, _: f32) {}
    fn fill_rect(&mut self, _: RectF, _: f32, _: &Brush) {}
    fn stroke_rect(&mut self, _: RectF, _: f32, _: &Stroke) {}
    fn fill_ellipse(&mut self, _: RectF, _: &Brush) {}
    fn stroke_ellipse(&mut self, _: RectF, _: &Stroke) {}
    fn draw_line(&mut self, _: PointF, _: PointF, _: &Stroke) {}
    fn draw_text(&mut self, _: &str, _: RectF, _: &TextStyle) {}
    fn measure_text(&mut self, text: &str, style: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * style.font.size * 0.55, style.font.size * 1.3)
    }
}

fn graph() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    let g = ui.add_root(NodeGraph::default());
    ui.control_mut(g).unwrap().set_rect(0.0, 0.0, 800.0, 500.0);
    ui.layout();
    (ui, g)
}

fn text(v: PropValue) -> String {
    match v {
        PropValue::String(s) => s,
        other => panic!("esperava texto: {other:?}"),
    }
}

/// As listas são propriedades com o registro no catálogo (não texto solto).
#[test]
fn the_lists_are_typed_record_properties() {
    let (ui, g) = graph();
    for (name, record) in [("nodes", "GraphNode"), ("cables", "GraphCable"), ("zones", "GraphZone")] {
        let info = ui.prop_info(g, name).unwrap_or_else(|| panic!("falta a propriedade {name}"));
        assert!(matches!(info.kind, PropKind::RecordList(r) if r.name == record), "{name}: {:?}", info.kind);
        assert!(!info.runtime, "{name} é gravada no form");
    }
    assert!(ui.component(g).unwrap().methods().iter().any(|m| m.name == "add_node" && m.args == [PropKind::Record(&GRAPH_NODE)]));
}

/// Montado pelas propriedades (o que o form e o `set_prop` do protocolo fazem) e lido de volta.
#[test]
fn a_graph_is_built_by_the_properties() {
    let (mut ui, g) = graph();
    let nodes = json!([
        {"id": "mic", "title": "Microfone", "x": 0, "y": 0, "source": true, "meter": true, "level": 0.5},
        {"id": "fone", "title": "Fones", "x": 480, "y": 0.25, "sink": true, "badges": ["padrão"]}
    ]);
    ui.set_prop(g, "nodes", nodes.to_string()).unwrap();
    ui.set_prop(g, "cables", json!([{"id": "c1", "from": "mic", "to": "fone", "dashed": true}]).to_string()).unwrap();
    let graph = ui.get::<NodeGraph>(g).unwrap();
    assert_eq!(graph.nodes().len(), 2);
    assert_eq!(graph.node("mic").unwrap().level, Some(0.5));
    assert!(!graph.node("mic").unwrap().has_input && graph.node("mic").unwrap().has_output);
    assert_eq!(graph.node("fone").unwrap().position, PointF::new(480.0, 0.25));
    assert_eq!(graph.cables(), &[GraphCable::new("c1", "mic", "fone").dashed(true)]);
    // O texto lido de volta tem os mesmos registros, só com o que não é o padrão.
    let back: serde_json::Value = serde_json::from_str(&text(ui.get_prop(g, "nodes").unwrap())).unwrap();
    assert_eq!(back, nodes);
    // JSON inválido: nenhum item, sem pânico.
    ui.set_prop(g, "zones", "não é JSON").unwrap();
    assert!(ui.get::<NodeGraph>(g).unwrap().zones().is_empty());
}

/// Montado pelo `invoke`, um item de cada vez, e as propriedades seguem.
#[test]
fn a_graph_is_built_by_invoke() {
    let (mut ui, g) = graph();
    let s = |v: serde_json::Value| PropValue::String(v.to_string());
    ui.invoke(g, "add_node", &[s(json!({"id": "mic", "title": "Microfone", "x": 0, "y": 0, "source": true}))]).unwrap();
    ui.invoke(g, "add_node", &[s(json!({"id": "fone", "title": "Fones", "x": 480, "y": 0, "sink": true, "meter": true}))]).unwrap();
    ui.invoke(g, "add_zone", &[s(json!({"id": "saidas", "title": "Saídas", "x": 456, "y": -24, "width": 360, "height": 200}))]).unwrap();
    assert_eq!(ui.invoke(g, "can_connect", &[PropValue::from("mic"), PropValue::from("fone")]).unwrap(), PropValue::Bool(true));
    assert_eq!(ui.invoke(g, "can_connect", &[PropValue::from("fone"), PropValue::from("mic")]).unwrap(), PropValue::Bool(false), "o fone não tem saída");
    ui.invoke(g, "connect", &[s(json!({"id": "c1", "from": "mic", "to": "fone", "label": "0.0 dB"}))]).unwrap();
    ui.invoke(g, "set_level", &[PropValue::from("fone"), PropValue::Float(1.5)]).unwrap();
    ui.invoke(g, "move_node", &[PropValue::from("mic"), PropValue::Float(24.0), PropValue::Float(48.0)]).unwrap();
    {
        let graph = ui.get::<NodeGraph>(g).unwrap();
        assert_eq!(graph.node("fone").unwrap().level, Some(1.0), "o nível vai de 0 a 1");
        assert_eq!(graph.node("mic").unwrap().position, PointF::new(24.0, 48.0));
        assert_eq!(graph.cable("c1").unwrap().label, "0.0 dB");
        assert_eq!(graph.zone("saidas").unwrap().rect, RectF::new(456.0, -24.0, 360.0, 200.0));
    }
    // Um item lido pelo método: o registro em JSON; o que não existe, vazio.
    let node: serde_json::Value = serde_json::from_str(&text(ui.invoke(g, "node", &[PropValue::from("mic")]).unwrap())).unwrap();
    assert_eq!(node, json!({"id": "mic", "title": "Microfone", "x": 24, "y": 48, "source": true}));
    assert_eq!(ui.invoke(g, "cable", &[PropValue::from("nenhum")]).unwrap(), PropValue::String(String::new()));
    // As propriedades seguem o que os métodos fizeram.
    let cables: serde_json::Value = serde_json::from_str(&text(ui.get_prop(g, "cables").unwrap())).unwrap();
    assert_eq!(cables, json!([{"id": "c1", "from": "mic", "to": "fone", "label": "0.0 dB"}]));
    // Tirar o nó tira os cabos dele.
    ui.invoke(g, "remove_node", &[PropValue::from("fone")]).unwrap();
    assert_eq!(text(ui.get_prop(g, "cables").unwrap()), "");
    // Registro que não é objeto e método que não existe: erro, sem pânico.
    assert!(ui.invoke(g, "add_node", &[PropValue::from("[1, 2]")]).is_err());
    assert!(ui.invoke(g, "voar", &[]).is_err());
    ui.invoke(g, "clear", &[]).unwrap();
    assert!(ui.get::<NodeGraph>(g).unwrap().nodes().is_empty() && ui.get::<NodeGraph>(g).unwrap().zones().is_empty());
}

/// O cabo criado pelo mouse não repete o id de um cabo que veio do form.
#[test]
fn a_new_cable_does_not_reuse_a_loaded_id() {
    let (mut ui, g) = graph();
    {
        let graph = ui.get_mut::<NodeGraph>(g).unwrap();
        graph.add_node(GraphNode::new("a", "A", 0.0, 0.0));
        graph.add_node(GraphNode::new("b", "B", 480.0, 0.0));
        graph.add_node(GraphNode::new("c", "C", 480.0, 240.0));
    }
    ui.set_prop(g, "cables", json!([{"id": "cabo1", "from": "a", "to": "b"}]).to_string()).unwrap();
    ui.layout();
    let mut canvas = NullCanvas;
    ui.paint(g, &mut canvas);
    // Da porta de saída de "a" (à direita, no meio) até o nó "c".
    let (from, to) = {
        let graph = ui.get::<NodeGraph>(g).unwrap();
        let a = graph.node("a").unwrap();
        let c = graph.node("c").unwrap();
        (graph.to_view(PointF::new(a.position.x + a.width, a.position.y + 36.0)), graph.to_view(PointF::new(c.position.x + 20.0, c.position.y + 20.0)))
    };
    let at = |p: PointF| PointerEvent { position: p, ..Default::default() };
    ui.pointer_down(g, at(from));
    ui.pointer_move(g, at(to));
    ui.pointer_up(g, at(to));
    let graph = ui.get::<NodeGraph>(g).unwrap();
    let ids: Vec<&str> = graph.cables().iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["cabo1", "cabo2"]);
    assert_eq!(graph.cable("cabo2").map(|c| (c.from.as_str(), c.to.as_str())), Some(("a", "c")));
}
