# PivotTable

![PivotTable](img/PivotTable.png)

Tabela dinâmica (pivot): agrupa os registros de `data` (texto com cabeçalho, campos separados por `;`, ou pelo `separator`, e registros por linha) por `rows_field` nas linhas e `columns_field` nas colunas, juntando `values_field` com `aggregate`, com totais. Clique numa célula: `on_cell_click` com `"linha\tcoluna"` (o detalhamento, drill-down).

**Paleta:** BI · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `decimals` | Casas decimais | inteiro | Casas decimais das células. |
| `totals` | Totais | lógico | Mostra a linha e a coluna de totais. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `data` | Dados | texto | Os registros: a primeira linha com os nomes dos campos e uma linha por registro, campos separados por `;` (ou o `separator`). O campo com o separador ou uma quebra de linha vai entre aspas, como no CSV (`"Silva; João"`; a aspa de dentro, dobrada). |
| `separator` | Separadores | um de: `semicolon`, `comma`, `tab`, `pipe` | O que separa os campos do `data`: `semicolon`, `comma`, `tab` ou `pipe`. |
| `rows_field` | Campo das linhas | texto | O campo cujos valores viram as linhas. |
| `columns_field` | Campo das colunas | texto | O campo cujos valores viram as colunas. |
| `values_field` | Campo dos valores | texto | O campo numérico juntado em cada célula. |
| `aggregate` | Agregação | um de: `sum`, `count`, `average`, `min`, `max` | Como juntar os valores de cada célula: `sum`, `count`, `average`, `min` ou `max`. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_cell_click` | — | — |  |

## Em código

No form, o `PivotTable1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "PivotTable", "name": "PivotTable1", "on_cell_click": "pivot_table1_cell_click" }
```

E o handler, um método do form (`self.PivotTable1` já é um `PivotTable`):

```rust
impl FrmPrincipal {
    pub fn pivot_table1_cell_click(&mut self, _ui: &mut Ui, _sender: crate::generated::PivotTable, valor: String) {
        println!("{valor}");
    }
}
```

## Mais sobre o PivotTable

### Os números do `data`

O separador decimal vale para a coluna inteira: o que vem por último num valor com os dois
(`1.234,56` ou `1,234.56`); sem nenhum assim, a vírgula se algum valor tem só ela (`2,5`); senão,
o ponto. Assim, `1.200` ao lado de `1.234,56` é mil e duzentos. Um valor que não é número conta
como 0, com um aviso em debug.

### Rolar e teclado

A roda rola as linhas; com Shift (ou a roda de lado), as colunas, com a primeira coluna parada.
Com o foco, as setas andam pelas células, PgUp e PgDn rolam e Enter dispara o `on_cell_click`.
O toque numa célula também dispara o evento.
