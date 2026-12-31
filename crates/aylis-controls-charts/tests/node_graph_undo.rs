//! O desfazer e o teclado do NodeGraph: mover, ligar e apagar voltam com o Ctrl+Z, o Esc desiste
//! do arrasto, as setas movem o nó e `+` e `-` mudam o zoom.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls_charts::{GraphCable, GraphNode, GraphSelection, GraphZone, NodeGraph};
use aylis_core::pages::RecordingCanvas;
use aylis_core::*;

type Log = Rc<RefCell<Vec<String>>>;

/// O pai: conta as teclas que o grafo não usou.
struct Probe {
    base: ControlBase,
    unhandled: usize,
}

impl Component for Probe {
    fn class_name(&self) -> &'static str {
        "Probe"
    }

    fn control(&self) -> Option<&ControlBase> {
        Some(&self.base)
    }

    fn control_mut(&mut self) -> Option<&mut ControlBase> {
        Some(&mut self.base)
    }

    fn key_down(&mut self, _: &mut EventCtx<'_>, _: &KeyEvent) {
        self.unhandled += 1;
    }
}

/// Dois nós com a vista em 1:1 e os eventos num registro.
fn graph() -> (Ui, ComponentId, Log) {
    let mut ui = Ui::new();
    let root = ui.add_root(Probe { base: ControlBase::new(800.0, 500.0), unhandled: 0 });
    let g = ui.add(NodeGraph::default(), root);
    ui.control_mut(g).unwrap().set_rect(0.0, 0.0, 800.0, 500.0);
    ui.layout();
    let graph = ui.get_mut::<NodeGraph>(g).unwrap();
    graph.add_node(GraphNode::new("mic", "Microfone", 0.0, 0.0).source());
    graph.add_node(GraphNode::new("fone", "Fone", 400.0, 0.0).sink());
    graph.connect(GraphCable::new("c1", "mic", "fone"));
    let log = Log::default();
    for event in ["on_node_moved", "on_connect", "on_cable_delete", "on_node_restore"] {
        let log = log.clone();
        ui.on(g, event, move |_, _, e| {
            if let EventArgs::Text(id) = e {
                log.borrow_mut().push(format!("{event} {id}"));
            }
        });
    }
    ui.set_focus(g);
    (ui, g, log)
}

fn at(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), button: PointerButton::Primary, click_count: 1, ..Default::default() }
}

/// A tecla no controle com o foco; `true` se ele a usou (não chegou ao pai).
fn key(ui: &mut Ui, g: ComponentId, key: Key, ctrl: bool, shift: bool) -> bool {
    let root = ui.parent(g).unwrap();
    let before = ui.get::<Probe>(root).unwrap().unhandled;
    ui.key_down(root, KeyEvent { key, modifiers: Modifiers { ctrl, shift, ..Default::default() }, ..Default::default() });
    ui.get::<Probe>(root).unwrap().unhandled == before
}

fn root(ui: &Ui, g: ComponentId) -> ComponentId {
    ui.parent(g).unwrap()
}

fn undo(ui: &mut Ui, g: ComponentId) {
    key(ui, g, Key::Char('z'), true, false);
}

fn redo(ui: &mut Ui, g: ComponentId) {
    key(ui, g, Key::Char('y'), true, false);
}

fn position(ui: &Ui, g: ComponentId, id: &str) -> (f32, f32) {
    let p = ui.get::<NodeGraph>(g).unwrap().node(id).unwrap().position;
    (p.x, p.y)
}

fn drag(ui: &mut Ui, g: ComponentId, from: (f32, f32), to: (f32, f32)) {
    ui.pointer_down(root(ui, g), at(from.0, from.1));
    ui.pointer_move(root(ui, g), at(to.0, to.1));
    ui.pointer_up(root(ui, g), at(to.0, to.1));
}

fn cables(ui: &Ui, g: ComponentId) -> Vec<String> {
    ui.get::<NodeGraph>(g).unwrap().cables().iter().map(|c| c.id.clone()).collect()
}

