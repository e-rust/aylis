# Switch

![Switch](img/Switch.png)

Chave liga/desliga. A bolinha desliza quando muda; o trilho muda de cor pela transição do tema.

**Paleta:** Standard · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Ligar e desligar um grupo de opções

O `Switch` liga as notificações; desligado, o `GroupBox` com os canais fica desligado também (`enabled` vale para tudo o que está dentro dele).

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmSwitchNotifications",
    "caption": "Notificações",
    "width": 400,
    "height": 260,
    "padding": 16,
    "children": [
      {
        "class": "Switch",
        "name": "swNotificar",
        "text": "Receber notificações",
        "checked": true,
        "on_change": "sw_notificar_change",
        "height": 32,
        "align": "top"
      },
      {
        "class": "GroupBox",
        "name": "gbCanais",
        "caption": "Por onde",
        "height": 120,
        "align": "top",
        "margins": [0, 8, 0, 0],
        "padding": 8,
        "children": [
          {
            "class": "CheckBox",
            "name": "chkEmail",
            "text": "E-mail",
            "checked": true,
            "height": 32,
            "align": "top"
          },
          {
            "class": "CheckBox",
            "name": "chkCelular",
            "text": "Celular",
            "height": 32,
            "align": "top"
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

use crate::generated::FrmSwitchNotifications;

impl FrmSwitchNotifications {
    pub fn sw_notificar_change(&mut self, ui: &mut Ui, _sender: crate::generated::Switch, ligado: bool) {
        self.gbCanais.set_enabled(ui, ligado);
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `text` | Texto | texto | O texto ao lado da chave. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `checked` | Marcado | lógico | Ligada. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `Switch1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Switch", "name": "Switch1", "on_change": "switch1_change" }
```

E o handler, um método do form (`self.Switch1` já é um `Switch`):

```rust
impl FrmPrincipal {
    pub fn switch1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Switch1.text(ui);
        self.Switch1.set_text(ui, format!("{atual}!"));
    }
}
```
