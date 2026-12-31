# ProgressBar

![ProgressBar](img/ProgressBar.png)

Barra de progresso. O trilho usa o `fill` do tema e a barra, o token `primary` (ou `color`, se definido).

**Paleta:** Standard · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Andar uma barra de progresso e parar no fim

O botão liga o `Timer`; cada `on_timer` avança a barra e, no fim, desliga o timer (parado, ele não gasta nada) e devolve o botão.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmTimerProgress",
    "caption": "Cópia",
    "width": 400,
    "height": 200,
    "padding": 16,
    "children": [
      {
        "class": "Timer",
        "name": "tmrCopia",
        "interval": 200,
        "enabled": false,
        "on_timer": "tmr_copia_timer"
      },
      {
        "class": "Button",
        "name": "btnCopiar",
        "text": "Copiar os arquivos",
        "height": 40,
        "align": "top",
        "on_click": "btn_copiar_click"
      },
      {
        "class": "ProgressBar",
        "name": "pbCopia",
        "height": 12,
        "align": "top",
        "margins": [0, 12, 0, 0]
      },
      {
        "class": "Label",
        "name": "lblCopia",
        "height": 28,
        "align": "top",
        "margins": [0, 8, 0, 0]
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmTimerProgress;

impl FrmTimerProgress {
    pub fn btn_copiar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        self.pbCopia.set_value(ui, 0.0);
        self.lblCopia.set_text(ui, "Copiando…");
        self.btnCopiar.set_enabled(ui, false);
        self.tmrCopia.set_enabled(ui, true);
    }

    pub fn tmr_copia_timer(&mut self, ui: &mut Ui, _sender: crate::generated::Timer) {
        let feito = (self.pbCopia.value(ui) + 10.0).min(100.0);
        self.pbCopia.set_value(ui, feito);
        if feito >= 100.0 {
            self.tmrCopia.set_enabled(ui, false);
            self.lblCopia.set_text(ui, "Cópia concluída");
            self.btnCopiar.set_enabled(ui, true);
        }
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `color` | Cor | cor | Cor da barra; vazio: o token `primary` do tema. |
| `indeterminate` | Sem progresso definido | lógico | Sem saber quanto falta: um trecho da barra anda sem parar, e o `value` não conta. Anima só enquanto aparece. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `value` | Valor | número | O valor atual, entre `min` e `max`: quanto da barra fica preenchido. |
| `min` | Mínimo | número | O valor da barra vazia. |
| `max` | Máximo | número | O valor da barra cheia. |

## Em código

No form, o `ProgressBar1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ProgressBar", "name": "ProgressBar1" }
```

E o handler, um método do form (`self.ProgressBar1` já é um `ProgressBar`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.ProgressBar1.value(ui);
        self.ProgressBar1.set_value(ui, atual + 1.0);
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
