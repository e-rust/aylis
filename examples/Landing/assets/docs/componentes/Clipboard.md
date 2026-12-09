# Clipboard

Copiar e colar texto, HTML, imagem e os formatos do app pela área de transferência.

**Paleta:** System · **componente não visual**

## Exemplo: Copiar um código com um clique

O `Clipboard` é o componente da área de transferência: `copy_text` copia e diz se deu certo (num navegador sem permissão, por exemplo, não dá).

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmClipboardCopy",
    "caption": "Cupom",
    "width": 400,
    "height": 180,
    "padding": 16,
    "children": [
      {
        "class": "Clipboard",
        "name": "clpArea"
      },
      {
        "class": "Edit",
        "name": "edtCupom",
        "text": "BEMVINDO10",
        "read_only": true,
        "height": 36,
        "align": "top"
      },
      {
        "class": "Button",
        "name": "btnCopiar",
        "text": "Copiar o cupom",
        "height": 40,
        "align": "top",
        "margins": [0, 8, 0, 0],
        "on_click": "btn_copiar_click"
      },
      {
        "class": "Label",
        "name": "lblCopiado",
        "height": 24,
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

use crate::generated::FrmClipboardCopy;

impl FrmClipboardCopy {
    pub fn btn_copiar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) -> Result<(), String> {
        let cupom = self.edtCupom.text(ui);
        let copiou = self.clpArea.copy_text(ui, &cupom)?;
        self.lblCopiado.set_text(ui, if copiou { "Cupom copiado" } else { "Não deu para copiar: selecione e copie à mão" });
        Ok(())
    }
}
```

## Propriedades

### Outros

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `tag` | Marca (número) | inteiro | Um número livre para o código (não muda nada na área de transferência). |

## Em código

No form, o `Clipboard1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Clipboard", "name": "Clipboard1" }
```

E o handler, um método do form (`self.Clipboard1` já é um `Clipboard`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Clipboard1.tag(ui);
        self.Clipboard1.set_tag(ui, atual + 1);
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
