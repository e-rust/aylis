# TabItem

Uma página do `TabControl`: um contêiner com o título da aba.

**Paleta:** Layouts · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Carregar a aba só quando ela abre

O `on_change` do `TabControl` chega com o índice da aba; o `on_show` de cada `TabItem` chega quando ela aparece. O histórico só é lido na primeira vez em que a aba abre.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmTabControlLazy",
    "caption": "Cliente",
    "width": 480,
    "height": 320,
    "padding": 16,
    "children": [
      {
        "class": "Label",
        "name": "lblAba",
        "height": 24,
        "align": "bottom",
        "margins": [0, 8, 0, 0]
      },
      {
        "class": "TabControl",
        "name": "tcCliente",
        "on_change": "tc_cliente_change",
        "align": "client",
        "children": [
          {
            "class": "TabItem",
            "name": "tabDados",
            "caption": "Dados",
            "children": [
              {
                "class": "Edit",
                "name": "edtNome",
                "label": "Nome",
                "height": 56,
                "align": "top",
                "margins": [8, 8, 8, 0]
              }
            ]
          },
          {
            "class": "TabItem",
            "name": "tabHistorico",
            "caption": "Histórico",
            "on_show": "tab_historico_show",
            "children": [
              {
                "class": "ListBox",
                "name": "lstHistorico",
                "align": "client",
                "margins": 8
              }
            ]
          }
        ]
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmTabControlLazy;

/// O estado do form: o histórico já foi carregado.
#[derive(Default)]
pub struct Data {
    historico_lido: bool,
}

impl FrmTabControlLazy {
    pub fn tc_cliente_change(&mut self, ui: &mut Ui, _sender: crate::generated::TabControl, aba: i64) {
        self.lblAba.set_text(ui, format!("Aba {} de 2", aba + 1));
    }

    pub fn tab_historico_show(&mut self, ui: &mut Ui, _sender: crate::generated::TabItem) {
        if self.data.historico_lido {
            return;
        }
        // Num app, o histórico viria do backend aqui.
        self.lstHistorico.set_items(ui, &["10/11: pedido 1041", "02/12: pedido 1042"]);
        self.data.historico_lido = true;
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `caption` | Título | texto | O título da aba. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `tab_visible` | Aba aparece | lógico | A aba aparece na barra. Desligado, ela sai da barra e não é escolhida (nem pelo teclado, pelo dedo ou pela acessibilidade; o `tab_index` pula para a próxima), mas continua contando no `tab_index`. O `visible` não serve para isso: é o `TabControl` que o liga só na página à vista. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_show` | o form abriu | — |  |
| `on_first_show` | a página apareceu pela primeira vez, antes do `on_show`: a hora de montar o conteúdo pesado | Ao aparecer pela primeira vez |  |

## Em código

No form, o `TabItem1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "TabItem", "name": "TabItem1", "on_show": "tab_item1_show" }
```

E o handler, um método do form (`self.TabItem1` já é um `TabItem`):

```rust
impl FrmPrincipal {
    pub fn tab_item1_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.TabItem1.caption(ui);
        self.TabItem1.set_caption(ui, format!("{atual}!"));
    }
}
```
