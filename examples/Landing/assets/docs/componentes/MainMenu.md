# MainMenu

![MainMenu](img/MainMenu.png)

Barra de menu, normalmente `align: top`.

**Paleta:** Menus · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Os comandos do menu da janela

Cada `MenuItem` tem o seu `on_click` (e o atalho de `shortcut` dispara o mesmo). Com `auto_check`, o item marca e desmarca sozinho, e o handler só lê `checked`.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmMainMenuEditor",
    "caption": "Bloco de notas",
    "width": 520,
    "height": 320,
    "children": [
      {
        "class": "MainMenu",
        "name": "mnuPrincipal",
        "height": 32,
        "children": [
          {
            "class": "MenuItem",
            "name": "mnuArquivo",
            "text": "Arquivo",
            "children": [
              {
                "class": "MenuItem",
                "name": "mnuNovo",
                "text": "Novo",
                "shortcut": "Ctrl+N",
                "on_click": "mnu_novo_click"
              }
            ]
          },
          {
            "class": "MenuItem",
            "name": "mnuExibir",
            "text": "Exibir",
            "children": [
              {
                "class": "MenuItem",
                "name": "mnuQuebrar",
                "text": "Quebrar linhas",
                "auto_check": true,
                "on_click": "mnu_quebrar_click"
              }
            ]
          }
        ]
      },
      {
        "class": "Memo",
        "name": "mmoTexto",
        "align": "client"
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmMainMenuEditor;

impl FrmMainMenuEditor {
    pub fn mnu_novo_click(&mut self, ui: &mut Ui, _sender: crate::generated::MenuItem) {
        self.mmoTexto.set_text(ui, "");
    }

    pub fn mnu_quebrar_click(&mut self, ui: &mut Ui, _sender: crate::generated::MenuItem) {
        let quebrar = self.mnuQuebrar.checked(ui);
        self.mmoTexto.set_wrap(ui, quebrar);
    }
}
```

## Propriedades

Só as comuns.

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_item_click` | — | — |  |

## Em código

No form, o `MainMenu1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "MainMenu", "name": "MainMenu1", "on_item_click": "main_menu1_item_click" }
```

E o handler, um método do form (`self.MainMenu1` já é um `MainMenu`):

```rust
impl FrmPrincipal {
    pub fn main_menu1_item_click(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("MainMenu1: on_item_click");
    }
}
```
