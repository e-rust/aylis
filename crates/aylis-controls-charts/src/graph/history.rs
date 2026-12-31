//! O desfazer e o refazer do [`NodeGraph`]: o que o usuário fez com o mouse e o teclado (mover um
//! nó, ligar e apagar cabos, apagar um nó). Cada passo guarda só o item dele, pelo id: a lista
//! que o app troca no meio (o `sync`) não invalida o histórico, e o passo de um item que não
//! existe mais é pulado.

use super::*;

/// Quantos passos ficam guardados.
const LIMIT: usize = 100;

/// O que fazer para voltar (ou avançar) um passo.
#[derive(Clone, Debug)]
enum Step {
    /// Pôr o nó em `at`. `keys`: veio das setas (as seguidas no mesmo nó são um passo só).
    Move { id: String, at: PointF, keys: bool },
    RemoveCable(String),
    AddCable { cable: GraphCable, index: usize },
    RemoveNode(String),
    /// O nó de volta, com os cabos que saíram com ele (na ordem em que estavam).
    AddNode { node: GraphNode, index: usize, cables: Vec<(usize, GraphCable)> },
}

/// Como terminou um passo.
enum Outcome {
    /// Feito; o passo contrário.
    Done(Step),
    /// O item não existe mais (ou já voltou): vale o passo seguinte.
    Gone,
    /// O app recusou apagar o nó de novo.
    Refused,
    /// O app responde depois.
    Deferred,
}

/// Os passos para desfazer e para refazer (o último é o primeiro a sair).
#[derive(Default)]
pub(super) struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
}

impl History {
    fn push(&mut self, step: Step) {
        if self.undo.len() >= LIMIT {
            self.undo.remove(0);
        }
        self.undo.push(step);
    }

    fn record(&mut self, step: Step) {
        self.redo.clear();
        self.push(step);
    }

    /// O nó saiu de `from`.
    pub(super) fn moved(&mut self, id: &str, from: PointF, keys: bool) {
        if keys && matches!(self.undo.last(), Some(Step::Move { id: last, keys: true, .. }) if last == id) {
            self.redo.clear();
            return;
        }
        self.record(Step::Move { id: id.to_string(), at: from, keys });
    }

    pub(super) fn connected(&mut self, id: &str) {
        self.record(Step::RemoveCable(id.to_string()));
    }

    pub(super) fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

impl NodeGraph {
    /// Há o que desfazer?
    pub fn can_undo(&self) -> bool {
        !self.history.undo.is_empty()
    }

    /// Há o que refazer?
    pub fn can_redo(&self) -> bool {
        !self.history.redo.is_empty()
    }

    /// Esquece o que dava para desfazer e refazer (depois de carregar outro grafo com o `sync`).
    pub fn clear_undo(&mut self) {
        self.history.clear();
    }

    /// Desfaz a última mudança do usuário (o Ctrl+Z) e avisa o app: `on_node_moved`,
    /// `on_connect`, `on_cable_delete` ou, no nó apagado que volta com os cabos dele,
    /// `on_node_restore`. `false` se não havia nada.
    pub fn undo(&mut self, ctx: &mut EventCtx<'_>) -> bool {
        self.travel(ctx, true)
    }

    /// Refaz o que foi desfeito (o Ctrl+Y e o Ctrl+Shift+Z). Apagar um nó de novo pergunta de
    /// novo, no `on_node_delete`.
    pub fn redo(&mut self, ctx: &mut EventCtx<'_>) -> bool {
        self.travel(ctx, false)
    }

    fn travel(&mut self, ctx: &mut EventCtx<'_>, back: bool) -> bool {
        // No meio de um arrasto a posição ainda não é de ninguém.
        if self.drag != Drag::None {
            return false;
        }
        while let Some(step) = if back { self.history.undo.pop() } else { self.history.redo.pop() } {
            match self.perform(ctx, step.clone()) {
                Outcome::Done(inverse) => {
                    if back {
                        self.history.redo.push(inverse);
                    } else {
                        self.history.push(inverse);
                    }
                    ctx.repaint();
                    return true;
                }
                Outcome::Gone => {}
                Outcome::Refused => {
                    if back {
                        self.history.undo.push(step);
                    } else {
                        self.history.redo.push(step);
                    }
                    return false;
                }
                Outcome::Deferred => return false,
            }
        }
        false
    }

