# TreeView

![TreeView](img/TreeView.png)

Árvore, virtualizada: só as linhas visíveis são pintadas.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Montar a árvore por código e mostrar o caminho escolhido

Os nós são registros tipados (`TreeNode`, com os filhos dentro); o `data` de cada um guarda o que o app precisa (aqui, o código da categoria). O `on_change` chega com o caminho dos textos (`Eletrônicos/Celulares`).

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmTreeViewCategories",
    "caption": "Categorias",
    "on_show": "form_show",
    "width": 400,
    "height": 360,
    "padding": 16,
    "children": [
      {
        "class": "Label",
        "name": "lblCaminho",
        "height": 24,
        "align": "bottom",
        "margins": [0, 8, 0, 0]
      },
      {
        "class": "TreeView",
        "name": "tvCategorias",
        "on_change": "tv_categorias_change",
        "align": "client"
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::{FrmTreeViewCategories, TreeNode};

/// Um nó com o texto e o código.
fn no(texto: &str, codigo: &str, filhos: Vec<TreeNode>) -> TreeNode {
    TreeNode { text: texto.into(), data: codigo.into(), expanded: !filhos.is_empty(), children: filhos, ..Default::default() }
}

impl FrmTreeViewCategories {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) {
        let categorias = [
            no("Eletrônicos", "10", vec![no("Celulares", "11", vec![]), no("Notebooks", "12", vec![])]),
            no("Casa", "20", vec![no("Cozinha", "21", vec![])]),
        ];
        self.tvCategorias.set_items(ui, &categorias);
    }

    pub fn tv_categorias_change(&mut self, ui: &mut Ui, _sender: crate::generated::TreeView, caminho: String) {
        self.lblCaminho.set_text(ui, caminho.replace('/', " › "));
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `item_height` | Altura do item | número | Altura de cada linha, em pontos. |
| `leaf_layout` | Layout das folhas | um de: `aligned`, `icon_in_arrow`, `compact` | Onde ficam o ícone e o texto dos nós sem filhos (que não têm seta): `aligned` (o padrão: o texto na coluna dos irmãos com filhos), `icon_in_arrow` (o ícone no lugar da seta, o texto na coluna dos irmãos) ou `compact` (sem o espaço da seta: o ícone e o texto começam no recuo do nível). |
| `indent` | Recuo | número | O recuo de cada nível, que é também a largura da seta, em pontos. |
| `icon_size` | Tamanho do ícone | número | O tamanho do ícone dos nós, em pontos. |
| `icon_gap` | Espaço do ícone | número | O espaço entre o ícone e o texto, em pontos. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `overscroll` | Fim da rolagem | um de: `auto`, `glow`, `stretch`, `bounce`, `none` | O efeito de fim da rolagem no toque (`auto`: o do sistema; veja `aylis_core::overscroll`). |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `items` | Itens | lista de `TreeNode` | Os nós em JSON (o registro `TreeNode`: `text`, `icon`, `data`, `expanded`, `bold`, `children`): `[{"text": "Brasil", "icon": "flag", "children": [{"text": "São Paulo"}]}]`. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |
| `on_expand` | — | — |  |
| `on_collapse` | o painel foi recolhido ou reaberto pelo usuário | Ao recolher ou reabrir |  |

## Em código

No form, o `TreeView1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "TreeView", "name": "TreeView1", "on_change": "tree_view1_change" }
```

E o handler, um método do form (`self.TreeView1` já é um `TreeView`):

```rust
impl FrmPrincipal {
    pub fn tree_view1_change(&mut self, _ui: &mut Ui, _sender: crate::generated::TreeView, valor: String) {
        println!("{valor}");
    }
}
```
