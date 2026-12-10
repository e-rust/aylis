# MessageDialog

Caixa de mensagem com título, texto, tipo e botões; on_close recebe a resposta.

**Paleta:** System · **componente não visual**

## Exemplo: Confirmar a exclusão com a caixa desenhada no form

O `MessageDialog` fica no form com o título, o tipo e os botões; o texto muda a cada vez. O `execute` abre a caixa, e a resposta chega no `on_close` com o botão escolhido.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmMessageDialogDelete",
    "caption": "Clientes",
    "width": 400,
    "height": 300,
    "padding": 16,
    "children": [
      {
        "class": "MessageDialog",
        "name": "dlgExcluir",
        "title": "Excluir cliente",
        "kind": "confirmation",
        "buttons": "yes,no",
        "danger": true,
        "on_close": "dlg_excluir_close"
      },
      {
        "class": "Button",
        "name": "btnExcluir",
        "text": "Excluir o selecionado",
        "height": 40,
        "align": "bottom",
        "margins": [0, 8, 0, 0],
        "on_click": "btn_excluir_click"
      },
      {
        "class": "ListBox",
        "name": "lstClientes",
        "items": "Ana Souza;Bruno Lima;Carla Dias",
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

use crate::generated::FrmMessageDialogDelete;

impl FrmMessageDialogDelete {
    pub fn btn_excluir_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let clientes = self.lstClientes.items(ui);
        let Some(nome) = usize::try_from(self.lstClientes.item_index(ui)).ok().and_then(|i| clientes.get(i)) else { return };
        self.dlgExcluir.set_text(ui, format!("Excluir {nome}? Não dá para desfazer."));
        MessageDialog::execute(ui, self.dlgExcluir.id);
    }

    /// Chega com o nome do botão (`yes`, `no`...).
    pub fn dlg_excluir_close(&mut self, ui: &mut Ui, _sender: ComponentId, args: &EventArgs) {
        if args.text() != Some(ModalResult::Yes.name()) {
            return;
        }
        let mut clientes = self.lstClientes.items(ui);
        if let Ok(i) = usize::try_from(self.lstClientes.item_index(ui))
            && i < clientes.len()
        {
            clientes.remove(i);
            self.lstClientes.set_items(ui, &clientes);
            self.lstClientes.set_item_index(ui, if clientes.is_empty() { -1 } else { 0 });
        }
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `title` | Título | texto | Título da janela; vazio: o do tipo ("Confirmação", "Aviso"...). |
| `text` | Texto | texto | A mensagem (com `input`, o rótulo do campo). |
| `kind` | Tipo | um de: `information`, `warning`, `error`, `confirmation` | O tipo, que dá o ícone e o título padrão: `information`, `warning`, `error` ou `confirmation`. |
| `icon` | Ícone | texto | O ícone no círculo (um nome de ícone, `"pacote:nome"`); vazio: o do tipo. |
| `icon_color` | Cor do ícone | cor | A cor do círculo do ícone (um token do tema ou uma cor); vazio: a do tipo. |
| `captions` | Textos dos botões | lista de textos (separados por `;`) | Os textos dos botões, na ordem de `buttons`, separados por `;` (`Salvar;Descartar`); o que faltar ou ficar vazio: o texto padrão do botão. |
| `show_icon` | Mostrar o ícone | lógico | Mostra o ícone redondo do tipo à esquerda (o padrão); desligado, só o texto. |
| `danger` | Perigoso | lógico | A confirmação de perigo (excluir, apagar): o primeiro botão em vermelho (o estilo `danger`), e o Esc e o Enter ficam no outro (não confirma sem querer). |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `buttons` | Botões | texto | Os botões, na ordem em que aparecem, separados por `,` ou `;`: `"yes,no"`, `"ok,cancel"`, `"yes,no,cancel"`... (um nome repetido conta uma vez). |
| `input` | Campo de texto | lógico | Um campo de texto embaixo da mensagem (a pergunta do `prompt`). |
| `required` | Obrigatório | lógico | Com `input`, o OK fica desligado enquanto o campo está vazio (só espaços contam como vazio). |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `value` | Valor | texto | O texto do campo: o inicial e, depois do OK, o digitado (o Cancelar não muda). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_close` | o form fechou | — |  |

## Em código

No form, o `MessageDialog1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "MessageDialog", "name": "MessageDialog1", "on_close": "message_dialog1_close" }
```

E o handler, um método do form (`self.MessageDialog1` já é um `MessageDialog`):

```rust
impl FrmPrincipal {
    pub fn message_dialog1_close(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.MessageDialog1.title(ui);
        self.MessageDialog1.set_title(ui, format!("{atual}!"));
    }
}
```
