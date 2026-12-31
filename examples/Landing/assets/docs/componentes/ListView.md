# ListView

![ListView](img/ListView.png)

Lista de itens com título, detalhe e imagem opcional, pensada também para o celular (linhas altas, rolagem com o dedo). `items` é a lista de registros `LIST_VIEW_ITEM` (`{"title": "Ana", "detail": "Cliente desde 2020", "image": "assets/ana.png"}`; o `image` é o caminho do recurso ou o nome de um ícone). `on_change` traz o índice; `on_item_click` também.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Mostrar uma lista de registros e abrir o tocado

Cada item tem título e detalhe (`ListViewItem`). O `on_item_click` chega com o índice, que aponta para a lista que o form guarda (`self.data`).

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmListViewContacts",
    "caption": "Contatos",
    "on_show": "form_show",
    "width": 400,
    "height": 360,
    "padding": 16,
    "children": [
      {
        "class": "Label",
        "name": "lblContato",
        "height": 24,
        "align": "bottom",
        "margins": [0, 8, 0, 0]
      },
      {
        "class": "ListView",
        "name": "lvContatos",
        "on_item_click": "lv_contatos_item_click",
        "align": "client"
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::{FrmListViewContacts, ListViewItem};

/// Um contato da agenda.
pub struct Contato {
    nome: &'static str,
    setor: &'static str,
    ramal: u32,
}

/// O estado do form: os contatos mostrados, na ordem da lista.
#[derive(Default)]
pub struct Data {
    contatos: Vec<Contato>,
}

impl FrmListViewContacts {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) {
        self.data.contatos = vec![
            Contato { nome: "Ana Souza", setor: "Vendas", ramal: 201 },
            Contato { nome: "Bruno Lima", setor: "Financeiro", ramal: 305 },
            Contato { nome: "Carla Dias", setor: "Suporte", ramal: 410 },
        ];
        let itens: Vec<ListViewItem> = self.data.contatos.iter().map(|c| ListViewItem { title: c.nome.into(), detail: c.setor.into(), ..Default::default() }).collect();
        self.lvContatos.set_items(ui, &itens);
    }

    pub fn lv_contatos_item_click(&mut self, ui: &mut Ui, _sender: crate::generated::ListView, indice: i64) {
        if let Some(c) = usize::try_from(indice).ok().and_then(|i| self.data.contatos.get(i)) {
            self.lblContato.set_text(ui, format!("{} ({}): ramal {}", c.nome, c.setor, c.ramal));
        }
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `item_height` | Altura do item | número | Altura de cada linha, em pontos. |
| `accessory` | Seta à direita | lógico | Seta › à direita de cada item (navegação). |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `items` | Itens | lista de `ListViewItem` | Os itens, em JSON: `[{"title": "Ana", "detail": "Cliente desde 2020", "image": "user"}]` (o detalhe e a imagem, um recurso ou um ícone, são opcionais). |
| `item_index` | Item escolhido | inteiro | O item escolhido, a partir de 0; -1: nenhum. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |
| `on_item_click` | — | — |  |

## Em código

No form, o `ListView1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ListView", "name": "ListView1", "on_change": "list_view1_change" }
```

E o handler, um método do form (`self.ListView1` já é um `ListView`):

```rust
impl FrmPrincipal {
    pub fn list_view1_change(&mut self, _ui: &mut Ui, _sender: crate::generated::ListView, valor: i64) {
        println!("{valor}");
    }
}
```