#[test]
fn a_dragged_node_goes_back_and_forth() {
    let (mut ui, g, log) = graph();
    drag(&mut ui, g, (50.0, 30.0), (98.0, 78.0));
    assert_eq!(position(&ui, g, "mic"), (48.0, 48.0));
    undo(&mut ui, g);
    assert_eq!(position(&ui, g, "mic"), (0.0, 0.0));
    redo(&mut ui, g);
    assert_eq!(position(&ui, g, "mic"), (48.0, 48.0));
    key(&mut ui, g, Key::Char('z'), true, false);
    key(&mut ui, g, Key::Char('Z'), true, true);
    assert_eq!(position(&ui, g, "mic"), (48.0, 48.0), "o Ctrl+Shift+Z também refaz");
    assert_eq!(log.borrow().iter().filter(|l| *l == "on_node_moved mic").count(), 5, "o app fica sabendo de cada um: {:?}", log.borrow());
}

#[test]
fn a_deleted_cable_and_a_new_one_come_back() {
    let (mut ui, g, log) = graph();
    ui.get_mut::<NodeGraph>(g).unwrap().select(GraphSelection::Cable("c1".into()));
    key(&mut ui, g, Key::Delete, false, false);
    assert!(cables(&ui, g).is_empty());
    // Liga de novo, da porta do microfone ao fone.
    drag(&mut ui, g, (300.0, 36.0), (450.0, 36.0));
    assert_eq!(cables(&ui, g), ["cabo1"]);
    undo(&mut ui, g);
    assert!(cables(&ui, g).is_empty());
    undo(&mut ui, g);
    assert_eq!(cables(&ui, g), ["c1"]);
    redo(&mut ui, g);
    redo(&mut ui, g);
    assert_eq!(cables(&ui, g), ["cabo1"]);
    assert_eq!(
        *log.borrow(),
        ["on_cable_delete c1", "on_connect cabo1", "on_cable_delete cabo1", "on_connect c1", "on_cable_delete c1", "on_connect cabo1"]
    );
}

#[test]
fn a_deleted_node_comes_back_with_its_cables() {
    let (mut ui, g, log) = graph();
    ui.get_mut::<NodeGraph>(g).unwrap().select(GraphSelection::Node("mic".into()));
    key(&mut ui, g, Key::Delete, false, false);
    assert!(ui.get::<NodeGraph>(g).unwrap().node("mic").is_none() && cables(&ui, g).is_empty());
    undo(&mut ui, g);
    let graph = ui.get::<NodeGraph>(g).unwrap();
    assert_eq!(graph.nodes()[0].id, "mic", "no lugar de antes");
    assert_eq!(cables(&ui, g), ["c1"]);
    assert_eq!(*log.borrow(), ["on_node_restore mic"]);
    // Refazer pergunta de novo, e a recusa deixa o nó e o passo.
    ui.on(g, "on_node_delete", |ui, _, _| ui.refuse("em uso"));
    redo(&mut ui, g);
    let graph = ui.get::<NodeGraph>(g).unwrap();
    assert!(graph.node("mic").is_some() && graph.can_redo());
}

/// O que o código muda não entra, a lista trocada pela propriedade zera o histórico e o passo de um
/// item que saiu é pulado.
#[test]
fn the_history_is_of_the_user() {
    let (mut ui, g, _) = graph();
    ui.get_mut::<NodeGraph>(g).unwrap().disconnect("c1");
    assert!(!ui.get::<NodeGraph>(g).unwrap().can_undo());
    drag(&mut ui, g, (450.0, 30.0), (498.0, 30.0));
    drag(&mut ui, g, (50.0, 30.0), (98.0, 78.0));
    ui.get_mut::<NodeGraph>(g).unwrap().remove_node("mic");
    assert_eq!(ui.invoke(g, "undo", &[]).unwrap(), PropValue::Bool(true));
    assert_eq!(position(&ui, g, "fone"), (400.0, 0.0), "o passo do microfone foi pulado");
    assert_eq!(ui.invoke(g, "can_undo", &[]).unwrap(), PropValue::Bool(false));
    assert_eq!(ui.invoke(g, "can_redo", &[]).unwrap(), PropValue::Bool(true));
    ui.set_prop(g, "nodes", "[]").unwrap();
    assert_eq!(ui.invoke(g, "can_redo", &[]).unwrap(), PropValue::Bool(false));
}

