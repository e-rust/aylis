# DBChart

![DBChart](img/DBChart.png)

Gráfico ligado a um DataSource: um ponto por registro, o rótulo de `label_field` e uma série por campo de `value_fields` (`Vendas;Custos`). Acompanha o dataset (abrir, filtrar, gravar). O campo nulo deixa o lugar vazio (veja o `span_gaps`). O tipo, as escalas e o resto são os do `Chart`.

**Paleta:** Data Controls · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Um gráfico ligado ao dataset e o valor sob o mouse

O `DBChart` lê as barras do dataset pelo `DataSource` (`label_field` e `value_fields`): basta carregar os dados. O `on_hover` chega com o índice do ponto sob o mouse (-1: nenhum).

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmDBChartSales",
    "caption": "Vendas",
    "on_show": "form_show",
    "width": 560,
    "height": 360,
    "padding": 16,
    "children": [
      {
        "class": "ClientDataSet",
        "name": "cdsVendas",
        "children": [
          {
            "class": "Field",
            "name": "cdsVendasMes",
            "field_name": "mes"
          },
          {
            "class": "Field",
            "name": "cdsVendasTotal",
            "field_name": "total",
            "type": "float"
          }
        ]
      },
      {
        "class": "DataSource",
        "name": "dsVendas",
        "data_set": "cdsVendas"
      },
      {
        "class": "Label",
        "name": "lblDestaque",
        "height": 24,
        "align": "bottom"
      },
      {
        "class": "DBChart",
        "name": "chVendas",
        "data_source": "dsVendas",
        "label_field": "mes",
        "value_fields": ["total"],
        "kind": "bar",
        "labels": [],
        "series": [
          {
            "name": "total",
            "values": []
          }
        ],
        "on_hover": "ch_vendas_hover",
        "align": "client"
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::json::serde_json::json;
use aylis::prelude::*;

use crate::generated::FrmDBChartSales;

impl FrmDBChartSales {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) -> Result<(), String> {
        let vendas = json!([
            { "mes": "Jan", "total": 12300.0 },
            { "mes": "Fev", "total": 9800.0 },
            { "mes": "Mar", "total": 15100.0 },
        ]);
        data_set(ui, self.cdsVendas.id).load_json(&vendas).map_err(|e| e.message)
    }

    pub fn ch_vendas_hover(&mut self, ui: &mut Ui, _sender: crate::generated::DBChart, ponto: i64) -> Result<(), String> {
        let Ok(linha) = usize::try_from(ponto) else {
            self.lblDestaque.set_text(ui, "");
            return Ok(());
        };
        let vendas = view(ui, self.cdsVendas.id);
        let mes = vendas.text_at(linha, "mes").map_err(|e| e.message)?;
        let total = vendas.value_at(linha, "total").map_err(|e| e.message)?.as_f64().unwrap_or_default();
        self.lblDestaque.set_text(ui, format!("{mes}: R$ {total:.2}").replace('.', ","));
        Ok(())
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `kind` | Tipo | um de: `line`, `bar`, `area`, `pie`, `donut`, `sparkline`, `heatmap`, `scatter`, `stacked_bar`, `waterfall`, `funnel`, `treemap`, `radar`, `horizontal_bar`, `bubble`, `polar_area`, `stacked_line`, `stacked_area`, `mixed`, `sankey`, `waffle` | O tipo do gráfico: barras, linhas, área, pizza, rosca, dispersão... |
| `title` | Título | texto | O título em cima do gráfico; vazio: sem título. |
| `legend` | Legenda | lógico | Mostra a legenda com o nome de cada série. |
| `stepped` | Em degraus | lógico | Linhas em degraus. |
| `span_gaps` | Ligar por cima do que falta | lógico | Liga os pontos por cima dos valores que faltam (`null`). Desligado (o padrão), a linha e a área param no que falta e recomeçam no próximo valor; o ponto sozinho entre dois vazios aparece como um marcador. |
| `tension` | Curvatura | número | Linhas suavizadas (0 = retas; até 1), sem passar dos pontos (monotônica). |
| `value_format` | Formato dos números | um de: `short`, `full`, `percent` | Números dos eixos e das dicas: vazio ou `short` (60k, 1.2M), `full` (60.000, com o separador do idioma) ou `percent` (60%). |
| `label_angle` | Ângulo dos rótulos | número | Ângulo dos rótulos do eixo X, em graus (45: inclinados, para nomes longos). |
| `title_align` | Alinhamento do título | um de: `left`, `center`, `right` | Onde fica o título: `left`, `center` ou `right`. |
| `title_bold` | Título em negrito | lógico | O título em negrito. |
| `area_opacity` | Opacidade da área | número | Opacidade do preenchimento das áreas (0 a 1). |
| `legend_position` | Posição da legenda | um de: `top_right`, `top_left`, `top`, `bottom` | Onde fica a legenda: `top_right`, `top_left`, `top` ou `bottom`. |
| `stacked` | Empilhado | lógico | Barras deitadas empilhadas (com o tipo `horizontal_bar`). |
| `show_values` | Mostrar os valores | lógico | Escreve o valor de cada barra (no formato do `value_format`): na ponta dela, ou dentro, nas empilhadas e onde não há lugar depois da ponta. O que não cabe na barra não aparece. |
| `colors` | Cores | texto | As cores, em ordem (`#2563EB;#16A34A`): das séries e, na pizza e na rosca, das fatias (sem elas, as fatias usam a paleta do gráfico, não a cor das séries). |
| `center_text` | Texto do centro | texto | O texto no meio da rosca: vazio = o total; `-` = nada; ou um texto (`{total}` vira o total). |
| `slice_labels` | Rótulos das fatias | texto | Os rótulos das fatias: `percent` (dentro), `outside` (nome e percentual fora, com uma linha) ou `none`. |
| `border_width` | Largura da borda | número | A largura da moldura (vazia: a do estilo do tema). |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `animate` | Animar | lógico | Animação ao trocar os dados. |
| `zoom` | Zoom | lógico | Roda do mouse aproxima, arrastar anda, duplo clique volta (eixo X). |
| `sync` | Sincronizar com | componente | O `ChartSync` que liga este gráfico a outros pelo eixo X: o mouse aqui move o cursor de todos, e o zoom e a seleção por faixa mudam a janela de todos. |
| `select_range` | Selecionar faixa | lógico | Arrastar no gráfico seleciona uma faixa do eixo X e aproxima nela (com o `sync`, muda a janela dos ligados); duplo clique volta ao eixo todo. Sem ele, com o `zoom`, arrastar anda. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `data_source` | Fonte de dados | componente | O `DataSource` de onde vêm os registros (um ponto por registro). |
| `label_field` | Campo dos rótulos | texto | O campo com o rótulo de cada ponto (o eixo X); vazio: sem rótulos. |
| `value_fields` | Campos dos valores | lista de textos (`["a", "b"]`) | Os campos com os valores (`["Vendas", "Custos"]`): uma série por campo. |
| `labels` | Rótulos | lista de textos (`["a", "b"]`) | Os rótulos do eixo X, ou das fatias (`["Jan", "Fev", "Mar"]`). |
| `series` | Séries | lista de `ChartSeries` | As séries, em JSON (`CHART_SERIES`): `[{"name": "Custos", "values": [5, 8, 9], "kind": "line", "right_axis": true, "color": "#EF4444"}]`. |
| `json` | Dados (JSON) | texto | Os dados no formato do Chart.js (vazio: `labels` e `series`). |
| `clicked_series` | Série clicada | inteiro | O último ponto clicado (série e índice; -1 = nenhum). |
| `clicked_index` | Item clicado | inteiro | O índice do último ponto clicado na série (-1 = nenhum). |
| `legend_hints` | Dicas da legenda | lista de textos (`["a", "b"]`) | A dica de cada item da legenda, na ordem deles (as séries ou, nos tipos por rótulo, os rótulos): o nome por extenso, a fonte do dado. Sem texto, vale a dica do controle. |
| `highlight_index` | Ponto destacado | inteiro | Destaca o ponto (a coluna) deste índice pelo código, com a dica, como o mouse em cima (-1: nenhum; o mouse no gráfico vale mais). |

### Posição e tamanho

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `auto_scale` | Escala automática | lógico | Eixo Y automático; sem ele, de `y_min` a `y_max`. |
| `y_min` | Mínimo do eixo Y | número | O começo do eixo Y quando o `auto_scale` está desligado. |
| `y_max` | Máximo do eixo Y | número | O fim do eixo Y quando o `auto_scale` está desligado. |
| `log_scale` | Escala logarítmica | lógico | Escala logarítmica no eixo Y. |
| `reverse` | Invertido | lógico | Eixo Y invertido (o menor em cima). |
| `time_axis` | Eixo de tempo | lógico | Os rótulos são datas (`2026-10-27`, `2026-10-27 14:30`): o eixo X é de tempo. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_hover` | — | — |  |
| `on_legend_click` | — | — |  |
| `on_legend_hover` | — | — |  |

## Em código

No form, o `DBChart1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "DBChart", "name": "DBChart1", "on_hover": "db_chart1_hover" }
```

E o handler, um método do form (`self.DBChart1` já é um `DBChart`):

```rust
impl FrmPrincipal {
    pub fn db_chart1_hover(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.DBChart1.label_field(ui);
        self.DBChart1.set_label_field(ui, format!("{atual}!"));
    }
}
```
