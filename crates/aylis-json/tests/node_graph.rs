//! O NodeGraph pelo registro: os nós, os cabos e as áreas no form em JSON (as listas de
//! registros `GraphNode`, `GraphCable` e `GraphZone`), e o form gravado e lido de volta igual.

use aylis_controls::{GraphCable, GraphNode, GraphZone, NodeGraph};
use aylis_core::*;

const DOC: &str = r##"{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "FrmAudio",
    "children": [
      {
        "class": "NodeGraph",
        "name": "grafo",
        "nodes": [
          {"id": "mic", "title": "Microfone", "subtitle": "Voz", "icon": "mic", "x": 0, "y": 120.5, "source": true, "meter": true, "level": 0.8, "badges": ["exclusivo", "5.0 ms"], "zones": ["entradas"]},
          {"id": "fone", "title": "Fones", "color": "#22C55E", "x": 360, "y": 24, "width": 240, "sink": true}
        ],
        "cables": [{"id": "c1", "from": "mic", "to": "fone", "label": "0.0 dB", "dashed": true, "color": "#EF4444"}],
        "zones": [{"id": "entradas", "title": "Entradas", "x": -24, "y": 0, "width": 340, "height": 300, "color": "#3B82F6"}]
      }
    ]
  }
}"##;

fn new_ui() -> Ui {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    ui
}

/// O grafo montado pelo form: as structs com os valores do JSON (os campos que faltam, com o
/// padrão: a largura 300, as duas portas, sem medidor, a cor do tema).
#[test]
fn a_graph_is_built_from_the_form() {
    let mut ui = new_ui();
    let form = aylis_json::load(&mut ui, DOC, None).unwrap();
    let id = ui.find_in(form, "grafo").unwrap();
    let graph = ui.get::<NodeGraph>(id).unwrap();
    let mic = GraphNode::new("mic", "Microfone", 0.0, 120.5).subtitle("Voz").icon("mic").source().level(0.8).badge("exclusivo").badge("5.0 ms").zone("entradas");
    assert_eq!(graph.node("mic"), Some(&mic));
    let mut fone = GraphNode::new("fone", "Fones", 360.0, 24.0).color(Color::from_hex("#22C55E").unwrap()).sink();
    fone.width = 240.0;
    assert_eq!(graph.node("fone"), Some(&fone));
    let cable = GraphCable::new("c1", "mic", "fone").label("0.0 dB").dashed(true).color(Color::from_hex("#EF4444").unwrap());
    assert_eq!(graph.cables(), &[cable]);
    let zone = GraphZone::new("entradas", "Entradas", RectF::new(-24.0, 0.0, 340.0, 300.0)).color(Color::from_hex("#3B82F6").unwrap());
    assert_eq!(graph.zones(), &[zone]);
    // As áreas valem: o microfone solto fora da área dele volta para dentro (no ponto da grade
    // que cabe: a área vai de -24 a 316 e o nó tem 300 de largura).
    assert_eq!(graph.valid_position("mic", PointF::new(600.0, 0.0)), PointF::new(0.0, 0.0));
}

/// Gravar, ler e gravar de novo dá o mesmo texto; o que o usuário fez (arrastar o nó, apagar o
/// cabo) vai junto, porque o texto das listas é feito a partir das structs.
#[test]
fn the_saved_graph_reads_back_the_same() {
    let mut ui = new_ui();
    let form = aylis_json::load(&mut ui, DOC, None).unwrap();
    let id = ui.find_in(form, "grafo").unwrap();
    // Como o usuário: o nó andou e o cabo saiu.
    {
        let graph = ui.get_mut::<NodeGraph>(id).unwrap();
        graph.node_mut("fone").unwrap().position = PointF::new(384.0, 48.0);
    }
    let first = aylis_json::save(&ui, form).unwrap();
    let saved: serde_json::Value = serde_json::from_str(&first).unwrap();
    let node = &saved["root"]["children"][0]["nodes"][1];
    assert_eq!((node["x"].as_f64(), node["y"].as_f64()), (Some(384.0), Some(48.0)), "{first}");
    // As listas vão como JSON de verdade no form (bom para merge), não como texto.
    assert!(saved["root"]["children"][0]["cables"].is_array(), "{first}");

    let mut ui2 = new_ui();
    let form2 = aylis_json::load(&mut ui2, &first, None).unwrap();
    let second = aylis_json::save(&ui2, form2).unwrap();
    assert_eq!(first, second);
    let a = ui.get::<NodeGraph>(id).unwrap();
    let b = ui2.get::<NodeGraph>(ui2.find_in(form2, "grafo").unwrap()).unwrap();
    assert_eq!((a.nodes(), a.cables(), a.zones()), (b.nodes(), b.cables(), b.zones()));

    // Sem nós, cabos nem áreas, as listas não vão para o form (são o padrão).
    ui.get_mut::<NodeGraph>(id).unwrap().clear();
    let empty: serde_json::Value = serde_json::from_str(&aylis_json::save(&ui, form).unwrap()).unwrap();
    let node = &empty["root"]["children"][0];
    assert!(node.get("nodes").is_none() && node.get("cables").is_none() && node.get("zones").is_none(), "{node}");
}
