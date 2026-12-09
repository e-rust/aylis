# StatusBar

![StatusBar](img/StatusBar.png)

Barra de status no rodapé: `text` à esquerda; aceita controles dentro (labels alinhados à direita, por exemplo).

**Paleta:** Layouts · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Os botões de cima e o resumo de baixo

A `ToolBar` e a `StatusBar` são contêineres: os botões e os rótulos dentro delas são componentes como os outros, com os próprios eventos. Aqui os botões mexem no texto, e a barra de status conta as linhas.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmToolBarStatus",
    "caption": "Editor",
    "width": 520,
    "height": 320,
    "children": [
      {
        "class": "ToolBar",
        "name": "tbEditor",
        "children": [
          {
            "class": "Button",
            "name": "btnNovo",
            "text": "Novo",
            "icon": "material:add",
            "width": 90,
            "align": "left",
            "style": "flat",
            "on_click": "btn_novo_click"
          },
          {
            "class": "Button",
            "name": "btnMaiusculas",
            "text": "MAIÚSCULAS",
            "width": 120,
            "align": "left",
            "style": "flat",
            "on_click": "btn_maiusculas_click"
          }
        ]
      },
      {
        "class": "StatusBar",
        "name": "sbEditor",
        "children": [
          {
            "class": "Label",
            "name": "lblLinhas",
            "text": "0 linhas",
            "width": 160,
            "align": "left"
          }
        ]
      },
      {
        "class": "Memo",
        "name": "mmoEditor",
        "on_change": "mmo_editor_change",
        "align": "client"
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmToolBarStatus;

impl FrmToolBarStatus {
    pub fn btn_novo_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        self.mmoEditor.set_text(ui, "");
        self.mmoEditor.set_focus(ui);
    }

    pub fn btn_maiusculas_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let texto = self.mmoEditor.text(ui).to_uppercase();
        self.mmoEditor.set_text(ui, texto);
    }

    pub fn mmo_editor_change(&mut self, ui: &mut Ui, _sender: crate::generated::Memo, texto: String) {
        let linhas = if texto.is_empty() { 0 } else { texto.lines().count() };
        self.lblLinhas.set_text(ui, format!("{linhas} linha(s)"));
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `text` | Texto | texto | O texto à esquerda da barra. |

## Em código

No form, o `StatusBar1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "StatusBar", "name": "StatusBar1" }
```

E o handler, um método do form (`self.StatusBar1` já é um `StatusBar`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.StatusBar1.text(ui);
        self.StatusBar1.set_text(ui, format!("{atual}!"));
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
