# TabStrip

![TabStrip](img/TabStrip.png)

Faixa de abas como as de um navegador: fechar, acrescentar, arrastar para reordenar e mostrar a página da aba escolhida.

**Paleta:** Layouts · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Abrir e fechar abas de documentos

As abas são registros (`TabStripItem`). O "+" chega no `on_add`, o "×" no `on_close` com o índice da aba, e a troca no `on_change`; o app mexe na lista e grava de volta.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmTabStripDocuments",
    "caption": "Documentos",
    "width": 520,
    "height": 300,
    "children": [
      {
        "class": "TabStrip",
        "name": "tsDocumentos",
        "on_change": "ts_documentos_change",
        "on_close": "ts_documentos_close",
        "on_add": "ts_documentos_add",
        "align": "top"
      },
      {
        "class": "Label",
        "name": "lblAberto",
        "align": "client",
        "margins": 16
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::{FrmTabStripDocuments, TabStripItem};

/// O estado do form: quantos documentos já foram criados (o número do próximo).
#[derive(Default)]
pub struct Data {
    criados: u32,
}

impl FrmTabStripDocuments {
    pub fn ts_documentos_add(&mut self, ui: &mut Ui, _sender: crate::generated::TabStrip) {
        self.data.criados += 1;
        let mut abas = self.tsDocumentos.tabs(ui);
        abas.push(TabStripItem { title: format!("Sem título {}", self.data.criados), ..Default::default() });
        let nova = abas.len() as i64 - 1;
        self.tsDocumentos.set_tabs(ui, &abas);
        self.tsDocumentos.set_tab_index(ui, nova);
        self.mostrar(ui);
    }

    pub fn ts_documentos_close(&mut self, ui: &mut Ui, _sender: crate::generated::TabStrip, indice: i64) {
        let mut abas = self.tsDocumentos.tabs(ui);
        if let Ok(i) = usize::try_from(indice)
            && i < abas.len()
        {
            abas.remove(i);
            self.tsDocumentos.set_tabs(ui, &abas);
            self.tsDocumentos.set_tab_index(ui, (indice.min(abas.len() as i64 - 1)).max(-1));
        }
        self.mostrar(ui);
    }

    pub fn ts_documentos_change(&mut self, ui: &mut Ui, _sender: crate::generated::TabStrip, _indice: i64) {
        self.mostrar(ui);
    }

    /// O documento da aba escolhida.
    fn mostrar(&mut self, ui: &mut Ui) {
        let abas = self.tsDocumentos.tabs(ui);
        let texto = usize::try_from(self.tsDocumentos.tab_index(ui)).ok().and_then(|i| abas.get(i)).map_or("Nenhum documento aberto".to_string(), |a| format!("Editando: {}", a.title));
        self.lblAberto.set_text(ui, texto);
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `max_tab_width` | Largura máxima da aba | número | A largura máxima de uma aba (elas encolhem quando não cabem). |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `tab_index` | Aba escolhida | inteiro | A aba ativa, a partir de 0; -1: nenhuma. |
| `closable` | Pode fechar | lógico | O × em cada aba. |
| `show_add` | Mostra o "+" | lógico | O "+" depois da última aba. |
| `auto_close` | Fecha sozinho | lógico | O × fecha a aba sozinho (desligado: só avisa, e o código fecha com `remove`). |
| `tear_off` | Arrancar abas | lógico | A aba puxada para fora da faixa vira arrasto (para outra faixa ou uma janela nova). |
| `drop_group` | Grupo de arrasto | texto | As abas só passam entre faixas do mesmo grupo (vazio também é um grupo). |
| `page_host` | Lugar das páginas | componente | Onde ficam as páginas das abas (vazio: o pai da faixa). |
| `close_empty` | Fecha a janela vazia | lógico | Com páginas: a janela que fica sem abas (a última foi para outra faixa) fecha. |
| `accept_forms` | Aceitar forms | lógico | A janela de um form com `dockable`, arrastada pela barra de título até a faixa, entra como aba (o form vira a página dela; veja `crate::docking`). |
| `hover_preview` | Prévia ao passar o mouse | lógico | Com o mouse parado sobre uma aba, a miniatura da página dela (como a do navegador). Só das abas com página que já foram mostradas: a imagem é a da última vez que a página esteve à vista. |
| `hit_tabs_only` | Mouse só nas abas | lógico | O mouse só vale sobre as abas, o × e o "+": a parte vazia da faixa deixa passar para o que está embaixo (a `TitleBar`, que arrasta a janela). A aba solta na parte vazia chega pelo `on_drop` de quem está embaixo, que a entrega com `TabStrip::receive_drag`. |
| `show_list` | Lista das abas | lógico | O ▾ na ponta da faixa, com a lista de todas as abas (escolher uma vai até ela). |
| `tab_menu` | Menu da aba | lógico | O menu do botão direito numa aba: Fechar, Fechar as outras, as da direita e as da esquerda (só com `closable`; o `popup_menu` do app vence). |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `tabs` | lista de `TabStripItem` | As abas em JSON: o título, o ícone, a dica e se há alteração sem salvar. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |
| `on_close` | o form fechou | Ao fechar |  |
| `on_add` | — | — |  |
| `on_reorder` | — | Ao reordenar |  |
| `on_tear_off` | — | — |  |
| `on_tab_drop` | — | — |  |
| `on_new_window` | — | — |  |

## Em código

No form, o `TabStrip1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "TabStrip", "name": "TabStrip1", "on_change": "tab_strip1_change" }
```

E o handler, um método do form (`self.TabStrip1` já é um `TabStrip`):

```rust
impl FrmPrincipal {
    pub fn tab_strip1_change(&mut self, _ui: &mut Ui, _sender: crate::generated::TabStrip, valor: i64) {
        println!("{valor}");
    }
}
```
