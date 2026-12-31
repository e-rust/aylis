# TabControl

![TabControl](img/TabControl.png)

Abas: os filhos são `TabItem`s, cada um uma página; só a de `tab_index` aparece. Clique numa aba (ou Ctrl+Tab com o foco) troca; `on_change` traz o índice. Uma aba com `tab_visible` desligado sai da barra (e da troca pelo teclado, pelo dedo e pela acessibilidade), mas continua contando no `tab_index`. Sem `show_tabs`, só as páginas, sem barra nem moldura (como um `PageControl` com as abas escondidas): a tela tem a própria navegação e troca a página pelo `tab_index`; no designer aparece uma página por vez.

**Paleta:** Layouts · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Carregar a aba só quando ela abre

O `on_change` do `TabControl` chega com o índice da aba; o `on_show` de cada `TabItem` chega quando ela aparece. O histórico só é lido na primeira vez em que a aba abre.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmTabControlLazy",
    "caption": "Cliente",
    "width": 480,
    "height": 320,
    "padding": 16,
    "children": [
      {
        "class": "Label",
        "name": "lblAba",
        "height": 24,
        "align": "bottom",
        "margins": [0, 8, 0, 0]
      },
      {
        "class": "TabControl",
        "name": "tcCliente",
        "on_change": "tc_cliente_change",
        "align": "client",
        "children": [
          {
            "class": "TabItem",
            "name": "tabDados",
            "caption": "Dados",
            "children": [
              {
                "class": "Edit",
                "name": "edtNome",
                "label": "Nome",
                "height": 56,
                "align": "top",
                "margins": [8, 8, 8, 0]
              }
            ]
          },
          {
            "class": "TabItem",
            "name": "tabHistorico",
            "caption": "Histórico",
            "on_show": "tab_historico_show",
            "children": [
              {
                "class": "ListBox",
                "name": "lstHistorico",
                "align": "client",
                "margins": 8
              }
            ]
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

use crate::generated::FrmTabControlLazy;

/// O estado do form: o histórico já foi carregado.
#[derive(Default)]
pub struct Data {
    historico_lido: bool,
}

impl FrmTabControlLazy {
    pub fn tc_cliente_change(&mut self, ui: &mut Ui, _sender: crate::generated::TabControl, aba: i64) {
        self.lblAba.set_text(ui, format!("Aba {} de 2", aba + 1));
    }

    pub fn tab_historico_show(&mut self, ui: &mut Ui, _sender: crate::generated::TabItem) {
        if self.data.historico_lido {
            return;
        }
        // Num app, o histórico viria do backend aqui.
        self.lstHistorico.set_items(ui, &["10/11: pedido 1041", "02/12: pedido 1042"]);
        self.data.historico_lido = true;
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `show_tabs` | Mostra as abas | lógico | Mostra a barra de abas e a moldura; desligado, só as páginas (a tela troca pelo `tab_index`). |
| `tab_position` | Posição das abas | um de: `top`, `bottom`, `left`, `right` | De que lado ficam as abas (`top`, `bottom`, `left`, `right`). |
| `tab_width` | Largura das abas | número | Largura da coluna de abas nas laterais (`left`/`right`); em cima e embaixo não conta. |
| `show_list` | Lista das abas | lógico | O ▾ na ponta da barra, com a lista de todas as abas (escolher uma vai até ela). |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `tab_index` | Aba escolhida | inteiro | A página que aparece, a partir de 0 (a ordem dos `TabItem` filhos). |
| `transition` | Transição | um de: `none`, `fade`, `slide_left`, `slide_right`, `slide_up`, `slide_down` | Como a aba nova entra (`slide_left`/`slide_right` deslizam na direção da ordem das abas, `fade` esmaece). |
| `swipe` | Trocar de página deslizando | lógico | Deslizar o dedo para os lados troca de página (desligado: as páginas com mapa, grade ou controles que também arrastam para os lados não brigam com ele). |
| `closable` | Pode fechar | lógico | O × em cada aba (também o botão do meio e, com o foco nela, Ctrl+W e Ctrl+F4): dispara o `on_close` com o índice, e o app fecha liberando a página (o `TabItem`). |
| `auto_close` | Fecha sozinho | lógico | O × fecha a página sozinho; o `on_close` vira a pergunta, e a recusa no handler deixa a aba. |
| `reorder` | Reordenar arrastando | lógico | Arrastar uma aba com o mouse a põe noutro lugar da barra (o `on_reorder` diz de onde para onde); com o foco nas abas, Ctrl+Shift+PageUp e PageDown fazem o mesmo. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |
| `on_close` | o form fechou | Ao fechar |  |
| `on_reorder` | — | Ao reordenar |  |

## Em código

No form, o `TabControl1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "TabControl", "name": "TabControl1", "on_change": "tab_control1_change" }
```

E o handler, um método do form (`self.TabControl1` já é um `TabControl`):

```rust
impl FrmPrincipal {
    pub fn tab_control1_change(&mut self, _ui: &mut Ui, _sender: crate::generated::TabControl, valor: i64) {
        println!("{valor}");
    }
}
```
