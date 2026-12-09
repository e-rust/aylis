# PageControl

![PageControl](img/PageControl.png)

Pontos de página (o "page control" do iOS): `count` pontos, o atual (`index`) destacado; clicar num lado anda uma página (`on_change`). No iOS 26 fica numa cápsula de vidro; no Material, o atual vira um traço.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Um assistente de passos com "Voltar" e "Próximo"

Cada filho do `PageControl` é uma página, e `index` diz qual aparece. O "Próximo" confere a página atual antes de avançar: sem o nome, recusa com a mensagem pelo `MessageDialog`.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmPageControlWizard",
    "caption": "Assistente",
    "width": 420,
    "height": 300,
    "padding": 16,
    "children": [
      {
        "class": "Layout",
        "name": "layBotoes",
        "height": 40,
        "align": "bottom",
        "children": [
          {
            "class": "Button",
            "name": "btnProximo",
            "text": "Próximo",
            "width": 110,
            "align": "right",
            "on_click": "btn_proximo_click"
          },
          {
            "class": "Button",
            "name": "btnVoltar",
            "text": "Voltar",
            "width": 110,
            "align": "right",
            "margins": [0, 0, 8, 0],
            "enabled": false,
            "on_click": "btn_voltar_click"
          }
        ]
      },
      {
        "class": "PageControl",
        "name": "pgPassos",
        "count": 2,
        "align": "client",
        "children": [
          {
            "class": "Edit",
            "name": "edtNome",
            "label": "Seu nome",
            "height": 56,
            "align": "top"
          },
          {
            "class": "Label",
            "name": "lblConfirmacao",
            "height": 28,
            "align": "top"
          }
        ]
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmPageControlWizard;

impl FrmPageControlWizard {
    pub fn btn_proximo_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let nome = self.edtNome.text(ui).trim().to_string();
        if self.pgPassos.index(ui) == 0 {
            if nome.is_empty() {
                message_dlg(ui, "Informe o seu nome para continuar.", DlgKind::Warning, &[ModalResult::Ok], |_, _| {});
                return;
            }
            self.lblConfirmacao.set_text(ui, format!("Tudo certo, {nome}!"));
        }
        let ultima = self.pgPassos.count(ui) - 1;
        self.ir_para(ui, (self.pgPassos.index(ui) + 1).min(ultima));
    }

    pub fn btn_voltar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        self.ir_para(ui, (self.pgPassos.index(ui) - 1).max(0));
    }

    /// Mostra a página e acerta os botões.
    fn ir_para(&mut self, ui: &mut Ui, pagina: i64) {
        self.pgPassos.set_index(ui, pagina);
        self.btnVoltar.set_enabled(ui, pagina > 0);
        let ultima = pagina == self.pgPassos.count(ui) - 1;
        self.btnProximo.set_text(ui, if ultima { "Concluir" } else { "Próximo" });
    }
}
```

## Propriedades

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `count` | Quantidade | inteiro | Quantas páginas (pontos); 0: não desenha nada. |
| `index` | Índice | inteiro | A página atual (0 = a primeira), destacada. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `PageControl1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "PageControl", "name": "PageControl1", "on_change": "page_control1_change" }
```

E o handler, um método do form (`self.PageControl1` já é um `PageControl`):

```rust
impl FrmPrincipal {
    pub fn page_control1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.PageControl1.count(ui);
        self.PageControl1.set_count(ui, atual + 1);
    }
}
```
