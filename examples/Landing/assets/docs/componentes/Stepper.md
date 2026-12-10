# Stepper

![Stepper](img/Stepper.png)

Etapas de um processo (o `v-stepper`): `items` com os nomes, `step` a atual (0 é a primeira); as anteriores ficam com ✓. Horizontal ou `vertical`. Clicar numa etapa já feita volta para ela (`on_change`); com `linear` desligado, qualquer etapa pode ser escolhida. Teclado: as setas escolhem a etapa e Enter ou Espaço vão até ela.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Mostrar a etapa de um pedido

O `step` é a etapa atual (0 é a primeira de `items`); o botão avança e se desliga na última.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmStepperOrder",
    "caption": "Pedido 1042",
    "width": 480,
    "height": 200,
    "padding": 16,
    "children": [
      {
        "class": "Stepper",
        "name": "stpPedido",
        "items": "Recebido;Separando;Enviado;Entregue",
        "step": 0,
        "align": "top"
      },
      {
        "class": "Button",
        "name": "btnAvancar",
        "text": "Avançar etapa",
        "height": 40,
        "align": "top",
        "margins": [0, 12, 0, 0],
        "on_click": "btn_avancar_click"
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmStepperOrder;

impl FrmStepperOrder {
    pub fn btn_avancar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let ultima = self.stpPedido.items(ui).len() as i64 - 1;
        let etapa = (self.stpPedido.step(ui) + 1).min(ultima);
        self.stpPedido.set_step(ui, etapa);
        self.btnAvancar.set_enabled(ui, etapa < ultima);
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `vertical` | Vertical | lógico | As etapas uma embaixo da outra; desligado, lado a lado. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `linear` | Linear | lógico | Só volta para as etapas feitas (o padrão); desligado, o clique vai a qualquer uma. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `items` | Itens | lista de textos (separados por `;`) | Os nomes das etapas, separados por `;`. |
| `step` | Passo | inteiro | A etapa atual (0 é a primeira); as anteriores aparecem com ✓. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `Stepper1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Stepper", "name": "Stepper1", "on_change": "stepper1_change" }
```

E o handler, um método do form (`self.Stepper1` já é um `Stepper`):

```rust
impl FrmPrincipal {
    pub fn stepper1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Stepper1.step(ui);
        self.Stepper1.set_step(ui, atual + 1);
    }
}
```
