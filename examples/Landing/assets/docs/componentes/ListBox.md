# ListBox

![ListBox](img/ListBox.png)

Lista de opções: `items` são os itens e `item_index`, o escolhido. Setas, Home/End, PageUp/PageDown e a roda navegam; `on_change` traz o texto e `on_dbl_click` funciona como sempre.

**Paleta:** Standard · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Filtrar uma lista enquanto se digita

A lista completa fica no estado do form (`self.data`); cada tecla no campo de busca refaz os itens do `ListBox` com os que contêm o texto, sem diferença de maiúsculas.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmEditSearch",
    "caption": "Produtos",
    "width": 360,
    "height": 360,
    "padding": 16,
    "children": [
      {
        "class": "Edit",
        "name": "edtBusca",
        "placeholder": "Buscar produto",
        "clear_button": true,
        "on_change": "edt_busca_change",
        "height": 36,
        "align": "top"
      },
      {
        "class": "ListBox",
        "name": "lstProdutos",
        "items": ["Caderno", "Caneta azul", "Caneta preta", "Lápis", "Borracha", "Régua"],
        "align": "client",
        "margins": [0, 8, 0, 0]
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmEditSearch;

/// O estado do form: a lista completa, guardada ao filtrar pela primeira vez.
#[derive(Default)]
pub struct Data {
    todos: Vec<String>,
}

impl FrmEditSearch {
    pub fn edt_busca_change(&mut self, ui: &mut Ui, _sender: crate::generated::Edit, busca: String) {
        if self.data.todos.is_empty() {
            self.data.todos = self.lstProdutos.items(ui);
        }
        let busca = busca.trim().to_lowercase();
        let achados: Vec<&String> = self.data.todos.iter().filter(|p| p.to_lowercase().contains(&busca)).collect();
        self.lstProdutos.set_items(ui, &achados);
    }
}
```

## Exemplo: Acrescentar e remover itens

Os itens são uma lista de textos (`items`): acrescentar é ler, juntar e gravar de volta. O `item_index` diz qual está escolhido (-1: nenhum), e o "Remover" só liga com um escolhido.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmListBoxTasks",
    "caption": "Tarefas",
    "width": 400,
    "height": 360,
    "padding": 16,
    "children": [
      {
        "class": "Layout",
        "name": "layNova",
        "height": 36,
        "align": "top",
        "children": [
          {
            "class": "Button",
            "name": "btnAdicionar",
            "text": "Adicionar",
            "default_button": true,
            "width": 100,
            "align": "right",
            "margins": [8, 0, 0, 0],
            "on_click": "btn_adicionar_click"
          },
          {
            "class": "Edit",
            "name": "edtTarefa",
            "placeholder": "Nova tarefa",
            "align": "client"
          }
        ]
      },
      {
        "class": "Button",
        "name": "btnRemover",
        "text": "Remover a selecionada",
        "height": 36,
        "align": "bottom",
        "margins": [0, 8, 0, 0],
        "enabled": false,
        "on_click": "btn_remover_click"
      },
      {
        "class": "ListBox",
        "name": "lstTarefas",
        "on_change": "lst_tarefas_change",
        "align": "client",
        "margins": [0, 8, 0, 0]
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmListBoxTasks;

impl FrmListBoxTasks {
    pub fn btn_adicionar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let tarefa = self.edtTarefa.text(ui).trim().to_string();
        if tarefa.is_empty() {
            self.edtTarefa.set_focus(ui);
            return;
        }
        let mut tarefas = self.lstTarefas.items(ui);
        tarefas.push(tarefa);
        self.lstTarefas.set_items(ui, &tarefas);
        self.edtTarefa.set_text(ui, "");
    }

    pub fn btn_remover_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let mut tarefas = self.lstTarefas.items(ui);
        let Ok(escolhida) = usize::try_from(self.lstTarefas.item_index(ui)) else { return };
        if escolhida < tarefas.len() {
            tarefas.remove(escolhida);
            self.lstTarefas.set_items(ui, &tarefas);
            self.lstTarefas.set_item_index(ui, -1);
            self.btnRemover.set_enabled(ui, false);
        }
    }

    pub fn lst_tarefas_change(&mut self, ui: &mut Ui, _sender: crate::generated::ListBox, _tarefa: String) {
        let escolhida = self.lstTarefas.item_index(ui) >= 0;
        self.btnRemover.set_enabled(ui, escolhida);
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `item_height` | Altura do item | número | Altura de cada linha, em pontos. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `overscroll` | Fim da rolagem | um de: `auto`, `glow`, `stretch`, `bounce`, `none` | O efeito de fim da rolagem no toque (`auto`: o do sistema; veja `aylis_core::overscroll`). |
| `multi_select` | Seleção múltipla | lógico | Escolhe vários (Ctrl+clique, Shift+clique, Ctrl+A); os escolhidos ficam em `selected`. |
| `drag_select` | Selecionar arrastando | lógico | Com `multi_select`: arrastar o mouse apertado estende a seleção até o item sob ele (uma lista `draggable` leva o item, e não estende). |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `items` | Itens | lista de textos (`["a", "b"]`) | Os itens. |
| `item_index` | Item escolhido | inteiro | O item escolhido (o atual, com `multi_select`), a partir de 0; -1: nenhum. |
| `selected` | Escolhidos | lista de números (separados por `;`) | Os índices escolhidos com `multi_select`, separados por `;` (`"1;4;5"`); vazio: nenhum. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `ListBox1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ListBox", "name": "ListBox1", "on_change": "list_box1_change" }
```

E o handler, um método do form (`self.ListBox1` já é um `ListBox`):

```rust
impl FrmPrincipal {
    pub fn list_box1_change(&mut self, _ui: &mut Ui, _sender: crate::generated::ListBox, valor: String) {
        println!("{valor}");
    }
}
```
