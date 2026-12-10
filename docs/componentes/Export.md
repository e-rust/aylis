### O que vai para o arquivo

Os registros saem na ordem e com o filtro da tela. Com `display_text` (ligado por padrão), os
campos com texto próprio na tela saem como a pessoa vê: o `on_get_text`, a `edit_mask`
(`123.456.789-01`) e o lógico com `display_values` ("Ativo"/"Inativo"); desligado, sai o
valor gravado, bom para reimportar. O campo `timestamp` sai no horário local, como a tela
mostra.

No XLSX, o que a planilha não guarda não derruba o arquivo: a data fora de 1900–9999 vai como
texto (`1850-01-01`), o texto com mais de 32.767 caracteres (o limite do Excel) é cortado, e o
`sheet_name` troca os caracteres que o Excel não aceita (`[ ] : * ? / \`) por `_` e fica com até
31 caracteres.
