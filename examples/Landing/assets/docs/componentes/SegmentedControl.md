# SegmentedControl

![SegmentedControl](img/SegmentedControl.png)

Seletor segmentado: opções lado a lado, uma escolhida (abas de modo, filtro de vista). `items` = "Tela;Janela;Área", `icons` opcionais na mesma ordem. A marcação desliza até a opção escolhida. Setas trocam a opção com o foco.

**Paleta:** Standard · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Trocar o período de um resumo

O `on_change` chega com o índice do segmento escolhido (0, 1, 2...), na ordem de `items`.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmSegmentedControlPeriod",
    "caption": "Pedidos",
    "width": 420,
    "height": 200,
    "padding": 16,
    "children": [
      {
        "class": "SegmentedControl",
        "name": "sgPeriodo",
        "items": ["Hoje", "Semana", "Mês"],
        "on_change": "sg_periodo_change",
        "height": 36,
        "align": "top"
      },
      {
        "class": "Label",
        "name": "lblResumo",
        "text": "3 pedidos hoje",
        "height": 28,
        "align": "top",
        "margins": [0, 12, 0, 0]
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmSegmentedControlPeriod;

impl FrmSegmentedControlPeriod {
    pub fn sg_periodo_change(&mut self, ui: &mut Ui, _sender: crate::generated::SegmentedControl, periodo: i64) -> Result<(), String> {
        // Num app, a contagem viria do backend; aqui, fixa.
        let resumo = match periodo {
            0 => "3 pedidos hoje",
            1 => "21 pedidos nesta semana",
            2 => "87 pedidos neste mês",
            outro => return Err(format!("Período desconhecido: {outro}")),
        };
        self.lblResumo.set_text(ui, resumo);
        Ok(())
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `icons` | Ícones | lista de textos (`["a", "b"]`) | Os ícones das opções, na mesma ordem; vazio: só o texto. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `items` | Itens | lista de textos (`["a", "b"]`) | As opções (`["Tela", "Janela", "Área"]`). |
| `item_index` | Item escolhido | inteiro | A opção escolhida (a partir de 0). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `SegmentedControl1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "SegmentedControl", "name": "SegmentedControl1", "on_change": "segmented_control1_change" }
```

E o handler, um método do form (`self.SegmentedControl1` já é um `SegmentedControl`):

```rust
impl FrmPrincipal {
    pub fn segmented_control1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.SegmentedControl1.item_index(ui);
        self.SegmentedControl1.set_item_index(ui, atual + 1);
    }
}
```
