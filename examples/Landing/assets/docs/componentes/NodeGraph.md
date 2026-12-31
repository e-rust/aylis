# NodeGraph

![NodeGraph](img/NodeGraph.png)

Editor de nós ligados por cabos: fluxos, roteamento de áudio, automações. Arrastar os nós, ligar as portas e aproximar.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Animação

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `glide_duration_ms` | Duração do deslizar (ms) | número | Quanto o nó leva para deslizar até o lugar (o ponto da grade, a área válida), em ms; 0 = pula direto. |
| `glide_easing` | Curva do deslizar | curva de suavização | A curva do deslizar (a velocidade ao longo do tempo). |

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `show_grid` | Mostra a grade | lógico | Pinta a grade de pontos no fundo. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `snap` | Passo do ajuste | lógico | Encaixa o nó na grade enquanto ele é arrastado e ao soltar. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `nodes` | Nós | lista de `GraphNode` | Os nós, em JSON (`GRAPH_NODE`): `[{"id": "mic", "title": "Microfone", "x": 0, "y": 0, "source": true, "meter": true, "level": 0.6}]`. Arrastar um nó muda o `x` e o `y` dele. |
| `cables` | Cabos | lista de `GraphCable` | Os cabos, em JSON (`GRAPH_CABLE`): `[{"id": "c1", "from": "mic", "to": "fone", "label": "0.0 dB"}]`. Ligar e apagar cabos com o mouse e o teclado mudam a lista. |
| `zones` | Áreas | lista de `GraphZone` | As áreas onde os nós podem ficar, em JSON (`GRAPH_ZONE`): `[{"id": "saidas", "title": "Saídas", "x": 400, "y": 0, "width": 340, "height": 300}]`. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_node_click` | — | — |  |
| `on_node_moved` | — | — |  |
| `on_cable_click` | — | — |  |
| `on_cable_delete` | — | — |  |
| `on_node_delete` | — | — |  |
| `on_node_restore` | o desfazer ou o refazer trouxe de volta um nó apagado, com o id dele: o app refaz o que guardava dele | Ao restaurar o nó |  |
| `on_connect` | — | — |  |
| `on_pane_click` | — | — |  |

## Em código

No form, o `NodeGraph1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "NodeGraph", "name": "NodeGraph1", "on_node_click": "node_graph1_node_click" }
```

E o handler, um método do form (`self.NodeGraph1` já é um `NodeGraph`):

```rust
impl FrmPrincipal {
    pub fn node_graph1_node_click(&mut self, _ui: &mut Ui, _sender: crate::generated::NodeGraph, valor: String) {
        println!("{valor}");
    }
}
```

## Mais sobre o NodeGraph

### Apagar pelo teclado

Delete (ou Backspace) apaga o que está selecionado. Num cabo, ele sai e o `on_cable_delete`
avisa. Num nó, o `on_node_delete` pergunta antes, com o id do nó: se o handler recusar
(`ui.refuse`), o nó fica; se aceitar (ou não houver handler), o nó sai com os cabos dele.

### Receber a lista nova sem perder o lugar

`sync(nodes, cables)` compara a lista nova com a de agora: entra o que é novo, sai o que sumiu, e o
resto continua com a posição, a seleção, o nível e o arrasto em andamento. É o que usar quando os nós
vêm de um servidor ou do sistema a cada poucos segundos. Trocar as propriedades `nodes` e `cables`
recomeça do zero.
