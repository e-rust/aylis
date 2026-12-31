# PopupMenu

Menu de contexto: abre no clique direito do controle que o usa em popup_menu.

**Paleta:** Menus · **componente não visual**

## Exemplo: Um menu de contexto numa lista

O `ListBox` aponta para o menu (`popup_menu`): o clique com o botão direito (ou o toque longo) abre o menu sobre o item escolhido, e o `on_click` do item do menu age nele.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmPopupMenuList",
    "caption": "Arquivos recentes",
    "width": 400,
    "height": 300,
    "padding": 16,
    "children": [
      {
        "class": "PopupMenu",
        "name": "pmRecentes",
        "children": [
          {
            "class": "MenuItem",
            "name": "mnuRemover",
            "text": "Remover da lista",
            "danger": true,
            "on_click": "mnu_remover_click"
          }
        ]
      },
      {
        "class": "ListBox",
        "name": "lstRecentes",
        "items": ["relatorio.pdf", "planilha.xlsx", "foto.png"],
        "align": "client",
        "popup_menu": "pmRecentes"
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmPopupMenuList;

impl FrmPopupMenuList {
    pub fn mnu_remover_click(&mut self, ui: &mut Ui, _sender: crate::generated::MenuItem) {
        let mut recentes = self.lstRecentes.items(ui);
        if let Ok(i) = usize::try_from(self.lstRecentes.item_index(ui))
            && i < recentes.len()
        {
            recentes.remove(i);
            self.lstRecentes.set_items(ui, &recentes);
        }
    }
}
```

## Propriedades

Só as comuns.

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_popup` | — | — |  |
| `on_item_click` | — | — |  |
| `on_close` | o form fechou | Ao fechar |  |

## Em código

No form, o `PopupMenu1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "PopupMenu", "name": "PopupMenu1", "on_popup": "popup_menu1_popup" }
```

E o handler, um método do form (`self.PopupMenu1` já é um `PopupMenu`):

```rust
impl FrmPrincipal {
    pub fn popup_menu1_popup(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("PopupMenu1: on_popup");
    }
}
```
