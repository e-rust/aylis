# RangeSlider

![RangeSlider](img/RangeSlider.png)

Controle deslizante de intervalo (o `v-range-slider`): `low` e `high` entre `min` e `max`, com passo `step` (0 = contínuo). Arrasta o controle mais perto.

**Paleta:** Standard · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Mostrar a faixa de preço escolhida

O `on_change` não traz valor: as duas pontas estão em `low` e `high`.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmRangeSliderPrice",
    "caption": "Filtro",
    "width": 400,
    "height": 160,
    "padding": 16,
    "children": [
      {
        "class": "RangeSlider",
        "name": "rsPreco",
        "low": 50,
        "high": 200,
        "max": 500,
        "step": 10,
        "on_change": "rs_preco_change",
        "height": 36,
        "align": "top"
      },
      {
        "class": "Label",
        "name": "lblFaixa",
        "text": "De R$ 50 a R$ 200",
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

use crate::generated::FrmRangeSliderPrice;

impl FrmRangeSliderPrice {
    pub fn rs_preco_change(&mut self, ui: &mut Ui, _sender: crate::generated::RangeSlider) {
        let (de, ate) = (self.rsPreco.low(ui), self.rsPreco.high(ui));
        let texto = if ate >= self.rsPreco.max(ui) { format!("A partir de R$ {de:.0}") } else { format!("De R$ {de:.0} a R$ {ate:.0}") };
        self.lblFaixa.set_text(ui, texto);
    }
}
```

## Propriedades

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `low` | Limite baixo | número | O começo do intervalo escolhido (o controle da esquerda). |
| `high` | Limite alto | número | O fim do intervalo escolhido (o controle da direita). |
| `min` | Mínimo | número | O menor valor do trilho. |
| `max` | Máximo | número | O maior valor do trilho. |
| `step` | Passo | número | O passo dos valores; 0 = contínuo. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | uma das pontas mudou (o arraste ou o teclado): o app lê `low` e `high` | — |  |

## Em código

No form, o `RangeSlider1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "RangeSlider", "name": "RangeSlider1", "on_change": "range_slider1_change" }
```

E o handler, um método do form (`self.RangeSlider1` já é um `RangeSlider`):

```rust
impl FrmPrincipal {
    pub fn range_slider1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.RangeSlider1.low(ui);
        self.RangeSlider1.set_low(ui, atual + 10.0);
    }
}
```

## Mais sobre o RangeSlider

### O teclado

O controle tem duas pontas e o foco entra pela de baixo (`low`). O Tab passa à de cima
(`high`) antes de sair do controle, e o Shift+Tab volta; o anel do foco fica na ponta ativa.
Na ponta ativa, as setas andam um `step`, PgUp e PgDn dez, e Home e End levam ao `min` e ao
`max` (uma ponta nunca passa da outra). Shift com as setas mexe na de cima de qualquer ponta.
