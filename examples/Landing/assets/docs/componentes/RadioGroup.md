# RadioGroup

![RadioGroup](img/RadioGroup.png)

Grupo de opções exclusivas com título e moldura. `items` são as opções, `item_index` a escolhida, `columns` colunas. `on_change` traz o texto. As de `disabled_items` ficam apagadas: o clique não as escolhe e as setas passam por cima.

**Paleta:** Standard · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Recalcular o total pela opção escolhida

O grupo mostra as opções de `items` e guarda a escolhida em `item_index`; o `on_change` chega com o texto dela, e o total muda com o preço de cada frete.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmRadioGroupShipping",
    "caption": "Entrega",
    "width": 400,
    "height": 240,
    "padding": 16,
    "children": [
      {
        "class": "RadioGroup",
        "name": "rgFrete",
        "caption": "Frete",
        "items": ["Retirar na loja", "Econômico", "Expresso"],
        "item_index": 0,
        "on_change": "rg_frete_change",
        "align": "top"
      },
      {
        "class": "Label",
        "name": "lblTotal",
        "text": "Total: R$ 100,00",
        "bold": true,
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

use crate::generated::FrmRadioGroupShipping;

/// O valor dos produtos, em reais.
const PRODUTOS: f64 = 100.0;
/// O preço de cada frete, na ordem dos itens do grupo.
const FRETES: [f64; 3] = [0.0, 15.0, 32.5];

impl FrmRadioGroupShipping {
    pub fn rg_frete_change(&mut self, ui: &mut Ui, _sender: crate::generated::RadioGroup, _opcao: String) -> Result<(), String> {
        let escolhido = usize::try_from(self.rgFrete.item_index(ui)).map_err(|_| "Escolha um frete.".to_string())?;
        let frete = FRETES.get(escolhido).ok_or("Frete sem preço.")?;
        self.lblTotal.set_text(ui, format!("Total: R$ {:.2}", PRODUTOS + frete).replace('.', ","));
        Ok(())
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `caption` | Título | texto | O título na moldura. |
| `columns` | Colunas | inteiro | Em quantas colunas as opções se distribuem. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `items` | Itens | lista de textos (`["a", "b"]`) | As opções. |
| `item_index` | Item escolhido | inteiro | A opção escolhida, a partir de 0; -1: nenhuma. |
| `disabled_items` | Opções desligadas | lista de textos (`["a", "b"]`) | Os índices das opções desligadas (`["1", "3"]`): aparecem apagadas e não são escolhidas. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `RadioGroup1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "RadioGroup", "name": "RadioGroup1", "on_change": "radio_group1_change" }
```

E o handler, um método do form (`self.RadioGroup1` já é um `RadioGroup`):

```rust
impl FrmPrincipal {
    pub fn radio_group1_change(&mut self, _ui: &mut Ui, _sender: crate::generated::RadioGroup, valor: String) {
        println!("{valor}");
    }
}
```

## Mais sobre o RadioGroup

### Colunas e teclado

Com `columns`, as opções descem pela primeira coluna e depois pela seguinte (A C / B D). As
setas andam pela posição na tela: ↑ e ↓ na coluna, ← e → para a coluna do lado, na mesma
linha; Home e End vão à primeira e à última. Um `item_index` fora da faixa lê a última opção.
Com `auto_size`, a altura cresce até caber a última linha.
