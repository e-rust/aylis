# TrackBar

![TrackBar](img/TrackBar.png)

Controle deslizante: arraste o polegar, clique no trilho, use as setas, Home/End e PageUp/PageDown. `on_change` traz o valor (também durante o arrasto); `on_commit`, o valor em que o usuário parou: ao soltar o mouse ou a tecla e a cada dente da roda, só se o valor mudou (o que custa caro, como gravar ou pedir ao servidor, vai nele).

**Paleta:** Standard · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Mostrar o valor enquanto se arrasta

O `on_change` chega a cada passo do arrasto, com o valor (`f64`) entre `min` e `max`.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmTrackBarVolume",
    "caption": "Som",
    "width": 400,
    "height": 160,
    "padding": 16,
    "children": [
      {
        "class": "TrackBar",
        "name": "tbVolume",
        "value": 70,
        "on_change": "tb_volume_change",
        "height": 36,
        "align": "top"
      },
      {
        "class": "Label",
        "name": "lblVolume",
        "text": "Volume: 70%",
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

use crate::generated::FrmTrackBarVolume;

impl FrmTrackBarVolume {
    pub fn tb_volume_change(&mut self, ui: &mut Ui, _sender: crate::generated::TrackBar, volume: f64) {
        let texto = if volume <= 0.0 { "Sem som".to_string() } else { format!("Volume: {volume:.0}%") };
        self.lblVolume.set_text(ui, texto);
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `vertical` | Vertical | lógico | Vertical em vez de horizontal. |
| `thumb_size` | Tamanho do botão | número | Diâmetro do polegar (0 = o do visual do tema). |
| `track_size` | Espessura do trilho | número | Espessura do trilho (0 = a do visual do tema). |
| `solid_thumb` | Botão cheio | lógico | Polegar cheio na cor de destaque, sem anel (o `input[type=range]` das páginas web). |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `min` | Mínimo | número | O valor da ponta esquerda (ou de baixo, na vertical). |
| `max` | Máximo | número | O valor da ponta direita (ou de cima, na vertical). |
| `frequency` | Frequência das marcas | número | Passo (0 = contínuo). |
| `limit` | Limite | número | Daqui para cima o trilho preenchido e o polegar ficam na cor de perigo, com uma marca fina no ponto (o volume acima de 100 %: amplificando). 0 = sem limite. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `value` | Valor | número | O valor, a posição do polegar entre `min` e `max`. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |
| `on_commit` | — | — |  |

## Em código

No form, o `TrackBar1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "TrackBar", "name": "TrackBar1", "on_change": "track_bar1_change" }
```

E o handler, um método do form (`self.TrackBar1` já é um `TrackBar`):

```rust
impl FrmPrincipal {
    pub fn track_bar1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.TrackBar1.value(ui);
        self.TrackBar1.set_value(ui, atual + 10.0);
    }
}
```

## Mais sobre o TrackBar

### `set_value` pelo código

Mudar o `value` pelo código também dispara o `on_change` (como o usuário arrastando). Dentro
de um handler do mesmo form, o evento é adiado para depois dele (o log mostra
`evento ... adiado`). Para mudar sem reagir, guarde no estado do form que a mudança veio do
código e ignore no `on_change`.
