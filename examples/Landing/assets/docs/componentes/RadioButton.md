# RadioButton

![RadioButton](img/RadioButton.png)

Opção exclusiva. Ao ser clicado, desmarca os irmãos (mesmo pai) que tenham o mesmo `group`.

**Paleta:** Standard · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Mostrar os campos da opção escolhida

Os botões com o mesmo `group` se excluem. Os dois chamam o mesmo handler, e o `Panel` com os dados do cartão só aparece com o cartão escolhido.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmRadioButtonPayment",
    "caption": "Pagamento",
    "width": 400,
    "height": 260,
    "padding": 16,
    "children": [
      {
        "class": "RadioButton",
        "name": "rbPix",
        "text": "Pix",
        "checked": true,
        "group": "pagamento",
        "on_change": "forma_change",
        "height": 32,
        "align": "top"
      },
      {
        "class": "RadioButton",
        "name": "rbCartao",
        "text": "Cartão de crédito",
        "group": "pagamento",
        "on_change": "forma_change",
        "height": 32,
        "align": "top"
      },
      {
        "class": "Panel",
        "name": "pnlCartao",
        "align": "top",
        "margins": [0, 8, 0, 0],
        "padding": 8,
        "visible": false,
        "children": [
          {
            "class": "Edit",
            "name": "edtNumeroCartao",
            "label": "Número do cartão",
            "height": 56,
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

use crate::generated::FrmRadioButtonPayment;

impl FrmRadioButtonPayment {
    pub fn forma_change(&mut self, ui: &mut Ui, _sender: crate::generated::RadioButton, _marcado: bool) {
        let cartao = self.rbCartao.checked(ui);
        self.pnlCartao.set_visible(ui, cartao);
        if cartao {
            self.edtNumeroCartao.set_focus(ui);
        }
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `text` | Texto | texto | O texto ao lado da bolinha. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `group` | Grupo | texto | O nome do grupo: só uma opção por grupo (no mesmo pai) fica marcada. Vazio é um grupo também. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `checked` | Marcado | lógico | Escolhida; marcar desmarca as outras do mesmo `group` no mesmo pai. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `RadioButton1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "RadioButton", "name": "RadioButton1", "on_change": "radio_button1_change" }
```

E o handler, um método do form (`self.RadioButton1` já é um `RadioButton`):

```rust
impl FrmPrincipal {
    pub fn radio_button1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.RadioButton1.text(ui);
        self.RadioButton1.set_text(ui, format!("{atual}!"));
    }
}
```

## Mais sobre o RadioButton

### O grupo no teclado

Os rádios do mesmo pai e do mesmo `group` são uma parada só do Tab, como no Windows e nos
navegadores: o Tab entra pelo marcado (sem nenhum, pelo primeiro) e sai do grupo no seguinte;
as setas andam dentro do grupo e marcam. Marcar um rádio pelo código (ou no form) desmarca os
outros do grupo, com o `on_change(false)` deles, como o clique.
