### Os filtros

O `filter` vai em pares `nome|padrões`, com os padrões separados por `;`:
`Imagens|*.png;*.jpg|Todos|*.*`. Um `|` a mais (`A|*.a||B|*.b`) ou no fim é ignorado. O diálogo
do sistema filtra só pela extensão: `rel_*.pdf` vale como `*.pdf`.

### Escolher uma pasta

Com `kind` = `folder`, o diálogo escolhe uma pasta (com `multiple`, várias); os filtros e o
`save` não valem nele. No navegador e no celular, a escolha de pasta não existe: o diálogo
volta como cancelado (`on_cancel`).
