# CheckBox

![CheckBox](img/CheckBox.png)

Caixa de marcação para uma opção de sim ou não ("Lembrar de mim"), com o texto ao lado; clicar no texto também marca.

**Paleta:** Standard · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Liberar o botão só com a caixa marcada

O `on_change` chega com a marcação (`bool`): o "Continuar" começa desligado no form e liga quando os termos são aceitos.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmCheckBoxTerms",
    "caption": "Termos de uso",
    "width": 400,
    "height": 180,
    "padding": 16,
    "children": [
      {
        "class": "CheckBox",
        "name": "chkAceito",
        "text": "Li e aceito os termos de uso",
        "on_change": "chk_aceito_change",
        "height": 32,
        "align": "top"
      },
      {
        "class": "Button",
        "name": "btnContinuar",
        "text": "Continuar",
        "height": 40,
        "align": "top",
        "margins": [0, 12, 0, 0],
        "enabled": false
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmCheckBoxTerms;

impl FrmCheckBoxTerms {
    pub fn chk_aceito_change(&mut self, ui: &mut Ui, _sender: crate::generated::CheckBox, aceito: bool) {
        self.btnContinuar.set_enabled(ui, aceito);
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `text` | Texto | texto | O texto ao lado da caixinha. |
| `box_size` | Tamanho da caixa | número | Lado da caixinha (0 = o do visual do tema). |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `allow_grayed` | Permitir o terceiro estado | lógico | O clique passa também pelo terceiro estado: desmarcada, marcada e o traço. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `checked` | Marcado | lógico | Marcada. |
| `grayed` | Terceiro estado | lógico | O terceiro estado, com o traço no lugar da marca: marcar ou desmarcar sai dele. É o que o form guarda; mudado pelo código, não dispara o `on_change` (o `state` dispara). |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `state` | um de: `unchecked`, `checked`, `grayed` | O estado de agora: desmarcada, marcada ou o traço (`allow_grayed`). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `CheckBox1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "CheckBox", "name": "CheckBox1", "on_change": "check_box1_change" }
```

E o handler, um método do form (`self.CheckBox1` já é um `CheckBox`):

```rust
impl FrmPrincipal {
    pub fn check_box1_change(&mut self, _ui: &mut Ui, _sender: crate::generated::CheckBox, valor: bool) {
        println!("{valor}");
    }
}
```
