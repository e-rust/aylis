### Os números do `data`

O separador decimal vale para a coluna inteira: o que vem por último num valor com os dois
(`1.234,56` ou `1,234.56`); sem nenhum assim, a vírgula se algum valor tem só ela (`2,5`); senão,
o ponto. Assim, `1.200` ao lado de `1.234,56` é mil e duzentos. Um valor que não é número conta
como 0, com um aviso em debug.

### Rolar e teclado

A roda rola as linhas; com Shift (ou a roda de lado), as colunas, com a primeira coluna parada.
Com o foco, as setas andam pelas células, PgUp e PgDn rolam e Enter dispara o `on_cell_click`.
O toque numa célula também dispara o evento.
