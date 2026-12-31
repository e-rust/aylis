# OtpInput

![OtpInput](img/OtpInput.png)

Código de verificação (o `v-otp-input`): `length` caixas de um caractere. `text` é o código; `on_complete` quando todas as caixas estão cheias. `digits` aceita só números. As setas, Home/End e o clique escolhem a caixa: digitar numa já cheia troca só o caractere dela.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Conferir o código quando o último dígito entra

O `on_complete` chega com o código inteiro assim que as casas (`length`) se completam. Errado, o campo é limpo para tentar de novo.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmOtpInputVerify",
    "caption": "Confirmação",
    "width": 400,
    "height": 200,
    "padding": 16,
    "children": [
      {
        "class": "Label",
        "name": "lblInstrucao",
        "text": "Digite o código que enviamos por SMS",
        "height": 28,
        "align": "top"
      },
      {
        "class": "OtpInput",
        "name": "otpCodigo",
        "on_complete": "otp_codigo_complete",
        "align": "top",
        "margins": [0, 8, 0, 0]
      },
      {
        "class": "Label",
        "name": "lblResultado",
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

use crate::generated::FrmOtpInputVerify;

/// O estado do form: o código enviado ao usuário (num app, o backend confere).
pub struct Data {
    pub enviado: String,
}

impl Default for Data {
    fn default() -> Self {
        Self { enviado: "246810".into() }
    }
}

impl FrmOtpInputVerify {
    pub fn otp_codigo_complete(&mut self, ui: &mut Ui, _sender: crate::generated::OtpInput, codigo: String) {
        if codigo == self.data.enviado {
            self.lblResultado.set_text(ui, "Telefone confirmado");
        } else {
            self.lblResultado.set_text(ui, "Código errado, tente de novo");
            self.otpCodigo.set_text(ui, "");
        }
    }
}
```

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `length` | Comprimento | inteiro | Quantas caixas (caracteres) o código tem. |
| `digits` | Só números | lógico | Só aceita números. |
| `password` | Senha (esconde o texto) | lógico | Mostra `•` no lugar dos caracteres. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `text` | Texto | texto | O código digitado até agora. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |
| `on_complete` | — | — |  |

## Em código

No form, o `OtpInput1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "OtpInput", "name": "OtpInput1", "on_change": "otp_input1_change" }
```

E o handler, um método do form (`self.OtpInput1` já é um `OtpInput`):

```rust
impl FrmPrincipal {
    pub fn otp_input1_change(&mut self, _ui: &mut Ui, _sender: crate::generated::OtpInput, valor: String) {
        println!("{valor}");
    }
}
```