#[test]
fn escape_gives_up_the_drag() {
    let (mut ui, g, log) = graph();
    assert!(!key(&mut ui, g, Key::Escape, false, false), "sem arrasto o Esc é de quem está em volta");
    ui.pointer_down(root(&ui, g), at(50.0, 30.0));
    ui.pointer_move(root(&ui, g), at(98.0, 78.0));
    assert_eq!(position(&ui, g, "mic"), (48.0, 48.0));
    assert!(key(&mut ui, g, Key::Escape, false, false));
    ui.pointer_move(root(&ui, g), at(200.0, 200.0));
    ui.pointer_up(root(&ui, g), at(200.0, 200.0));
    assert_eq!(position(&ui, g, "mic"), (0.0, 0.0));
    // O cabo puxado.
    ui.get_mut::<NodeGraph>(g).unwrap().disconnect("c1");
    ui.pointer_down(root(&ui, g), at(300.0, 36.0));
    ui.pointer_move(root(&ui, g), at(450.0, 36.0));
    assert!(key(&mut ui, g, Key::Escape, false, false));
    ui.pointer_up(root(&ui, g), at(450.0, 36.0));
    assert!(cables(&ui, g).is_empty() && log.borrow().is_empty(), "{:?}", log.borrow());
    assert!(!ui.get::<NodeGraph>(g).unwrap().can_undo());
}

#[test]
fn the_arrows_move_the_selected_node() {
    let (mut ui, g, log) = graph();
    assert!(!key(&mut ui, g, Key::Right, false, false), "sem nó selecionado a seta segue");
    ui.get_mut::<NodeGraph>(g).unwrap().select(GraphSelection::Node("mic".into()));
    key(&mut ui, g, Key::Right, false, false);
    key(&mut ui, g, Key::Down, false, true);
    assert_eq!(position(&ui, g, "mic"), (24.0, 120.0));
    assert_eq!(log.borrow().len(), 2);
    undo(&mut ui, g);
    assert_eq!(position(&ui, g, "mic"), (0.0, 0.0), "as setas seguidas são um passo só");
    ui.set_prop(g, "snap", false).unwrap();
    key(&mut ui, g, Key::Right, false, false);
    key(&mut ui, g, Key::Right, false, true);
    assert_eq!(position(&ui, g, "mic"), (11.0, 0.0));
    // A área segura o nó.
    let graph = ui.get_mut::<NodeGraph>(g).unwrap();
    graph.add_zone(GraphZone::new("z", "", RectF::new(0.0, 0.0, 320.0, 200.0)));
    graph.node_mut("mic").unwrap().zones.push("z".into());
    key(&mut ui, g, Key::Right, false, true);
    key(&mut ui, g, Key::Right, false, true);
    assert_eq!(position(&ui, g, "mic"), (20.0, 0.0));
}

#[test]
fn plus_and_minus_zoom_in_the_middle() {
    let (mut ui, g, _) = graph();
    let middle = |ui: &Ui| {
        let graph = ui.get::<NodeGraph>(g).unwrap();
        let (a, z) = (graph.to_view(PointF::new(0.0, 0.0)), graph.zoom());
        ((400.0 - a.x) / z, (250.0 - a.y) / z)
    };
    let (zoom, before) = (ui.get::<NodeGraph>(g).unwrap().zoom(), middle(&ui));
    key(&mut ui, g, Key::Char('+'), false, false);
    assert!((ui.get::<NodeGraph>(g).unwrap().zoom() / zoom - 1.2).abs() < 0.001);
    let after = middle(&ui);
    assert!((before.0 - after.0).abs() < 0.01 && (before.1 - after.1).abs() < 0.01);
    key(&mut ui, g, Key::Char('-'), true, false);
    assert!((ui.get::<NodeGraph>(g).unwrap().zoom() - zoom).abs() < 0.001);
    ui.paint(g, &mut RecordingCanvas::new(None));
}