    fn perform(&mut self, ctx: &mut EventCtx<'_>, step: Step) -> Outcome {
        match step {
            Step::Move { id, at, .. } => {
                let Some(from) = self.node(&id).map(|n| n.position).filter(|p| *p != at) else { return Outcome::Gone };
                if let Some(n) = self.node_mut(&id) {
                    n.position = at;
                }
                self.glide(&id, from, at);
                self.selection = GraphSelection::Node(id.clone());
                ctx.fire("on_node_moved", EventArgs::Text(id.clone()));
                Outcome::Done(Step::Move { id, at: from, keys: false })
            }
            Step::RemoveCable(id) => {
                let Some(inverse) = self.take_cable(&id) else { return Outcome::Gone };
                ctx.fire("on_cable_delete", EventArgs::Text(id));
                Outcome::Done(inverse)
            }
            Step::AddCable { cable, index } => {
                if self.cable(&cable.id).is_some() || !self.can_connect(&cable.from, &cable.to) {
                    return Outcome::Gone;
                }
                let id = cable.id.clone();
                let index = index.min(self.cables.len());
                self.cables.insert(index, cable);
                self.selection = GraphSelection::Cable(id.clone());
                ctx.fire("on_connect", EventArgs::Text(id.clone()));
                Outcome::Done(Step::RemoveCable(id))
            }
            Step::AddNode { node, index, cables } => {
                if self.node(&node.id).is_some() {
                    return Outcome::Gone;
                }
                let id = node.id.clone();
                let index = index.min(self.nodes.len());
                self.nodes.insert(index, node);
                for (i, c) in cables {
                    if self.cable(&c.id).is_none() {
                        let i = i.min(self.cables.len());
                        self.cables.insert(i, c);
                    }
                }
                self.selection = GraphSelection::Node(id.clone());
                ctx.fire("on_node_restore", EventArgs::Text(id.clone()));
                Outcome::Done(Step::RemoveNode(id))
            }
            Step::RemoveNode(id) => {
                if self.node(&id).is_none() {
                    return Outcome::Gone;
                }
                self.ask_delete(ctx, &id, true)
            }
        }
    }

    /// Tira o cabo e devolve o passo que o traz de volta.
    fn take_cable(&mut self, id: &str) -> Option<Step> {
        let index = self.cables.iter().position(|c| c.id == id)?;
        let cable = self.cables[index].clone();
        self.disconnect(id);
        Some(Step::AddCable { cable, index })
    }

    /// Tira o nó com os cabos dele e devolve o passo que os traz de volta.
    fn take_node(&mut self, id: &str) -> Option<Step> {
        let index = self.nodes.iter().position(|n| n.id == id)?;
        let node = self.nodes[index].clone();
        let cables = self.cables.iter().enumerate().filter(|(_, c)| c.from == id || c.to == id).map(|(i, c)| (i, c.clone())).collect();
        self.remove_node(id);
        Some(Step::AddNode { node, index, cables })
    }

    /// O Delete no cabo selecionado.
    pub(super) fn delete_cable(&mut self, ctx: &mut EventCtx<'_>, id: String) {
        if let Some(step) = self.take_cable(&id) {
            self.history.record(step);
        }
        ctx.fire("on_cable_delete", EventArgs::Text(id));
    }

    /// O Delete no nó selecionado: o `on_node_delete` pergunta antes, e o `ui.refuse` no handler
    /// deixa o nó.
    pub(super) fn delete_node(&mut self, ctx: &mut EventCtx<'_>, id: &str) {
        if let Outcome::Done(step) = self.ask_delete(ctx, id, false) {
            self.history.record(step);
        }
    }

    fn ask_delete(&mut self, ctx: &mut EventCtx<'_>, id: &str, redo: bool) -> Outcome {
        use aylis_core::question::{Answer, Asked};
        match ctx.ui.ask(ctx.id, "on_node_delete", &EventArgs::Text(id.to_string())) {
            Asked::Answered(Answer::Refused(_)) => Outcome::Refused,
            Asked::Answered(_) => self.take_node(id).map_or(Outcome::Gone, Outcome::Done),
            // O handler adiou a resposta: o nó sai se ele aceitar.
            Asked::Deferred(token) => {
                let (graph, id) = (ctx.id, id.to_string());
                ctx.ui.on_answer(token, move |ui, answer| {
                    if matches!(answer, Answer::Refused(_)) {
                        return;
                    }
                    if let Some(g) = ui.get_mut::<NodeGraph>(graph) {
                        if let Some(step) = g.take_node(&id) {
                            if redo {
                                g.history.push(step);
                            } else {
                                g.history.record(step);
                            }
                        }
                    }
                    ui.invalidate();
                });
                Outcome::Deferred
            }
        }
    }
}
