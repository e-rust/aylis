# ToastStack

![ToastStack](img/ToastStack.png)

Avisos que não bloqueiam, empilhados de cima para baixo, encostados à direita da pilha (o "toast"): título, mensagem e a cor do tipo. Cada um some no prazo (ou no clique); um aviso com o mesmo título de um que está na tela só renova o prazo dele. Entra deslizando e esmaecendo.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Avisar que salvou sem interromper

O `show` empilha um aviso que some sozinho depois de `ttl_ms`; o tipo (`ToastKind`) dá a cor. Faltando o nome, o aviso é de erro e nada é salvo.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmToastStackSaved",
    "caption": "Configurações",
    "width": 420,
    "height": 240,
    "padding": 16,
    "children": [
      {
        "class": "ToastStack",
        "name": "tsAvisos"
      },
      {
        "class": "Edit",
        "name": "edtEmpresa",
        "label": "Nome da empresa",
        "height": 56,
        "align": "top"
      },
      {
        "class": "Button",
        "name": "btnSalvar",
        "text": "Salvar",
        "height": 40,
        "align": "top",
        "margins": [0, 8, 0, 0],
        "on_click": "btn_salvar_click"
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmToastStackSaved;

impl FrmToastStackSaved {
    pub fn btn_salvar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) -> Result<(), String> {
        let empresa = self.edtEmpresa.text(ui).trim().to_string();
        if empresa.is_empty() {
            self.tsAvisos.show(ui, "Falta o nome", "Informe o nome da empresa.", ToastKind::Error, 5000)?;
            return Ok(());
        }
        // Num app, aqui o nome iria para o backend.
        self.tsAvisos.show(ui, "Salvo", &format!("{empresa} foi salvo."), ToastKind::Success, 3000)?;
        Ok(())
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `card_width` | Largura do cartão | número | A largura máxima de um cartão (ele encolhe até o texto, e nunca passa da pilha). |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `max_visible` | Máximo visível | inteiro | Quantos avisos aparecem ao mesmo tempo; os outros esperam a vez, sem perder o prazo. 0: quantos couberem na altura. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_dismiss` | o usuário fechou um aviso (o clique ou Enter, Delete e Esc), com o número dele | — |  |

## Em código

No form, o `ToastStack1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ToastStack", "name": "ToastStack1", "on_dismiss": "toast_stack1_dismiss" }
```

E o handler, um método do form (`self.ToastStack1` já é um `ToastStack`):

```rust
impl FrmPrincipal {
    pub fn toast_stack1_dismiss(&mut self, _ui: &mut Ui, _sender: crate::generated::ToastStack, valor: i64) {
        println!("{valor}");
    }
}
```
