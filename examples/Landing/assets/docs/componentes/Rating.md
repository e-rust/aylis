# Rating

![Rating](img/Rating.png)

Avaliação em estrelas (o `v-rating`): `value` de 0 a `max`, com meia estrela (`half`). Mostra a prévia ao passar o mouse, com o `on_hover` trazendo a nota dela (0 quando o mouse sai: o rótulo "Ótimo" ao lado das estrelas); `read_only` só mostra.

**Paleta:** Standard · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Pedir o motivo de uma nota baixa

O `on_change` chega com a nota; abaixo de 3 estrelas, aparece o campo para o cliente dizer o que melhorar.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmRatingFeedback",
    "caption": "Avaliação",
    "width": 400,
    "height": 220,
    "padding": 16,
    "children": [
      {
        "class": "Rating",
        "name": "rtNota",
        "on_change": "rt_nota_change",
        "height": 40,
        "align": "top"
      },
      {
        "class": "Label",
        "name": "lblNota",
        "text": "Toque nas estrelas",
        "height": 28,
        "align": "top",
        "margins": [0, 8, 0, 0]
      },
      {
        "class": "Edit",
        "name": "edtMotivo",
        "label": "O que podemos melhorar?",
        "height": 56,
        "align": "top",
        "margins": [0, 8, 0, 0],
        "visible": false
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmRatingFeedback;

impl FrmRatingFeedback {
    pub fn rt_nota_change(&mut self, ui: &mut Ui, _sender: crate::generated::Rating, nota: f64) {
        let texto = match nota as i64 {
            5 => "Excelente!",
            4 => "Muito bom",
            3 => "Bom",
            1 | 2 => "Poxa, conte o que houve",
            _ => "Toque nas estrelas",
        };
        self.lblNota.set_text(ui, texto);
        let baixa = nota > 0.0 && nota < 3.0;
        self.edtMotivo.set_visible(ui, baixa);
    }
}
```

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `half` | Meia estrela | lógico | Aceita meia estrela: o clique na metade esquerda e as setas andam de 0,5 em 0,5. |
| `read_only` | Somente leitura | lógico | Só mostra a nota: o clique e o teclado não mudam. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `value` | Valor | número | A nota, de 0 (nenhuma estrela) a `max`. |
| `max` | Máximo | inteiro | Quantas estrelas aparecem. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |
| `on_hover` | — | Ao passar o mouse |  |

## Em código

No form, o `Rating1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Rating", "name": "Rating1", "on_change": "rating1_change" }
```

E o handler, um método do form (`self.Rating1` já é um `Rating`):

```rust
impl FrmPrincipal {
    pub fn rating1_change(&mut self, _ui: &mut Ui, _sender: crate::generated::Rating, valor: f64) {
        println!("{valor}");
    }
}
```

## Mais sobre o Rating

### O teclado e a cor

As setas andam meia estrela (com `half`) ou uma; Home zera e End dá a nota máxima. A seta no
limite não dispara o `on_change`. A estrela acesa usa o destaque próprio (`accent`), a cor
`rating` do tema ou, sem ela, a `warning`.
