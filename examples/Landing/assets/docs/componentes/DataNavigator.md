# DataNavigator

![DataNavigator](img/DataNavigator.png)

Navegador: primeiro, anterior, próximo, último, incluir, excluir, editar, gravar e cancelar. Os botões se habilitam conforme o estado do dataset. Erros (por exemplo um campo obrigatório no `post`) disparam `on_error`. Como o `TDBNavigator`, nasce sem o foco: clicar num botão deixa o foco no campo que está sendo editado. Com `can_focus` e `tab_stop` ligados, o Tab chega nele, as setas escolhem o botão e Enter ou Espaço o aciona.

**Paleta:** Data Controls · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Impedir a exclusão de um registro fechado

O `before_action` pergunta antes de cada botão do navegador agir e chega com o nome dele (`first`, `insert`, `delete`, `post`...). O `Err` recusa, e a mensagem chega no `on_error`: aqui, a nota já emitida não pode ser apagada.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmDataNavigatorGuard",
    "caption": "Notas",
    "on_show": "form_show",
    "width": 560,
    "height": 340,
    "padding": 16,
    "children": [
      {
        "class": "ClientDataSet",
        "name": "cdsNotas",
        "key_fields": "numero",
        "children": [
          {
            "class": "Field",
            "name": "cdsNotasNumero",
            "field_name": "numero",
            "type": "integer"
          },
          {
            "class": "Field",
            "name": "cdsNotasSituacao",
            "field_name": "situacao"
          }
        ]
      },
      {
        "class": "DataSource",
        "name": "dsNotas",
        "data_set": "cdsNotas"
      },
      {
        "class": "DataNavigator",
        "name": "navNotas",
        "data_source": "dsNotas",
        "before_action": "nav_notas_before_action",
        "on_error": "nav_notas_error",
        "height": 40,
        "align": "top"
      },
      {
        "class": "DataGrid",
        "name": "grdNotas",
        "data_source": "dsNotas",
        "align": "client",
        "margins": [0, 8, 0, 0]
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::json::serde_json::json;
use aylis::prelude::*;

use crate::generated::FrmDataNavigatorGuard;

impl FrmDataNavigatorGuard {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) -> Result<(), String> {
        let notas = json!([
            { "numero": 501, "situacao": "Rascunho" },
            { "numero": 502, "situacao": "Emitida" },
        ]);
        data_set(ui, self.cdsNotas.id).load_json(&notas).map_err(|e| e.message)
    }

    pub fn nav_notas_before_action(&mut self, ui: &mut Ui, _sender: ComponentId, args: &EventArgs) -> Result<(), String> {
        if args.text() == Some(NavButton::Delete.name()) {
            let notas = view(ui, self.cdsNotas.id);
            if notas.text("situacao").map_err(|e| e.message)? == "Emitida" {
                return Err(format!("A nota {} já foi emitida e não pode ser excluída.", notas.text("numero").map_err(|e| e.message)?));
            }
        }
        Ok(())
    }

    /// A recusa (e qualquer falha de um botão) chega aqui: a mensagem vai para a tela.
    pub fn nav_notas_error(&mut self, ui: &mut Ui, _sender: crate::generated::DataNavigator, mensagem: String) {
        message_dlg(ui, &mensagem, DlgKind::Warning, &[ModalResult::Ok], |_, _| {});
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `visible_buttons` | Botões visíveis | vários de: `first`, `prior`, `next`, `last`, `insert`, `delete`, `edit`, `post`, `cancel`, `refresh` | Os botões que aparecem, sempre na ordem de sempre; vazio (o padrão): todos, menos o `refresh`. O `refresh` (atualizar) dispara o `on_refresh`, em que o app busca os dados de novo; ele fica desligado durante uma edição. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `confirm_delete` | Confirmar exclusão | lógico | O "Excluir" pergunta antes (ligado por padrão). O `press`(Self::press) chamado por código não pergunta. |
| `hints` | Dica nos botões | lógico | Mostra o nome do botão que está embaixo do mouse ("Primeiro", "Gravar"), na língua do app, no lugar da `hint` do navegador. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `data_source` | Fonte de dados | componente | O `DataSource` do dataset que os botões movem e editam. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `before_action` | — | Antes da ação | sim (recusar com a exceção) |
| `on_refresh` | — | Ao atualizar |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `DataNavigator1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "DataNavigator", "name": "DataNavigator1", "before_action": "data_navigator1_before_action" }
```

E o handler, um método do form (`self.DataNavigator1` já é um `DataNavigator`):

```rust
impl FrmPrincipal {
    pub fn data_navigator1_before_action(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("DataNavigator1: before_action");
    }
}
```

## Mais sobre o DataNavigator

### Excluir pergunta antes, e o teclado

O botão Excluir pergunta antes ("Excluir o registro atual?"); com `confirm_delete` desligado, exclui direto. O `before_action` vem antes da pergunta.
O `press` chamado por código não pergunta.

Como o `TDBNavigator`, o navegador nasce sem o foco: clicar num botão deixa o foco no campo que
está sendo editado (o Gravar grava o que foi digitado). Com `can_focus` e `tab_stop` ligados, o
Tab chega nele, as setas (ou Home e End) escolhem o botão e Enter ou Espaço o aciona. Apertar num botão e soltar em outro não aciona nenhum. Para leitores de tela,
cada botão aparece com o nome ("Primeiro", "Próximo", "Excluir"...) e desligado quando não se
aplica ao registro atual.

Com o `DataSource` desligado (`enabled = false`), todos os botões se desligam, e os controles
ligados ficam sem dados até ele voltar.
