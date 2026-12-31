# DataGrid

![DataGrid](img/DataGrid.png)

Grade de registros ligada a um `DataSource`: colunas pelos campos do dataset, edição na célula, ordenação, filtro e milhões de linhas sem travar.

**Paleta:** Data Controls · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Abrir o registro com um duplo clique na linha

A grade mostra o dataset pelas colunas declaradas (`Column`: o campo, o título, o alinhamento). O duplo clique já deixou a linha clicada como registro atual: o handler lê os campos dela no dataset e abre o pedido.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmDataGridOpen",
    "caption": "Pedidos",
    "on_show": "form_show",
    "width": 560,
    "height": 340,
    "padding": 16,
    "children": [
      {
        "class": "ClientDataSet",
        "name": "cdsPedidos",
        "key_fields": "numero",
        "read_only": true,
        "children": [
          {
            "class": "Field",
            "name": "cdsPedidosNumero",
            "field_name": "numero",
            "type": "integer",
            "display_label": "Nº"
          },
          {
            "class": "Field",
            "name": "cdsPedidosCliente",
            "field_name": "cliente",
            "display_label": "Cliente"
          },
          {
            "class": "Field",
            "name": "cdsPedidosTotal",
            "field_name": "total",
            "type": "currency",
            "display_label": "Total",
            "display_format": "R$ #,##0.00"
          }
        ]
      },
      {
        "class": "DataSource",
        "name": "dsPedidos",
        "data_set": "cdsPedidos"
      },
      {
        "class": "Label",
        "name": "lblAberto",
        "height": 24,
        "align": "bottom",
        "margins": [0, 8, 0, 0]
      },
      {
        "class": "DataGrid",
        "name": "grdPedidos",
        "data_source": "dsPedidos",
        "read_only": true,
        "align": "client",
        "on_dbl_click": "grd_pedidos_dbl_click",
        "children": [
          {
            "class": "Column",
            "name": "colNumero",
            "field_name": "numero",
            "title": "Nº",
            "width": 60
          },
          {
            "class": "Column",
            "name": "colCliente",
            "field_name": "cliente",
            "title": "Cliente",
            "width": 260
          },
          {
            "class": "Column",
            "name": "colTotal",
            "field_name": "total",
            "title": "Total",
            "width": 120,
            "alignment": "trailing"
          }
        ]
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::json::serde_json::json;
use aylis::prelude::*;

use crate::generated::FrmDataGridOpen;

impl FrmDataGridOpen {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) -> Result<(), String> {
        let pedidos = json!([
            { "numero": 1041, "cliente": "Ana Souza", "total": 129.9 },
            { "numero": 1042, "cliente": "Bruno Lima", "total": 89.5 },
            { "numero": 1043, "cliente": "Carla Dias", "total": 302.0 },
        ]);
        data_set(ui, self.cdsPedidos.id).load_json(&pedidos).map_err(|e| e.message)
    }

    pub fn grd_pedidos_dbl_click(&mut self, ui: &mut Ui, _sender: crate::generated::DataGrid, _ponto: PointerEvent) -> Result<(), String> {
        let pedidos = view(ui, self.cdsPedidos.id);
        if pedidos.rec_no().is_none() {
            return Ok(());
        }
        let texto = format!(
            "Pedido {} de {}: {}",
            pedidos.text("numero").map_err(|e| e.message)?,
            pedidos.text("cliente").map_err(|e| e.message)?,
            pedidos.text("total").map_err(|e| e.message)?
        );
        // Num app, aqui abriria o form do pedido (`FrmPedido::create`).
        self.lblAberto.set_text(ui, texto);
        Ok(())
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `images` | Imagens | componente | O `ImageList` das colunas de ícone (`kind: icon`): o campo diz qual imagem. |
| `row_height` | Altura da linha | número | A altura de cada linha, em pontos. |
| `fixed_columns` | Colunas fixas | inteiro | Quantas colunas da esquerda ficam paradas ao rolar para os lados (0: nenhuma). |
| `cursor_color` | Cor da linha atual | cor | A borda da célula atual; `None` usa a cor de destaque (`primary`) do tema. |
| `indicator` | Coluna indicadora | lógico | A coluna da esquerda com a seta do registro atual; sem ela, a grade começa nos dados. |
| `highlight_current` | Destacar a linha atual | lógico | O fundo destacado na linha do registro atual; sem ele, só a seleção e o passar do mouse. |
| `empty_text` | Texto sem registros | texto | O texto da grade sem registros (vazio: "Sem registros", traduzido). |
| `frame` | Moldura própria | lógico | O fundo e a moldura próprios da grade (o card); desligado, ela pinta só o conteúdo e fica sem a segunda caixa dentro de um `Panel` com borda. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `overscroll` | Fim da rolagem | um de: `auto`, `glow`, `stretch`, `bounce`, `none` | O efeito de fim da rolagem no toque (`auto`: o do sistema; veja `aylis_core::overscroll`). |
| `read_only` | Somente leitura | lógico | Só leitura: as células não editam (mesmo com o dataset editável). |
| `confirm_delete` | Confirmar exclusão | lógico | O Ctrl+Delete pergunta antes de excluir o registro (ligado por padrão). |
| `sortable` | Ordenável | lógico | O clique no título ordena pela coluna (de novo: decrescente; na terceira, volta à ordem do dataset); Ctrl+clique junta colunas à ordem. |
| `column_move` | Arrastar colunas | lógico | Arrastar o título muda a ordem das colunas (as fixas trocam só entre si). A nova ordem chega no `on_column_moved` (`ColumnLayout`), no formato de `columns` (com as larguras). |
| `filter_row` | Linha de filtro | lógico | Uma linha embaixo do título para filtrar cada coluna (Enter aplica; vira o `filter` do dataset). |
| `multi_select` | Seleção múltipla | lógico | Seleciona várias linhas: Ctrl+clique marca e desmarca, Shift+clique estende, Ctrl+A seleciona tudo. |
| `incremental_search` | Busca ao digitar | lógico | Digitar procura na coluna atual o primeiro texto que começa com o digitado (em vez de editar a célula). |
| `horizontal_wheel` | Roda na horizontal | um de: `shift`, `always`, `none` | Quando a roda do mouse rola as colunas: `shift` (com o Shift, o padrão dos sistemas), `always` (a roda comum rola as colunas) ou `none` (só o código, pelo `scroll_left`). O movimento de lado do touchpad sempre rola as colunas, menos em `none`. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `data_source` | Fonte de dados | componente | O `DataSource` de onde vêm os registros. |
| `columns` | Colunas | lista de `ColumnSpec` | As colunas a mostrar, na ordem: a lista de `GRID_COLUMN_RECORD` em JSON (`[{"field": "sigla", "width": 44}, {"field": "nome", "width": 170}, {"field": "regiao"}]`; no form, a lista de objetos). Vazio = todos os campos visíveis. Lida só quando muda (as colunas ficam prontas até a próxima mudança). |
| `footer` | Rodapé | lista de `GridTotal` | O rodapé com totais: a lista de `GRID_TOTAL_RECORD` em JSON (`[{"field": "valor", "function": "sum"}, {"field": "id", "function": "count"}]`; sum, avg, min, max, count), sobre os registros carregados. Vazio: sem rodapé. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `scroll_left` | número | Quanto as colunas estão roladas, em unidades (só em execução). |
| `top_row` | inteiro | A primeira linha que aparece, a partir de 0. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |
| `on_title_click` | — | — |  |
| `on_selection_change` | — | — |  |
| `on_column_moved` | — | — |  |
| `on_column_resized` | — | — |  |

## Em código

No form, o `DataGrid1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "DataGrid", "name": "DataGrid1", "on_error": "data_grid1_error" }
```

E o handler, um método do form (`self.DataGrid1` já é um `DataGrid`):

```rust
impl FrmPrincipal {
    pub fn data_grid1_error(&mut self, _ui: &mut Ui, _sender: crate::generated::DataGrid, valor: String) {
        println!("{valor}");
    }
}
```

## Mais sobre o DataGrid

### Ícones e imagens nas colunas

Uma coluna com `kind: icon` mostra um ícone do `ImageList` ligado em `images`: o campo do
registro diz qual (a posição ou o nome). Com `kind: image`, a coluna desenha a imagem guardada
no campo (um `blob` com PNG, JPEG...), inteira na altura da linha: para capas maiores, aumente
o `row_height` (a altura de todas as linhas).

```json
{"class": "DataGrid", "name": "grdMusicas", "data_source": "dsMusicas", "images": "imgEstados", "row_height": 56,
 "columns": [{"field": "estado", "kind": "icon", "width": 40}, {"field": "capa", "kind": "image", "width": 64}, {"field": "titulo"}]}
```

O app só põe o número (ou o nome) e os bytes nos campos.

### Excluir, Tab e a largura das colunas

Ctrl+Delete exclui o registro atual depois de perguntar ("Excluir o registro atual?"); com
`confirm_delete` desligado, exclui direto (o `before_delete` do dataset vale nos dois casos).
No editor de célula, Tab na última coluna grava e passa para a primeira coluna da linha
seguinte (Shift+Tab na primeira volta à última da anterior), como numa planilha. Arrastar a
borda de um título dispara o `on_column_resized` com as colunas e as larguras, no mesmo formato
de `columns` (o do `on_column_moved`): o app guarda o layout que a pessoa escolheu.
