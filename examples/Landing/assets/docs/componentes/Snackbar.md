# Snackbar

![Snackbar](img/Snackbar.png)

Aviso no rodapé com uma ação opcional (o `v-snackbar`): "Item apagado · DESFAZER". Aparece com `active` (ou `Snackbar::show`) e some sozinho depois de `timeout` ms (0 = fica); mostrar de novo (o `show`, o `active` ou o `text` com o aviso na tela) recomeça o prazo. `on_action` no clique da ação; `on_close` quando cada mensagem some.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Arquivar com a opção de desfazer

A mensagem sai da lista na hora, e o `Snackbar` aparece com o "Desfazer" (`active` mostra). O toque no botão dele chega no `on_action`, que devolve a mensagem ao lugar.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmSnackbarUndo",
    "caption": "Caixa de entrada",
    "width": 420,
    "height": 320,
    "padding": 16,
    "children": [
      {
        "class": "Snackbar",
        "name": "sbDesfazer",
        "timeout": 5000,
        "on_action": "sb_desfazer_action"
      },
      {
        "class": "Button",
        "name": "btnArquivar",
        "text": "Arquivar a selecionada",
        "height": 40,
        "align": "bottom",
        "margins": [0, 8, 0, 0],
        "on_click": "btn_arquivar_click"
      },
      {
        "class": "ListBox",
        "name": "lstMensagens",
        "items": ["Reunião às 10h", "Fatura de dezembro", "Boas-vindas"],
        "item_index": 0,
        "align": "client"
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmSnackbarUndo;

/// O estado do form: a última mensagem arquivada e onde ela estava.
#[derive(Default)]
pub struct Data {
    arquivada: Option<(usize, String)>,
}

impl FrmSnackbarUndo {
    pub fn btn_arquivar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let mut mensagens = self.lstMensagens.items(ui);
        let Ok(i) = usize::try_from(self.lstMensagens.item_index(ui)) else { return };
        if i >= mensagens.len() {
            return;
        }
        let mensagem = mensagens.remove(i);
        self.lstMensagens.set_items(ui, &mensagens);
        self.sbDesfazer.set_text(ui, format!("\"{mensagem}\" arquivada"));
        self.sbDesfazer.set_active(ui, true);
        self.data.arquivada = Some((i, mensagem));
    }

    pub fn sb_desfazer_action(&mut self, ui: &mut Ui, _sender: crate::generated::Snackbar) {
        let Some((i, mensagem)) = self.data.arquivada.take() else { return };
        let mut mensagens = self.lstMensagens.items(ui);
        mensagens.insert(i.min(mensagens.len()), mensagem);
        self.lstMensagens.set_items(ui, &mensagens);
        self.lstMensagens.set_item_index(ui, i as i64);
        self.sbDesfazer.set_active(ui, false);
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `text` | Texto | texto | A mensagem do aviso. |
| `action` | Ação | texto | O texto do botão de ação ("DESFAZER"); vazio: sem botão. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `timeout` | Tempo para sumir | duração (ms) | Quanto tempo o aviso fica na tela, em ms; 0: fica até fechar. |
| `active` | Ativo | lógico | Mostra o aviso; desliga sozinho quando ele some. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_action` | a ação foi apertada e solta (ou Enter e Espaço com o foco); o aviso fecha em seguida | — |  |
| `on_close` | cada mensagem sumiu (pelo prazo, pela ação ou pelo Esc) | Ao fechar |  |

## Em código

No form, o `Snackbar1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Snackbar", "name": "Snackbar1", "on_action": "snackbar1_action" }
```

E o handler, um método do form (`self.Snackbar1` já é um `Snackbar`):

```rust
impl FrmPrincipal {
    pub fn snackbar1_action(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Snackbar1.text(ui);
        self.Snackbar1.set_text(ui, format!("{atual}!"));
    }
}
```
