# ChipGroup

![ChipGroup](img/ChipGroup.png)

Grupo de chips para escolher (o `v-chip-group`): uma opção ou várias (`multiple`). `selected` são os itens escolhidos, separados por `;`. Quebra a linha sozinho; com `wrap` desligado fica numa linha só e rola para os lados (o `v-slide-group`): roda do mouse, arrasto no toque e setas nas pontas.

**Paleta:** Standard · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Filtrar uma lista por etiquetas

Com `multiple`, várias etiquetas ficam marcadas (`selected`); a lista mostra os pratos que têm todas elas.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmChipGroupFilter",
    "caption": "Cardápio",
    "on_show": "form_show",
    "width": 420,
    "height": 340,
    "padding": 16,
    "children": [
      {
        "class": "ChipGroup",
        "name": "chpFiltros",
        "items": "Vegano;Sem glúten;Doce",
        "selected": "",
        "multiple": true,
        "on_change": "chp_filtros_change",
        "align": "top"
      },
      {
        "class": "ListBox",
        "name": "lstPratos",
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

use crate::generated::FrmChipGroupFilter;

/// Os pratos e as etiquetas de cada um.
const PRATOS: [(&str, &[&str]); 4] = [
    ("Salada de grão-de-bico", &["Vegano", "Sem glúten"]),
    ("Lasanha", &[]),
    ("Mousse de cacau", &["Vegano", "Doce"]),
    ("Pudim", &["Doce", "Sem glúten"]),
];

impl FrmChipGroupFilter {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) {
        self.filtrar(ui);
    }

    pub fn chp_filtros_change(&mut self, ui: &mut Ui, _sender: crate::generated::ChipGroup, _etiqueta: String) {
        self.filtrar(ui);
    }

    /// Os pratos com todas as etiquetas marcadas.
    fn filtrar(&mut self, ui: &mut Ui) {
        let marcadas = self.chpFiltros.selected(ui);
        let pratos: Vec<&str> = PRATOS.iter().filter(|(_, etiquetas)| marcadas.iter().all(|m| etiquetas.contains(&m.as_str()))).map(|(nome, _)| *nome).collect();
        self.lstPratos.set_items(ui, &pratos);
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `wrap` | Quebra de linha | lógico | Quebra a linha quando os chips não cabem; desligado, fica numa linha só que rola para os lados. |
| `chip_height` | Altura dos chips | número | A altura de cada chip, em pontos. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `multiple` | Vários | lógico | Deixa escolher vários (sem ele, escolher um desmarca o outro). |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `items` | Itens | lista de textos (separados por `;`) | As opções, separadas por `;`: um chip para cada. |
| `selected` | Escolhidos | lista de textos (separados por `;`) | Os itens escolhidos, separados por `;`; vazio: nenhum. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `ChipGroup1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ChipGroup", "name": "ChipGroup1", "on_change": "chip_group1_change" }
```

E o handler, um método do form (`self.ChipGroup1` já é um `ChipGroup`):

```rust
impl FrmPrincipal {
    pub fn chip_group1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.ChipGroup1.multiple(ui);
        self.ChipGroup1.set_multiple(ui, !atual);
    }
}
```

## Mais sobre o ChipGroup

### O teclado

As setas andam pelos chips e Home e End vão às pontas; o anel do foco mostra o chip do teclado.
Com uma escolha só, a seta já escolhe (como os rádios); com `multiple`, só leva o anel, e
Espaço ou Enter alternam o chip. Sem `wrap`, a linha rola até o chip do teclado aparecer.

### Os itens e o `selected`

Um texto repetido nos `items` vira um chip só: o `selected` guarda os textos, e dois chips
iguais marcariam juntos. O `selected` aceita um texto que não está nos `items` e o lê de volta
como foi gravado, sem marcar nada: o app que troca os `items` depois não perde a escolha.

Com `wrap` e `auto_size`, a altura cresce até caber a última linha de chips.
