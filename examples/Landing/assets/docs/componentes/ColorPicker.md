# ColorPicker

![ColorPicker](img/ColorPicker.png)

Seletor de cor (o `v-color-picker`): quadro de saturação × brilho, faixa de matiz, faixa de transparência (`alpha`), `#hex` e amostras prontas. `on_change` com a cor.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Escolher a cor de uma etiqueta

O `on_change` chega com a cor (`Color`); o painel da etiqueta muda de fundo na hora, e o código da cor vai para o rótulo.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmColorPickerTag",
    "caption": "Etiqueta",
    "width": 400,
    "height": 420,
    "padding": 16,
    "children": [
      {
        "class": "Panel",
        "name": "pnlEtiqueta",
        "height": 48,
        "align": "top",
        "children": [
          {
            "class": "Label",
            "name": "lblEtiqueta",
            "text": "Urgente",
            "align": "client"
          }
        ]
      },
      {
        "class": "ColorPicker",
        "name": "cpCor",
        "on_change": "cp_cor_change",
        "align": "client",
        "margins": [0, 8, 0, 0]
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmColorPickerTag;

impl FrmColorPickerTag {
    pub fn cp_cor_change(&mut self, ui: &mut Ui, _sender: crate::generated::ColorPicker, cor: Color) {
        self.pnlEtiqueta.set_fill(ui, cor);
        self.lblEtiqueta.set_text(ui, format!("Urgente ({})", cor.to_hex()));
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `alpha` | Transparência (alfa) | lógico | Mostra a faixa de transparência (sem ela, a cor fica opaca). |
| `swatches` | Amostras de cor | lógico | Mostra as amostras prontas embaixo. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `color` | Cor | cor | A cor escolhida. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `ColorPicker1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ColorPicker", "name": "ColorPicker1", "on_change": "color_picker1_change" }
```

E o handler, um método do form (`self.ColorPicker1` já é um `ColorPicker`):

```rust
impl FrmPrincipal {
    pub fn color_picker1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.ColorPicker1.alpha(ui);
        self.ColorPicker1.set_alpha(ui, !atual);
    }
}
```

## Mais sobre o ColorPicker

### Teclado

O `ColorPicker` posto num form recebe o foco pelo Tab (a borda fica na cor de destaque), e as
teclas andam como o mouse no quadro e na faixa de matiz:

| Tecla | O que muda | Passo (com Shift) |
|---|---|---|
| ← / → | a matiz | 1° (10°) |
| ↑ / ↓ | o brilho | 1% (10%) |
| PageUp / PageDown | a saturação | 1% (10%) |
| Ctrl+← / Ctrl+→ | a transparência (só com `alpha`) | 1% (10%) |

Aberto por um `ColorEdit`, o seletor não recebe o foco: o teclado fica no campo.
